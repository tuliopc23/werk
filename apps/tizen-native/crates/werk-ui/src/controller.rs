use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use slint::{
    ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use werk_core::jellyfin::{BaseItemDto, JellyfinClient, MediaSourceInfo, merge_continue_watching};
use werk_core::pairing::{
    PAIR_POLL_INTERVAL, PAIR_TTL, format_code, new_code, pair_keys, pair_link, poll_pairing_once,
    render_qr_matrix, report_pairing_result,
};
use werk_core::playback::{HardwareProfile, rank_sources_for_hardware};
use werk_core::subtitles::SubtitleTrack;
use werk_storage::{FtsDocument, ServerRecord, WerkStorage};

use crate::{
    AppWindow, ChannelRowModel, EpisodeRowModel, MediaCardModel, SportsFixtureModel,
    StandingRowModel, StreamOptionModel, WerkTokens,
};

/// Platform-agnostic hardware playback backend.
/// Implemented by `TizenPlaybackBackend` (AVPlay over C# FFI) and `MockPlaybackBackend` (desktop preview).
pub trait PlaybackBackend: Send + Sync + 'static {
    fn open(&self, url: &str, user_agent: &str, cookie: &str, start_ms: i32, use_blank_srt: bool);
    fn set_paused(&self, paused: bool);
    fn seek(&self, position_ms: i32);
    fn stop(&self);
}

#[derive(Default)]
pub struct SharedPlayerState {
    pub active_subtitle_track: Option<SubtitleTrack>,
    pub subtitle_offset_ms: i32,
    pub duration_ms: i32,
    pub position_ms: i32,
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

/// Updates progress bar, timestamps, and custom Slint subtitle cue from hardware AVPlay position ticks.
pub fn apply_player_tick(
    app: &AppWindow,
    state: &Arc<Mutex<SharedPlayerState>>,
    position_ms: i32,
    duration_ms: i32,
) {
    let cue_text = {
        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
        guard.position_ms = position_ms;
        if duration_ms > 0 {
            guard.duration_ms = duration_ms;
        }
        guard
            .active_subtitle_track
            .as_ref()
            .and_then(|t| t.active_text(position_ms as i64, guard.subtitle_offset_ms))
            .unwrap_or_default()
    };

    if duration_ms > 0 {
        let pct = (position_ms as f32 / duration_ms as f32).clamp(0.0, 1.0);
        app.set_player_progress(pct);
        app.set_player_duration(format_mm_ss(duration_ms).into());
    }
    app.set_player_elapsed(format_mm_ss(position_ms).into());
    app.set_player_active_subtitle(cue_text.into());
}

/// Shared UI state controller wired into both `werk-desktop-preview` and `werk-tizen-ffi`.
pub fn wire_app_controller(
    app: &AppWindow,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    player: Arc<dyn PlaybackBackend>,
    player_state: Arc<Mutex<SharedPlayerState>>,
    on_sfx: Arc<dyn Fn(&'static str) + Send + Sync>,
) {
    restore_persisted_settings(app, &storage);
    hydrate_initial_models(app, &storage);

    // If a Jellyfin server is already saved in SQLite, hydrate live shelves asynchronously
    if let Ok(servers) = storage.list_servers()
        && let Some(active_server) = servers.into_iter().next()
    {
        app.set_server_label(active_server.name.clone().into());
        if let Some(uid) = &active_server.user_id {
            app.set_user_label(uid.clone().into());
        }
        spawn_jellyfin_hydration(
            app.as_weak(),
            Arc::clone(&storage),
            Arc::clone(&rt),
            active_server,
        );
    }

    // Navigation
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

    // Persisted Settings toggles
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

    // Discover filters
    let weak = app.as_weak();
    app.on_select_discover_library(move |lib| {
        if let Some(ui) = weak.upgrade() {
            ui.set_discover_library(lib);
        }
    });

    let weak = app.as_weak();
    app.on_cycle_discover_sort(move || {
        if let Some(ui) = weak.upgrade() {
            let next = match ui.get_discover_sort().as_str() {
                "Newest" => "Rating",
                "Rating" => "A–Z",
                _ => "Newest",
            };
            ui.set_discover_sort(next.into());
        }
    });

    // Sports Hub
    let weak = app.as_weak();
    app.on_select_sports_league(move |lg| {
        if let Some(ui) = weak.upgrade() {
            ui.set_sports_league(lg);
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
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    app.on_watch_match(move |id| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            ui.set_player_title("Arsenal vs Manchester City".into());
            ui.set_player_subtitle("Premier League · BR| ESPN 4K 60fps (98% EPG match)".into());
            ui.set_player_stream_badge("4K 60fps · Live IPTV".into());
            ui.set_player_active_subtitle("".into());
            ui.set_player_is_playing(true);
            ui.set_video_hole_active(true);
            pl.open(&format!("werk://sports/{id}"), "WerkTizen/1.0", "", 0, true);
        }
    });

    // Live TV
    let weak = app.as_weak();
    app.on_select_live_tv_group(move |g| {
        if let Some(ui) = weak.upgrade() {
            ui.set_live_tv_group(g);
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    app.on_tune_channel(move |id| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            ui.set_player_title(format!("Live Channel · {id}").into());
            ui.set_player_subtitle("Direct Stream · Instant Failover Armed".into());
            ui.set_player_stream_badge("LIVE · 50fps".into());
            ui.set_player_is_playing(true);
            ui.set_video_hole_active(true);
            pl.open(&format!("werk://livetv/{id}"), "WerkTizen/1.0", "", 0, true);
        }
    });

    // Search (FTS5 local index + history)
    let weak = app.as_weak();
    let st = Arc::clone(&storage);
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
                badge: "FTS5".into(),
                progress: 0.0,
                is_live: false,
                accent_index: 0,
            })
            .collect();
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
    });

