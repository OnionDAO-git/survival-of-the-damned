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
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::{Bytes, Message};

const CHANNEL_CAPACITY: usize = 1024;
const SEND_SLAB_CAPACITY: usize = 16 * 1024;

/// Pre-allocated outgoing frame slab backed by `bytes::BytesMut` (accessed via
/// `tungstenite::Bytes::try_into_mut` without adding a direct `bytes` dependency).
/// In steady state, every outgoing packet slices from the same slab and rewinds to
/// offset 0 once previously sent frames are flushed, eliminating per-tick heap allocations.
type OutgoingSlab = Box<dyn FnMut(&[u8]) -> Bytes + Send + Sync>;

fn make_outgoing_slab(capacity: usize) -> OutgoingSlab {
    let capacity = capacity.max(64);
    let mut slab = Bytes::from(Vec::with_capacity(capacity))
        .try_into_mut()
        .expect("fresh Bytes is unique");
    Box::new(move |packet: &[u8]| {
        if packet.is_empty() {
            return Bytes::new();
        }
        if slab.capacity() < packet.len() {
            slab.reserve(packet.len().max(capacity));
        }
        slab.extend_from_slice(packet);
        slab.split().freeze()
    })
}

pub struct NativeWsClientSocket {
    server_address: SocketAddr,
    encrypted_netcode: bool,
    connect_req_sender: Option<oneshot::Sender<Vec<u8>>>,
    incoming_receiver: crossbeam::channel::Receiver<Bytes>,
    outgoing_sender: mpsc::Sender<Bytes>,
    outgoing_slab: OutgoingSlab,
    close_tx: Arc<watch::Sender<bool>>,
    closed: Arc<AtomicBool>,
    is_disconnected: bool,
}

impl std::fmt::Debug for NativeWsClientSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NativeWsClientSocket({})", self.server_address)
    }
}

