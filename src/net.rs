//! LAN v1 protocol (Rust <-> Rust): length-prefixed JSON frames over TCP.
//!
//! One remote peer per connection (host page / one client). The world is
//! regenerated deterministically from the seed on both sides; only live
//! edits, positions and chat travel the wire. Pre-join edits are not
//! replayed in v1 (documented limitation).
//!
//! Timeouts: connections are established with [`connect_timeout`] (bounded
//! `TcpStream::connect_timeout`, never the unbounded OS default) and the
//! resulting stream gets read/write timeouts via [`configure_lan_stream`].
//! A blocking reader thread must treat a read timeout as "no data yet"
//! (retry the read, see [`is_timeout_retryable`]), not as EOF — the peer
//! broadcasts `Pos` every 100 ms while connected, so a timeout means the
//! peer is stalled or gone. The handshake still needs its own deadline in
//! the caller: TCP can connect to a peer (or a foreign service) that never
//! sends `Hello`; bound that wait with [`LAN_HELLO_TIMEOUT`].

use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const LAN_PORT: u16 = 25565;
/// v2 (v0.31): Pos carries animation state (walk phase/speed, swing,
/// sneak, swim) so remote players animate instead of posing stiff.
/// New fields are `#[serde(default)]` so v1 frames still decode; the
/// Hello gate rejects protocol mismatches with a chat message.
pub const LAN_PROTOCOL: u32 = 4;
/// UDP port for LAN server discovery pings (vanilla uses 25565 too).
pub const LAN_DISCOVERY_PORT: u16 = 25565;
const DISCOVERY_PING: &[u8] = b"VOXEL_LAN_PING";
const DISCOVERY_PONG_PREFIX: &[u8] = b"VOXEL_LAN_PONG";

