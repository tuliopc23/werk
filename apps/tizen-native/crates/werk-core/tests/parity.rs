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
    // The on-device torrent and usenet engine (`StreamingCard` returns nothing
    // without `host.streams`, which the TV has not).
    "src/app/settings/streaming.tsx",
    "src/lib/streams/",
];

/// Settings only those screens, or a desktop or phone app, have.
const KEYS_NOT_ON_TV: &[&str] = &[
    // The app's own panels are glass already, styled by the surface setting.
    "aiostreams-web-theme-art-glass",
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

/// Single messages the web hides on a TV, in a file it otherwise shows. Each
/// is listed beside this file under the condition that hides it.
fn hidden() -> BTreeSet<String> {
    let file = root().join("crates/werk-core/tests/parity-not-on-tv.txt");
    std::fs::read_to_string(file)
        .expect("parity-not-on-tv.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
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
    let shown = messages();
    let hidden = hidden();
    let stale: Vec<_> = hidden.difference(&shown).collect();
    assert!(stale.is_empty(), "not in the web any more: {stale:#?}");
    let missing = shown
        .difference(&hidden)
        .filter(|m| !said(m, &literals))
        .cloned()
        .collect();
    compare("parity-missing-messages.txt", &missing);
}

#[test]
fn every_web_setting_is_read() {
    compare("parity-missing-settings.txt", &settings(&native()));
}

/// Calls a TV has no use for.
const API_NOT_ON_TV: &[&str] = &[
    // The web code's import path for its invite module, not a call.
    "/party/invite",
    // Saving a file, which a TV has nowhere to put.
    "/AIOStreams/History/Export",
    "/Items/{}/Download",
    // Picks a file out of a torrent for an engine a TV doesn't have
    // (`lib/playback/start.ts`, `currentHost().streams`).
    "/Items/{}/ChooseFile",
    // Only the start of the paths under it (`lib/sports/data.ts`).
    "/Werk/Sports/Competitions/{}",
];

/// What the server answers to: paths under these.
const ROOTS: &[&str] = &[
    "AIOStreams",
    "Werk",
    "Items",
    "Users",
    "UserItems",
    "Shows",
    "Videos",
    "Sessions",
    "Playlists",
    "LiveTv",
    "System",
    "Playback",
    "QuickConnect",
    "MediaSegments",
    "UserViews",
    "UserPlayedItems",
    "UserFavoriteItems",
    "DisplayPreferences",
    "Search",
    "Genres",
    "Persons",
    "SyncPlay",
    "party",
];

/// `text` with each `${…}` or `{…}` as `{}`, up to any query.
fn template(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '?' if depth == 0 => break,
            '{' => {
                if depth == 0 {
                    if out.ends_with('$') {
                        out.pop();
                    }
                    out.push_str("{}");
                }
                depth += 1;
            }
            '}' => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// The server paths quoted anywhere in `source`.
fn paths(source: &str, quotes: &[char]) -> BTreeSet<String> {
    source
        .lines()
        .flat_map(|line| line.split(|c| quotes.contains(&c)))
        .filter_map(|piece| {
            // A native path can follow the server's address in one literal.
            let at = piece.find('/')?;
            let path = &piece[at..];
            let root = path[1..].split(['/', '?']).next()?;
            ROOTS
                .contains(&root)
                .then(|| template(path).trim_end_matches('/').to_owned())
        })
        .collect()
}

fn web_source(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = path.to_string_lossy().replace('\\', "/");
        if NOT_ON_TV
            .iter()
            .any(|hidden| name.contains(hidden.trim_end_matches('/')))
        {
            continue;
        }
        if path.is_dir() {
            web_source(&path, out);
        } else if (name.ends_with(".ts") || name.ends_with(".tsx")) && !name.contains(".test.") {
            out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            out.push('\n');
        }
    }
}

/// The names the server gives its extensions.
fn features() -> Vec<String> {
    let file = root().join("../../packages/server/src/routes/jellyfin/system.ts");
    let source = std::fs::read_to_string(file).expect("system.ts");
    let block = source
        .split("const FEATURES = {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("FEATURES");
    block
        .lines()
        .filter_map(|l| l.trim().split_once(": "))
        .filter(|(name, _)| name.chars().all(char::is_alphanumeric))
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[test]
fn every_server_call_and_extension_of_the_web_is_used() {
    let mut web = String::new();
    web_source(&root().join("../../packages/web/src"), &mut web);
    let source = native();
    let made = paths(&source, &['"']);
    let mut missing: BTreeSet<String> = paths(&web, &['\'', '"', '`'])
        .into_iter()
        .filter(|p| p.len() > 1 && !API_NOT_ON_TV.contains(&p.as_str()))
        .filter(|p| !made.iter().any(|m| m == p || m.ends_with(p.as_str())))
        .collect();
    missing.extend(
        features()
            .into_iter()
            .filter(|f| !source.contains(&format!("\"{f}\"")))
            .map(|f| format!("feature {f}")),
    );
    compare("parity-missing-api.txt", &missing);
}

/// Every call the web app makes, with its options and what it reads, is in the
/// native app or accounted for in `api/not-on-tv.json`.
#[test]
fn the_api_map_has_no_gaps() {
    let map = include_str!("../../../api/gaps.json");
    let map: serde_json::Value = serde_json::from_str(map).unwrap_or_default();
    let calls = map["operations"].as_array().map_or(&[][..], Vec::as_slice);
    assert!(!calls.is_empty(), "api/gaps.json could not be read");
    let open: Vec<String> = calls
        .iter()
        .filter(|call| {
            let native = &call["native"];
            native["called"] != true
                || ["queryMissing", "bodyMissing", "fieldsMissing"]
                    .iter()
                    .any(|kind| native[kind].as_array().is_none_or(|a| !a.is_empty()))
        })
        .map(|call| format!("{} {}", call["method"], call["path"]))
        .collect();
    assert!(open.is_empty(), "gaps against the web app: {open:#?}");
}
