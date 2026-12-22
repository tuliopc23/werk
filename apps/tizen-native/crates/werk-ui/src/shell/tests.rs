//! The whole app driven as the remote drives it: a headless screen, a server
//! that answers from here, and D-pad and OK presses.

use i_slint_backend_testing::ElementQuery;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use werk_core::jellyfin::{Client, Device};
use werk_media::Event;
use werk_storage::WerkStorage;

use super::*;

/// A title of one kind, with everything a page reads.
fn item(id: &str, kind: &str) -> Value {
    json!({
        "Id": id,
        "Name": format!("{kind} {id}"),
        "Type": kind,
        "SeriesId": "series1",
        "SeriesName": "The Series",
        "SeasonId": "season1",
        "ParentIndexNumber": 1,
        "IndexNumber": 2,
        "ProductionYear": 2026,
        "RunTimeTicks": 36_000_000_000_i64,
        "Overview": "What it is about.",
        "Genres": ["Drama"],
        "CommunityRating": 7.5,
        "OfficialRating": "PG",
        "CollectionType": if kind == "CollectionFolder" { "movies" } else { "" },
        "ImageTags": {"Primary": "a", "Logo": "b", "Thumb": "c"},
        "BackdropImageTags": ["d"],
        "UserData": {
            "PlaybackPositionTicks": 6_000_000_000_i64,
            "PlayedPercentage": 16.0,
            "Played": false,
            "IsFavorite": false,
            "UnplayedItemCount": 3,
        },
        "People": [{"Id": "person1", "Name": "Actor One", "Type": "Actor", "Role": "Lead"}],
        "RemoteTrailers": [{"Url": "http://127.0.0.1:9/trailer.mp4"}],
        "ChannelNumber": "7",
        "Chapters": [
            {"Name": "One", "StartPositionTicks": 0},
            {"Name": "Two", "StartPositionTicks": 6_000_000_000_i64},
        ],
        "CurrentProgram": {"Name": "Now on", "Id": "prog1"},
    })
}

fn list(kinds: &[&str]) -> Value {
    let items: Vec<Value> = kinds
        .iter()
        .enumerate()
        .map(|(i, k)| item(&format!("{}{}", k.to_lowercase(), i + 1), k))
        .collect();
    json!({"Items": items, "TotalRecordCount": items.len()})
}

fn playback() -> Value {
    let source = |id: &str| {
        json!({
            "Id": id,
            "Name": format!("Version {id}"),
            "Container": "mkv",
            "Path": "http://127.0.0.1:9/film.mkv",
            "Protocol": "Http",
            "Size": 1_000_000,
            "Bitrate": 1_000_000,
            "RunTimeTicks": 36_000_000_000_i64,
            "SupportsDirectPlay": true,
            "SupportsDirectStream": true,
            "DirectStreamUrl": "/videos/film.mkv",
            "MediaStreams": [
                {"Type": "Video", "Index": 0, "Codec": "h264", "Width": 1920, "Height": 1080},
                {"Type": "Audio", "Index": 1, "Codec": "aac", "Language": "eng", "DisplayTitle": "English"},
                {"Type": "Audio", "Index": 2, "Codec": "ac3", "Language": "por", "DisplayTitle": "Português"},
                {"Type": "Subtitle", "Index": 3, "Codec": "srt", "Language": "eng",
                 "DisplayTitle": "English", "IsExternal": false},
            ],
        })
    };
    json!({"MediaSources": [source("v1"), source("v2")], "PlaySessionId": "session1"})
}

fn competition() -> Value {
    json!({"key": "soccer/eng.1", "sport": "soccer", "league": "eng.1", "name": "Premier League"})
}

fn club(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "shortName": name, "abbr": name, "color": "#d00027",
        "form": ["W", "D", "L"]})
}

fn fixture(id: &str, status: &str) -> Value {
    json!({
        "id": id, "eventId": id, "competition": "soccer/eng.1", "title": "Alpha v Beta",
        "start": jiff::Timestamp::now().to_string(), "status": status, "statusText": "",
        "home": club("1", "Alpha"), "away": club("2", "Beta"),
        "homeScore": "2", "awayScore": "1", "winner": "home", "venue": "Ground",
        "broadcasts": ["One"],
        "goals": [{"side": "home", "player": "Kay", "minute": "12'", "note": "penalty"}],
    })
}

fn match_detail() -> Value {
    let positions = [
        "G", "LB", "CB-L", "CB-R", "RB", "CM-L", "CM", "CM-R", "LW", "F", "RW", "SUB",
    ];
    let players: Vec<Value> = positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            json!({"id": i.to_string(), "name": format!("Player {p}"), "jersey": i.to_string(),
                "position": p, "starter": *p != "SUB", "subbedIn": *p == "SUB",
                "subbedOut": *p == "F"})
        })
        .collect();
    let side = |side: &str| json!({"side": side, "formation": "4-3-3", "players": players});
    json!({
        "fixture": fixture("10", "live"),
        "events": [
            {"kind": "goal", "minute": "12'", "side": "home", "players": ["Kay"]},
            {"kind": "substitution", "minute": "60'", "side": "away", "players": ["A", "B"]},
            {"kind": "kickoff", "minute": "0'"},
        ],
        "stats": [{"key": "shots", "label": "Shots", "homeValue": 3.0, "awayValue": 1.0,
            "homeDisplay": "3", "awayDisplay": "1"}],
        "lineups": [side("home"), side("away")],
        "attendance": 40000,
    })
}

fn sports(rest: &[&str]) -> Value {
    let row = json!({"rank": 1, "team": club("1", "Alpha"), "played": 3, "wins": 2, "draws": 0,
        "losses": 1, "points": 6, "difference": "+2",
        "zone": {"label": "Top", "colorHex": "#00aa00"}});
    match rest {
        ["Catalog"] => json!({"competitions": [competition()]}),
        ["Hub"] => json!({"date": "2026-01-01", "live": 1, "partial": true,
            "latest": [fixture("9", "finished")],
            "groups": [{"competition": competition(),
                "fixtures": [fixture("10", "live"), fixture("11", "scheduled")]}]}),
        ["Competitions", _, _, "Matches"] => json!([fixture("10", "finished")]),
        ["Competitions", _, _, "Standings"] => json!([{"name": "Table", "rows": [row]}]),
        ["Competitions", _, _, "Teams"] => json!([club("1", "Alpha")]),
        ["Teams", ..] => json!({"team": club("1", "Alpha"),
            "upcoming": [fixture("11", "scheduled"), fixture("12", "scheduled")],
            "results": [fixture("9", "finished")], "standings": [row]}),
        ["Matches", .., "Streams"] => json!([{"channelId": "tvchannel1", "channelName": "One",
            "language": "en", "source": "guide", "qualityBadges": ["HD"]},
            {"channelId": "tvchannel2", "channelName": "Two", "language": "pt",
            "source": "event"}]),
        ["Matches", ..] => match_detail(),
        _ => json!({}),
    }
}

fn activity() -> Value {
    let owner = |id: &str, name: &str, locked: bool| json!({"user": {"Id": id, "Name": name}, "counts": {"played": 3}, "locked": locked});
    json!({
        "users": [owner("u", "Ann", false), owner("b", "Bo", true)],
        "sessions": [{"UserName": "Bo", "DeviceName": "Phone",
            "NowPlayingItem": {"Name": "Dune"}}],
    })
}

fn history() -> Value {
    let kept = |i: usize, kind: &str, user: &str, played: bool| {
        let id = format!("{}{i}", kind.to_lowercase());
        json!({
            "item": item(&id, kind), "userId": user, "itemKey": format!("key{i}"),
            "played": played, "playCount": 1 + i % 2, "positionMs": 60_000,
            "durationMs": 3_600_000, "lastPlayedAt": 1_750_000_000_000_i64 - i as i64 * 40_000_000,
            "origin": if i.is_multiple_of(2) { "local" } else { "trakt" },
        })
    };
    json!({"items": [
        kept(1, "Movie", "u", true), kept(2, "Episode", "u", true),
        kept(3, "Episode", "u", false), kept(4, "Movie", "b", true),
    ], "cursor": "more"})
}