fn percent_encode(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(data.len() * 3);
    for &b in data {
        out.push('%');
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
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
    let has_port = match hostport.strip_prefix('[') {
        Some(rest) => rest.contains("]:"),
        None => hostport.contains(':'),
    };
    let mut addrs = if has_port {
        hostport.to_socket_addrs()?
    } else {
        format!("{hostport}:{default_port}").to_socket_addrs()?
    };
    addrs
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

        let (connect_req_sender, connect_req_receiver) = oneshot::channel::<Vec<u8>>();
        let (incoming_sender, incoming_receiver) = crossbeam::channel::bounded::<Bytes>(CHANNEL_CAPACITY);
        let (outgoing_sender, mut outgoing_receiver) = mpsc::channel::<Bytes>(CHANNEL_CAPACITY);
        let (close_tx, mut close_rx) = watch::channel(false);
        let close_tx = Arc::new(close_tx);
        let closed = Arc::new(AtomicBool::new(false));

        let inner_closed = closed.clone();
        let task_close_tx = close_tx.clone();
        let url_base = server_url.split(['?', '#']).next().unwrap_or(server_url).to_owned();
        handle.spawn(async move {
            // Wait for the first connection-request packet (or early close).
            let connection_req = tokio::select! {
                biased;
                _ = close_rx.wait_for(|&c| c) => {
                    inner_closed.store(true, Ordering::Release);
                    return;
                }
                req = connect_req_receiver => match req {
                    Ok(req) => req,
                    Err(_) => {
                        inner_closed.store(true, Ordering::Release);
                        return;
                    }
                },
            };
            let path = url_base.split_once("://").map(|(_, r)| r).unwrap_or(&url_base);
            let slash = if path.contains('/') { "" } else { "/" };
            let url = format!("{}{}?creq={}", url_base, slash, percent_encode(&connection_req));
            let ws = tokio::select! {
                biased;
                _ = close_rx.wait_for(|&c| c) => {
                    inner_closed.store(true, Ordering::Release);
                    return;
                }
                res = tokio_tungstenite::connect_async(&url) => match res {
                    Ok((ws, _)) => ws,
                    Err(err) => {
                        log::warn!("ws connect failed: {err:?}");
                        inner_closed.store(true, Ordering::Release);
                        return;
                    }
                },
            };
            let (mut sink, mut stream) = ws.split();

            // Reader task: forward incoming `Bytes` frames directly without reallocating into a `Vec`.
            let reader_closed = inner_closed.clone();
            let reader_close_tx = task_close_tx.clone();
            let reader = tokio::spawn(async move {
                while let Some(msg) = stream.next().await {
                    match msg {
                        Ok(Message::Binary(data)) => {
                            if incoming_sender.try_send(data).is_err() {
                                break;
                            }
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                reader_closed.store(true, Ordering::Release);
                let _ = reader_close_tx.send(true);
            });

            // Writer loop (in this task): batch any queued frames into a single flush.
            'writer: loop {
                let first = tokio::select! {
                    biased;
                    _ = close_rx.wait_for(|&c| c) => break,
                    pkt = outgoing_receiver.recv() => match pkt {
                        Some(p) => p,
                        None => break,
                    },
                };
                if sink.feed(Message::Binary(first)).await.is_err() {
                    break;
                }
                while let Ok(pkt) = outgoing_receiver.try_recv() {
                    if sink.feed(Message::Binary(pkt)).await.is_err() {
                        break 'writer;
                    }
                }
                if sink.flush().await.is_err() {
                    break;
                }
            }
            inner_closed.store(true, Ordering::Release);
            let _ = task_close_tx.send(true);
            reader.abort();
        });

        Ok(Self {
            server_address,
            encrypted_netcode,
            connect_req_sender: Some(connect_req_sender),
            incoming_receiver,
            outgoing_sender,
            outgoing_slab: make_outgoing_slab(SEND_SLAB_CAPACITY),
            close_tx,
            closed,
            is_disconnected: false,
        })
    }

    pub fn disconnect(&mut self) {
        self.is_disconnected = true;
        self.closed.store(true, Ordering::Release);
        let _ = self.close_tx.send(true);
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
        self.is_disconnected
            || (self.closed.load(Ordering::Acquire) && self.incoming_receiver.is_empty())
    }
    fn close(&mut self) {
        self.disconnect()
    }
    fn preupdate(&mut self) {
        if !self.is_disconnected
            && self.closed.load(Ordering::Acquire)
            && self.incoming_receiver.is_empty()
        {
            self.disconnect();
        }
    }
    fn try_recv(&mut self, buffer: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
        if self.is_disconnected {
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted));
        }
        let packet = match self.incoming_receiver.try_recv() {
            Ok(packet) => packet,
            Err(crossbeam::channel::TryRecvError::Empty) => {
                if self.closed.load(Ordering::Acquire) {
                    self.disconnect();
                    return Err(std::io::Error::from(ErrorKind::ConnectionAborted));
                }
                return Err(std::io::Error::from(ErrorKind::WouldBlock));
            }
            Err(crossbeam::channel::TryRecvError::Disconnected) => {
                self.disconnect();
                return Err(std::io::Error::from(ErrorKind::ConnectionAborted));
            }
        };
        if packet.len() > buffer.len() {
            return Err(std::io::Error::from(ErrorKind::InvalidData));
        }
        buffer[..packet.len()].copy_from_slice(&packet);
        Ok((packet.len(), self.server_address))
    }
    fn postupdate(&mut self) {}
    fn send(&mut self, addr: SocketAddr, packet: &[u8]) -> Result<(), NetcodeTransportError> {
        if self.is_disconnected || self.closed.load(Ordering::Acquire) {
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted).into());
        }
        if addr != self.server_address {
            self.close();
            return Err(std::io::Error::from(ErrorKind::AddrNotAvailable).into());
        }
        if let Some(connect_tx) = self.connect_req_sender.take() {
            let _ = connect_tx.send(packet.to_vec());
            return Ok(());
        }
        let frame = (self.outgoing_slab)(packet);
        if self.outgoing_sender.try_send(frame).is_err() {
            if !self.closed.load(Ordering::Acquire) {
                self.close();
            }
            return Err(std::io::Error::from(ErrorKind::ConnectionAborted).into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::time::{Duration, Instant};

    #[test]
    fn percent_encode_formats_all_bytes_as_uppercase_hex() {
        assert_eq!(percent_encode(&[]), "");
        assert_eq!(percent_encode(&[0x00, 0x09, 0x0a, 0x41, 0xff]), "%00%09%0A%41%FF");
    }

    #[test]
    fn resolve_server_addr_handles_ipv4_ipv6_default_ports_and_paths() {
        assert_eq!(
            resolve_server_addr("ws://127.0.0.1:5001").unwrap(),
            SocketAddr::from((Ipv4Addr::LOCALHOST, 5001))
        );
        assert_eq!(
            resolve_server_addr("ws://127.0.0.1/game?foo=1").unwrap(),
            SocketAddr::from((Ipv4Addr::LOCALHOST, 80))
        );
        assert_eq!(
            resolve_server_addr("wss://127.0.0.1/game#frag").unwrap(),
            SocketAddr::from((Ipv4Addr::LOCALHOST, 443))
        );
        assert_eq!(
            resolve_server_addr("ws://[::1]:5001/ws").unwrap(),
            SocketAddr::from((Ipv6Addr::LOCALHOST, 5001))
        );
        assert_eq!(
            resolve_server_addr("wss://[::1]/ws").unwrap(),
            SocketAddr::from((Ipv6Addr::LOCALHOST, 443))
        );
    }

    #[test]
    fn outgoing_slab_reuses_buffer_across_wraps_without_reallocating() {
        let mut slab = make_outgoing_slab(256);
        let first = slab(&[1u8; 64]);
        let first_ptr = first.as_ptr();
        assert_eq!(&first[..], &[1u8; 64]);
        drop(first);

        // Advance through the remaining 192 bytes of the 256-byte slab.
        for i in 2u8..=4 {
            let f = slab(&[i; 64]);
            assert_eq!(&f[..], &[i; 64]);
            drop(f);
        }

        // Next slice triggers wrap; because all earlier frames were dropped, the slab
        // rewinds to offset 0 of the exact same backing allocation.
        let wrapped = slab(&[9u8; 64]);
        assert_eq!(&wrapped[..], &[9u8; 64]);
        assert_eq!(wrapped.as_ptr(), first_ptr);
    }

    #[test]
    fn outgoing_slab_handles_empty_concurrent_and_oversized_packets() {
        let mut slab = make_outgoing_slab(128);
        assert!(slab(&[]).is_empty());

        // Concurrent in-flight frames must remain isolated even across a wrap.
        let a = slab(&[0xAA; 80]);
        let b = slab(&[0xBB; 80]);
        assert_eq!(&a[..], &[0xAA; 80]);
        assert_eq!(&b[..], &[0xBB; 80]);
        drop(a);
        drop(b);

        // Oversized packet larger than initial slab capacity still succeeds cleanly.
        let big = vec![0x55; 512];
        let c = slab(&big);
        assert_eq!(&c[..], &big[..]);
    }

    #[test]
    fn native_ws_client_socket_roundtrips_binary_frames_over_local_ws() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();

        let (addr, server_task) = rt.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let task = tokio::spawn(async move {
                let (stream, _) = listener.accept().await.unwrap();
                let mut seen_creq = String::new();
                let mut ws = tokio_tungstenite::accept_hdr_async(
                    stream,
                    |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
                     resp: tokio_tungstenite::tungstenite::handshake::server::Response| {
                        seen_creq = req.uri().query().unwrap_or("").to_owned();
                        Ok(resp)
                    },
                )
                .await
                .unwrap();

                assert_eq!(seen_creq, "creq=%DE%AD%BE%EF");
                // Echo two binary frames back and then close cleanly.
                for expected in [&b"hello"[..], &b"world"[..]] {
                    let msg = ws.next().await.unwrap().unwrap();
                    assert_eq!(msg, Message::Binary(Bytes::copy_from_slice(expected)));
                    ws.send(msg).await.unwrap();
                }
                let _ = ws.close(None).await;
            });
            (addr, task)
        });

        let url = format!("ws://{addr}");
        let mut sock = NativeWsClientSocket::new(&url, rt.handle().clone()).unwrap();
        // First send carries the netcode connection request into `?creq=...`.
        sock.send(addr, &[0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
        // Queue two frames in the same tick to exercise batched feed+flush.
        sock.send(addr, b"hello").unwrap();
        sock.send(addr, b"world").unwrap();

        let mut buf = [0u8; 64];
        let mut received = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        while received.len() < 2 && Instant::now() < deadline {
            match sock.try_recv(&mut buf) {
                Ok((n, from)) => {
                    assert_eq!(from, addr);
                    received.push(buf[..n].to_vec());
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("unexpected recv error: {e:?}"),
            }
        }
        assert_eq!(received, vec![b"hello".to_vec(), b"world".to_vec()]);

        // Wait for server close frame to propagate into `is_closed()`.
        while !sock.is_closed() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(sock.is_closed());
        rt.block_on(server_task).unwrap();
    }
}
