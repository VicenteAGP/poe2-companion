//! Planificador de build sobre el árbol: asignar/quitar nodos, contadores y guardado.

use crate::tree::{Kind, Tree};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Build {
    pub class: usize,
    pub allocated: BTreeSet<u32>,
    /// Objetos únicos que busca este build (el filtro de botín los resalta).
    #[serde(default)]
    pub uniques: Vec<UniqueRef>,
    #[serde(default)]
    pub notes: String,
    /// Equipamiento por hueco (clave de `gear::SLOTS`).
    #[serde(default)]
    pub gear: BTreeMap<String, crate::gear::GearItem>,
}

/// Único del build: nombre y tipo base (el filtro de PoE compara por tipo base).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UniqueRef {
    pub name: String,
    pub base: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub passive: usize,
    pub ascendancy: usize,
}

#[derive(Debug, Clone)]
pub struct Planner {
    class: usize,
    start: u32,
    allocated: HashSet<u32>,
}

impl Planner {
    pub fn new(tree: &Tree, class: usize) -> Option<Self> {
        let start = tree.start_for_class(class)?;
        Some(Self { class, start, allocated: [start].into() })
    }

    pub fn class(&self) -> usize {
        self.class
    }

    pub fn start(&self) -> u32 {
        self.start
    }

    pub fn is_allocated(&self, id: u32) -> bool {
        self.allocated.contains(&id)
    }

    pub fn allocated(&self) -> &HashSet<u32> {
        &self.allocated
    }

    /// Asigna el camino más corto hasta `id`; devuelve cuántos nodos se añadieron.
    pub fn allocate(&mut self, tree: &Tree, id: u32) -> Result<usize, String> {
        if self.allocated.contains(&id) {
            return Ok(0);
        }
        let path = tree
            .shortest_path(&self.allocated, id)
            .ok_or_else(|| "No hay camino hasta ese nodo".to_string())?;
        let added = path.len();
        self.allocated.extend(path);
        Ok(added)
    }

    /// Quita `id` y todo lo que quede desconectado del inicio; devuelve los nodos quitados.
    pub fn deallocate(&mut self, tree: &Tree, id: u32) -> usize {
        if id == self.start || !self.allocated.remove(&id) {
            return 0;
        }
        let keep = tree.connected_from(self.start, &self.allocated);
        let removed = self.allocated.len() - keep.len();
        self.allocated = keep;
        removed + 1
    }

    pub fn toggle(&mut self, tree: &Tree, id: u32) -> Result<(), String> {
        if self.is_allocated(id) {
            self.deallocate(tree, id);
            Ok(())
        } else {
            self.allocate(tree, id).map(|_| ())
        }
    }

    pub fn clear(&mut self) {
        self.allocated = [self.start].into();
    }

    pub fn counts(&self, tree: &Tree) -> Counts {
        let mut c = Counts::default();
        for id in &self.allocated {
            let Some(n) = tree.get(*id) else { continue };
            if n.kind == Kind::Start {
                continue;
            }
            if n.ascendancy.is_some() {
                c.ascendancy += 1;
            } else {
                c.passive += 1;
            }
        }
        c
    }

    /// Ascendencias con algún nodo asignado.
    pub fn ascendancies(&self, tree: &Tree) -> BTreeSet<String> {
        self.allocated
            .iter()
            .filter_map(|id| tree.get(*id)?.ascendancy.clone())
            .collect()
    }

    /// Estadísticas de los nodos asignados, agrupadas por texto idéntico.
    pub fn stat_summary(&self, tree: &Tree) -> Vec<(String, usize)> {
        let mut map: BTreeMap<String, usize> = BTreeMap::new();
        for id in &self.allocated {
            if let Some(n) = tree.get(*id) {
                for s in &n.stats {
                    for line in s.lines().filter(|l| !l.trim().is_empty()) {
                        *map.entry(line.trim().to_string()).or_default() += 1;
                    }
                }
            }
        }
        map.into_iter().collect()
    }

    pub fn to_build(&self) -> Build {
        Build { class: self.class, allocated: self.allocated.iter().copied().collect(), ..Build::default() }
    }

    /// Reconstruye desde un build guardado, descartando nodos desconocidos o desconectados.
    pub fn from_build(tree: &Tree, build: &Build) -> Option<Self> {
        let mut p = Self::new(tree, build.class)?;
        let known: HashSet<u32> = build
            .allocated
            .iter()
            .copied()
            .filter(|id| tree.get(*id).is_some_and(|n| n.allocatable()))
            .chain([p.start])
            .collect();
        p.allocated = tree.connected_from(p.start, &known);
        Some(p)
    }
}

/// Deja solo letras, números, espacios, `-` y `_`; vacío si no queda nada.
pub fn sanitize_name(name: &str) -> String {
    let s: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    s.trim().chars().take(40).collect()
}

