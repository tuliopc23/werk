//! The C interface the .NET host loads. The host owns the app's life, the
//! video player and what only .NET can reach; everything drawn and every key
//! is handled here.

mod keys;
mod log;
mod runloop;
mod sys;
mod window;

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use serde::Deserialize;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalSize};
use werk_app::keys::Key;
use werk_app::load::{Loader, Msg, Post, intro_seen};
use werk_core::home::Prefs;
use werk_core::jellyfin::{Client, Device};
use werk_media::{Command, Event};
use werk_storage::{TIZEN_L1_BUDGET_BYTES, WerkStorage};
use werk_ui::{Action, App, Shell, Start};

#[repr(C)]
pub struct WerkConfig {
    data_dir: *const c_char,
    res_dir: *const c_char,
    device_id: *const c_char,
    model: *const c_char,
    width: c_int,
    height: c_int,
    /// Not zero in a build that sends its log over the network.
    inspectable: c_int,
    /// The platform's major version, such as 5 for Tizen 5.5.
    tizen: c_int,
}

/// What the host is asked to do. Called on the main thread.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WerkHost {
    /// For the player. `kind` is one of `command`'s numbers.
    player: extern "C" fn(kind: c_int, number: i64, text: *const c_char),
    exit: extern "C" fn(),
    /// 0 is the start's chime.
    sound: extern "C" fn(id: c_int),
    /// Opens the TV's keyboard on "kind\nvalue"; `werk_text_entered` answers.
    keyboard: extern "C" fn(text: *const c_char),
}

/// The account a build for one's own TV carries, until the sign-in screens
/// are built.
#[derive(Deserialize)]
struct Account {
    server: String,
    user: String,
    password: String,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
    static HOST: Cell<Option<WerkHost>> = const { Cell::new(None) };
}

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

fn text(value: *const c_char) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: the host passes NUL-terminated strings that outlive the call.
    unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned()
}

fn shell() -> Option<Shell> {
    SHELL.with_borrow(Clone::clone)
}

/// A frame was drawn: the shell measures how well the TV keeps up.
pub(crate) fn frame_drawn(at: Instant) {
    if let Some(shell) = shell() {
        shell.frame_drawn(at);
    }
}

/// Drawing stopped because nothing moves.
pub(crate) fn drawing_idle() {
    if let Some(shell) = shell() {
        shell.drawing_idle();
    }
}

/// Puts a command as the host takes it: a number for what to do, one for
/// how much, and the address with its headers, a line each, for a load.
fn command(command: &Command) {
    let Some(host) = HOST.get() else {
        return;
    };
    let (kind, number, text) = match command {
        Command::Load {
            url,
            headers,
            start_ms,
        } => {
            let mut text = url.clone();
            for (name, value) in headers {
                text.push('\n');
                text.push_str(&format!("{name}: {value}"));
            }
            (0, *start_ms, text)
        }
        Command::Pause(paused) => (1, i64::from(*paused), String::new()),
        Command::Seek(ms) => (2, *ms, String::new()),
        Command::Speed(speed) => (3, (speed * 100.0) as i64, String::new()),
        Command::Fit(fit) => (4, *fit as i64, String::new()),
        Command::Audio(nth) => (5, *nth as i64, String::new()),
        Command::Volume(volume) => (6, (volume * 100.0) as i64, String::new()),
        Command::Stop => (7, 0, String::new()),
        Command::Subtitle(nth) => (8, nth.map_or(-1, |n| n as i64), String::new()),
    };
    let text = std::ffi::CString::new(text).unwrap_or_default();
    (host.player)(kind, number, text.as_ptr());
}

/// Builds the window and the app. Returns zero, or -1 with the reason logged.
///
/// # Safety
/// `config` and `host` point to their structures for the length of the call,
/// which is made once, on the main loop's thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_start(config: *const WerkConfig, host: *const WerkHost) -> c_int {
    // SAFETY: the caller's contract.
    let (Some(config), Some(host)) = (unsafe { config.as_ref() }, unsafe { host.as_ref() }) else {
        return -1;
    };
    log::start(&text(config.data_dir), config.inspectable != 0);
    HOST.set(Some(*host));
    match start(config) {
        Ok(()) => 0,
        Err(error) => {
            log::line(&format!("start: {error}"));
            -1
        }
    }
}

