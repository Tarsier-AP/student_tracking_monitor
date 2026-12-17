use std::fs;
use std::path::Path;

use eframe::egui::ThemePreference;
use serde::{Deserialize, Serialize};

use crate::i18n::{Lang, trf};
use crate::storage::json::write_bytes_atomic;

const SETTINGS_FILE: &str = "settings.json";
const MIN_SCALE: f32 = 0.75;
const MAX_SCALE: f32 = 2.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageSetting {
    Ru,
    En,
    #[default]
    #[serde(other)]
    Auto,
}

impl LanguageSetting {
    pub fn resolve(self, locales: &[String]) -> Lang {
        match self {
            Self::Ru => Lang::Ru,
            Self::En => Lang::En,
            Self::Auto => crate::i18n::resolve_system_language(locales),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeSetting {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: LanguageSetting,
    pub theme: ThemeSetting,
    pub ui_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: LanguageSetting::Auto,
            theme: ThemeSetting::System,
            ui_scale: 1.0,
        }
    }
}

fn normalize_scale(scale: f32) -> f32 {
    if scale.is_nan() {
        1.0
    } else {
        scale.clamp(MIN_SCALE, MAX_SCALE)
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        let mut settings: Self = fs::read(dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();

        settings.ui_scale = normalize_scale(settings.ui_scale);
        settings
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|error| {
            trf(
                "Не удалось создать {0}: {1}",
                &[&dir.display().to_string(), &error.to_string()],
            )
        })?;

        let json = serde_json::to_vec_pretty(self).map_err(|error| {
            trf(
                "Не удалось сериализовать {0}: {1}",
                &[SETTINGS_FILE, &error.to_string()],
            )
        })?;

        let path = dir.join(SETTINGS_FILE);
        write_bytes_atomic(&path, &json).map_err(|error| {
            trf(
                "Не удалось записать {0}: {1}",
                &[&path.display().to_string(), &error.to_string()],
            )
        })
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
            language: LanguageSetting::En,
            theme: ThemeSetting::Dark,
            ui_scale: 1.25,
        };

        settings.save(&dir.0).unwrap();

        assert_eq!(Settings::load(&dir.0), settings);
    }

    #[test]
    fn save_creates_missing_folder() {
        let root = TempDir::new("missing_folder");
        let dir = root.0.join("new_dir");
        let settings = Settings {
            language: LanguageSetting::Ru,
            theme: ThemeSetting::Light,
            ui_scale: 1.0,
        };

        settings.save(&dir).unwrap();

        assert_eq!(Settings::load(&dir), settings);
    }

    #[test]
    fn old_russian_settings_load_as_russian() {
        let dir = TempDir::new("old_ru");
        fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{"language":"ru","theme":"Dark"}"#,
        )
        .unwrap();

        let settings = Settings::load(&dir.0);

        assert_eq!(settings.language, LanguageSetting::Ru);
        assert_eq!(settings.theme, ThemeSetting::Dark);
        assert_eq!(settings.ui_scale, 1.0);
    }

    #[test]
    fn unknown_language_becomes_auto_and_keeps_theme() {
        let dir = TempDir::new("unknown_language");
        fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{"language":"de","theme":"Light"}"#,
        )
        .unwrap();

        let settings = Settings::load(&dir.0);

        assert_eq!(settings.language, LanguageSetting::Auto);
        assert_eq!(settings.theme, ThemeSetting::Light);
    }

    #[test]
    fn ui_scale_is_clamped_on_load() {
        let dir = TempDir::new("scale");
        let load_scale = |value: &str| {
            let json = format!(r#"{{"ui_scale":{value}}}"#);
            fs::write(dir.0.join(SETTINGS_FILE), json).unwrap();
            Settings::load(&dir.0).ui_scale
        };

        assert_eq!(load_scale("0.1"), 0.75);
        assert_eq!(load_scale("5.0"), 2.0);
        assert_eq!(load_scale("1.25"), 1.25);
        assert_eq!(normalize_scale(f32::NAN), 1.0);
    }

    #[test]
    fn language_setting_resolves() {
        let tags = |items: &[&str]| {
            items
                .iter()
                .map(|tag| (*tag).to_owned())
                .collect::<Vec<String>>()
        };

        assert_eq!(LanguageSetting::Ru.resolve(&tags(&["en-US"])), Lang::Ru);
        assert_eq!(LanguageSetting::En.resolve(&tags(&["ru-RU"])), Lang::En);
        assert_eq!(
            LanguageSetting::Auto.resolve(&tags(&["uk-UA", "ru-RU"])),
            Lang::Ru
        );
    }
}
