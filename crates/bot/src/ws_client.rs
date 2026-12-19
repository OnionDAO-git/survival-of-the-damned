//! Native WebSocket client socket implementing renet2_netcode's `ClientSocket` trait.
//!
//! renet2_netcode ships a WS client only for wasm32; this mirrors that implementation
//! (same wire protocol: connect token in the `creq` URL query param, then binary frames)
//! using tokio-tungstenite so native bots can talk to the same WS server.

use std::{
    io::ErrorKind,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy_replicon_renet2::netcode::{ClientSocket, NetcodeTransportError};
use futures::{SinkExt, StreamExt};
use tokio::sync::mpsc;

pub struct NativeWsClientSocket {
    server_address: SocketAddr,
    encrypted_netcode: bool,
    connect_req_sender: mpsc::UnboundedSender<Vec<u8>>,
    incoming_receiver: crossbeam::channel::Receiver<Vec<u8>>,
    outgoing_sender: mpsc::UnboundedSender<Vec<u8>>,
    closed: Arc<AtomicBool>,
    sent_connection_request: bool,
    is_disconnected: bool,
}

impl std::fmt::Debug for NativeWsClientSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NativeWsClientSocket({})", self.server_address)
    }
}

fn percent_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 3);
    for b in data {
        out.push_str(&format!("%{:02X}", b));
    }
    out
}

/// Resolve the server address for a ws(s):// URL, doing DNS when the host isn't an IP literal.
/// Used for both the netcode connect token and the client socket so they always agree.
pub fn resolve_server_addr(server_url: &str) -> std::io::Result<SocketAddr> {
    use std::net::ToSocketAddrs;
    let without_scheme = server_url.split_once("://").map(|(_, r)| r).unwrap_or(server_url);
    let hostport = without_scheme.split(['/', '?', '#']).next().unwrap_or(without_scheme);
    let default_port = if server_url.starts_with("wss://") { 443 } else { 80 };
    let with_port = if hostport.contains(':') { hostport.to_owned() } else { format!("{hostport}:{default_port}") };
    with_port
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| std::io::Error::other(format!("could not resolve {hostport}")))
}

impl NativeWsClientSocket {
    /// `server_url` like `ws://127.0.0.1:5001`. `handle` is a tokio runtime handle that outlives the socket.
    pub fn new(server_url: &str, handle: tokio::runtime::Handle) -> Result<Self, anyhow::Error> {
        let has_tls = server_url.starts_with("wss://");
        if !has_tls && !server_url.starts_with("ws://") {
            return Err(std::io::Error::other("url must start with ws:// or wss://").into());
        }
        let server_address = resolve_server_addr(server_url)?;
        // A local worker bypasses the TLS proxy but must use the same netcode
        // packet mode as the server's public wss clients.
        let encrypted_netcode = has_tls
            || (server_address.ip().is_loopback() && std::env::var("SOTD_BOT_TLS_PROXY").as_deref() == Ok("1"));

        let (connect_req_sender, mut connect_req_receiver) = mpsc::unbounded_channel::<Vec<u8>>();
        let (incoming_sender, incoming_receiver) = crossbeam::channel::bounded::<Vec<u8>>(1024);
        let (outgoing_sender, mut outgoing_receiver) = mpsc::unbounded_channel::<Vec<u8>>();
        let closed = Arc::new(AtomicBool::new(false));

        let inner_closed = closed.clone();
        let url_base = server_url.split(['?', '#']).next().unwrap().to_owned();
        handle.spawn(async move {
            // Wait for the first connection-request packet.
            let Some(connection_req) = connect_req_receiver.recv().await else {
                inner_closed.store(true, Ordering::Relaxed);
                return;
            };
            let path = url_base.split_once("://").map(|(_, r)| r).unwrap_or(&url_base);
            let slash = if path.contains('/') { "" } else { "/" };
            let url = format!("{}{}?creq={}", url_base, slash, percent_encode(&connection_req));
            let ws = match tokio_tungstenite::connect_async(&url).await {
                Ok((ws, _)) => ws,
                Err(err) => {
                    log::warn!("ws connect failed: {err:?}");
                    inner_closed.store(true, Ordering::Relaxed);
                    return;
                }
            };
            let (mut sink, mut stream) = ws.split();

            // Reader task.
            let reader_closed = inner_closed.clone();
            let reader = tokio::spawn(async move {
                while let Some(msg) = stream.next().await {
                    match msg {
                        Ok(tokio_tungstenite::tungstenite::Message::Binary(data)) => {
                            if incoming_sender.try_send(data.to_vec()).is_err() {
                                break;
                            }
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                reader_closed.store(true, Ordering::Relaxed);
            });

            // Writer loop (in this task).
            while let Some(packet) = outgoing_receiver.recv().await {
                if sink
                    .send(tokio_tungstenite::tungstenite::Message::Binary(packet.into()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            inner_closed.store(true, Ordering::Relaxed);
            reader.abort();
        });

        Ok(Self {
            server_address,
            encrypted_netcode,
            connect_req_sender,
            incoming_receiver,
            outgoing_sender,
            closed,
            sent_connection_request: false,
            is_disconnected: false,
        })
    }

    pub fn server_address(&self) -> SocketAddr {
        self.server_address
    }

    pub fn disconnect(&mut self) {
        self.is_disconnected = true;
        self.closed.store(true, Ordering::Relaxed);
    }
}

impl Drop for NativeWsClientSocket {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl ClientSocket for NativeWsClientSocket {
    fn is_encrypted(&self) -> bool {
        self.encrypted_netcode
    }
    fn is_reliable(&self) -> bool {
        true
    }
    fn addr(&self) -> std::io::Result<SocketAddr> {
        Err(std::io::Error::from(ErrorKind::AddrNotAvailable))
    }
    fn is_closed(&mut self) -> bool {
        self.is_disconnected || self.closed.load(Ordering::Relaxed)
    }
    fn close(&mut self) {
        self.disconnect()
    }
    fn preupdate(&mut self) {
        if !self.is_disconnected && self.closed.load(Ordering::Relaxed) {
            self.disconnect();
        }
    }
    fn try_recv(&mut self, buffer: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
        if self.is_closed() {
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted));
        }
        let Ok(packet) = self.incoming_receiver.try_recv() else {
            return Err(std::io::Error::from(ErrorKind::WouldBlock));
        };
        if packet.len() > buffer.len() {
            return Err(std::io::Error::from(ErrorKind::InvalidData));
        }
        buffer[..packet.len()].copy_from_slice(&packet);
        Ok((packet.len(), self.server_address))
    }
    fn postupdate(&mut self) {}
    fn send(&mut self, addr: SocketAddr, packet: &[u8]) -> Result<(), NetcodeTransportError> {
        if self.is_closed() {
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted).into());
        }
        if addr != self.server_address {
            self.close();
            return Err(std::io::Error::from(ErrorKind::AddrNotAvailable).into());
        }
        if !self.sent_connection_request {
            self.sent_connection_request = true;
            let _ = self.connect_req_sender.send(packet.to_vec());
            return Ok(());
        }
        if self.outgoing_sender.send(packet.to_vec()).is_err() {
            self.close();
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted).into());
        }
        Ok(())
    }
}
