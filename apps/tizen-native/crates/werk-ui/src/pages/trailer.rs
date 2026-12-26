//! A title's trailer, over the whole screen. It plays only when asked for, and
//! never counts as watching the title.

use std::any::Any;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use werk_app::action::Action;
use werk_app::keys::{Input, Key};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_media::{Command, Event};

use crate::page::{Chrome, Ctx, View};
use crate::{Player, PlayerButton, PlayerRow};

const OSD: Duration = Duration::from_secs(4);
const STEP_MS: i64 = 10_000;

/// The YouTube video an address names.
pub fn youtube_id(address: &str) -> Option<&str> {
    let rest = address.split_once("://")?.1;
    let (host, path) = rest.split_once('/')?;
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    let id = match host {
        "youtu.be" => path,
        "youtube.com" | "youtube-nocookie.com" => match path.split_once("v=") {
            Some((_, id)) => id,
            None => ["embed/", "shorts/", "v/"]
                .iter()
                .find_map(|p| path.strip_prefix(p))?,
        },
        _ => return None,
    };
    let id = id.split(['?', '&', '/', '#']).next()?;
    let named = id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    named.then_some(id)
}

/// The file in a player answer that has picture and sound together.
fn stream_of(answer: &Value) -> Option<String> {
    answer["streamingData"]["formats"]
        .as_array()?
        .iter()
        .rev()
        .find_map(|f| f["url"].as_str())
        .map(str::to_owned)
}

