//! What the web app says and keeps, against what this app does. The two lists
//! beside this file are what is still missing: they may only shrink, and the
//! port is done when both are empty.
//!
//! `PARITY_WRITE=1 cargo test -p werk-core --test parity` rewrites them.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Web files a Samsung TV never shows.
const NOT_ON_TV: &[&str] = &[
    "src/app/downloads/",
    "src/features/downloads/",
    "src/lib/downloads/",
    "src/lib/discord.ts",
    "src/lib/hosts/shell/",
    "src/lib/hosts/jellyfin-android.ts",
    "src/lib/hosts/native-shell.ts",
    "src/app/settings/downloads.tsx",
    // Offered only where there is a keyboard or a touch screen.
    "src/app/settings/_components/shortcut-settings.tsx",
    "src/app/settings/_components/gesture-settings.tsx",
    "src/lib/input/actions.ts",
    "src/lib/input/keys.ts",
    "src/components/shell/window-controls.tsx",
    "src/features/player/picture-in-picture.tsx",
    "src/features/player/volume.tsx",
];

/// Settings only those screens, or a desktop or phone app, have.
const KEYS_NOT_ON_TV: &[&str] = &[
    "aiostreams-web-app-",
    "aiostreams-web-downloads",
    "aiostreams-web-controls-gesture-",
    "aiostreams-web-controls-shortcuts",
    "aiostreams-web-controls-volume-step",
    "aiostreams-web-controls-hold-rate",
    "aiostreams-web-interface-desktop-navigation",
    "aiostreams-web-interface-touch-navigation",
    "aiostreams-web-mini-corner",
    "aiostreams-web-p2p",
    "aiostreams-web-usenet",
    "aiostreams-web-engine-cache",
    "aiostreams-web-player-",
    "aiostreams-web-video-hardware-decoding",
    "aiostreams-web-video-upscaling",
    "aiostreams-web-video-super-resolution",
    "aiostreams-web-video-gpu-subtitles",
    "aiostreams-web-vpn",
    // The owner's rule: a setting that means nothing in a native build is
    // skipped. The web offers audio output only in the desktop and phone apps.
    "aiostreams-web-audio-",
    // Starting versions side by side needs the desktop app's own engine.
    "aiostreams-web-failover-",
    // A web page's style sheets have nothing to style here.
    // The web shows these only in the desktop and Android apps.
    "aiostreams-web-video-dolby-vision",
    "aiostreams-web-video-frame-rate",
    "aiostreams-web-video-hdr-output",
    "aiostreams-web-video-tunneling",
    // A TV has no file to pick a font from.
    "aiostreams-web-subtitle-font-file",
    // Trailers that start by themselves need a second decoder, which the
    // web also leaves off on these TVs (`features/trailers/preview.tsx`).
    "aiostreams-web-interface-trailer",
    "cssItems",
    "customCss",
    "serverCss",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn gather(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "i18n") {
                gather(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs" || e == "slint") {
            out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            out.push('\n');
        }
    }
}

fn native() -> String {
    let mut out = String::new();
    for entry in std::fs::read_dir(root().join("crates"))
        .expect("crates")
        .flatten()
    {
        gather(&entry.path().join("src"), &mut out);
        gather(&entry.path().join("ui"), &mut out);
    }
    out
}

/// The string literals of some source, without their quotes.
fn literals(source: &str) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut from = None;
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], from) {
            (b'\\', Some(_)) => at += 1,
            (b'"', Some(start)) => {
                out.push(&source[start..at]);
                from = None;
            }
            (b'"', None) => from = Some(at + 1),
            (b'\n', Some(_)) => from = None,
            _ => {}
        }
        at += 1;
    }
    out
}

/// The words of a message between its placeholders and tags.
fn pieces(message: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut skip = None;
    for c in message.chars() {
        match (skip, c) {
            (None, '{') => skip = Some('}'),
            (None, '<') => skip = Some('>'),
            (Some(end), _) if c == end => {
                skip = None;
                out.push(String::new());
            }
            (None, _) => out.last_mut().expect("one").push(c),
            _ => {}
        }
    }
    out
}

fn said(message: &str, literals: &[&str]) -> bool {
    let pieces = pieces(message);
    if pieces.len() == 1 {
        return literals.contains(&message);
    }
    if pieces.iter().all(|p| p.trim().len() < 2) {
        return true;
    }
    literals.iter().any(|literal| {
        let mut rest = *literal;
        pieces.iter().all(|piece| match rest.find(piece.as_str()) {
            Some(at) => {
                rest = &rest[at + piece.len()..];
                true
            }
            None => false,
        })
    })
}

fn unquoted(line: &str) -> String {
    let inner = line
        .trim()
        .strip_prefix('"')
        .and_then(|l| l.strip_suffix('"'))
        .unwrap_or_default();
    inner
        .replace("\\\"", "\"")
        .replace("\\n", "\n")
        .replace("\\\\", "\\")
}

/// The web's English messages that a TV can show.
fn messages() -> BTreeSet<String> {
    let po = root().join("../../packages/web/src/locales/en-GB.po");
    let po = std::fs::read_to_string(po).expect("the web catalog");
    let mut out = BTreeSet::new();
    for block in po.split("\n\n") {
        let shown = block
            .lines()
            .filter_map(|l| l.strip_prefix("#: "))
            .flat_map(str::split_whitespace)
            .any(|file| !NOT_ON_TV.iter().any(|hidden| file.starts_with(hidden)));
        if !shown {
            continue;
        }
        let mut lines = block.lines().skip_while(|l| !l.starts_with("msgid "));
        let Some(first) = lines.next() else { continue };
        let mut text = unquoted(&first["msgid ".len()..]);
        for line in lines.take_while(|l| l.starts_with('"')) {
            text.push_str(&unquoted(line));
        }
        if !text.is_empty() {
            out.insert(text.replace('\n', "\\n"));
        }
    }
    out
}

fn settings(source: &str) -> BTreeSet<String> {
    let file = std::fs::read_to_string(root().join("crates/werk-core/tests/web-keys.json"))
        .expect("web-keys.json");
    let file: serde_json::Value = serde_json::from_str(&file).expect("json");
    // A settings row naming a key only offers it; something has to read it.
    let read: String = source
        .lines()
        .filter(|l| !l.contains("Key(\""))
        .collect::<Vec<_>>()
        .join("\n");
    file["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .filter_map(|k| k["key"].as_str())
        .filter(|key| !KEYS_NOT_ON_TV.iter().any(|hidden| key.starts_with(hidden)))
        .filter(|key| !read.contains(&format!("\"{key}\"")))
        .map(str::to_owned)
        .collect()
}

fn compare(name: &str, missing: &BTreeSet<String>) {
    let path = root().join("crates/werk-core/tests").join(name);
    if std::env::var_os("PARITY_WRITE").is_some() {
        let text: String = missing.iter().map(|m| format!("{m}\n")).collect();
        std::fs::write(&path, text).expect("written");
    }
    let listed: BTreeSet<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    let lost: Vec<_> = missing.difference(&listed).collect();
    let done: Vec<_> = listed.difference(missing).collect();
    assert!(lost.is_empty(), "newly missing, {name}: {lost:#?}");
    assert!(done.is_empty(), "take these off {name}: {done:#?}");
}

#[test]
fn every_web_message_is_said() {
    let source = native();
    let literals = literals(&source);
    let missing = messages()
        .into_iter()
        .filter(|m| !said(m, &literals))
        .collect();
    compare("parity-missing-messages.txt", &missing);
}

#[test]
fn every_web_setting_is_read() {
    compare("parity-missing-settings.txt", &settings(&native()));
}
