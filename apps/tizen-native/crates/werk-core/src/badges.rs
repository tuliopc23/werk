//! The user's version badges and quick filters, matched against what a version
//! says about itself, as `web/src/lib/badges.ts` and `versions.ts` do.

use fancy_regex::Regex;
use serde_json::Value;

/// The parts of a version a pattern may be held to.
const FIELDS: [&str; 21] = [
    "name",
    "description",
    "filename",
    "folderName",
    "resolution",
    "quality",
    "encode",
    "visualTags",
    "audioTags",
    "audioChannels",
    "languages",
    "editions",
    "releaseGroup",
    "indexer",
    "addon",
    "service",
    "seMatched",
    "rseMatched",
    "regexMatched",
    "rankedRegexMatched",
    "seadex",
];

/// A field's text, line by line.
fn lines(about: &Value, field: &str) -> Vec<String> {
    let value = &about[field];
    if field == "seadex" {
        return match value.as_str() {
            Some("best") => vec!["SeaDex Best".into()],
            _ if value.as_str().is_some_and(|s| !s.is_empty()) || value == true => {
                vec!["SeaDex".into()]
            }
            _ => Vec::new(),
        };
    }
    let all: Vec<&str> = match value.as_array() {
        Some(list) => list.iter().filter_map(Value::as_str).collect(),
        None => value.as_str().into_iter().collect(),
    };
    all.iter()
        .flat_map(|s| s.lines())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The text of the fields named, or of all of them.
fn text(about: &Value, fields: &[String]) -> Vec<String> {
    if fields.is_empty() {
        FIELDS.iter().flat_map(|f| lines(about, f)).collect()
    } else {
        fields.iter().flat_map(|f| lines(about, f)).collect()
    }
}

/// A case-insensitive pattern, with the leading `(?i)` other apps write.
fn pattern(source: &str) -> Option<Regex> {
    Regex::new(&format!("(?i){source}")).ok()
}

fn found(regex: &Regex, lines: &[String]) -> bool {
    let is = |text: &str| regex.is_match(text).unwrap_or(false);
    is(&lines.join(" ")) || lines.iter().any(|l| is(l))
}

fn named(value: &Value) -> Option<Vec<String>> {
    let asked = value["fields"].as_array().cloned().unwrap_or_default();
    let fields: Vec<String> = asked
        .iter()
        .filter_map(Value::as_str)
        .filter(|f| FIELDS.contains(f))
        .map(str::to_owned)
        .collect();
    // Only fields this app lacks would otherwise match everything.
    (asked.is_empty() || !fields.is_empty()).then_some(fields)
}

fn said<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value[key].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// A badge as a version shows it: its picture, or else its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub label: String,
    pub image: Option<String>,
}

impl PartialEq<&str> for Mark {
    fn eq(&self, label: &&str) -> bool {
        self.label == *label
    }
}

#[derive(Debug, Clone)]
pub struct Badge {
    pub label: String,
    image: Option<String>,
    /// Badges sharing a group are alternatives.
    group: Option<String>,
    fields: Vec<String>,
    regex: Regex,
}

/// One badge in this app's format, or one of Fusion's filters.
fn one(value: &Value) -> Option<Badge> {
    if value["isEnabled"] == false {
        return None;
    }
    let label = said(value, "label").or_else(|| said(value, "name"))?;
    let source = said(value, "match").or_else(|| said(value, "pattern"))?;
    Some(Badge {
        label: label.to_owned(),
        image: said(value, "image")
            .or_else(|| said(value, "imageURL"))
            .filter(|url| url.starts_with("http"))
            .map(str::to_owned),
        group: said(value, "group").map(str::to_owned),
        fields: named(value)?,
        regex: pattern(source)?,
    })
}

/// Badges from a pack or the setting: a list, `badges`, Fusion's `filters`, or
/// the active import of Nuvio's saved settings.
pub fn badges(data: &Value) -> Vec<Badge> {
    if let Some(list) = data.as_array() {
        return list.iter().flat_map(badges).collect();
    }
    for key in ["badges", "filters"] {
        if let Some(list) = data[key].as_array() {
            return list.iter().filter_map(one).collect();
        }
    }
    let rules = if data["settings"].is_object() {
        &data["settings"]["streamBadgeRules"]
    } else {
        &data["streamBadgeRules"]
    };
    let imports = rules["imports"].as_array().or(data["imports"].as_array());
    if let Some(imports) = imports {
        let active = imports.iter().find(|i| i["isActive"] != false);
        return active.or(imports.first()).map_or_else(Vec::new, |i| {
            let filters = i["filters"].as_array().into_iter().flatten();
            filters.filter_map(one).collect()
        });
    }
    one(data).into_iter().collect()
}

/// The labels a version earns, in list order: no label twice, one per group.
pub fn matched(about: &Value, badges: &[Badge]) -> Vec<Mark> {
    let mut shown: Vec<Mark> = Vec::new();
    let mut groups: Vec<&str> = Vec::new();
    for badge in badges {
        let same = |m: &Mark| {
            m.label.eq_ignore_ascii_case(&badge.label)
                || (m.image.is_some() && m.image == badge.image)
        };
        if shown.iter().any(same) {
            continue;
        }
        if badge.group.as_deref().is_some_and(|g| groups.contains(&g)) {
            continue;
        }
        if !found(&badge.regex, &text(about, &badge.fields)) {
            continue;
        }
        groups.extend(badge.group.as_deref());
        shown.push(Mark {
            label: badge.label.clone(),
            image: badge.image.clone(),
        });
    }
    shown
}

