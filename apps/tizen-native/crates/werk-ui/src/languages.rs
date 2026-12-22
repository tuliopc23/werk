//! The languages offered for audio and subtitles: the three-letter code the
//! server keeps, the two-letter one, and the name.

pub const LANGUAGES: [(&str, &str, &str); 30] = [
    ("eng", "en", "English"),
    ("por", "pt", "Portuguese"),
    ("spa", "es", "Spanish"),
    ("fre", "fr", "French"),
    ("ger", "de", "German"),
    ("ita", "it", "Italian"),
    ("dut", "nl", "Dutch"),
    ("rus", "ru", "Russian"),
    ("jpn", "ja", "Japanese"),
    ("kor", "ko", "Korean"),
    ("chi", "zh", "Chinese"),
    ("ara", "ar", "Arabic"),
    ("hin", "hi", "Hindi"),
    ("tur", "tr", "Turkish"),
    ("pol", "pl", "Polish"),
    ("swe", "sv", "Swedish"),
    ("dan", "da", "Danish"),
    ("nor", "no", "Norwegian"),
    ("fin", "fi", "Finnish"),
    ("heb", "he", "Hebrew"),
    ("gre", "el", "Greek"),
    ("cze", "cs", "Czech"),
    ("hun", "hu", "Hungarian"),
    ("rum", "ro", "Romanian"),
    ("ukr", "uk", "Ukrainian"),
    ("tha", "th", "Thai"),
    ("vie", "vi", "Vietnamese"),
    ("ind", "id", "Indonesian"),
    ("bul", "bg", "Bulgarian"),
    ("hrv", "hr", "Croatian"),
];

/// Whether a track named `label` is one to list for someone who reads
/// `mine`: theirs, or one whose language can't be told.
pub fn listed(label: &str, mine: &[String]) -> bool {
    let said = name(label.split([' ', '(']).next().unwrap_or_default());
    let known = LANGUAGES.iter().any(|l| l.2 == said);
    !known || mine.is_empty() || mine.iter().any(|m| name(m) == said)
}

/// The name of a language a track gives only the code of.
pub fn name(code: &str) -> String {
    let code_lower = code.to_ascii_lowercase();
    LANGUAGES
        .iter()
        .find(|(three, two, _)| *three == code_lower || *two == code_lower)
        .map_or_else(|| code.to_owned(), |l| l.2.to_owned())
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn only_the_readers_languages_and_the_unknown_are_listed() {
        let mine = ["por".to_owned()];
        assert!(listed("pt", &mine) && listed("por (SDH)", &mine) && listed("Signs", &mine));
        assert!(!listed("eng", &mine) && listed("eng", &[]));
    }
}
