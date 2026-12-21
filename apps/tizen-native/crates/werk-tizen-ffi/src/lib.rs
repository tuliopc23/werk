pub mod abi;

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::ffi::{CStr, CString, c_char, c_void};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use abi::{WerkHostCallbacks, WerkHostConfig, WerkKey, WerkLifecycle, WerkSfx};
use slint::ComponentHandle;
use slint::platform::femtovg_renderer::{FemtoVGRenderer, OpenGLInterface};
use slint::platform::{Key, Platform, PlatformError, Renderer, WindowAdapter, WindowEvent};
use werk_storage::{TIZEN_L1_BUDGET_BYTES, WerkStorage};
use werk_ui::controller::{
    PlaybackBackend, SharedPlayerState, apply_player_error, apply_player_tick,
    maybe_scrobble_progress, wire_app_controller,
};
use werk_ui::{AppWindow, WerkTokens};

/// Minimum valid surface dimension — guards against Samsung Tizen's known `1x1` first-frame bug.
const MIN_VALID_SURFACE_W: u32 = 320;
const MIN_VALID_SURFACE_H: u32 = 240;

struct TizenPlaybackBackend {
    cbs: WerkHostCallbacks,
}

impl PlaybackBackend for TizenPlaybackBackend {
    fn open(&self, url: &str, user_agent: &str, cookie: &str, start_ms: i32, use_blank_srt: bool) {
        if let Some(f) = self.cbs.player_open {
            let c_url = CString::new(url).unwrap_or_default();
            let c_ua = CString::new(user_agent).unwrap_or_default();
            let c_cookie = CString::new(cookie).unwrap_or_default();
            unsafe {
                f(
                    self.cbs.user_data,
                    c_url.as_ptr(),
                    c_ua.as_ptr(),
                    c_cookie.as_ptr(),
                    start_ms,
                    use_blank_srt,
                );
            }
        }
    }

    fn set_paused(&self, paused: bool) {
        if let Some(f) = self.cbs.player_set_paused {
            unsafe { f(self.cbs.user_data, paused) };
        }
    }

    fn seek(&self, position_ms: i32) {
        if let Some(f) = self.cbs.player_seek {
            unsafe { f(self.cbs.user_data, position_ms) };
        }
    }

    fn set_audio_track(&self, track_index: i32) {
        if let Some(f) = self.cbs.player_set_audio_track {
            unsafe { f(self.cbs.user_data, track_index) };
        }
    }

    fn set_display_mode(&self, mode: u8) {
        if let Some(f) = self.cbs.player_set_display_mode {
            unsafe { f(self.cbs.user_data, mode) };
        }
    }

    fn set_speed(&self, rate: f32) {
        if let Some(f) = self.cbs.player_set_speed {
            unsafe { f(self.cbs.user_data, rate) };
        }
    }

    fn stop(&self) {
        if let Some(f) = self.cbs.player_stop {
            unsafe { f(self.cbs.user_data) };
        }
    }
}

struct TizenGlInterface {
    cbs: WerkHostCallbacks,
}

// Safety: forwards directly to the Tizen EGL context owned by TVGLApplication.
unsafe impl OpenGLInterface for TizenGlInterface {
    fn ensure_current(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let Some(f) = self.cbs.gl_make_current {
            let ok = unsafe { f(self.cbs.user_data) };
            if !ok {
                return Err("Tizen EGL make_current returned false".into());
            }
        }
        Ok(())
    }

    fn swap_buffers(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let Some(f) = self.cbs.gl_swap_buffers {
            let ok = unsafe { f(self.cbs.user_data) };
            if !ok {
                return Err("Tizen EGL swap_buffers returned false".into());
            }
        }
        Ok(())
    }

    fn resize(
        &self,
        _width: NonZeroU32,
        _height: NonZeroU32,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        Ok(())
    }

    fn get_proc_address(&self, name: &CStr) -> *const c_void {
        match self.cbs.gl_get_proc_address {
            Some(f) => unsafe { f(self.cbs.user_data, name.as_ptr()) },
            None => std::ptr::null(),
        }
    }
}

struct TizenWindowAdapter {
    window: slint::Window,
    renderer: FemtoVGRenderer,
    size: Cell<slint::PhysicalSize>,
    cbs: WerkHostCallbacks,
}

