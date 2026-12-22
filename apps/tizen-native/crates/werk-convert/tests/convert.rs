//! The converter against files the system's `ffmpeg` makes: what it serves
//! must decode without error and keep the video.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic, deprecated)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

use werk_convert::Converter;

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().expect(program);
    assert!(
        out.status.success(),
        "{program}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "{program}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Forty seconds of pictures with a keyframe a second, and `codec` sound.
fn film(dir: &Path, codec: &str, extra: &[&str]) -> PathBuf {
    let file = dir.join(format!("{codec}.mkv"));
    let path = file.to_str().expect("a path");
    let mut args = vec![
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=s=320x180:r=24:d=40",
        "-f",
        "lavfi",
        "-i",
        "sine=f=440:r=48000:d=40",
        "-c:v",
        "libx264",
        "-g",
        "24",
        "-bf",
        "2",
        "-c:a",
        codec,
        "-strict",
        "-2",
    ];
    args.extend(extra);
    args.push(path);
    run("ffmpeg", &args);
    file
}

/// Serves `body` with ranges, only to requests that carry the key.
fn origin(body: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}/film.mkv", listener.local_addr().expect("local"));
    std::thread::spawn(move || {
        for mut socket in listener.incoming().flatten() {
            let body = body.clone();
            std::thread::spawn(move || {
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") && socket.read(&mut byte).unwrap_or(0) == 1 {
                    request.push(byte[0]);
                }
                let text = String::from_utf8_lossy(&request).to_lowercase();
                if !text.contains("x-key: open") {
                    let _ = socket.write_all(b"HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n");
                    return;
                }
                let from: usize = text
                    .split("range: bytes=")
                    .nth(1)
                    .and_then(|r| r.split('-').next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                let rest = body.get(from..).unwrap_or(&[]);
                let _ = write!(
                    socket,
                    "HTTP/1.1 206 Partial\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n",
                    rest.len(),
                    body.len().saturating_sub(1),
                    body.len()
                );
                let _ = socket.write_all(rest);
            });
        }
    });
    url
}

fn get(url: &str) -> (String, Vec<u8>) {
    let rest = url.strip_prefix("http://").expect("local");
    let (host, path) = rest.split_once('/').expect("a path");
    let mut socket = TcpStream::connect(host).expect("connect");
    write!(socket, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").expect("send");
    let mut all = Vec::new();
    socket.read_to_end(&mut all).expect("read");
    let split = all.windows(4).position(|w| w == b"\r\n\r\n").expect("head") + 4;
    let head = String::from_utf8_lossy(&all[..split]).into_owned();
    let mut body = all.split_off(split);
    if head.contains("chunked") {
        let mut plain = Vec::new();
        let mut at = 0;
        loop {
            let end = at
                + body[at..]
                    .windows(2)
                    .position(|w| w == b"\r\n")
                    .expect("a size");
            let size = usize::from_str_radix(std::str::from_utf8(&body[at..end]).expect("hex"), 16)
                .expect("hex");
            if size == 0 {
                break;
            }
            plain.extend_from_slice(&body[end + 2..end + 2 + size]);
            at = end + 4 + size;
        }
        body = plain;
    }
    (head, body)
}

/// Frames, audio codec, channels and seconds of a finished stream, after it
/// decoded without a single error.
fn check(dir: &Path, name: &str, stream: &[u8]) -> (usize, String, f64) {
    let file = dir.join(name);
    std::fs::write(&file, stream).expect("write");
    let path = file.to_str().expect("a path");
    run(
        "ffmpeg",
        &["-v", "error", "-xerror", "-i", path, "-f", "null", "-"],
    );
    let video = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-select_streams",
            "v",
            "-count_packets",
            "-show_entries",
            "stream=nb_read_packets",
            "-of",
            "csv=p=0",
            path,
        ],
    );
    let audio = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=codec_name,channels",
            "-of",
            "csv=p=0",
            path,
        ],
    );
    let seconds = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            path,
        ],
    );
    (
        video.trim().trim_end_matches(',').parse().expect("frames"),
        audio.lines().next().unwrap_or("").trim().to_owned(),
        seconds.trim().parse().expect("seconds"),
    )
}

#[test]
fn dts_and_truehd_are_served_as_dolby_digital() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let dir = std::env::temp_dir().join(format!("werk-convert-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let client = reqwest::Client::new();
    let converter = Converter::start(runtime.handle().clone(), client, |line| eprintln!("{line}"))
        .expect("server");

    for (codec, layout) in [
        ("dca", "5.1(side)"),
        ("truehd", "5.1(side)"),
        ("dca", "stereo"),
    ] {
        let file = film(&dir, codec, &["-channel_layout", layout]);
        let url = origin(std::fs::read(&file).expect("film"));
        assert!(converter.open(&url, "", -1).is_err(), "no key, no file");
        let stream = converter.open(&url, "X-Key: open", -1).expect(codec);
        assert!(!stream.continuous, "a file with cues is served as HLS");
        assert!((39_000..41_000).contains(&stream.duration_ms));
        let base = stream.url.trim_end_matches("m.m3u8");
        let master = String::from_utf8(get(&stream.url).1).expect("text");
        assert!(master.contains("RESOLUTION=320x180"), "{master}");
        let list = String::from_utf8(get(&format!("{base}v.m3u8")).1).expect("text");
        let segments: Vec<&str> = list.lines().filter(|l| l.ends_with(".ts")).collect();
        assert!(segments.len() > 3, "{list}");

        // In order, as the player asks.
        let mut all = Vec::new();
        for segment in &segments {
            let (head, body) = get(&format!("{base}{segment}"));
            assert!(head.starts_with("HTTP/1.1 200"), "{head}");
            all.extend(body);
        }
        let (frames, audio, seconds) = check(&dir, "all.ts", &all);
        assert_eq!(frames, 960, "every picture");
        let channels = if layout == "stereo" { "ac3,2" } else { "ac3,6" };
        assert_eq!(audio, channels);
        assert!((39.5..40.5).contains(&seconds), "{seconds}");

        // A seek: a later segment on its own, then back to an earlier one.
        for segment in [segments[segments.len() - 2], segments[1]] {
            let (frames, audio, _) = check(&dir, "one.ts", &get(&format!("{base}{segment}")).1);
            assert!(frames >= 100, "{frames}");
            assert_eq!(audio, channels);
        }

        // The continuous stream, from the middle.
        let (url, starts) = converter.from(&stream, 30_500);
        assert_eq!(starts, 30_000);
        let url = url.replace("m.m3u8", "prog.ts");
        let (frames, _, _) = check(&dir, "prog.ts", &get(&url).1);
        assert_eq!(frames, 240);

        assert_eq!(
            get(&format!("{base}seg999.ts")).0.split(' ').nth(1),
            Some("404")
        );
        converter.close();
        assert_eq!(get(&stream.url).0.split(' ').nth(1), Some("404"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
