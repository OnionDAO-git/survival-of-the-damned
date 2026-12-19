//! Native WebSocket `ClientSocket` for renet2_netcode (which only ships a wasm WS client).
//! Same wire protocol as the wasm client: the netcode connection request goes in the `creq`
//! URL query parameter, then every netcode packet is one binary frame.
//! Runs blocking `tungstenite` on a background thread; no async runtime needed.

use std::{
    io::ErrorKind,
    net::{SocketAddr, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        Mutex, mpsc,
    },
    time::Duration,
};

use bevy::log::{debug, warn};
use bevy_replicon_renet2::netcode::{ClientSocket, NetcodeTransportError};
use tungstenite::{Message, stream::MaybeTlsStream};

pub struct NativeWsClientSocket {
    server_address: SocketAddr,
    connect_req_tx: mpsc::Sender<Vec<u8>>,
    outgoing_tx: mpsc::Sender<Vec<u8>>,
    incoming_rx: Mutex<mpsc::Receiver<Vec<u8>>>,
    closed: Arc<AtomicBool>,
    sent_connection_request: bool,
}

impl std::fmt::Debug for NativeWsClientSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NativeWsClientSocket({})", self.server_address)
    }
}

impl NativeWsClientSocket {
    /// `server_url` like `ws://127.0.0.1:5001` (TLS is not supported natively).
    pub fn new(server_url: &str) -> Result<Self, String> {
        let rest = server_url.strip_prefix("ws://").ok_or_else(|| format!("unsupported server url {server_url:?} (native client needs ws://)"))?;
        let endpoint = rest.split(['?', '#']).next().unwrap().to_owned();
        let hostport = endpoint.split('/').next().unwrap_or(&endpoint).to_string();
        let hostport = if hostport.contains(':') { hostport } else { format!("{hostport}:80") };
        let server_address = hostport
            .to_socket_addrs()
            .map_err(|e| format!("can't resolve {hostport}: {e}"))?
            .next()
            .ok_or_else(|| format!("can't resolve {hostport}"))?;

        let (connect_req_tx, connect_req_rx) = mpsc::channel::<Vec<u8>>();
        let (outgoing_tx, outgoing_rx) = mpsc::channel::<Vec<u8>>();
        let (incoming_tx, incoming_rx) = mpsc::channel::<Vec<u8>>();
        let closed = Arc::new(AtomicBool::new(false));
        let thread_closed = closed.clone();
        std::thread::Builder::new()
            .name("sotd-ws-client".into())
            .spawn(move || {
                run(&endpoint, connect_req_rx, outgoing_rx, incoming_tx, &thread_closed);
                thread_closed.store(true, Ordering::Relaxed);
            })
            .map_err(|e| e.to_string())?;

        Ok(Self { server_address, connect_req_tx, outgoing_tx, incoming_rx: Mutex::new(incoming_rx), closed, sent_connection_request: false })
    }

    pub fn server_address(&self) -> SocketAddr {
        self.server_address
    }
}

fn run(
    endpoint: &str,
    connect_req_rx: mpsc::Receiver<Vec<u8>>,
    outgoing_rx: mpsc::Receiver<Vec<u8>>,
    incoming_tx: mpsc::Sender<Vec<u8>>,
    closed: &AtomicBool,
) {
    // Wait for the netcode connection request packet.
    let connection_req = loop {
        match connect_req_rx.recv_timeout(Duration::from_millis(100)) {
            Ok(req) => break req,
            Err(mpsc::RecvTimeoutError::Timeout) if !closed.load(Ordering::Relaxed) => {}
            Err(_) => return,
        }
    };
    let query: String = connection_req.iter().map(|b| format!("%{b:02X}")).collect();
    let slash = if endpoint.contains('/') { "" } else { "/" };
    let url = format!("ws://{endpoint}{slash}?creq={query}");
    let mut ws = match tungstenite::connect(url.as_str()) {
        Ok((ws, _)) => ws,
        Err(err) => {
            // UrlError::UnableToConnect embeds the (huge) connect-token URL; don't log it.
            let reason = match err {
                tungstenite::Error::Url(_) => "unable to connect".to_string(),
                other => other.to_string(),
            };
            warn!("websocket connect to {endpoint} failed: {reason}");
            return;
        }
    };
    if let MaybeTlsStream::Plain(stream) = ws.get_mut() {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(1)));
    }
    debug!("websocket connected to {endpoint}");

    while !closed.load(Ordering::Relaxed) {
        loop {
            match outgoing_rx.try_recv() {
                Ok(packet) => {
                    if let Err(err) = ws.write(Message::Binary(packet.into())) {
                        debug!("websocket write failed: {err}");
                        return;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return;
                }
            }
        }
        match ws.flush() {
            Ok(()) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(err) => {
                debug!("websocket flush failed: {err}");
                return;
            }
        }
        match ws.read() {
            Ok(Message::Binary(data)) => {
                if incoming_tx.send(data.to_vec()).is_err() {
                    return;
                }
            }
            Ok(Message::Close(_)) => {
                debug!("websocket closed by server");
                return;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(err) => {
                debug!("websocket read failed: {err}");
                return;
            }
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
}

impl Drop for NativeWsClientSocket {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Relaxed);
    }
}

impl ClientSocket for NativeWsClientSocket {
    fn is_encrypted(&self) -> bool {
        false
    }
    fn is_reliable(&self) -> bool {
        true
    }
    fn addr(&self) -> std::io::Result<SocketAddr> {
        Err(std::io::Error::from(ErrorKind::AddrNotAvailable))
    }
    fn is_closed(&mut self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }
    fn close(&mut self) {
        self.closed.store(true, Ordering::Relaxed);
    }
    fn preupdate(&mut self) {}
    fn try_recv(&mut self, buffer: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
        if self.is_closed() {
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted));
        }
        let Ok(packet) = self.incoming_rx.get_mut().map_err(|_| ErrorKind::BrokenPipe)?.try_recv() else {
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
            return Err(std::io::Error::from(ErrorKind::AddrNotAvailable).into());
        }
        let sent = if !self.sent_connection_request {
            self.sent_connection_request = true;
            self.connect_req_tx.send(packet.to_vec())
        } else {
            self.outgoing_tx.send(packet.to_vec())
        };
        if sent.is_err() {
            self.close();
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted).into());
        }
        Ok(())
    }
}
