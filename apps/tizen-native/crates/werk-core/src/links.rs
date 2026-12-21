//! Something pasted into search to play on its own, outside any title: what
//! the web app's `lib/playback/links.ts` tells apart, as far as a TV plays it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// A stream or YouTube address.
    Play(String),
    /// A link this TV can't play, and why.
    Refused(&'static str),
}

const TORRENT: &str = "This TV can't play torrents.";

/// What the text is; `None` when it is just words to search for.
pub fn parse(text: &str) -> Option<Link> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let hex_hash = text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit());
    if hex_hash || lower.starts_with("magnet:?") {
        return Some(Link::Refused(TORRENT));
    }
    if !(lower.starts_with("http://") || lower.starts_with("https://")) || text.contains(' ') {
        return None;
    }
    let path = lower.split(['?', '#']).next().unwrap_or_default();
    if path.ends_with(".nzb") || path.ends_with("/getnzb") || lower.contains("t=get") {
        return Some(Link::Refused("NZB links can't play in the app yet."));
    }
    if path.ends_with(".torrent") {
        return Some(Link::Refused(TORRENT));
    }
    Some(Link::Play(text.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_links_from_words() {
        assert_eq!(parse("dune part two"), None);
        assert_eq!(parse("http is a protocol"), None);
        let stream = "https://host/a%20film.mkv?k=1";
        assert_eq!(
            parse(&format!(" {stream} ")),
            Some(Link::Play(stream.into()))
        );
        for torrent in [
            "magnet:?xt=urn:btih:abc",
            "0123456789012345678901234567890123456789",
            "https://host/x.torrent",
        ] {
            assert_eq!(parse(torrent), Some(Link::Refused(TORRENT)), "{torrent}");
        }
        for nzb in [
            "https://i/x.nzb",
            "https://i/getnzb?id=1",
            "https://i/api?t=get&id=1",
        ] {
            assert!(matches!(parse(nzb), Some(Link::Refused(_))), "{nzb}");
        }
    }
}
