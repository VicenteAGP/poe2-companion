//! Cliente de la API pública de economía de poe.ninja para Path of Exile 2.
//!
//! Sigue sus pautas: User-Agent descriptivo, caché local y sin sondeo rápido.

use crate::cache::Cache;
use crate::models::{ExchangeResponse, League, StashResponse};
use serde::de::DeserializeOwned;
use std::time::Duration;

const BASE: &str = "https://poe.ninja/poe2/api/economy";
const USER_AGENT: &str = "poe2-companion/0.1 (+https://github.com/VicenteAGP/poe2-companion)";
/// Los datos de PoE 2 se refrescan aproximadamente cada hora.
pub const CACHE_TTL: Duration = Duration::from_secs(10 * 60);

/// (valor de la API, etiqueta en español)
pub const EXCHANGE_TYPES: &[(&str, &str)] = &[
    ("Currency", "Divisas"),
    ("Fragments", "Fragmentos"),
    ("Abyss", "Huesos abisales"),
    ("UncutGems", "Gemas sin tallar"),
    ("LineageSupportGems", "Gemas linaje"),
    ("Essences", "Esencias"),
    ("SoulCores", "Núcleos de alma"),
    ("Idols", "Ídolos"),
    ("Runes", "Runas"),
    ("Ritual", "Presagios"),
    ("Expedition", "Expedición"),
    ("Delirium", "Emociones"),
    ("Breach", "Catalizadores"),
    ("Verisium", "Verisium"),
    ("Forgemarks", "Marcas"),
];

pub const STASH_TYPES: &[(&str, &str)] = &[
    ("UniqueWeapons", "Armas"),
    ("UniqueArmours", "Armaduras"),
    ("UniqueAccessories", "Accesorios"),
    ("UniqueFlasks", "Frascos"),
    ("UniqueCharms", "Amuletos de bolsillo"),
    ("UniqueJewels", "Joyas"),
    ("UniqueSanctumRelics", "Reliquias"),
    ("UniqueTablets", "Tablillas"),
];

pub struct Client {
    agent: ureq::Agent,
    cache: Cache,
}

impl Client {
    pub fn new(cache: Cache) -> Self {
        let agent = ureq::AgentBuilder::new()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build();
        Self { agent, cache }
    }

    /// Descarga con caché; si falla la red, usa datos antiguos si existen.
    fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T, String> {
        let key = format!(
            "{path}-{}",
            query.iter().map(|(_, v)| *v).collect::<Vec<_>>().join("-")
        );
        if let Some(text) = self.cache.read(&key, Some(CACHE_TTL)) {
            if let Ok(v) = serde_json::from_str(&text) {
                return Ok(v);
            }
        }
        let mut req = self.agent.get(&format!("{BASE}/{path}"));
        for (k, v) in query {
            req = req.query(k, v);
        }
        match req.call().map_err(|e| e.to_string()).and_then(|r| r.into_string().map_err(|e| e.to_string())) {
            Ok(text) => {
                let parsed = serde_json::from_str(&text).map_err(|e| format!("respuesta inválida: {e}"))?;
                self.cache.write(&key, &text);
                Ok(parsed)
            }
            Err(err) => {
                if let Some(text) = self.cache.read(&key, None) {
                    if let Ok(v) = serde_json::from_str(&text) {
                        return Ok(v);
                    }
                }
                Err(format!("sin conexión con poe.ninja ({err})"))
            }
        }
    }

    pub fn leagues(&self) -> Result<Vec<League>, String> {
        self.get("leagues", &[])
    }

    pub fn exchange(&self, league: &str, kind: &str) -> Result<ExchangeResponse, String> {
        self.get("exchange/current/overview", &[("league", league), ("type", kind)])
    }

    pub fn stash(&self, league: &str, kind: &str) -> Result<StashResponse, String> {
        self.get("stash/current/item/overview", &[("league", league), ("type", kind)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorias_sin_duplicados() {
        for list in [EXCHANGE_TYPES, STASH_TYPES] {
            let mut ids: Vec<_> = list.iter().map(|(id, _)| *id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), list.len());
        }
    }

    #[test]
    fn usa_cache_sin_red() {
        let dir = std::env::temp_dir().join(format!("poe2c-api-{}", std::process::id()));
        let cache = Cache::new(&dir);
        cache.write("leagues-", r#"[{"id":"Standard","name":"Standard"}]"#);
        let client = Client::new(cache);
        let leagues = client.leagues().unwrap();
        assert_eq!(leagues[0].id, "Standard");
        let _ = std::fs::remove_dir_all(dir);
    }
}
