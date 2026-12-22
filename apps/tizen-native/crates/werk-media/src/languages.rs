//! The languages a track or a setting names, matched as
//! `web/src/lib/languages.ts` does: any code or name of a language is that
//! language, and Brazilian Portuguese and Latin American Spanish are told apart
//! from their parents.

/// The code a setting keeps, the name, and every other way a track names it.
pub const LANGUAGES: [(&str, &str, &str); 34] = [
    ("eng", "English", "en"),
    ("por", "Portuguese", "pt pt-pt"),
    ("pt-BR", "Portuguese (Brazil)", "pob pb"),
    ("spa", "Spanish", "es es-es"),
    ("es-MX", "Latino", "es-419 spn"),
    ("fre", "French", "fr fra"),
    ("ger", "German", "de deu"),
    ("ita", "Italian", "it"),
    ("dut", "Dutch", "nl nld"),
    ("rus", "Russian", "ru"),
    ("jpn", "Japanese", "ja"),
    ("kor", "Korean", "ko"),
    ("chi", "Chinese", "zh zho zht zhe ze"),
    ("ara", "Arabic", "ar"),
    ("hin", "Hindi", "hi"),
    ("tur", "Turkish", "tr"),
    ("pol", "Polish", "pl"),
    ("swe", "Swedish", "sv"),
    ("dan", "Danish", "da"),
    ("nor", "Norwegian", "no nob nb"),
    ("fin", "Finnish", "fi"),
    ("heb", "Hebrew", "he"),
    ("gre", "Greek", "el ell"),
    ("cze", "Czech", "cs ces"),
    ("hun", "Hungarian", "hu"),
    ("rum", "Romanian", "ro ron"),
    ("ukr", "Ukrainian", "uk"),
    ("tha", "Thai", "th"),
    ("vie", "Vietnamese", "vi"),
    ("ind", "Indonesian", "id"),
    ("bul", "Bulgarian", "bg"),
    ("hrv", "Croatian", "hr"),
    ("cat", "Catalan", "ca"),
    ("fil", "Filipino", "tl tgl"),
];

/// Where the list holds the language `tag` names, a region it lacks counting as
/// the language alone.
fn find(tag: &str) -> Option<usize> {
    let tag = tag.trim().replace('_', "-").to_lowercase();
    if tag.is_empty() {
        return None;
    }
    let exact = |said: &str| {
        LANGUAGES.iter().position(|(code, name, others)| {
            code.eq_ignore_ascii_case(said)
                || name.eq_ignore_ascii_case(said)
                || others.split(' ').any(|o| o == said)
        })
    };
    exact(&tag).or_else(|| {
        let base = tag.split('-').next().unwrap_or_default();
        exact(if base == "pt" && tag == "pt-br" {
            "pt-br"
        } else {
            base
        })
    })
}

/// The language's name, else the tag as written.
pub fn name(tag: &str) -> String {
    find(tag).map_or_else(|| tag.to_owned(), |i| LANGUAGES[i].1.to_owned())
}

/// The code a setting keeps for the language `tag` names.
pub fn code(tag: &str) -> String {
    find(tag).map_or_else(|| tag.to_lowercase(), |i| LANGUAGES[i].0.to_owned())
}

/// Whether the tag names a language the list has.
pub fn known(tag: &str) -> bool {
    find(tag).is_some()
}

pub fn same(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    match (find(a), find(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a.eq_ignore_ascii_case(b),
    }
}

/// Whether two tags are one language, whatever the region.
pub fn kin(a: &str, b: &str) -> bool {
    let parent = |tag: &str| match code(tag).as_str() {
        "pt-BR" => "por".to_owned(),
        "es-MX" => "spa".to_owned(),
        other => other.to_owned(),
    };
    !a.is_empty() && !b.is_empty() && parent(a) == parent(b)
}

/// The language of a server's track. The server gives Brazilian and European
/// Portuguese one code, and Latino and Spanish one, so the track's titles tell
/// the region.
pub fn of_track(language: &str, titles: &str) -> String {
    let titles = titles.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| titles.contains(w));
    match code(language).as_str() {
        "por" if has(&["brazil", "brasil", "pt-br", "ptbr", "pt_br"]) => "pt-BR".to_owned(),
        "spa" if has(&["latino", "latin america", "latam", "es-419", "es-mx"]) => {
            "es-MX".to_owned()
        }
        _ => language.to_owned(),
    }
}

/// The first of `items` in the earliest of `codes` that any is in.
pub fn first_in<'a, T>(
    codes: &[String],
    items: &'a [T],
    tag: impl Fn(&T) -> &str,
) -> Option<&'a T> {
    codes
        .iter()
        .find_map(|code| items.iter().find(|item| same(code, tag(item))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_naming_a_language_is_that_language() {
        assert!(same("por", "pt") && same("Portuguese", "pt-PT") && same("ger", "deu"));
        assert!(same("pt-BR", "pob") && same("pt-br", "Portuguese (Brazil)"));
        assert!(!same("pt-BR", "por") && kin("pt-BR", "por") && !kin("por", "spa"));
        assert!(same("en-GB", "eng") && !same("", "") && same("xyz", "XYZ"));
    }

    #[test]
    fn a_tracks_title_tells_the_region_its_code_leaves_out() {
        assert_eq!(of_track("por", "Portuguese (Brazil) - External"), "pt-BR");
        assert_eq!(of_track("por", "Português (Brasil)"), "pt-BR");
        assert_eq!(of_track("por", "Portuguese"), "por");
        assert_eq!(of_track("spa", "Latino"), "es-MX");
    }
}