pub fn save_build(dir: &Path, name: &str, build: &Build) -> Result<(), String> {
    let name = sanitize_name(name);
    if name.is_empty() {
        return Err("Nombre de build vacío".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(build).map_err(|e| e.to_string())?;
    fs::write(dir.join(format!("{name}.json")), json).map_err(|e| e.to_string())
}

pub fn load_build(dir: &Path, name: &str) -> Result<Build, String> {
    let text = fs::read_to_string(dir.join(format!("{}.json", sanitize_name(name)))).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("build inválido: {e}"))
}

pub fn delete_build(dir: &Path, name: &str) {
    let _ = fs::remove_file(dir.join(format!("{}.json", sanitize_name(name))));
}

/// Nombres de los builds guardados, ordenados.
pub fn list_builds(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension()? == "json").then(|| p.file_stem()?.to_str().map(String::from))?
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINI: &str = r#"{"classes":["A"],"nodes":[
        {"i":1,"n":"Inicio","x":0,"y":0,"k":"start","c":[0],"o":[2]},
        {"i":2,"n":"Uno","x":1,"y":0,"k":"small","s":["+5 to Strength"],"o":[3,5]},
        {"i":3,"n":"Dos","x":2,"y":0,"k":"small","s":["+5 to Strength"],"o":[4]},
        {"i":4,"n":"Asc","x":3,"y":0,"k":"notable","a":"X1","s":["Efecto\nDos líneas"],"o":[]},
        {"i":5,"n":"Rama","x":1,"y":1,"k":"small","o":[]}]}"#;

    fn setup() -> (Tree, Planner) {
        let t = Tree::from_json(MINI).unwrap();
        let p = Planner::new(&t, 0).unwrap();
        (t, p)
    }

    #[test]
    fn asigna_camino_y_cuenta() {
        let (t, mut p) = setup();
        assert_eq!(p.allocate(&t, 4), Ok(3));
        assert_eq!(p.allocate(&t, 4), Ok(0));
        assert_eq!(p.counts(&t), Counts { passive: 2, ascendancy: 1 });
        assert_eq!(p.ascendancies(&t), ["X1".to_string()].into());
        assert!(p.allocate(&t, 999).is_err());
    }

    #[test]
    fn quitar_nodo_libera_dependientes() {
        let (t, mut p) = setup();
        p.allocate(&t, 4).unwrap();
        p.allocate(&t, 5).unwrap();
        assert_eq!(p.deallocate(&t, 2), 4); // 2, 3, 4 y 5 dependían de él
        assert_eq!(p.allocated().len(), 1);
        assert_eq!(p.deallocate(&t, 1), 0); // el inicio no se quita
        p.toggle(&t, 3).unwrap();
        assert!(p.is_allocated(2) && p.is_allocated(3));
        p.toggle(&t, 3).unwrap();
        assert!(!p.is_allocated(3) && p.is_allocated(2));
        p.clear();
        assert_eq!(p.counts(&t), Counts::default());
    }

    #[test]
    fn resumen_de_estadisticas() {
        let (t, mut p) = setup();
        p.allocate(&t, 4).unwrap();
        let s = p.stat_summary(&t);
        assert!(s.contains(&("+5 to Strength".to_string(), 2)));
        assert!(s.contains(&("Dos líneas".to_string(), 1)));
    }

    #[test]
    fn build_ida_y_vuelta_descarta_basura() {
        let (t, mut p) = setup();
        p.allocate(&t, 3).unwrap();
        let mut b = p.to_build();
        b.allocated.insert(999); // desconocido
        b.allocated.insert(4); // desconectado de la cadena? no: 3 está asignado, 4 conecta
        let q = Planner::from_build(&t, &b).unwrap();
        assert!(q.is_allocated(4) && !q.is_allocated(999));
        b.allocated.remove(&2);
        let q = Planner::from_build(&t, &b).unwrap();
        assert_eq!(q.allocated().len(), 1);
        assert!(Planner::from_build(&t, &Build { class: 9, ..Build::default() }).is_none());
    }

    #[test]
    fn builds_antiguos_sin_uniques_se_cargan() {
        let b: Build = serde_json::from_str(r#"{"class":1,"allocated":[2,3]}"#).unwrap();
        assert!(b.uniques.is_empty() && b.notes.is_empty() && b.allocated.len() == 2);
        let n: Build = serde_json::from_str(&serde_json::to_string(&Build {
            uniques: vec![UniqueRef { name: "A".into(), base: "B".into() }],
            ..b.clone()
        }).unwrap()).unwrap();
        assert_eq!(n.uniques[0].base, "B");
    }

    #[test]
    fn guardado_en_disco() {
        let (t, mut p) = setup();
        p.allocate(&t, 3).unwrap();
        let dir = std::env::temp_dir().join(format!("poe2c-builds-{}", std::process::id()));
        assert_eq!(sanitize_name("../Mi build?"), "Mi build");
        assert!(save_build(&dir, "///", &p.to_build()).is_err());
        save_build(&dir, "Mi build", &p.to_build()).unwrap();
        save_build(&dir, "alfa", &p.to_build()).unwrap();
        assert_eq!(list_builds(&dir), vec!["alfa", "Mi build"]);
        assert_eq!(load_build(&dir, "Mi build").unwrap(), p.to_build());
        delete_build(&dir, "alfa");
        assert_eq!(list_builds(&dir), vec!["Mi build"]);
        assert!(load_build(&dir, "nada").is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
