pub mod controller;
pub mod demo;
pub mod images;

slint::include_modules!();

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use slint::{ComponentHandle, Model};
    use werk_core::jellyfin::MediaSourceInfo;
    use werk_core::playback::{FailoverQueue, HardwareProfile, rank_sources_for_hardware};
    use werk_core::subtitles::{SubtitleFormat, SubtitleTrack};
    use werk_storage::{TIZEN_L1_BUDGET_BYTES, WerkStorage};

    use crate::controller::{
        PlaybackBackend, SharedPlayerState, apply_player_error, apply_player_tick,
        build_qr_slint_image, wire_app_controller,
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
        fn set_audio_track(&self, track_index: i32) {
            self.events
                .lock()
                .unwrap()
                .push(format!("audio:{track_index}"));
        }
        fn set_display_mode(&self, mode: u8) {
            self.events.lock().unwrap().push(format!("fit:{mode}"));
        }
        fn set_speed(&self, rate: f32) {
            self.events
                .lock()
                .unwrap()
                .push(format!("speed:{rate:.2}"));
        }
        fn stop(&self) {
            self.events.lock().unwrap().push("stop".into());
        }
    }

    #[test]
    fn headless_slint_ui_navigation_settings_search_player_panels_and_failover() {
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
            true,
        );

        // QR matrix image generated at startup
        assert!(build_qr_slint_image("werk://pair/23456-789AB").is_some());

        // Navigation + SFX + Sports Match Detail Sheet
        app.invoke_navigate("sports".into());
        assert_eq!(app.get_active_route(), "sports");
        app.invoke_open_match_detail("pl-1".into());
        assert!(app.get_sports_match_sheet_open());
        app.invoke_toggle_spoiler_mode();
        assert!(app.get_sports_spoiler_mode());

        // Interactive Settings persistence (Theme, Bitrate, Dialogue Boost, Subtitle Size/Offset)
        app.invoke_toggle_theme();
        assert!(app.global::<WerkTokens>().get_light_mode());
        app.invoke_adjust_max_bitrate(-20);
        assert_eq!(app.get_max_bitrate_mbps(), 60);
        app.invoke_adjust_dialogue_boost(2);
        assert_eq!(app.get_dialogue_boost(), 2);
        app.invoke_adjust_subtitle_offset(250);
        assert_eq!(app.get_subtitle_offset_ms(), 250);

        // On-screen TV keyboard + FTS5 local search
        app.invoke_search_append_char("D".into());
        app.invoke_search_append_char("u".into());
        app.invoke_search_append_char("n".into());
        app.invoke_search_append_char("e".into());
        app.invoke_submit_search(app.get_search_query());
        assert!(app.get_search_results().row_count() >= 1);

        // Title detail + PlaybackBackend dispatch + Player Overlay panels (Audio, Fit, Speed, Party)
        app.invoke_open_item("sev".into());
        assert_eq!(app.get_active_route(), "detail");
        assert!(app.get_detail_streams().row_count() >= 1);
        assert!(app.get_detail_cast().row_count() >= 1);

        app.invoke_play_item("detail".into());
        assert!(app.get_video_hole_active());
        app.invoke_player_select_audio("1".into());
        app.invoke_player_set_display_fit("CroppedFull".into());
        app.invoke_player_set_speed("1.25x".into());
        app.invoke_party_host();
        assert!(app.get_party_active());
        app.invoke_party_leave();
        assert!(!app.get_party_active());

        // Custom Slint subtitle tick
        let srt = "1\n00:00:05,000 --> 00:00:10,000\nLess, but better.\n";
        pstate.lock().unwrap().active_subtitle_track =
            Some(SubtitleTrack::parse(srt, SubtitleFormat::Srt).unwrap());
        pstate.lock().unwrap().subtitle_offset_ms = 0;
        apply_player_tick(&app, &pstate, 6_000, 60_000);
        assert_eq!(app.get_player_active_subtitle(), "Less, but better.");

        // Hardware AVPlay error -> automatic FailoverQueue switch
        let sources = vec![
            MediaSourceInfo {
                id: Some("s1".into()),
                name: Some("Primary 4K".into()),
                supports_direct_play: Some(true),
                ..Default::default()
            },
            MediaSourceInfo {
                id: Some("s2".into()),
                name: Some("Backup 1080p".into()),
                supports_direct_play: Some(true),
                ..Default::default()
            },
        ];
        let ranked = rank_sources_for_hardware(&sources, HardwareProfile::samsung_q60t());
        {
            let mut ps = pstate.lock().unwrap();
            ps.sources = sources;
            ps.failover = Some(FailoverQueue::new(ranked));
        }
        apply_player_error(&app, &pstate, &(player.clone() as Arc<dyn PlaybackBackend>), "MEDIA_ERR");
        assert!(app.get_player_failover_banner().contains("Switching to"));

        app.invoke_player_exit();
        assert!(!app.get_video_hole_active());

        let events = player.events.lock().unwrap();
        assert!(events.iter().any(|e| e == "audio:1"));
        assert!(events.iter().any(|e| e == "fit:1"));
        assert!(events.iter().any(|e| e == "speed:1.25"));
        assert!(events.iter().any(|e| e == "stop"));
        assert!(!sfx_hits.lock().unwrap().is_empty());
    }

    #[test]
    fn production_boot_without_server_lands_on_connect_with_zero_sample_data() {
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
        let app = AppWindow::new().unwrap();
        wire_app_controller(
            &app,
            Arc::clone(&storage),
            Arc::clone(&rt),
            player,
            pstate,
            Arc::new(|_| {}),
            false,
        );
        assert!(!app.get_has_server());
        assert_eq!(app.get_active_route(), "connect");
        assert_eq!(app.get_trending_movies().row_count(), 0);
        assert_eq!(app.get_sports_fixtures().row_count(), 0);
        assert_eq!(app.get_live_tv_channels().row_count(), 0);
    }
}