fn answer(path: &str) -> Value {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match parts.as_slice() {
        ["Werk", "Sports", rest @ ..] => sports(rest),
        ["QuickConnect", "Enabled"] => json!(true),
        ["System", "Info", "Public"] => {
            json!({"ServerName": "Test", "Version": "10.11.0", "ProductName": "AIOStreams", "Id": "s"})
        }
        ["AIOStreams", "Activity"] => activity(),
        ["AIOStreams", "History"] => history(),
        ["AIOStreams", "History", "Clear"] => json!({"cleared": 1}),
        ["AIOStreams", "Users"] => json!([
            {"user": {"Id": "u", "Name": "Ann"}},
            {"user": {"Id": "b", "Name": "Bo"}, "needs": "pin"},
            {"user": {"Id": "c", "Name": "Cy"}, "needs": "password"},
            {"user": {"Id": "d", "Name": "Di"}, "needs": "password-pin"},
        ]),
        ["Users", "Public"] => json!([
            {"Id": "u", "Name": "Ann", "HasPassword": false},
            {"Id": "b", "Name": "Bo", "HasPassword": true, "HasPin": true,
             "Policy": {}, "Configuration": {}},
        ]),
        ["AIOStreams", "Token"] => json!({"AccessToken": "t2", "User": {"Id": "b", "Name": "Bo"}}),
        ["Users", "Me"] => json!({"Id": "u", "Name": "Ann", "Policy": {},
            "Configuration": {"SubtitleLanguages": ["eng"], "SubtitleMode": "Always"}}),
        ["Users", "AuthenticateByName"] | ["Users", "AuthenticateWithQuickConnect"] => {
            json!({"AccessToken": "t", "User": {"Id": "u", "Name": "Ann"}})
        }
        ["QuickConnect", ..] => json!({"Code": "123456", "Secret": "s", "Authenticated": false}),
        ["UserViews"] => {
            let mut views = list(&["CollectionFolder", "CollectionFolder", "CollectionFolder"]);
            views["Items"][2]["CollectionType"] = json!("livetv");
            views
        }
        ["Items", _, "PlaybackInfo"] => playback(),
        ["Items", "Latest"] => list(&["Movie", "Series"])["Items"].clone(),
        ["Items", id] => {
            let kind = [
                "series",
                "episode",
                "person",
                "season",
                "tvchannel",
                "boxset",
                "playlist",
            ]
            .iter()
            .find(|k| id.starts_with(*k))
            .map_or("Movie", |k| match *k {
                "series" => "Series",
                "episode" => "Episode",
                "person" => "Person",
                "tvchannel" => "TvChannel",
                "boxset" => "BoxSet",
                "playlist" => "Playlist",
                _ => "Season",
            });
            let mut found = item(id, kind);
            if id.starts_with("boxset") {
                let layout = if *id == "boxset2" { "rows" } else { "tabs" };
                found["aiostreams"] = json!({"collection": {
                    "layout": layout,
                    "showAll": *id == "boxset1",
                    "sources": [
                        {"id": "part1", "name": "Films", "genre": "Drama"},
                        {"id": "part2", "name": "Shows"},
                    ],
                }});
            }
            found
        }
        ["party", "v1", "parties"] => json!({"parties": [
            {"code": "ABCDE23456", "host": "Bo", "members": 2, "playing": true},
        ]}),
        ["Shows", _, "Seasons"] => list(&["Season", "Season"]),
        ["Shows", ..] => list(&["Episode", "Episode", "Episode"]),
        ["LiveTv", ..] => {
            let mut channels = list(&["TvChannel", "TvChannel", "TvChannel"]);
            for (i, number) in ["1", "2", "3"].iter().enumerate() {
                channels["Items"][i]["ChannelNumber"] = json!(number);
            }
            // The third is another feed of the first.
            let name = channels["Items"][0]["Name"].as_str().unwrap_or_default();
            channels["Items"][2]["Name"] = json!(format!("{name} HD"));
            channels
        }
        ["MediaSegments", _] => json!({"Items": [
            {"Type": "Intro", "StartTicks": 0, "EndTicks": 300_000_000},
            {"Type": "Outro", "StartTicks": 35_000_000_000_i64, "EndTicks": 36_000_000_000_i64},
        ]}),
        ["Persons"] => list(&["Person"]),
        ["Sessions"] => json!([{"Id": "s1", "DeviceId": "other", "DeviceName": "Phone",
            "SupportsRemoteControl": true, "PlayableMediaTypes": ["Video"]}]),
        ["Search", "Hints"] => json!({"SearchHints": [{"Name": "Dune", "ProductionYear": 2021}]}),
        ["Genres"] => list(&["Genre", "Genre"]),
        _ => list(&["Movie", "Series", "Movie", "Series", "Movie"]),
    }
}

/// Paths the server answers with an error, by a part of each.
type Failing = Arc<Mutex<Vec<&'static str>>>;

