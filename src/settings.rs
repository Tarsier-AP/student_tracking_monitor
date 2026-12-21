use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedSettings {
    pub settings: Settings,
    pub warning: Option<SettingsLoadWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsLoadWarning {
    InvalidJson { path: PathBuf, detail: String },
    Read { path: PathBuf, detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsSaveError {
    Blocked(SettingsLoadWarning),
    Write(String),
}

impl SettingsSaveError {
    pub fn message(&self) -> String {
        match self {
            Self::Blocked(warning) => warning.message(),
            Self::Write(error) => error.clone(),
        }
    }
}

impl SettingsLoadWarning {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidJson { path, detail } => trf(
                "Файл настроек {0} повреждён: {1}. Загружены значения по умолчанию; перезапись возможна только после подтверждения в настройках.",
                &[&path.display().to_string(), detail.as_str()],
            ),
            Self::Read { path, detail } => trf(
                "Не удалось прочитать файл настроек {0}: {1}. Загружены значения по умолчанию; перезапись возможна только после подтверждения в настройках.",
                &[&path.display().to_string(), detail.as_str()],
            ),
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

fn read_settings_file(path: &Path) -> Result<Option<Settings>, SettingsLoadWarning> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|error| {
            SettingsLoadWarning::InvalidJson {
                path: path.to_path_buf(),
                detail: error.to_string(),
            }
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(SettingsLoadWarning::Read {
            path: path.to_path_buf(),
            detail: error.to_string(),
        }),
    }
}

fn check_existing_settings_file(path: &Path) -> Result<(), SettingsLoadWarning> {
    match fs::symlink_metadata(path) {
        Ok(_) => read_settings_file(path).map(|_| ()),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(SettingsLoadWarning::Read {
            path: path.to_path_buf(),
            detail: error.to_string(),
        }),
    }
}

fn next_backup_path(path: &Path) -> PathBuf {
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut candidate = path.with_file_name(format!("{file_name}.bak"));
    let mut suffix = 1;

    while fs::symlink_metadata(&candidate).is_ok() {
        candidate = path.with_file_name(format!("{file_name}.bak.{suffix}"));
        suffix += 1;
    }

    candidate
}

impl Settings {
    pub fn load(dir: &Path) -> LoadedSettings {
        let path = dir.join(SETTINGS_FILE);
        let (mut settings, warning) = match read_settings_file(&path) {
            Ok(Some(settings)) => (settings, None),
            Ok(None) => (Self::default(), None),
            Err(warning) => (Self::default(), Some(warning)),
        };

        settings.ui_scale = normalize_scale(settings.ui_scale);
        LoadedSettings { settings, warning }
    }

    pub fn save(&self, dir: &Path) -> Result<(), SettingsSaveError> {
        let path = dir.join(SETTINGS_FILE);

        if let Err(warning) = check_existing_settings_file(&path) {
            return Err(SettingsSaveError::Blocked(warning));
        }

        fs::create_dir_all(dir).map_err(|error| {
            SettingsSaveError::Write(trf(
                "Не удалось создать {0}: {1}",
                &[&dir.display().to_string(), &error.to_string()],
            ))
        })?;

        let json = serde_json::to_vec_pretty(self).map_err(|error| {
            SettingsSaveError::Write(trf(
                "Не удалось сериализовать {0}: {1}",
                &[SETTINGS_FILE, &error.to_string()],
            ))
        })?;

        write_bytes_atomic(&path, &json).map_err(|error| {
            SettingsSaveError::Write(trf(
                "Не удалось записать {0}: {1}",
                &[&path.display().to_string(), &error.to_string()],
            ))
        })
    }

    pub fn replace_corrupt(&self, dir: &Path) -> Result<(), SettingsSaveError> {
        let path = dir.join(SETTINGS_FILE);
        let backup = match fs::symlink_metadata(&path) {
            Ok(_) => {
                let backup = next_backup_path(&path);
                fs::rename(&path, &backup).map_err(|error| {
                    SettingsSaveError::Write(trf(
                        "Не удалось переименовать {0}: {1}",
                        &[&path.display().to_string(), &error.to_string()],
                    ))
                })?;
                Some(backup)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(SettingsSaveError::Write(trf(
                    "Не удалось прочитать {0}: {1}",
                    &[&path.display().to_string(), &error.to_string()],
                )));
            }
        };

        match self.save(dir) {
            Ok(()) => Ok(()),
            Err(error) => {
                if let Some(backup) = backup
                    && let Err(restore_error) = fs::rename(&backup, &path)
                {
                    return Err(SettingsSaveError::Write(format!(
                        "{} {}",
                        error.message(),
                        trf(
                            "Не удалось переименовать {0}: {1}",
                            &[&backup.display().to_string(), &restore_error.to_string(),],
                        )
                    )));
                }
                Err(error)
            }
        }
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
    fn missing_file_returns_defaults_without_warning() {
        let dir = TempDir::new("missing");
        let loaded = Settings::load(&dir.0);

        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.warning.is_none());
    }

    #[test]
    fn corrupt_file_returns_defaults_with_warning_without_overwriting() {
        let dir = TempDir::new("corrupt");
        let path = dir.0.join(SETTINGS_FILE);

        fs::write(&path, "{ not json").unwrap();

        let loaded = Settings::load(&dir.0);

        assert_eq!(loaded.settings, Settings::default());
        assert!(matches!(
            loaded.warning,
            Some(SettingsLoadWarning::InvalidJson { .. })
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn corrupt_file_stays_until_explicit_recovery_and_backup_is_kept() {
        let dir = TempDir::new("corrupt_recovery");
        let path = dir.0.join(SETTINGS_FILE);

        fs::write(&path, "{ not json").unwrap();
        let mut loaded = Settings::load(&dir.0);
        loaded.settings.theme = ThemeSetting::Dark;

        assert!(matches!(
            loaded.settings.save(&dir.0),
            Err(SettingsSaveError::Blocked(
                SettingsLoadWarning::InvalidJson { .. }
            ))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");

        loaded.settings.replace_corrupt(&dir.0).unwrap();

        assert_eq!(
            fs::read_to_string(dir.0.join("settings.json.bak")).unwrap(),
            "{ not json"
        );
        let reloaded = Settings::load(&dir.0);
        assert!(reloaded.warning.is_none());
        assert_eq!(reloaded.settings.theme, ThemeSetting::Dark);
    }

    #[test]
    fn read_io_error_is_reported_distinctly_from_missing() {
        let dir = TempDir::new("read_io_error");
        fs::create_dir(dir.0.join(SETTINGS_FILE)).unwrap();

        let loaded = Settings::load(&dir.0);

        assert_eq!(loaded.settings, Settings::default());
        assert!(matches!(
            loaded.warning,
            Some(SettingsLoadWarning::Read { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn read_permission_error_is_reported_distinctly_from_missing() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new("read_permission");
        let path = dir.0.join(SETTINGS_FILE);
        fs::write(&path, r#"{"language":"en"}"#).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();

        let loaded = Settings::load(&dir.0);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        if loaded.warning.is_none() {
            // Privileged environments may bypass file read permissions.
            assert_eq!(loaded.settings.language, LanguageSetting::En);
            return;
        }

        assert_eq!(loaded.settings, Settings::default());
        assert!(matches!(
            loaded.warning,
            Some(SettingsLoadWarning::Read { .. })
        ));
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
        let loaded = Settings::load(&dir.0);

        assert!(loaded.warning.is_none());
        assert_eq!(loaded.settings, settings);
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

        let loaded = Settings::load(&dir);
        assert!(loaded.warning.is_none());
        assert_eq!(loaded.settings, settings);
    }

    #[test]
    fn old_russian_settings_load_as_russian() {
        let dir = TempDir::new("old_ru");
        fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{"language":"ru","theme":"Dark"}"#,
        )
        .unwrap();

        let settings = Settings::load(&dir.0).settings;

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

        let settings = Settings::load(&dir.0).settings;

        assert_eq!(settings.language, LanguageSetting::Auto);
        assert_eq!(settings.theme, ThemeSetting::Light);
    }

    #[test]
    fn ui_scale_is_clamped_on_load() {
        let dir = TempDir::new("scale");
        let load_scale = |value: &str| {
            let json = format!(r#"{{"ui_scale":{value}}}"#);
            fs::write(dir.0.join(SETTINGS_FILE), json).unwrap();
            Settings::load(&dir.0).settings.ui_scale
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
