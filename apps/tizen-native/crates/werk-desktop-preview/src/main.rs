use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slint::ComponentHandle;
use werk_storage::{TIZEN_L1_BUDGET_BYTES, WerkStorage};
use werk_ui::controller::{PlaybackBackend, SharedPlayerState, wire_app_controller};
use werk_ui::{AppWindow, WerkTokens};

struct MockPlaybackBackend;

impl PlaybackBackend for MockPlaybackBackend {
    fn open(&self, url: &str, _ua: &str, _cookie: &str, start_ms: i32, use_blank_srt: bool) {
        tracing::info!(url, start_ms, use_blank_srt, "desktop preview AVPlay open");
    }
    fn set_paused(&self, paused: bool) {
        tracing::info!(paused, "desktop preview AVPlay set_paused");
    }
    fn seek(&self, position_ms: i32) {
        tracing::info!(position_ms, "desktop preview AVPlay seek");
    }
    fn set_audio_track(&self, track_index: i32) {
        tracing::info!(track_index, "desktop preview AVPlay set_audio_track");
    }
    fn set_display_mode(&self, mode: u8) {
        tracing::info!(mode, "desktop preview AVPlay set_display_mode");
    }
    fn set_speed(&self, rate: f32) {
        tracing::info!(rate, "desktop preview AVPlay set_speed");
    }
    fn stop(&self) {
        tracing::info!("desktop preview AVPlay stop");
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let demo_mode = std::env::args().any(|a| a == "--demo");

    werk_core::install_crypto_provider();
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?,
    );

    let app = AppWindow::new()?;
    app.set_platform_info("Werk Desktop Preview · 1920×1080 · Rust + Slint 1.19.1".into());

    let storage = Arc::new(WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES)?);
    let storage_result = match storage.smoke_test() {
        Ok(msg) => msg,
        Err(err) => format!("Storage error: {err}"),
    };
    app.set_storage_status(storage_result.into());

    let player_state = Arc::new(Mutex::new(SharedPlayerState::default()));
    wire_app_controller(
        &app,
        Arc::clone(&storage),
        Arc::clone(&rt),
        Arc::new(MockPlaybackBackend),
        Arc::clone(&player_state),
        Arc::new(|sfx| {
            tracing::debug!(sfx, "desktop preview sfx");
        }),
        demo_mode,
    );

    let weak_probe = app.as_weak();
    let rt_probe = Arc::clone(&rt);
    let run_https_probe = move || {
        let weak = weak_probe.clone();
        rt_probe.spawn(async move {
            let status =
                match werk_core::probe_https("https://moderately-enough-quail.edgecompute.app")
                    .await
                {
                    Ok(code) => format!("HTTPS OK (HTTP {code})"),
                    Err(err) => format!("Offline / Err: {err}"),
                };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_https_status(status.into());
                }
            });
        });
    };
    run_https_probe();

    // Branded loading screen choreography timer (60fps, 2500ms) + frame-time probe
    let boot_start = Instant::now();
    let mut last_tick = Instant::now();
    let mut max_frame_ms: f32 = 0.0;
    let timer = slint::Timer::default();
    let weak_timer = app.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(16),
        move || {
            let dt_ms = last_tick.elapsed().as_secs_f32() * 1000.0;
            last_tick = Instant::now();
            if dt_ms < 250.0 {
                max_frame_ms = max_frame_ms.max(dt_ms);
            }
            let elapsed = boot_start.elapsed().as_secs_f32();
            let progress = (elapsed / 2.5).clamp(0.0, 1.0);
            if let Some(ui) = weak_timer.upgrade() {
                ui.set_splash_progress(progress);
                if progress >= 1.0 && !ui.get_boot_ready() {
                    let full_effects = max_frame_ms < 34.0;
                    ui.global::<WerkTokens>().set_high_gpu_effects(full_effects);
                    ui.set_gpu_tier_status(
                        format!(
                            "Tier: {} (peak {:.1}ms)",
                            if full_effects { "Full" } else { "Light" },
                            max_frame_ms
                        )
                        .into(),
                    );
                    ui.set_boot_ready(true);
                }
            }
        },
    );

    let weak_rerun = app.as_weak();
    let rt_rerun = Arc::clone(&rt);
    app.on_run_probes(move || {
        if let Some(ui) = weak_rerun.upgrade() {
            ui.set_https_status("Probing…".into());
        }
        let weak = weak_rerun.clone();
        rt_rerun.spawn(async move {
            let status =
                match werk_core::probe_https("https://moderately-enough-quail.edgecompute.app")
                    .await
                {
                    Ok(code) => format!("HTTPS OK (HTTP {code})"),
                    Err(err) => format!("Offline / Err: {err}"),
                };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_https_status(status.into());
                }
            });
        });
    });

    app.run()?;
    Ok(())
}
