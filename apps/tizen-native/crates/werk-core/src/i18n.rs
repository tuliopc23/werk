//! The web app's translations, for the native app.
//!
//! `scripts/compile-locales.mjs` turns the web's catalogs into
//! `<res>/locales/<tag>.json`, a flat map of English message to translation
//! (an entry with a context is keyed `context\u{4}message`), and
//! `<res>/locales/locales.json`, the languages and which of them are offered.
//! Messages are the web's own: English text, with ICU placeholders, plurals and
//! selects where a sentence needs them. [`Locale::format`] fills them in.
//!
//! A label with nothing to fill in is written `@tr("English")` in Slint, which
//! its bundled translations answer; everything else comes through here.

pub mod current;
mod message;

use std::collections::HashMap;
use std::path::Path;

use intl_pluralrules::{PluralRuleType, PluralRules};
use serde::Deserialize;
use unic_langid::LanguageIdentifier;

pub use message::Arg;

/// Separates a message's context from the message in a catalog key.
pub const CONTEXT_SEPARATOR: char = '\u{4}';

/// The language the app is written in.
pub const SOURCE_LOCALE: &str = "en-GB";

/// Languages written right to left, as the web lists them.
const RTL: [&str; 11] = [
    "ar", "ckb", "dv", "fa", "he", "ks", "ps", "sd", "ug", "ur", "yi",
];

fn language_of(tag: &str) -> &str {
    tag.split(['-', '_']).next().unwrap_or(tag)
}

/// Whether a language tag is written right to left.
pub fn is_rtl(tag: &str) -> bool {
    let language = language_of(tag).to_ascii_lowercase();
    RTL.contains(&language.as_str())
}

#[derive(Debug, thiserror::Error)]
pub enum LocaleError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("cannot parse {path}: {source}")]
    Parse {
        path: String,
        source: serde_json::Error,
    },
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, LocaleError> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|source| LocaleError::Read {
        path: shown.clone(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| LocaleError::Parse {
        path: shown,
        source,
    })
}

/// The plural rules of a language: its own, else its language's, else English's.
fn plural_rules(tag: &str, kind: PluralRuleType) -> Option<PluralRules> {
    let full = tag.replace('_', "-").parse::<LanguageIdentifier>().ok();
    let candidates = [
        full,
        language_of(tag).parse::<LanguageIdentifier>().ok(),
        "en".parse::<LanguageIdentifier>().ok(),
    ];
    candidates
        .into_iter()
        .flatten()
        .find_map(|id| PluralRules::create(id, kind).ok())
}

/// The app's text in one language.
pub struct Locale {
    tag: String,
    messages: HashMap<String, String>,
    cardinal: Option<PluralRules>,
    ordinal: Option<PluralRules>,
}

impl Locale {
    /// A language with the given messages (English message to translation).
    pub fn new(tag: &str, messages: HashMap<String, String>) -> Self {
        Self {
            tag: tag.to_string(),
            messages,
            cardinal: plural_rules(tag, PluralRuleType::CARDINAL),
            ordinal: plural_rules(tag, PluralRuleType::ORDINAL),
        }
    }

    /// The language the app is written in: every message is its own text.
    pub fn source() -> Self {
        Self::new(SOURCE_LOCALE, HashMap::new())
    }

    /// `res_dir/locales/<tag>.json`.
    pub fn load(res_dir: &Path, tag: &str) -> Result<Self, LocaleError> {
        let messages = read_json(&res_dir.join("locales").join(format!("{tag}.json")))?;
        Ok(Self::new(tag, messages))
    }

    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Whether the language is written right to left.
    pub fn rtl(&self) -> bool {
        is_rtl(&self.tag)
    }

    /// The translation of `id`, or `id`, which is the English.
    pub fn t(&self, id: &str) -> String {
        self.lookup(None, id).to_string()
    }

    /// As [`Self::t`] for a message the web gives a context, such as `"draws"` for `"D"`.
    pub fn t_ctx(&self, context: &str, id: &str) -> String {
        self.lookup(Some(context), id).to_string()
    }

    fn lookup<'a>(&'a self, context: Option<&str>, id: &'a str) -> &'a str {
        let found = match context {
            Some(context) => self
                .messages
                .get(&format!("{context}{CONTEXT_SEPARATOR}{id}")),
            None => self.messages.get(id),
        };
        found.map_or(id, String::as_str)
    }

    /// The message `id`, translated, with `args` filled in.
    ///
    /// Supports `{name}`, `{0}`, `{n, plural, =0 {..} one {..} other {..}}` with
    /// `#` for the number (less any `offset:`), `{x, select, a {..} other {..}}`,
    /// nesting, and ICU's apostrophe quoting. A placeholder with no argument is
    /// left as written. Numbers print as plain digits.
    pub fn format(&self, id: &str, args: &[(&str, Arg)]) -> String {
        message::render(self.lookup(None, id), args, &self.cardinal, &self.ordinal)
    }

    /// As [`Self::format`] for a message the web gives a context.
    pub fn format_ctx(&self, context: &str, id: &str, args: &[(&str, Arg)]) -> String {
        message::render(
            self.lookup(Some(context), id),
            args,
            &self.cardinal,
            &self.ordinal,
        )
    }
}

/// One language in `locales.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LocaleInfo {
    pub tag: String,
    /// The language's name in itself.
    pub name: String,
    pub rtl: bool,
    /// A test language, which the web lists only in development.
    pub pseudo: bool,
    /// Translated enough that the app offers it.
    pub offered: bool,
    pub translated: usize,
    pub total: usize,
    /// What Slint's `select_bundled_translation` takes; empty is the English.
    pub slint: String,
}

/// The languages the app has, as the web decides them.
#[derive(Debug, Clone, Deserialize)]
pub struct Locales {
    pub source: String,
    pub locales: Vec<LocaleInfo>,
}

impl Locales {
    /// `res_dir/locales/locales.json`.
    pub fn load(res_dir: &Path) -> Result<Self, LocaleError> {
        read_json(&res_dir.join("locales").join("locales.json"))
    }

    pub fn get(&self, tag: &str) -> Option<&LocaleInfo> {
        self.locales.iter().find(|l| l.tag == tag)
    }

    /// The languages a picker lists, sorted by name as the web sorts them.
    pub fn offered(&self) -> Vec<&LocaleInfo> {
        let mut list: Vec<_> = self.locales.iter().filter(|l| l.offered).collect();
        list.sort_by_key(|l| l.name.to_lowercase());
        list
    }

    /// The catalog for a language tag: its own, else one in the same language.
    pub fn catalog_for(&self, tag: &str) -> Option<&str> {
        let lower = tag.replace('_', "-").to_lowercase();
        let language = language_of(&lower).to_string();
        let offered = || self.locales.iter().filter(|l| l.offered);
        offered()
            .find(|l| l.tag.to_lowercase() == lower)
            .or_else(|| offered().find(|l| l.tag.to_lowercase() == language))
            .or_else(|| offered().find(|l| language_of(&l.tag).to_lowercase() == language))
            .map(|l| l.tag.as_str())
    }

    /// The first of the system's languages the app has, else the source.
    pub fn system(&self, tags: &[&str]) -> &str {
        tags.iter()
            .find_map(|tag| self.catalog_for(tag))
            .unwrap_or(&self.source)
    }

    /// The language a setting chooses: a language the app has, else (`auto`, or one
    /// it no longer has) the system's.
    pub fn chosen(&self, choice: &str, system_tags: &[&str]) -> &str {
        match self.get(choice) {
            Some(info) => &info.tag,
            None => self.system(system_tags),
        }
    }
}
