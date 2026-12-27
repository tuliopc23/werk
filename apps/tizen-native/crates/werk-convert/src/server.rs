//! The local server the TV's player reads the converted stream from.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::remux::{Generator, Remux};
use crate::source::{NET, Net};

/// Readers of the source open at once. The player asks for one segment at a
/// time, two around a seek.
const GENERATORS: usize = 2;
const MAX_CONNS: usize = 8;
const CONN_STACK: usize = 512 * 1024;
const PATIENCE: Duration = Duration::from_secs(20);

/// What to hand the TV's player.
#[derive(Debug)]
pub struct Stream {
    pub url: String,
    pub duration_ms: i64,
    /// One continuous stream: it cannot be sought, only asked for again with
    /// `Converter::from`.
    pub continuous: bool,
    /// What is converted into what, for the log.
    pub summary: String,
}

struct Slot {
    generator: Option<Arc<Generator>>,
    busy: bool,
    segment: i32,
    stop: Arc<AtomicI32>,
    socket: Option<TcpStream>,
    taken: Instant,
}

struct Session {
    token: String,
    remux: Arc<Remux>,
    ended: AtomicBool,
    slots: Mutex<Vec<Slot>>,
    freed: Condvar,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    /// A generator for `segment`: an idle one that continues there, else any
    /// idle or new one, else the one busy longest is stopped.
    fn take(
        &self,
        segment: i32,
        socket: Option<TcpStream>,
    ) -> Result<(usize, Arc<Generator>, Arc<AtomicI32>), String> {
        let mut slots = lock(&self.slots);
        let mut interrupted = false;
        loop {
            if self.ended.load(Ordering::Acquire) {
                return Err("stopped".into());
            }
            let idle = |slot: &Slot| !slot.busy;
            let continues = slots
                .iter()
                .position(|s| idle(s) && s.generator.as_ref().is_some_and(|g| g.next() == segment));
            // The one before it is being made: waiting costs less than
            // reading the same stretch twice.
            let coming = slots.iter().any(|s| s.busy && s.segment == segment - 1);
            let free = continues.or_else(|| {
                if coming {
                    None
                } else {
                    slots
                        .iter()
                        .position(|s| idle(s) && s.generator.is_some())
                        .or_else(|| slots.iter().position(idle))
                }
            });
            if let Some(index) = free
                && let Some(slot) = slots.get_mut(index)
            {
                let existing = slot.generator.clone();
                let stop = Arc::new(AtomicI32::new(0));
                slot.busy = true;
                slot.segment = segment;
                slot.stop = Arc::clone(&stop);
                slot.socket = socket;
                slot.taken = Instant::now();
                // Drop the mutex before Generator::new() performs network I/O.
                drop(slots);
                let generator = match existing {
                    Some(generator) => generator,
                    None => match Generator::new(&self.remux) {
                        Ok(generator) => {
                            let generator = Arc::new(generator);
                            let mut slots = lock(&self.slots);
                            if let Some(slot) = slots.get_mut(index) {
                                slot.generator = Some(Arc::clone(&generator));
                            }
                            generator
                        }
                        Err(err) => {
                            self.give_back(index);
                            return Err(err);
                        }
                    },
                };
                if self.ended.load(Ordering::Acquire) {
                    self.give_back(index);
                    return Err("stopped".into());
                }
                return Ok((index, generator, stop));
            }
            if !coming
                && !std::mem::replace(&mut interrupted, true)
                && let Some(oldest) = slots.iter_mut().min_by_key(|s| s.taken)
            {
                oldest.stop.store(1, Ordering::SeqCst);
                if let Some(generator) = &oldest.generator {
                    generator.interrupt();
                }
                if let Some(sock) = oldest.socket.take() {
                    let _ = sock.shutdown(Shutdown::Both);
                }
            }
            let (next, waited) = self
                .freed
                .wait_timeout(slots, PATIENCE)
                .unwrap_or_else(PoisonError::into_inner);
            slots = next;
            if self.ended.load(Ordering::Acquire) {
                return Err("stopped".into());
            }
            if waited.timed_out() {
                return Err("no free converter".into());
            }
        }
    }

    fn give_back(&self, index: usize) {
        if let Some(slot) = lock(&self.slots).get_mut(index) {
            slot.busy = false;
            slot.segment = -1;
            slot.socket = None;
        }
        self.freed.notify_all();
    }