fn start(config: &WerkConfig) -> Result<(), Box<dyn std::error::Error>> {
    let data = PathBuf::from(text(config.data_dir));
    let account: Account = serde_json::from_slice(&std::fs::read(
        PathBuf::from(text(config.res_dir)).join("dev.json"),
    )?)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    let runtime = RUNTIME.get_or_init(|| runtime);
    let store = Arc::new(WerkStorage::open(
        data.join("werk.db"),
        TIZEN_L1_BUDGET_BYTES,
    )?);

    let (width, height) = (config.width.max(1) as u32, config.height.max(1) as u32);
    let ratio = width as f32 / werk_app::metrics::WIDTH;
    let window = window::TvWindow::new(width, height)?;
    runloop::install(window)?;
    let app = App::new()?;
    app.window()
        .dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: ratio,
        });
    app.window().dispatch_event(WindowEvent::Resized {
        size: LogicalSize::new(werk_app::metrics::WIDTH, height as f32 / ratio),
    });
    app.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    // What the TV's player takes follows from its Tizen.
    werk_ui::set_device(werk_media::Device::Tizen(config.tizen.clamp(0, 255) as u8));
    let brief = intro_seen(&store);
    app.global::<Start>().set_brief(brief);
    app.show()?;
    APP.set(Some(app));
    let since = Instant::now();
    if !brief && let Some(host) = HOST.get() {
        (host.sound)(0);
    }
    listen_to_the_remote()?;

    let device = Device {
        name: format!("Samsung {}", text(config.model)),
        id: text(config.device_id),
        version: env!("CARGO_PKG_VERSION").into(),
    };
    let client = Client::new(
        werk_core::build_http_client("Werk-Tizen")?,
        account.server.clone(),
        device,
    );
    runtime.spawn(async move {
        // A kept session shows the home screen without waiting for the server.
        let key = format!("{} {}", client.base, account.user);
        let kept = store
            .get_setting("session", &key)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<(String, String)>(&s).ok());
        let client = match kept {
            Some((token, user)) => client.signed_in(token, user),
            None => match client.sign_in(&account.user, &account.password).await {
                Ok(client) => {
                    let session = (&client.token, &client.user_id);
                    if let Ok(session) = serde_json::to_string(&session) {
                        let now = jiff::Timestamp::now().as_second();
                        let _ = store.set_setting("session", &key, &session, now);
                    }
                    client
                }
                Err(error) => {
                    log::line(&format!("sign-in: {error}"));
                    return;
                }
            },
        };
        let _ = slint::invoke_from_event_loop(move || {
            open_home(client, store, ratio, since, brief);
        });
    });
    Ok(())
}

fn open_home(client: Client, store: Arc<WerkStorage>, ratio: f32, since: Instant, brief: bool) {
    let Some(runtime) = RUNTIME.get() else {
        return;
    };
    let post: Post = Arc::new(|msg: Msg| {
        let _ = slint::invoke_from_event_loop(move || {
            if let Msg::Offline(error) = &msg {
                log::line(&format!("server: {error}"));
            }
            if let Some(shell) = shell() {
                shell.receive(msg);
            }
        });
    });
    let loader = Loader::new(runtime.handle().clone(), client, store, post);
    let shell = APP.with_borrow(|app| {
        app.as_ref()
            .map(|app| Shell::new(app, loader, Prefs::default(), ratio, since, brief))
    });
    let Some(shell) = shell else {
        return;
    };
    shell.set_host_keyboard(true);
    shell.on_action(move |action| {
        let Some(host) = HOST.get() else {
            return;
        };
        match action {
            Action::Exit => (host.exit)(),
            Action::Sound(sound) => (host.sound)(*sound as c_int),
            Action::Player(wanted) => command(wanted),
            Action::EditText { value, kind, .. } => {
                let text = format!("{}\n{value}", kind.name());
                let text = std::ffi::CString::new(text).unwrap_or_default();
                (host.keyboard)(text.as_ptr());
            }
            other => log::line(&format!("not built yet: {other:?}")),
        }
    });
    SHELL.set(Some(shell.clone()));
    shell.start();
}