/// Bounded TCP connect attempt (replaces the OS-default SYN timeout, which
/// on Windows can stretch to tens of seconds for a firewalled host).
pub const LAN_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// How long the client may wait for the host's `Hello` after TCP connects
/// before the attempt is failed in the UI. Enforced by the caller (app
/// loop deadline); exported here so both sides share one number.
pub const LAN_HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Socket read timeout applied by [`configure_lan_stream`]. Only safe
/// because the reader retries on timeout — see module docs.
pub const LAN_READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Socket write timeout applied by [`configure_lan_stream`]: a wedged peer
/// must not block `net_send` (and with it the app loop) forever.
pub const LAN_WRITE_TIMEOUT: Duration = Duration::from_secs(8);
/// Upper bound on one JSON frame. Real v1 frames are a few hundred bytes
/// (chat lines included); a larger length prefix means a desynced or
/// foreign stream, and buffering toward it would grow without bound.
pub const MAX_FRAME_LEN: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NetMsg {
    /// First frame from the host: world identity + spawn state.
    Hello {
        protocol: u32,
        name: String,
        seed: u64,
        flat: bool,
        game_mode: String,
        difficulty: String,
        time_of_day: u32,
        spawn: [f32; 3],
        pos: [f32; 3],
        yaw: f32,
        pitch: f32,
    },
    /// Periodic pose broadcast (either direction). Animation fields
    /// (v2, serde-defaulted so v1 frames still decode): walk cycle
    /// phase/speed, attack-swing progress, sneak and swim amounts —
    /// the receiver integrates walk_pos between packets.
    Pos {
        pos: [f32; 3],
        yaw: f32,
        pitch: f32,
        #[serde(default)]
        walk_pos: f32,
        #[serde(default)]
        walk_speed: f32,
        #[serde(default)]
        swing: f32,
        #[serde(default)]
        sneaking: bool,
        #[serde(default)]
        swim: f32,
        /// Main-hand item canonical name ("" = empty hand) and bow-draw
        /// state, for the remote held-item render (v0.33).
        #[serde(default)]
        held_item: String,
        #[serde(default)]
        aiming_bow: bool,
    },
    /// Melee hit dealt BY the sender TO the receiver's player (v0.31
    /// PvP): damage after the attacker's ticker/crit math, knockback
    /// direction from attacker toward victim (unit-ish, xz).
    /// (Pos also gained `held_item`/`aiming_bow` in v0.33 — see below.)
    Hit {
        damage: f32,
        dir: [f32; 2],
        #[serde(default)]
        crit: bool,
    },
    /// One block edit (block id, beta.5.5 registry widened to u16;
    /// JSON numbers stay wire-compatible for ids < 256).
    Block { x: i32, y: i32, z: i32, block: u16 },
    /// Chat line: player messages are pre-formatted by the sender.
    Chat { from_player: bool, text: String },
    /// Dropped-item spawn (v3): shared id so pickup/despawn can sync.
    DropItem {
        id: u64,
        item: String,
        count: u8,
        pos: [f32; 3],
        vel: [f32; 3],
    },
    /// A dropped item left the world (picked up or despawned).
    PickupItem { id: u64 },
    /// Block-breaking progress of the sender (stage 0..=9, or -1 to
    /// stop); the receiver mirrors it as the remote crack overlay.
    Breaking { x: i32, y: i32, z: i32, stage: i32 },
    /// Host→client mob lifecycle (v4): spawn, pose stream, despawn.
    /// The host simulates mobs; the client mirrors poses and reports
    /// its melee/arrow hits back via `MobHit`.
    MobSpawn { id: u64, kind: String, pos: [f32; 3], yaw: f32 },
    MobPose {
        id: u64,
        pos: [f32; 3],
        yaw: f32,
        walk_pos: f32,
        walk_speed: f32,
        swing: f32,
    },
    MobDespawn { id: u64 },
    /// Client→host hit on a synced mob (damage after attacker's math).
    MobHit {
        id: u64,
        damage: f32,
        dir: [f32; 2],
        #[serde(default)]
        crit: bool,
    },
    /// Arrow loosed by the host's skeletons (flight simulates
    /// identically on both sides from pos+vel).
    ArrowSpawn { pos: [f32; 3], vel: [f32; 3], base_damage: f32 },
    /// Graceful disconnect notice.
    Bye,
}

/// Applies the LAN socket options: `TCP_NODELAY` (pose/chat frames are
/// tiny and latency-sensitive) plus bounded read/write timeouts.
pub fn configure_lan_stream(stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(LAN_READ_TIMEOUT))?;
    stream.set_write_timeout(Some(LAN_WRITE_TIMEOUT))?;
    Ok(())
}

/// True when a blocking read/write failed only because its socket timeout
/// expired: the peer is merely quiet, so a reader loop should retry
/// instead of treating the connection as gone.
pub fn is_timeout_retryable(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}

/// Connects to a LAN host (`host:port`, e.g. the output of the client's
/// address normalization) with a bounded timeout instead of
/// `TcpStream::connect`'s unbounded OS default. Each resolved address gets
/// up to `timeout`; the last error is returned if all fail. The returned
/// stream already has [`configure_lan_stream`] applied.
///
/// Drop-in replacement in the client thread:
/// `TcpStream::connect(&addr)` -> `net::connect_timeout(&addr, net::LAN_CONNECT_TIMEOUT)`.
pub fn connect_timeout(addr: &str, timeout: Duration) -> io::Result<TcpStream> {
    if timeout.is_zero() {
        // `TcpStream::connect_timeout` panics on a zero duration; surface
        // it as an ordinary error instead.
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "LAN connect timeout must be non-zero",
        ));
    }
    let mut last_err: Option<io::Error> = None;
    for resolved in addr.to_socket_addrs()? {
        match TcpStream::connect_timeout(&resolved, timeout) {
            Ok(stream) => {
                configure_lan_stream(&stream)?;
                return Ok(stream);
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::AddrNotAvailable,
            "address resolved to no socket addresses",
        )
    }))
}