    fn end(&self) {
        self.ended.store(true, Ordering::Release);
        self.remux.cancel();
        for slot in lock(&self.slots).iter_mut() {
            slot.stop.store(1, Ordering::SeqCst);
            if let Some(generator) = &slot.generator {
                generator.interrupt();
            }
            if let Some(sock) = slot.socket.take() {
                let _ = sock.shutdown(Shutdown::Both);
            }
        }
        self.freed.notify_all();
    }

    /// The master playlist only tells the player the frame rate, size and
    /// range before the first segment. No codecs: a wrong name is worse.
    fn master(&self) -> Result<String, String> {
        let info = self.remux.info()?;
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let bandwidth = if info.size_bytes > 0 && info.duration_s > 1.0 {
            (info.size_bytes as f64 * 8.0 / info.duration_s) as i64
        } else {
            20_000_000
        }
        .max(1_000_000);
        let mut stream = format!("#EXT-X-STREAM-INF:BANDWIDTH={bandwidth}");
        if info.width > 0 && info.height > 0 {
            stream += &format!(",RESOLUTION={}x{}", info.width, info.height);
        }
        if info.fps > 0.0 {
            stream += &format!(",FRAME-RATE={:.3}", info.fps);
        }
        if let Some(range) = info.range() {
            stream += &format!(",VIDEO-RANGE={range}");
        }
        Ok(format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-INDEPENDENT-SEGMENTS\n{stream}\nv.m3u8\n"
        ))
    }

    fn playlist(&self) -> Result<String, String> {
        let info = self.remux.info()?;
        let mut list = format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{:.0}\n#EXT-X-MEDIA-SEQUENCE:0\n\
             #EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-INDEPENDENT-SEGMENTS\n",
            info.max_segment_s.ceil().max(1.0)
        );
        for segment in 0..info.n_segments {
            let seconds = self.remux.segment_duration(segment);
            list += &format!("#EXTINF:{seconds:.3},\nseg{segment}.ts\n");
        }
        list += "#EXT-X-ENDLIST\n";
        Ok(list)
    }
}

/// HTTP's chunked transfer, as a segment's length is not known beforehand.
struct Chunked<'a> {
    socket: &'a mut TcpStream,
    head: Option<&'static str>,
}

impl Chunked<'_> {
    fn open(&mut self) -> std::io::Result<()> {
        if let Some(head) = self.head.take() {
            self.socket.write_all(head.as_bytes())?;
        }
        Ok(())
    }

    fn finish(mut self) -> std::io::Result<()> {
        self.open()?;
        self.socket.write_all(b"0\r\n\r\n")
    }
}

impl Write for Chunked<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        self.open()?;
        write!(self.socket, "{:x}\r\n", data.len())?;
        self.socket.write_all(data)?;
        self.socket.write_all(b"\r\n")?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.socket.flush()
    }
}

const STREAM_HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\n\
     Transfer-Encoding: chunked\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";

fn reply(socket: &mut TcpStream, status: &str, kind: &str, body: &str, head: bool) {
    let length = body.len();
    let body = if head { "" } else { body };
    let _ = write!(
        socket,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\
         Cache-Control: no-cache\r\nConnection: close\r\n\r\n{body}"
    );
}