fn serve() -> (String, Arc<Mutex<Vec<String>>>, Failing) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    let failing = Failing::default();
    let fails = failing.clone();
    let served = base.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let log = log.clone();
            let served = served.clone();
            let fails = fails.clone();
            std::thread::spawn(move || {
                let mut read = [0; 8192];
                let n = stream.read(&mut read).unwrap_or(0);
                let request = String::from_utf8_lossy(&read[..n]);
                let mut words = request.split_whitespace();
                let method = words.next().unwrap_or_default().to_owned();
                let target = words.next().unwrap_or_default();
                let path = target.split('?').next().unwrap_or_default();
                log.lock().expect("log").push(format!("{method} {path}"));
                if fails
                    .lock()
                    .expect("fails")
                    .iter()
                    .any(|f| path.contains(f))
                {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 500 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    return;
                }
                if path == "/film.mkv" {
                    return ranged(&mut stream, &request, film());
                }
                let body = match path {
                    "/sub.srt" => late_subtitles(),
                    "/sub.ass" => STYLED.to_owned(),
                    "/moving.gif" => {
                        return ranged(&mut stream, "", moving_picture());
                    }
                    "/Items/synced/PlaybackInfo" => synced_playback(&served).to_string(),
                    // A title looked up in full is a list of the one.
                    "/Items" if target.contains("Ids=") => {
                        let id = target.split("Ids=").nth(1).unwrap_or_default();
                        let id = id.split('&').next().unwrap_or_default();
                        json!({ "Items": [answer(&format!("/Items/{id}"))] }).to_string()
                    }
                    _ => answer(path).to_string(),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (base, asked, failing)
}

/// A styled script with a line on screen for the first minute.
const STYLED: &str = "[Script Info]\nPlayResX: 640\nPlayResY: 360\n\n[V4+ Styles]\n\
Format: Name, Fontname, Fontsize, PrimaryColour, Bold, Italic, Alignment\n\
Style: Default,Arial,32,&H00FFFFFF,0,0,2\n\n[Events]\n\
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
Dialogue: 0,0:00:00.00,0:01:00.00,Default,,0,0,0,,Styled line\n";

/// When each of the film's lines shows, unevenly spaced so only one delay fits.
fn line_times() -> impl Iterator<Item = u64> {
    (0..120).scan(2000, |at, i| {
        let now = *at;
        *at += 2500 + (i * i * 37 + i * 911) % 4100;
        Some(now)
    })
}

fn srt(late_ms: u64) -> String {
    let stamp = |ms: u64| {
        format!(
            "{:02}:{:02}:{:02},{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    };
    line_times()
        .enumerate()
        .map(|(i, at)| {
            let from = at + late_ms;
            format!(
                "{}\n{} --> {}\nline {i}\n\n",
                i + 1,
                stamp(from),
                stamp(from + 1200 + i as u64 % 7 * 100)
            )
        })
        .collect()
}

/// An added subtitle two seconds behind the film's own.
fn late_subtitles() -> String {
    srt(2000)
}

/// A file with its own subtitle track, made by the system's `ffmpeg`.
fn film() -> &'static [u8] {
    static FILM: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    FILM.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("werk-sync-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let (own, film) = (dir.join("own.srt"), dir.join("film.mkv"));
        std::fs::write(&own, srt(0)).expect("srt");
        let ran = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .args(["testsrc2=s=160x90:r=1:d=600", "-i"])
            .arg(&own)
            .args(["-c:v", "libx264", "-preset", "ultrafast", "-c:s", "srt"])
            .arg(&film)
            .status()
            .expect("ffmpeg");
        assert!(ran.success());
        let bytes = std::fs::read(&film).expect("film");
        let _ = std::fs::remove_dir_all(&dir);
        bytes
    })
}

fn ranged(stream: &mut std::net::TcpStream, request: &str, body: &[u8]) {
    let range = request.to_lowercase();
    let range = range.split("range: bytes=").nth(1).unwrap_or("0-");
    let mut ends = range.split(['-', '\r']).map(|n| n.parse::<usize>().ok());
    let from = ends.next().flatten().unwrap_or(0).min(body.len());
    let to = ends
        .next()
        .flatten()
        .map_or(body.len(), |t| (t + 1).min(body.len()));
    let part = &body[from..to.max(from)];
    let _ = write!(
        stream,
        "HTTP/1.1 206 Partial\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        part.len()
    );
    let _ = stream.write_all(part);
}

/// The server's answer for that file, an added subtitle chosen.
fn synced_playback(base: &str) -> Value {
    let mut info = playback();
    let source = &mut info["MediaSources"][0];
    source["Path"] = json!(format!("{base}/film.mkv"));
    source["DefaultSubtitleStreamIndex"] = json!(4);
    if let Some(streams) = source["MediaStreams"].as_array_mut() {
        streams.push(json!({"Type": "Subtitle", "Index": 4, "Codec": "subrip",
            "Language": "eng", "DisplayTitle": "English (added)", "IsExternal": true,
            "DeliveryUrl": "/sub.srt"}));
        streams.push(json!({"Type": "Subtitle", "Index": 5, "Codec": "ass",
            "Language": "por", "DisplayTitle": "Português (styled)", "IsExternal": true,
            "DeliveryUrl": "/sub.ass"}));
    }
    info["MediaSources"] = json!([source.clone()]);
    info
}

struct Tv {
    app: App,
    shell: Shell,
    post: Receiver<Msg>,
    actions: Rc<RefCell<Vec<Action>>>,
    asked: Arc<Mutex<Vec<String>>>,
    base: String,
    failing: Failing,
    _runtime: tokio::runtime::Runtime,
}

impl Tv {
    fn new(signed_in: bool) -> Self {
        i_slint_backend_testing::init_no_event_loop();
        let (base, asked, failing) = serve();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let device = Device {
            name: "test".into(),
            id: "test".into(),
            version: "0".into(),
        };
        let http = werk_core::build_http_client("test").expect("client");
        let mut client = Client::new(
            http,
            if signed_in {
                base.clone()
            } else {
                String::new()
            },
            device,
        );
        if signed_in {
            client = client.signed_in("t", "u");
        }
        let store = Arc::new(WerkStorage::open_in_memory().expect("store"));
        let (send, post) = channel();
        let send = Mutex::new(send);
        let loader = Loader::new(
            runtime.handle().clone(),
            client,
            store,
            Arc::new(move |msg| {
                let _ = send.lock().expect("send").send(msg);
            }),
        );
        let app = App::new().expect("app");
        let shell = Shell::new(&app, loader, Prefs::default(), 1.0, Instant::now(), true);
        let actions = Rc::new(RefCell::new(Vec::new()));
        let seen = actions.clone();
        shell.on_action(move |a| seen.borrow_mut().push(a.clone()));
        shell.set_host_keyboard(true);
        shell.start();
        let mut tv = Tv {
            app,
            shell,
            post,
            actions,
            asked,
            base,
            failing,
            _runtime: runtime,
        };
        // The first key only ends the start motion.
        tv.press(Key::Up);
        tv.wait(250);
        tv.settle();
        tv
    }

    /// Lets time pass, for what the shell does on a timer.
    fn wait(&mut self, ms: u64) {
        // In steps, so a timer that sets itself again keeps running.
        for _ in 0..ms.div_ceil(100) {
            werk_app::clock::advance(Duration::from_millis(100));
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
            slint::platform::update_timers_and_animations();
        }
    }

    /// Hands over what was loaded, until nothing is on its way.
    fn settle(&mut self) {
        let patience = Instant::now() + Duration::from_secs(10);
        loop {
            while let Ok(msg) = self.post.try_recv() {
                self.shell.receive(msg);
            }
            let busy = self.shell.state.borrow().loader.busy();
            match self.post.recv_timeout(Duration::from_millis(1)) {
                Ok(msg) => self.shell.receive(msg),
                Err(_) if !busy => return,
                Err(_) => assert!(Instant::now() < patience, "a load never ended"),
            }
        }
    }

    fn press(&mut self, key: Key) {
        self.shell.key_down(key);
        self.shell.key_up(key);
    }

    fn keys(&mut self, keys: &[Key]) {
        for key in keys {
            self.press(*key);
            self.settle();
        }
    }

    fn hold(&mut self, key: Key) {
        self.shell.key_down(key);
        self.wait(800);
        self.shell.key_up(key);
        self.settle();
    }

    fn route(&self) -> Route {
        self.shell.state.borrow().nav.current().clone()
    }

    fn open(&mut self, route: Route) {
        {
            let mut state = self.shell.state.borrow_mut();
            state.nav.go(route);
            state.reconcile();
            state.sync();
        }
        self.settle();
    }

    /// What the screen says has focus, by what each is called.
    fn focused(&self) -> Vec<String> {
        ElementQuery::from_root(&self.app)
            .match_predicate(|e| e.accessible_description().is_some_and(|d| d == "focused"))
            .find_all()
            .iter()
            .filter_map(|e| e.accessible_label().map(String::from))
            .collect()
    }

    fn requests(&self, part: &str) -> usize {
        self.asked
            .lock()
            .expect("log")
            .iter()
            .filter(|r| r.contains(part))
            .count()
    }
}

/// A long walk over a page with every key of the remote but the ones that
/// leave the app. Nothing may break, wherever focus goes.
fn roam(tv: &mut Tv, seed: u64, steps: usize) {
    const KEYS: [Key; 10] = [
        Key::Down,
        Key::Right,
        Key::Select,
        Key::Down,
        Key::Left,
        Key::Up,
        Key::Right,
        Key::Select,
        Key::Down,
        Key::Back,
    ];
    let mut n = seed;
    for _ in 0..steps {
        n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        tv.press(KEYS[(n >> 33) as usize % KEYS.len()]);
        while let Ok(msg) = tv.post.try_recv() {
            tv.shell.receive(msg);
        }
        let focused = tv.focused();
        assert!(focused.len() <= 1, "{:?}: {focused:?}", tv.route());
    }
    tv.settle();
}

#[test]
fn home_opens_a_title_and_back_returns() {
    let mut tv = Tv::new(true);
    assert_eq!(tv.route(), Route::Home);
    tv.keys(&[Key::Down, Key::Down, Key::Select]);
    assert_ne!(tv.route(), Route::Home, "OK on a card goes somewhere");
    tv.press(Key::Back);
    tv.settle();
    assert_eq!(tv.route(), Route::Home);
}

#[test]
fn holding_ok_on_a_card_marks_it() {
    let mut tv = Tv::new(true);
    // A title's card; "Live now" further down holds channels, without a menu.
    tv.keys(&[Key::Down, Key::Down]);
    tv.hold(Key::Select);
    // Past resume, the versions, playlists and the title's page.
    tv.keys(&[
        Key::Down,
        Key::Down,
        Key::Down,
        Key::Down,
        Key::Down,
        Key::Select,
    ]);
    assert_eq!(tv.route(), Route::Home);
    assert!(tv.requests("/UserPlayedItems/") > 0, "marked on the server");
    tv.hold(Key::Select);
    // The favourite row is the last.
    tv.keys(&[Key::Down; 8]);
    tv.keys(&[Key::Select]);
    assert!(tv.requests("/UserFavoriteItems/") > 0);
    tv.hold(Key::Select);
    tv.keys(&[Key::Back]);
    assert_eq!(tv.route(), Route::Home);
}

#[test]
fn the_top_bar_reaches_every_tab() {
    let mut tv = Tv::new(true);
    let mut seen = Vec::new();
    for tab in 0..7 {
        for _ in 0..12 {
            tv.press(Key::Up);
        }
        for _ in 0..8 {
            tv.press(Key::Left);
        }
        for _ in 0..tab {
            tv.press(Key::Right);
        }
        tv.keys(&[Key::Select]);
        seen.push(tv.route());
        while tv.route() != Route::Home {
            tv.keys(&[Key::Back]);
        }
    }
    seen.dedup();
    assert!(seen.len() >= 5, "{seen:?}");
}

#[test]
fn a_series_page_plays_and_the_player_answers_the_remote() {
    let mut tv = Tv::new(true);
    tv.open(Route::Item {
        id: "series1".into(),
    });
    tv.keys(&[Key::Select]);
    assert!(matches!(tv.route(), Route::Play { .. }), "{:?}", tv.route());
    tv.keys(&[Key::Select]);
    for event in [
        Event::Loaded {
            duration_ms: 3_600_000,
        },
        Event::Tracks {
            audio: vec!["eng".into(), "por".into()],
            subtitles: vec!["eng".into()],
        },
        Event::Position {
            ms: 1000,
            duration_ms: 3_600_000,
        },
        Event::Buffering(true),
        Event::Buffering(false),
        Event::Cue {
            text: "A line".into(),
            ms: 2000,
        },
    ] {
        tv.shell.player_event(event);
    }
    tv.settle();
    // Every button under the scrubber, each with what it opens.
    for button in 0..10 {
        tv.keys(&[Key::Down, Key::Down]);
        for _ in 0..10 {
            tv.press(Key::Left);
        }
        for _ in 0..button {
            tv.press(Key::Right);
        }
        tv.keys(&[Key::Select, Key::Down, Key::Select, Key::Back]);
        if !matches!(tv.route(), Route::Play { .. }) {
            break;
        }
    }
    if !matches!(tv.route(), Route::Play { .. }) {
        tv.open(Route::Play {
            item_id: "movie1".into(),
            start_ms: None,
            version: None,
        });
    }
    for key in [
        Key::Left,
        Key::Right,
        Key::PlayPause,
        Key::Pause,
        Key::Play,
        Key::FastForward,
        Key::Rewind,
        Key::Info,
        Key::Next,
        Key::Previous,
    ] {
        tv.keys(&[key]);
    }
    tv.shell.player_event(Event::Paused(true));
    tv.shell.player_event(Event::Position {
        ms: 3_550_000,
        duration_ms: 3_600_000,
    });
    tv.shell.player_event(Event::Ended);
    tv.settle();
    assert!(
        tv.actions
            .borrow()
            .iter()
            .any(|a| matches!(a, Action::Player(werk_media::Command::Load { .. }))),
        "something was loaded into the player"
    );
    tv.keys(&[Key::Stop]);
}

#[test]
fn a_player_error_is_survived() {
    let mut tv = Tv::new(true);
    tv.open(Route::Play {
        item_id: "movie1".into(),
        start_ms: None,
        version: None,
    });
    tv.shell.player_event(Event::Error("broken".into()));
    tv.shell.player_event(Event::Error("broken again".into()));
    tv.shell.player_event(Event::Error("and again".into()));
    tv.settle();
    roam(&mut tv, 7, 60);
}

#[test]
fn every_settings_section_answers_ok() {
    let mut tv = Tv::new(true);
    for section in [
        "playback",
        "player",
        "audio",
        "subtitles",
        "home",
        "live",
        "posters",
        "interface",
        "theme",
        "account",
        "cache",
        "diagnostics",
        "about",
    ] {
        tv.open(Route::Settings {
            section: Some(section.into()),
        });
        tv.keys(&[Key::Right]);
        for _ in 0..14 {
            tv.keys(&[Key::Select, Key::Down, Key::Select, Key::Back, Key::Down]);
            if !matches!(tv.route(), Route::Settings { .. }) {
                break;
            }
        }
    }
}

#[test]
fn every_page_takes_any_key() {
    let mut tv = Tv::new(true);
    let pages = [
        Route::Home,
        Route::Discover { view_id: None },
        Route::Library {
            view_id: "collectionfolder1".into(),
        },
        Route::Search,
        Route::Favourites,
        Route::History,
        Route::Calendar,
        Route::Live,
        Route::Sports,
        Route::Item {
            id: "movie1".into(),
        },
        Route::Person {
            id: "person1".into(),
        },
        Route::Settings { section: None },
        Route::Trailer {
            item_id: "movie1".into(),
        },
    ];
    for (seed, page) in pages.into_iter().enumerate() {
        tv.open(page);
        roam(&mut tv, seed as u64 + 1, 50);
    }
}

#[test]
fn searching_types_and_opens_a_result() {
    let mut tv = Tv::new(true);
    tv.open(Route::Search);
    tv.keys(&[Key::Select]);
    tv.shell.text_entered("steps".into());
    tv.settle();
    tv.keys(&[Key::Down, Key::Down, Key::Select]);
    assert!(tv.requests("/Items") > 0);
}

#[test]
fn signing_in_starts_at_the_server() {
    let mut tv = Tv::new(false);
    assert_eq!(tv.route(), Route::Servers);
    // Add a server, type its address, then the name and password.
    for _ in 0..4 {
        tv.keys(&[Key::Select]);
        let base = tv.base.clone();
        tv.shell.text_entered(base);
        tv.settle();
        if tv.route() != Route::Servers {
            break;
        }
        tv.keys(&[Key::Down]);
    }
    roam(&mut tv, 3, 80);
}

#[test]
fn raw_keys_and_frames_are_taken() {
    let mut tv = Tv::new(true);
    tv.shell.raw_key("\u{f701}", true);
    tv.shell.raw_key("\u{f701}", false);
    tv.shell.raw_key("5", true);
    tv.shell.raw_key("5", false);
    tv.shell.force_tier(Some(Tier::Light));
    assert_eq!(tv.shell.tier(), Tier::Light);
    tv.shell.force_tier(None);
    tv.shell.set_sounds(false);
    tv.shell.set_pace_suspended(true);
    tv.shell.release_keys();
    tv.shell.frame_drawn(Instant::now());
    tv.shell.drawing_idle();
    tv.keys(&[Key::Down]);
}

#[test]
fn a_rest_on_pause_brings_up_the_pause_screen() {
    let mut tv = Tv::new(true);
    tv.open(Route::Play {
        item_id: "movie1".into(),
        start_ms: None,
        version: None,
    });
    // Two versions to choose from: OK takes the first.
    tv.keys(&[Key::Select]);
    tv.shell.player_event(Event::Loaded {
        duration_ms: 3_600_000,
    });
    tv.shell.player_event(Event::Paused(true));
    tv.settle();
    tv.keys(&[Key::Down]);
    assert!(!tv.app.global::<crate::Player>().get_paused());
    tv.wait(4_300);
    assert!(tv.app.global::<crate::Player>().get_paused());
}

#[test]
fn what_has_focus_gives_while_ok_is_down() {
    let tv = Tv::new(true);
    tv.shell.key_down(Key::Select);
    assert!(tv.app.global::<crate::Router>().get_pressed());
    tv.shell.key_up(Key::Select);
    assert!(!tv.app.global::<crate::Router>().get_pressed());
}

#[test]
fn a_pasted_address_plays_and_a_magnet_says_why_not() {
    let mut tv = Tv::new(true);
    tv.open(Route::Search);
    tv.keys(&[Key::Select]);
    tv.shell.text_entered("magnet:?xt=urn:btih:abc".into());
    tv.settle();
    assert_eq!(tv.route(), Route::Search);
    tv.keys(&[Key::Select]);
    let url = "http://127.0.0.1:9/clip.mp4".to_owned();
    tv.shell.text_entered(url.clone());
    tv.settle();
    assert_eq!(tv.route(), Route::PlayLink { url: url.clone() });
    assert!(tv.actions.borrow().iter().any(
        |a| matches!(a, Action::Player(werk_media::Command::Load { url: u, .. }) if *u == url)
    ));
    tv.keys(&[Key::Back]);
    assert_eq!(tv.route(), Route::Search);
}

#[test]
fn a_home_row_is_hidden_from_its_menu() {
    let mut tv = Tv::new(true);
    tv.open(Route::Settings {
        section: Some("home".into()),
    });
    // Down to the last row, then OK; Hide is the menu's fourth line.
    for _ in 0..16 {
        tv.press(Key::Down);
    }
    tv.settle();
    tv.keys(&[Key::Select, Key::Down, Key::Down, Key::Down, Key::Select]);
    let state = tv.shell.state.borrow();
    let saved = crate::settings::get(state.loader.store(), "u", "homeRows");
    assert!(saved.contains('-'), "{saved:?}");
}

#[test]
fn tab_names_follow_the_setting() {
    let mut tv = Tv::new(true);
    assert!(!tv.app.global::<crate::Nav>().get_named());
    tv.open(Route::Settings {
        section: Some("interface".into()),
    });
    {
        let state = tv.shell.state.borrow();
        crate::settings::set(
            state.loader.store(),
            "u",
            "aiostreams-web-interface-tab-names",
            "shown",
        );
    }
    // The app takes it up as the settings page redraws.
    tv.keys(&[Key::Down]);
    assert!(tv.app.global::<crate::Nav>().get_named());
}

#[test]
fn a_due_reminder_asks_and_watch_plays_the_channel() {
    let mut tv = Tv::new(true);
    let now = jiff::Timestamp::now().as_millisecond();
    {
        let state = tv.shell.state.borrow();
        let reminder = crate::reminders::Reminder {
            channel_id: "tvchannel1".into(),
            channel: "One".into(),
            title: "News".into(),
            start_ms: now + 30_000,
        };
        crate::reminders::toggle(state.loader.store(), "u", reminder);
    }
    tv.shell.remind(now);
    tv.settle();
    assert!(
        matches!(tv.route(), Route::Reminder { .. }),
        "{:?}",
        tv.route()
    );
    tv.keys(&[Key::Select]);
    assert!(matches!(tv.route(), Route::Play { .. }), "{:?}", tv.route());
    // Back from the channel leaves the question behind.
    tv.keys(&[Key::Back, Key::Back]);
    assert!(!matches!(tv.route(), Route::Reminder { .. }));
}

#[test]
fn another_device_opens_plays_and_pauses() {
    use werk_core::remote::{Remote, Transport};
    let mut tv = Tv::new(true);
    tv.shell.receive(Msg::Remote(Remote::Show("movie1".into())));
    tv.settle();
    assert_eq!(
        tv.route(),
        Route::Item {
            id: "movie1".into()
        }
    );
    for item_id in ["movie1", "movie3"] {
        tv.shell.receive(Msg::Remote(Remote::Play {
            item_id: item_id.into(),
            start_ms: Some(1000),
            source: Some("v1".into()),
        }));
        tv.settle();
    }
    assert!(matches!(tv.route(), Route::Play { item_id, .. } if item_id == "movie3"));
    tv.shell.player_event(Event::Loaded {
        duration_ms: 100_000,
    });
    for asked in [Transport::Pause, Transport::Seek(5_000)] {
        tv.shell.receive(Msg::Remote(Remote::Transport(asked)));
    }
    let did = |want: &werk_media::Command| {
        tv.actions
            .borrow()
            .iter()
            .any(|a| matches!(a, Action::Player(c) if c == want))
    };
    assert!(did(&werk_media::Command::Pause(true)));
    tv.shell
        .receive(Msg::Remote(Remote::Transport(Transport::Stop)));
    tv.settle();
    assert!(!matches!(tv.route(), Route::Play { .. }));
}

#[test]
fn a_host_that_answers_during_the_call_is_survived() {
    let mut tv = Tv::new(true);
    let shell = tv.shell.clone();
    let loads = Rc::new(std::cell::Cell::new(0));
    let seen = loads.clone();
    tv.shell.on_action(move |action| {
        if let Action::Player(werk_media::Command::Load { .. }) = action {
            seen.set(seen.get() + 1);
            if seen.get() < 5 {
                shell.player_event(Event::Error("no".into()));
            }
        }
    });
    tv.shell
        .receive(Msg::Remote(werk_core::remote::Remote::Play {
            item_id: "movie1".into(),
            start_ms: None,
            source: Some("v1".into()),
        }));
    tv.settle();
    assert!(loads.get() >= 1);
}

#[test]
fn a_channel_that_fails_moves_to_its_other_feed() {
    let mut tv = Tv::new(true);
    tv.open(Route::Play {
        item_id: "tvchannel1".into(),
        start_ms: None,
        version: Some("v1".into()),
    });
    // Every version of the first feed, then the page takes the other one.
    // A dead channel is tried again, after a wait, before it is given up.
    for _ in 0..8 {
        tv.shell.player_event(Event::Error("gone".into()));
        tv.settle();
        tv.wait(1_500);
        tv.settle();
        if matches!(tv.route(), Route::Play { ref item_id, .. } if item_id == "tvchannel3") {
            return;
        }
    }
    panic!("still on {:?}", tv.route());
}

#[test]
fn every_screen_opens_with_one_thing_in_focus() {
    let mut tv = Tv::new(true);
    assert_eq!(tv.focused().len(), 1, "home: {:?}", tv.focused());
    for route in [
        Route::Sports,
        Route::Live,
        Route::Guide,
        Route::Search,
        Route::Discover { view_id: None },
        Route::Favourites,
        Route::Calendar,
        Route::History,
        Route::Settings { section: None },
        Route::Item {
            id: "movie1".into(),
        },
        Route::Item {
            id: "series1".into(),
        },
        Route::Person {
            id: "person1".into(),
        },
    ] {
        tv.open(route.clone());
        let focused = tv.focused();
        assert_eq!(focused.len(), 1, "{route:?}: {focused:?}");
    }
}

#[test]
fn a_server_that_is_down_is_said_and_tried_again() {
    let mut tv = Tv::new(true);
    let before = tv.requests("/System/Info/Public");
    tv.shell.receive(Msg::Offline("down".into()));
    tv.settle();
    let toast = tv.app.global::<Router>().get_toast();
    assert_eq!(toast, "Can't reach the server. Trying again.");
    tv.wait(5_500);
    tv.settle();
    assert!(tv.requests("/System/Info/Public") > before);
}

#[test]
fn a_match_falls_back_on_its_other_channels_until_the_player_closes() {
    let mut tv = Tv::new(true);
    let all = ["tvchannel1".to_owned(), "tvchannel2".to_owned()];
    let loader = tv.shell.loader();
    loader.set_backups("tvchannel1", &all);
    tv.open(Route::Play {
        item_id: "tvchannel1".into(),
        start_ms: None,
        version: Some("v1".into()),
    });
    let on_second =
        |tv: &Tv| matches!(tv.route(), Route::Play { ref item_id, .. } if item_id == "tvchannel2");
    for _ in 0..8 {
        tv.shell.player_event(Event::Error("gone".into()));
        tv.settle();
        tv.wait(1_500);
        tv.settle();
        if on_second(&tv) {
            break;
        }
    }
    assert!(on_second(&tv), "still on {:?}", tv.route());
    tv.press(Key::Back);
    tv.press(Key::Back);
    assert_eq!(loader.backup_after("tvchannel1"), None);
}

#[test]
fn live_tv_tunes_by_number_and_goes_back() {
    let mut tv = Tv::new(true);
    let on =
        |tv: &Tv, id: &str| matches!(tv.route(), Route::Play { ref item_id, .. } if item_id == id);
    tv.open(Route::Play {
        item_id: "tvchannel1".into(),
        start_ms: None,
        version: Some("v1".into()),
    });
    tv.press(Key::Digit(2));
    tv.wait(1_700);
    tv.settle();
    assert!(on(&tv, "tvchannel2"), "{:?}", tv.route());
    tv.press(Key::PreviousChannel);
    tv.settle();
    assert!(on(&tv, "tvchannel1"), "{:?}", tv.route());
    tv.press(Key::Digit(9));
    tv.press(Key::Select);
    tv.settle();
    assert!(on(&tv, "tvchannel1"), "there is no channel 9");
}

#[test]
fn live_tv_opens_on_its_first_channel_and_moves_down_the_list() {
    let mut tv = Tv::new(true);
    tv.open(Route::Live);
    tv.settle();
    tv.press(Key::Down);
    tv.press(Key::Select);
    tv.settle();
    assert!(
        matches!(tv.route(), Route::Play { ref item_id, .. } if item_id == "tvchannel2"),
        "{:?}",
        tv.route()
    );
}

#[test]
fn live_tv_reopens_on_the_view_it_was_left_in() {
    let mut tv = Tv::new(true);
    tv.open(Route::Live);
    tv.settle();
    // From the first channel up to the header, along to Guide.
    tv.keys(&[Key::Up]);
    for _ in 0..8 {
        if tv.focused() == ["Guide"] {
            break;
        }
        tv.keys(&[Key::Right]);
    }
    tv.keys(&[Key::Select]);
    assert_eq!(tv.route(), Route::Guide);
    tv.open(Route::Home);
    tv.settle();
    // As the tab and the links open it, not straight onto the stack.
    let open = werk_app::action::Action::Open(Route::Live);
    tv.shell.state.borrow_mut().perform(open);
    tv.settle();
    assert_eq!(tv.route(), Route::Guide);
}

/// Every sports page with its tabs, and a long walk over each.
#[test]
fn sports_pages_hold_up_to_a_walk() {
    let mut tv = Tv::new(true);
    {
        let state = tv.shell.state.borrow();
        let store = state.loader.store();
        crate::settings::set(store, "u", "sportsLeagues", "soccer/eng.1");
        crate::settings::set(store, "u", "sportsTeams", "soccer/eng.1/1");
    }
    let team = |id: &str| (String::from("soccer"), String::from("eng.1"), id.to_owned());
    let (sport, league, event_id) = team("10");
    let pages = [
        Route::Sports,
        Route::Competition {
            sport: sport.clone(),
            league: league.clone(),
        },
        Route::Team {
            sport: sport.clone(),
            league: league.clone(),
            team_id: "1".into(),
        },
        Route::Match {
            sport,
            league,
            event_id,
        },
    ];
    for (seed, page) in pages.into_iter().enumerate() {
        for walk in 0..6 {
            tv.open(page.clone());
            roam(&mut tv, seed as u64 * 31 + walk, 60);
        }
    }
    assert!(tv.requests("/Werk/Sports/Matches/soccer/eng.1/10") > 0);
    assert!(tv.requests("/Werk/Sports/Teams/") > 0);
}

#[test]
fn an_added_subtitle_is_synced_by_itself() {
    let mut tv = Tv::new(true);
    tv.open(Route::Play {
        item_id: "synced".into(),
        start_ms: None,
        version: None,
    });
    tv.settle();
    // Play lists the versions first.
    tv.keys(&[Key::Select]);
    tv.settle();
    for event in [
        Event::Loaded {
            duration_ms: 600_000,
        },
        Event::Position {
            ms: 1000,
            duration_ms: 600_000,
        },
    ] {
        tv.shell.player_event(event);
    }
    tv.settle();
    let said = tv.app.global::<Router>().get_toast().to_string();
    assert!(said.contains("synced") && said.contains('2'), "{said:?}");
}

#[test]
fn searching_suggests_and_keeps_what_was_searched() {
    let mut tv = Tv::new(true);
    tv.open(Route::Search);
    tv.keys(&[Key::Select]);
    tv.shell
        .state
        .borrow_mut()
        .text_event(TextEvent::Changed("du".into()));
    tv.settle();
    assert!(
        tv.requests("/Search/Hints") > 0,
        "suggested once typing rests"
    );
    let before = tv.requests("GET /Items");
    tv.shell.text_entered("dune".into());
    tv.settle();
    assert!(tv.requests("GET /Items") > before);
    let kept = tv
        .shell
        .state
        .borrow()
        .loader
        .store()
        .get_setting("device", "werk-search-history:u");
    assert_eq!(kept.ok().flatten().as_deref(), Some(r#"["dune"]"#));
}

#[test]
fn signing_in_lists_who_the_server_has() {
    let mut tv = Tv::new(false);
    let server = session::Server {
        base: tv.base.clone(),
        name: "Test".into(),
    };
    session::set_pending(tv.shell.state.borrow().loader.store(), &server);
    tv.open(Route::SignIn);
    assert!(tv.requests("/Users/Public") > 0);
    assert!(tv.requests("/QuickConnect/Enabled") > 0);
    roam(&mut tv, 7, 60);
}

#[test]
fn a_title_can_be_sent_to_another_device() {
    let mut tv = Tv::new(true);
    tv.open(Route::Cast {
        item_id: Some("movie1".into()),
        start_ms: 0,
    });
    assert!(tv.requests("GET /Sessions") > 0);
    tv.keys(&[Key::Select]);
    assert!(tv.requests("POST /Sessions/s1/Playing") > 0, "told to play");
    roam(&mut tv, 11, 60);
}

#[test]
fn a_report_goes_to_the_server() {
    let mut tv = Tv::new(true);
    tv.open(Route::Report);
    tv.keys(&[Key::Down, Key::Select]);
    assert!(tv.requests("POST /AIOStreams/Reports") > 0);
}

/// A relay that lets the starter in, queues what is played and starts it once
/// the player is ready. It keeps what it was told.
fn relay(runtime: &tokio::runtime::Runtime) -> (String, Arc<Mutex<Vec<Value>>>) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    listener.set_nonblocking(true).expect("nonblocking");
    let heard = Arc::new(Mutex::new(Vec::new()));
    let log = heard.clone();
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("tokio");
        while let Ok((stream, _)) = listener.accept().await {
            let log = log.clone();
            tokio::spawn(async move {
                let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                    return;
                };
                while let Some(Ok(message)) = socket.next().await {
                    let Some(said) = message
                        .to_text()
                        .ok()
                        .and_then(|t| serde_json::from_str::<Value>(t).ok())
                    else {
                        continue;
                    };
                    log.lock().expect("log").push(said.clone());
                    let request = &said["request"];
                    let answer = match (said["t"].as_str(), request["type"].as_str()) {
                        (Some("peek"), _) => json!({"t": "preview", "preview": {
                            "name": null, "full": false, "state": "Paused",
                            "members": [{"name": null, "host": true}, {"name": null},
                                {"name": null}, {"name": null}, {"name": null}],
                            "playing": {"ref": "sealed", "positionMs": 3_700_000},
                        }}),
                        (Some("create"), _) => json!({
                            "t": "welcome", "you": "me", "seat": "s", "ticket": "k",
                            "lock": {"control": false, "joins": false}, "chat": [],
                            "members": [{"id": "me", "name": said["name"], "host": true}],
                        }),
                        (_, Some("Play")) => json!({"t": "queue", "by": "me", "queue": {
                            "reason": "NewPlaylist", "playingIndex": 0,
                            "startPositionMs": 0, "isPlaying": false,
                            "playlist": [{"playlistItemId": "p0",
                                "ref": request["items"][0]["ref"], "runtimeMs": 0}],
                        }}),
                        (_, Some("Ready")) => json!({"t": "command", "command": {
                            "playlistItemId": "p0", "command": "Pause",
                            "positionMs": 0, "when": 0,
                        }}),
                        (Some("ping"), _) => {
                            json!({"t": "pong", "t0": said["t0"], "t1": 1, "t2": 1})
                        }
                        _ => continue,
                    };
                    let _ = socket.send(Message::text(answer.to_string())).await;
                }
            });
        }
    });
    (base, heard)
}

