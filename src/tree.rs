//! Árbol de pasivas de PoE 2: grafo de nodos a partir del export oficial de GGG
//! (<https://github.com/grindinggear/poe2-skilltree-export>), recortado a `assets/tree.json`.

use crate::models::clean_mod_text;
use serde::Deserialize;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Small,
    Notable,
    Keystone,
    Socket,
    Mastery,
    Start,
}

#[derive(Debug, Deserialize)]
struct RawNode {
    i: u32,
    n: String,
    x: f32,
    y: f32,
    k: Kind,
    #[serde(default)]
    s: Vec<String>,
    #[serde(default)]
    a: Option<String>,
    #[serde(default)]
    c: Vec<usize>,
    #[serde(default)]
    o: Vec<u32>,
}

#[derive(Debug, Deserialize)]
struct RawTree {
    classes: Vec<String>,
    nodes: Vec<RawNode>,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub kind: Kind,
    pub stats: Vec<String>,
    /// Identificador de ascendencia si el nodo pertenece a una.
    pub ascendancy: Option<String>,
    /// Índices de clase que empiezan en este nodo.
    pub class_starts: Vec<usize>,
    pub adj: Vec<u32>,
}

impl Node {
    /// Los maestrías son decorativos y no se pueden asignar.
    pub fn allocatable(&self) -> bool {
        self.kind != Kind::Mastery
    }
}

#[derive(Debug, Clone)]
pub struct Tree {
    pub classes: Vec<String>,
    nodes: HashMap<u32, Node>,
    order: Vec<u32>,
}

const BUNDLED: &str = include_str!("../assets/tree.json");

impl Tree {
    pub fn bundled() -> Self {
        Self::from_json(BUNDLED).expect("assets/tree.json es válido")
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let raw: RawTree = serde_json::from_str(text).map_err(|e| format!("árbol inválido: {e}"))?;
        let mut nodes: HashMap<u32, Node> = HashMap::with_capacity(raw.nodes.len());
        let mut order = Vec::with_capacity(raw.nodes.len());
        for r in &raw.nodes {
            order.push(r.i);
            nodes.insert(
                r.i,
                Node {
                    id: r.i,
                    name: r.n.clone(),
                    x: r.x,
                    y: r.y,
                    kind: r.k,
                    stats: r.s.iter().map(|s| clean_mod_text(s)).collect(),
                    ascendancy: r.a.clone(),
                    class_starts: r.c.clone(),
                    adj: Vec::new(),
                },
            );
        }
        for r in &raw.nodes {
            for &t in &r.o {
                if t != r.i && nodes.contains_key(&t) {
                    link(&mut nodes, r.i, t);
                    link(&mut nodes, t, r.i);
                }
            }
        }
        Ok(Self { classes: raw.classes, nodes, order })
    }

    pub fn get(&self, id: u32) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Nodos en orden estable (el del archivo).
    pub fn iter(&self) -> impl Iterator<Item = &Node> {
        self.order.iter().map(|id| &self.nodes[id])
    }

    /// Nodo donde empieza la clase con ese índice.
    pub fn start_for_class(&self, class: usize) -> Option<u32> {
        self.iter().find(|n| n.class_starts.contains(&class)).map(|n| n.id)
    }

    /// Camino más corto desde cualquier nodo de `from` hasta `to` (excluye lo ya asignado).
    /// No atraviesa nodos decorativos ni puntos de inicio ajenos.
    pub fn shortest_path(&self, from: &HashSet<u32>, to: u32) -> Option<Vec<u32>> {
        if from.contains(&to) || !self.get(to)?.allocatable() {
            return None;
        }
        let mut prev: HashMap<u32, u32> = HashMap::new();
        let mut seen: HashSet<u32> = from.clone();
        let mut queue: VecDeque<u32> = from.iter().copied().collect();
        while let Some(cur) = queue.pop_front() {
            for &n in &self.nodes[&cur].adj {
                let node = &self.nodes[&n];
                if seen.contains(&n) || !node.allocatable() || node.kind == Kind::Start {
                    continue;
                }
                seen.insert(n);
                prev.insert(n, cur);
                if n == to {
                    let mut path = vec![n];
                    let mut at = n;
                    while let Some(&p) = prev.get(&at) {
                        if from.contains(&p) {
                            break;
                        }
                        path.push(p);
                        at = p;
                    }
                    path.reverse();
                    return Some(path);
                }
                queue.push_back(n);
            }
        }
        None
    }

