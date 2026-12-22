//! Lines read out of a file the system's `ffmpeg` makes, over ranges.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::{Read, Write};
use std::net::TcpListener;

use werk_app::inside::{Inside, open};

fn origin(body: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}/f.mkv", listener.local_addr().expect("local"));
    std::thread::spawn(move || {
        for mut socket in listener.incoming().flatten() {
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && socket.read(&mut byte).unwrap_or(0) == 1 {
                request.push(byte[0]);
            }
            let text = String::from_utf8_lossy(&request).to_lowercase();
            let range = text.split("range: bytes=").nth(1).unwrap_or("0-");
            let mut ends = range.split(['-', '\r']).map(|n| n.parse::<usize>().ok());
            let from = ends.next().flatten().unwrap_or(0).min(body.len());
            let to = ends
                .next()
                .flatten()
                .map_or(body.len(), |t| (t + 1).min(body.len()));
            let part = &body[from..to.max(from)];
            let _ = write!(
                socket,
                "HTTP/1.1 206 Partial\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                part.len()
            );
            let _ = socket.write_all(part);
        }
    });
    url
}

#[tokio::test(flavor = "multi_thread")]
async fn a_text_track_is_read_line_by_line_from_the_index() {
    let dir = std::env::temp_dir().join(format!("werk-inside-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let srt = dir.join("a.srt");
    std::fs::write(
        &srt,
        "1\n00:00:02,000 --> 00:00:04,000\nfirst\n\n2\n00:01:30,000 --> 00:01:32,500\nlater\n",
    )
    .expect("srt");
    let film = dir.join("f.mkv");
    let ran = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x90:r=10:d=100",
            "-i",
        ])
        .arg(&srt)
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-c:s", "srt"])
        .arg(&film)
        .status()
        .expect("ffmpeg");
    assert!(ran.success());
    let url = origin(std::fs::read(&film).expect("film"));
    let _ = werk_core::build_http_client("test").expect("provider");
    let client = reqwest::Client::new();

    // The index alone says when each track's lines show.
    let spans = werk_app::inside::spans(client.clone(), url.clone(), Vec::new()).await;
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].len(), 2);
    assert_eq!(
        (spans[0][0].start_ms, spans[0][1].start_ms),
        (2000.0, 90_000.0)
    );

    assert!(
        open(client.clone(), url.clone(), Vec::new(), 1)
            .await
            .is_none(),
        "one track only"
    );
    let index = open(client, url, Vec::new(), 0).await.expect("index");
    let mut inside = Inside::new(index.clone());
    let wanted = inside.wanted(0);
    assert_eq!(wanted, [0], "only what is near");
    assert!(inside.wanted(0).is_empty(), "one batch at a time");
    inside.take(index.clone().read(wanted).await);
    assert_eq!(inside.showing(3000).words, "first");
    assert_eq!(inside.showing(5000).words, "");
    let wanted = inside.wanted(60_000);
    assert_eq!(wanted, [1]);
    inside.take(index.read(wanted).await);
    assert_eq!(inside.showing(91_000).words, "later");
    let _ = std::fs::remove_dir_all(&dir);
}
