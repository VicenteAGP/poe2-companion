//! Estadísticas de un build: suma de valores numéricos del árbol y atributos totales.

use crate::tree::Tree;
use std::collections::BTreeMap;

/// Atributos base por clase (mismo orden que el export de GGG: fuerza, destreza, inteligencia).
const CLASS_BASE: [(&str, u32, u32, u32); 12] = [
    ("Marauder", 15, 7, 7),
    ("Witch", 7, 7, 15),
    ("Ranger", 7, 15, 7),
    ("Duelist", 11, 11, 7),
    ("Shadow", 7, 11, 11),
    ("Templar", 11, 7, 11),
    ("Warrior", 15, 7, 7),
    ("Sorceress", 7, 7, 15),
    ("Huntress", 7, 15, 7),
    ("Mercenary", 11, 11, 7),
    ("Monk", 7, 11, 11),
    ("Druid", 11, 7, 11),
];

/// Línea de estadística agregada: el texto con `#` donde van los números y la suma de cada uno.
#[derive(Debug, Clone, PartialEq)]
pub struct StatTotal {
    pub template: String,
    pub values: Vec<f64>,
    pub count: usize,
}

impl StatTotal {
    /// Texto con los totales ya sustituidos; sin números muestra `×n` si se repite.
    pub fn display(&self) -> String {
        if self.values.is_empty() {
            return if self.count > 1 { format!("{}  ×{}", self.template, self.count) } else { self.template.clone() };
        }
        let mut out = String::new();
        let mut vals = self.values.iter();
        for c in self.template.chars() {
            if c == '#' {
                match vals.next() {
                    Some(v) => out.push_str(&fmt_num(*v)),
                    None => out.push('#'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

/// Separa una línea en plantilla (números → `#`) y los números encontrados.
pub fn split_numbers(line: &str) -> (String, Vec<f64>) {
    let mut template = String::new();
    let mut nums = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()))) {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            nums.push(s.parse().unwrap_or(0.0));
            template.push('#');
        } else {
            template.push(chars[i]);
            i += 1;
        }
    }
    (template, nums)
}

/// Suma líneas con la misma plantilla. Orden: primero las que tienen números, por texto.
pub fn aggregate<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<StatTotal> {
    let mut map: BTreeMap<String, StatTotal> = BTreeMap::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (template, nums) = split_numbers(line);
        let e = map.entry(template.clone()).or_insert_with(|| StatTotal { template, values: vec![0.0; nums.len()], count: 0 });
        e.count += 1;
        for (acc, v) in e.values.iter_mut().zip(nums) {
            *acc += v;
        }
    }
    map.into_values().collect()
}

/// Líneas de estadística de los nodos indicados.
pub fn node_lines<'a>(tree: &'a Tree, ids: impl IntoIterator<Item = &'a u32>) -> Vec<&'a str> {
    ids.into_iter()
        .filter_map(|id| tree.get(*id))
        .flat_map(|n| n.stats.iter())
        .flat_map(|s| s.lines())
        .collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Attributes {
    pub strength: u32,
    pub dexterity: u32,
    pub intelligence: u32,
    /// Puntos «+N a un atributo a elegir» (se reparten a gusto del jugador).
    pub free: u32,
}

/// Atributos base de la clase más los que dan los nodos (no incluye objetos ni gemas).
pub fn attributes(class: usize, lines: &[&str]) -> Attributes {
    let mut a = CLASS_BASE.get(class).map_or_else(Attributes::default, |&(_, s, d, i)| Attributes {
        strength: s,
        dexterity: d,
        intelligence: i,
        free: 0,
    });
    for line in lines {
        let (t, nums) = split_numbers(line);
        let Some(&n) = nums.first() else { continue };
        let n = n as u32;
        if !t.starts_with("+# to ") {
            continue;
        }
        if t.contains("any Attribute") {
            a.free += n;
        } else if t.contains("all Attributes") {
            a.strength += n;
            a.dexterity += n;
            a.intelligence += n;
        } else {
            if t.contains("Strength") {
                a.strength += n;
            }
            if t.contains("Dexterity") {
                a.dexterity += n;
            }
            if t.contains("Intelligence") {
                a.intelligence += n;
            }
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suma_numeros_por_plantilla() {
        let r = aggregate(["+10 to maximum Life", "+15 to maximum Life", "5% increased Damage", "Keystone"]);
        let life = r.iter().find(|s| s.template == "+# to maximum Life").unwrap();
        assert_eq!(life.display(), "+25 to maximum Life");
        assert_eq!(life.count, 2);
        let dmg = r.iter().find(|s| s.template.contains("Damage")).unwrap();
        assert_eq!(dmg.display(), "5% increased Damage");
    }

    #[test]
    fn decimales_y_lineas_sin_numero() {
        let r = aggregate(["0.5% of Damage Leeched as Life", "0.5% of Damage Leeched as Life", "Efecto", "Efecto"]);
        assert!(r.iter().any(|s| s.display().starts_with("1% of Damage")));
        assert!(r.iter().any(|s| s.display() == "Efecto  ×2"));
    }

    #[test]
    fn atributos_base_y_nodos() {
        let a = attributes(1, &["+10 to Strength", "+5 to Strength and Intelligence", "+3 to all Attributes", "+5 to any Attribute"]);
        assert_eq!((a.strength, a.dexterity, a.intelligence, a.free), (7 + 10 + 5 + 3, 7 + 3, 15 + 5 + 3, 5));
    }

    #[test]
    fn clases_coinciden_con_el_arbol() {
        let t = Tree::bundled();
        for (i, (name, ..)) in CLASS_BASE.iter().enumerate() {
            assert_eq!(&t.classes[i], name);
        }
    }
}