/// Answers one request: `/<token>/m.m3u8`, `v.m3u8`, `seg<n>.ts` or `prog.ts?t=`.
fn serve(mut socket: TcpStream, current: &Mutex<Option<Arc<Session>>>, log: fn(&str)) {
    let _ = socket.set_read_timeout(Some(PATIENCE));
    let _ = socket.set_write_timeout(Some(PATIENCE));
    let mut request = String::new();
    {
        const MAX_LINE_BYTES: u64 = 4096;
        const MAX_HEADER_LINES: usize = 64;
        let mut reader = BufReader::new(&socket);
        let Ok(n) = reader.by_ref().take(MAX_LINE_BYTES).read_line(&mut request) else {
            return;
        };
        if n == 0 || !request.ends_with('\n') {
            return reply(&mut socket, "400 Bad Request", "text/plain", "", false);
        }
        // The headers are read and not needed.
        let mut line = String::new();
        for _ in 0..MAX_HEADER_LINES {
            line.clear();
            let Ok(read) = reader.by_ref().take(MAX_LINE_BYTES).read_line(&mut line) else {
                return;
            };
            if read <= 2 {
                break;
            }
        }
    }
    let mut words = request.split_whitespace();
    let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let head = method == "HEAD";
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let mut parts = path.trim_start_matches('/').splitn(2, '/');
    let (token, file) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let session = lock(current).clone().filter(|s| s.token == token);
    let Some(session) = session else {
        return reply(&mut socket, "404 Not Found", "text/plain", "", head);
    };
    const PLAYLIST: &str = "application/vnd.apple.mpegurl";
    let segment = file
        .strip_prefix("seg")
        .and_then(|f| f.strip_suffix(".ts"))
        .and_then(|n| n.parse::<i32>().ok());
    let count = session.remux.info().map_or(0, |i| i.n_segments);
    let made = match (file, segment) {
        ("m.m3u8", _) => session.master().map(Some),
        ("v.m3u8", _) => session.playlist().map(Some),
        ("prog.ts", _) => Ok(None),
        (_, Some(n)) if (0..count).contains(&n) => Ok(None),
        _ => return reply(&mut socket, "404 Not Found", "text/plain", "", head),
    };
    match made {
        Ok(Some(list)) => return reply(&mut socket, "200 OK", PLAYLIST, &list, head),
        Err(e) => {
            return reply(
                &mut socket,
                "500 Internal Server Error",
                "text/plain",
                &e,
                head,
            );
        }
        Ok(None) => {}
    }
    if head {
        return reply(&mut socket, "200 OK", "video/mp2t", "", true);
    }
    let start = query
        .strip_prefix("t=")
        .and_then(|t| t.parse::<f64>().ok())
        .unwrap_or(0.0);
    let segment = segment.unwrap_or(-1);
    // A continuous stream takes no number; -2 matches no generator's next.
    let (index, generator, stop) = match session.take(
        if segment < 0 { -2 } else { segment },
        socket.try_clone().ok(),
    ) {
        Ok(taken) => taken,
        Err(e) => {
            log(&format!("convert: {file}: {e}"));
            return reply(
                &mut socket,
                "503 Service Unavailable",
                "text/plain",
                &e,
                false,
            );
        }
    };
    let mut out = Chunked {
        socket: &mut socket,
        head: Some(STREAM_HEAD),
    };
    let ran = generator.run(segment, start, &mut out, &stop);
    session.give_back(index);
    match ran {
        Ok(()) => {
            let _ = out.finish();
        }
        Err(e) => {
            if e != "stopped" {
                log(&format!("convert: {file}: {e}"));
            }
            if out.head.is_some() {
                reply(
                    &mut socket,
                    "500 Internal Server Error",
                    "text/plain",
                    &e,
                    false,
                );
            }
        }
    }
}

/// The server, and the one conversion it holds at a time.
pub struct Converter {
    port: u16,
    current: Arc<Mutex<Option<Arc<Session>>>>,
    sessions: Mutex<u32>,
    /// Raised to stop the probe under way.
    probing: Mutex<Option<Arc<AtomicI32>>>,
    /// Raised when `Converter` is dropped so the accept thread exits cleanly.
    shutdown: Arc<AtomicBool>,
}

impl Drop for Converter {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        self.close();
        // Wake the blocking `listener.incoming()` accept call on localhost.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

impl Converter {
    /// Listens on this device only. Reads run on `runtime`.
    pub fn start(
        runtime: tokio::runtime::Handle,
        client: reqwest::Client,
        log: fn(&str),
    ) -> std::io::Result<Self> {
        NET.get_or_init(|| Net { runtime, client });
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let current: Arc<Mutex<Option<Arc<Session>>>> = Arc::default();
        let active = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let shared = Arc::clone(&current);
        let thread_shutdown = Arc::clone(&shutdown);
        std::thread::Builder::new()
            .name("convert".into())
            .spawn(move || {
                for mut socket in listener.incoming().flatten() {
                    if thread_shutdown.load(Ordering::Acquire) {
                        break;
                    }
                    if active.fetch_add(1, Ordering::Relaxed) >= MAX_CONNS {
                        active.fetch_sub(1, Ordering::Relaxed);
                        reply(
                            &mut socket,
                            "503 Service Unavailable",
                            "text/plain",
                            "too many connections",
                            false,
                        );
                        continue;
                    }
                    let current = Arc::clone(&shared);
                    let conn_active = Arc::clone(&active);
                    let spawned =
                        std::thread::Builder::new()
                            .stack_size(CONN_STACK)
                            .spawn(move || {
                                serve(socket, &current, log);
                                conn_active.fetch_sub(1, Ordering::Relaxed);
                            });
                    if spawned.is_err() {
                        active.fetch_sub(1, Ordering::Relaxed);
                    }
                }
            })?;
        Ok(Self {
            port,
            current,
            sessions: Mutex::new(0),
            probing: Mutex::default(),
            shutdown,
        })
    }

