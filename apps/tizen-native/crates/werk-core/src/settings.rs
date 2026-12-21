use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Sentinel stored in a profile's own prefs to override an `everyone` default back to built-in.
pub const BUILT_IN_SENTINEL: &str = "~";

/// Returns the key used inside the `everyone` document to store a default for a `device` setting.
pub fn device_default_key(key: &str) -> String {
    format!("d:{key}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingKind {
    Synced,
    Device,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VisualEffectsTier {
    Auto,
    Full,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackAction {
    Stop,
    Minimise,
}

/// Complete resolved Werk settings snapshot (100% parity with `packages/web/src/lib/settings`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WerkSettings {
    // Appearance & UI
    pub theme: ThemeMode,
    pub accent_hex: String,
    pub visual_effects: VisualEffectsTier,
    pub ui_sfx_enabled: bool,
    pub startup_chime_enabled: bool,
    pub language: String,

    // Playback & Audio
    pub max_streaming_bitrate: u64,
    pub prefer_hevc: bool,
    pub auto_play_next: bool,
    pub skip_intro: bool,
    pub skip_credits: bool,
    pub skip_fillers: bool,
    pub skip_recaps: bool,
    pub mark_unaired: bool,
    pub back_action: BackAction,
    pub dialogue_boost: u8,
    pub night_mode: bool,
    pub preferred_audio_language: String,
    pub preferred_subtitle_language: String,

    // Subtitles
    pub subtitle_size: u8,
    pub subtitle_color: String,
    pub subtitle_bg_opacity: u8,
    pub subtitle_edge: String,
    pub subtitle_offset_ms: i32,

    // Sports Hub
    pub sports_competitions: Vec<String>,
    pub sports_spoiler_mode: bool,
    pub sports_regions: Vec<String>,
    pub sports_languages: Vec<String>,
    pub sports_min_quality: String,
    pub sports_use_broadcasters: bool,

    // Cache & Diagnostics
    pub cache_budget_mb: u32,
}

impl Default for WerkSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            accent_hex: "#e64415".to_owned(),
            visual_effects: VisualEffectsTier::Auto,
            ui_sfx_enabled: true,
            startup_chime_enabled: true,
            language: "en".to_owned(),

            max_streaming_bitrate: 80_000_000,
            prefer_hevc: true,
            auto_play_next: true,
            skip_intro: true,
            skip_credits: true,
            skip_fillers: false,
            skip_recaps: false,
            mark_unaired: false,
            back_action: BackAction::Stop,
            dialogue_boost: 0,
            night_mode: false,
            preferred_audio_language: "eng".to_owned(),
            preferred_subtitle_language: "por".to_owned(),

            subtitle_size: 100,
            subtitle_color: "#ffffff".to_owned(),
            subtitle_bg_opacity: 70,
            subtitle_edge: "drop-shadow".to_owned(),
            subtitle_offset_ms: 0,

            sports_competitions: crate::sports::catalog::DEFAULT_COMPETITIONS
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            sports_spoiler_mode: false,
            sports_regions: vec!["BR".to_owned(), "UK".to_owned(), "US".to_owned()],
            sports_languages: vec!["pt".to_owned(), "en".to_owned()],
            sports_min_quality: "HD".to_owned(),
            sports_use_broadcasters: true,

            cache_budget_mb: 50,
        }
    }
}

/// 3-tier settings resolver matching `packages/web/src/lib/settings/store.ts`:
/// - `synced`: profile `own` (`~` => built-in) > `everyone` > built-in
/// - `device`: `device_local` > `everyone["d:<key>"]` > built-in
/// - `local`:  `device_local` > built-in
#[derive(Debug, Clone, Default)]
pub struct SettingsStore {
    pub own_synced: HashMap<String, String>,
    pub everyone_doc: HashMap<String, String>,
    pub device_local: HashMap<String, String>,
}

