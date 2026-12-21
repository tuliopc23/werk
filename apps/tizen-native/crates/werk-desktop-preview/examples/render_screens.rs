use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};
use werk_storage::{TIZEN_L1_BUDGET_BYTES, WerkStorage};
use werk_ui::controller::{PlaybackBackend, SharedPlayerState, wire_app_controller};
use werk_ui::{AppWindow, WerkTokens};

struct NoopPlayer;
impl PlaybackBackend for NoopPlayer {
    fn open(&self, _: &str, _: &str, _: &str, _: i32, _: bool) {}
    fn set_paused(&self, _: bool) {}
    fn seek(&self, _: i32) {}
    fn stop(&self) {}
}

struct SnapshotPlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for SnapshotPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
}

fn render_png(window: &MinimalSoftwareWindow, width: u32, height: u32, path: &PathBuf) {
    slint::platform::update_timers_and_animations();
    window.draw_if_needed(|renderer| {
        let mut buf = vec![Rgb8Pixel::new(0, 0, 0); (width * height) as usize];
        renderer.render(&mut buf, width as usize);
        let mut raw = Vec::with_capacity((width * height * 3) as usize);
        for px in buf {
            raw.push(px.r);
            raw.push(px.g);
            raw.push(px.b);
        }
        let img = image::RgbImage::from_raw(width, height, raw).expect("rgb image");
        img.save(path).expect("save png");
    });
}

fn main() -> anyhow::Result<()> {
    let out_dir = PathBuf::from("/tmp/werk-screens");
    fs::create_dir_all(&out_dir)?;

    let width = 1920u32;
    let height = 1080u32;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    window.set_size(PhysicalSize::new(width, height));

    slint::platform::set_platform(Box::new(SnapshotPlatform {
        window: window.clone(),
    }))
    .map_err(|e| anyhow::anyhow!("set_platform failed: {e}"))?;

    werk_core::install_crypto_provider();
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?,
    );
    let storage = Arc::new(WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES)?);
    let player_state = Arc::new(Mutex::new(SharedPlayerState::default()));

    let app = AppWindow::new()?;
    app.show()?;
    wire_app_controller(
        &app,
        Arc::clone(&storage),
        Arc::clone(&rt),
        Arc::new(NoopPlayer),
        Arc::clone(&player_state),
        Arc::new(|_| {}),
        true,
    );

    // 1. Splash screen
    app.set_boot_ready(false);
    app.set_splash_progress(0.65);
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("01_splash.png"));

    // Dismiss splash
    app.set_boot_ready(true);
    app.global::<WerkTokens>().set_light_mode(false);

    // 2. Home (Dark)
    app.set_active_route("home".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("02_home_dark.png"));

    // 3. Discover
    app.set_active_route("discover".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("03_discover.png"));

    // 4. Sports + Match Detail sheet
    app.set_active_route("sports".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("04_sports.png"));

    app.invoke_open_match_detail("fx-1".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("04b_sports_match_sheet.png"));
    app.set_sports_match_sheet_open(false);

    // 5. Live TV
    app.set_active_route("live-tv".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("05_live_tv.png"));

    // 6. Search (with query)
    app.set_active_route("search".into());
    app.set_search_query("Dune".into());
    app.invoke_submit_search("Dune".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("06_search.png"));

    // 7. Title Detail
    app.invoke_open_item("movie-1".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("07_title_detail.png"));

    // 8. Settings (Dark)
    app.set_active_route("settings".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("08_settings_dark.png"));

    // 9. Settings (Light theme)
    app.global::<WerkTokens>().set_light_mode(true);
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("09_settings_light.png"));
    app.global::<WerkTokens>().set_light_mode(false);

    // 10. Connect (QR + Manual Sign-In)
    app.set_active_route("connect".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("10_connect.png"));

    // 11. Player OSD + Stream Switcher panel
    app.set_active_route("home".into());
    app.invoke_play_item("movie-1".into());
    app.set_player_osd_visible(true);
    app.set_player_active_subtitle("The sleeper must awaken.".into());
    app.set_player_skip_prompt("Skip Intro".into());
    app.set_player_stats_visible(true);
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("11_player_osd.png"));

    app.set_player_active_panel("streams".into());
    window.request_redraw();
    render_png(&window, width, height, &out_dir.join("12_player_streams_panel.png"));

    println!("Rendered 13 screens to {}", out_dir.display());
    Ok(())
}
