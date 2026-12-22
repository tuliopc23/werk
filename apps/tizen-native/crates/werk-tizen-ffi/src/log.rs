//! The app's log, kept in its data folder. An inspectable build also sends it
//! to whoever connects on port 8124, as a retail TV gives no other way in.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

static LOG: OnceLock<(PathBuf, Instant)> = OnceLock::new();

pub fn start(data_dir: &str, serve: bool) {
    let path = PathBuf::from(data_dir).join("native.log");
    let _ = std::fs::rename(&path, path.with_extension("last.log"));
    let _ = LOG.set((path, Instant::now()));
    std::panic::set_hook(Box::new(|panic| line(&format!("panic: {panic}"))));
    if serve {
        std::thread::spawn(serve_log);
    }
}

pub fn line(text: &str) {
    werk_app::logbook::note(text);
    let Some((path, started)) = LOG.get() else {
        return;
    };
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{:9.3} {text}", started.elapsed().as_secs_f64());
    }
}

fn serve_log() {
    let Ok(listener) = std::net::TcpListener::bind("0.0.0.0:8124") else {
        return;
    };
    for mut peer in listener.incoming().flatten() {
        let Some((path, _)) = LOG.get() else {
            continue;
        };
        for file in [path.with_extension("last.log"), path.clone()] {
            if let Ok(text) = std::fs::read(file) {
                let _ = peer.write_all(&text);
            }
        }
    }
}