impl SettingsStore {
    pub fn read_synced<'a>(&'a self, key: &str) -> Option<&'a str> {
        if let Some(own) = self.own_synced.get(key) {
            if own == BUILT_IN_SENTINEL {
                return None;
            }
            return Some(own.as_str());
        }
        self.everyone_doc.get(key).map(String::as_str)
    }

    pub fn write_synced(&mut self, key: &str, formatted: Option<String>) {
        let inherited = self.everyone_doc.get(key);
        match (formatted, inherited) {
            (Some(val), Some(inh)) if &val == inh => {
                self.own_synced.remove(key);
            }
            (Some(val), _) => {
                self.own_synced.insert(key.to_owned(), val);
            }
            (None, Some(_)) => {
                self.own_synced
                    .insert(key.to_owned(), BUILT_IN_SENTINEL.to_owned());
            }
            (None, None) => {
                self.own_synced.remove(key);
            }
        }
    }

    pub fn read_device<'a>(&'a self, key: &str) -> Option<&'a str> {
        if let Some(local) = self.device_local.get(key) {
            return Some(local.as_str());
        }
        let dk = device_default_key(key);
        self.everyone_doc.get(&dk).map(String::as_str)
    }

    pub fn write_device(&mut self, key: &str, formatted: Option<String>) {
        let dk = device_default_key(key);
        let inherited = self.everyone_doc.get(&dk);
        match (formatted, inherited) {
            (Some(val), Some(inh)) if &val == inh => {
                self.device_local.remove(key);
            }
            (Some(val), _) => {
                self.device_local.insert(key.to_owned(), val);
            }
            (None, _) => {
                self.device_local.remove(key);
            }
        }
    }

    pub fn read_local<'a>(&'a self, key: &str) -> Option<&'a str> {
        self.device_local.get(key).map(String::as_str)
    }

    pub fn write_local(&mut self, key: &str, value: Option<String>) {
        if let Some(v) = value {
            self.device_local.insert(key.to_owned(), v);
        } else {
            self.device_local.remove(key);
        }
    }

    /// Resolves all settings into a strongly-typed `WerkSettings` snapshot.
    pub fn resolve(&self) -> WerkSettings {
        let mut s = WerkSettings::default();

        if let Some(theme) = self.read_device("theme") {
            s.theme = match theme.trim_matches('"') {
                "light" => ThemeMode::Light,
                "system" => ThemeMode::System,
                _ => ThemeMode::Dark,
            };
        }
        if let Some(vfx) = self.read_device("visualEffects") {
            s.visual_effects = match vfx.trim_matches('"') {
                "full" => VisualEffectsTier::Full,
                "light" => VisualEffectsTier::Light,
                _ => VisualEffectsTier::Auto,
            };
        }
        if let Some(sfx) = self.read_device("sound") {
            s.ui_sfx_enabled = sfx != "false" && sfx != "0";
        }
        if let Some(chime) = self.read_device("startupChime") {
            s.startup_chime_enabled = chime != "false" && chime != "0";
        }
        if let Some(accent) = self.read_synced("accent")
            && is_hex_color(accent)
        {
            s.accent_hex = accent.to_owned();
        }
        if let Some(br) = self.read_device("quality").and_then(|v| v.parse::<u64>().ok())
            && br > 0
        {
            s.max_streaming_bitrate = br;
        }
        if let Some(skip) = self.read_synced("skipIntro") {
            s.skip_intro = skip == "1" || skip == "true";
        }
        if let Some(skip) = self.read_synced("skipCredits") {
            s.skip_credits = skip == "1" || skip == "true";
        }
        if let Some(skip) = self.read_synced("skipFillers") {
            s.skip_fillers = skip == "1" || skip == "true";
        }
        if let Some(skip) = self.read_synced("skipRecaps") {
            s.skip_recaps = skip == "1" || skip == "true";
        }
        if let Some(spoiler) = self.read_synced("sportsSpoilerMode") {
            s.sports_spoiler_mode = spoiler == "1" || spoiler == "true";
        }
        if let Some(comps) = self.read_synced("sportsCompetitions")
            && let Ok(parsed) = serde_json::from_str::<Vec<String>>(comps)
            && !parsed.is_empty()
        {
            s.sports_competitions = parsed;
        }
        if let Some(mb) = self
            .read_local("cacheBudgetMb")
            .and_then(|v| v.parse::<u32>().ok())
            && (10..=500).contains(&mb)
        {
            s.cache_budget_mb = mb;
        }

        s
    }
}

pub fn is_hex_color(v: &str) -> bool {
    let bytes = v.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_tier_inheritance_and_builtin_sentinel_match_web() {
        let mut store = SettingsStore::default();
        // Everyone sets skipIntro = "0" and default device theme = "light".
        store
            .everyone_doc
            .insert("skipIntro".into(), "0".into());
        store
            .everyone_doc
            .insert(device_default_key("theme"), "\"light\"".into());

        // Profile inherits both.
        let resolved = store.resolve();
        assert!(!resolved.skip_intro);
        assert_eq!(resolved.theme, ThemeMode::Light);

        // Profile explicitly restores skipIntro back to built-in default (None) -> stores "~".
        store.write_synced("skipIntro", None);
        assert_eq!(
            store.own_synced.get("skipIntro").map(String::as_str),
            Some(BUILT_IN_SENTINEL)
        );
        assert!(store.resolve().skip_intro);

        // Device overrides theme to dark.
        store.write_device("theme", Some("\"dark\"".into()));
        assert_eq!(store.resolve().theme, ThemeMode::Dark);
    }
}
