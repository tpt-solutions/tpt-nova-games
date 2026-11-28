//! TCP transport on `std::net`. No external dependencies.
//!
//! Wire format: every message is a little-endian `u32` length followed by the payload. A connecting
//! side sends its [`PeerId`] as a `u32` first, so the accepting side knows who it is talking to.
//! One [`TcpTransport`] per process. Routing is by peer id, and messages to the local id loop back.
//!
//! Sockets are blocking for writes and briefly non-blocking for reads, so [`Transport::drain`]
//! never stalls a frame. Errors are recorded and can be taken with [`TcpTransport::take_errors`].

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::{PeerId, Transport};

/// Largest frame accepted from the network. Anything bigger is treated as a protocol error.
pub const MAX_FRAME: usize = 1 << 20;

struct Link {
    stream: TcpStream,
    buf: Vec<u8>,
}

/// A TCP transport for one local peer. Holds the listener, the open links and the inbox.
pub struct TcpTransport {
    local: PeerId,
    listener: Option<TcpListener>,
    links: BTreeMap<PeerId, Link>,
    inbox: Vec<(PeerId, Vec<u8>)>,
    errors: Vec<io::Error>,
}

impl TcpTransport {
    /// A transport for peer `local`, with no links yet.
    pub fn new(local: PeerId) -> Self {
        Self { local, listener: None, links: BTreeMap::new(), inbox: Vec::new(), errors: Vec::new() }
    }

    /// Start listening. Use port 0 to let the OS choose. Returns the bound address.
    pub fn listen(&mut self, addr: impl ToSocketAddrs) -> io::Result<SocketAddr> {
        let listener = TcpListener::bind(addr)?;
        let bound = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        self.listener = Some(listener);
        Ok(bound)
    }

    /// Open a link to a peer that is listening. Sends the handshake immediately.
    pub fn connect(&mut self, peer: PeerId, addr: impl ToSocketAddrs) -> io::Result<()> {
        let mut stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        stream.write_all(&self.local.to_le_bytes())?;
        self.links.insert(peer, Link { stream, buf: Vec::new() });
        Ok(())
    }

    /// Accept connections that are waiting. Each must send its handshake within two seconds.
    /// Returns how many were accepted.
    pub fn accept_pending(&mut self) -> io::Result<usize> {
        let Some(listener) = &self.listener else { return Ok(0) };
        let mut accepted = 0;
        loop {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream.set_nonblocking(false)?;
                    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
                    let mut id = [0u8; 4];
                    stream.read_exact(&mut id)?;
                    stream.set_read_timeout(None)?;
                    stream.set_nodelay(true)?;
                    self.links.insert(PeerId::from_le_bytes(id), Link { stream, buf: Vec::new() });
                    accepted += 1;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        Ok(accepted)
    }

    /// Ids of peers with an open link.
    pub fn peers(&self) -> Vec<PeerId> {
        self.links.keys().copied().collect()
    }

    /// Errors recorded since the last call: failed writes, bad frames, dropped links.
    pub fn take_errors(&mut self) -> Vec<io::Error> {
        std::mem::take(&mut self.errors)
    }

    /// Read everything available on every link, then decode complete frames into the inbox.
    fn pump(&mut self) {
        let mut dead = Vec::new();
        for (peer, link) in self.links.iter_mut() {
            if link.stream.set_nonblocking(true).is_err() {
                dead.push(*peer);
                continue;
            }
            let mut tmp = [0u8; 4096];
            loop {
                match link.stream.read(&mut tmp) {
                    Ok(0) => {
                        dead.push(*peer);
                        break;
                    }
                    Ok(n) => link.buf.extend_from_slice(&tmp[..n]),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) => {
                        self.errors.push(e);
                        dead.push(*peer);
                        break;
                    }
                }
            }
            let _ = link.stream.set_nonblocking(false);
            while link.buf.len() >= 4 {
                let len = u32::from_le_bytes([link.buf[0], link.buf[1], link.buf[2], link.buf[3]]) as usize;
                if len > MAX_FRAME {
                    self.errors.push(io::Error::new(io::ErrorKind::InvalidData, "frame exceeds MAX_FRAME"));
                    dead.push(*peer);
                    link.buf.clear();
                    break;
                }
                if link.buf.len() < 4 + len {
                    break;
                }
                let msg = link.buf[4..4 + len].to_vec();
                link.buf.drain(..4 + len);
                self.inbox.push((*peer, msg));
            }
        }
        for peer in dead {
            self.links.remove(&peer);
        }
    }
}

impl Transport for TcpTransport {
    fn send(&mut self, _from: PeerId, to: PeerId, bytes: &[u8]) {
        if to == self.local {
            self.inbox.push((self.local, bytes.to_vec()));
            return;
        }
        let Some(link) = self.links.get_mut(&to) else {
            self.errors.push(io::Error::new(io::ErrorKind::NotConnected, format!("no link to peer {to}")));
            return;
        };
        let len = (bytes.len() as u32).to_le_bytes();
        let result = link.stream.write_all(&len).and_then(|_| link.stream.write_all(bytes));
        if let Err(e) = result {
            self.errors.push(e);
            self.links.remove(&to);
        }
    }

    fn drain(&mut self, peer: PeerId) -> Vec<(PeerId, Vec<u8>)> {
        self.pump();
        if peer != self.local {
            return Vec::new();
        }
        std::mem::take(&mut self.inbox)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{encode_state, network_receive_system, network_send_system, EntityState, NetworkState};
    use tpt_nova_games_math::{Quat, Vec3};

    fn pair() -> (TcpTransport, TcpTransport) {
        let mut server = TcpTransport::new(2);
        let addr = server.listen("127.0.0.1:0").unwrap();
        let mut client = TcpTransport::new(1);
        client.connect(2, addr).unwrap();
        assert_eq!(server.accept_pending().unwrap(), 1);
        (client, server)
    }

    /// Poll until `want` messages arrive, or give up after a few seconds.
    fn collect(t: &mut TcpTransport, peer: PeerId, want: usize) -> Vec<(PeerId, Vec<u8>)> {
        let mut got = Vec::new();
        for _ in 0..1000 {
            got.extend(t.drain(peer));
            if got.len() >= want {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        got
    }

    #[test]
    fn frames_arrive_intact_and_attributed_to_the_sender() {
        let (mut client, mut server) = pair();
        let big: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        client.send(1, 2, b"hello");
        client.send(1, 2, &big);
        let got = collect(&mut server, 2, 2);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], (1, b"hello".to_vec()));
        assert_eq!(got[1], (1, big));
        assert!(server.take_errors().is_empty());
    }

    #[test]
    fn snapshots_round_trip_over_tcp() {
        let (mut client, mut server) = pair();
        let state = NetworkState {
            tick: 9,
            entities: vec![EntityState {
                id: 4,
                position: Vec3::new(1.0, 2.0, 3.0),
                rotation: Quat::IDENTITY,
                velocity: Vec3::ZERO,
            }],
        };
        network_send_system(&mut client, 1, &[2], &state);
        let mut received = Vec::new();
        for _ in 0..1000 {
            let (states, errors) = network_receive_system(&mut server, 2);
            assert!(errors.is_empty());
            received.extend(states);
            if !received.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(received, vec![state.clone()]);
        assert_eq!(encode_state(&received[0]), encode_state(&state));
    }

    #[test]
    fn sending_to_an_unknown_peer_is_recorded_not_panicked() {
        let mut t = TcpTransport::new(1);
        t.send(1, 99, b"x");
        assert_eq!(t.take_errors().len(), 1);
        assert!(t.peers().is_empty());
    }
}