impl WindowAdapter for TizenWindowAdapter {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn size(&self) -> slint::PhysicalSize {
        self.size.get()
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn request_redraw(&self) {
        if let Some(f) = self.cbs.request_redraw {
            unsafe { f(self.cbs.user_data) };
        }
    }
}

struct TizenPlatform {
    adapter: Rc<TizenWindowAdapter>,
    start: Instant,
}

impl Platform for TizenPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.adapter.clone())
    }

    fn duration_since_start(&self) -> std::time::Duration {
        self.start.elapsed()
    }
}

pub struct WerkApp {
    ui: AppWindow,
    adapter: Rc<TizenWindowAdapter>,
    storage: Arc<WerkStorage>,
    player: Arc<dyn PlaybackBackend>,
    player_state: Arc<Mutex<SharedPlayerState>>,
    rt: Arc<tokio::runtime::Runtime>,
    cbs: WerkHostCallbacks,
    boot_start: Instant,
    last_frame: RefCell<Instant>,
    peak_frame_ms: Cell<f32>,
    surface_valid: Cell<bool>,
    chime_played: Cell<bool>,
}

unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

fn dispatch_slint_key(window: &slint::Window, key: Key) {
    let text: slint::SharedString = key.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Initializes the Rust + Slint 1.19.1 FemtoVG runtime on Tizen 4.0-5.5.
///
/// # Safety
/// `cfg` and `cbs` must be valid non-null pointers for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_init(
    cfg: *const WerkHostConfig,
    cbs: *const WerkHostCallbacks,
) -> *mut WerkApp {
    if cfg.is_null() || cbs.is_null() {
        return std::ptr::null_mut();
    }
    let cfg = unsafe { &*cfg };
    let cbs = unsafe { *cbs };

    werk_core::install_crypto_provider();

    let data_dir = unsafe { cstr_to_string(cfg.data_dir) };
    let tizen_ver = unsafe { cstr_to_string(cfg.tizen_version) };
    let model = unsafe { cstr_to_string(cfg.model_name) };

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => Arc::new(rt),
        Err(_) => return std::ptr::null_mut(),
    };

    let db_path = if data_dir.is_empty() {
        None
    } else {
        Some(PathBuf::from(&data_dir).join("werk.db"))
    };

    let storage = match db_path {
        Some(path) => WerkStorage::open(path, TIZEN_L1_BUDGET_BYTES),
        None => WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES),
    };
    let storage = match storage {
        Ok(s) => Arc::new(s),
        Err(_) => return std::ptr::null_mut(),
    };

    let gl = TizenGlInterface { cbs };
    let renderer = match FemtoVGRenderer::new(gl) {
        Ok(r) => r,
        Err(_) => return std::ptr::null_mut(),
    };

    let valid_initial = cfg.width >= MIN_VALID_SURFACE_W && cfg.height >= MIN_VALID_SURFACE_H;
    let init_w = if valid_initial { cfg.width } else { 1920 };
    let init_h = if valid_initial { cfg.height } else { 1080 };

    let adapter = Rc::new_cyclic(|weak| TizenWindowAdapter {
        window: slint::Window::new(weak.clone()),
        renderer,
        size: Cell::new(slint::PhysicalSize::new(init_w, init_h)),
        cbs,
    });

    let _ = slint::platform::set_platform(Box::new(TizenPlatform {
        adapter: adapter.clone(),
        start: Instant::now(),
    }));

    let ui = match AppWindow::new() {
        Ok(u) => u,
        Err(_) => return std::ptr::null_mut(),
    };

    ui.set_platform_info(format!("Werk Native · Tizen {tizen_ver} · {model}").into());

    let storage_summary = match storage.smoke_test() {
        Ok(s) => s,
        Err(e) => format!("SQLite err: {e}"),
    };
    ui.set_storage_status(storage_summary.into());

    let player_backend: Arc<dyn PlaybackBackend> = Arc::new(TizenPlaybackBackend { cbs });
    let player_state = Arc::new(Mutex::new(SharedPlayerState::default()));
    let sfx_cb = cbs.sfx_play;
    let sfx_ud = cbs.user_data as usize;
    wire_app_controller(
        &ui,
        Arc::clone(&storage),
        Arc::clone(&rt),
        Arc::clone(&player_backend),
        Arc::clone(&player_state),
        Arc::new(move |kind| {
            if let Some(f) = sfx_cb {
                let sfx = match kind {
                    "confirm" => WerkSfx::Confirm,
                    "back" => WerkSfx::Back,
                    "chime" => WerkSfx::Chime,
                    _ => WerkSfx::Focus,
                };
                unsafe { f(sfx_ud as *mut c_void, sfx) };
            }
        }),
        false, // STRICT production mode: zero sample data on TV
    );

    let weak_ui = ui.as_weak();
    rt.spawn(async move {
        let result =
            match werk_core::probe_https("https://moderately-enough-quail.edgecompute.app").await {
                Ok(code) => format!("HTTPS OK (HTTP {code})"),
                Err(err) => format!("HTTPS Err: {err}"),
            };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak_ui.upgrade() {
                app.set_https_status(result.into());
            }
        });
    });

    let _ = ui.show();

    Box::into_raw(Box::new(WerkApp {
        ui,
        adapter,
        storage,
        player: player_backend,
        player_state,
        rt,
        cbs,
        boot_start: Instant::now(),
        last_frame: RefCell::new(Instant::now()),
        peak_frame_ms: Cell::new(0.0),
        surface_valid: Cell::new(valid_initial),
        chime_played: Cell::new(false),
    }))
}