const ANDROID: &str = "com.google.android.youtube/20.10.41 (Linux; U; Android 11) gzip";
const VISION: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 \
                      (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// One of YouTube's own apps, as its player API knows it.
struct Caller {
    number: &'static str,
    agent: &'static str,
    client: fn() -> Value,
}

/// The first gives a playlist in every size; the second one small whole file.
const CALLERS: [Caller; 2] = [
    Caller {
        number: "101",
        agent: VISION,
        client: || {
            json!({
                "clientName": "VISIONOS", "clientVersion": "1.02", "hl": "en", "gl": "US",
                "deviceMake": "Apple", "deviceModel": "RealityDevice17,1",
                "osName": "visionOS", "osVersion": "26.5.23O471",
            })
        },
    },
    Caller {
        number: "3",
        agent: ANDROID,
        client: || {
            json!({
                "clientName": "ANDROID", "clientVersion": "20.10.41", "hl": "en", "gl": "US",
                "deviceMake": "Google", "deviceModel": "Pixel 5", "osName": "Android",
                "osVersion": "11", "androidSdkVersion": "30", "platform": "MOBILE",
            })
        },
    },
];

/// A playlist cut down to one H.264 size no taller than 720, which every TV
/// plays, and the sound that goes with it.
fn trim(master: &str) -> Option<String> {
    let lines: Vec<&str> = master.lines().collect();
    let height = |l: &str| -> Option<u32> {
        let size = l.split("RESOLUTION=").nth(1)?.split(',').next()?;
        size.split_once('x')?.1.parse().ok()
    };
    let (_, info, address) = lines
        .windows(2)
        .filter(|w| w[0].starts_with("#EXT-X-STREAM-INF") && w[0].contains("avc1"))
        .filter_map(|w| Some((height(w[0]).filter(|h| *h <= 720)?, w[0], w[1])))
        .max_by_key(|v| v.0)?;
    let group = info
        .split("AUDIO=\"")
        .nth(1)
        .and_then(|a| a.split('"').next());
    let mut out = String::from("#EXTM3U\n#EXT-X-INDEPENDENT-SEGMENTS\n");
    if let Some(group) = group {
        let named = format!("GROUP-ID=\"{group}\"");
        for line in &lines {
            if line.starts_with("#EXT-X-MEDIA")
                && line.contains("TYPE=AUDIO")
                && line.contains(&named)
            {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    // The subtitles it names were left out.
    let info = info.replace(",SUBTITLES=\"vtt\"", "");
    out.push_str(&format!("{info}\n{address}\n"));
    Some(out)
}

/// Hands a playlist to the TV's player from this TV, as it only takes addresses.
fn serve(playlist: String) -> Option<String> {
    static HELD: Mutex<String> = Mutex::new(String::new());
    static PORT: OnceLock<Option<u16>> = OnceLock::new();
    let port = (*PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut asked = [0; 2048];
                let _ = stream.read(&mut asked);
                let body = HELD.lock().map(|h| h.clone()).unwrap_or_default();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Some(port)
    }))?;
    *HELD.lock().ok()? = playlist;
    Some(format!("http://127.0.0.1:{port}/trailer.m3u8"))
}

/// Asks YouTube's player API once, and again with the visitor id it hands out
/// when it refuses without one.
async fn ask(http: &reqwest::Client, caller: &Caller, id: &str) -> Option<Value> {
    let mut visitor: Option<String> = None;
    for _ in 0..2 {
        let mut client = (caller.client)();
        if let Some(v) = &visitor {
            client["visitorData"] = v.as_str().into();
        }
        let answer: Value = http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", caller.agent)
            .header("Origin", "https://www.youtube.com")
            .header("X-YouTube-Client-Name", caller.number)
            .json(&json!({
                "videoId": id,
                "context": { "client": client },
                "contentCheckOk": true,
                "racyCheckOk": true,
            }))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        if answer["playabilityStatus"]["status"] == "OK" {
            return Some(answer);
        }
        visitor = Some(
            answer["responseContext"]["visitorData"]
                .as_str()?
                .to_owned(),
        );
    }
    None
}

/// The address to play and the agent to play it as. It only works from the one
/// that asked, so the TV asks itself.
pub(super) async fn resolve(http: reqwest::Client, id: String) -> Option<(String, &'static str)> {
    for caller in &CALLERS {
        let Some(answer) = ask(&http, caller, &id).await else {
            continue;
        };
        if let Some(address) = answer["streamingData"]["hlsManifestUrl"].as_str() {
            let master = match http.get(address).send().await {
                Ok(response) => response.text().await.ok(),
                Err(_) => None,
            };
            if let Some(url) = master.and_then(|m| trim(&m)).and_then(serve) {
                return Some((url, caller.agent));
            }
        }
        if let Some(url) = stream_of(&answer) {
            return Some((url, caller.agent));
        }
    }
    None
}

type Apply = Box<dyn FnOnce(&mut TrailerPage) + Send>;

pub struct TrailerPage {
    route: Route,
    item_id: String,
    /// A pasted address, in place of a title's trailer.
    address: Option<String>,
    title: String,
    position_ms: i64,
    duration_ms: i64,
    paused: bool,
    buffering: bool,
    loaded: bool,
    failed: bool,
    shown_until: Instant,
    ticked: Instant,
    out: VecDeque<Action>,
}

impl TrailerPage {
    pub fn new(route: Route, item_id: String) -> Self {
        TrailerPage {
            route,
            item_id,
            address: None,
            title: String::new(),
            position_ms: 0,
            duration_ms: 0,
            paused: false,
            buffering: true,
            loaded: false,
            failed: false,
            shown_until: werk_app::clock::now() + OSD,
            ticked: werk_app::clock::now(),
            out: VecDeque::new(),
        }
    }

    /// A pasted address played on its own: the trailer's screen, without a
    /// title to ask the server about.
    pub fn link(route: Route, url: String) -> Self {
        let mut page = Self::new(route, String::new());
        page.address = Some(url);
        page
    }

    fn command(&mut self, command: Command) {
        self.out.push_back(Action::Player(command));
    }

    fn fetch(&self, loader: &Loader, token: u64) {
        let client = loader.client().clone();
        let id = self.item_id.clone();
        let pasted = self.address.clone();
        loader.spawn(token, async move {
            let (title, address) = match pasted {
                Some(address) => (name_of(&address).to_owned(), address),
                None => {
                    let item = client.title(&id).await.unwrap_or_default();
                    let trailer = item.remote_trailers.into_iter().find_map(|t| t.url);
                    (item.name.unwrap_or_default(), trailer.unwrap_or_default())
                }
            };
            let found = match youtube_id(&address) {
                Some(id) => resolve(client.http().clone(), id.to_owned())
                    .await
                    .map(|(url, agent)| (url, vec![("User-Agent".to_owned(), agent.to_owned())])),
                None => address.starts_with("http").then(|| (address, Vec::new())),
            };
            let apply: Apply = Box::new(move |page| {
                page.title = title;
                match found {
                    Some((url, headers)) => page.command(Command::Load {
                        url,
                        headers,
                        start_ms: 0,
                        convert: None,
                        live: false,
                    }),
                    None => page.failed = true,
                }
            });
            apply
        });
    }

    fn key(&mut self, key: Key) {
        self.shown_until = werk_app::clock::now() + OSD;
        match key {
            Key::Back | Key::Stop => self.out.push_back(Action::Back),
            Key::Select if self.failed => self.out.push_back(Action::Back),
            Key::Select | Key::PlayPause => self.command(Command::Pause(!self.paused)),
            Key::Play => self.command(Command::Pause(false)),
            Key::Pause => self.command(Command::Pause(true)),
            Key::Left | Key::Rewind | Key::Right | Key::FastForward if self.loaded => {
                let by = if matches!(key, Key::Left | Key::Rewind) {
                    -STEP_MS
                } else {
                    STEP_MS
                };
                self.position_ms = (self.position_ms + by).clamp(0, self.duration_ms);
                self.command(Command::Seek(self.position_ms));
            }
            _ => {}
        }
    }
}

/// The file the address names, else all of it.
fn name_of(address: &str) -> &str {
    let path = address.split(['?', '#']).next().unwrap_or(address);
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(address)
}

fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

impl View for TrailerPage {
    fn route(&self) -> &Route {
        &self.route
    }

    fn open(&mut self, cx: &mut Ctx) {
        self.fetch(cx.loader, cx.token);
    }

    fn input(&mut self, _cx: &mut Ctx, input: Input, _now: Instant) -> Option<Action> {
        if let Input::Press { key, .. } = input {
            self.key(key);
        }
        None
    }

    fn data(&mut self, _cx: &mut Ctx, data: Box<dyn Any + Send>) {
        if let Ok(apply) = data.downcast::<Apply>() {
            apply(self);
        }
    }

    fn close(&mut self, _cx: &mut Ctx) -> Vec<Command> {
        vec![Command::Stop]
    }

    fn player(&mut self, _cx: &mut Ctx, event: Event) {
        match event {
            Event::Loaded { duration_ms } => {
                self.loaded = true;
                self.buffering = false;
                self.duration_ms = duration_ms;
            }
            Event::Position { ms, duration_ms } => {
                self.position_ms = ms;
                self.duration_ms = duration_ms;
                self.buffering = false;
            }
            Event::Buffering(b) => self.buffering = b,
            Event::Paused(p) => self.paused = p,
            Event::Ended => self.out.push_back(Action::Back),
            Event::Error(_) => self.failed = true,
            _ => {}
        }
    }

    fn take_action(&mut self) -> Option<Action> {
        self.out.pop_front()
    }

    // The controls leave by themselves.
    fn deadline(&self) -> Option<Instant> {
        Some(self.ticked + Duration::from_millis(500))
    }

    fn timed(&mut self, _cx: &mut Ctx, now: Instant) {
        self.ticked = now;
    }

    fn sync(&mut self, cx: &mut Ctx) {
        let ui = cx.app.global::<Player>();
        ui.set_title(self.title.as_str().into());
        ui.set_subtitle(
            if self.failed {
                "This trailer can't be played. Press Back."
            } else {
                "Trailer"
            }
            .into(),
        );
        ui.set_overview(Default::default());
        ui.set_live(false);
        ui.set_elapsed(clock(self.position_ms).into());
        let left = self.duration_ms - self.position_ms;
        ui.set_remaining(if self.duration_ms > 0 {
            format!("-{}", clock(left)).into()
        } else {
            Default::default()
        });
        ui.set_progress(if self.duration_ms > 0 {
            self.position_ms as f32 / self.duration_ms as f32
        } else {
            0.0
        });
        ui.set_clock(Default::default());
        ui.set_ends(Default::default());
        ui.set_covering(!self.loaded);
        ui.set_buffering(self.buffering && !self.failed);
        let osd = self.failed || self.paused || werk_app::clock::now() < self.shown_until;
        ui.set_osd(osd);
        ui.set_paused(false);
        ui.set_seek_focused(true);
        // What the last title left on the player.
        for held in [ui.get_buttons().row_count(), ui.get_rows().row_count()] {
            if held > 0 {
                ui.set_buttons(ModelRc::new(VecModel::<PlayerButton>::default()));
                ui.set_rows(ModelRc::new(VecModel::<PlayerRow>::default()));
            }
        }
        ui.set_skip(Default::default());
        ui.set_next(Default::default());
        ui.set_cue(Default::default());
        ui.set_sheet(Default::default());
    }

    fn chrome(&self) -> Chrome {
        Chrome {
            shown: false,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_master_playlist_is_cut_to_a_size_every_tv_plays() {
        let master = "#EXTM3U\n\
            #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"sound.m3u8\"\n\
            #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"b\",URI=\"other.m3u8\"\n\
            #EXT-X-STREAM-INF:CODECS=\"avc1\",RESOLUTION=640x360,AUDIO=\"b\"\nsmall.m3u8\n\
            #EXT-X-STREAM-INF:CODECS=\"avc1\",RESOLUTION=1280x720,AUDIO=\"a\",SUBTITLES=\"vtt\"\nfit.m3u8\n\
            #EXT-X-STREAM-INF:CODECS=\"avc1\",RESOLUTION=3840x2160\nbig.m3u8\n";
        let cut = super::trim(master).unwrap_or_default();
        assert!(cut.contains("fit.m3u8") && cut.contains("sound.m3u8"));
        assert!(!cut.contains("big.m3u8") && !cut.contains("other.m3u8"));
        assert!(!cut.contains("SUBTITLES"));
        assert_eq!(super::trim("#EXTM3U\n"), None);
        // The TV reads it back from this device.
        let url = super::serve(cut.clone()).unwrap_or_default();
        let at = url.trim_start_matches("http://");
        let (host, path) = at.split_once('/').unwrap_or_default();
        let mut stream = std::net::TcpStream::connect(host).ok();
        let mut answer = String::new();
        if let Some(stream) = &mut stream {
            use std::io::{Read as _, Write as _};
            // Sent in one piece: the server reads it in one.
            let _ = stream.write_all(format!("GET /{path} HTTP/1.1\r\n\r\n").as_bytes());
            let _ = stream.read_to_string(&mut answer);
        }
        assert!(answer.ends_with(&cut), "{answer}");
    }

    use super::*;

    #[test]
    fn youtube_addresses_give_their_video() {
        for address in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ?t=4",
            "https://m.youtube.com/watch?list=a&v=dQw4w9WgXcQ&x=1",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
        ] {
            assert_eq!(youtube_id(address), Some("dQw4w9WgXcQ"), "{address}");
        }
        assert_eq!(youtube_id("https://example.com/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(youtube_id("https://youtu.be/short"), None);
    }

    #[test]
    fn only_a_whole_file_is_taken() {
        let answer = json!({
            "playabilityStatus": {"status": "OK"},
            "streamingData": {
                "formats": [{"url": "https://a/360"}],
                "adaptiveFormats": [{"url": "https://a/video-only"}],
            },
        });
        assert_eq!(stream_of(&answer).as_deref(), Some("https://a/360"));
        assert_eq!(
            stream_of(&json!({"playabilityStatus": {"status": "ERROR"}})),
            None
        );
    }

    #[test]
    fn keys_drive_the_player_and_back_leaves() {
        let route = Route::Trailer {
            item_id: "x".into(),
        };
        let mut page = TrailerPage::new(route, "x".into());
        page.key(Key::Select);
        assert_eq!(
            page.out.pop_front(),
            Some(Action::Player(Command::Pause(true)))
        );
        page.key(Key::Back);
        assert_eq!(page.out.pop_front(), Some(Action::Back));
    }
}
