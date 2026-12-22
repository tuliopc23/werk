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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualities_are_one_channel_and_keep_their_order() {
        let names = ["One HD", "Two", "one 4K", "", "", "ONE"];
        assert_eq!(feeds(names), vec![vec![0, 2, 5], vec![1], vec![3], vec![4]]);
    }
}
