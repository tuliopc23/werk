//! The server's socket: what makes this TV something a phone can control.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use werk_core::jellyfin::Client;

use crate::load::{Msg, Post};

const RETRY_S: [u64; 4] = [2, 5, 15, 60];

fn address(client: &Client) -> Option<String> {
    let token = client.token.as_deref()?;
    let base = client.base.strip_prefix("http")?;
    Some(format!(
        "ws{base}/socket?ApiKey={token}&deviceId={}",
        client.device_id()
    ))
}

/// Keeps the socket open for as long as the task lives.
pub(crate) async fn listen(client: Client, post: Post) {
    let Some(address) = address(&client) else {
        return;
    };
    let mut failures = 0;
    loop {
        if let Ok((socket, _)) = tokio_tungstenite::connect_async(&address).await {
            failures = 0;
            serve(socket, &client, &post).await;
        }
        let wait = RETRY_S[failures.min(RETRY_S.len() - 1)];
        failures += 1;
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

async fn serve<S>(socket: S, client: &Client, post: &Post)
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + SinkExt<Message>
        + Unpin,
{
    let (mut out, mut incoming) = socket.split();
    // Servers keep what a device can do only while its socket is open.
    let capabilities = json!({
        "PlayableMediaTypes": ["Video"],
        "SupportedCommands": ["DisplayContent"],
        "SupportsMediaControl": true,
    });
    // A slow answer to this mustn't hold up what the socket brings.
    let server = client.clone();
    tokio::spawn(async move {
        let _ = server
            .post::<Value>("/Sessions/Capabilities/Full", &capabilities)
            .await;
    });
    // Quiet for longer than the server asks, and it closes the socket.
    let mut beat = tokio::time::interval(Duration::from_secs(30));
    loop {
        tokio::select! {
            _ = beat.tick() => {
                let alive = Message::text(json!({"MessageType": "KeepAlive"}).to_string());
                if out.send(alive).await.is_err() {
                    return;
                }
            }
            next = incoming.next() => {
                let Some(Ok(message)) = next else { return };
                let Some(value) = message
                    .to_text()
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(t).ok())
                else {
                    continue;
                };
                if let Some(command) = werk_core::remote::parse(&value) {
                    post(Msg::Remote(command));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use werk_core::jellyfin::Device;
    use werk_core::remote::{Remote, Transport};

    use super::*;

    #[tokio::test]
    async fn a_command_on_the_socket_reaches_the_app() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        tokio::spawn(async move {
            // The socket first; what is posted afterwards is left unanswered.
            let (stream, _) = listener.accept().await.expect("accept");
            let mut socket = tokio_tungstenite::accept_async(stream)
                .await
                .expect("handshake");
            let pause = json!({"MessageType": "Playstate", "Data": {"Command": "Pause"}});
            let _ = socket.send(Message::text("not json")).await;
            let _ = socket.send(Message::text(pause.to_string())).await;
            tokio::time::sleep(Duration::from_secs(30)).await;
            drop(listener);
        });
        let device = Device {
            name: "t".into(),
            id: "d".into(),
            version: "0".into(),
        };
        let http = werk_core::build_http_client("test").expect("client");
        let client = Client::new(http, base.clone(), device).signed_in("tok", "u");
        assert_eq!(
            address(&client),
            Some(format!(
                "ws{}/socket?ApiKey=tok&deviceId=d",
                &base["http".len()..]
            ))
        );
        let (send, mut got) = tokio::sync::mpsc::unbounded_channel();
        let post: Post = Arc::new(move |msg| {
            let _ = send.send(msg);
        });
        let task = tokio::spawn(listen(client, post));
        let msg = tokio::time::timeout(Duration::from_secs(5), got.recv())
            .await
            .expect("in time");
        assert!(matches!(
            msg,
            Some(Msg::Remote(Remote::Transport(Transport::Pause)))
        ));
        task.abort();
    }
}