    let weak = app.as_weak();
    app.on_clear_search(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_search_query("".into());
            ui.set_search_results(ModelRc::new(VecModel::from(Vec::<MediaCardModel>::new())));
        }
    });

    // Title Detail & Playback
    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    app.on_open_item(move |id| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            let current = ui.get_active_route();
            if current != "detail" {
                ui.set_previous_route(current);
            }
            populate_detail_view(&ui, id.as_str());
            ui.set_active_route("detail".into());
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    app.on_play_item(move |id| {
        sfx("confirm");
        if let Some(ui) = weak.upgrade() {
            let title = if id == "detail" && !ui.get_detail_title().is_empty() {
                ui.get_detail_title()
            } else {
                ui.get_hero_title()
            };
            ui.set_player_title(title);
            ui.set_player_subtitle("4K HEVC Main10 · HDR10 · EAC3 5.1".into());
            ui.set_player_stream_badge("4K HEVC · Direct Play".into());
            ui.set_player_active_subtitle("Good design is as little design as possible.".into());
            ui.set_player_is_playing(true);
            ui.set_video_hole_active(true);
            pl.open(&format!("werk://play/{id}"), "WerkTizen/1.0", "", 0, true);
        }
    });

    let weak = app.as_weak();
    app.on_detail_toggle_favorite(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_detail_favorite(!ui.get_detail_favorite());
        }
    });

    let weak = app.as_weak();
    app.on_detail_toggle_played(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_detail_played(!ui.get_detail_played());
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    app.on_detail_select_stream(move |stream_id| {
        if let Some(ui) = weak.upgrade() {
            ui.set_player_title(ui.get_detail_title());
            ui.set_player_subtitle(format!("Selected stream · {stream_id}").into());
            ui.set_player_is_playing(true);
            ui.set_video_hole_active(true);
            pl.open(
                &format!("werk://stream/{stream_id}"),
                "WerkTizen/1.0",
                "",
                0,
                true,
            );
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

    // QR Connect (with live background PBKDF2 + AES-256-GCM relay polling)
    let pair_generation = Arc::new(AtomicU64::new(0));
    let weak = app.as_weak();
    let st_pair = Arc::clone(&storage);
    let rt_pair = Arc::clone(&rt);
    let gen_pair = Arc::clone(&pair_generation);
    app.on_regenerate_pair_code(move || {
        if let Some(ui) = weak.upgrade()
            && let Ok(code) = new_code()
        {
            let formatted = format_code(&code);
            let link = pair_link("https://werk.club", &code);
            ui.set_pair_code(formatted.into());
            if let Some(img) = build_qr_slint_image(&link) {
                ui.set_pair_qr_image(img);
            }
            ui.set_pair_status("Waiting for phone…".into());
            let ticket = gen_pair.fetch_add(1, Ordering::SeqCst) + 1;
            spawn_pairing_poll(
                weak.clone(),
                Arc::clone(&st_pair),
                Arc::clone(&rt_pair),
                Arc::clone(&gen_pair),
                ticket,
                code,
            );
        }
    });

    let weak = app.as_weak();
    let st = Arc::clone(&storage);
    let rt_manual = Arc::clone(&rt);
    app.on_connect_manual_server(move |url| {
        if let Some(ui) = weak.upgrade() {
            let trimmed = url.trim().to_owned();
            if trimmed.is_empty() {
                return;
            }
            let rec = ServerRecord {
                base: trimmed.clone(),
                server_id: String::new(),
                name: trimmed.clone(),
                token: None,
                user_id: Some("Werk User".into()),
                last_user_id: None,
                left_user_id: None,
                updated_at: now_secs(),
            };
            let _ = st.upsert_server(&rec);
            ui.set_server_label(trimmed.into());
            ui.set_pair_status("Connected".into());
            ui.set_active_route("home".into());
            spawn_jellyfin_hydration(weak.clone(), Arc::clone(&st), Arc::clone(&rt_manual), rec);
        }
    });

    // Settings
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
            ui.set_cache_usage_text("0.0 MB / 50 MB".into());
        }
    });

    // Player Controls wired directly to PlaybackBackend (AVPlay / Mock)
    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    app.on_player_toggle_play(move || {
        if let Some(ui) = weak.upgrade() {
            let next_playing = !ui.get_player_is_playing();
            ui.set_player_is_playing(next_playing);
            pl.set_paused(!next_playing);
        }
    });

    let weak = app.as_weak();
    let pl = Arc::clone(&player);
    let pstate = Arc::clone(&player_state);
    app.on_player_seek_relative(move |delta_sec| {
        if let Some(ui) = weak.upgrade() {
            let target_ms = {
                let mut guard = pstate.lock().unwrap_or_else(|e| e.into_inner());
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
    app.on_player_toggle_stats(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_player_stats_visible(!ui.get_player_stats_visible());
        }
    });

    let weak = app.as_weak();
    let sfx = Arc::clone(&on_sfx);
    let pl = Arc::clone(&player);
    app.on_player_exit(move || {
        sfx("back");
        pl.stop();
        if let Some(ui) = weak.upgrade() {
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
    if let Ok(Some(v)) = storage.get_setting("local", "auto_play_next") {
        app.set_auto_play_next(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "skip_intro") {
        app.set_skip_intro(v == "1");
    }
    if let Ok(Some(v)) = storage.get_setting("local", "sports_spoiler_mode") {
        app.set_sports_spoiler_mode(v == "1");
    }
}

fn spawn_pairing_poll(
    weak_ui: slint::Weak<AppWindow>,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    generation: Arc<AtomicU64>,
    ticket: u64,
    code: String,
) {
    let rt_hydrate = Arc::clone(&rt);
    rt.spawn(async move {
        let Ok(http) = werk_core::build_http_client("WerkTizen/0.1.0") else {
            return;
        };
        // Derive PBKDF2-HMAC-SHA256 (600,000 iters) off the UI thread
        let keys = tokio::task::spawn_blocking(move || pair_keys(&code))
            .await
            .ok();
        let Some(keys) = keys else {
            return;
        };
        let relay = "https://moderately-enough-quail.edgecompute.app";
        let started = Instant::now();

        while started.elapsed() < PAIR_TTL && generation.load(Ordering::SeqCst) == ticket {
            if let Ok(Some(payload)) = poll_pairing_once(&http, relay, &keys).await {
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
                                let server_name = payload.name.clone();
                                let user_name = auth.user.name.clone();
                                let weak_done = weak_ui.clone();
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(ui) = weak_done.upgrade() {
                                        ui.set_server_label(server_name.into());
                                        ui.set_user_label(user_name.into());
                                        ui.set_pair_status("Signed In".into());
                                        ui.set_active_route("home".into());
                                    }
                                });
                                spawn_jellyfin_hydration(
                                    weak_ui.clone(),
                                    Arc::clone(&storage),
                                    Arc::clone(&rt_hydrate),
                                    rec,
                                );
                                true
                            }
                            Err(_) => false,
                        },
                        Err(_) => false,
                    };
                let _ = report_pairing_result(&http, relay, &keys, auth_ok).await;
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

fn spawn_jellyfin_hydration(
    weak_ui: slint::Weak<AppWindow>,
    storage: Arc<WerkStorage>,
    rt: Arc<tokio::runtime::Runtime>,
    server: ServerRecord,
) {
    rt.spawn(async move {
        let Ok(mut client) = JellyfinClient::new(&server.base, "werk-tizen-q60t", "Samsung Q60T")
        else {
            return;
        };
        if let Some(tok) = &server.token {
            client = client.with_token(tok.clone());
        }
        let Some(uid) = server.user_id.as_deref() else {
            return;
        };
        let resume = client
            .resume(uid, 12)
            .await
            .map(|r| r.items)
            .unwrap_or_default();
        let next_up = client
            .next_up(uid, None, 12)
            .await
            .map(|r| r.items)
            .unwrap_or_default();
        let merged = merge_continue_watching(resume, next_up, now_ms());
        if merged.is_empty() {
            return;
        }
        let fts_docs: Vec<FtsDocument> = merged
            .iter()
            .map(|item| FtsDocument {
                entity_id: item.id.clone(),
                entity_type: item.item_type.clone().unwrap_or_else(|| "Item".into()),
                scope: "local|".into(),
                title: item.name.clone().unwrap_or_default(),
                subtitle: item.series_name.clone().unwrap_or_default(),
                tags: "jellyfin".into(),
            })
            .collect();
        let _ = storage.index_fts_batch(&fts_docs);

        let cards: Vec<MediaCardModel> = merged.iter().map(media_item_to_card).collect();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak_ui.upgrade() {
                ui.set_continue_watching(ModelRc::new(VecModel::from(cards)));
            }
        });
    });
}

fn media_item_to_card(item: &BaseItemDto) -> MediaCardModel {
    let subtitle = match (
        &item.series_name,
        item.parent_index_number,
        item.index_number,
    ) {
        (Some(s), Some(season), Some(ep)) => format!("{s} · S{season}E{ep:02}"),
        _ => item
            .production_year
            .map(|y| y.to_string())
            .unwrap_or_else(|| item.item_type.clone().unwrap_or_default()),
    };
    let progress = item
        .user_data
        .as_ref()
        .and_then(|u| u.played_percentage)
        .map(|p| (p / 100.0) as f32)
        .unwrap_or(0.0);
    card(
        &item.id,
        item.name.as_deref().unwrap_or("Untitled"),
        &subtitle,
        "LIVE",
        progress,
        false,
    )
}

fn hydrate_initial_models(app: &AppWindow, storage: &WerkStorage) {
    if let Ok(code) = new_code() {
        let formatted = format_code(&code);
        app.set_pair_code(formatted.clone().into());
        if let Some(img) = build_qr_slint_image(&format!("werk://pair/{formatted}")) {
            app.set_pair_qr_image(img);
        }
    }

    let cw = vec![
        card(
            "sev-s2e4",
            "Severance",
            "S2 · E04 · 32m left",
            "4K HDR10",
            0.58,
            false,
        ),
        card(
            "andor-s2e1",
            "Andor",
            "S2 · E01 · 18m left",
            "4K HEVC",
            0.72,
            false,
        ),
        card(
            "dune-2",
            "Dune: Part Two",
            "1h 12m left",
            "4K HDR10",
            0.44,
            false,
        ),
    ];
    let movies = vec![
        card(
            "dune-2",
            "Dune: Part Two",
            "2024 · Sci-Fi",
            "4K",
            0.0,
            false,
        ),
        card(
            "blade-2049",
            "Blade Runner 2049",
            "2017 · Sci-Fi",
            "4K HDR",
            0.0,
            false,
        ),
        card("arrival", "Arrival", "2016 · Drama", "4K", 0.0, false),
        card(
            "interstellar",
            "Interstellar",
            "2014 · Sci-Fi",
            "4K",
            0.0,
            false,
        ),
        card("heat", "Heat", "1995 · Crime", "4K", 0.0, false),
        card("sicario", "Sicario", "2015 · Thriller", "4K", 0.0, false),
    ];
    let series = vec![
        card("sev", "Severance", "2022 · 2 Seasons", "4K", 0.0, false),
        card("andor", "Andor", "2022 · 2 Seasons", "4K", 0.0, false),
        card("shogun", "Shōgun", "2024 · 1 Season", "4K HDR", 0.0, false),
        card(
            "slow-horses",
            "Slow Horses",
            "2022 · 4 Seasons",
            "4K",
            0.0,
            false,
        ),
        card("silo", "Silo", "2023 · 2 Seasons", "4K", 0.0, false),
    ];

    let fts_docs: Vec<FtsDocument> = movies
        .iter()
        .chain(series.iter())
        .map(|m| FtsDocument {
            entity_id: m.id.to_string(),
            entity_type: "item".into(),
            scope: "local|".into(),
            title: m.title.to_string(),
            subtitle: m.subtitle.to_string(),
            tags: m.badge.to_string(),
        })
        .collect();
    let _ = storage.index_fts_batch(&fts_docs);

    app.set_continue_watching(ModelRc::new(VecModel::from(cw)));
    app.set_trending_movies(ModelRc::new(VecModel::from(movies.clone())));
    app.set_trending_series(ModelRc::new(VecModel::from(series)));
    app.set_discover_items(ModelRc::new(VecModel::from(movies.clone())));
    app.set_watchlist_items(ModelRc::new(VecModel::from(movies)));

    let fixtures = vec![
        SportsFixtureModel {
            id: "pl-1".into(),
            competition: "PREMIER LEAGUE".into(),
            home_abbr: "ARS".into(),
            home_name: "Arsenal".into(),
            home_score: "2".into(),
            away_abbr: "MCI".into(),
            away_name: "Manchester City".into(),
            away_score: "1".into(),
            status_text: "LIVE 68'".into(),
            is_live: true,
            matched_channel: "BR| ESPN 4K".into(),
            confidence: 98,
        },
        SportsFixtureModel {
            id: "bra-1".into(),
            competition: "BRASILEIRÃO".into(),
            home_abbr: "FLA".into(),
            home_name: "Flamengo".into(),
            home_score: "1".into(),
            away_abbr: "PAL".into(),
            away_name: "Palmeiras".into(),
            away_score: "1".into(),
            status_text: "LIVE 52'".into(),
            is_live: true,
            matched_channel: "BR| Premiere FHD".into(),
            confidence: 95,
        },
        SportsFixtureModel {
            id: "ucl-1".into(),
            competition: "CHAMPIONS LEAGUE".into(),
            home_abbr: "RMA".into(),
            home_name: "Real Madrid".into(),
            home_score: "—".into(),
            away_abbr: "BAY".into(),
            away_name: "Bayern Munich".into(),
            away_score: "—".into(),
            status_text: "17:00".into(),
            is_live: false,
            matched_channel: "BR| TNT Sports 4K".into(),
            confidence: 86,
        },
    ];
    app.set_sports_fixtures(ModelRc::new(VecModel::from(fixtures)));

    let standings = vec![
        StandingRowModel {
            rank: 1,
            team: "Arsenal".into(),
            played: 18,
            diff: "+24".into(),
            points: 42,
        },
        StandingRowModel {
            rank: 2,
            team: "Liverpool".into(),
            played: 18,
            diff: "+21".into(),
            points: 40,
        },
        StandingRowModel {
            rank: 3,
            team: "Manchester City".into(),
            played: 18,
            diff: "+18".into(),
            points: 37,
        },
        StandingRowModel {
            rank: 4,
            team: "Chelsea".into(),
            played: 18,
            diff: "+14".into(),
            points: 34,
        },
    ];
    app.set_sports_standings(ModelRc::new(VecModel::from(standings)));

    let channels = vec![
        ChannelRowModel {
            id: "espn-br".into(),
            name: "ESPN".into(),
            region: "BR".into(),
            quality: "4K 60fps".into(),
            feeds_count: 3,
            now_title: "Premier League: Arsenal vs Man City".into(),
            next_title: "SportsCenter".into(),
            progress: 0.68,
        },
        ChannelRowModel {
            id: "premiere-br".into(),
            name: "Premiere Clubes".into(),
            region: "BR".into(),
            quality: "FHD 50fps".into(),
            feeds_count: 2,
            now_title: "Brasileirão: Flamengo vs Palmeiras".into(),
            next_title: "Troca de Passes".into(),
            progress: 0.54,
        },
        ChannelRowModel {
            id: "sky-pl-uk".into(),
            name: "Sky Sports Premier League".into(),
            region: "UK".into(),
            quality: "4K RAW".into(),
            feeds_count: 2,
            now_title: "Super Sunday Live".into(),
            next_title: "Match Choice".into(),
            progress: 0.42,
        },
    ];
    app.set_live_tv_channels(ModelRc::new(VecModel::from(channels)));

    if let Ok(usage) = storage.cache_usage() {
        let mb = (usage.total_stored_bytes as f64) / (1024.0 * 1024.0);
        app.set_cache_usage_text(format!("{mb:.2} MB / 50 MB").into());
    }
}

fn populate_detail_view(ui: &AppWindow, id: &str) {
    let is_series = matches!(id, "hero" | "sev" | "sev-s2e4" | "andor" | "andor-s2e1");
    ui.set_detail_is_series(is_series);
    if is_series {
        ui.set_detail_title("Severance".into());
        ui.set_detail_meta("2022–2025 · Sci-Fi Thriller · 2 Seasons · 4K HDR10".into());
        ui.set_detail_overview(
            "Mark leads a team of office workers whose memories have been surgically divided between their work and personal lives."
                .into(),
        );
        let eps = vec![
            EpisodeRowModel {
                id: "s2e1".into(),
                code: "S02E01".into(),
                title: "Hello, Ms. Cobel".into(),
                runtime: "52m".into(),
                watched: true,
            },
            EpisodeRowModel {
                id: "s2e2".into(),
                code: "S02E02".into(),
                title: "Goodbye, Mrs. Selvig".into(),
                runtime: "48m".into(),
                watched: true,
            },
            EpisodeRowModel {
                id: "s2e3".into(),
                code: "S02E03".into(),
                title: "Who Is Alive?".into(),
                runtime: "55m".into(),
                watched: true,
            },
            EpisodeRowModel {
                id: "s2e4".into(),
                code: "S02E04".into(),
                title: "Woe's Hollow".into(),
                runtime: "58m".into(),
                watched: false,
            },
        ];
        ui.set_detail_episodes(ModelRc::new(VecModel::from(eps)));
    } else {
        ui.set_detail_title("Dune: Part Two".into());
        ui.set_detail_meta("2024 · Sci-Fi Adventure · 2h 46m · 4K HDR10".into());
        ui.set_detail_overview(
            "Paul Atreides unites with the Fremen while on a warpath of revenge against the conspirators who destroyed his family."
                .into(),
        );
        ui.set_detail_episodes(ModelRc::new(VecModel::from(Vec::<EpisodeRowModel>::new())));
    }

    let sample_sources = vec![
        MediaSourceInfo {
            id: Some("st-hevc-4k".into()),
            name: Some("4K HEVC Main10 · HDR10 · EAC3 5.1".into()),
            container: Some("mkv".into()),
            bitrate: Some(28_400_000),
            supports_direct_play: Some(true),
            media_streams: vec![],
            ..Default::default()
        },
        MediaSourceInfo {
            id: Some("st-1080p".into()),
            name: Some("1080p H.264 · AC3 5.1".into()),
            container: Some("mp4".into()),
            bitrate: Some(12_100_000),
            supports_direct_play: Some(true),
            media_streams: vec![],
            ..Default::default()
        },
    ];
    let ranked = rank_sources_for_hardware(&sample_sources, HardwareProfile::samsung_q60t());
    let streams: Vec<StreamOptionModel> = ranked
        .into_iter()
        .map(|r| {
            let meta = if r.warnings.is_empty() {
                format!(
                    "{} · Score {}",
                    if r.direct_play_compatible {
                        "Direct Play"
                    } else {
                        "Fallback"
                    },
                    r.score
                )
            } else {
                r.warnings.join(" · ")
            };
            StreamOptionModel {
                id: r.source_id.into(),
                title: r.label.into(),
                meta: meta.into(),
                compatible: r.direct_play_compatible,
                score: r.score,
            }
        })
        .collect();
    ui.set_detail_streams(ModelRc::new(VecModel::from(streams)));
}

fn card(
    id: &str,
    title: &str,
    subtitle: &str,
    badge: &str,
    progress: f32,
    is_live: bool,
) -> MediaCardModel {
    MediaCardModel {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        badge: badge.into(),
        progress,
        is_live,
        accent_index: 0,
    }
}
