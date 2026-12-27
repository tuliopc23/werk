//! The app's log, kept in its data folder. An inspectable build also sends it
//! to whoever connects on port 8124, as a retail TV gives no other way in.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

/// Maximum size of `native.log` before rotating into `native.last.log`.
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

struct LogState {
    path: PathBuf,
    started: Instant,
    writer: Mutex<Option<(File, u64)>>,
}

static LOG: OnceLock<LogState> = OnceLock::new();

pub fn start(data_dir: &str, serve: bool) {
    let path = PathBuf::from(data_dir).join("native.log");
    let _ = std::fs::rename(&path, path.with_extension("last.log"));
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    let _ = LOG.set(LogState {
        path,
        started: Instant::now(),
        writer: Mutex::new(file.map(|f| (f, 0))),
    });
    std::panic::set_hook(Box::new(|panic| line(&format!("panic: {panic}"))));
    if serve {
        std::thread::spawn(serve_log);
    }
}

pub fn line(text: &str) {
    werk_app::logbook::note(text);
    let Some(state) = LOG.get() else {
        return;
    };
    let mut guard = state.writer.lock().unwrap_or_else(PoisonError::into_inner);
    let elapsed = state.started.elapsed().as_secs_f64();
    if guard.is_none()
        && let Ok(file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&state.path)
    {
        *guard = Some((file, 0));
    }
    if let Some((file, written)) = guard.as_mut() {
        let line_buf = format!("{elapsed:9.3} {text}\n");
        if file.write_all(line_buf.as_bytes()).is_ok() {
            *written += line_buf.len() as u64;
        }
        if *written >= MAX_LOG_BYTES {
            *guard = None;
            let _ = std::fs::rename(&state.path, state.path.with_extension("last.log"));
        }
    }
}

fn serve_log() {
    let Ok(listener) = std::net::TcpListener::bind("0.0.0.0:8124") else {
        return;
    };
    for mut peer in listener.incoming().flatten() {
        let Some(state) = LOG.get() else {
            continue;
        };
        for file_path in [state.path.with_extension("last.log"), state.path.clone()] {
            if let Ok(mut file) = File::open(file_path) {
                let _ = std::io::copy(&mut file, &mut peer);
            }
        }
    }
}
