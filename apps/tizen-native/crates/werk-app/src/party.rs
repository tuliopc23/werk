//! The socket to a watch party's relay, reopened until the party lets it go.
//! What it hears is posted to the UI thread, which holds the party itself.
//! The web app's `lib/party/relay.ts`.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const RETRY_S: [u64; 5] = [1, 2, 5, 10, 20];
/// A few pings settle the clock; after that it drifts slowly.
const FIRST_PINGS_S: [u64; 3] = [0, 1, 2];
const PING: Duration = Duration::from_secs(60);
/// A connection this quiet is pinged, to learn whether it is still there.
const QUIET: Duration = Duration::from_secs(30);
/// No answer this long to a ping or a chat message means it is gone.
const ANSWER: Duration = Duration::from_secs(8);

/// Milliseconds on a clock that never jumps: what the relay's clock is read
/// against.
pub fn now_ms() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64() * 1000.0
}

/// What the socket did.
#[derive(Debug, Clone, PartialEq)]
pub enum Wire {
    /// Open: say who this is.
    Open,
    Heard(Value),
    Closed,
}

/// The sending end. Dropping it closes the socket once what was said is out.
#[derive(Debug)]
pub struct Link(mpsc::UnboundedSender<Value>);

impl Link {
    /// Lost while the connection is down.
    pub fn send(&self, message: Value) {
        let _ = self.0.send(message);
    }
}

fn address(base: &str) -> Option<String> {
    Some(format!("ws{}/party/v1", base.strip_prefix("http")?))
}

pub fn connect(
    runtime: &tokio::runtime::Handle,
    base: &str,
    heard: impl Fn(Wire) + Send + Sync + 'static,
) -> Link {
    let (send, said) = mpsc::unbounded_channel();
    let address = address(base);
    runtime.spawn(async move {
        let Some(address) = address else {
            heard(Wire::Closed);
            return;
        };
        keep(&address, said, &heard).await;
    });
    Link(send)
}

async fn keep(address: &str, mut said: mpsc::UnboundedReceiver<Value>, heard: &impl Fn(Wire)) {
    let mut failures = 0;
    loop {
        let connected = tokio::select! {
            res = tokio_tungstenite::connect_async(address) => res.ok(),
            message = said.recv() => {
                if message.is_none() {
                    return;
                }
                continue;
            }
        };
        if let Some((socket, _)) = connected {
            failures = 0;
            // Nothing said before now is wanted: the hello says it afresh.
            while said.try_recv().is_ok() {}
            if serve(socket, &mut said, heard).await {
                return;
            }
        }
        heard(Wire::Closed);
        let wait = tokio::time::sleep(Duration::from_secs(
            RETRY_S[failures.min(RETRY_S.len() - 1)],
        ));
        failures += 1;
        tokio::pin!(wait);
        loop {
            tokio::select! {
                () = &mut wait => break,
                message = said.recv() => if message.is_none() {
                    return;
                },
            }
        }
    }
}

/// Runs one connection; true once the party has let go of it.
async fn serve<S>(
    socket: S,
    said: &mut mpsc::UnboundedReceiver<Value>,
    heard: &impl Fn(Wire),
) -> bool
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + SinkExt<Message>
        + Unpin,
{
    let (mut out, mut incoming) = socket.split();
    heard(Wire::Open);
    let opened = tokio::time::Instant::now();
    let mut pings: Vec<_> = FIRST_PINGS_S
        .iter()
        .map(|s| opened + Duration::from_secs(*s))
        .collect();
    let (mut last_heard, mut last_ping) = (opened, opened);
    let mut answer_by = None;
    let mut rtt = None;
    let mut check = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            _ = check.tick() => {
                let now = tokio::time::Instant::now();
                if answer_by.is_some_and(|by| now > by) {
                    return false;
                }
                let early = pings.first().is_some_and(|at| now >= *at);
                if early {
                    pings.remove(0);
                }
                if early || now - last_ping >= PING || now - last_heard >= QUIET {
                    last_ping = now;
                    last_heard = now;
                    let mut ping = json!({"t": "ping", "t0": now_ms()});
                    if let Some(rtt) = rtt {
                        ping["rtt"] = json!(rtt);
                    }
                    if out.send(Message::text(ping.to_string())).await.is_err() {
                        return false;
                    }
                    answer_by.get_or_insert(now + ANSWER);
                }
            }
            message = said.recv() => {
                let Some(message) = message else {
                    let _ = out.close().await;
                    return true;
                };
                if message["t"] == "chat" {
                    answer_by.get_or_insert(tokio::time::Instant::now() + ANSWER);
                }
                if out.send(Message::text(message.to_string())).await.is_err() {
                    return false;
                }
            }
            next = incoming.next() => {
                let Some(Ok(message)) = next else { return false };
                last_heard = tokio::time::Instant::now();
                answer_by = None;
                let Some(value) = message
                    .to_text()
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(t).ok())
                else {
                    continue;
                };
                if value["t"] == "pong" {
                    rtt = value["t0"].as_f64().map(|t0| now_ms() - t0);
                }
                heard(Wire::Heard(value));
            }
        }
    }
}

/// One question on a socket of its own: the relay's first answer.
pub async fn ask(base: &str, message: Value) -> Option<Value> {
    let question = async {
        let (mut socket, _) = tokio_tungstenite::connect_async(&address(base)?)
            .await
            .ok()?;
        socket.send(Message::text(message.to_string())).await.ok()?;
        let answer = socket.next().await?.ok()?;
        serde_json::from_str(answer.to_text().ok()?).ok()
    };
    tokio::time::timeout(ANSWER, question).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_socket_greets_pings_and_closes_when_let_go() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let (seen, mut got) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                    continue;
                };
                while let Some(Ok(message)) = socket.next().await {
                    let Ok(text) = message.to_text() else { break };
                    let Ok(value) = serde_json::from_str::<Value>(text) else {
                        break;
                    };
                    let pong = json!({"t": "pong", "t0": value["t0"], "t1": 1, "t2": 1});
                    let _ = seen.send(value);
                    let _ = socket.send(Message::text(pong.to_string())).await;
                }
            }
        });
        assert_eq!(
            ask(&base, json!({"t": "peek"}))
                .await
                .map(|v| v["t"].clone()),
            Some(json!("pong"))
        );
        assert_eq!(
            got.recv().await.map(|v| v["t"].clone()),
            Some(json!("peek"))
        );
        let (wire, mut heard) = mpsc::unbounded_channel();
        let link = connect(&tokio::runtime::Handle::current(), &base, move |w| {
            let _ = wire.send(w);
        });
        assert_eq!(heard.recv().await, Some(Wire::Open));
        link.send(json!({"t": "leave"}));
        let mut kinds = Vec::new();
        drop(link);
        while let Some(value) = got.recv().await {
            kinds.push(value["t"].as_str().unwrap_or_default().to_owned());
            if kinds.iter().any(|k| k == "leave") {
                break;
            }
        }
        assert!(kinds.contains(&"leave".to_owned()), "{kinds:?}");
    }
}