#[test]
fn a_party_plays_for_everyone_and_keeps_the_player_with_it() {
    let mut tv = Tv::new(true);
    let (base, heard) = relay(&tv._runtime);
    let said = |kind: &str| {
        let heard = heard.lock().expect("log");
        heard
            .iter()
            .any(|m| m["t"] == kind || m["request"]["type"] == kind)
    };
    let until = |tv: &mut Tv, done: &dyn Fn(&Tv) -> bool| {
        let patience = Instant::now() + Duration::from_secs(10);
        while !done(tv) {
            assert!(
                Instant::now() < patience,
                "{:?}",
                heard.lock().expect("log")
            );
            std::thread::sleep(Duration::from_millis(20));
            tv.wait(100);
            tv.settle();
        }
    };
    tv.open(Route::Party {
        item_id: None,
        start_ms: 0,
    });
    tv.keys(&[Key::Up, Key::Select, Key::Down, Key::Select]);
    tv.shell.text_entered(base);
    tv.settle();
    tv.keys(&[Key::Down]);
    tv.keys(&[Key::Select]);
    until(&mut tv, &|_| crate::party::live());

    tv.open(Route::Item { id: "m1".into() });
    tv.keys(&[Key::Select]);
    until(&mut tv, &|tv| {
        matches!(tv.shell.state.borrow().nav.current(), Route::Play { .. })
    });
    for event in [
        Event::Loaded {
            duration_ms: 600_000,
        },
        Event::Buffering(false),
        Event::Position {
            ms: 1,
            duration_ms: 600_000,
        },
    ] {
        tv.shell.player_event(event);
    }
    until(&mut tv, &|_| said("Ready"));
    until(&mut tv, &|tv| {
        tv.actions
            .borrow()
            .contains(&Action::Player(werk_media::Command::Pause(true)))
    });
    // The remote asks the group, not the player.
    tv.keys(&[Key::Play]);
    until(&mut tv, &|_| said("Unpause"));
    tv.keys(&[Key::Back, Key::Back]);
    until(&mut tv, &|_| {
        heard
            .lock()
            .expect("log")
            .iter()
            .any(|m| m["request"]["ignoreWait"] == true)
    });
    assert!(crate::party::away());
    crate::party::leave();
    until(&mut tv, &|_| said("leave"));
}

