//! The preview's player: libmpv drawing into the window beneath the interface,
//! taking the commands the TV's player takes and saying what it says.

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_void};
use std::rc::Rc;

use libmpv2::Mpv;
use libmpv2::events::{Event as Mpvs, PropertyData};
use libmpv2::render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType};
use slint::{ComponentHandle, GraphicsAPI, RenderingState};
use werk_media::{Command, Event, Fit};
use werk_ui::App;

type Lookup<'a> = dyn Fn(&std::ffi::CStr) -> *const c_void + 'a;

fn proc_address(lookup: &&'static Lookup<'static>, name: &str) -> *mut c_void {
    CString::new(name).map_or(std::ptr::null_mut(), |name| lookup(&name).cast_mut())
}

#[derive(Clone)]
pub struct Player {
    mpv: &'static Mpv,
    playing: Rc<Cell<bool>>,
}

impl Player {
    pub fn new(app: &App) -> Result<Player, Box<dyn std::error::Error>> {
        let mpv = Mpv::with_initializer(|init| {
            init.set_property("vo", "libmpv")?;
            init.set_property("hwdec", "auto-safe")?;
            // The interface draws the subtitles; mpv only says what they read.
            init.set_property("sub-visibility", "no")?;
            init.set_property("sub-auto", "no")?;
            Ok(())
        })?;
        // It lives as long as the program, and the drawing borrows it.
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));
        mpv.observe_property("time-pos", libmpv2::Format::Double, 0)?;
        mpv.observe_property("pause", libmpv2::Format::Flag, 0)?;
        mpv.observe_property("paused-for-cache", libmpv2::Format::Flag, 0)?;
        mpv.observe_property("sub-text", libmpv2::Format::String, 0)?;
        let player = Player {
            mpv,
            playing: Rc::default(),
        };

        let render: RefCell<Option<RenderContext<'static>>> = RefCell::default();
        let playing = player.playing.clone();
        let weak = app.as_weak();
        app.window()
            .set_rendering_notifier(move |state, api| match state {
                RenderingState::RenderingSetup => {
                    let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
                        eprintln!("player: the window is not drawn with OpenGL");
                        return;
                    };
                    // SAFETY: mpv looks its functions up while the context is
                    // being made, and not after this returns.
                    let lookup: &'static Lookup<'static> =
                        unsafe { std::mem::transmute::<&Lookup<'_>, _>(*get_proc_address) };
                    let made = mpv.create_render_context(vec![
                        RenderParam::ApiType(RenderParamApiType::OpenGl),
                        RenderParam::InitParams(OpenGLInitParams {
                            get_proc_address: proc_address,
                            ctx: lookup,
                        }),
                    ]);
                    match made {
                        Ok(context) => *render.borrow_mut() = Some(context),
                        Err(e) => eprintln!("player: {e}"),
                    }
                }
                RenderingState::AfterRendering => crate::perf::frame_done(),
                RenderingState::BeforeRendering => {
                    crate::perf::frame_begins();
                    if !playing.get() {
                        return;
                    }
                    let (Some(app), Some(context)) = (weak.upgrade(), &*render.borrow()) else {
                        return;
                    };
                    let size = app.window().size();
                    let drawn = context.render::<&'static Lookup<'static>>(
                        0,
                        size.width as i32,
                        size.height as i32,
                        true,
                    );
                    if let Err(e) = drawn {
                        eprintln!("player: {e}");
                    }
                }
                RenderingState::RenderingTeardown => *render.borrow_mut() = None,
                _ => {}
            })?;
        Ok(player)
    }

    pub fn command(&self, command: &Command) {
        if std::env::var_os("WERK_TRACE").is_some() {
            eprintln!("player: {command:?}");
        }
        let done = match command {
            Command::Load {
                url,
                headers,
                start_ms,
                ..
            } => {
                self.playing.set(true);
                let fields: Vec<String> = headers
                    .iter()
                    .map(|(n, v)| format!("{n}: {v}").replace(',', "\\,"))
                    .collect();
                self.mpv
                    .set_property("http-header-fields", fields.join(","))
                    .and_then(|()| {
                        let start = format!("{:.3}", *start_ms as f64 / 1000.0);
                        self.mpv.set_property("start", start)
                    })
                    .and_then(|()| self.mpv.set_property("pause", false))
                    .and_then(|()| self.mpv.set_property("sid", "no"))
                    .and_then(|()| self.mpv.set_property("volume", 100i64))
                    .and_then(|()| self.mpv.command("loadfile", &[url, "replace"]))
            }
            Command::Pause(paused) => self.mpv.set_property("pause", *paused),
            Command::Seek(ms) => {
                let at = format!("{:.3}", *ms as f64 / 1000.0);
                self.mpv.command("seek", &[&at, "absolute"])
            }
            Command::Speed(speed) => self.mpv.set_property("speed", f64::from(*speed)),
            Command::Fit(fit) => self
                .mpv
                .set_property("keepaspect", *fit != Fit::Stretch)
                .and_then(|()| {
                    let crop = if *fit == Fit::Crop { 1.0 } else { 0.0 };
                    self.mpv.set_property("panscan", crop)
                }),
            Command::Audio(nth) => self.mpv.set_property("aid", *nth as i64 + 1),
            Command::Volume(volume) => self.mpv.set_property("volume", f64::from(*volume) * 100.0),
            Command::Subtitle(Some(nth)) => self.mpv.set_property("sid", *nth as i64 + 1),
            Command::Subtitle(None) => self.mpv.set_property("sid", "no"),
            Command::Stop => {
                self.playing.set(false);
                self.mpv.command("stop", &[])
            }
        };
        if let Err(e) = done {
            eprintln!("player: {command:?}: {e}");
        }
    }

    pub fn playing(&self) -> bool {
        self.playing.get()
    }

    /// The tracks inside the file, each by its title or language.
    fn tracks(&self) -> Event {
        let (mut audio, mut subtitles) = (Vec::new(), Vec::new());
        let count = self
            .mpv
            .get_property::<i64>("track-list/count")
            .unwrap_or(0);
        for i in 0..count {
            let text = |field: &str| {
                self.mpv
                    .get_property::<String>(&format!("track-list/{i}/{field}"))
                    .ok()
            };
            let list = match text("type").as_deref() {
                Some("audio") => &mut audio,
                Some("sub") => &mut subtitles,
                _ => continue,
            };
            let name = text("title")
                .or_else(|| text("lang"))
                .unwrap_or_else(|| format!("Track {}", list.len() + 1));
            list.push(name);
        }
        Event::Tracks { audio, subtitles }
    }

    /// What has happened since the last look.
    pub fn events(&self) -> Vec<Event> {
        let mut out = Vec::new();
        let duration = || {
            self.mpv
                .get_property::<f64>("duration")
                .map_or(0, |s| (s * 1000.0) as i64)
        };
        while let Some(event) = self.mpv.wait_event(0.0) {
            match event {
                Ok(Mpvs::FileLoaded) => {
                    out.push(self.tracks());
                    out.push(Event::Loaded {
                        duration_ms: duration(),
                    });
                }
                Ok(Mpvs::PropertyChange { name, change, .. }) => match (name, change) {
                    ("time-pos", PropertyData::Double(s)) => out.push(Event::Position {
                        ms: (s * 1000.0) as i64,
                        duration_ms: duration(),
                    }),
                    ("pause", PropertyData::Flag(on)) => out.push(Event::Paused(on)),
                    ("sub-text", PropertyData::Str(text)) => out.push(Event::Cue {
                        text: text.to_owned(),
                        ms: 0,
                    }),
                    ("paused-for-cache", PropertyData::Flag(on)) => {
                        out.push(Event::Buffering(on));
                    }
                    _ => {}
                },
                Ok(Mpvs::PlaybackRestart) => out.push(Event::Buffering(false)),
                Ok(Mpvs::EndFile(reason)) if reason == libmpv2::mpv_end_file_reason::Eof => {
                    out.push(Event::Ended);
                }
                Err(e) if self.playing.get() => out.push(Event::Error(e.to_string())),
                _ => {}
            }
        }
        out
    }
}
