//! Caché de respuestas en disco: respeta el límite de peticiones a poe.ninja
//! y permite usar datos antiguos si no hay red.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, key: &str) -> PathBuf {
        let safe: String = key
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
            .collect();
        self.dir.join(format!("{safe}.json"))
    }

    /// Lee la entrada; con `max_age` devuelve `None` si está caducada.
    pub fn read(&self, key: &str, max_age: Option<Duration>) -> Option<String> {
        let path = self.path(key);
        if let Some(max) = max_age {
            let modified = fs::metadata(&path).ok()?.modified().ok()?;
            let age = SystemTime::now().duration_since(modified).unwrap_or_default();
            if age > max {
                return None;
            }
        }
        fs::read_to_string(path).ok()
    }

    pub fn write(&self, key: &str, text: &str) {
        if fs::create_dir_all(&self.dir).is_ok() {
            let _ = fs::write(self.path(key), text);
        }
    }
}

/// Carpeta de datos de la app (`%LOCALAPPDATA%\poe2-companion` o equivalente).
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("poe2-companion")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("poe2c-test-{name}-{}", std::process::id()))
    }

    #[test]
    fn escribe_y_lee() {
        let dir = temp("rw");
        let c = Cache::new(&dir);
        assert!(c.read("a/b c", None).is_none());
        c.write("a/b c", "hola");
        assert_eq!(c.read("a/b c", None).as_deref(), Some("hola"));
        assert_eq!(c.read("a/b c", Some(Duration::from_secs(60))).as_deref(), Some("hola"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn caduca() {
        let dir = temp("ttl");
        let c = Cache::new(&dir);
        c.write("k", "x");
        std::thread::sleep(Duration::from_millis(30));
        assert!(c.read("k", Some(Duration::from_millis(1))).is_none());
        assert!(c.read("k", None).is_some());
        let _ = fs::remove_dir_all(dir);
    }
}