/// [`connect_timeout`] with the default [`LAN_CONNECT_TIMEOUT`].
pub fn connect_lan(addr: &str) -> io::Result<TcpStream> {
    connect_timeout(addr, LAN_CONNECT_TIMEOUT)
}

/// One discovered LAN server (discovery reply).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanServer {
    /// Host-advertised world name (MOTD line).
    pub motd: String,
    /// `ip:tcp_port` dial address (the TCP LAN port, usually 25565).
    pub addr: String,
}

/// Runs the host-side discovery responder until `alive` clears:
/// UDP pings on [`LAN_DISCOVERY_PORT`] get a `VOXEL_LAN_PONG` reply
/// carrying the world name, player count and TCP port. Best-effort:
/// if the UDP port is taken the thread just exits (manual IP join
/// still works). `players` is read fresh per reply.
pub fn spawn_discovery_responder(
    motd: String,
    tcp_port: u16,
    players: std::sync::Arc<std::sync::atomic::AtomicU32>,
    alive: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        use std::sync::atomic::Ordering;
        let Ok(sock) = std::net::UdpSocket::bind(("0.0.0.0", LAN_DISCOVERY_PORT)) else {
            return;
        };
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        let mut buf = [0u8; 256];
        while alive.load(Ordering::Relaxed) {
            let Ok((n, from)) = sock.recv_from(&mut buf) else {
                continue;
            };
            if &buf[..n] == DISCOVERY_PING {
                let mut reply = DISCOVERY_PONG_PREFIX.to_vec();
                reply.push(0);
                reply.extend_from_slice(motd.as_bytes());
                reply.push(0);
                reply.extend_from_slice(players.load(Ordering::Relaxed).to_string().as_bytes());
                reply.push(0);
                reply.extend_from_slice(tcp_port.to_string().as_bytes());
                let _ = sock.send_to(&reply, from);
            }
        }
    })
}

/// Broadcasts discovery pings and collects replies until the window
/// closes. Sends to the limited broadcast address (255.255.255.255)
/// plus the loopback-attached directed broadcast when derivable —
/// on a home LAN the limited broadcast is what vanilla-style clients
/// see. Deduplicated by dial address.
pub fn scan_lan(window: Duration) -> Vec<LanServer> {
    use std::collections::HashSet;
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = sock.send_to(DISCOVERY_PING, ("255.255.255.255", LAN_DISCOVERY_PORT));
    // Loopback too: a second instance on the same machine must find
    // the host without involving the LAN at all.
    let _ = sock.send_to(DISCOVERY_PING, ("127.0.0.1", LAN_DISCOVERY_PORT));
    let deadline = std::time::Instant::now() + window;
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    let mut buf = [0u8; 512];
    while std::time::Instant::now() < deadline {
        let Ok((n, from)) = sock.recv_from(&mut buf) else {
            continue;
        };
        let data = &buf[..n];
        if !data.starts_with(DISCOVERY_PONG_PREFIX) || data.len() <= DISCOVERY_PONG_PREFIX.len() + 1 {
            continue;
        }
        let rest = &data[DISCOVERY_PONG_PREFIX.len() + 1..];
        let mut parts = rest.split(|&b| b == 0);
        let motd = String::from_utf8_lossy(parts.next().unwrap_or(&[])).to_string();
        let _players = parts.next();
        let port_s = parts.next().map(|p| String::from_utf8_lossy(p).to_string());
        let Some(port_s) = port_s else { continue };
        let addr = format!("{}:{port_s}", from.ip());
        if seen.insert(addr.clone()) {
            out.push(LanServer { motd, addr });
        }
    }
    out
}

/// Encodes one frame: `u32 LE` byte length + JSON payload.
pub fn encode_frame(msg: &NetMsg) -> Vec<u8> {
    let json = serde_json::to_vec(msg).expect("NetMsg serializes");
    let mut out = Vec::with_capacity(4 + json.len());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    out
}