#[test]
fn the_other_pages_hold_up_to_a_walk() {
    let mut tv = Tv::new(true);
    let sport = || "soccer".to_owned();
    let league = || "eng.1".to_owned();
    let pick = |what: &str, id: &str| Route::Pick {
        what: what.into(),
        item_id: id.into(),
    };
    let pages = [
        Route::History,
        Route::Item {
            id: "boxset1".into(),
        },
        Route::Item {
            id: "playlist1".into(),
        },
        Route::Item {
            id: "episode1".into(),
        },
        Route::Guide,
        Route::Report,
        Route::Who,
        Route::Party {
            item_id: None,
            start_ms: 0,
        },
        Route::Cast {
            item_id: Some("movie1".into()),
            start_ms: 0,
        },
        Route::Reminder {
            channel_id: "tvchannel1".into(),
            title: "Match".into(),
            channel: "One".into(),
        },
        Route::Competition {
            sport: sport(),
            league: league(),
        },
        Route::Team {
            sport: sport(),
            league: league(),
            team_id: "1".into(),
        },
        Route::Match {
            sport: sport(),
            league: league(),
            event_id: "10".into(),
        },
        pick("version", "movie1"),
        pick("playlist", "movie1"),
        pick("random", "series1"),
    ];
    for (at, page) in pages.into_iter().enumerate() {
        for seed in 0..3 {
            tv.open(Route::Home);
            tv.open(page.clone());
            roam(&mut tv, 100 + at as u64 * 7 + seed, 45);
        }
    }
}

