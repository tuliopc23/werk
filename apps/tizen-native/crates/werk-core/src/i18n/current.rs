//! The language in force, for the text the app draws. Only a whole message the
//! web's catalogs hold is translated, so names and titles stay as they are.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use super::{Locale, SOURCE_LOCALE, is_rtl};

/// The languages offered, by tag and name in themselves.
pub const LANGUAGES: [(&str, &str); 19] = [
    ("ar", "العربية"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("en-GB", "British English"),
    ("es", "Español"),
    ("fr", "Français"),
    ("he", "עברית"),
    ("id", "Indonesia"),
    ("it", "Italiano"),
    ("ms", "Melayu"),
    ("nb", "Norsk bokmål"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("pt-BR", "Português (Brasil)"),
    ("ro", "Română"),
    ("sv", "Svenska"),
    ("tr", "Türkçe"),
    ("zh-Hans", "简体中文"),
];

const CATALOGS: [(&str, &str); 19] = [
    (
        "ar",
        include_str!("../../../../tizen-host/res/locales/ar.json"),
    ),
    (
        "de",
        include_str!("../../../../tizen-host/res/locales/de.json"),
    ),
    (
        "el",
        include_str!("../../../../tizen-host/res/locales/el.json"),
    ),
    (
        "en",
        include_str!("../../../../tizen-host/res/locales/en.json"),
    ),
    (
        "en-GB",
        include_str!("../../../../tizen-host/res/locales/en-GB.json"),
    ),
    (
        "es",
        include_str!("../../../../tizen-host/res/locales/es.json"),
    ),
    (
        "fr",
        include_str!("../../../../tizen-host/res/locales/fr.json"),
    ),
    (
        "he",
        include_str!("../../../../tizen-host/res/locales/he.json"),
    ),
    (
        "id",
        include_str!("../../../../tizen-host/res/locales/id.json"),
    ),
    (
        "it",
        include_str!("../../../../tizen-host/res/locales/it.json"),
    ),
    (
        "ms",
        include_str!("../../../../tizen-host/res/locales/ms.json"),
    ),
    (
        "nb",
        include_str!("../../../../tizen-host/res/locales/nb.json"),
    ),
    (
        "pl",
        include_str!("../../../../tizen-host/res/locales/pl.json"),
    ),
    (
        "pt",
        include_str!("../../../../tizen-host/res/locales/pt.json"),
    ),
    (
        "pt-BR",
        include_str!("../../../../tizen-host/res/locales/pt-BR.json"),
    ),
    (
        "ro",
        include_str!("../../../../tizen-host/res/locales/ro.json"),
    ),
    (
        "sv",
        include_str!("../../../../tizen-host/res/locales/sv.json"),
    ),
    (
        "tr",
        include_str!("../../../../tizen-host/res/locales/tr.json"),
    ),
    (
        "zh-Hans",
        include_str!("../../../../tizen-host/res/locales/zh-Hans.json"),
    ),
];

static CURRENT: RwLock<Option<Arc<Locale>>> = RwLock::new(None);

/// The tag of the language a setting chooses: one the app has, else, on `auto`,
/// the system's.
pub fn chosen(choice: &str, system: &str) -> &'static str {
    let found = |tag: &str| {
        let tag = tag.replace('_', "-").to_lowercase();
        let language = tag.split(['-', '.']).next().unwrap_or_default().to_owned();
        let has = |want: &str| {
            let all = CATALOGS.iter().map(|c| c.0);
            all.into_iter().find(|t| t.to_lowercase() == want)
        };
        has(&tag).or_else(|| has(&language))
    };
    found(choice)
        .or_else(|| found(system))
        .unwrap_or(SOURCE_LOCALE)
}

/// Puts a language in force.
pub fn use_language(tag: &str) {
    let messages = CATALOGS
        .iter()
        .find(|c| c.0 == tag)
        .and_then(|c| serde_json::from_str::<HashMap<String, String>>(c.1).ok());
    let locale = messages.map(|m| Arc::new(Locale::new(tag, m)));
    if let Ok(mut current) = CURRENT.write() {
        *current = locale;
    }
}

fn current() -> Option<Arc<Locale>> {
    CURRENT.read().ok().and_then(|c| c.clone())
}

/// `text` in the language in force, or as it is.
pub fn tr(text: &str) -> String {
    current().map_or_else(|| text.to_owned(), |l| l.t(text))
}

/// As [`tr`] for a message with one value in it, such as `{left} left`.
pub fn tr1(text: &str, name: &str, value: &str) -> String {
    let args = [(name, super::Arg::from(value))];
    current().map_or_else(
        || Locale::source().format(text, &args),
        |l| l.format(text, &args),
    )
}

static TWELVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets how the time of day reads.
pub fn use_clock(twelve: bool) {
    TWELVE.store(twelve, std::sync::atomic::Ordering::Relaxed);
}

/// The `strftime` pattern for a time of day.
pub fn clock_format() -> &'static str {
    if TWELVE.load(std::sync::atomic::Ordering::Relaxed) {
        "%-I:%M %p"
    } else {
        "%H:%M"
    }
}

/// Whether the language in force is written right to left.
pub fn rtl() -> bool {
    current().is_some_and(|l| is_rtl(l.tag()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_beats_the_system_and_both_fall_back_to_english() {
        assert_eq!(chosen("de", "fr_FR.UTF-8"), "de");
        assert_eq!(chosen("auto", "fr_FR.UTF-8"), "fr");
        assert_eq!(chosen("auto", "pt_BR"), "pt-BR");
        assert_eq!(chosen("auto", "xx"), SOURCE_LOCALE);
    }

    #[test]
    fn every_catalog_reads() {
        for (tag, text) in CATALOGS {
            let read = serde_json::from_str::<HashMap<String, String>>(text);
            assert!(read.is_ok(), "{tag}");
        }
    }
}
