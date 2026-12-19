//! Calculadora de divisas y costes de crafteo.

use crate::models::ExchangeResponse;
use std::collections::HashMap;

/// Tabla de precios: valor de cada divisa expresado en la divisa primaria.
#[derive(Debug, Clone, Default)]
pub struct PriceTable {
    primary: String,
    values: HashMap<String, f64>,
    names: HashMap<String, String>,
}

impl PriceTable {
    pub fn from_exchange(r: &ExchangeResponse) -> Self {
        let mut values = HashMap::new();
        let mut names = HashMap::new();
        for l in &r.lines {
            if l.primary_value > 0.0 {
                values.insert(l.id.clone(), l.primary_value);
                names.insert(l.id.clone(), r.name_of(&l.id));
            }
        }
        if !r.core.primary.is_empty() {
            values.insert(r.core.primary.clone(), 1.0);
            names.insert(r.core.primary.clone(), r.name_of(&r.core.primary));
        }
        Self { primary: r.core.primary.clone(), values, names }
    }

    pub fn primary(&self) -> &str {
        &self.primary
    }

    pub fn value_of(&self, id: &str) -> Option<f64> {
        self.values.get(id).copied()
    }

    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.names.get(id).map(String::as_str).unwrap_or(id)
    }

    /// Ids ordenados de mayor a menor valor.
    pub fn ids_by_value(&self) -> Vec<String> {
        let mut ids: Vec<_> = self.values.keys().cloned().collect();
        ids.sort_by(|a, b| self.values[b].total_cmp(&self.values[a]).then(a.cmp(b)));
        ids
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn convert(&self, amount: f64, from: &str, to: &str) -> Option<f64> {
        let (f, t) = (self.value_of(from)?, self.value_of(to)?);
        Some(amount * f / t)
    }
}

/// Intentos esperados para un éxito con probabilidad `p` (0–1).
pub fn expected_attempts(p: f64) -> Option<f64> {
    (p > 0.0 && p <= 1.0).then(|| 1.0 / p)
}

/// Intentos necesarios para tener `confidence` (0–1) de probabilidad de éxito.
pub fn attempts_for_confidence(p: f64, confidence: f64) -> Option<u64> {
    if !(p > 0.0 && p <= 1.0 && confidence > 0.0 && confidence < 1.0) {
        return None;
    }
    if p == 1.0 {
        return Some(1);
    }
    Some(((1.0 - confidence).ln() / (1.0 - p).ln()).ceil() as u64)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CraftEstimate {
    pub expected_attempts: f64,
    pub expected_cost: f64,
    pub attempts_90: u64,
    pub cost_90: f64,
}

/// Coste de un crafteo repetible: `unit_cost` por intento y `p` de éxito.
pub fn craft_estimate(unit_cost: f64, p: f64) -> Option<CraftEstimate> {
    let expected = expected_attempts(p)?;
    let n90 = attempts_for_confidence(p, 0.9)?;
    Some(CraftEstimate {
        expected_attempts: expected,
        expected_cost: expected * unit_cost,
        attempts_90: n90,
        cost_90: n90 as f64 * unit_cost,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> PriceTable {
        let json = r#"{"core":{"primary":"divine","rates":{"exalted":20.0}},
            "lines":[{"id":"exalted","primaryValue":0.05},{"id":"chaos","primaryValue":0.2},{"id":"zero","primaryValue":0}],
            "items":[{"id":"exalted","name":"Exalted Orb"},{"id":"divine","name":"Divine Orb"}]}"#;
        PriceTable::from_exchange(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn convierte_divisas() {
        let t = table();
        assert_eq!(t.primary(), "divine");
        assert!((t.convert(1.0, "divine", "exalted").unwrap() - 20.0).abs() < 1e-9);
        assert!((t.convert(2.0, "chaos", "exalted").unwrap() - 8.0).abs() < 1e-9);
        assert!(t.convert(1.0, "divine", "nada").is_none());
        assert!(t.value_of("zero").is_none());
        assert_eq!(t.name("exalted"), "Exalted Orb");
        assert_eq!(t.ids_by_value()[0], "divine");
    }

    #[test]
    fn intentos_esperados() {
        assert_eq!(expected_attempts(0.25), Some(4.0));
        assert!(expected_attempts(0.0).is_none());
        assert!(expected_attempts(1.5).is_none());
    }

    #[test]
    fn intentos_con_confianza() {
        // 1 - 0.5^4 = 0.9375 >= 0.9 y 1 - 0.5^3 = 0.875 < 0.9
        assert_eq!(attempts_for_confidence(0.5, 0.9), Some(4));
        assert_eq!(attempts_for_confidence(1.0, 0.9), Some(1));
        assert!(attempts_for_confidence(0.5, 1.0).is_none());
        assert!(attempts_for_confidence(0.0, 0.9).is_none());
    }

    #[test]
    fn estimacion_de_crafteo() {
        let e = craft_estimate(3.0, 0.5).unwrap();
        assert_eq!(e.expected_attempts, 2.0);
        assert_eq!(e.expected_cost, 6.0);
        assert_eq!(e.attempts_90, 4);
        assert_eq!(e.cost_90, 12.0);
        assert!(craft_estimate(3.0, 0.0).is_none());
    }
}
