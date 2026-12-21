use slint::{Image, ModelRc, VecModel};
use werk_core::jellyfin::{MediaSourceInfo, MediaStream};
use werk_core::playback::{HardwareProfile, rank_sources_for_hardware};
use werk_storage::{FtsDocument, WerkStorage};

use crate::{
    AppWindow, CastCardModel, ChannelRowModel, EpisodeRowModel, MatchEventRowModel,
    MatchStatRowModel, MediaCardModel, PlayerStreamModel, SeasonTabModel, SportsFixtureModel,
    StandingRowModel, StreamOptionModel, TrackOptionModel,
};

fn empty_card(
    id: &str,
    title: &str,
    subtitle: &str,
    badge: &str,
    rating: &str,
    progress: f32,
    is_live: bool,
) -> MediaCardModel {
    MediaCardModel {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        badge: badge.into(),
        rating: rating.into(),
        progress,
        is_live,
        has_artwork: false,
        artwork: Image::default(),
        accent_index: 0,
    }
}

/// Populates preview fixtures ONLY when `--demo` CLI flag or unit tests explicitly request it.
/// Production boots NEVER invoke this function.
pub fn hydrate_demo_models(app: &AppWindow, storage: &WerkStorage) {
    app.set_has_server(true);
    app.set_server_label("Werk Demo".into());
    app.set_user_label("Demo Mode".into());
    app.set_active_route("home".into());
    app.set_hero_id("sev".into());
    app.set_hero_title("Severance".into());
    app.set_hero_meta("2025 · Sci-Fi Thriller · TV-MA · 58m · S2 E04".into());
    app.set_hero_rating("★ 8.7".into());
    app.set_hero_overview(
        "Mark leads a team of office workers whose memories have been surgically divided between their work and personal lives."
            .into(),
    );

    let cw = vec![
        empty_card(
            "sev-s2e4",
            "Severance",
            "S2 · E04 · 32m left",
            "4K HDR10",
            "★ 8.7",
            0.58,
            false,
        ),
        empty_card(
            "andor-s2e1",
            "Andor",
            "S2 · E01 · 18m left",
            "4K HEVC",
            "★ 8.4",
            0.72,
            false,
        ),
        empty_card(
            "dune-2",
            "Dune: Part Two",
            "2024 · 1h 12m left",
            "4K HDR10",
            "★ 8.6",
            0.44,
            false,
        ),
    ];
    let movies = vec![
        empty_card(
            "dune-2",
            "Dune: Part Two",
            "2024 · 2h 46m · PG-13",
            "4K",
            "★ 8.6",
            0.0,
            false,
        ),
        empty_card(
            "blade-2049",
            "Blade Runner 2049",
            "2017 · 2h 44m · R",
            "4K HDR",
            "★ 8.0",
            0.0,
            false,
        ),
        empty_card(
            "arrival",
            "Arrival",
            "2016 · 1h 56m · PG-13",
            "4K",
            "★ 7.9",
            0.0,
            false,
        ),
        empty_card(
            "interstellar",
            "Interstellar",
            "2014 · 2h 49m · PG-13",
            "4K",
            "★ 8.7",
            0.0,
            false,
        ),
        empty_card(
            "heat",
            "Heat",
            "1995 · 2h 50m · R",
            "4K",
            "★ 8.3",
            0.0,
            false,
        ),
        empty_card(
            "sicario",
            "Sicario",
            "2015 · 2h 01m · R",
            "4K",
            "★ 7.7",
            0.0,
            false,
        ),
    ];
    let series = vec![
        empty_card(
            "sev",
            "Severance",
            "2022 · 2 Seasons · TV-MA",
            "4K",
            "★ 8.7",
            0.0,
            false,
        ),
        empty_card(
            "andor",
            "Andor",
            "2022 · 2 Seasons · TV-14",
            "4K",
            "★ 8.4",
            0.0,
            false,
        ),
        empty_card(
            "shogun",
            "Shōgun",
            "2024 · 1 Season · TV-MA",
            "4K HDR",
            "★ 8.7",
            0.0,
            false,
        ),
        empty_card(
            "slow-horses",
            "Slow Horses",
            "2022 · 4 Seasons · TV-MA",
            "4K",
            "★ 8.3",
            0.0,
            false,
        ),
        empty_card(
            "silo",
            "Silo",
            "2023 · 2 Seasons · TV-MA",
            "4K",
            "★ 8.1",
            0.0,
            false,
        ),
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
    app.set_live_sports_count(2);

    let fixtures = vec![
        SportsFixtureModel {
            id: "pl-1".into(),
            competition: "PREMIER LEAGUE".into(),
            home_abbr: "ARS".into(),
            home_name: "Arsenal".into(),
            home_score: "2".into(),
            home_has_logo: false,
            home_logo: Image::default(),
            away_abbr: "MCI".into(),
            away_name: "Manchester City".into(),
            away_score: "1".into(),
            away_has_logo: false,
            away_logo: Image::default(),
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
            home_has_logo: false,
            home_logo: Image::default(),
            away_abbr: "PAL".into(),
            away_name: "Palmeiras".into(),
            away_score: "1".into(),
            away_has_logo: false,
            away_logo: Image::default(),
            status_text: "LIVE 52'".into(),
            is_live: true,
            matched_channel: "BR| Premiere FHD".into(),
            confidence: 95,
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
            is_favorite: true,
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
            is_favorite: false,
        },
    ];
    app.set_live_tv_channels(ModelRc::new(VecModel::from(channels)));
}

pub fn populate_demo_detail(ui: &AppWindow, id: &str) {
    let is_series = matches!(id, "hero" | "sev" | "sev-s2e4" | "andor" | "andor-s2e1");
    ui.set_detail_id(id.into());
    ui.set_detail_is_series(is_series);
    if is_series {
        ui.set_detail_title("Severance".into());
        ui.set_detail_tagline("There's more to work than life.".into());
        ui.set_detail_meta("2022–2025 · 2 Seasons · 58m · 4K HDR10".into());
        ui.set_detail_rating_badge("★ 8.7".into());
        ui.set_detail_age_cert("TV-MA".into());
        ui.set_detail_studios_text("Fifth Season · Red Hour Productions".into());
        ui.set_detail_genres(ModelRc::new(VecModel::from(vec![
            "Sci-Fi".into(),
            "Thriller".into(),
            "Drama".into(),
        ])));
        ui.set_detail_overview(
            "Mark leads a team of office workers whose memories have been surgically divided between their work and personal lives."
                .into(),
        );
        ui.set_detail_seasons(ModelRc::new(VecModel::from(vec![
            SeasonTabModel {
                id: "s1".into(),
                label: "Season 1".into(),
            },
            SeasonTabModel {
                id: "s2".into(),
                label: "Season 2".into(),
            },
        ])));
        ui.set_detail_active_season_id("s2".into());
        ui.set_detail_episodes(ModelRc::new(VecModel::from(vec![
            EpisodeRowModel {
                id: "s2e1".into(),
                code: "S02E01".into(),
                title: "Hello, Ms. Cobel".into(),
                runtime: "52m".into(),
                watched: true,
            },
            EpisodeRowModel {
                id: "s2e4".into(),
                code: "S02E04".into(),
                title: "Woe's Hollow".into(),
                runtime: "58m".into(),
                watched: false,
            },
        ])));
    } else {
        ui.set_detail_title("Dune: Part Two".into());
        ui.set_detail_tagline("Long live the fighters.".into());
        ui.set_detail_meta("2024 · 2h 46m · 4K HDR10".into());
        ui.set_detail_rating_badge("★ 8.6".into());
        ui.set_detail_age_cert("PG-13".into());
        ui.set_detail_studios_text("Legendary Pictures · Warner Bros.".into());
        ui.set_detail_genres(ModelRc::new(VecModel::from(vec![
            "Sci-Fi".into(),
            "Adventure".into(),
        ])));
        ui.set_detail_overview(
            "Paul Atreides unites with the Fremen while on a warpath of revenge against the conspirators who destroyed his family."
                .into(),
        );
        ui.set_detail_seasons(ModelRc::new(VecModel::from(Vec::<SeasonTabModel>::new())));
        ui.set_detail_episodes(ModelRc::new(VecModel::from(Vec::<EpisodeRowModel>::new())));
    }

    let cast = if is_series {
        vec![
            CastCardModel {
                name: "Adam Scott".into(),
                role: "Mark Scout".into(),
                has_avatar: false,
                avatar: Image::default(),
            },
            CastCardModel {
                name: "Britt Lower".into(),
                role: "Helly R.".into(),
                has_avatar: false,
                avatar: Image::default(),
            },
            CastCardModel {
                name: "John Turturro".into(),
                role: "Irving Bailiff".into(),
                has_avatar: false,
                avatar: Image::default(),
            },
        ]
    } else {
        vec![
            CastCardModel {
                name: "Timothée Chalamet".into(),
                role: "Paul Atreides".into(),
                has_avatar: false,
                avatar: Image::default(),
            },
            CastCardModel {
                name: "Zendaya".into(),
                role: "Chani".into(),
                has_avatar: false,
                avatar: Image::default(),
            },
            CastCardModel {
                name: "Rebecca Ferguson".into(),
                role: "Lady Jessica".into(),
                has_avatar: false,
                avatar: Image::default(),
            },
        ]
    };
    ui.set_detail_cast(ModelRc::new(VecModel::from(cast)));

    let sample_sources = vec![
        MediaSourceInfo {
            id: Some("st-hevc-4k".into()),
            name: Some("4K HEVC Main10 · HDR10 · EAC3 5.1".into()),
            container: Some("mkv".into()),
            bitrate: Some(28_400_000),
            supports_direct_play: Some(true),
            media_streams: vec![
                MediaStream {
                    kind: Some("Video".into()),
                    codec: Some("hevc".into()),
                    width: Some(3840),
                    height: Some(2160),
                    video_range_type: Some("HDR10".into()),
                    ..Default::default()
                },
                MediaStream {
                    kind: Some("Audio".into()),
                    codec: Some("eac3".into()),
                    channels: Some(6),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        MediaSourceInfo {
            id: Some("st-1080p".into()),
            name: Some("1080p H.264 · AC3 5.1".into()),
            container: Some("mp4".into()),
            bitrate: Some(12_100_000),
            supports_direct_play: Some(true),
            media_streams: vec![
                MediaStream {
                    kind: Some("Video".into()),
                    codec: Some("h264".into()),
                    width: Some(1920),
                    height: Some(1080),
                    ..Default::default()
                },
                MediaStream {
                    kind: Some("Audio".into()),
                    codec: Some("ac3".into()),
                    channels: Some(6),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    ];
    let ranked = rank_sources_for_hardware(&sample_sources, HardwareProfile::samsung_q60t());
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
            meta: format!("Direct Play · Score {}", r.score).into(),
            compatible: r.direct_play_compatible,
            score: r.score,
            active: i == 0,
        })
        .collect();
    ui.set_detail_streams(ModelRc::new(VecModel::from(detail_streams)));
    ui.set_player_streams(ModelRc::new(VecModel::from(player_streams)));
    ui.set_player_audio_tracks(ModelRc::new(VecModel::from(vec![
        TrackOptionModel {
            id: "0".into(),
            label: "English (Original)".into(),
            detail: "EAC3 5.1 · 640 kbps".into(),
            selected: true,
        },
        TrackOptionModel {
            id: "1".into(),
            label: "Português (Brasil)".into(),
            detail: "AC3 5.1 · 384 kbps".into(),
            selected: false,
        },
    ])));
    ui.set_player_subtitle_tracks(ModelRc::new(VecModel::from(vec![
        TrackOptionModel {
            id: "off".into(),
            label: "Off".into(),
            detail: "Disable subtitles".into(),
            selected: false,
        },
        TrackOptionModel {
            id: "sub-en".into(),
            label: "English (SDH)".into(),
            detail: "SRT · Slint Vector Overlay".into(),
            selected: true,
        },
        TrackOptionModel {
            id: "sub-pt".into(),
            label: "Português (Brasil)".into(),
            detail: "SRT · Slint Vector Overlay".into(),
            selected: false,
        },
    ])));
}

pub fn populate_demo_match_detail(ui: &AppWindow, id: &str) {
    ui.set_sports_match_sheet_id(id.into());
    ui.set_sports_match_sheet_title("Arsenal 2 : 1 Manchester City".into());
    ui.set_sports_match_sheet_subtitle("Premier League · Emirates Stadium · LIVE 68'".into());
    ui.set_sports_match_sheet_channel("BR| ESPN 4K (98% match)".into());
    ui.set_sports_match_events(ModelRc::new(VecModel::from(vec![
        MatchEventRowModel {
            minute: "19'".into(),
            side: "home".into(),
            text: "GOAL · Bukayo Saka (Assist: Martin Ødegaard)".into(),
        },
        MatchEventRowModel {
            minute: "41'".into(),
            side: "away".into(),
            text: "GOAL · Erling Haaland".into(),
        },
        MatchEventRowModel {
            minute: "62'".into(),
            side: "home".into(),
            text: "GOAL · Declan Rice".into(),
        },
    ])));
    ui.set_sports_match_stats(ModelRc::new(VecModel::from(vec![
        MatchStatRowModel {
            label: "POSSESSION".into(),
            home_val: "54%".into(),
            away_val: "46%".into(),
            home_ratio: 0.54,
        },
        MatchStatRowModel {
            label: "SHOTS ON TARGET".into(),
            home_val: "7".into(),
            away_val: "4".into(),
            home_ratio: 0.64,
        },
        MatchStatRowModel {
            label: "EXPECTED GOALS (xG)".into(),
            home_val: "1.92".into(),
            away_val: "1.18".into(),
            home_ratio: 0.62,
        },
    ])));
    ui.set_sports_match_sheet_open(true);
}
