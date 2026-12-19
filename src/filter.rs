//! Generador de filtro de botín (`.filter`) a partir de un build.
//!
//! Los filtros de botín son la vía oficial de GGG para resaltar objetos: el juego los lee
//! desde `Documentos\My Games\Path of Exile 2`. La app no toca el juego ni lee su memoria.

use crate::stats::Attributes;
use std::fmt::Write;

#[derive(Debug, Clone, Default)]
pub struct Currency {
    pub name: String,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct FilterSpec {
    pub title: String,
    /// Tipos base de los únicos del build.
    pub unique_bases: Vec<(String, String)>,
    /// Divisas con su valor en la moneda primaria; se resaltan las de valor >= `currency_min`.
    pub currencies: Vec<Currency>,
    pub currency_min: f64,
    /// Resaltar bases de armadura para cada atributo marcado (fuerza, destreza, inteligencia).
    pub bases: [bool; 3],
    pub min_item_level: u32,
}

/// Atributos que más pesan en el build (los dos mayores si están cerca, si no solo el mayor).
pub fn main_attributes(a: &Attributes) -> [bool; 3] {
    let v = [a.strength, a.dexterity, a.intelligence];
    let max = *v.iter().max().unwrap_or(&0);
    if max == 0 {
        return [false; 3];
    }
    let mut out = [false; 3];
    for (i, x) in v.iter().enumerate() {
        out[i] = *x * 10 >= max * 7;
    }
    out
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', ""))
}

pub fn generate(spec: &FilterSpec) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "# Filtro generado por poe2-companion para el build: {}", spec.title.replace('\n', " "));
    let _ = writeln!(o, "# Complementario: lo que no coincide se muestra como siempre. Nombres en inglés.");
    let _ = writeln!(o);

    // Cada Show termina el filtrado del objeto; los únicos van primero.
    if !spec.unique_bases.is_empty() {
        let bases: Vec<String> = spec.unique_bases.iter().map(|(_, b)| quote(b)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let names: Vec<&str> = spec.unique_bases.iter().map(|(n, _)| n.as_str()).collect();
        let _ = writeln!(o, "# Únicos del build: {}", names.join(", ").replace('\n', " "));
        let _ = writeln!(o, "Show");
        let _ = writeln!(o, "\tRarity Unique");
        let _ = writeln!(o, "\tBaseType == {}", bases.join(" "));
        o.push_str(STYLE_UNIQUE);
        o.push('\n');
    }

    let mut valuable: Vec<&Currency> = spec.currencies.iter().filter(|c| c.value >= spec.currency_min && !c.name.is_empty()).collect();
    valuable.sort_by(|a, b| b.value.total_cmp(&a.value));
    if !valuable.is_empty() {
        let names: Vec<String> = valuable.iter().map(|c| quote(&c.name)).collect();
        let _ = writeln!(o, "# Divisas valiosas (>= {} en moneda primaria)", spec.currency_min);
        let _ = writeln!(o, "Show");
        let _ = writeln!(o, "\tClass == \"Stackable Currency\"");
        let _ = writeln!(o, "\tBaseType == {}", names.join(" "));
        o.push_str(STYLE_CURRENCY);
        o.push('\n');
    }

    let stat = ["BaseArmour", "BaseEvasion", "BaseEnergyShield"];
    let label = ["fuerza", "destreza", "inteligencia"];
    for i in 0..3 {
        if !spec.bases[i] {
            continue;
        }
        let _ = writeln!(o, "# Bases de {} con nivel alto para craftear", label[i]);
        let _ = writeln!(o, "Show");
        let _ = writeln!(o, "\tItemLevel >= {}", spec.min_item_level);
        let _ = writeln!(o, "\t{} > 0", stat[i]);
        let _ = writeln!(o, "\tRarity Normal Magic Rare");
        let _ = writeln!(o, "\tClass == \"Body Armours\" \"Boots\" \"Gloves\" \"Helmets\"");
        o.push_str(STYLE_BASE);
        o.push('\n');
    }
    o
}

const STYLE_UNIQUE: &str = "\tSetFontSize 45\n\tSetTextColor 255 255 255 255\n\tSetBorderColor 255 255 255 255\n\tSetBackgroundColor 188 96 37 255\n\tPlayAlertSound 1 300\n\tPlayEffect Red\n\tMinimapIcon 0 Red Star\n";
const STYLE_CURRENCY: &str = "\tSetFontSize 42\n\tSetTextColor 0 0 0 255\n\tSetBorderColor 0 0 0 255\n\tSetBackgroundColor 245 139 87 255\n\tPlayAlertSound 2 300\n\tPlayEffect Yellow\n\tMinimapIcon 1 Yellow Diamond\n";
const STYLE_BASE: &str = "\tSetFontSize 40\n\tSetTextColor 0 240 190 255\n\tSetBorderColor 0 240 190 255\n\tSetBackgroundColor 0 75 30 255\n\tMinimapIcon 2 Blue Circle\n";

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> FilterSpec {
        FilterSpec {
            title: "Mi build".into(),
            unique_bases: vec![("Anillo X".into(), "Sapphire Ring".into()), ("Y".into(), "Sapphire Ring".into())],
            currencies: vec![Currency { name: "Divine Orb".into(), value: 100.0 }, Currency { name: "Transmutation".into(), value: 0.01 }],
            currency_min: 1.0,
            bases: [true, false, true],
            min_item_level: 82,
        }
    }

    #[test]
    fn genera_bloques() {
        let f = generate(&spec());
        assert!(f.contains("Rarity Unique\n\tBaseType == \"Sapphire Ring\"\n"));
        assert_eq!(f.matches("\"Sapphire Ring\"").count(), 1, "bases repetidas se agrupan");
        assert!(f.contains("BaseType == \"Divine Orb\"\n"));
        assert!(!f.contains("Transmutation"));
        assert!(f.contains("BaseArmour > 0") && f.contains("BaseEnergyShield > 0") && !f.contains("BaseEvasion"));
        assert!(f.contains("ItemLevel >= 82"));
    }

    #[test]
    fn cada_bloque_empieza_con_show_y_las_lineas_van_con_tabulador() {
        for l in generate(&spec()).lines() {
            assert!(l.is_empty() || l.starts_with('#') || l == "Show" || l.starts_with('\t'), "{l}");
        }
    }

    #[test]
    fn sin_nada_solo_cabecera() {
        let mut s = spec();
        s.unique_bases.clear();
        s.currencies.clear();
        s.bases = [false; 3];
        assert!(!generate(&s).contains("Show"));
    }

    #[test]
    fn atributos_principales() {
        let a = Attributes { strength: 50, dexterity: 12, intelligence: 40, free: 0 };
        assert_eq!(main_attributes(&a), [true, false, true]);
    }

    #[test]
    fn comillas_no_rompen_el_filtro() {
        let mut s = spec();
        s.unique_bases = vec![("N".into(), "Ba\"se".into())];
        assert!(generate(&s).contains("\"Base\""));
    }
}