    /// Reads the file and gets ready to convert it, ending the conversion
    /// before. `audio` counts the file's audio tracks from 0, or -1 for its
    /// first DTS or TrueHD one; `headers` are `Name: value` lines. This waits
    /// on the network, so call it off the UI thread.
    pub fn open(&self, url: &str, headers: &str, audio: i32) -> Result<Stream, String> {
        let number = self.close_and_count();
        let cancel: Arc<AtomicI32> = Arc::default();
        {
            let sessions = lock(&self.sessions);
            if *sessions != number {
                return Err("superseded".into());
            }
            *lock(&self.probing) = Some(Arc::clone(&cancel));
        }
        let remux = Arc::new(Remux::probe(url, headers, audio, cancel)?);
        let info = remux.info()?;
        // Guessing the address must be harder than counting.
        let nanos = std::time::UNIX_EPOCH
            .elapsed()
            .map_or(0, |d| d.subsec_nanos());
        let token = format!("{nanos:08x}{number:x}");
        let continuous = info.n_segments < 1 || info.index_complete == 0;
        let file = if continuous { "prog.ts" } else { "m.m3u8" };
        #[allow(clippy::cast_possible_truncation)]
        let stream = Stream {
            url: format!("http://127.0.0.1:{}/{token}/{file}", self.port),
            duration_ms: (info.duration_s * 1000.0) as i64,
            continuous,
            summary: info.summary(),
        };
        let slots = (0..GENERATORS)
            .map(|_| Slot {
                generator: None,
                busy: false,
                segment: -1,
                stop: Arc::default(),
                socket: None,
                taken: Instant::now(),
            })
            .collect();
        let session = Session {
            token,
            remux,
            ended: AtomicBool::new(false),
            slots: Mutex::new(slots),
            freed: Condvar::new(),
        };
        // Probing can take long: one asked for since, or a close, wins.
        let sessions = lock(&self.sessions);
        if *sessions != number {
            return Err("superseded".into());
        }
        *lock(&self.current) = Some(Arc::new(session));
        Ok(stream)
    }

    /// The address that plays a continuous stream from `ms`, and the time it
    /// really starts at: the keyframe before.
    pub fn from(&self, stream: &Stream, ms: i64) -> (String, i64) {
        let url = stream.url.split('?').next().unwrap_or(&stream.url);
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let starts = lock(&self.current).as_ref().map_or(ms, |s| {
            (s.remux.keyframe_before(ms as f64 / 1000.0) * 1000.0) as i64
        });
        #[allow(clippy::cast_precision_loss)]
        let seconds = ms as f64 / 1000.0;
        (format!("{url}?t={seconds:.3}"), starts)
    }

    /// Ends the conversion. Returns at once: stopping it can wait on a read,
    /// which the screen thread must not.
    pub fn close(&self) {
        self.close_and_count();
    }

    fn close_and_count(&self) -> u32 {
        let (number, ended) = {
            let mut sessions = lock(&self.sessions);
            *sessions += 1;
            if let Some(probe) = lock(&self.probing).take() {
                probe.store(1, Ordering::SeqCst);
            }
            (*sessions, lock(&self.current).take())
        };
        if let Some(session) = ended {
            let fallback = Arc::clone(&session);
            if std::thread::Builder::new()
                .name("convert-end".into())
                .stack_size(CONN_STACK)
                .spawn(move || session.end())
                .is_err()
            {
                let _ = std::thread::spawn(move || fallback.end());
            }
        }
        number
    }
}
