use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Ru,
    En,
}

impl Lang {
    pub fn from_tag(tag: &str) -> Option<Self> {
        let tag = tag.trim();
        let end = tag.find(['-', '_', '.', '@']).unwrap_or(tag.len());

        match tag[..end].to_ascii_lowercase().as_str() {
            "ru" => Some(Self::Ru),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    const fn as_u8(self) -> u8 {
        match self {
            Self::Ru => 0,
            Self::En => 1,
        }
    }

    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::En,
            _ => Self::Ru,
        }
    }
}

static LANGUAGE: AtomicU8 = AtomicU8::new(Lang::Ru.as_u8());

pub fn set_language(lang: Lang) {
    LANGUAGE.store(lang.as_u8(), Ordering::Relaxed);
}

pub fn language() -> Lang {
    Lang::from_u8(LANGUAGE.load(Ordering::Relaxed))
}

pub fn pick_language(locales: &[String]) -> Option<Lang> {
    locales.iter().find_map(|tag| Lang::from_tag(tag))
}

pub fn resolve_system_language(locales: &[String]) -> Lang {
    pick_language(locales).unwrap_or(Lang::En)
}

pub fn system_locales() -> Vec<String> {
    sys_locale::get_locales().collect()
}

struct Catalog {
    ru: HashMap<&'static str, &'static str>,
    en: HashMap<&'static str, &'static str>,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

fn catalog() -> &'static Catalog {
    CATALOG.get_or_init(|| Catalog {
        ru: parse(include_str!("locales/ru.json")),
        en: parse(include_str!("locales/en.json")),
    })
}

fn parse(source: &str) -> HashMap<&'static str, &'static str> {
    let entries: HashMap<String, String> =
        serde_json::from_str(source).expect("locale catalog must be a flat JSON object");

    entries
        .into_iter()
        .map(|(key, text)| {
            let key: &'static str = Box::leak(key.into_boxed_str());
            let text: &'static str = Box::leak(text.into_boxed_str());

            (key, text)
        })
        .collect()
}

fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let catalog = catalog();
    let table = match lang {
        Lang::Ru => &catalog.ru,
        Lang::En => &catalog.en,
    };

    table
        .get(key)
        .copied()
        .or_else(|| catalog.ru.get(key).copied())
}

pub fn tr(key: &str) -> &str {
    lookup(language(), key).unwrap_or(key)
}

