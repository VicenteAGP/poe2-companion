//! Equipamiento del build: huecos, objetos y lectura del texto copiado del juego (Ctrl+C).

use crate::stats::split_numbers;
use serde::{Deserialize, Serialize};

/// Huecos de equipamiento (clave guardada, etiqueta).
pub const SLOTS: &[(&str, &str)] = &[
    ("weapon", "Arma"),
    ("offhand", "Mano secundaria"),
    ("helmet", "Casco"),
    ("body", "Armadura"),
    ("gloves", "Guantes"),
    ("boots", "Botas"),
    ("amulet", "Amuleto"),
    ("ring1", "Anillo 1"),
    ("ring2", "Anillo 2"),
    ("belt", "Cinturón"),
];

pub fn slot_label(key: &str) -> &str {
    SLOTS.iter().find(|(k, _)| *k == key).map_or(key, |(_, l)| l)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GearItem {
    pub name: String,
    pub base: String,
    /// Una línea de modificador por entrada, con los rangos ya resueltos.
    pub mods: Vec<String>,
}

/// Sustituye `(a-b)` por su punto medio: `+(20-30) to Strength` → `+25 to Strength`.
pub fn resolve_ranges(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')') else { break };
        let inner = &rest[open + 1..open + close];
        let range = inner.split_once('-').and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)));
        out.push_str(&rest[..open]);
        match range {
            Some((a, b)) => {
                let m = (a + b) / 2.0;
                if (m - m.round()).abs() < 1e-9 {
                    out.push_str(&format!("{}", m.round() as i64));
                } else {
                    out.push_str(&format!("{m:.1}"));
                }
            }
            None => out.push_str(&rest[open..=open + close]),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

const HEADERS: &[&str] = &[
    "item class", "rarity", "requires", "requirements", "item level", "quality", "sockets", "armour:", "evasion rating:",
    "energy shield:", "ward:", "physical damage", "critical", "attacks per second", "reload time", "block chance",
    "limited to", "stack size", "corrupted", "unidentified", "unmodifiable", "note:", "~", "{",
];

fn strip_tag(line: &str) -> &str {
    let l = line.trim();
    for tag in [" (implicit)", " (rune)", " (enchant)", " (crafted)", " (desecrated)", " (fractured)"] {
        if let Some(s) = l.strip_suffix(tag) {
            return s.trim();
        }
    }
    l
}

/// Lee el texto de un objeto copiado con Ctrl+C en el juego. Devuelve `None` si no hay nada útil.
pub fn parse_item_text(text: &str) -> Option<GearItem> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut item = GearItem::default();
    // Nombre y base: las líneas tras «Rarity:» hasta el primer separador.
    if let Some(i) = lines.iter().position(|l| l.to_lowercase().starts_with("rarity")) {
        let head: Vec<&str> = lines[i + 1..].iter().take_while(|l| !l.starts_with("---") && !l.is_empty()).copied().collect();
        match head.as_slice() {
            [n] => item.base = n.to_string(),
            [n, b, ..] => {
                item.name = n.to_string();
                item.base = b.to_string();
            }
            [] => {}
        }
    }
    for l in &lines {
        let low = l.to_lowercase();
        if l.is_empty() || l.starts_with("---") || HEADERS.iter().any(|h| low.starts_with(h)) {
            continue;
        }
        if *l == item.name || *l == item.base {
            continue;
        }
        let l = strip_tag(l);
        // un modificador útil lleva algún número o es una línea de texto corta sin ':'
        if split_numbers(l).1.is_empty() || l.contains(':') {
            continue;
        }
        item.mods.push(resolve_ranges(l));
    }
    if item.name.is_empty() && item.base.is_empty() && item.mods.is_empty() {
        return None;
    }
    if item.name.is_empty() {
        item.name = item.base.clone();
    }
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Item Class: Rings\nRarity: Rare\nDoom Loop\nSapphire Ring\n--------\nRequires: Level 40\n--------\nItem Level: 80\n--------\n+25% to Cold Resistance (implicit)\n--------\n+30 to maximum Life\n+12 to Intelligence\n12% increased Rarity of Items found\n--------\nCorrupted\n";

    #[test]
    fn lee_objeto_copiado() {
        let it = parse_item_text(SAMPLE).unwrap();
        assert_eq!(it.name, "Doom Loop");
        assert_eq!(it.base, "Sapphire Ring");
        assert_eq!(
            it.mods,
            ["+25% to Cold Resistance", "+30 to maximum Life", "+12 to Intelligence", "12% increased Rarity of Items found"]
        );
    }

    #[test]
    fn rangos_se_resuelven_al_punto_medio() {
        assert_eq!(resolve_ranges("+(20-30) to Strength"), "+25 to Strength");
        assert_eq!(resolve_ranges("(1-2)% increased X (see note)"), "1.5% increased X (see note)");
        assert_eq!(resolve_ranges("sin rango"), "sin rango");
    }

    #[test]
    fn texto_vacio_o_inutil() {
        assert!(parse_item_text("").is_none());
        assert!(parse_item_text("----\n----").is_none());
    }

    #[test]
    fn etiquetas_de_huecos() {
        assert_eq!(slot_label("boots"), "Botas");
        assert_eq!(slot_label("zzz"), "zzz");
    }
}