/// The marks a version shows where no badges are set up: its resolution,
/// picture, sound and size, as the server parsed them.
pub fn plain(about: &Value) -> Vec<Mark> {
    let resolution =
        lines(about, "resolution")
            .into_iter()
            .next()
            .map(|r| match r.to_lowercase().as_str() {
                "2160p" => "4K".to_owned(),
                _ => r,
            });
    let size = about["size"].as_f64().filter(|n| *n > 0.0);
    resolution
        .into_iter()
        .chain(lines(about, "visualTags"))
        .chain(lines(about, "audioTags").into_iter().take(2))
        .chain(lines(about, "audioChannels").into_iter().take(1))
        .chain(size.map(|n| format!("{:.1} GB", n / 1e9)))
        .filter(|label| !label.eq_ignore_ascii_case("unknown"))
        .map(|label| Mark { label, image: None })
        .collect()
}

#[derive(Debug, Clone)]
pub struct QuickFilter {
    pub name: String,
    regex: Option<Regex>,
    words: Vec<String>,
    fields: Vec<String>,
}

impl QuickFilter {
    /// Words that must all appear, or a pattern between slashes.
    pub fn takes(&self, about: &Value) -> bool {
        let lines = text(about, &self.fields);
        if let Some(regex) = &self.regex {
            return found(regex, &lines);
        }
        if self.words.is_empty() {
            return true;
        }
        let all = lines.join(" ").to_lowercase();
        self.words.iter().all(|word| all.contains(word))
    }
}

/// Quick filters from a pack or the setting: a list, `filters`,
/// `quickFilters`, or a single one.
pub fn quick_filters(data: &Value) -> Vec<QuickFilter> {
    let list = data.as_array().or_else(|| {
        data["quickFilters"]
            .as_array()
            .or_else(|| data["filters"].as_array())
    });
    let entries: Vec<&Value> = list.map_or_else(|| vec![data], |l| l.iter().collect());
    entries
        .into_iter()
        .filter_map(|v| {
            let query = said(v, "query")?;
            let (regex, words) = match query.strip_prefix('/').and_then(|q| q.rsplit_once('/')) {
                Some((source, _)) => (pattern(source), Vec::new()),
                None => (
                    None,
                    query
                        .to_lowercase()
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect(),
                ),
            };
            Some(QuickFilter {
                name: said(v, "name")?.to_owned(),
                regex,
                words,
                fields: named(v)?,
            })
        })
        .collect()
}

/// The addresses of the packs a setting links.
pub fn links(setting: &Value) -> Vec<String> {
    let all = setting["links"].as_array().into_iter().flatten();
    all.filter_map(Value::as_str)
        .filter(|l| l.starts_with("http://") || l.starts_with("https://"))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_version_without_badges_still_says_what_it_is() {
        let about = serde_json::json!({
            "resolution": "2160p", "visualTags": ["DV", "HDR10+"],
            "audioTags": ["Atmos"], "audioChannels": ["7.1"], "size": 21_500_000_000_u64,
        });
        let labels: Vec<String> = super::plain(&about).into_iter().map(|m| m.label).collect();
        assert_eq!(labels, ["4K", "DV", "HDR10+", "Atmos", "7.1", "21.5 GB"]);
    }

    use serde_json::json;

    use super::*;

    fn about() -> Value {
        json!({"name": "Movie 2160p", "visualTags": ["DV", "HDR10"],
            "description": "Remux\nAtmos 7.1"})
    }

    #[test]
    fn badges_match_by_group_field_and_line() {
        let own = badges(&json!({"badges": [
            {"label": "4K", "match": "2160p|4k", "group": "res"},
            {"label": "1080p", "match": "2160p", "group": "res"},
            {"label": "DV", "match": "\\bdv\\b", "fields": ["visualTags"]},
            {"label": "Named", "match": "Atmos", "fields": ["name"]},
            {"label": "Remux", "match": "^remux$"},
            {"label": "Unread", "match": ".", "fields": ["colour"]},
            {"label": "Broken", "match": "("},
            {"label": "No HDR after", "match": "dv(?!.*sdr)"},
        ]}));
        assert_eq!(
            matched(&about(), &own),
            ["4K", "DV", "Remux", "No HDR after"]
        );
        let fusion = badges(&json!({"filters": [
            {"name": "Atmos", "pattern": "(?i)atmos"},
            {"name": "Off", "pattern": ".", "isEnabled": false},
        ]}));
        assert_eq!(matched(&about(), &fusion), ["Atmos"]);
        let nuvio = badges(&json!({"settings": {"streamBadgeRules": {"imports": [
            {"isActive": false, "filters": []},
            {"filters": [{"name": "HDR", "pattern": "hdr"}]},
        ]}}}));
        assert_eq!(matched(&about(), &nuvio), ["HDR"]);
    }

    #[test]
    fn quick_filters_take_words_or_a_pattern() {
        let filters = quick_filters(&json!({"filters": [
            {"name": "Words", "query": "remux atmos"},
            {"name": "Pattern", "query": "/hdr\\d+/i"},
            {"name": "No", "query": "720p"},
            {"name": "", "query": "x"},
        ]}));
        let takes: Vec<bool> = filters.iter().map(|f| f.takes(&about())).collect();
        assert_eq!(takes, [true, true, false]);
        assert_eq!(
            links(&json!({"links": ["https://a/b.json", "file:///x"]})),
            ["https://a/b.json"]
        );
    }
}
