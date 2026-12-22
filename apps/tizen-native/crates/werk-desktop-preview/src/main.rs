//! The TV app in a desktop window, against a real server.
//!
//! `WERK_SERVER`, `WERK_USER` and `WERK_PASSWORD` sign in. Arrows, Return and
//! Escape are the remote. `--script` plays keys and saves screenshots, such as
//! `--script "wait:4000 Down Down shot:home.png quit"`.

mod mpv;
mod perf;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Timer, TimerMode};
use werk_app::keys::Key;
use werk_app::load::{Loader, Msg, Post, intro_seen};
use werk_core::home::Prefs;
use werk_core::jellyfin::{Client, Device};
use werk_storage::WerkStorage;
use werk_ui::{Action, App, Shell, session};

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

fn env(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("set {name}"))
}

enum Step {
    Wait(u64),
    /// Text for the field being filled, `+` standing for a space.
    Type(String),
    Key(Key),
    Shot(PathBuf),
    Quit,
    /// Select held down, and let go.
    Press,
    Release,
}

fn script(text: &str) -> Vec<Step> {
    text.split_whitespace()
        .filter_map(|word| {
            Some(match word.split_once(':') {
                Some(("wait", ms)) => Step::Wait(ms.parse().ok()?),
                Some(("shot", path)) => Step::Shot(path.into()),
                Some(("type", text)) => Step::Type(text.replace('+', " ")),
                _ => match word {
                    "Up" => Step::Key(Key::Up),
                    "Down" => Step::Key(Key::Down),
                    "Left" => Step::Key(Key::Left),
                    "Right" => Step::Key(Key::Right),
                    "Select" => Step::Key(Key::Select),
                    "Back" => Step::Key(Key::Back),
                    "PlayPause" => Step::Key(Key::PlayPause),
                    "Next" => Step::Key(Key::Next),
                    "Previous" => Step::Key(Key::Previous),
                    "FastForward" => Step::Key(Key::FastForward),
                    "Rewind" => Step::Key(Key::Rewind),
                    "Info" => Step::Key(Key::Info),
                    "Stop" => Step::Key(Key::Stop),
                    "quit" => Step::Quit,
                    "Press" => Step::Press,
                    "Release" => Step::Release,
                    _ => return None,
                },
            })
        })
        .collect()
}

fn play(shell: Shell, app: slint::Weak<App>, mut steps: std::vec::IntoIter<Step>) {
    let Some(step) = steps.next() else {
        return;
    };
    // Long enough for one glide to finish before the next step.
    let mut wait = Duration::from_millis(350);
    match step {
        Step::Wait(ms) => wait = Duration::from_millis(ms),
        Step::Type(text) => shell.text_entered(text),
        Step::Press => shell.key_down(Key::Select),
        Step::Release => shell.key_up(Key::Select),
        Step::Key(key) => {
            perf::pressed();
            perf::step(|| shell.key_down(key));
            perf::step(|| shell.key_up(key));
        }
        Step::Shot(path) => {
            if let Some(app) = app.upgrade() {
                match app.window().take_snapshot() {
                    Ok(pixels) => {
                        let saved = image::save_buffer(
                            &path,
                            pixels.as_bytes(),
                            pixels.width(),
                            pixels.height(),
                            image::ExtendedColorType::Rgba8,
                        );
                        match saved {
                            Ok(()) => println!("saved {}", path.display()),
                            Err(e) => eprintln!("screenshot: {e}"),
                        }
                    }
                    Err(e) => eprintln!("screenshot: {e}"),
                }
            }
        }
        Step::Quit => {
            let _ = slint::quit_event_loop();
            return;
        }
    }
    Timer::single_shot(wait, move || play(shell, app, steps));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    let data = std::env::var("WERK_DATA").unwrap_or_else(|_| "target/preview-data".into());
    std::fs::create_dir_all(&data)?;
    let store = Arc::new(WerkStorage::open(PathBuf::from(&data).join("werk.db"))?);
    let mut client = Client::new(
        werk_core::build_http_client("Werk-Preview")?,
        std::env::var("WERK_SERVER").unwrap_or_default(),
        Device {
            name: "Desktop preview".into(),
            id: "werk-desktop-preview".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
    );
    // A session kept from a sign-in in the app, or one from the environment.
    if let Ok(user) = env("WERK_USER") {
        client = runtime.block_on(client.sign_in(&user, &env("WERK_PASSWORD")?))?;
    } else if let Some(session) = session::current(&store) {
        client = client
            .at(session.base)
            .signed_in(session.token, session.user_id);
    }

    let app = App::new()?;
    let post: Post = Arc::new(|msg: Msg| {
        let _ = slint::invoke_from_event_loop(move || {
            SHELL.with_borrow(|shell| {
                if let Some(shell) = shell {
                    perf::step(|| shell.receive(msg));
                }
            });
        });
    });
    let brief = intro_seen(&store);
    let loader = Loader::new(runtime.handle().clone(), client, store, post);
    let ratio = app.window().scale_factor();
    let shell = Shell::new(&app, loader, Prefs::default(), ratio, Instant::now(), brief);
    let player = mpv::Player::new(&app)?;
    let asked = player.clone();
    shell.on_action(move |action| match action {
        Action::Exit => {
            let _ = slint::quit_event_loop();
        }
        Action::Player(command) => asked.command(command),
        Action::Sound(_) => {}
        other => println!("not built yet: {other:?}"),
    });
    SHELL.with_borrow_mut(|slot| *slot = Some(shell.clone()));

    let keys = shell.clone();
    app.on_key(move |text, down| keys.raw_key(&text, down));

    shell.start();
    // What the TV's player would raise, and a frame for each of the video's.
    let watch = Timer::default();
    let (heard, listener, window) = (player.clone(), shell.clone(), app.as_weak());
    watch.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        for event in heard.events() {
            listener.player_event(event);
        }
        if heard.playing()
            && let Some(app) = window.upgrade()
        {
            app.window().request_redraw();
        }
    });
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--script") {
        let steps = script(&args.next().unwrap_or_default()).into_iter();
        play(shell, app.as_weak(), steps);
    }
    app.run()?;
    perf::report();
    Ok(())
}
