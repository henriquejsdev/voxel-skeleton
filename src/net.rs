//! LAN v1 protocol (Rust <-> Rust): length-prefixed JSON frames over TCP.
//!
//! One remote peer per connection (host page / one client). The world is
//! regenerated deterministically from the seed on both sides; only live
//! edits, positions and chat travel the wire. Pre-join edits are not
//! replayed in v1 (documented limitation).

use serde::{Deserialize, Serialize};

pub const LAN_PORT: u16 = 25565;
pub const LAN_PROTOCOL: u32 = 1;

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
    /// Periodic pose broadcast (either direction).
    Pos {
        pos: [f32; 3],
        yaw: f32,
        pitch: f32,
    },
    /// One block edit (block id, `u8` registry id).
    Block { x: i32, y: i32, z: i32, block: u8 },
    /// Chat line: player messages are pre-formatted by the sender.
    Chat { from_player: bool, text: String },
    /// Graceful disconnect notice.
    Bye,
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
            if self.buf.len() < 4 + len {
                break;
            }
            let payload: Vec<u8> = self.buf.drain(..4 + len).skip(4).collect();
            match serde_json::from_slice::<NetMsg>(&payload) {
                Ok(msg) => out.push(msg),
                Err(_) => break, // poisoned stream: drop the rest silently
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
            let mut s = std::net::TcpStream::connect(addr).expect("connect");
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
}
