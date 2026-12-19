//! Checklist de progreso por personaje, guardado en JSON local.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Task {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Character {
    pub name: String,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Checklist {
    pub characters: Vec<Character>,
}

const DEFAULT_TASKS: &[&str] = &[
    "Completar la campaña",
    "Primer mapa del endgame",
    "Alcanzar el nivel 90",
    "Equipar un objeto único",
    "Derrotar a un jefe del endgame",
];

impl Character {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.trim().to_string(),
            tasks: DEFAULT_TASKS
                .iter()
                .map(|t| Task { text: (*t).to_string(), done: false })
                .collect(),
        }
    }

    /// (hechas, total)
    pub fn progress(&self) -> (usize, usize) {
        (self.tasks.iter().filter(|t| t.done).count(), self.tasks.len())
    }

    /// Añade una tarea; ignora textos vacíos. Devuelve si se añadió.
    pub fn add_task(&mut self, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        self.tasks.push(Task { text: text.to_string(), done: false });
        true
    }

    pub fn reset(&mut self) {
        self.tasks.iter_mut().for_each(|t| t.done = false);
    }
}

impl Checklist {
    /// Añade un personaje; rechaza nombres vacíos o repetidos (sin distinguir mayúsculas).
    pub fn add_character(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.characters.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            return false;
        }
        self.characters.push(Character::new(name));
        true
    }

    /// Carga el archivo; si no existe o está corrupto devuelve una checklist vacía.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personajes_y_tareas() {
        let mut c = Checklist::default();
        assert!(c.add_character("  Ranger "));
        assert!(!c.add_character("ranger"));
        assert!(!c.add_character("   "));
        let ch = &mut c.characters[0];
        assert_eq!(ch.name, "Ranger");
        assert_eq!(ch.progress(), (0, 5));
        ch.tasks[0].done = true;
        assert_eq!(ch.progress(), (1, 5));
        assert!(ch.add_task(" Jefe X "));
        assert!(!ch.add_task(""));
        assert_eq!(ch.tasks.last().unwrap().text, "Jefe X");
        ch.reset();
        assert_eq!(ch.progress(), (0, 6));
    }

    #[test]
    fn guarda_y_carga() {
        let dir = std::env::temp_dir().join(format!("poe2c-ck-{}", std::process::id()));
        let path = dir.join("sub").join("checklist.json");
        let mut c = Checklist::default();
        c.add_character("Mago");
        c.characters[0].tasks[1].done = true;
        c.save(&path).unwrap();
        let loaded = Checklist::load(&path);
        assert_eq!(loaded.characters, c.characters);
        fs::write(&path, "no es json").unwrap();
        assert!(Checklist::load(&path).characters.is_empty());
        assert!(Checklist::load(&dir.join("nope.json")).characters.is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