/// Handles EGL surface resize, ignoring Samsung's degenerate `1x1` first-frame reports.
///
/// # Safety
/// `app` must be a valid pointer returned by `werk_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_resize(app: *mut WerkApp, width: u32, height: u32, scale: f32) {
    let Some(app) = (unsafe { app.as_ref() }) else {
        return;
    };
    if width < MIN_VALID_SURFACE_W || height < MIN_VALID_SURFACE_H {
        return;
    }
    app.surface_valid.set(true);
    let scale = if scale > 0.0 { scale } else { 1.0 };
    app.adapter
        .size
        .set(slint::PhysicalSize::new(width, height));
    app.adapter
        .window
        .dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
    app.adapter.window.dispatch_event(WindowEvent::Resized {
        size: slint::LogicalSize::new(width as f32 / scale, height as f32 / scale),
    });
}

/// Renders one frame of the Slint FemtoVG scene and drives the branded boot gate.
///
/// # Safety
/// `app` must be a valid pointer returned by `werk_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_render_frame(app: *mut WerkApp) {
    let Some(app) = (unsafe { app.as_ref() }) else {
        return;
    };
    if !app.surface_valid.get() {
        return;
    }

    if !app.chime_played.replace(true)
        && app.ui.get_startup_chime_enabled()
        && let Some(play_sfx) = app.cbs.sfx_play
    {
        unsafe { play_sfx(app.cbs.user_data, WerkSfx::Chime) };
    }

    let dt_ms = {
        let mut last = app.last_frame.borrow_mut();
        let dt = last.elapsed().as_secs_f32() * 1000.0;
        *last = Instant::now();
        dt
    };
    if dt_ms < 250.0 && dt_ms > app.peak_frame_ms.get() {
        app.peak_frame_ms.set(dt_ms);
    }

    if !app.ui.get_boot_ready() {
        let progress = (app.boot_start.elapsed().as_secs_f32() / 2.5).clamp(0.0, 1.0);
        app.ui.set_splash_progress(progress);
        if progress >= 1.0 {
            let peak = app.peak_frame_ms.get();
            let full_effects = peak < 34.0;
            app.ui
                .global::<WerkTokens>()
                .set_high_gpu_effects(full_effects);
            app.ui.set_gpu_tier_status(
                format!(
                    "Tier: {} (peak {:.1}ms)",
                    if full_effects { "Full" } else { "Light" },
                    peak
                )
                .into(),
            );
            app.ui.set_boot_ready(true);
        }
    }

    slint::platform::update_timers_and_animations();
    let _ = app.adapter.renderer.render();
}

/// Pushes hardware AVPlay position/duration ticks to update OSD progress, custom Slint subtitles,
/// Skip Intro/Credits, Up-Next countdown, and 15s Jellyfin playback scrobbling.
///
/// # Safety
/// `app` must be a valid pointer returned by `werk_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_player_tick(app: *mut WerkApp, position_ms: i32, duration_ms: i32) {
    let Some(app) = (unsafe { app.as_ref() }) else {
        return;
    };
    apply_player_tick(&app.ui, &app.player_state, position_ms, duration_ms);
    maybe_scrobble_progress(
        &app.player_state,
        &app.rt,
        &app.storage,
        !app.ui.get_player_is_playing(),
    );
}