unsafe extern "C" fn key_down(_: sys::Ptr, _: c_int, event: sys::Ptr) -> u8 {
    // SAFETY: the data of a key event is an `Ecore_Event_Key`.
    let Some(key) = (unsafe { pressed(event) }) else {
        return sys::PASS_ON;
    };
    if let Some(shell) = shell() {
        shell.key_down(key);
    }
    runloop::wake();
    sys::PASS_ON
}

unsafe extern "C" fn key_up(_: sys::Ptr, _: c_int, event: sys::Ptr) -> u8 {
    // SAFETY: as in `key_down`.
    if let (Some(key), Some(shell)) = (unsafe { pressed(event) }, shell()) {
        shell.key_up(key);
    }
    runloop::wake();
    sys::PASS_ON
}

/// # Safety
/// `event` points to an `Ecore_Event_Key` or is null.
unsafe fn pressed(event: sys::Ptr) -> Option<Key> {
    // SAFETY: the caller's contract.
    let event = unsafe { (event as *const sys::KeyEvent).as_ref() }?;
    let name = text(event.keyname);
    let key = keys::from_name(&name);
    if key.is_none() {
        log::line(&format!("unknown key: {name}"));
    }
    key
}

fn listen_to_the_remote() -> Result<(), String> {
    let ecore = sys::Ecore::load()?;
    let (down, up) = sys::key_event_types()?;
    // SAFETY: handlers that take no data.
    unsafe {
        (ecore.ecore_event_handler_add)(down, key_down, std::ptr::null_mut());
        (ecore.ecore_event_handler_add)(up, key_up, std::ptr::null_mut());
    }
    Ok(())
}

/// The app left the screen: keys let go elsewhere are never seen.
#[unsafe(no_mangle)]
/// What was typed on the TV's keyboard.
///
/// # Safety
/// `text` is a string that ends in a nought, or null.
pub unsafe extern "C" fn werk_text_entered(text_in: *const c_char) {
    if let Some(shell) = shell() {
        shell.text_entered(text(text_in));
    }
    runloop::wake();
}

#[unsafe(no_mangle)]
pub extern "C" fn werk_pause() {
    log::line("paused");
    if let Some(shell) = shell() {
        shell.release_keys();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn werk_resume() {
    log::line("resumed");
    runloop::wake();
}

/// What the player saw: 0 loaded (`a` the length), 1 position (`a` of `b`),
/// 2 buffering, 3 paused, 4 ended, 5 failed (`text` says why), 6 tracks
/// (`text` is the audio names then the subtitle names, a line each, tabs
/// between), 7 a subtitle line that stays `a` milliseconds.
///
/// # Safety
/// `text` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn werk_player_event(kind: c_int, a: i64, b: i64, detail: *const c_char) {
    let event = match kind {
        0 => Event::Loaded { duration_ms: a },
        1 => Event::Position {
            ms: a,
            duration_ms: b,
        },
        2 => Event::Buffering(a != 0),
        3 => Event::Paused(a != 0),
        4 => Event::Ended,
        5 => {
            let error = text(detail);
            log::line(&format!("video: {error}"));
            Event::Error(error)
        }
        6 => {
            let detail = text(detail);
            let (audio, subtitles) = detail.split_once('\n').unwrap_or((&detail, ""));
            let names = |line: &str| {
                line.split('\t')
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            Event::Tracks {
                audio: names(audio),
                subtitles: names(subtitles),
            }
        }
        7 => Event::Cue {
            text: text(detail),
            ms: a,
        },
        _ => return,
    };
    if let Some(shell) = shell() {
        shell.player_event(event);
    }
    runloop::wake();
}
