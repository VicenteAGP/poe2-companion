//! Modelos de las respuestas de la API de economía de poe.ninja (PoE 2).

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct League {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CoreItem {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Core {
    #[serde(default)]
    pub items: Vec<CoreItem>,
    /// Cuántas unidades de cada divisa equivalen a 1 de la divisa primaria.
    #[serde(default)]
    pub rates: HashMap<String, f64>,
    #[serde(default)]
    pub primary: String,
    #[serde(default)]
    pub secondary: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sparkline {
    #[serde(default)]
    pub total_change: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeLine {
    pub id: String,
    #[serde(default)]
    pub primary_value: f64,
    #[serde(default)]
    pub volume_primary_value: f64,
    #[serde(default)]
    pub sparkline: Option<Sparkline>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ExchangeResponse {
    #[serde(default)]
    pub core: Core,
    #[serde(default)]
    pub lines: Vec<ExchangeLine>,
    #[serde(default)]
    pub items: Vec<CoreItem>,
}

impl ExchangeResponse {
    /// Nombre legible de una divisa (cae al id si no hay metadatos).
    pub fn name_of(&self, id: &str) -> String {
        self.items
            .iter()
            .chain(self.core.items.iter())
            .find(|i| i.id == id)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| id.to_string())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Modifier {
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StashLine {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base_type: String,
    #[serde(default)]
    pub primary_value: f64,
    #[serde(default)]
    pub listing_count: Option<u32>,
    #[serde(default)]
    pub level_required: Option<u32>,
    #[serde(default)]
    pub corrupted: bool,
    #[serde(default, alias = "sparkLine")]
    pub spark_line: Option<Sparkline>,
    #[serde(default)]
    pub implicit_modifiers: Vec<Modifier>,
    #[serde(default)]
    pub explicit_modifiers: Vec<Modifier>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StashResponse {
    #[serde(default)]
    pub core: Core,
    #[serde(default)]
    pub lines: Vec<StashLine>,
}

/// Quita el marcado `[Id|Texto]` / `[Texto]` de los modificadores de poe.ninja.
pub fn clean_mod_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '[' {
            out.push(c);
            continue;
        }
        let mut inner = String::new();
        let mut closed = false;
        for n in chars.by_ref() {
            if n == ']' {
                closed = true;
                break;
            }
            inner.push(n);
        }
        if closed {
            out.push_str(inner.rsplit('|').next().unwrap_or(&inner));
        } else {
            out.push('[');
            out.push_str(&inner);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpia_marcado() {
        assert_eq!(clean_mod_text("Legacy of [LegacyOfAmethyst|Amethyst]"), "Legacy of Amethyst");
        assert_eq!(clean_mod_text("20% of [Flask] Recovery"), "20% of Flask Recovery");
        assert_eq!(clean_mod_text("sin marcado"), "sin marcado");
        assert_eq!(clean_mod_text("roto [abc"), "roto [abc");
    }

    #[test]
    fn parsea_exchange() {
        let json = r#"{"core":{"items":[{"id":"divine","name":"Divine Orb"}],
            "rates":{"exalted":23.5},"primary":"divine","secondary":"exalted"},
            "lines":[{"id":"exalted","primaryValue":0.04,"volumePrimaryValue":2.5,
            "sparkline":{"totalChange":-36.6,"data":[null,1]}}],
            "items":[{"id":"exalted","name":"Exalted Orb"}]}"#;
        let r: ExchangeResponse = serde_json::from_str(json).unwrap();
        assert_eq!(r.core.primary, "divine");
        assert_eq!(r.lines[0].sparkline.as_ref().unwrap().total_change, Some(-36.6));
        assert_eq!(r.name_of("exalted"), "Exalted Orb");
        assert_eq!(r.name_of("divine"), "Divine Orb");
        assert_eq!(r.name_of("zzz"), "zzz");
    }

    #[test]
    fn parsea_stash_con_campos_opcionales() {
        let json = r#"{"core":{"primary":"divine"},"lines":[{"name":"Mageblood","baseType":"Utility Belt",
            "primaryValue":404.0,"listingCount":1352,"sparkLine":{"totalChange":12.5},
            "explicitModifiers":[{"text":"x"}]},{"name":"Vacío"}]}"#;
        let r: StashResponse = serde_json::from_str(json).unwrap();
        assert_eq!(r.lines.len(), 2);
        assert_eq!(r.lines[0].listing_count, Some(1352));
        assert_eq!(r.lines[1].primary_value, 0.0);
    }
}