/// Invoked by the Tizen AVPlay host when a hardware decode or stream error occurs,
/// automatically advancing `FailoverQueue` to the next ranked Q60T stream.
///
/// # Safety
/// `app` must be a valid pointer returned by `werk_init`; `error_msg` may be null or a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_player_error(app: *mut WerkApp, error_msg: *const c_char) {
    let Some(app) = (unsafe { app.as_ref() }) else {
        return;
    };
    let msg = unsafe { cstr_to_string(error_msg) };
    apply_player_error(&app.ui, &app.player_state, &app.player, &msg);
}

/// Dispatches Samsung remote key events into the Slint UI.
///
/// # Safety
/// `app` must be a valid pointer returned by `werk_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_on_key(app: *mut WerkApp, key: WerkKey, pressed: bool) {
    let Some(app) = (unsafe { app.as_ref() }) else {
        return;
    };
    if !pressed {
        return;
    }
    app.ui.set_last_key(format!("{key:?}").into());
    if !app.ui.get_boot_ready() {
        app.ui.set_boot_ready(true);
        return;
    }
    if app.ui.get_video_hole_active() {
        app.ui.set_player_osd_visible(true);
        app.player_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_osd_touch = Some(Instant::now());
    }
    match key {
        WerkKey::Up => dispatch_slint_key(&app.adapter.window, Key::UpArrow),
        WerkKey::Down => dispatch_slint_key(&app.adapter.window, Key::DownArrow),
        WerkKey::Left => dispatch_slint_key(&app.adapter.window, Key::LeftArrow),
        WerkKey::Right => dispatch_slint_key(&app.adapter.window, Key::RightArrow),
        WerkKey::Enter => dispatch_slint_key(&app.adapter.window, Key::Return),
        WerkKey::Back => {
            if app.ui.get_video_hole_active() {
                if !app.ui.get_player_active_panel().is_empty() {
                    app.ui.set_player_active_panel("".into());
                } else {
                    app.ui.invoke_player_exit();
                }
            } else if app.ui.get_sports_match_sheet_open() {
                app.ui.set_sports_match_sheet_open(false);
            } else if app.ui.get_active_route() == "detail" {
                app.ui.invoke_detail_back();
            } else if app.ui.get_active_route() != "home" && app.ui.get_has_server() {
                app.ui.invoke_navigate("home".into());
            }
        }
        WerkKey::PlayPause | WerkKey::Play | WerkKey::Pause => {
            if app.ui.get_video_hole_active() {
                app.ui.invoke_player_toggle_play();
            } else if !app.ui.get_hero_id().is_empty() {
                app.ui.invoke_play_item(app.ui.get_hero_id());
            }
        }
        WerkKey::Stop => app.ui.invoke_player_exit(),
        WerkKey::Rewind => app.ui.invoke_player_seek_relative(-15),
        WerkKey::FastForward => app.ui.invoke_player_seek_relative(30),
        WerkKey::ChannelUp => app.ui.invoke_channel_step(1),
        WerkKey::ChannelDown => app.ui.invoke_channel_step(-1),
        WerkKey::Red => app.ui.invoke_toggle_theme(),
        WerkKey::Green => app.ui.invoke_toggle_video_hole(),
        WerkKey::Yellow => app.ui.invoke_player_toggle_stats(),
        WerkKey::Exit => {
            if let Some(exit) = app.cbs.app_exit {
                unsafe { exit(app.cbs.user_data) };
            }
        }
        _ => {}
    }
}

/// Handles Tizen application lifecycle events (Pause, Resume, LowMemory, Terminate).
///
/// # Safety
/// `app` must be a valid pointer returned by `werk_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_lifecycle(app: *mut WerkApp, event: WerkLifecycle) {
    let Some(app) = (unsafe { app.as_ref() }) else {
        return;
    };
    if event == WerkLifecycle::LowMemory {
        app.storage.evict_l1();
    }
}

/// Destroys the WerkApp instance cleanly on termination.
///
/// # Safety
/// `app` must be null or a valid pointer returned by `werk_init`, called at most once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_destroy(app: *mut WerkApp) {
    if !app.is_null() {
        drop(unsafe { Box::from_raw(app) });
    }
}