    /// Nodos de `set` alcanzables desde `start` pasando solo por `set`.
    pub fn connected_from(&self, start: u32, set: &HashSet<u32>) -> HashSet<u32> {
        let mut seen = HashSet::new();
        if !set.contains(&start) {
            return seen;
        }
        seen.insert(start);
        let mut stack = vec![start];
        while let Some(cur) = stack.pop() {
            for &n in &self.nodes[&cur].adj {
                if set.contains(&n) && seen.insert(n) {
                    stack.push(n);
                }
            }
        }
        seen
    }

    /// Nodos cuyo nombre o estadísticas contienen `query` (sin distinguir mayúsculas).
    pub fn search(&self, query: &str) -> Vec<&Node> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.iter()
            .filter(|n| n.kind != Kind::Mastery || !n.stats.is_empty())
            .filter(|n| {
                n.name.to_lowercase().contains(&q) || n.stats.iter().any(|s| s.to_lowercase().contains(&q))
            })
            .collect()
    }
}

fn link(nodes: &mut HashMap<u32, Node>, a: u32, b: u32) {
    if let Some(n) = nodes.get_mut(&a) {
        if !n.adj.contains(&b) {
            n.adj.push(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINI: &str = r#"{"classes":["A","B"],"nodes":[
        {"i":1,"n":"Inicio","x":0,"y":0,"k":"start","c":[0],"o":[2]},
        {"i":2,"n":"Uno","x":1,"y":0,"k":"small","s":["+5 to [Strength]"],"o":[3]},
        {"i":3,"n":"Dos","x":2,"y":0,"k":"notable","s":["10% more [Damage|Damage]"],"o":[4,99]},
        {"i":4,"n":"Tres","x":3,"y":0,"k":"keystone","o":[]},
        {"i":5,"n":"Maestría","x":0,"y":1,"k":"mastery","o":[2]},
        {"i":6,"n":"Otro inicio","x":9,"y":9,"k":"start","c":[1],"o":[4]}]}"#;

    #[test]
    fn construye_grafo_simetrico() {
        let t = Tree::from_json(MINI).unwrap();
        assert_eq!(t.len(), 6);
        assert!(t.get(2).unwrap().adj.contains(&1));
        assert!(t.get(2).unwrap().adj.contains(&3));
        assert!(!t.get(3).unwrap().adj.contains(&99)); // destino inexistente
        assert_eq!(t.start_for_class(1), Some(6));
        assert_eq!(t.start_for_class(7), None);
        assert_eq!(t.get(3).unwrap().stats[0], "10% more Damage");
    }

    #[test]
    fn camino_corto() {
        let t = Tree::from_json(MINI).unwrap();
        let from: HashSet<u32> = [1].into();
        assert_eq!(t.shortest_path(&from, 4), Some(vec![2, 3, 4]));
        assert_eq!(t.shortest_path(&from, 1), None); // ya asignado
        assert_eq!(t.shortest_path(&from, 5), None); // maestría
        assert_eq!(t.shortest_path(&from, 6), None); // inicio ajeno
    }

    #[test]
    fn conectividad_y_busqueda() {
        let t = Tree::from_json(MINI).unwrap();
        let set: HashSet<u32> = [1, 2, 4].into();
        assert_eq!(t.connected_from(1, &set), [1, 2].into());
        assert!(t.connected_from(3, &set).is_empty());
        assert_eq!(t.search("strength").len(), 1);
        assert_eq!(t.search("  DOS ")[0].id, 3);
        assert!(t.search("").is_empty());
    }

    #[test]
    fn arbol_oficial_incluido() {
        let t = Tree::bundled();
        assert!(t.len() > 5000);
        assert_eq!(t.classes.len(), 12);
        for c in 0..t.classes.len() {
            assert!(t.start_for_class(c).is_some(), "clase {c} sin inicio");
        }
        let kind_count = |k| t.iter().filter(|n| n.kind == k).count();
        assert_eq!(kind_count(Kind::Keystone), 38);
        assert_eq!(kind_count(Kind::Start), 6);
        // desde el inicio de cada clase se llega a todas las piedras angulares del árbol principal
        let start = t.start_for_class(0).unwrap();
        let from: HashSet<u32> = [start].into();
        let reachable_keystones = t
            .iter()
            .filter(|n| n.kind == Kind::Keystone && n.ascendancy.is_none())
            .filter(|n| t.shortest_path(&from, n.id).is_some())
            .count();
        assert!(reachable_keystones >= 30, "solo {reachable_keystones} alcanzables");
    }
}
