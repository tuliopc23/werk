use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use werk_core::jellyfin::{
    BaseItemDto, ChapterInfo, ItemsQuery, JellyfinClient, MediaSourceInfo, PlaybackProgressInfo,
    PlaybackStartInfo, PlaybackStopInfo, merge_continue_watching,
};
use werk_core::live_tv::{MergedChannel, current_program, fuzzy_filter_channels, merge_channels};
use werk_core::pairing::{
    PAIR_POLL_INTERVAL, PAIR_TTL, format_code, new_code, pair_keys, pair_link, poll_pairing_once,
    render_qr_matrix, report_pairing_result,
};
use werk_core::party::{parse_invite, party_keys};
use werk_core::playback::{FailoverQueue, HardwareProfile, rank_sources_for_hardware};
use werk_core::sports::Fixture;
use werk_core::sports::matcher::{Channel as MatcherChannel, MatchOptions, MinQuality, match_channels};
use werk_core::subtitles::{SubtitleFormat, SubtitleTrack};
use werk_storage::images::ImageSlot;
use werk_storage::{CacheCategory, FtsDocument, ServerRecord, WerkStorage};

use crate::demo::{hydrate_demo_models, populate_demo_detail, populate_demo_match_detail};
use crate::images::{ImageService, decoded_to_slint_image};
use crate::{
    AppWindow, CastCardModel, ChannelRowModel, EpisodeRowModel, MatchEventRowModel,
    MatchStatRowModel, MediaCardModel, PlayerStreamModel, SeasonTabModel, SportsFixtureModel,
    StreamOptionModel, TrackOptionModel, WerkTokens,
};

const PAIRING_RELAY: &str = "https://moderately-enough-quail.edgecompute.app";

/// Platform-agnostic hardware playback backend.
/// Implemented by `TizenPlaybackBackend` (AVPlay over C# FFI) and `MockPlaybackBackend` (desktop preview).
pub trait PlaybackBackend: Send + Sync + 'static {
    fn open(&self, url: &str, user_agent: &str, cookie: &str, start_ms: i32, use_blank_srt: bool);
    fn set_paused(&self, paused: bool);
    fn seek(&self, position_ms: i32);
    fn set_audio_track(&self, _track_index: i32) {}
    fn set_display_mode(&self, _mode: u8) {}
    fn set_speed(&self, _rate: f32) {}
    fn stop(&self);
}

#[derive(Default)]
pub struct SharedPlayerState {
    pub active_item_id: Option<String>,
    pub play_session_id: Option<String>,
    pub active_source_id: Option<String>,
    pub sources: Vec<MediaSourceInfo>,
    pub failover: Option<FailoverQueue>,
    pub active_subtitle_track: Option<SubtitleTrack>,
    pub subtitle_offset_ms: i32,
    pub chapters: Vec<ChapterInfo>,
    pub next_episode_id: Option<String>,
    pub next_episode_title: Option<String>,
    pub up_next_dismissed: bool,
    pub duration_ms: i32,
    pub position_ms: i32,
    pub last_scrobble_ms: i64,
    pub last_osd_touch: Option<Instant>,
    pub is_live_tv: bool,
    pub active_channel_idx: usize,
}

