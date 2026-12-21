pub mod controller;

slint::include_modules!();

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use slint::{ComponentHandle, Model};
    use werk_core::subtitles::{SubtitleFormat, SubtitleTrack};
    use werk_storage::{TIZEN_L1_BUDGET_BYTES, WerkStorage};

    use crate::controller::{
        PlaybackBackend, SharedPlayerState, apply_player_tick, build_qr_slint_image,
        wire_app_controller,
    };
    use crate::{AppWindow, WerkTokens};

    #[derive(Default)]
    struct RecordingPlayer {
        events: Mutex<Vec<String>>,
    }

    impl PlaybackBackend for RecordingPlayer {
        fn open(&self, url: &str, _ua: &str, _cookie: &str, start_ms: i32, blank_srt: bool) {
            self.events
                .lock()
                .unwrap()
                .push(format!("open:{url}:{start_ms}:{blank_srt}"));
        }
        fn set_paused(&self, paused: bool) {
            self.events.lock().unwrap().push(format!("paused:{paused}"));
        }
        fn seek(&self, position_ms: i32) {
            self.events
                .lock()
                .unwrap()
                .push(format!("seek:{position_ms}"));
        }
        fn stop(&self) {
            self.events.lock().unwrap().push("stop".into());
        }
    }

    #[test]
    fn headless_slint_ui_navigation_settings_search_and_player_work_end_to_end() {
        i_slint_backend_testing::init_no_event_loop();

        let rt = Arc::new(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap(),
        );
        let storage = Arc::new(WerkStorage::open_in_memory(TIZEN_L1_BUDGET_BYTES).unwrap());
        let player = Arc::new(RecordingPlayer::default());
        let pstate = Arc::new(Mutex::new(SharedPlayerState::default()));
        let sfx_hits = Arc::new(Mutex::new(Vec::<&'static str>::new()));

        let app = AppWindow::new().unwrap();
        let sfx_rec = Arc::clone(&sfx_hits);
        wire_app_controller(
            &app,
            Arc::clone(&storage),
            Arc::clone(&rt),
            player.clone(),
            Arc::clone(&pstate),
            Arc::new(move |k| sfx_rec.lock().unwrap().push(k)),
        );

        // QR matrix image generated at startup
        assert!(build_qr_slint_image("werk://pair/23456-789AB").is_some());

        // Navigation + SFX
        app.invoke_navigate("sports".into());
        assert_eq!(app.get_active_route(), "sports");
        app.invoke_toggle_spoiler_mode();
        assert!(app.get_sports_spoiler_mode());
        assert_eq!(
            storage
                .get_setting("local", "sports_spoiler_mode")
                .unwrap()
                .as_deref(),
            Some("1")
        );

        // Theme persistence
        app.invoke_toggle_theme();
        assert!(app.global::<WerkTokens>().get_light_mode());
        assert_eq!(
            storage
                .get_setting("local", "light_mode")
                .unwrap()
                .as_deref(),
            Some("1")
        );

        // FTS5 local search
        app.invoke_submit_search("Dune".into());
        assert!(app.get_search_results().row_count() >= 1);

        // Title detail + PlaybackBackend dispatch + custom subtitle cue tick
        app.invoke_open_item("sev".into());
        assert_eq!(app.get_active_route(), "detail");
        assert!(app.get_detail_streams().row_count() >= 1);

        app.invoke_play_item("detail".into());
        assert!(app.get_video_hole_active());
        app.invoke_player_toggle_play();
        assert!(!app.get_player_is_playing());

        let srt = "1\n00:00:05,000 --> 00:00:10,000\nLess, but better.\n";
        pstate.lock().unwrap().active_subtitle_track =
            Some(SubtitleTrack::parse(srt, SubtitleFormat::Srt).unwrap());
        apply_player_tick(&app, &pstate, 6_000, 60_000);
        assert_eq!(app.get_player_active_subtitle(), "Less, but better.");
        assert_eq!(app.get_player_elapsed(), "00:06");

        app.invoke_player_exit();
        assert!(!app.get_video_hole_active());

        let events = player.events.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|e| e.starts_with("open:werk://play/detail"))
        );
        assert!(events.iter().any(|e| e == "paused:true"));
        assert!(events.iter().any(|e| e == "stop"));
        assert!(!sfx_hits.lock().unwrap().is_empty());
    }
}