/// Incremental frame decoder: feed arbitrary TCP chunks, get complete
/// messages back. An incomplete trailing frame stays buffered.
#[derive(Debug, Default)]
pub struct FrameReader {
    buf: Vec<u8>,
}

impl FrameReader {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<NetMsg> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            if self.buf.len() < 4 {
                break;
            }
            let len = u32::from_le_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]])
                as usize;
            if len > MAX_FRAME_LEN {
                // Desynced/foreign stream: resync by dropping everything
                // buffered rather than growing toward a bogus length. This
                // must precede the incomplete-frame wait below, or a bogus
                // prefix would buffer (almost) forever.
                self.buf.clear();
                break;
            }
            if self.buf.len() < 4 + len {
                break;
            }
            let payload: Vec<u8> = self.buf.drain(..4 + len).skip(4).collect();
            match serde_json::from_slice::<NetMsg>(&payload) {
                Ok(msg) => out.push(msg),
                // The bad frame is already drained at its known length, so
                // it can never decode on a later push; skip it and keep
                // decoding the frames behind it instead of wedging the
                // stream on the same bytes forever.
                Err(_) => continue,
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello() -> NetMsg {
        NetMsg::Hello {
            protocol: LAN_PROTOCOL,
            name: "Mundo".into(),
            seed: 42,
            flat: true,
            game_mode: "creative".into(),
            difficulty: "normal".into(),
            time_of_day: 6000,
            spawn: [8.0, 4.0, 8.0],
            pos: [8.0, 4.0, 8.0],
            yaw: 0.5,
            pitch: -0.25,
        }
    }

    #[test]
    fn frame_roundtrip_all_variants() {
        let msgs = vec![
            hello(),
            NetMsg::Pos {
                pos: [1.0, 2.0, 3.0],
                yaw: 1.25,
                pitch: -0.5,
                walk_pos: 3.5,
                walk_speed: 0.8,
                swing: 0.25,
                sneaking: true,
                swim: 0.5,
                held_item: "minecraft:iron_sword".into(),
                aiming_bow: true,
            },
            NetMsg::Hit {
                damage: 4.0,
                dir: [0.6, 0.8],
                crit: true,
            },
            NetMsg::MobSpawn {
                id: 3,
                kind: "Pig".into(),
                pos: [1.0, 2.0, 3.0],
                yaw: 90.0,
            },
            NetMsg::MobPose {
                id: 3,
                pos: [1.5, 2.0, 3.0],
                yaw: 95.0,
                walk_pos: 2.5,
                walk_speed: 0.7,
                swing: 0.0,
            },
            NetMsg::MobDespawn { id: 3 },
            NetMsg::MobHit {
                id: 3,
                damage: 2.0,
                dir: [1.0, 0.0],
                crit: false,
            },
            NetMsg::ArrowSpawn {
                pos: [0.0, 1.0, 0.0],
                vel: [1.0, 0.2, 0.0],
                base_damage: 2.5,
            },
            NetMsg::DropItem {
                id: 7,
                item: "minecraft:apple".into(),
                count: 3,
                pos: [1.0, 2.0, 3.0],
                vel: [0.0, 1.0, 0.0],
            },
            NetMsg::PickupItem { id: 7 },
            NetMsg::Breaking {
                x: 1,
                y: 64,
                z: -2,
                stage: 5,
            },
            NetMsg::Block {
                x: -12,
                y: 40,
                z: 7,
                block: 33,
            },
            NetMsg::Chat {
                from_player: true,
                text: "<Jogador> oi".into(),
            },
            NetMsg::Chat {
                from_player: false,
                text: "servidor ok".into(),
            },
            NetMsg::Bye,
        ];
        for m in &msgs {
            let mut r = FrameReader::new();
            assert_eq!(r.push(&encode_frame(m)), vec![m.clone()]);
        }
    }

    #[test]
    fn frames_survive_a_real_loopback_socket() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let client = std::thread::spawn(move || {
            let mut s = connect_lan(&addr.to_string()).expect("connect");
            s.write_all(&encode_frame(&hello())).expect("write hello");
            s.write_all(&encode_frame(&NetMsg::Bye)).expect("write bye");
            s.flush().expect("flush");
        });
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .expect("timeout");
        let mut reader = FrameReader::new();
        let mut got = Vec::new();
        let mut buf = [0u8; 1024];
        while got.len() < 2 {
            let n = stream.read(&mut buf).expect("read");
            assert!(n > 0, "socket closed early");
            got.extend(reader.push(&buf[..n]));
        }
        client.join().expect("client thread");
        assert_eq!(got, vec![hello(), NetMsg::Bye]);
    }

    #[test]
    fn partial_frames_buffer_until_complete() {
        let a = encode_frame(&NetMsg::Bye);
        let b = encode_frame(&hello());
        let mut r = FrameReader::new();
        assert!(r.push(&a[..2]).is_empty());
        assert!(r.push(&a[2..3]).is_empty());
        assert_eq!(r.push(&a[3..]), vec![NetMsg::Bye]);
        // Two frames in one chunk decode in order.
        let mut both = b.clone();
        both.extend_from_slice(&a);
        assert_eq!(r.push(&both), vec![hello(), NetMsg::Bye]);
        assert!(r.push(&[]).is_empty());
    }

    #[test]
    fn connect_to_refused_port_fails_quickly() {
        // Port that was just released: loopback refuses immediately, and
        // the bounded helper must surface that well inside the budget
        // instead of hanging on the OS SYN timeout.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        drop(listener);
        let start = std::time::Instant::now();
        // Note: std surfaces a refused `connect_timeout` as `TimedOut` on
        // Windows, so assert the error and the bound, not the kind.
        let _err = connect_timeout(&addr, Duration::from_millis(400)).expect_err("refused");
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(3),
            "refused connect took {elapsed:?}"
        );
    }

    #[test]
    fn connect_to_unroutable_host_times_out_bounded() {
        // RFC 5737 TEST-NET-1: no route answers, so the attempt must end
        // by timeout (or an immediate routing error on some stacks) —
        // either way it returns promptly instead of hanging forever.
        let start = std::time::Instant::now();
        let err = connect_timeout("192.0.2.123:25565", Duration::from_millis(400))
            .expect_err("unroutable");
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(3),
            "unroutable connect took {elapsed:?} (err: {err})"
        );
    }

    #[test]
    fn connect_with_zero_timeout_is_an_error_not_a_panic() {
        // `TcpStream::connect_timeout` panics on a zero duration; the
        // helper must reject it before reaching std.
        let err = connect_timeout("127.0.0.1:25565", Duration::ZERO).expect_err("zero timeout");
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn connect_with_unparseable_address_fails() {
        let err = connect_timeout("127.0.0.1:99999", Duration::from_millis(400))
            .expect_err("invalid port");
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn connect_success_applies_lan_socket_timeouts() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        let stream = connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
        assert_eq!(
            stream.read_timeout().expect("read timeout"),
            Some(LAN_READ_TIMEOUT)
        );
        assert_eq!(
            stream.write_timeout().expect("write timeout"),
            Some(LAN_WRITE_TIMEOUT)
        );
        assert!(stream.nodelay().expect("nodelay"));
        // Drain the pending connection so the listener drops cleanly.
        let _ = listener.accept().expect("accept");
    }

    #[test]
    fn timeout_retryable_only_matches_timeout_kinds() {
        for kind in [io::ErrorKind::TimedOut, io::ErrorKind::WouldBlock] {
            let e = io::Error::new(kind, "slow");
            assert!(is_timeout_retryable(&e), "{kind:?} must be retryable");
        }
        let e = io::Error::new(io::ErrorKind::ConnectionReset, "gone");
        assert!(!is_timeout_retryable(&e));
    }

    fn raw_frame(json: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + json.len());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(json.as_bytes());
        out
    }

    #[test]
    fn legacy_wire_format_still_decodes() {
        // Hand-written frames in the exact v1 JSON shape (externally
        // tagged enum). Guards backward compatibility: an older build's
        // `Pos`/`Hello` bytes must keep decoding unchanged — which is
        // also why remote poses ride the existing `Pos` variant (single
        // peer per connection, so no player id is needed) instead of a
        // new variant older peers would fail to decode.
        let pos_json = r#"{"Pos":{"pos":[1.0,2.0,3.0],"yaw":0.5,"pitch":-0.25}}"#;
        let mut r = FrameReader::new();
        assert_eq!(
            r.push(&raw_frame(pos_json)),
            vec![NetMsg::Pos {
                pos: [1.0, 2.0, 3.0],
                yaw: 0.5,
                pitch: -0.25,
                walk_pos: 0.0,
                walk_speed: 0.0,
                swing: 0.0,
                sneaking: false,
                swim: 0.0,
                held_item: String::new(),
                aiming_bow: false,
            }]
        );
        let hello_json = r#"{"Hello":{"protocol":1,"name":"Mundo","seed":42,"flat":true,"game_mode":"creative","difficulty":"normal","time_of_day":6000,"spawn":[8.0,4.0,8.0],"pos":[8.0,4.0,8.0],"yaw":0.5,"pitch":-0.25}}"#;
        let mut legacy_hello = hello();
        if let NetMsg::Hello { protocol, .. } = &mut legacy_hello {
            *protocol = 1;
        }
        assert_eq!(r.push(&raw_frame(hello_json)), vec![legacy_hello]);
    }

    #[test]
    fn invalid_json_frame_is_skipped_not_wedged() {
        // A complete-but-invalid frame ahead of a valid one: the invalid
        // payload is drained at its known length and decoding continues
        // in the same push (previously this wedged the stream forever).
        let mut chunk = raw_frame("not json at all");
        chunk.extend_from_slice(&encode_frame(&NetMsg::Bye));
        let mut r = FrameReader::new();
        assert_eq!(r.push(&chunk), vec![NetMsg::Bye]);
    }

    #[test]
    fn discovery_scan_finds_loopback_responder() {
        use std::sync::atomic::{AtomicBool, AtomicU32};
        use std::sync::Arc;
        // The responder binds the shared discovery port: skip when a
        // real game instance on this machine already holds it.
        let Ok(probe) = std::net::UdpSocket::bind(("0.0.0.0", LAN_DISCOVERY_PORT)) else {
            eprintln!("discovery port busy (game running): skipping");
            return;
        };
        drop(probe);
        let alive = Arc::new(AtomicBool::new(true));
        let players = Arc::new(AtomicU32::new(1));
        let handle = spawn_discovery_responder(
            "Mundo Teste".to_string(),
            LAN_PORT,
            players.clone(),
            alive.clone(),
        );
        std::thread::sleep(Duration::from_millis(150));
        let found = scan_lan(Duration::from_millis(600));
        alive.store(false, std::sync::atomic::Ordering::Relaxed);
        let _ = handle.join();
        assert!(
            found
                .iter()
                .any(|s| s.motd == "Mundo Teste" && s.addr.ends_with(":25565")),
            "scan must find the loopback host: {found:?}"
        );
    }

    #[test]
    fn oversized_length_prefix_is_dropped_and_resyncs() {
        let mut r = FrameReader::new();
        let mut bogus = ((MAX_FRAME_LEN as u32) + 1).to_le_bytes().to_vec();
        bogus.extend_from_slice(b"junkjunk");
        assert!(r.push(&bogus).is_empty());
        assert_eq!(r.push(&encode_frame(&NetMsg::Bye)), vec![NetMsg::Bye]);
    }
}
