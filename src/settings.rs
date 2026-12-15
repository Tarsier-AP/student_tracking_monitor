use std::fs;
use std::path::Path;

use eframe::egui::ThemePreference;
use serde::{Deserialize, Serialize};

use crate::storage::json::write_bytes_atomic;

const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeSetting {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub theme: ThemeSetting,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::from("ru"),
            theme: ThemeSetting::System,
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|error| {
            format!("Не удалось создать папку данных {}: {error}", dir.display())
        })?;

        let json = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Не удалось сериализовать настройки: {error}"))?;

        write_bytes_atomic(&dir.join(SETTINGS_FILE), &json)
            .map_err(|error| format!("Не удалось сохранить настройки: {error}"))
    }
}

impl From<ThemeSetting> for ThemePreference {
    fn from(theme: ThemeSetting) -> Self {
        match theme {
            ThemeSetting::System => Self::System,
            ThemeSetting::Dark => Self::Dark,
            ThemeSetting::Light => Self::Light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "classroom_manager_settings_{name}_{}_{}",
                std::process::id(),
                TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
            ));

            fs::create_dir_all(&path).unwrap();

            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_file_returns_defaults() {
        let dir = TempDir::new("missing");

        assert_eq!(Settings::load(&dir.0), Settings::default());
    }

    #[test]
    fn corrupt_file_returns_defaults_without_overwriting() {
        let dir = TempDir::new("corrupt");
        let path = dir.0.join(SETTINGS_FILE);

        fs::write(&path, "{ not json").unwrap();

        assert_eq!(Settings::load(&dir.0), Settings::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn round_trip() {
        let dir = TempDir::new("round_trip");
        let settings = Settings {
            language: String::from("en"),
            theme: ThemeSetting::Dark,
        };

        settings.save(&dir.0).unwrap();

        assert_eq!(Settings::load(&dir.0), settings);
    }

    #[test]
    fn save_creates_missing_folder() {
        let root = TempDir::new("missing_folder");
        let dir = root.0.join("new_dir");
        let settings = Settings {
            language: String::from("ru"),
            theme: ThemeSetting::Light,
        };

        settings.save(&dir).unwrap();

        assert_eq!(Settings::load(&dir), settings);
    }
}