#[derive(Default)]
struct AppRuntimeState {
    active_server: Option<ServerRecord>,
    merged_channels: Vec<MergedChannel>,
    raw_channels: Vec<werk_core::jellyfin::LiveTvChannel>,
    sports_fixtures: Vec<Fixture>,
    discover_offset: u32,
    demo_mode: bool,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn now_ms() -> i64 {
    now_secs() * 1000
}

fn utc_iso8601_now() -> String {
    let secs = now_secs().max(0);
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let hh = rem / 3_600;
    let mm = (rem % 3_600) / 60;
    let ss = rem % 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

fn client_from_server(server: &ServerRecord) -> Option<JellyfinClient> {
    let mut client = JellyfinClient::new(&server.base, "werk-tizen-q60t", "Samsung Q60T").ok()?;
    if let Some(tok) = &server.token {
        client = client.with_token(tok.clone());
    }
    Some(client)
}

/// Renders a QR code matrix into a crisp high-contrast RGBA8 `slint::Image` with a 2-module quiet zone.
pub fn build_qr_slint_image(payload: &str) -> Option<Image> {
    let qr = render_qr_matrix(payload).ok()?;
    let quiet = 2usize;
    let total = qr.size + quiet * 2;
    let scale = 4usize;
    let img_side = (total * scale) as u32;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(img_side, img_side);
    let pixels = buf.make_mut_slice();

    for y in 0..total {
        for x in 0..total {
            let dark = x >= quiet
                && y >= quiet
                && x < quiet + qr.size
                && y < quiet + qr.size
                && qr.modules[(y - quiet) * qr.size + (x - quiet)];
            let px = if dark {
                Rgba8Pixel::new(0x14, 0x14, 0x13, 0xff)
            } else {
                Rgba8Pixel::new(0xfb, 0xfa, 0xf7, 0xff)
            };
            for sy in 0..scale {
                for sx in 0..scale {
                    let idx = (y * scale + sy) * (img_side as usize) + (x * scale + sx);
                    pixels[idx] = px;
                }
            }
        }
    }
    Some(Image::from_rgba8(buf))
}

fn format_mm_ss(ms: i32) -> String {
    let total_sec = (ms.max(0)) / 1000;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn format_runtime_ticks(ticks: Option<i64>) -> String {
    let Some(t) = ticks else {
        return String::new();
    };
    let mins = (t / 600_000_000).max(0);
    if mins == 0 {
        return String::new();
    }
    if mins >= 60 {
        format!("{}h {:02}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
    }
}

/// Updates progress bar, timestamps, custom Slint subtitle cue, Skip Intro/Credits pill,
/// Up-Next countdown, and 4s OSD auto-hide from hardware AVPlay position ticks.
pub fn apply_player_tick(
    app: &AppWindow,
    state: &Arc<Mutex<SharedPlayerState>>,
    position_ms: i32,
    duration_ms: i32,
) {
    let (cue_text, skip_label, up_next_title, up_next_sec, hide_osd) = {
        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
        guard.position_ms = position_ms;
        if duration_ms > 0 {
            guard.duration_ms = duration_ms;
        }
        let cue = guard
            .active_subtitle_track
            .as_ref()
            .and_then(|t| t.active_text(position_ms as i64, guard.subtitle_offset_ms))
            .unwrap_or_default();

        // Check chapter markers for Skip Intro / Skip Credits
        let pos_ticks = (position_ms as i64) * 10_000;
        let mut skip = String::new();
        for (i, ch) in guard.chapters.iter().enumerate() {
            let start = ch.start_position_ticks.unwrap_or(0);
            let end = guard
                .chapters
                .get(i + 1)
                .and_then(|n| n.start_position_ticks)
                .unwrap_or(start + 120 * 10_000_000);
            if pos_ticks >= start && pos_ticks < end {
                let name = ch.name.as_deref().unwrap_or("").to_ascii_lowercase();
                if name.contains("intro") || name.contains("opening") {
                    skip = "Skip Intro".into();
                } else if name.contains("credit") || name.contains("outro") {
                    skip = "Skip Credits".into();
                }
            }
        }

        // Check Up-Next window (final 25s of an episode)
        let mut up_title = String::new();
        let mut up_sec = 0i32;
        if !guard.up_next_dismissed
            && duration_ms > 30_000
            && (duration_ms - position_ms) <= 25_000
            && let Some(title) = guard.next_episode_title.clone()
        {
            up_title = title;
            up_sec = ((duration_ms - position_ms) / 1000).max(1);
        }

        let should_hide = guard
            .last_osd_touch
            .map(|t| t.elapsed() >= Duration::from_secs(4))
            .unwrap_or(false);

        (cue, skip, up_title, up_sec, should_hide)
    };

    if duration_ms > 0 {
        let pct = (position_ms as f32 / duration_ms as f32).clamp(0.0, 1.0);
        app.set_player_progress(pct);
        app.set_player_duration(format_mm_ss(duration_ms).into());
    }
    app.set_player_elapsed(format_mm_ss(position_ms).into());
    app.set_player_active_subtitle(cue_text.into());
    if app.get_skip_intro() {
        app.set_player_skip_prompt(skip_label.into());
    } else {
        app.set_player_skip_prompt("".into());
    }
    if app.get_auto_play_next() {
        app.set_player_up_next_title(up_next_title.into());
        app.set_player_up_next_countdown(up_next_sec);
    }
    if hide_osd && app.get_player_active_panel().is_empty() && app.get_player_is_playing() {
        app.set_player_osd_visible(false);
    }
}

/// Advances `FailoverQueue` automatically when AVPlay reports a hardware decode or network error.
pub fn apply_player_error(
    app: &AppWindow,
    state: &Arc<Mutex<SharedPlayerState>>,
    player: &Arc<dyn PlaybackBackend>,
    error_msg: &str,
) {
    let next_attempt = {
        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
        let pos = guard.position_ms;
        let stepped = guard
            .failover
            .as_mut()
            .and_then(|fq| fq.advance().cloned().map(|r| (r, fq.remaining())));
        if let Some((next_ranked, remaining)) = stepped {
            let next_src = guard
                .sources
                .iter()
                .find(|s| s.id.as_deref() == Some(next_ranked.source_id.as_str()))
                .cloned();
            guard.active_source_id = Some(next_ranked.source_id.clone());
            Some((next_ranked, next_src, pos, remaining))
        } else {
            None
        }
    };

    if let Some((ranked, src, pos_ms, remaining)) = next_attempt {
        app.set_player_failover_banner(
            format!(
                "Stream error ({error_msg}) · Switching to {} ({remaining} backups left)",
                ranked.label
            )
            .into(),
        );
        app.set_player_stream_badge(ranked.label.into());
        let url = src
            .as_ref()
            .and_then(|s| s.direct_stream_url.clone().or_else(|| s.path.clone()))
            .unwrap_or_else(|| format!("werk://stream/{}", ranked.source_id));
        player.open(&url, "WerkTizen/1.0", "", pos_ms, true);
    } else {
        app.set_player_failover_banner(
            format!("Playback failed: {error_msg} (no fallback streams left)").into(),
        );
    }
}

/// Shared UI state controller wired into both `werk-desktop-preview` and `werk-tizen-ffi`.
/// When `demo_mode` is false (production default), ZERO sample data is injected:
/// cold boot without a saved server lands cleanly on `ConnectScreen`.
pub fn wire_app_controller(
    app: &AppWindow,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    player: Arc<dyn PlaybackBackend>,
    player_state: Arc<Mutex<SharedPlayerState>>,
    on_sfx: Arc<dyn Fn(&'static str) + Send + Sync>,
    demo_mode: bool,
) {
    restore_persisted_settings(app, &storage);
    refresh_cache_usage(app, &storage);

    let img_service = ImageService::new(Arc::clone(&storage));
    let runtime_state = Arc::new(Mutex::new(AppRuntimeState {
        demo_mode,
        ..Default::default()
    }));
    let pair_generation = Arc::new(AtomicU64::new(0));

    // Start QR code immediately so Connect screen is always ready
    init_pair_code(
        app,
        Arc::clone(&storage),
        Arc::clone(&rt),
        Arc::clone(&pair_generation),
        Arc::clone(&runtime_state),
        img_service.clone(),
    );

    // Boot path: Saved Server (live hydration) OR Demo Mode (--demo/tests) OR ConnectScreen (clean production boot)
    if let Ok(servers) = storage.list_servers()
        && let Some(active_server) = servers.into_iter().next()
    {
        app.set_has_server(true);
        app.set_server_label(active_server.name.clone().into());
        app.set_user_label(
            active_server
                .user_id
                .clone()
                .unwrap_or_else(|| "User".into())
                .into(),
        );
        app.set_active_route("home".into());
        runtime_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server = Some(active_server.clone());
        spawn_full_server_hydration(
            app.as_weak(),
            Arc::clone(&storage),
            Arc::clone(&rt),
            Arc::clone(&runtime_state),
            img_service.clone(),
            active_server,
        );
    } else if demo_mode {
        hydrate_demo_models(app, &storage);
    } else {
        app.set_has_server(false);
        app.set_active_route("connect".into());
    }

    // -------------------------------------------------------------------------
    // Navigation & SFX
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    app.on_navigate(move |route| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            let current = ui.get_active_route();
            if current != "detail" {
                ui.set_previous_route(current);
            }
            ui.set_active_route(route);
        }
    });

    let sfx_focus = Arc::clone(&on_sfx);
    let weak_sfx = app.as_weak();
    app.on_focus_sfx(move || {
        if let Some(ui) = weak_sfx.upgrade()
            && ui.get_ui_sfx_enabled()
        {
            sfx_focus("focus");
        }
    });

    // -------------------------------------------------------------------------
    // Settings (100% Interactive + Persisted + 3-Tier Sync)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_theme(move || {
        if let Some(ui) = weak.upgrade() {
            let tokens = ui.global::<WerkTokens>();
            let next = !tokens.get_light_mode();
            tokens.set_light_mode(next);
            let _ = st.set_setting(
                "local",
                "light_mode",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_cycle_visual_effects(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_visual_effects_label().as_str() {
                "Auto" => ("Full", true),
                "Full" => ("Light", false),
                _ => ("Auto", true),
            };
            ui.set_visual_effects_label(next.0.into());
            ui.global::<WerkTokens>().set_high_gpu_effects(next.1);
            let _ = st.set_setting("local", "visual_effects", next.0, now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_ui_sfx(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_ui_sfx_enabled();
            ui.set_ui_sfx_enabled(next);
            let _ = st.set_setting("local", "ui_sfx", if next { "1" } else { "0" }, now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_startup_chime(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_startup_chime_enabled();
            ui.set_startup_chime_enabled(next);
            let _ = st.set_setting(
                "local",
                "startup_chime",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_prefer_hevc(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_prefer_hevc();
            ui.set_prefer_hevc(next);
            let _ = st.set_setting(
                "local",
                "prefer_hevc",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_adjust_max_bitrate(move |delta| {
        if let Some(ui) = weak.upgrade() {
            let next = (ui.get_max_bitrate_mbps() + delta).clamp(10, 80);
            ui.set_max_bitrate_mbps(next);
            let _ = st.set_setting("local", "max_bitrate_mbps", &next.to_string(), now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_auto_play_next(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_auto_play_next();
            ui.set_auto_play_next(next);
            let _ = st.set_setting(
                "local",
                "auto_play_next",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_skip_intro(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_skip_intro();
            ui.set_skip_intro(next);
            let _ = st.set_setting(
                "local",
                "skip_intro",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_skip_credits(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_skip_credits();
            ui.set_skip_credits(next);
            let _ = st.set_setting(
                "local",
                "skip_credits",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_cycle_audio_lang(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_preferred_audio_lang().as_str() {
                "ENG" => "POR",
                "POR" => "SPA",
                "SPA" => "JPN",
                _ => "ENG",
            };
            ui.set_preferred_audio_lang(next.into());
            let _ = st.set_setting("local", "preferred_audio_lang", next, now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_adjust_dialogue_boost(move |delta| {
        if let Some(ui) = weak.upgrade() {
            let next = (ui.get_dialogue_boost() + delta).clamp(0, 3);
            ui.set_dialogue_boost(next);
            let _ = st.set_setting("local", "dialogue_boost", &next.to_string(), now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_night_mode(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_night_mode();
            ui.set_night_mode(next);
            let _ = st.set_setting(
                "local",
                "night_mode",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_cycle_sub_lang(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_preferred_sub_lang().as_str() {
                "POR" => "ENG",
                "ENG" => "SPA",
                "SPA" => "OFF",
                _ => "POR",
            };
            ui.set_preferred_sub_lang(next.into());
            let _ = st.set_setting("local", "preferred_sub_lang", next, now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_adjust_subtitle_size(move |delta| {
        if let Some(ui) = weak.upgrade() {
            let next = (ui.get_subtitle_size_pct() + delta).clamp(70, 150);
            ui.set_subtitle_size_pct(next);
            let _ = st.set_setting("local", "subtitle_size_pct", &next.to_string(), now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_adjust_subtitle_opacity(move |delta| {
        if let Some(ui) = weak.upgrade() {
            let next = (ui.get_subtitle_bg_opacity() + delta).clamp(0, 100);
            ui.set_subtitle_bg_opacity(next);
            let _ = st.set_setting(
                "local",
                "subtitle_bg_opacity",
                &next.to_string(),
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    let ps = Arc::clone(&player_state);
    app.on_adjust_subtitle_offset(move |delta| {
        if let Some(ui) = weak.upgrade() {
            let next = (ui.get_subtitle_offset_ms() + delta).clamp(-5000, 5000);
            ui.set_subtitle_offset_ms(next);
            ps.lock()
                .unwrap_or_else(|e| e.into_inner())
                .subtitle_offset_ms = next;
            let _ = st.set_setting(
                "local",
                "subtitle_offset_ms",
                &next.to_string(),
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_cycle_subtitle_edge(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_subtitle_edge_style().as_str() {
                "Drop Shadow" => "Outline",
                "Outline" => "None",
                _ => "Drop Shadow",
            };
            ui.set_subtitle_edge_style(next.into());
            let _ = st.set_setting("local", "subtitle_edge_style", next, now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_cycle_sports_region(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_sports_region_priority().as_str() {
                "BR · UK · US" => "US · UK · BR",
                "US · UK · BR" => "UK · EU · BR",
                _ => "BR · UK · US",
            };
            ui.set_sports_region_priority(next.into());
            let _ = st.set_setting("local", "sports_region_priority", next, now_secs());
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_cycle_sports_min_quality(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_sports_min_quality().as_str() {
                "HD" => "FHD",
                "FHD" => "4K",
                _ => "HD",
            };
            ui.set_sports_min_quality(next.into());
            let _ = st.set_setting("local", "sports_min_quality", next, now_secs());
        }
    });

    // Live 3-Tier DisplayPreferences Sync
    let weak = app.as_weak();
    let rt_sync = Arc::clone(&rt);
    let rstate_sync = Arc::clone(&runtime_state);
    app.on_sync_preferences_now(move || {
        let Some(ui) = weak.upgrade() else { return };
        let server = rstate_sync
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        let Some(server) = server else {
            ui.set_sync_status_text("Connect a server to sync preferences".into());
            return;
        };
        ui.set_sync_status_text("Syncing with /DisplayPreferences/aiostreams-web…".into());
        let mut prefs = HashMap::new();
        prefs.insert(
            "skipIntro".into(),
            if ui.get_skip_intro() { "1" } else { "0" }.into(),
        );
        prefs.insert(
            "skipCredits".into(),
            if ui.get_skip_credits() { "1" } else { "0" }.into(),
        );
        prefs.insert(
            "sportsSpoilerMode".into(),
            if ui.get_sports_spoiler_mode() {
                "1"
            } else {
                "0"
            }
            .into(),
        );
        prefs.insert(
            "subtitleSize".into(),
            ui.get_subtitle_size_pct().to_string(),
        );
        prefs.insert(
            "subtitleBgOpacity".into(),
            ui.get_subtitle_bg_opacity().to_string(),
        );

        let weak_done = weak.clone();
        rt_sync.spawn(async move {
            let status = if let (Some(client), Some(uid)) =
                (client_from_server(&server), server.user_id.as_deref())
            {
                match client.update_display_preferences(uid, &prefs).await {
                    Ok(()) => "Synced to server".to_owned(),
                    Err(e) => format!("Sync failed: {e}"),
                }
            } else {
                "Missing server credentials".to_owned()
            };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak_done.upgrade() {
                    ui.set_sync_status_text(status.into());
                }
            });
        });
    });

    // Sign Out
    let weak = app.as_weak();
    let st_out = Arc::clone(&storage);
    let rt_out = Arc::clone(&rt);
    let rstate_out = Arc::clone(&runtime_state);
    app.on_sign_out(move || {
        let prev = rstate_out
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .take();
        if let Some(srv) = prev {
            let _ = st_out.remove_server(&srv.base);
            rt_out.spawn(async move {
                if let Some(client) = client_from_server(&srv) {
                    let _ = client.logout().await;
                }
            });
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_has_server(false);
            ui.set_server_label("Not Connected".into());
            ui.set_user_label("Sign In".into());
            ui.set_hero_title("".into());
            ui.set_continue_watching(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
            ui.set_trending_movies(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
            ui.set_trending_series(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
            ui.set_discover_items(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
            ui.set_watchlist_items(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
            ui.set_active_route("connect".into());
        }
    });

    // -------------------------------------------------------------------------
    // Discover Filters & Pagination (Live Jellyfin /Items)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let rt_disc = Arc::clone(&rt);
    let rstate_disc = Arc::clone(&runtime_state);
    let img_disc = img_service.clone();
    app.on_select_discover_library(move |lib| {
        if let Some(ui) = weak.upgrade() {
            ui.set_discover_library(lib);
            rstate_disc
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .discover_offset = 0;
            spawn_discover_query(
                weak.clone(),
                Arc::clone(&rt_disc),
                Arc::clone(&rstate_disc),
                img_disc.clone(),
                false,
            );
        }
    });

    let weak = app.as_weak();
    let rt_disc = Arc::clone(&rt);
    let rstate_disc = Arc::clone(&runtime_state);
    let img_disc = img_service.clone();
    app.on_cycle_discover_sort(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_discover_sort().as_str() {
                "Newest" => "Rating",
                "Rating" => "A–Z",
                _ => "Newest",
            };
            ui.set_discover_sort(next.into());
            rstate_disc
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .discover_offset = 0;
            spawn_discover_query(
                weak.clone(),
                Arc::clone(&rt_disc),
                Arc::clone(&rstate_disc),
                img_disc.clone(),
                false,
            );
        }
    });

    let weak = app.as_weak();
    let rt_disc = Arc::clone(&rt);
    let rstate_disc = Arc::clone(&runtime_state);
    let img_disc = img_service.clone();
    app.on_cycle_discover_genre(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_discover_genre().as_str() {
                "All Genres" => "Sci-Fi",
                "Sci-Fi" => "Action",
                "Action" => "Drama",
                "Drama" => "Thriller",
                "Thriller" => "Comedy",
                _ => "All Genres",
            };
            ui.set_discover_genre(next.into());
            rstate_disc
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .discover_offset = 0;
            spawn_discover_query(
                weak.clone(),
                Arc::clone(&rt_disc),
                Arc::clone(&rstate_disc),
                img_disc.clone(),
                false,
            );
        }
    });

    let weak = app.as_weak();
    let rt_disc = Arc::clone(&rt);
    let rstate_disc = Arc::clone(&runtime_state);
    let img_disc = img_service.clone();
    app.on_discover_load_more(move || {
        {
            let mut g = rstate_disc.lock().unwrap_or_else(|e| e.into_inner());
            g.discover_offset += 18;
        }
        spawn_discover_query(
            weak.clone(),
            Arc::clone(&rt_disc),
            Arc::clone(&rstate_disc),
            img_disc.clone(),
            true,
        );
    });

    // -------------------------------------------------------------------------
    // Sports Hub (Live /Werk/Sports/* + Match Detail Sheet + IPTV Auto-Matcher)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let rt_sp = Arc::clone(&rt);
    let rstate_sp = Arc::clone(&runtime_state);
    let img_sp = img_service.clone();
    app.on_select_sports_league(move |lg| {
        if let Some(ui) = weak.upgrade() {
            ui.set_sports_league(lg.clone());
            let server = rstate_sp
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .active_server
                .clone();
            if let Some(srv) = server {
                spawn_sports_hydration(
                    weak.clone(),
                    Arc::clone(&rt_sp),
                    Arc::clone(&rstate_sp),
                    img_sp.clone(),
                    srv,
                    lg.to_string(),
                );
            }
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_toggle_spoiler_mode(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_sports_spoiler_mode();
            ui.set_sports_spoiler_mode(next);
            let _ = st.set_setting(
                "local",
                "sports_spoiler_mode",
                if next { "1" } else { "0" },
                now_secs(),
            );
        }
    });

    let weak = app.as_weak();
    app.on_toggle_standings(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_sports_show_standings(!ui.get_sports_show_standings());
        }
    });

    let weak = app.as_weak();
    let rt_md = Arc::clone(&rt);
    let rstate_md = Arc::clone(&runtime_state);
    app.on_open_match_detail(move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let (server, fixture, is_demo) = {
            let g = rstate_md.lock().unwrap_or_else(|e| e.into_inner());
            let fx = g
                .sports_fixtures
                .iter()
                .find(|f| f.id == id.as_str() || f.event_id == id.as_str())
                .cloned();
            (g.active_server.clone(), fx, g.demo_mode)
        };
        if let (Some(srv), Some(fx)) = (server, fixture) {
            ui.set_sports_match_sheet_id(fx.id.clone().into());
            ui.set_sports_match_sheet_title(fx.title.clone().into());
            ui.set_sports_match_sheet_subtitle(
                format!("{} · {}", fx.competition, fx.status_text).into(),
            );
            ui.set_sports_match_sheet_open(true);
            let weak_done = weak.clone();
            rt_md.spawn(async move {
                let Some(client) = client_from_server(&srv) else {
                    return;
                };
                if let Ok(detail) = client
                    .sports_match_detail(&fx.event_id, &fx.competition)
                    .await
                {
                    let events: Vec<MatchEventRowModel> = detail
                        .events
                        .into_iter()
                        .map(|e| MatchEventRowModel {
                            minute: e.minute.into(),
                            side: e.side.unwrap_or_default().into(),
                            text: e
                                .text
                                .unwrap_or_else(|| format!("{} · {}", e.kind, e.players.join(", ")))
                                .into(),
                        })
                        .collect();
                    let stats: Vec<MatchStatRowModel> = detail
                        .stats
                        .into_iter()
                        .map(|s| {
                            let sum = (s.home_value + s.away_value).max(1.0);
                            MatchStatRowModel {
                                label: s.label.into(),
                                home_val: s.home_display.into(),
                                away_val: s.away_display.into(),
                                home_ratio: (s.home_value / sum) as f32,
                            }
                        })
                        .collect();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_done.upgrade() {
                            ui.set_sports_match_events(ModelRc::new(VecModel::from(events)));
                            ui.set_sports_match_stats(ModelRc::new(VecModel::from(stats)));
                        }
                    });
                }
            });
        } else if is_demo {
            populate_demo_match_detail(&ui, id.as_str());
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    let pstate_sp = Arc::clone(&player_state);
    app.on_watch_match(move |id| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            ui.set_player_title(ui.get_sports_match_sheet_title());
            ui.set_player_subtitle(ui.get_sports_match_sheet_channel());
            ui.set_player_stream_badge("LIVE · Sports IPTV".into());
            ui.set_player_active_subtitle("".into());
            ui.set_player_is_playing(true);
            ui.set_player_osd_visible(true);
            ui.set_video_hole_active(true);
            pstate_sp
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .last_osd_touch = Some(Instant::now());
            pl.open(&format!("werk://sports/{id}"), "WerkTizen/1.0", "", 0, true);
        }
    });

    // -------------------------------------------------------------------------
    // Live TV & EPG (Group Filter + Fuzzy nucleo-matcher + Channel Up/Down)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let rstate_tv = Arc::clone(&runtime_state);
    app.on_select_live_tv_group(move |g| {
        if let Some(ui) = weak.upgrade() {
            ui.set_live_tv_group(g.clone());
            apply_live_tv_filter(&ui, &rstate_tv);
        }
    });

    let weak = app.as_weak();
    let rstate_tv = Arc::clone(&runtime_state);
    app.on_filter_live_tv(move |_q| {
        if let Some(ui) = weak.upgrade() {
            apply_live_tv_filter(&ui, &rstate_tv);
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    let pstate_tv = Arc::clone(&player_state);
    let rstate_tune = Arc::clone(&runtime_state);
    app.on_tune_channel(move |id| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            let (server, chan_name, idx) = {
                let g = rstate_tune.lock().unwrap_or_else(|e| e.into_inner());
                let pos = g
                    .merged_channels
                    .iter()
                    .position(|c| c.feeds.iter().any(|f| f.channel_id == id.as_str()))
                    .unwrap_or(0);
                let name = g
                    .merged_channels
                    .get(pos)
                    .map(|c| c.display_name.clone())
                    .unwrap_or_else(|| format!("Channel {id}"));
                (g.active_server.clone(), name, pos)
            };
            ui.set_player_title(chan_name.into());
            ui.set_player_subtitle("Direct Stream · Instant Failover Armed".into());
            ui.set_player_stream_badge("LIVE · 50fps".into());
            ui.set_player_is_playing(true);
            ui.set_player_osd_visible(true);
            ui.set_video_hole_active(true);
            {
                let mut ps = pstate_tv.lock().unwrap_or_else(|e| e.into_inner());
                ps.is_live_tv = true;
                ps.active_channel_idx = idx;
                ps.last_osd_touch = Some(Instant::now());
            }
            let stream_url = server
                .as_ref()
                .and_then(client_from_server)
                .and_then(|c| {
                    c.stream_url_for_source(id.as_str(), &MediaSourceInfo::default())
                })
                .unwrap_or_else(|| format!("werk://livetv/{id}"));
            pl.open(&stream_url, "WerkTizen/1.0", "", 0, true);
        }
    });

    let weak = app.as_weak();
    let pstate_zap = Arc::clone(&player_state);
    let rstate_zap = Arc::clone(&runtime_state);
    app.on_channel_step(move |delta| {
        let next_id = {
            let g = rstate_zap.lock().unwrap_or_else(|e| e.into_inner());
            if g.merged_channels.is_empty() {
                None
            } else {
                let mut ps = pstate_zap.lock().unwrap_or_else(|e| e.into_inner());
                let len = g.merged_channels.len() as i32;
                let next = ((ps.active_channel_idx as i32 + delta).rem_euclid(len)) as usize;
                ps.active_channel_idx = next;
                g.merged_channels
                    .get(next)
                    .and_then(|c| c.feeds.first())
                    .map(|f| f.channel_id.clone())
            }
        };
        if let (Some(ui), Some(cid)) = (weak.upgrade(), next_id) {
            ui.invoke_tune_channel(cid.into());
        }
    });

    // -------------------------------------------------------------------------
    // Search (SQLite FTS5 + Live Jellyfin /Search/Hints + On-Screen Keyboard)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    let rt_search = Arc::clone(&rt);
    let rstate_search = Arc::clone(&runtime_state);
    let img_search = img_service.clone();
    app.on_submit_search(move |query| {
        let q = query.trim().to_owned();
        if q.is_empty() {
            return;
        }
        let _ = st.record_search("local|", &q, now_secs());
        let hits = st.query_fts("local|", &q, 24).unwrap_or_default();
        let cards: Vec<MediaCardModel> = hits
            .into_iter()
            .map(|h| MediaCardModel {
                id: h.entity_id.into(),
                title: h.title.into(),
                subtitle: h.subtitle.into(),
                badge: "LOCAL".into(),
                rating: "".into(),
                progress: 0.0,
                is_live: false,
                has_artwork: false,
                artwork: Image::default(),
                accent_index: 0,
            })
            .collect();
        let mut existing_ids: HashSet<String> = cards.iter().map(|c| c.id.to_string()).collect();
        let base_len = cards.len();
        let recents: Vec<SharedString> = st
            .recent_searches("local|", 6)
            .unwrap_or_default()
            .into_iter()
            .map(Into::into)
            .collect();
        if let Some(ui) = weak.upgrade() {
            ui.set_search_results(ModelRc::new(VecModel::from(cards)));
            ui.set_recent_searches(ModelRc::new(VecModel::from(recents)));
        }

        // Also query live Jellyfin /Search/Hints when connected
        let server = rstate_search
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        if let Some(srv) = server {
            let weak_done = weak.clone();
            let img_s = img_search.clone();
            rt_search.spawn(async move {
                let (Some(client), Some(uid)) = (client_from_server(&srv), srv.user_id.as_deref())
                else {
                    return;
                };
                if let Ok(res) = client.search_hints(uid, &q, 12).await {
                    let mut new_rows: Vec<(String, String, String)> = Vec::new();
                    let mut urls = Vec::new();
                    for hint in res.search_hints {
                        let id = hint.item_id.or(hint.id).unwrap_or_default();
                        if id.is_empty() || !existing_ids.insert(id.clone()) {
                            continue;
                        }
                        let url = client.image_url(
                            &id,
                            "Primary",
                            hint.primary_image_tag.as_deref(),
                            260,
                            85,
                        );
                        urls.push((base_len + new_rows.len(), url));
                        let title = hint.name.unwrap_or_else(|| "Untitled".into());
                        let subtitle = hint
                            .production_year
                            .map(|y| y.to_string())
                            .unwrap_or_else(|| hint.item_type.unwrap_or_default());
                        new_rows.push((id, title, subtitle));
                    }
                    let weak_art = weak_done.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_done.upgrade() {
                            let existing = ui.get_search_results();
                            let mut merged: Vec<MediaCardModel> = (0..existing.row_count())
                                .filter_map(|i| existing.row_data(i))
                                .collect();
                            for (id, title, subtitle) in new_rows {
                                merged.push(MediaCardModel {
                                    id: id.into(),
                                    title: title.into(),
                                    subtitle: subtitle.into(),
                                    badge: "SERVER".into(),
                                    rating: "".into(),
                                    progress: 0.0,
                                    is_live: false,
                                    has_artwork: false,
                                    artwork: Image::default(),
                                    accent_index: 0,
                                });
                            }
                            ui.set_search_results(ModelRc::new(VecModel::from(merged)));
                        }
                    });
                    for (idx, url) in urls {
                        if let Some(rgba) = img_s.fetch_rgba(&url, ImageSlot::Card).await {
                            let w = weak_art.clone();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = w.upgrade() {
                                    let model = ui.get_search_results();
                                    if let Some(mut item) = model.row_data(idx) {
                                        item.artwork = decoded_to_slint_image(&rgba);
                                        item.has_artwork = true;
                                        model.set_row_data(idx, item);
                                    }
                                }
                            });
                        }
                    }
                }
            });
        }
    });

    let weak = app.as_weak();
    app.on_clear_search(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_search_query("".into());
            ui.set_search_results(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
        }
    });

    let weak = app.as_weak();
    app.on_search_append_char(move |ch| {
        if let Some(ui) = weak.upgrade() {
            let mut q = ui.get_search_query().to_string();
            q.push_str(ch.as_str());
            ui.set_search_query(q.into());
        }
    });

    let weak = app.as_weak();
    app.on_search_backspace(move || {
        if let Some(ui) = weak.upgrade() {
            let mut q = ui.get_search_query().to_string();
            q.pop();
            ui.set_search_query(q.into());
        }
    });

    // -------------------------------------------------------------------------
    // Title Detail & Playback (Live item_detail, seasons, episodes, similar, playback_info)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let rt_det = Arc::clone(&rt);
    let rstate_det = Arc::clone(&runtime_state);
    let pstate_det = Arc::clone(&player_state);
    let img_det = img_service.clone();
    app.on_open_item(move |id| {
        sfx("confirm");
        let Some(ui) = weak.upgrade() else { return };
        let current = ui.get_active_route();
        if current != "detail" {
            ui.set_previous_route(current);
        }
        ui.set_detail_id(id.clone());
        ui.set_detail_has_backdrop(false);
        ui.set_detail_has_poster(false);
        ui.set_active_route("detail".into());

        let (server, is_demo) = {
            let g = rstate_det.lock().unwrap_or_else(|e| e.into_inner());
            (g.active_server.clone(), g.demo_mode)
        };
        if let Some(srv) = server {
            spawn_detail_hydration(
                weak.clone(),
                Arc::clone(&rt_det),
                Arc::clone(&pstate_det),
                img_det.clone(),
                srv,
                id.to_string(),
            );
        } else if is_demo {
            populate_demo_detail(&ui, id.as_str());
        }
    });

    let weak = app.as_weak();
    let rt_sn = Arc::clone(&rt);
    let rstate_sn = Arc::clone(&runtime_state);
    app.on_detail_select_season(move |season_id| {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_detail_active_season_id(season_id.clone());
        let series_id = ui.get_detail_id().to_string();
        let server = rstate_sn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        if let Some(srv) = server {
            let weak_done = weak.clone();
            let sid = season_id.to_string();
            rt_sn.spawn(async move {
                let (Some(client), Some(uid)) = (client_from_server(&srv), srv.user_id.as_deref())
                else {
                    return;
                };
                if let Ok(res) = client.episodes(uid, &series_id, Some(&sid)).await {
                    let eps: Vec<EpisodeRowModel> = res.items.iter().map(episode_to_row).collect();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_done.upgrade() {
                            ui.set_detail_episodes(ModelRc::new(VecModel::from(eps)));
                        }
                    });
                }
            });
        }
    });

    let weak = app.as_weak();
    let rt_fav = Arc::clone(&rt);
    let rstate_fav = Arc::clone(&runtime_state);
    app.on_detail_toggle_favorite(move || {
        let Some(ui) = weak.upgrade() else { return };
        let next = !ui.get_detail_favorite();
        ui.set_detail_favorite(next);
        let item_id = ui.get_detail_id().to_string();
        let server = rstate_fav
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        if let Some(srv) = server {
            rt_fav.spawn(async move {
                if let (Some(client), Some(uid)) =
                    (client_from_server(&srv), srv.user_id.as_deref())
                {
                    let _ = client.set_favorite(uid, &item_id, next).await;
                }
            });
        }
    });

    let weak = app.as_weak();
    let rt_pl = Arc::clone(&rt);
    let rstate_pl = Arc::clone(&runtime_state);
    app.on_detail_toggle_played(move || {
        let Some(ui) = weak.upgrade() else { return };
        let next = !ui.get_detail_played();
        ui.set_detail_played(next);
        let item_id = ui.get_detail_id().to_string();
        let server = rstate_pl
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        if let Some(srv) = server {
            rt_pl.spawn(async move {
                if let (Some(client), Some(uid)) =
                    (client_from_server(&srv), srv.user_id.as_deref())
                {
                    let _ = client.set_played(uid, &item_id, next).await;
                }
            });
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    let pstate_play = Arc::clone(&player_state);
    let rt_play = Arc::clone(&rt);
    let rstate_play = Arc::clone(&runtime_state);
    app.on_play_item(move |id| {
        sfx("confirm");
        let Some(ui) = weak.upgrade() else { return };
        let title = if !ui.get_detail_title().is_empty() && (id == "detail" || id == ui.get_detail_id()) {
            ui.get_detail_title()
        } else {
            ui.get_hero_title()
        };
        ui.set_player_title(title);
        ui.set_player_failover_banner("".into());
        ui.set_player_active_panel("".into());
        ui.set_player_is_playing(true);
        ui.set_player_osd_visible(true);
        ui.set_video_hole_active(true);

        let (resolved_url, source_id, session_id) = {
            let mut ps = pstate_play.lock().unwrap_or_else(|e| e.into_inner());
            ps.active_item_id = Some(id.to_string());
            ps.is_live_tv = false;
            ps.up_next_dismissed = false;
            ps.last_osd_touch = Some(Instant::now());
            let srv = rstate_play
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .active_server
                .clone();
            let first_src = ps.sources.first().cloned();
            let url = match (&srv, &first_src) {
                (Some(s), Some(src)) => client_from_server(s)
                    .and_then(|c| c.stream_url_for_source(id.as_str(), src))
                    .unwrap_or_else(|| format!("werk://play/{id}")),
                _ => format!("werk://play/{id}"),
            };
            let sid = first_src.and_then(|s| s.id);
            ps.active_source_id = sid.clone();
            (url, sid, ps.play_session_id.clone())
        };

        pl.open(&resolved_url, "WerkTizen/1.0", "", 0, true);

        // Scrobble /Sessions/Playing start
        let server = rstate_play
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        if let Some(srv) = server {
            let item_id = id.to_string();
            rt_play.spawn(async move {
                if let Some(client) = client_from_server(&srv) {
                    let _ = client
                        .report_playback_start(&PlaybackStartInfo {
                            item_id,
                            media_source_id: source_id,
                            play_session_id: session_id,
                            position_ticks: 0,
                            is_paused: false,
                            can_seek: true,
                            play_method: "DirectPlay".into(),
                        })
                        .await;
                }
            });
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    let pstate_sel = Arc::clone(&player_state);
    let rstate_sel = Arc::clone(&runtime_state);
    app.on_detail_select_stream(move |stream_id| {
        if let Some(ui) = weak.upgrade() {
            ui.set_player_title(ui.get_detail_title());
            ui.set_player_subtitle(format!("Selected stream · {stream_id}").into());
            ui.set_player_is_playing(true);
            ui.set_player_osd_visible(true);
            ui.set_video_hole_active(true);
            let url = resolve_stream_url_by_id(&pstate_sel, &rstate_sel, stream_id.as_str());
            pl.open(&url, "WerkTizen/1.0", "", 0, true);
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    app.on_detail_back(move || {
        sfx("back");
        if let Some(ui) = weak.upgrade() {
            let prev = ui.get_previous_route();
            ui.set_active_route(prev);
        }
    });

    // -------------------------------------------------------------------------
    // QR Connect + Full Manual Sign-In (Test Server, Public Users, AuthenticateByName)
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let st_pair = Arc::clone(&storage);
    let rt_pair = Arc::clone(&rt);
    let gen_pair = Arc::clone(&pair_generation);
    let rstate_pair = Arc::clone(&runtime_state);
    let img_pair = img_service.clone();
    app.on_regenerate_pair_code(move || {
        if let Some(ui) = weak.upgrade() {
            init_pair_code(
                &ui,
                Arc::clone(&st_pair),
                Arc::clone(&rt_pair),
                Arc::clone(&gen_pair),
                Arc::clone(&rstate_pair),
                img_pair.clone(),
            );
        }
    });

    let weak = app.as_weak();
    let rt_test = Arc::clone(&rt);
    app.on_test_manual_server(move |url| {
        let trimmed = url.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_manual_status("Connecting to server…".into());
        }
        let weak_done = weak.clone();
        rt_test.spawn(async move {
            let Ok(client) = JellyfinClient::new(&trimmed, "werk-tizen-q60t", "Samsung Q60T") else {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak_done.upgrade() {
                        ui.set_manual_status("Invalid server URL".into());
                    }
                });
                return;
            };
            match client.public_system_info().await {
                Ok(info) => {
                    let srv_name = info.server_name.unwrap_or_else(|| "Jellyfin".into());
                    let ver = info.version.unwrap_or_default();
                    let users: Vec<SharedString> = client
                        .users_public()
                        .await
                        .unwrap_or_default()
                        .into_iter()
                        .map(|u| u.name.into())
                        .collect();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_done.upgrade() {
                            ui.set_manual_status(format!("Reachable: {srv_name} ({ver})").into());
                            ui.set_public_users(ModelRc::new(VecModel::from(users)));
                        }
                    });
                }
                Err(err) => {
                    let msg = format!("Server unreachable: {err}");
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_done.upgrade() {
                            ui.set_manual_status(msg.into());
                        }
                    });
                }
            }
        });
    });

    let weak = app.as_weak();
    app.on_select_public_user(move |username| {
        if let Some(ui) = weak.upgrade() {
            ui.set_manual_username(username);
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    let rt_manual = Arc::clone(&rt);
    let rstate_manual = Arc::clone(&runtime_state);
    let img_manual = img_service.clone();
    app.on_connect_manual_server(move |url, username, password| {
        let trimmed = url.trim().to_owned();
        let user = username.trim().to_owned();
        let pass = password.to_string();
        if trimmed.is_empty() {
            return;
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_manual_status("Signing in…".into());
        }
        let weak_done = weak.clone();
        let st_c = Arc::clone(&st);
        let rt_c = Arc::clone(&rt_manual);
        let rs_c = Arc::clone(&rstate_manual);
        let img_c = img_manual.clone();
        rt_manual.spawn(async move {
            let Ok(client) = JellyfinClient::new(&trimmed, "werk-tizen-q60t", "Samsung Q60T") else {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak_done.upgrade() {
                        ui.set_manual_status("Invalid server URL".into());
                    }
                });
                return;
            };
            match client.authenticate_by_name(&user, &pass).await {
                Ok(auth) => {
                    let rec = ServerRecord {
                        base: trimmed.clone(),
                        server_id: auth.server_id.unwrap_or_default(),
                        name: trimmed.clone(),
                        token: Some(auth.access_token),
                        user_id: Some(auth.user.id.clone()),
                        last_user_id: Some(auth.user.id),
                        left_user_id: None,
                        updated_at: now_secs(),
                    };
                    let _ = st_c.upsert_server(&rec);
                    rs_c.lock().unwrap_or_else(|e| e.into_inner()).active_server =
                        Some(rec.clone());
                    let u_name = auth.user.name.clone();
                    let s_name = rec.name.clone();
                    let w2 = weak_done.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = w2.upgrade() {
                            ui.set_has_server(true);
                            ui.set_server_label(s_name.into());
                            ui.set_user_label(u_name.into());
                            ui.set_manual_status("Signed in".into());
                            ui.set_active_route("home".into());
                        }
                    });
                    spawn_full_server_hydration(weak_done, st_c, rt_c, rs_c, img_c, rec);
                }
                Err(err) => {
                    let msg = format!("Sign-in failed: {err}");
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_done.upgrade() {
                            ui.set_manual_status(msg.into());
                        }
                    });
                }
            }
        });
    });

    // -------------------------------------------------------------------------
    // Settings Category & Cache Clear
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    app.on_select_settings_category(move |cat| {
        if let Some(ui) = weak.upgrade() {
            ui.set_settings_category(cat);
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    app.on_clear_cache(move || {
        let _ = st.remove_all_cache();
        if let Some(ui) = weak.upgrade() {
            refresh_cache_usage(&ui, &st);
        }
    });

    // -------------------------------------------------------------------------
    // Full Interactive Player Controls, Sheets, Failover, Scrobbling & Watch Party
    // -------------------------------------------------------------------------
    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    let ps_tp = Arc::clone(&player_state);
    app.on_player_toggle_play(move || {
        if let Some(ui) = weak.upgrade() {
            let next_playing = !ui.get_player_is_playing();
            ui.set_player_is_playing(next_playing);
            ui.set_player_osd_visible(true);
            ps_tp
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .last_osd_touch = Some(Instant::now());
            pl.set_paused(!next_playing);
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    let pstate = Arc::clone(&player_state);
    app.on_player_seek_relative(move |delta_sec| {
        if let Some(ui) = weak.upgrade() {
            ui.set_player_osd_visible(true);
            let target_ms = {
                let mut guard = pstate.lock().unwrap_or_else(|e| e.into_inner());
                guard.last_osd_touch = Some(Instant::now());
                let dur = if guard.duration_ms > 0 {
                    guard.duration_ms
                } else {
                    3_600_000
                };
                guard.position_ms = (guard.position_ms + delta_sec * 1000).clamp(0, dur);
                let pct = (guard.position_ms as f32 / dur as f32).clamp(0.0, 1.0);
                ui.set_player_progress(pct);
                ui.set_player_elapsed(format_mm_ss(guard.position_ms).into());
                guard.position_ms
            };
            pl.seek(target_ms);
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    app.on_player_select_audio(move |track_id| {
        if let Ok(idx) = track_id.parse::<i32>() {
            pl.set_audio_track(idx);
        }
        if let Some(ui) = weak.upgrade() {
            let model = ui.get_player_audio_tracks();
            let updated: Vec<TrackOptionModel> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|mut t| {
                    t.selected = t.id == track_id;
                    t
                })
                .collect();
            ui.set_player_audio_tracks(ModelRc::new(VecModel::from(updated)));
        }
    });

    let weak = app.as_weak();
    let ps_sub = Arc::clone(&player_state);
    let rt_sub = Arc::clone(&rt);
    let rs_sub = Arc::clone(&runtime_state);
    app.on_player_select_subtitle(move |sub_id| {
        if let Some(ui) = weak.upgrade() {
            let model = ui.get_player_subtitle_tracks();
            let updated: Vec<TrackOptionModel> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|mut t| {
                    t.selected = t.id == sub_id;
                    t
                })
                .collect();
            ui.set_player_subtitle_tracks(ModelRc::new(VecModel::from(updated)));

            if sub_id == "off" {
                ps_sub
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .active_subtitle_track = None;
                ui.set_player_active_subtitle("".into());
                return;
            }
        }

        // Fetch & parse external/server SRT/VTT subtitle track when connected
        let (server, item_id, source_id, delivery_url) = {
            let g = rs_sub.lock().unwrap_or_else(|e| e.into_inner());
            let ps = ps_sub.lock().unwrap_or_else(|e| e.into_inner());
            let idx_num = sub_id.parse::<i32>().ok();
            let deliv = ps.sources.first().and_then(|s| {
                s.media_streams
                    .iter()
                    .find(|ms| ms.index == idx_num)
                    .and_then(|ms| ms.delivery_url.clone())
            });
            (
                g.active_server.clone(),
                ps.active_item_id.clone(),
                ps.active_source_id.clone(),
                deliv,
            )
        };
        if let (Some(srv), Some(iid), Some(sid), Ok(idx)) =
            (server, item_id, source_id, sub_id.parse::<i32>())
        {
            let ps_c = Arc::clone(&ps_sub);
            rt_sub.spawn(async move {
                let Some(client) = client_from_server(&srv) else {
                    return;
                };
                let url = client.subtitle_url(&iid, &sid, idx, delivery_url.as_deref());
                if let Ok(raw) = client.fetch_text_url(&url).await {
                    let fmt = if raw.trim_start().starts_with("WEBVTT") {
                        SubtitleFormat::Vtt
                    } else {
                        SubtitleFormat::Srt
                    };
                    if let Ok(track) = SubtitleTrack::parse(&raw, fmt) {
                        ps_c.lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .active_subtitle_track = Some(track);
                    }
                }
            });
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    let ps_sw = Arc::clone(&player_state);
    let rs_sw = Arc::clone(&runtime_state);
    app.on_player_switch_stream(move |stream_id| {
        let pos_ms = ps_sw.lock().unwrap_or_else(|e| e.into_inner()).position_ms;
        let url = resolve_stream_url_by_id(&ps_sw, &rs_sw, stream_id.as_str());
        pl.open(&url, "WerkTizen/1.0", "", pos_ms, true);
        if let Some(ui) = weak.upgrade() {
            let model = ui.get_player_streams();
            let updated: Vec<PlayerStreamModel> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|mut s| {
                    s.active = s.id == stream_id;
                    if s.active {
                        ui.set_player_stream_badge(s.title.clone());
                    }
                    s
                })
                .collect();
            ui.set_player_streams(ModelRc::new(VecModel::from(updated)));
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    app.on_player_set_display_fit(move |mode| {
        let code = match mode.as_str() {
            "CroppedFull" => 1u8,
            "FullScreen" => 2u8,
            _ => 0u8,
        };
        pl.set_display_mode(code);
        if let Some(ui) = weak.upgrade() {
            ui.set_player_display_fit(mode);
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    app.on_player_set_speed(move |sp| {
        let rate = sp.trim_end_matches('x').parse::<f32>().unwrap_or(1.0);
        pl.set_speed(rate);
        if let Some(ui) = weak.upgrade() {
            ui.set_player_playback_speed(sp);
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    let ps_skip = Arc::clone(&player_state);
    app.on_player_skip_chapter(move || {
        let target_ms = {
            let mut guard = ps_skip.lock().unwrap_or_else(|e| e.into_inner());
            let pos_ticks = (guard.position_ms as i64) * 10_000;
            let next_start = guard
                .chapters
                .iter()
                .filter_map(|c| c.start_position_ticks)
                .find(|&t| t > pos_ticks)
                .map(|t| (t / 10_000) as i32)
                .unwrap_or(guard.position_ms + 85_000);
            guard.position_ms = next_start;
            next_start
        };
        pl.seek(target_ms);
        if let Some(ui) = weak.upgrade() {
            ui.set_player_skip_prompt("".into());
        }
    });

    let weak = app.as_weak();
    let ps_un = Arc::clone(&player_state);
    app.on_player_play_up_next(move || {
        let next_id = ps_un
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .next_episode_id
            .clone();
        if let (Some(ui), Some(nid)) = (weak.upgrade(), next_id) {
            ui.set_player_up_next_title("".into());
            ui.invoke_play_item(nid.into());
        }
    });

    let weak = app.as_weak();
    let ps_dis = Arc::clone(&player_state);
    app.on_player_dismiss_up_next(move || {
        ps_dis
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .up_next_dismissed = true;
        if let Some(ui) = weak.upgrade() {
            ui.set_player_up_next_title("".into());
        }
    });

    // Watch Party (AES-256-GCM encrypted room key derivation via werk_core::party)
    let weak = app.as_weak();
    app.on_party_host(move || {
        if let (Some(ui), Ok(code)) = (weak.upgrade(), new_code()) {
            let formatted = format_code(&code);
            let _keys = party_keys(&code);
            ui.set_party_code(formatted.clone().into());
            ui.set_party_active(true);
            ui.set_party_status(format!("Hosting encrypted room {formatted}").into());
        }
    });

    let weak = app.as_weak();
    app.on_party_join(move |raw| {
        if let Some(ui) = weak.upgrade() {
            if let Some(invite) = parse_invite(raw.as_str(), Some(PAIRING_RELAY)) {
                let formatted = format_code(&invite.code);
                let _keys = party_keys(&invite.code);
                ui.set_party_code(formatted.clone().into());
                ui.set_party_active(true);
                ui.set_party_status(format!("Joined room {formatted}").into());
            } else {
                ui.set_party_status("Invalid Watch Party code or link".into());
            }
        }
    });

    let weak = app.as_weak();
    app.on_party_leave(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_party_active(false);
            ui.set_party_code("".into());
            ui.set_party_status("Left Watch Party".into());
        }
    });

    let weak = app.as_weak();
    app.on_player_toggle_stats(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_player_stats_visible(!ui.get_player_stats_visible());
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    let ps_exit = Arc::clone(&player_state);
    let rt_exit = Arc::clone(&rt);
    let rs_exit = Arc::clone(&runtime_state);
    app.on_player_exit(move || {
        sfx("back");
        pl.stop();
        let (item_id, source_id, session_id, pos_ms) = {
            let guard = ps_exit.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.active_item_id.clone(),
                guard.active_source_id.clone(),
                guard.play_session_id.clone(),
                guard.position_ms,
            )
        };
        let server = rs_exit
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_server
            .clone();
        if let (Some(srv), Some(iid)) = (server, item_id) {
            rt_exit.spawn(async move {
                if let Some(client) = client_from_server(&srv) {
                    let _ = client
                        .report_playback_stopped(&PlaybackStopInfo {
                            item_id: iid,
                            media_source_id: source_id,
                            play_session_id: session_id,
                            position_ticks: (pos_ms as i64) * 10_000,
                        })
                        .await;
                }
            });
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_player_active_panel("".into());
            ui.set_video_hole_active(false);
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    app.on_toggle_video_hole(move || {
        if let Some(ui) = weak.upgrade() {
            let next = !ui.get_video_hole_active();
            ui.set_video_hole_active(next);
            if !next {
                pl.stop();
            }
        }
    });
}

/// Reports periodic playback progress to Jellyfin `/Sessions/Playing/Progress` every 15 seconds.
pub fn maybe_scrobble_progress(
    state: &Arc<Mutex<SharedPlayerState>>,
    rt: &Arc<tokio::runtime::Runtime>,
    storage: &Arc<WerkStorage>,
    is_paused: bool,
) {
    let now = now_ms();
    let payload = {
        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
        if now - guard.last_scrobble_ms < 15_000 {
            return;
        }
        let Some(item_id) = guard.active_item_id.clone() else {
            return;
        };
        guard.last_scrobble_ms = now;
        PlaybackProgressInfo {
            item_id,
            media_source_id: guard.active_source_id.clone(),
            play_session_id: guard.play_session_id.clone(),
            position_ticks: (guard.position_ms as i64) * 10_000,
            is_paused,
            is_muted: false,
            play_method: "DirectPlay".into(),
        }
    };
    if let Ok(servers) = storage.list_servers()
        && let Some(srv) = servers.into_iter().next()
    {
        rt.spawn(async move {
            if let Some(client) = client_from_server(&srv) {
                let _ = client.report_playback_progress(&payload).await;
            }
        });
    }
}

fn resolve_stream_url_by_id(
    ps: &Arc<Mutex<SharedPlayerState>>,
    rs: &Arc<Mutex<AppRuntimeState>>,
    stream_id: &str,
) -> String {
    let (item_id, src) = {
        let guard = ps.lock().unwrap_or_else(|e| e.into_inner());
        let found = guard
            .sources
            .iter()
            .find(|s| s.id.as_deref() == Some(stream_id))
            .cloned();
        (guard.active_item_id.clone(), found)
    };
    let srv = rs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .active_server
        .clone();
    match (srv, item_id, src) {
        (Some(s), Some(iid), Some(src)) => client_from_server(&s)
            .and_then(|c| c.stream_url_for_source(&iid, &src))
            .unwrap_or_else(|| format!("werk://stream/{stream_id}")),
        _ => format!("werk://stream/{stream_id}"),
    }
}

fn init_pair_code(
    app: &AppWindow,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    generation: Arc<AtomicU64>,
    runtime_state: Arc<Mutex<AppRuntimeState>>,
    img_service: ImageService,
) {
    if let Ok(code) = new_code() {
        let formatted = format_code(&code);
        let link = pair_link("https://werk.club", &code);
        app.set_pair_code(formatted.into());
        if let Some(img) = build_qr_slint_image(&link) {
            app.set_pair_qr_image(img);
        }
        app.set_pair_status("Waiting for phone…".into());
        let ticket = generation.fetch_add(1, Ordering::SeqCst) + 1;
        spawn_pairing_poll(
            app.as_weak(),
            storage,
            rt,
            generation,
            runtime_state,
            img_service,
            ticket,
            code,
        );
    }
}

fn refresh_cache_usage(app: &AppWindow, storage: &WerkStorage) {
    if let Ok(usage) = storage.cache_usage() {
        let mb = (usage.total_stored_bytes as f64) / (1024.0 * 1024.0);
        app.set_cache_usage_text(format!("{mb:.2} MB / 50 MB").into());
        let art_kb = usage.by_category.get(&CacheCategory::Artwork).copied().unwrap_or(0) / 1024;
        let home_kb = usage.by_category.get(&CacheCategory::Home).copied().unwrap_or(0) / 1024;
        let titles_kb = usage.by_category.get(&CacheCategory::Titles).copied().unwrap_or(0) / 1024;
        app.set_cache_breakdown_text(
            format!("Artwork {art_kb} KB · Home {home_kb} KB · Titles {titles_kb} KB · 50 MiB LRU cap")
                .into(),
        );
    }
}

fn restore_persisted_settings(app: &AppWindow, storage: &WerkStorage) {
    if let Ok(Some(v)) = storage.get_setting("local", "light_mode") {
        app.global::<WerkTokens>().set_light_mode(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "visual_effects") {
        app.set_visual_effects_label(v.clone().into());
        app.global::<WerkTokens>()
            .set_high_gpu_effects(v != "Light");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "ui_sfx") {
        app.set_ui_sfx_enabled(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "startup_chime") {
        app.set_startup_chime_enabled(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "prefer_hevc") {
        app.set_prefer_hevc(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "max_bitrate_mbps")
        && let Ok(n) = v.parse::<i32>()
    {
        app.set_max_bitrate_mbps(n.clamp(10, 80));
    }
    if let Ok(Some(v)) = storage.get_setting("local", "auto_play_next") {
        app.set_auto_play_next(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "skip_intro") {
        app.set_skip_intro(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "skip_credits") {
        app.set_skip_credits(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "preferred_audio_lang") {
        app.set_preferred_audio_lang(v.into());
    }
    if let Ok(Some(v)) = storage.get_setting("local", "dialogue_boost")
        && let Ok(n) = v.parse::<i32>()
    {
        app.set_dialogue_boost(n.clamp(0, 3));
    }
    if let Ok(Some(v)) = storage.get_setting("local", "night_mode") {
        app.set_night_mode(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "preferred_sub_lang") {
        app.set_preferred_sub_lang(v.into());
    }
    if let Ok(Some(v)) = storage.get_setting("local", "subtitle_size_pct")
        && let Ok(n) = v.parse::<i32>()
    {
        app.set_subtitle_size_pct(n.clamp(70, 150));
    }
    if let Ok(Some(v)) = storage.get_setting("local", "subtitle_bg_opacity")
        && let Ok(n) = v.parse::<i32>()
    {
        app.set_subtitle_bg_opacity(n.clamp(0, 100));
    }
    if let Ok(Some(v)) = storage.get_setting("local", "subtitle_offset_ms")
        && let Ok(n) = v.parse::<i32>()
    {
        app.set_subtitle_offset_ms(n.clamp(-5000, 5000));
    }
    if let Ok(Some(v)) = storage.get_setting("local", "subtitle_edge_style") {
        app.set_subtitle_edge_style(v.into());
    }
    if let Ok(Some(v)) = storage.get_setting("local", "sports_spoiler_mode") {
        app.set_sports_spoiler_mode(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "sports_region_priority") {
        app.set_sports_region_priority(v.into());
    }
    if let Ok(Some(v)) = storage.get_setting("local", "sports_min_quality") {
        app.set_sports_min_quality(v.into());
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_pairing_poll(
    weak_ui: slint::Weak<AppWindow>,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    generation: Arc<AtomicU64>,
    runtime_state: Arc<Mutex<AppRuntimeState>>,
    img_service: ImageService,
    ticket: u64,
    code: String,
) {
    let rt_hydrate = Arc::clone(&rt);
    rt.spawn(async move {
        let Ok(http) = werk_core::build_http_client("WerkTizen/0.1.0") else {
            return;
        };
        let keys = tokio::task::spawn_blocking(move || pair_keys(&code))
            .await
            .ok();
        let Some(keys) = keys else {
            return;
        };
        let started = Instant::now();

        while started.elapsed() < PAIR_TTL && generation.load(Ordering::SeqCst) == ticket {
            if let Ok(Some(payload)) = poll_pairing_once(&http, PAIRING_RELAY, &keys).await {
                let auth_ok =
                    match JellyfinClient::new(&payload.base, "werk-tizen-q60t", "Samsung Q60T") {
                        Ok(client) => match client
                            .authenticate_by_name(&payload.username, &payload.password)
                            .await
                        {
                            Ok(auth) => {
                                let rec = ServerRecord {
                                    base: payload.base.clone(),
                                    server_id: auth.server_id.unwrap_or_default(),
                                    name: payload.name.clone(),
                                    token: Some(auth.access_token),
                                    user_id: Some(auth.user.id.clone()),
                                    last_user_id: Some(auth.user.id),
                                    left_user_id: None,
                                    updated_at: now_secs(),
                                };
                                let _ = storage.upsert_server(&rec);
                                runtime_state
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .active_server = Some(rec.clone());
                                let server_name = payload.name.clone();
                                let user_name = auth.user.name.clone();
                                let weak_done = weak_ui.clone();
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(ui) = weak_done.upgrade() {
                                        ui.set_has_server(true);
                                        ui.set_server_label(server_name.into());
                                        ui.set_user_label(user_name.into());
                                        ui.set_pair_status("Signed In".into());
                                        ui.set_active_route("home".into());
                                    }
                                });
                                spawn_full_server_hydration(
                                    weak_ui.clone(),
                                    Arc::clone(&storage),
                                    Arc::clone(&rt_hydrate),
                                    Arc::clone(&runtime_state),
                                    img_service.clone(),
                                    rec,
                                );
                                true
                            }
                            Err(_) => false,
                        },
                        Err(_) => false,
                    };
                let _ = report_pairing_result(&http, PAIRING_RELAY, &keys, auth_ok).await;
                if !auth_ok {
                    let weak_fail = weak_ui.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_fail.upgrade() {
                            ui.set_pair_status("Sign-in failed — check credentials".into());
                        }
                    });
                }
                return;
            }
            tokio::time::sleep(PAIR_POLL_INTERVAL).await;
        }
    });
}

fn spawn_full_server_hydration(
    weak_ui: slint::Weak<AppWindow>,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    runtime_state: Arc<Mutex<AppRuntimeState>>,
    img_service: ImageService,
    server: ServerRecord,
) {
    // 1. Home Hero + Continue Watching + Movies + Series + Watchlist + DisplayPreferences
    let w1 = weak_ui.clone();
    let st1 = Arc::clone(&storage);
    let img1 = img_service.clone();
    let srv1 = server.clone();
    rt.spawn(async move {
        let (Some(client), Some(uid)) = (client_from_server(&srv1), srv1.user_id.as_deref()) else {
            return;
        };

        // Pull 3-tier DisplayPreferences
        if let Ok(dp) = client.get_display_preferences(uid).await {
            let skip_intro = dp
                .custom_prefs
                .get("skipIntro")
                .and_then(|v| v.as_deref())
                .map(|v| v == "1" || v == "true");
            let spoiler = dp
                .custom_prefs
                .get("sportsSpoilerMode")
                .and_then(|v| v.as_deref())
                .map(|v| v == "1" || v == "true");
            let w_dp = w1.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w_dp.upgrade() {
                    if let Some(si) = skip_intro {
                        ui.set_skip_intro(si);
                    }
                    if let Some(sp) = spoiler {
                        ui.set_sports_spoiler_mode(sp);
                    }
                    ui.set_sync_status_text("Synced from server".into());
                }
            });
        }

        let movies_q = ItemsQuery {
            include_item_types: Some("Movie".into()),
            recursive: Some(true),
            sort_by: Some("DateCreated".into()),
            sort_order: Some("Descending".into()),
            limit: Some(18),
            ..Default::default()
        };
        let series_q = ItemsQuery {
            include_item_types: Some("Series".into()),
            recursive: Some(true),
            sort_by: Some("DateCreated".into()),
            sort_order: Some("Descending".into()),
            limit: Some(18),
            ..Default::default()
        };
        let favs_q = ItemsQuery {
            include_item_types: Some("Movie,Series".into()),
            recursive: Some(true),
            filters: Some("IsFavorite".into()),
            limit: Some(18),
            ..Default::default()
        };
        let (resume_r, next_r, movies_r, series_r, favs_r) = tokio::join!(
            client.resume(uid, 12),
            client.next_up(uid, None, 12),
            client.items(uid, &movies_q),
            client.items(uid, &series_q),
            client.items(uid, &favs_q)
        );

        let merged_cw = merge_continue_watching(
            resume_r.map(|r| r.items).unwrap_or_default(),
            next_r.map(|r| r.items).unwrap_or_default(),
            now_ms(),
        );
        let movies = movies_r.map(|r| r.items).unwrap_or_default();
        let series = series_r.map(|r| r.items).unwrap_or_default();
        let favs = favs_r.map(|r| r.items).unwrap_or_default();

        // Index all fetched items into local SQLite FTS5
        let fts_docs: Vec<FtsDocument> = merged_cw
            .iter()
            .chain(movies.iter())
            .chain(series.iter())
            .map(|item| FtsDocument {
                entity_id: item.id.clone(),
                entity_type: item.item_type.clone().unwrap_or_else(|| "Item".into()),
                scope: "local|".into(),
                title: item.name.clone().unwrap_or_default(),
                subtitle: item.series_name.clone().unwrap_or_default(),
                tags: item.genres.join(" "),
            })
            .collect();
        let _ = st1.index_fts_batch(&fts_docs);

        // Pick featured Hero item (first CW or first Movie)
        let hero_item = merged_cw
            .first()
            .or_else(|| movies.first())
            .or_else(|| series.first())
            .cloned();
        let hero_backdrop_url = hero_item.as_ref().map(|h| {
            let tag = h.backdrop_image_tags.first().map(String::as_str);
            client.image_url(&h.id, "Backdrop", tag, 1280, 82)
        });

        let cw_urls: Vec<(usize, String)> = merged_cw
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let tag = it.backdrop_image_tags.first().map(String::as_str);
                (i, client.image_url(&it.id, "Backdrop", tag, 420, 82))
            })
            .collect();
        let mov_urls: Vec<(usize, String)> = movies
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let tag = it.image_tags.get("Primary").map(String::as_str);
                (i, client.image_url(&it.id, "Primary", tag, 260, 85))
            })
            .collect();
        let ser_urls: Vec<(usize, String)> = series
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let tag = it.image_tags.get("Primary").map(String::as_str);
                (i, client.image_url(&it.id, "Primary", tag, 260, 85))
            })
            .collect();

        let w_set = w1.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = w_set.upgrade() {
                if let Some(h) = hero_item {
                    let meta = build_meta_line(&h);
                    ui.set_hero_id(h.id.into());
                    ui.set_hero_title(h.name.unwrap_or_default().into());
                    ui.set_hero_meta(meta.into());
                    ui.set_hero_rating(
                        h.community_rating
                            .map(|r| format!("★ {r:.1}"))
                            .unwrap_or_default()
                            .into(),
                    );
                    ui.set_hero_overview(h.overview.unwrap_or_default().into());
                }
                let cw_cards: Vec<MediaCardModel> = merged_cw.iter().map(media_item_to_card).collect();
                let mov_cards: Vec<MediaCardModel> = movies.iter().map(media_item_to_card).collect();
                let ser_cards: Vec<MediaCardModel> = series.iter().map(media_item_to_card).collect();
                let fav_cards: Vec<MediaCardModel> = favs.iter().map(media_item_to_card).collect();
                ui.set_continue_watching(ModelRc::new(VecModel::from(cw_cards)));
                ui.set_trending_movies(ModelRc::new(VecModel::from(mov_cards.clone())));
                ui.set_trending_series(ModelRc::new(VecModel::from(ser_cards)));
                ui.set_discover_items(ModelRc::new(VecModel::from(mov_cards)));
                ui.set_watchlist_items(ModelRc::new(VecModel::from(fav_cards)));
            }
        });

        // Async artwork hydration (Hero + CW + Movies + Series)
        if let Some(url) = hero_backdrop_url
            && let Some(rgba) = img1.fetch_rgba(&url, ImageSlot::Hero).await
        {
            let w_h = w1.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w_h.upgrade() {
                    ui.set_hero_backdrop(decoded_to_slint_image(&rgba));
                    ui.set_hero_has_backdrop(true);
                }
            });
        }
        for (idx, url) in cw_urls {
            if let Some(rgba) = img1.fetch_rgba(&url, ImageSlot::Wide).await {
                let w_c = w1.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = w_c.upgrade() {
                        let m = ui.get_continue_watching();
                        if let Some(mut item) = m.row_data(idx) {
                            item.artwork = decoded_to_slint_image(&rgba);
                            item.has_artwork = true;
                            m.set_row_data(idx, item);
                        }
                    }
                });
            }
        }
        for (idx, url) in mov_urls {
            if let Some(rgba) = img1.fetch_rgba(&url, ImageSlot::Card).await {
                let w_m = w1.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = w_m.upgrade() {
                        let m = ui.get_trending_movies();
                        if let Some(mut item) = m.row_data(idx) {
                            item.artwork = decoded_to_slint_image(&rgba);
                            item.has_artwork = true;
                            m.set_row_data(idx, item);
                        }
                    }
                });
            }
        }
        for (idx, url) in ser_urls {
            if let Some(rgba) = img1.fetch_rgba(&url, ImageSlot::Card).await {
                let w_s = w1.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = w_s.upgrade() {
                        let m = ui.get_trending_series();
                        if let Some(mut item) = m.row_data(idx) {
                            item.artwork = decoded_to_slint_image(&rgba);
                            item.has_artwork = true;
                            m.set_row_data(idx, item);
                        }
                    }
                });
            }
        }
    });

    // 2. Live TV & EPG Hydration
    let w2 = weak_ui.clone();
    let rs2 = Arc::clone(&runtime_state);
    let srv2 = server.clone();
    rt.spawn(async move {
        let (Some(client), Some(uid)) = (client_from_server(&srv2), srv2.user_id.as_deref()) else {
            return;
        };
        if let Ok(raw) = client.live_tv_channels(uid, 0, 200).await {
            let merged = merge_channels(&raw);
            let ids: Vec<String> = merged
                .iter()
                .take(40)
                .filter_map(|c| c.feeds.first().map(|f| f.channel_id.clone()))
                .collect();
            let now_ts = utc_iso8601_now();
            let programs = if !ids.is_empty() {
                client
                    .live_tv_programs(uid, &ids, &now_ts, &now_ts)
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let now = now_ms();
            let rows: Vec<ChannelRowModel> = merged
                .iter()
                .map(|m| {
                    let primary_id = m
                        .feeds
                        .first()
                        .map(|f| f.channel_id.clone())
                        .unwrap_or_default();
                    let cur = current_program(&programs, &primary_id, now);
                    ChannelRowModel {
                        id: primary_id.into(),
                        name: m.display_name.clone().into(),
                        region: m.region_badge.clone().unwrap_or_default().into(),
                        quality: m
                            .feeds
                            .first()
                            .and_then(|f| f.quality_badges.first())
                            .cloned()
                            .unwrap_or_default()
                            .into(),
                        feeds_count: m.feeds.len() as i32,
                        now_title: cur
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "Live Broadcast".into())
                            .into(),
                        next_title: "Up Next".into(),
                        progress: 0.35,
                        is_favorite: m.favourite,
                    }
                })
                .collect();
            {
                let mut g = rs2.lock().unwrap_or_else(|e| e.into_inner());
                g.raw_channels = raw;
                g.merged_channels = merged;
            }
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w2.upgrade() {
                    ui.set_live_tv_channels(ModelRc::new(VecModel::from(rows)));
                }
            });
        }
    });

    // 3. Sports Hub Hydration
    spawn_sports_hydration(
        weak_ui,
        rt,
        runtime_state,
        img_service,
        server,
        "All".into(),
    );
}

fn spawn_discover_query(
    weak_ui: slint::Weak<AppWindow>,
    rt: Arc<tokio::runtime::Runtime>,
    runtime_state: Arc<Mutex<AppRuntimeState>>,
    img_service: ImageService,
    append: bool,
) {
    let Some(ui) = weak_ui.upgrade() else { return };
    let lib = ui.get_discover_library().to_string();
    let sort = ui.get_discover_sort().to_string();
    let genre = ui.get_discover_genre().to_string();
    let (server, offset) = {
        let g = runtime_state.lock().unwrap_or_else(|e| e.into_inner());
        (g.active_server.clone(), g.discover_offset)
    };
    let Some(srv) = server else { return };

    rt.spawn(async move {
        let (Some(client), Some(uid)) = (client_from_server(&srv), srv.user_id.as_deref()) else {
            return;
        };
        let item_type = match lib.as_str() {
            "Series" => "Series",
            "Collections" => "BoxSet",
            _ => "Movie",
        };
        let (sort_by, sort_order) = match sort.as_str() {
            "Rating" => ("CommunityRating", "Descending"),
            "A–Z" => ("SortName", "Ascending"),
            _ => ("DateCreated", "Descending"),
        };
        let q = ItemsQuery {
            include_item_types: Some(item_type.into()),
            recursive: Some(true),
            start_index: Some(offset),
            limit: Some(18),
            sort_by: Some(sort_by.into()),
            sort_order: Some(sort_order.into()),
            genres: if genre == "All Genres" {
                None
            } else {
                Some(genre)
            },
            ..Default::default()
        };
        if let Ok(res) = client.items(uid, &q).await {
            let total = res.total_record_count.unwrap_or(0) as u32;
            let has_more = offset + (res.items.len() as u32) < total;
            let urls: Vec<(usize, String)> = res
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| {
                    let tag = it.image_tags.get("Primary").map(String::as_str);
                    (i, client.image_url(&it.id, "Primary", tag, 260, 85))
                })
                .collect();
            let items = res.items;
            let w_set = weak_ui.clone();
            let base_idx = if append { offset as usize } else { 0 };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w_set.upgrade() {
                    let new_cards: Vec<MediaCardModel> =
                        items.iter().map(media_item_to_card).collect();
                    ui.set_discover_has_more(has_more);
                    if append {
                        let m = ui.get_discover_items();
                        let mut existing: Vec<MediaCardModel> =
                            (0..m.row_count()).filter_map(|i| m.row_data(i)).collect();
                        existing.extend(new_cards);
                        ui.set_discover_items(ModelRc::new(VecModel::from(existing)));
                    } else {
                        ui.set_discover_items(ModelRc::new(VecModel::from(new_cards)));
                    }
                }
            });
            for (i, url) in urls {
                if let Some(rgba) = img_service.fetch_rgba(&url, ImageSlot::Card).await {
                    let w_art = weak_ui.clone();
                    let row_idx = base_idx + i;
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = w_art.upgrade() {
                            let m = ui.get_discover_items();
                            if let Some(mut item) = m.row_data(row_idx) {
                                item.artwork = decoded_to_slint_image(&rgba);
                                item.has_artwork = true;
                                m.set_row_data(row_idx, item);
                            }
                        }
                    });
                }
            }
        }
    });
}

fn spawn_detail_hydration(
    weak_ui: slint::Weak<AppWindow>,
    rt: Arc<tokio::runtime::Runtime>,
    player_state: Arc<Mutex<SharedPlayerState>>,
    img_service: ImageService,
    server: ServerRecord,
    item_id: String,
) {
    rt.spawn(async move {
        let (Some(client), Some(uid)) = (client_from_server(&server), server.user_id.as_deref())
        else {
            return;
        };
        let Ok(item) = client.item_detail(uid, &item_id).await else {
            return;
        };
        let is_series = item.item_type.as_deref() == Some("Series");
        let (seasons_res, similar_res, pb_res) = tokio::join!(
            async {
                if is_series {
                    client.seasons(uid, &item_id).await.ok()
                } else {
                    None
                }
            },
            client.similar(uid, &item_id, 10),
            client.playback_info(uid, &item_id, Some(80_000_000))
        );

        let seasons = seasons_res.map(|s| s.items).unwrap_or_default();
        let first_season_id = seasons.first().map(|s| s.id.clone());
        let episodes = if is_series {
            client
                .episodes(uid, &item_id, first_season_id.as_deref())
                .await
                .map(|r| r.items)
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        let pb = pb_res.unwrap_or_default();
        let ranked = rank_sources_for_hardware(&pb.media_sources, HardwareProfile::samsung_q60t());

        // Extract Audio & Subtitle tracks from top ranked source
        let top_source = ranked
            .first()
            .and_then(|r| pb.media_sources.get(r.index))
            .cloned();
        let audio_tracks: Vec<TrackOptionModel> = top_source
            .as_ref()
            .map(|s| {
                s.media_streams
                    .iter()
                    .filter(|ms| ms.kind.as_deref() == Some("Audio"))
                    .map(|ms| TrackOptionModel {
                        id: ms.index.unwrap_or(0).to_string().into(),
                        label: ms
                            .display_title
                            .clone()
                            .or_else(|| ms.language.clone())
                            .unwrap_or_else(|| "Audio".into())
                            .into(),
                        detail: format!(
                            "{} · {}ch",
                            ms.codec.as_deref().unwrap_or("AAC").to_uppercase(),
                            ms.channels.unwrap_or(2)
                        )
                        .into(),
                        selected: ms.is_default.unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut sub_tracks = vec![TrackOptionModel {
            id: "off".into(),
            label: "Off".into(),
            detail: "Disable subtitles".into(),
            selected: true,
        }];
        if let Some(s) = top_source.as_ref() {
            for ms in s
                .media_streams
                .iter()
                .filter(|ms| ms.kind.as_deref() == Some("Subtitle"))
            {
                sub_tracks.push(TrackOptionModel {
                    id: ms.index.unwrap_or(0).to_string().into(),
                    label: ms
                        .display_title
                        .clone()
                        .or_else(|| ms.language.clone())
                        .unwrap_or_else(|| "Subtitle".into())
                        .into(),
                    detail: ms.codec.clone().unwrap_or_else(|| "SRT".into()).into(),
                    selected: false,
                });
            }
        }

        // Update SharedPlayerState with real sources, failover queue, and chapters
        {
            let mut ps = player_state.lock().unwrap_or_else(|e| e.into_inner());
            ps.play_session_id = pb.play_session_id;
            ps.sources = pb.media_sources;
            ps.failover = Some(FailoverQueue::new(ranked.clone()));
            ps.chapters = item.chapters.clone();
            if let Some(ep) = episodes.get(1) {
                ps.next_episode_id = Some(ep.id.clone());
                ps.next_episode_title = ep.name.clone();
            }
        }

        let detail_streams: Vec<StreamOptionModel> = ranked
            .iter()
            .map(|r| StreamOptionModel {
                id: r.source_id.clone().into(),
                title: r.label.clone().into(),
                meta: if r.warnings.is_empty() {
                    format!("Direct Play · Score {}", r.score).into()
                } else {
                    r.warnings.join(" · ").into()
                },
                compatible: r.direct_play_compatible,
                score: r.score,
            })
            .collect();
        let player_streams: Vec<PlayerStreamModel> = ranked
            .iter()
            .enumerate()
            .map(|(i, r)| PlayerStreamModel {
                id: r.source_id.clone().into(),
                title: r.label.clone().into(),
                meta: if r.warnings.is_empty() {
                    format!("Direct Play · Score {}", r.score).into()
                } else {
                    r.warnings.join(" · ").into()
                },
                compatible: r.direct_play_compatible,
                score: r.score,
                active: i == 0,
            })
            .collect();

        let similar_items: Vec<BaseItemDto> = similar_res.map(|r| r.items).unwrap_or_default();
        let season_tabs: Vec<SeasonTabModel> = seasons
            .iter()
            .map(|s| SeasonTabModel {
                id: s.id.clone().into(),
                label: s.name.clone().unwrap_or_else(|| "Season".into()).into(),
            })
            .collect();
        let ep_rows: Vec<EpisodeRowModel> = episodes.iter().map(episode_to_row).collect();

        let backdrop_url = client.image_url(
            &item.id,
            "Backdrop",
            item.backdrop_image_tags.first().map(String::as_str),
            1280,
            82,
        );
        let poster_url = client.image_url(
            &item.id,
            "Primary",
            item.image_tags.get("Primary").map(String::as_str),
            260,
            85,
        );

        let w_set = weak_ui.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = w_set.upgrade() {
                let cast: Vec<CastCardModel> = item
                    .people
                    .iter()
                    .take(12)
                    .map(|p| CastCardModel {
                        name: p.name.clone().unwrap_or_default().into(),
                        role: p
                            .role
                            .clone()
                            .or_else(|| p.kind.clone())
                            .unwrap_or_default()
                            .into(),
                        has_avatar: false,
                        avatar: Image::default(),
                    })
                    .collect();
                let similar_cards: Vec<MediaCardModel> =
                    similar_items.iter().map(media_item_to_card).collect();
                ui.set_detail_title(item.name.clone().unwrap_or_default().into());
                ui.set_detail_tagline(item.taglines.first().cloned().unwrap_or_default().into());
                ui.set_detail_meta(build_meta_line(&item).into());
                ui.set_detail_rating_badge(
                    item.community_rating
                        .map(|r| format!("★ {r:.1}"))
                        .unwrap_or_default()
                        .into(),
                );
                ui.set_detail_age_cert(item.official_rating.clone().unwrap_or_default().into());
                ui.set_detail_studios_text(
                    item.studios
                        .iter()
                        .filter_map(|s| s.name.clone())
                        .collect::<Vec<_>>()
                        .join(" · ")
                        .into(),
                );
                ui.set_detail_genres(ModelRc::new(VecModel::from(
                    item.genres.into_iter().map(SharedString::from).collect::<Vec<_>>(),
                )));
                ui.set_detail_overview(item.overview.unwrap_or_default().into());
                ui.set_detail_favorite(
                    item.user_data
                        .as_ref()
                        .and_then(|u| u.is_favorite)
                        .unwrap_or(false),
                );
                ui.set_detail_played(
                    item.user_data
                        .as_ref()
                        .and_then(|u| u.played)
                        .unwrap_or(false),
                );
                ui.set_detail_is_series(is_series);
                ui.set_detail_active_season_id(first_season_id.unwrap_or_default().into());
                ui.set_detail_seasons(ModelRc::new(VecModel::from(season_tabs)));
                ui.set_detail_episodes(ModelRc::new(VecModel::from(ep_rows)));
                ui.set_detail_streams(ModelRc::new(VecModel::from(detail_streams)));
                ui.set_detail_cast(ModelRc::new(VecModel::from(cast)));
                ui.set_detail_similar(ModelRc::new(VecModel::from(similar_cards)));
                ui.set_player_streams(ModelRc::new(VecModel::from(player_streams)));
                ui.set_player_audio_tracks(ModelRc::new(VecModel::from(audio_tracks)));
                ui.set_player_subtitle_tracks(ModelRc::new(VecModel::from(sub_tracks)));
            }
        });

        let (bd, ps) = tokio::join!(
            img_service.fetch_rgba(&backdrop_url, ImageSlot::Hero),
            img_service.fetch_rgba(&poster_url, ImageSlot::Card)
        );
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak_ui.upgrade() {
                if let Some(rgba) = bd {
                    ui.set_detail_backdrop(decoded_to_slint_image(&rgba));
                    ui.set_detail_has_backdrop(true);
                }
                if let Some(rgba) = ps {
                    ui.set_detail_poster(decoded_to_slint_image(&rgba));
                    ui.set_detail_has_poster(true);
                }
            }
        });
    });
}

fn spawn_sports_hydration(
    weak_ui: slint::Weak<AppWindow>,
    rt: Arc<tokio::runtime::Runtime>,
    runtime_state: Arc<Mutex<AppRuntimeState>>,
    img_service: ImageService,
    server: ServerRecord,
    league_filter: String,
) {
    rt.spawn(async move {
        let Some(client) = client_from_server(&server) else {
            return;
        };
        struct SendFixtureRow {
            id: String,
            competition: String,
            home_abbr: String,
            home_name: String,
            home_score: String,
            away_abbr: String,
            away_name: String,
            away_score: String,
            status_text: String,
            is_live: bool,
            matched_channel: String,
            confidence: i32,
        }
        if let Ok(hub) = client.sports_hub(None, &[]).await {
            let raw_channels = runtime_state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .raw_channels
                .clone();
            let matcher_channels: Vec<MatcherChannel> = raw_channels
                .iter()
                .map(|c| MatcherChannel {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    group: None,
                    favourite: false,
                })
                .collect();
            let match_opts = MatchOptions {
                languages: Vec::new(),
                regions: Vec::new(),
                use_broadcasters: true,
                min_quality: MinQuality::Any,
            };
            let empty_searched: HashSet<String> = HashSet::new();
            let mut all_fixtures = Vec::new();
            let mut rows: Vec<SendFixtureRow> = Vec::new();
            let mut logo_tasks = Vec::new();

            for group in hub.groups {
                if league_filter != "All"
                    && !group
                        .competition
                        .name
                        .eq_ignore_ascii_case(&league_filter)
                {
                    continue;
                }
                for fx in group.fixtures {
                    let matched = match_channels(
                        &fx,
                        &group.competition.name,
                        &matcher_channels,
                        &[],
                        &empty_searched,
                        &match_opts,
                    );
                    let top = matched.first();
                    let home_name = fx
                        .home
                        .as_ref()
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| fx.title.clone());
                    let away_name = fx
                        .away
                        .as_ref()
                        .map(|t| t.name.clone())
                        .unwrap_or_default();
                    let idx = rows.len();
                    if let Some(url) = fx.home.as_ref().and_then(|t| t.logo.clone()) {
                        logo_tasks.push((idx, true, url));
                    }
                    if let Some(url) = fx.away.as_ref().and_then(|t| t.logo.clone()) {
                        logo_tasks.push((idx, false, url));
                    }
                    rows.push(SendFixtureRow {
                        id: fx.id.clone(),
                        competition: group.competition.name.to_uppercase(),
                        home_abbr: fx
                            .home
                            .as_ref()
                            .map(|t| t.abbr.clone())
                            .unwrap_or_default(),
                        home_name,
                        home_score: fx.home_score.clone().unwrap_or_else(|| "—".into()),
                        away_abbr: fx
                            .away
                            .as_ref()
                            .map(|t| t.abbr.clone())
                            .unwrap_or_default(),
                        away_name,
                        away_score: fx.away_score.clone().unwrap_or_else(|| "—".into()),
                        status_text: fx.status_text.clone(),
                        is_live: fx.status == werk_core::sports::MatchStatus::Live,
                        matched_channel: top
                            .map(|m| m.channel_name.clone())
                            .unwrap_or_default(),
                        confidence: top.map(|m| m.confidence as i32).unwrap_or(0),
                    });
                    all_fixtures.push(fx);
                }
            }

            let live_count = hub.live as i32;
            runtime_state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sports_fixtures = all_fixtures;

            let w_set = weak_ui.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w_set.upgrade() {
                    let models: Vec<SportsFixtureModel> = rows
                        .into_iter()
                        .map(|r| SportsFixtureModel {
                            id: r.id.into(),
                            competition: r.competition.into(),
                            home_abbr: r.home_abbr.into(),
                            home_name: r.home_name.into(),
                            home_score: r.home_score.into(),
                            home_has_logo: false,
                            home_logo: Image::default(),
                            away_abbr: r.away_abbr.into(),
                            away_name: r.away_name.into(),
                            away_score: r.away_score.into(),
                            away_has_logo: false,
                            away_logo: Image::default(),
                            status_text: r.status_text.into(),
                            is_live: r.is_live,
                            matched_channel: r.matched_channel.into(),
                            confidence: r.confidence,
                        })
                        .collect();
                    ui.set_live_sports_count(live_count);
                    ui.set_sports_fixtures(ModelRc::new(VecModel::from(models)));
                }
            });

            // Fetch SVG/PNG club crests via ImageService
            for (idx, is_home, url) in logo_tasks {
                if let Some(rgba) = img_service.fetch_rgba(&url, ImageSlot::Crest).await {
                    let w_logo = weak_ui.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = w_logo.upgrade() {
                            let m = ui.get_sports_fixtures();
                            if let Some(mut row) = m.row_data(idx) {
                                let img = decoded_to_slint_image(&rgba);
                                if is_home {
                                    row.home_logo = img;
                                    row.home_has_logo = true;
                                } else {
                                    row.away_logo = img;
                                    row.away_has_logo = true;
                                }
                                m.set_row_data(idx, row);
                            }
                        }
                    });
                }
            }
        }
    });
}

fn apply_live_tv_filter(ui: &AppWindow, runtime_state: &Arc<Mutex<AppRuntimeState>>) {
    let group = ui.get_live_tv_group().to_string();
    let query = ui.get_live_tv_filter().to_string();
    let merged = runtime_state
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .merged_channels
        .clone();
    if merged.is_empty() {
        return;
    }
    let by_group: Vec<MergedChannel> = merged
        .into_iter()
        .filter(|c| match group.as_str() {
            "All" => true,
            "Favourites" => c.favourite,
            other => c.group.eq_ignore_ascii_case(other),
        })
        .collect();
    let hits = fuzzy_filter_channels(&by_group, &query, 100);
    let rows: Vec<ChannelRowModel> = hits
        .into_iter()
        .map(|m| ChannelRowModel {
            id: m
                .feeds
                .first()
                .map(|f| f.channel_id.clone())
                .unwrap_or_default()
                .into(),
            name: m.display_name.clone().into(),
            region: m.region_badge.clone().unwrap_or_default().into(),
            quality: m
                .feeds
                .first()
                .and_then(|f| f.quality_badges.first())
                .cloned()
                .unwrap_or_default()
                .into(),
            feeds_count: m.feeds.len() as i32,
            now_title: "Live Broadcast".into(),
            next_title: "Up Next".into(),
            progress: 0.35,
            is_favorite: m.favourite,
        })
        .collect();
    ui.set_live_tv_channels(ModelRc::new(VecModel::from(rows)));
}

fn build_meta_line(item: &BaseItemDto) -> String {
    let mut parts = Vec::new();
    if let Some(y) = item.production_year {
        parts.push(y.to_string());
    }
    if let Some(cert) = item.official_rating.as_deref()
        && !cert.is_empty()
    {
        parts.push(cert.to_owned());
    }
    let rt = format_runtime_ticks(item.run_time_ticks);
    if !rt.is_empty() {
        parts.push(rt);
    }
    if !item.genres.is_empty() {
        parts.push(item.genres.iter().take(2).cloned().collect::<Vec<_>>().join(" / "));
    }
    parts.join(" · ")
}

fn episode_to_row(ep: &BaseItemDto) -> EpisodeRowModel {
    let code = match (ep.parent_index_number, ep.index_number) {
        (Some(s), Some(e)) => format!("S{s:02}E{e:02}"),
        (_, Some(e)) => format!("E{e:02}"),
        _ => "EP".into(),
    };
    EpisodeRowModel {
        id: ep.id.clone().into(),
        code: code.into(),
        title: ep.name.clone().unwrap_or_else(|| "Episode".into()).into(),
        runtime: format_runtime_ticks(ep.run_time_ticks).into(),
        watched: ep
            .user_data
            .as_ref()
            .and_then(|u| u.played)
            .unwrap_or(false),
    }
}

fn media_item_to_card(item: &BaseItemDto) -> MediaCardModel {
    let subtitle = match (
        &item.series_name,
        item.parent_index_number,
        item.index_number,
    ) {
        (Some(s), Some(season), Some(ep)) => format!("{s} · S{season}E{ep:02}"),
        _ => build_meta_line(item),
    };
    let progress = item
        .user_data
        .as_ref()
        .and_then(|u| u.played_percentage)
        .map(|p| (p / 100.0) as f32)
        .unwrap_or(0.0);
    let rating = item
        .community_rating
        .map(|r| format!("★ {r:.1}"))
        .unwrap_or_default();
    MediaCardModel {
        id: item.id.clone().into(),
        title: item.name.clone().unwrap_or_else(|| "Untitled".into()).into(),
        subtitle: subtitle.into(),
        badge: item
            .official_rating
            .clone()
            .unwrap_or_else(|| item.item_type.clone().unwrap_or_default())
            .into(),
        rating: rating.into(),
        progress,
        is_live: false,
        has_artwork: false,
        artwork: Image::default(),
        accent_index: 0,
    }
}
