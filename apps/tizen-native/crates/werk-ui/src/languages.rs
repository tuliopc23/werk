//! Which tracks the player's lists show: the viewer's languages, the rest
//! behind "More languages".

pub use werk_media::languages::{LANGUAGES, name, same};
use werk_media::languages::{kin, known};

/// Whether a track in `language` is one to list for someone who reads `mine`:
/// theirs, or one whose language can't be told.
pub fn listed(language: &str, mine: &[String]) -> bool {
    !known(language) || mine.is_empty() || mine.iter().any(|m| kin(m, language))
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn only_the_readers_languages_and_the_unknown_are_listed() {
        let mine = ["pt-BR".to_owned()];
        assert!(listed("pt-BR", &mine) && listed("por", &mine) && listed("und", &mine));
        assert!(!listed("rus", &mine) && !listed("ukr", &mine) && listed("rus", &[]));
    }
}
