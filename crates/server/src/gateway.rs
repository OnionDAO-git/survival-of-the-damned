//! Route the initial WebSocket request without terminating game connections.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
    sync::mpsc,
    time::{Instant, sleep, timeout},
};
use tokio_tungstenite::{
    accept_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

use crate::control::{Event, Tickets};

const DEADLINE: Duration = Duration::from_secs(5);
const HEADER_LIMIT: usize = 16 * 1024;

pub(crate) fn start(rt: &Runtime, bind: SocketAddr, public_port: u16) -> io::Result<()> {
    let socket = std::net::TcpListener::bind(bind)?;
    socket.set_nonblocking(true)?;
    let _guard = rt.enter();
    let listener = TcpListener::from_std(socket)?;
    let tickets = Tickets::default();
    let tx = crate::control::start(tickets.clone());
    rt.spawn(async move {
        loop {
            match listener.accept().await {
                Ok((client, _)) => {
                    tokio::spawn(route(client, public_port, tickets.clone(), tx.clone()));
                }
                Err(_) => sleep(Duration::from_millis(100)).await,
            }
        }
    });
    Ok(())
}

// Leave the handshake (and any coalesced frames) in the socket for its owner.
async fn request_path(client: &TcpStream) -> Option<String> {
    let mut buf = vec![0; HEADER_LIMIT];
    let mut scanned = 0usize;
    loop {
        let n = client.peek(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        if buf[scanned.saturating_sub(3).min(n)..n]
            .windows(4)
            .any(|w| w == b"\r\n\r\n")
        {
            let end = buf[..n].windows(2).position(|w| w == b"\r\n")?;
            let target = std::str::from_utf8(&buf[..end])
                .ok()?
                .strip_prefix("GET ")?
                .strip_suffix(" HTTP/1.1")?;
            if !target.bytes().all(|b| b.is_ascii_graphic()) {
                return None;
            }
            return Some(target.split('?').next()?.to_owned());
        }
        if n == HEADER_LIMIT {
            return None;
        }
        scanned = n;
        // A partial peek keeps the descriptor readable; don't spin on it.
        sleep(Duration::from_millis(5)).await;
    }
}

async fn route(mut client: TcpStream, public_port: u16, tickets: Tickets, tx: mpsc::Sender<Event>) {
    let Ok(Some(path)) = timeout(DEADLINE, request_path(&client)).await else {
        return;
    };
    let (port, rewrite) = match path.as_str() {
        "/" | "/ws" => (public_port, false),
        "/ws/rooms" => return rooms(client, tx).await,
        _ => {
            let Some(token) = path.strip_prefix("/ws/play/") else {
                return;
            };
            if token.is_empty() || token.contains('/') {
                return;
            }
            let Some(port) = tickets.read().ok().and_then(|map| map.get(token).copied()) else {
                return;
            };
            (port, true)
        }
    };
    let Ok(Ok(mut backend)) = timeout(DEADLINE, async {
        let mut backend = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        if rewrite {
            // Consume only "GET /ws/play/<token>". The original query, headers
            // and all subsequent bytes flow unmodified through the tunnel.
            let mut prefix = vec![0; b"GET ".len() + path.len()];
            client.read_exact(&mut prefix).await?;
            backend.write_all(b"GET /ws").await?;
        }
        Ok::<_, io::Error>(backend)
    })
    .await
    else {
        return;
    };
    let _ = copy_bidirectional(&mut client, &mut backend).await;
}

async fn rooms(client: TcpStream, tx: mpsc::Sender<Event>) {
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    let config = WebSocketConfig::default()
        .max_message_size(Some(4096))
        .max_frame_size(Some(4096));
    let handshake = accept_async_with_config(client, Some(config));
    let Ok(Ok(mut ws)) = timeout(DEADLINE, handshake).await else {
        return;
    };

    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let (outbound, mut rx) = mpsc::channel(32);
    if tx.try_send(Event::Connect(id, outbound)).is_err() {
        return;
    }
    let mut window = Instant::now();
    let mut received = 0;
    loop {
        tokio::select! {
            incoming = ws.next() => {
                if window.elapsed() >= Duration::from_secs(1) {
                    window = Instant::now();
                    received = 0;
                }
                received += 1;
                if received > 20 {
                    break;
                }
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if tx.try_send(Event::Message(id, text.to_string())).is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(_))) => {
                        // Tungstenite queues the corresponding pong on read.
                        if !matches!(timeout(DEADLINE, ws.flush()).await, Ok(Ok(()))) {
                            break;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_))) => {
                        let _ = timeout(DEADLINE, ws.flush()).await;
                        break;
                    }
                    _ => break,
                }
            }
            outgoing = rx.recv() => {
                let Some(json) = outgoing else { break };
                if !matches!(timeout(DEADLINE, ws.send(Message::text(json))).await, Ok(Ok(()))) {
                    break;
                }
            }
        }
    }
    drop(ws);
    drop(rx);
    // Preserve cleanup even if a full actor queue caused the disconnect.
    let _ = tx.send(Event::Disconnect(id)).await;
}