#[test]
fn every_row_of_the_history_has_its_menu() {
    let mut tv = Tv::new(true);
    for row in 0..10 {
        tv.open(Route::Home);
        tv.open(Route::History);
        for _ in 0..row {
            tv.press(Key::Down);
        }
        tv.keys(&[Key::Select, Key::Down, Key::Select, Key::Down, Key::Select]);
        tv.hold(Key::Select);
        tv.keys(&[Key::Down, Key::Down, Key::Select, Key::Back]);
    }
    assert!(tv.requests("/AIOStreams/History") > 0);
}

#[test]
fn signed_out_pages_hold_up_to_a_walk() {
    let mut tv = Tv::new(false);
    for seed in 0..4 {
        for page in [Route::Servers, Route::SignIn, Route::Pair] {
            tv.open(page);
            tv.shell.text_entered(tv.base.clone());
            tv.settle();
            roam(&mut tv, 300 + seed, 40);
        }
    }
}

#[test]
fn every_profile_is_asked_for_what_it_needs() {
    let mut tv = Tv::new(true);
    for at in 0..4 {
        tv.open(Route::Home);
        tv.open(Route::Who);
        for _ in 0..at {
            tv.press(Key::Right);
        }
        tv.keys(&[Key::Select]);
        // Both secrets typed, then whatever is below pressed.
        for text in ["1234", "secret"] {
            tv.keys(&[Key::Select]);
            tv.shell.text_entered(text.into());
            tv.settle();
            tv.keys(&[Key::Down]);
        }
        tv.keys(&[Key::Select, Key::Down, Key::Select]);
    }
    assert!(tv.requests("/AIOStreams/Token") > 0);
}

