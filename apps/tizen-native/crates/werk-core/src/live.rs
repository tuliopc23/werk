//! Live channels listed more than once: the same channel in other qualities
//! or from other sources, which the screen shows as one and the player falls
//! back on.

/// What a channel's name says once its quality is left out.
fn key(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .filter(|w| !matches!(*w, "sd" | "hd" | "fhd" | "uhd" | "4k"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The feeds of each channel, as indexes into `names`, in the order the
/// channels are listed. A channel with no name stands alone.
pub fn feeds<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    for (i, name) in names.into_iter().enumerate() {
        let key = key(name);
        let at = if key.is_empty() {
            groups.len()
        } else {
            *seen.entry(key).or_insert(groups.len())
        };
        match groups.get_mut(at) {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups
}

/// A raw playlist name as the web app shows it: the name without its region
/// prefix and feed words, and those as a short line of their own.
pub fn channel_meta(raw: &str) -> (String, String) {
    const QUALITY: [&str; 15] = [
        "4K", "UHD", "FHD", "HD", "SD", "RAW", "HEVC", "H265", "MULTI", "HDR", "DOLBY", "50FPS",
        "60FPS", "1080P", "720P",
    ];
    let original = raw.trim();
    let mut rest = original;
    let mut tags: Vec<String> = Vec::new();
    let inner = original.trim_start_matches(['[', '(']);
    let code: String = inner.chars().take(2).collect();
    if code.len() == 2 && code.chars().all(|c| c.is_ascii_uppercase()) {
        let after = inner[2..].trim_start();
        if let Some(after) = after.strip_prefix([']', ')', ':', '|'])
            && after.starts_with(char::is_whitespace)
        {
            tags.push(code);
            rest = after;
        }
    }
    let mut badges = 0;
    let mut words = Vec::new();
    for word in rest.split(|c: char| c.is_whitespace() || "()[]".contains(c)) {
        let mut upper = word.to_uppercase();
        if upper == "H.265" {
            upper = "H265".into();
        }
        if QUALITY.contains(&upper.as_str()) {
            let tag = if upper == "H265" {
                "HEVC".into()
            } else {
                upper
            };
            if badges < 3 && !tags.contains(&tag) {
                badges += 1;
                tags.push(tag);
            }
        } else if !word.is_empty() {
            words.push(word);
        }
    }
    let name = words.join(" ");
    let name = name.trim_end_matches([' ', '-', '|', '/', ':']);
    let name = if name.is_empty() { original } else { name };
    (name.to_owned(), tags.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualities_are_one_channel_and_keep_their_order() {
        let names = ["One HD", "Two", "one 4K", "", "", "ONE"];
        assert_eq!(feeds(names), vec![vec![0, 2, 5], vec![1], vec![3], vec![4]]);
    }

    #[test]
    fn a_playlist_name_is_cleaned_of_region_and_feed_words() {
        let meta = |raw| {
            let (name, tags) = channel_meta(raw);
            format!("{name}|{tags}")
        };
        assert_eq!(
            meta("UK: Sky Sports FHD (H.265)"),
            "Sky Sports|UK · FHD · HEVC"
        );
        assert_eq!(meta("[BR] Globo - 4K"), "Globo|BR · 4K");
        assert_eq!(meta("BBC One"), "BBC One|");
        assert_eq!(meta("HD"), "HD|HD");
        assert_eq!(meta(""), "|");
    }
}