pub fn trf(key: &str, args: &[&str]) -> String {
    let mut text = tr(key).to_owned();

    // Replace from highest index to lowest so that an argument value
    // containing an earlier placeholder (e.g. `{0}` inside the value for `{1}`)
    // is not accidentally overwritten by a later replacement.
    for (index, arg) in args.iter().enumerate().rev() {
        text = text.replace(&format!("{{{index}}}"), arg);
    }

    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn placeholders(text: &str) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut rest = text;

        while let Some(open) = rest.find('{') {
            rest = &rest[open + 1..];

            let Some(close) = rest.find('}') else {
                break;
            };

            if let Ok(index) = rest[..close].parse::<usize>() {
                found.insert(index);
            }

            rest = &rest[close + 1..];
        }

        found
    }

    fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("read src directory") {
            let path = entry.expect("read src entry").path();

            if path.is_dir() {
                rust_files(&path, files);
            } else if path.extension() == Some(OsStr::new("rs")) {
                files.push(path);
            }
        }
    }

    fn keys_in_source(source: &str) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();

        for prefix in ["tr(", "trf("] {
            let mut search = 0;

            while let Some(offset) = source[search..].find(prefix) {
                let index = search + offset;
                let before = index
                    .checked_sub(1)
                    .and_then(|byte| source.as_bytes().get(byte))
                    .copied();
                let boundary = before.is_none_or(|byte| {
                    !byte.is_ascii_alphanumeric() && byte != b'_' && byte != b'"'
                });

                if boundary {
                    let rest = &source[index + prefix.len()..];
                    let trimmed = rest.trim_start();

                    if let Some(after_quote) = trimmed.strip_prefix('"')
                        && let Some(end) = after_quote.find('"')
                    {
                        keys.insert(after_quote[..end].to_owned());
                    }
                }

                search = index + prefix.len();
            }
        }

        keys
    }

    fn used_keys() -> BTreeSet<String> {
        let mut files = Vec::new();
        rust_files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );

        files
            .into_iter()
            .flat_map(|path| {
                let source = fs::read_to_string(path).expect("read source file");

                keys_in_source(&source)
            })
            .collect()
    }

    fn tags(items: &[&str]) -> Vec<String> {
        items.iter().map(|tag| (*tag).to_owned()).collect()
    }

    #[test]
    fn catalogs_have_the_same_keys() {
        let catalog = catalog();
        let ru: BTreeSet<_> = catalog.ru.keys().copied().collect();
        let en: BTreeSet<_> = catalog.en.keys().copied().collect();

        assert_eq!(ru, en);
    }

    #[test]
    fn placeholders_match_per_key() {
        let catalog = catalog();

        for (key, ru) in &catalog.ru {
            let en = catalog.en.get(key).expect("en catalog must have the key");

            assert_eq!(placeholders(ru), placeholders(en), "key {key}");
        }
    }

    #[test]
    fn used_keys_exist_in_both_catalogs() {
        let catalog = catalog();

        for key in used_keys() {
            assert!(
                catalog.ru.contains_key(key.as_str()),
                "missing ru translation for {key}"
            );
            assert!(
                catalog.en.contains_key(key.as_str()),
                "missing en translation for {key}"
            );
        }
    }

    #[test]
    fn catalog_keys_are_all_used() {
        let used = used_keys();

        for key in catalog().ru.keys() {
            assert!(used.contains(*key), "unused translation key {key}");
        }
    }

    #[test]
    fn unknown_key_returns_the_key() {
        let key = "missing.key";

        assert_eq!(tr(key), key);
    }

    #[test]
    fn tag_matches_primary_subtag() {
        assert_eq!(Lang::from_tag("ru-RU"), Some(Lang::Ru));
        assert_eq!(Lang::from_tag("ru_RU.UTF-8"), Some(Lang::Ru));
        assert_eq!(Lang::from_tag("EN-us"), Some(Lang::En));
        assert_eq!(Lang::from_tag("en"), Some(Lang::En));
        assert_eq!(Lang::from_tag("  ru  "), Some(Lang::Ru));
    }

    #[test]
    fn unknown_tag_is_none() {
        assert_eq!(Lang::from_tag("C"), None);
        assert_eq!(Lang::from_tag("POSIX"), None);
        assert_eq!(Lang::from_tag(""), None);
        assert_eq!(Lang::from_tag("de-DE"), None);
    }

    #[test]
    fn pick_language_uses_preference_order() {
        assert_eq!(pick_language(&tags(&["uk-UA", "ru-RU"])), Some(Lang::Ru));
        assert_eq!(
            pick_language(&tags(&["de-DE", "ru-RU", "en-US"])),
            Some(Lang::Ru)
        );
        assert_eq!(pick_language(&tags(&["de-DE", "zh-Hans-CN"])), None);
        assert_eq!(pick_language(&[]), None);
    }

    #[test]
    fn resolve_system_language_falls_back_to_english() {
        assert_eq!(
            resolve_system_language(&tags(&["de-DE", "zh-Hans-CN"])),
            Lang::En
        );
        assert_eq!(resolve_system_language(&[]), Lang::En);
        assert_eq!(resolve_system_language(&tags(&["ru-RU"])), Lang::Ru);
    }

    #[test]
    fn known_key_resolves_to_a_catalog_entry() {
        let key = "Главное";
        let expected = lookup(language(), key).expect("key must be in the catalog");

        assert!(std::ptr::eq(tr(key), expected));
    }

    #[test]
    fn unknown_owned_key_is_borrowed_from_the_input() {
        let key = String::from("missing.dynamic.key");
        let translated = tr(&key);

        assert_eq!(translated, key);
        assert!(std::ptr::eq(translated, key.as_str()));
    }

    #[test]
    fn tr_output_changes_with_language() {
        set_language(Lang::Ru);
        assert_eq!(tr("Главное"), "Главное");
        set_language(Lang::En);
        assert_eq!(tr("Главное"), "Main");
        set_language(Lang::default());
    }
}