#[test]
fn every_page_holds_up_when_the_server_does_not() {
    let mut tv = Tv::new(true);
    let item = |id: &str| Route::Item { id: id.into() };
    let pages = [
        (vec!["/AIOStreams/Activity"], Route::History),
        (vec!["/AIOStreams/Activity", "/Items"], Route::History),
        (vec!["/AIOStreams/History"], Route::History),
        (vec!["/Items/movie1"], item("movie1")),
        (vec!["/PlaybackInfo", "/Similar"], item("movie1")),
        (vec!["/Shows/"], item("series1")),
        (vec!["/Items"], item("boxset1")),
        (vec!["/UserViews"], Route::Discover { view_id: None }),
        (vec!["/Items"], Route::Favourites),
        (vec!["/Items", "/UserItems", "/Shows"], Route::Calendar),
        (vec!["/LiveTv"], Route::Live),
        (vec!["/LiveTv"], Route::Guide),
        (vec!["/Werk/Sports"], Route::Sports),
        (
            vec!["/Persons", "/Items"],
            Route::Person {
                id: "person1".into(),
            },
        ),
        (vec!["/AIOStreams/Users"], Route::Who),
        (vec!["/AIOStreams/Token"], Route::Who),
        (
            vec!["/PlaybackInfo"],
            Route::Play {
                item_id: "movie1".into(),
                start_ms: None,
                version: None,
            },
        ),
        (
            vec!["/Items/movie1"],
            Route::Play {
                item_id: "movie1".into(),
                start_ms: None,
                version: None,
            },
        ),
    ];
    for (at, (fails, page)) in pages.into_iter().enumerate() {
        tv.open(Route::Home);
        *tv.failing.lock().expect("fails") = fails;
        tv.open(page.clone());
        roam(&mut tv, 500 + at as u64, 30);
        // Back again once it answers.
        tv.failing.lock().expect("fails").clear();
        tv.open(Route::Home);
        tv.open(page);
        roam(&mut tv, 700 + at as u64, 30);
    }
}

#[test]
fn collections_and_playlists_hold_up_to_a_walk() {
    let mut tv = Tv::new(true);
    for (at, id) in ["boxset1", "boxset2", "boxset3", "playlist1"]
        .iter()
        .enumerate()
    {
        for seed in 0..4 {
            tv.open(Route::Home);
            tv.open(Route::Item { id: (*id).into() });
            tv.shell.text_entered("A new name".into());
            roam(&mut tv, 900 + at as u64 * 11 + seed, 50);
        }
    }
    for button in 0..6 {
        tv.open(Route::Home);
        tv.open(Route::Item {
            id: "movie1".into(),
        });
        for _ in 0..button {
            tv.press(Key::Right);
        }
        tv.keys(&[Key::Select, Key::Down, Key::Select, Key::Down, Key::Select]);
    }
}

/// Plays `id` with a film loaded and under way.
fn playing(tv: &mut Tv, id: &str) {
    tv.open(Route::Home);
    tv.open(Route::Play {
        item_id: id.into(),
        start_ms: None,
        version: None,
    });
    for event in [
        Event::Loaded {
            duration_ms: 3_600_000,
        },
        Event::Buffering(false),
        Event::Position {
            ms: 20_000,
            duration_ms: 3_600_000,
        },
    ] {
        tv.shell.player_event(event);
    }
    tv.settle();
}

#[test]
fn every_row_of_every_player_sheet_answers() {
    let mut tv = Tv::new(true);
    for button in 0..10 {
        playing(&mut tv, "synced");
        for row in 0..16 {
            tv.keys(&[Key::Down, Key::Down]);
            for _ in 0..12 {
                tv.press(Key::Left);
            }
            for _ in 0..button {
                tv.press(Key::Right);
            }
            tv.keys(&[Key::Select]);
            for _ in 0..row {
                tv.press(Key::Down);
            }
            tv.keys(&[Key::Select]);
            tv.wait(400);
            tv.settle();
            tv.keys(&[Key::Select, Key::Right, Key::Left, Key::Back]);
            if !matches!(tv.route(), Route::Play { .. }) {
                playing(&mut tv, "synced");
            }
        }
    }
}

#[test]
fn an_episode_that_ends_offers_the_next_one() {
    let mut tv = Tv::new(true);
    for keys in [
        &[][..],
        &[Key::Select],
        &[Key::Back],
        &[Key::Down, Key::Select],
    ] {
        playing(&mut tv, "episode1");
        tv.shell.player_event(Event::Position {
            ms: 3_590_000,
            duration_ms: 3_600_000,
        });
        tv.settle();
        tv.keys(keys);
        tv.shell.player_event(Event::Ended);
        for _ in 0..30 {
            tv.wait(1_000);
            tv.settle();
        }
    }
}

#[test]
fn an_invite_is_looked_at_before_it_is_joined() {
    let mut tv = Tv::new(true);
    let (base, heard) = relay(&tv._runtime);
    for invite in [format!("{base}/party/join#ABCDE23456"), "nonsense".into()] {
        for keys in 0..5 {
            tv.open(Route::Home);
            tv.open(Route::Party {
                item_id: Some("movie1".into()),
                start_ms: 5_000,
            });
            for _ in 0..keys {
                tv.press(Key::Down);
            }
            tv.keys(&[Key::Select]);
            tv.shell.text_entered(invite.clone());
            for _ in 0..5 {
                std::thread::sleep(Duration::from_millis(20));
                tv.wait(100);
                tv.settle();
            }
            tv.keys(&[Key::Down, Key::Select]);
        }
    }
    let _ = heard;
    roam(&mut tv, 41, 80);
}

#[test]
fn a_history_of_ones_own_is_listed_and_cleared() {
    let mut tv = Tv::new(true);
    *tv.failing.lock().expect("fails") = vec!["/AIOStreams/Activity"];
    for row in 0..8 {
        tv.open(Route::Home);
        tv.open(Route::History);
        for _ in 0..row {
            tv.press(Key::Down);
        }
        tv.keys(&[Key::Select, Key::Down, Key::Select, Key::Select]);
        tv.hold(Key::Select);
        tv.keys(&[Key::Down, Key::Select, Key::Back]);
    }
    tv.failing.lock().expect("fails").clear();
    // The kept history, with everyone's, one person's and this server's own.
    for right in 0..5 {
        for down in 0..5 {
            tv.open(Route::Home);
            tv.open(Route::History);
            for _ in 0..down {
                tv.press(Key::Down);
            }
            for _ in 0..right {
                tv.press(Key::Right);
            }
            tv.keys(&[Key::Select, Key::Down, Key::Down, Key::Select]);
            tv.keys(&[Key::Select, Key::Back]);
        }
    }
}

#[test]
fn signing_in_tries_every_way_on_offer() {
    let mut tv = Tv::new(false);
    for row in 0..7 {
        tv.open(Route::Servers);
        tv.keys(&[Key::Select]);
        tv.shell.text_entered(tv.base.clone());
        tv.settle();
        tv.keys(&[Key::Select, Key::Down, Key::Select]);
        for _ in 0..row {
            tv.press(Key::Down);
        }
        tv.keys(&[Key::Select]);
        for text in ["Ann", "secret"] {
            tv.shell.text_entered(text.into());
            tv.settle();
            tv.keys(&[Key::Down, Key::Select]);
        }
        tv.wait(6_000);
        tv.settle();
        tv.keys(&[Key::Down, Key::Select, Key::Back, Key::Select]);
    }
}

/// Focuses the `at`th button, row or card of the page or its menu.
fn focus_nth(tv: &mut Tv, at: usize) -> bool {
    let mut state = tv.shell.state.borrow_mut();
    state.stack.last_mut().is_some_and(|e| e.view.focus_nth(at))
}

/// Presses everything on a page, then everything its menus offer.
fn press_everything(tv: &mut Tv, page: &Route) {
    let fresh = |tv: &mut Tv| {
        tv.open(Route::Home);
        tv.open(page.clone());
    };
    fresh(tv);
    for at in 0..60 {
        fresh(tv);
        if !focus_nth(tv, at) {
            break;
        }
        tv.keys(&[Key::Select]);
        tv.shell.text_entered("Name".into());
        tv.settle();
        // The first few of what that opened, each from the start again.
        for then in 0..12 {
            if !focus_nth(tv, then) {
                break;
            }
            tv.keys(&[Key::Select]);
            tv.shell.text_entered("1234".into());
            tv.settle();
            fresh(tv);
            if !focus_nth(tv, at) {
                break;
            }
            tv.keys(&[Key::Select]);
        }
    }
}

