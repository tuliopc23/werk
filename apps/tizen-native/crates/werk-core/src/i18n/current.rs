//! The language in force, for the text the app draws. Only a whole message the
//! web's catalogs hold is translated, so names and titles stay as they are.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use super::{Locale, SOURCE_LOCALE};

/// The languages offered, by tag and name in themselves.
pub const LANGUAGES: [(&str, &str); 6] = [
    ("en-GB", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("pt-BR", "Português (Brasil)"),
];

/// The web's translations, from `scripts/compile-locales.mjs`.
const CATALOGS: [(&str, &str); 5] = [
    ("de", include_str!("../../../../locales/web/de.json")),
    ("es", include_str!("../../../../locales/web/es.json")),
    ("fr", include_str!("../../../../locales/web/fr.json")),
    ("it", include_str!("../../../../locales/web/it.json")),
    ("pt-BR", include_str!("../../../../locales/web/pt-BR.json")),
];

/// What the web catalogs lack, from `just translate`.
const EXTRA: [(&str, &str); 5] = [
    ("de", include_str!("../../../../locales/de.json")),
    ("es", include_str!("../../../../locales/es.json")),
    ("fr", include_str!("../../../../locales/fr.json")),
    ("it", include_str!("../../../../locales/it.json")),
    ("pt-BR", include_str!("../../../../locales/pt-BR.json")),
];

static CURRENT: RwLock<Option<Arc<Locale>>> = RwLock::new(None);

/// The tag of the language a setting chooses: one the app has, else, on `auto`,
/// the system's.
pub fn chosen(choice: &str, system: &str) -> &'static str {
    let found = |tag: &str| {
        let tag = tag.replace('_', "-").to_lowercase();
        let language = tag.split(['-', '.']).next().unwrap_or_default().to_owned();
        let all = || LANGUAGES.iter().map(|l| l.0);
        all()
            .find(|t| t.to_lowercase() == tag)
            .or_else(|| all().find(|t| t.to_lowercase().split('-').next() == Some(&language)))
    };
    found(choice)
        .or_else(|| found(system))
        .unwrap_or(SOURCE_LOCALE)
}

static IN_FORCE: RwLock<String> = RwLock::new(String::new());

/// The tag of the language in force, the source's where none was put in.
pub fn tag() -> String {
    let tag = IN_FORCE.read().map(|t| t.clone()).unwrap_or_default();
    if tag.is_empty() {
        SOURCE_LOCALE.to_owned()
    } else {
        tag
    }
}

/// Puts a language in force.
pub fn use_language(tag: &str) {
    // Reading the catalogs costs, and this is asked for on every key press
    // in the settings.
    match IN_FORCE.write() {
        Ok(mut last) if *last != tag => tag.clone_into(&mut last),
        _ => return,
    }
    let read = |all: &[(&str, &str)]| {
        let text = all.iter().find(|c| c.0 == tag)?.1;
        serde_json::from_str::<HashMap<String, String>>(text).ok()
    };
    // The web's own translation wins where both have one.
    let messages = read(&CATALOGS).map(|web| {
        let mut all = read(&EXTRA).unwrap_or_default();
        all.extend(web);
        all
    });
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

/// As [`tr`] for a message with several values in it.
pub fn trn(text: &str, values: &[(&str, &str)]) -> String {
    let args: Vec<_> = values
        .iter()
        .map(|(name, value)| (*name, super::Arg::from(*value)))
        .collect();
    current().map_or_else(
        || Locale::source().format(text, &args),
        |l| l.format(text, &args),
    )
}

/// As [`tr`] for a message that counts `n` under `name`.
pub fn trp(text: &str, name: &str, n: i64) -> String {
    let args = [(name, super::Arg::Int(n))];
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_beats_the_system_and_both_fall_back_to_english() {
        assert_eq!(chosen("de", "fr_FR.UTF-8"), "de");
        assert_eq!(chosen("auto", "fr_FR.UTF-8"), "fr");
        assert_eq!(chosen("auto", "pt_PT"), "pt-BR");
        assert_eq!(chosen("auto", "en_US.UTF-8"), "en-GB");
        assert_eq!(chosen("auto", "xx"), SOURCE_LOCALE);
    }

    #[test]
    fn every_catalog_reads() {
        for (tag, text) in CATALOGS.iter().chain(&EXTRA) {
            let read = serde_json::from_str::<HashMap<String, String>>(text);
            assert!(read.is_ok(), "{tag}");
        }
    }
}