#[test]
fn every_button_of_every_page_can_be_pressed() {
    let mut tv = Tv::new(true);
    let item = |id: &str| Route::Item { id: id.into() };
    for page in [
        item("movie1"),
        item("series1"),
        item("boxset1"),
        item("playlist1"),
        item("person1"),
        Route::History,
        Route::Favourites,
        Route::Calendar,
        Route::Report,
        Route::Who,
        Route::Party {
            item_id: Some("movie1".into()),
            start_ms: 0,
        },
        Route::Cast {
            item_id: Some("movie1".into()),
            start_ms: 0,
        },
        Route::Discover { view_id: None },
        Route::Search,
        Route::Sports,
        item("episode1"),
        item("boxset2"),
        item("tvchannel1"),
        Route::Library {
            view_id: "collectionfolder1".into(),
        },
        Route::Team {
            sport: "soccer".into(),
            league: "eng.1".into(),
            team_id: "1".into(),
        },
        Route::Pick {
            what: "version".into(),
            item_id: "movie1".into(),
        },
        Route::Pick {
            what: "playlist".into(),
            item_id: "movie1".into(),
        },
        Route::Pick {
            what: "random".into(),
            item_id: "series1".into(),
        },
        Route::Competition {
            sport: "soccer".into(),
            league: "eng.1".into(),
        },
        Route::Match {
            sport: "soccer".into(),
            league: "eng.1".into(),
            event_id: "10".into(),
        },
    ] {
        press_everything(&mut tv, &page);
    }
    // Where the server keeps no history, the page is another one.
    *tv.failing.lock().expect("fails") = vec!["/AIOStreams/Activity"];
    press_everything(&mut tv, &Route::History);
}

#[test]
fn every_button_of_the_signed_out_pages_can_be_pressed() {
    let mut tv = Tv::new(false);
    let base = tv.base.clone();
    for page in [Route::Servers, Route::SignIn, Route::Pair] {
        tv.open(page.clone());
        tv.shell.text_entered(base.clone());
        tv.settle();
        press_everything(&mut tv, &page);
    }
}

#[test]
fn a_channel_and_an_episode_offer_their_own_sheets() {
    let mut tv = Tv::new(true);
    for id in ["tvchannel1", "episode1", "movie1"] {
        for button in 0..9 {
            for row in 0..5 {
                playing(&mut tv, id);
                tv.keys(&[Key::Down, Key::Down]);
                for _ in 0..12 {
                    tv.press(Key::Left);
                }
                for _ in 0..button {
                    tv.press(Key::Right);
                }
                tv.keys(&[Key::Select]);
                for _ in 0..row {
                    tv.press(Key::Down);
                }
                tv.keys(&[Key::Select, Key::Select]);
            }
        }
        playing(&mut tv, id);
        for key in [Key::Up, Key::Down, Key::Up, Key::Digit(2), Key::Select] {
            tv.keys(&[key]);
            tv.wait(2_500);
            tv.settle();
        }
    }
}

#[test]
fn another_device_drives_the_player_every_way() {
    use werk_core::remote::{Remote, Transport};
    let mut tv = Tv::new(true);
    let send = |tv: &mut Tv, remote: Remote| {
        tv.shell.receive(Msg::Remote(remote));
        tv.settle();
    };
    for id in ["episode1", "tvchannel1"] {
        playing(&mut tv, id);
        for transport in [
            Transport::Pause,
            Transport::Unpause,
            Transport::Toggle,
            Transport::Rewind,
            Transport::FastForward,
            Transport::Seek(60_000),
            Transport::Next,
            Transport::Previous,
        ] {
            send(&mut tv, Remote::Transport(transport));
        }
        for soon in [true, false] {
            send(
                &mut tv,
                Remote::Queue {
                    ids: vec!["movie1".into(), "movie2".into()],
                    soon,
                },
            );
        }
        send(&mut tv, Remote::Transport(Transport::Next));
        send(&mut tv, Remote::Transport(Transport::Stop));
    }
    send(&mut tv, Remote::Show("movie1".into()));
    send(
        &mut tv,
        Remote::Play {
            item_id: "movie1".into(),
            start_ms: Some(1),
            source: Some("v2".into()),
        },
    );
}

#[test]
fn every_row_of_every_settings_section_can_be_pressed() {
    let mut tv = Tv::new(true);
    for section in [
        "playback",
        "player",
        "audio",
        "subtitles",
        "home",
        "live",
        "posters",
        "interface",
        "theme",
        "account",
        "cache",
        "diagnostics",
        "about",
    ] {
        press_everything(
            &mut tv,
            &Route::Settings {
                section: Some(section.into()),
            },
        );
    }
}

#[test]
fn a_party_joined_offers_its_controls() {
    let mut tv = Tv::new(true);
    let (base, _heard) = relay(&tv._runtime);
    let page = Route::Party {
        item_id: None,
        start_ms: 0,
    };
    tv.open(page.clone());
    tv.keys(&[Key::Up, Key::Select, Key::Down, Key::Select]);
    tv.shell.text_entered(base);
    tv.settle();
    tv.keys(&[Key::Down, Key::Select]);
    let patience = Instant::now() + Duration::from_secs(10);
    while !crate::party::live() && Instant::now() < patience {
        std::thread::sleep(Duration::from_millis(20));
        tv.wait(100);
        tv.settle();
    }
    for at in 0..20 {
        tv.open(Route::Home);
        tv.open(page.clone());
        if !focus_nth(&mut tv, at) {
            break;
        }
        tv.keys(&[Key::Select]);
        tv.shell.text_entered("Hello".into());
        tv.settle();
        if focus_nth(&mut tv, 0) {
            tv.keys(&[Key::Select]);
        }
        if !crate::party::live() {
            break;
        }
    }
    playing(&mut tv, "movie1");
    roam(&mut tv, 77, 60);
}

/// Two red and green frames.
fn moving_picture() -> &'static [u8] {
    static GIF: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    GIF.get_or_init(|| {
        let mut bytes = Vec::new();
        {
            let mut out = image::codecs::gif::GifEncoder::new(&mut bytes);
            for colour in [[255, 0, 0, 255], [0, 255, 0, 255]] {
                let frame = image::RgbaImage::from_pixel(8, 12, image::Rgba(colour));
                out.encode_frame(image::Frame::new(frame)).expect("frame");
            }
        }
        bytes
    })
}

#[test]
fn a_moving_poster_is_fetched_once_focus_rests() {
    let tv = Tv::new(true);
    let http = werk_core::build_http_client("test").expect("client");
    let url = format!("{}/moving.gif", tv.base);
    let found = tv
        ._runtime
        .block_on(crate::preview::moving(http.clone(), url, (8, 12, 2)));
    assert_eq!(found.1.len(), 2);
    let mut motion = crate::preview::Motion::default();
    assert!(motion.focus(Some(found.0.clone())).is_some());
    motion.take(found);
    assert!(motion.frame().is_some());
    motion.step(werk_app::clock::now() + Duration::from_secs(1));
    assert!(motion.deadline().is_some());
    let gone = tv._runtime.block_on(crate::preview::moving(
        http,
        "http://127.0.0.1:9/x.gif".into(),
        (8, 12, 2),
    ));
    assert!(gone.1.is_empty());
}

#[test]
fn holding_ok_offers_what_can_be_done_with_a_card() {
    let mut tv = Tv::new(true);
    for page in [
        Route::Library {
            view_id: "collectionfolder1".into(),
        },
        Route::Favourites,
        Route::Item {
            id: "series1".into(),
        },
        Route::Item {
            id: "boxset1".into(),
        },
        Route::Calendar,
    ] {
        for at in 0..14 {
            for line in 0..6 {
                tv.open(Route::Home);
                tv.open(page.clone());
                if !focus_nth(&mut tv, at) {
                    break;
                }
                tv.hold(Key::Select);
                if !focus_nth(&mut tv, line) {
                    break;
                }
                tv.keys(&[Key::Select]);
            }
        }
    }
}

#[test]
fn what_is_behind_an_invite_is_shown() {
    let mut tv = Tv::new(true);
    let (base, heard) = relay(&tv._runtime);
    tv.open(Route::Party {
        item_id: None,
        start_ms: 0,
    });
    // The code's field, then "Join" under it.
    assert!(focus_nth(&mut tv, 3));
    tv.keys(&[Key::Select]);
    tv.shell
        .text_entered(format!("{base}/party/join#ABCDE23456"));
    tv.settle();
    assert!(focus_nth(&mut tv, 4));
    tv.keys(&[Key::Select]);
    let patience = Instant::now() + Duration::from_secs(10);
    while !heard.lock().expect("log").iter().any(|m| m["t"] == "peek") {
        assert!(Instant::now() < patience, "the relay was never asked");
        std::thread::sleep(Duration::from_millis(20));
        tv.settle();
    }
    tv.wait(300);
    tv.settle();
    // What was found can be joined, or left again.
    tv.keys(&[Key::Down, Key::Down, Key::Back]);
}
