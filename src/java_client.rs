//! Java Edition protocol 774 *client* (beta.6.6): join a vanilla
//! 1.21.11 server (integrated LAN host or offline dedicated server)
//! from the Rust game. Offline login only (no encryption/auth —
//! online-mode servers requesting Mojang auth cannot be joined yet);
//! zlib packet compression per the login threshold. Chunk data is
//! decoded (palettes: single/indirect/direct) into our u16 block ids
//! and handed to the caller as chunk bytes for `put_chunk_bytes`;
//! facings/variants collapse to our nearest variant (see
//! `block_from_vanilla_state`).

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{mpsc, Arc, Mutex};

use crate::block::Block;
use crate::javaproto::{
    block_from_vanilla_state, build_frame, offline_uuid_bytes, packet_chat,
    packet_keep_alive_resp, packet_move_pos_rot, packet_pong, packet_player_action,
    packet_set_carried_item, packet_use_item_on, write_string, write_varint, Reader,
};

use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes128;
use flate2::read::ZlibDecoder;
use num_bigint::BigUint;

/// AES-128-CFB8 stream state for one direction (Java
/// `AES/CFB8/NoPadding`, key = iv = shared secret). Byte-oriented:
/// keystream = AES(shift register), xor one byte, shift in the
/// ciphertext byte.
struct Cfb8 {
    cipher: Aes128,
    shift: [u8; 16],
    /// Feed back the plaintext input (decrypt) or the ciphertext
    /// output (encrypt): CFB feedback is always the ciphertext.
    decrypt: bool,
}

impl Cfb8 {
    fn new(secret: &[u8; 16], decrypt: bool) -> Self {
        Self {
            cipher: Aes128::new(GenericArray::from_slice(secret)),
            shift: *secret,
            decrypt,
        }
    }

    fn apply(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut() {
            let mut block = GenericArray::clone_from_slice(&self.shift);
            self.cipher.encrypt_block(&mut block);
            let inb = *byte;
            let out = inb ^ block[0];
            *byte = out;
            self.shift.rotate_left(1);
            self.shift[15] = if self.decrypt { inb } else { out };
        }
    }
}

/// Deterministic-enough secret source (time + address mixed through
/// SplitMix64): the shared AES secret for one session.
fn random_secret(port: u16) -> [u8; 16] {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED);
    let mut state = nanos ^ ((port as u64) << 32) ^ (std::process::id() as u64).rotate_left(17);
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&next().to_be_bytes());
    out[8..].copy_from_slice(&next().to_be_bytes());
    out
}

/// DER reader for the X.509 SubjectPublicKeyInfo of the server key.
struct Der<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Der<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn byte(&mut self) -> Option<u8> {
        let v = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
    fn len(&mut self) -> Option<usize> {
        let b = self.byte()?;
        if b & 0x80 == 0 {
            return Some(b as usize);
        }
        let n = (b & 0x7f) as usize;
        if n > 4 {
            return None;
        }
        let mut v = 0usize;
        for _ in 0..n {
            v = (v << 8) | self.byte()? as usize;
        }
        Some(v)
    }
    fn expect(&mut self, tag: u8) -> Option<usize> {
        if self.byte()? != tag {
            return None;
        }
        self.len()
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.buf.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(out)
    }
}

/// Parse the RSA public key (modulus, exponent) from X.509 DER.
fn parse_rsa_public_key(der: &[u8]) -> Option<(BigUint, BigUint)> {
    let mut d = Der::new(der);
    d.expect(0x30)?; // SubjectPublicKeyInfo
    let alg = d.expect(0x30)?; // AlgorithmIdentifier
    d.take(alg)?;
    let bitlen = d.expect(0x03)?; // BIT STRING
    if d.byte()? != 0 {
        return None;
    }
    let _ = bitlen;
    d.expect(0x30)?; // RSAPublicKey
    let nlen = d.expect(0x02)?;
    let n = BigUint::from_bytes_be(d.take(nlen)?);
    let elen = d.expect(0x02)?;
    let e = BigUint::from_bytes_be(d.take(elen)?);
    Some((n, e))
}

/// RSA/PKCS#1 v1.5 encryption with a small random padding source.
fn rsa_encrypt(key_der: &[u8], msg: &[u8], rnd: &mut dyn FnMut() -> u8) -> Option<Vec<u8>> {
    let (n, e) = parse_rsa_public_key(key_der)?;
    let k = (n.bits() as usize + 7) / 8;
    if k < msg.len() + 11 {
        return None;
    }
    let mut block = vec![0u8; k];
    block[1] = 2;
    let ps_len = k - msg.len() - 3;
    for b in block.iter_mut().take(2 + ps_len).skip(2) {
        let mut v = rnd();
        while v == 0 {
            v = rnd();
        }
        *b = v;
    }
    block[2 + ps_len] = 0;
    block[3 + ps_len..].copy_from_slice(msg);
    let m = BigUint::from_bytes_be(&block);
    let c = m.modpow(&e, &n);
    let cb = c.to_bytes_be();
    let mut out = vec![0u8; k.saturating_sub(cb.len())];
    out.extend_from_slice(&cb);
    Some(out)
}

/// Reader side of one connection: optional CFB8 decryption + optional
/// zlib compression, mirroring Java's `Connection` pipeline.
struct Wire {
    stream: TcpStream,
    read_cipher: Option<Cfb8>,
    compression: Option<i32>,
}

impl Wire {
    fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            read_cipher: None,
            compression: None,
        }
    }

    fn read_exact_dec(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.stream.read_exact(buf)?;
        if let Some(c) = self.read_cipher.as_mut() {
            c.apply(buf);
        }
        Ok(())
    }

    fn read_packet(&mut self) -> io::Result<Option<(i32, Vec<u8>)>> {
        let mut byte = [0u8; 1];
        let mut len: u32 = 0;
        let mut shift = 0;
        loop {
            self.read_exact_dec(&mut byte)?;
            len |= ((byte[0] & 0x7f) as u32) << shift;
            if byte[0] & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 35 || len > (1 << 24) {
                return Ok(None);
            }
        }
        if len == 0 {
            return Ok(Some((0, Vec::new())));
        }
        let mut buf = vec![0u8; len as usize];
        self.read_exact_dec(&mut buf)?;
        let packet: Vec<u8> = match self.compression {
            None => buf,
            Some(_) => {
                let mut r = Reader::new(&buf);
                let Some(ulen) = r.varint() else { return Ok(None) };
                if ulen == 0 {
                    buf[r.pos..].to_vec()
                } else {
                    let mut dec = ZlibDecoder::new(&buf[r.pos..]);
                    let mut out = Vec::with_capacity(ulen.max(0) as usize);
                    dec.read_to_end(&mut out)?;
                    out
                }
            }
        };
        let mut r = Reader::new(&packet);
        let id = r.varint().unwrap_or(0);
        Ok(Some((id, packet[r.pos..].to_vec())))
    }
}

/// One non-empty item stack on the wire (vanilla item registry id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotItem {
    pub item: u32,
    pub count: i32,
}

/// Events from the reader thread to the game loop.
pub enum JavaEvent {
    /// Whole-window content (window 0 = player inventory on join).
    InventoryContent { window: i32, slots: Vec<Option<SlotItem>> },
    /// Single-slot update.
    InventorySlot { window: i32, slot: i32, item: Option<SlotItem> },
    /// Server-selected hotbar slot.
    HeldSlot { slot: i16 },
    /// Stack on the mouse cursor.
    CursorItem(Option<SlotItem>),
    /// A tracked Java entity appeared (mobs; item entities arrive as
    /// `ItemEntityData` after their spawn).
    EntitySpawn {
        id: i32,
        type_name: String,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    },
    /// Short-delta movement (1/4096 block units).
    EntityMove { id: i32, dx: i16, dy: i16, dz: i16, yaw: Option<f32>, pitch: Option<f32> },
    /// Absolute entity teleport.
    EntityTeleport { id: i32, x: f64, y: f64, z: f64, yaw: f32, pitch: f32 },
    /// Entities left tracking range / died.
    EntityRemove(Vec<i32>),
    /// Item-entity metadata carried its stack.
    ItemEntityData { id: i32, item: Option<SlotItem> },
    /// Player health/food from the server.
    SetHealth { health: f32, food: i32 },
    Connected,
    /// Java coordinates (y = index - 64).
    Teleport { id: i32, x: f64, y: f64, z: f64, yaw: f32, pitch: f32 },
    /// Server respawned us (clientbound respawn 0x50): leave the death
    /// screen; position/health follow via Teleport/SetHealth.
    Respawn,
    /// Server gamemode from play login (0 survival, 1 creative,
    /// 2 adventure, 3 spectator).
    GameMode(u8),
    /// u16 LE block ids, chunk-volume sized (384*16*16).
    Chunk { cx: i32, cz: i32, bytes: Vec<u8> },
    ForgetChunk { cx: i32, cz: i32 },
    BlockUpdate { x: i32, y: i32, z: i32, block: Block },
    Chat(String),
    Disconnect(String),
}

/// Outbound handle: share with the game loop for movement/edits.
#[derive(Clone)]
pub struct JavaWriter {
    stream: Arc<Mutex<TcpStream>>,
    compression: Arc<AtomicI32>, // -1 = off, else threshold
    cipher: Arc<Mutex<Option<Cfb8>>>,
}

impl JavaWriter {
    pub fn send_raw(&self, id: u8, payload: &[u8]) -> io::Result<()> {
        let threshold = self.compression.load(Ordering::SeqCst);
        let mut frame = build_frame(threshold, id, payload);
        {
            let mut c = self.cipher.lock().unwrap();
            if let Some(cipher) = c.as_mut() {
                cipher.apply(&mut frame);
            }
        }
        let mut s = self.stream.lock().unwrap();
        s.write_all(&frame)
    }
    pub fn move_pos_rot(&self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) {
        let _ = self.send_raw(0x1e, &packet_move_pos_rot(x, y, z, yaw, pitch, on_ground));
    }
    /// Player action (block_dig): action 0 = start destroy, 1 = abort,
    /// 2 = stop destroy (vanilla survival dig sequence).
    pub fn destroy(&self, x: i32, y: i32, z: i32, action: i32, face: i32, seq: i32) {
        let _ = self.send_raw(0x28, &packet_player_action(action, x, y, z, face, seq));
    }
    pub fn place(
        &self, x: i32, y: i32, z: i32, face: i32,
        hx: f64, hy: f64, hz: f64, seq: i32,
    ) {
        let _ = self.send_raw(
            0x3f,
            &packet_use_item_on(0, x, y, z, face, hx, hy, hz, false, seq),
        );
    }
    pub fn chat(&self, text: &str) {
        let _ = self.send_raw(0x08, &packet_chat(text));
    }
    pub fn carried(&self, slot: i16) {
        let _ = self.send_raw(0x34, &packet_set_carried_item(slot));
    }
    pub fn tick_end(&self) {
        let _ = self.send_raw(0x0c, &[]);
    }
    /// Attack an entity (interact + swing).
    pub fn attack(&self, entity_id: i32) {
        let mut out = Vec::new();
        write_varint(&mut out, 1); // interact type: ATTACK
        write_varint(&mut out, entity_id);
        let _ = self.send_raw(0x19, &out);
        let _ = self.send_raw(0x3c, &[]);
    }
    /// Run a chat command (jar `aii`: the 1.21.11 chat_command packet
    /// is just the command string).
    pub fn command(&self, cmd: &str) {
        let mut out = Vec::new();
        write_string(&mut out, cmd);
        let _ = self.send_raw(0x06, &out);
    }
    /// Drop the held item (all = whole stack).
    pub fn drop_item(&self, all: bool) {
        let mut out = Vec::new();
        write_varint(&mut out, if all { 4 } else { 3 });
        out.extend_from_slice(&0i64.to_be_bytes());
        out.push(0);
        write_varint(&mut out, 0);
        let _ = self.send_raw(0x28, &out);
    }
    /// Creative inventory write (keeps the server's held slot in sync
    /// with our selected block).
    pub fn creative_slot(&self, slot: i16, item: u32, count: i32) {
        let mut out = Vec::new();
        out.extend_from_slice(&slot.to_be_bytes());
        write_varint(&mut out, count);
        if count > 0 {
            write_varint(&mut out, item as i32);
            write_varint(&mut out, 0); // added components
            write_varint(&mut out, 0); // removed components
        }
        let _ = self.send_raw(0x37, &out);
    }
    pub fn accept_teleport(&self, id: i32) {
        let mut out = Vec::new();
        write_varint(&mut out, id);
        let _ = self.send_raw(0x00, &out);
    }
    /// Death-screen Respawn: serverbound client_command (0x0b),
    /// action 0 = perform_respawn (jar `aim`/`ain`).
    pub fn perform_respawn(&self) {
        let mut out = Vec::new();
        write_varint(&mut out, 0);
        let _ = self.send_raw(0x0b, &out);
    }
}

/// Listen for a Minecraft LAN announcement (multicast
/// 224.0.2.60:4445 ping: `[MOTD]...[/MOTD][AD]ip:port[/AD]`) and
/// return the advertised address. Used when the address is "auto".
fn discover_lan() -> io::Result<String> {
    use std::net::{Ipv4Addr, UdpSocket};
    let socket = UdpSocket::bind("0.0.0.0:4445")?;
    socket.join_multicast_v4(&Ipv4Addr::new(224, 0, 2, 60), &Ipv4Addr::UNSPECIFIED)?;
    socket.set_read_timeout(Some(std::time::Duration::from_secs(20)))?;
    let mut buf = [0u8; 2048];
    loop {
        let (n, src) = socket.recv_from(&mut buf)?;
        let s = String::from_utf8_lossy(&buf[..n]);
        if let Some(i) = s.find("[AD]") {
            if let Some(j) = s[i + 4..].find("[/AD]") {
                let ad = s[i + 4..i + 4 + j].trim().to_string();
                if !ad.is_empty() {
                    // Vanilla advertises only the port for the
                    // integrated server ("[AD]55918[/AD]"): the host
                    // is the packet source address.
                    let addr = if ad.contains(':') {
                        ad
                    } else {
                        format!("{}:{}", src.ip(), ad)
                    };
                    return Ok(addr);
                }
            }
        }
    }
}

/// Connect (spawns the session thread) and return the outbound handle.
/// `addr` may be "auto" to discover a Java LAN host by multicast.
pub fn spawn(addr: &str, name: &str, tx: mpsc::Sender<JavaEvent>) -> io::Result<JavaWriter> {
    let addr_owned;
    let addr: &str = if addr == "auto" {
        addr_owned = discover_lan()?;
        &addr_owned
    } else {
        addr
    };
    let mut candidates: Vec<std::net::SocketAddr> = addr.to_socket_addrs()?.collect();
    if candidates.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no address"));
    }
    // Loopback fallback (beta.6.19): a discovered LAN announce may
    // carry a VPN/virtual adapter source IP (e.g. 26.x) while the
    // Java server only listens on loopback/a specific NIC. Dialing
    // 127.0.0.1:<same port> second makes same-machine LAN joins work
    // regardless of which interface announced.
    let port0 = candidates[0].port();
    let loopback = std::net::SocketAddr::from(([127, 0, 0, 1], port0));
    if !candidates.contains(&loopback) && !candidates[0].ip().is_loopback() {
        candidates.push(loopback);
    }
    let mut stream = None;
    let mut last_err: Option<io::Error> = None;
    for sa in &candidates {
        match TcpStream::connect_timeout(sa, std::time::Duration::from_secs(6)) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let (stream, host, port) = match stream {
        Some(s) => {
            // The connected candidate is the last tried prefix — recover
            // it from the stream's local/peer addr.
            let peer = s.peer_addr().unwrap_or(candidates[0]);
            (s, peer.ip().to_string(), peer.port())
        }
        None => return Err(last_err.unwrap_or_else(|| {
            io::Error::new(io::ErrorKind::AddrNotAvailable, "no socket address")
        })),
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(60)));
    let writer_stream = Arc::new(Mutex::new(stream.try_clone()?));
    let compression = Arc::new(AtomicI32::new(-1));
    let cipher = Arc::new(Mutex::new(None));
    let w = JavaWriter {
        stream: writer_stream,
        compression: compression.clone(),
        cipher: cipher.clone(),
    };
    let wclone = w.clone();
    let name = name.to_owned();
    std::thread::spawn(move || {
        if let Err(e) = session(stream, wclone, name, tx.clone(), host, port, cipher) {
            // EOF mid-packet is the server closing the socket (kick,
            // world closed, protocol desync) — say so plainly.
            let msg = if e.kind() == io::ErrorKind::UnexpectedEof {
                "o servidor Java fechou a conexão".to_string()
            } else {
                format!("connection error: {e}")
            };
            let _ = tx.send(JavaEvent::Disconnect(msg));
        }
    });
    Ok(w)
}

fn session(
    mut stream: TcpStream,
    w: JavaWriter,
    name: String,
    tx: mpsc::Sender<JavaEvent>,
    host: String,
    port: u16,
    write_cipher: Arc<Mutex<Option<Cfb8>>>,
) -> io::Result<()> {
    let disconnect = |tx: &mpsc::Sender<JavaEvent>, msg: String| {
        let _ = tx.send(JavaEvent::Disconnect(msg));
    };
    let mut wire = Wire::new(stream.try_clone()?);
    // Handshake (login) + hello.
    {
        let mut out = Vec::new();
        write_varint(&mut out, crate::javaproto::PROTOCOL_VERSION);
        write_string(&mut out, &host);
        out.extend_from_slice(&port.to_be_bytes());
        write_varint(&mut out, 2);
        crate::javaproto::send_framed(&w.stream, 0x00, &out)?;
    }
    {
        let mut out = Vec::new();
        write_string(&mut out, &name);
        out.extend_from_slice(&offline_uuid_bytes(&name));
        w.send_raw(0x00, &out)?;
    }
    // Login: expect login_finished (0x02); compression (0x03) and the
    // encryption request (0x01) can arrive first.
    let mut finished = false;
    while !finished {
        let Some((pid, payload)) = wire.read_packet()? else {
            disconnect(&tx, "server closed during login".into());
            return Ok(());
        };
        match pid {
            0x03 => {
                let mut r = Reader::new(&payload);
                if let Some(thr) = r.varint() {
                    wire.compression = Some(thr);
                    w.compression.store(thr, Ordering::SeqCst);
                }
            }
            0x02 => finished = true,
            0x00 => {
                let text = component_text(&payload);
                disconnect(&tx, format!("login disconnect: {text}"));
                return Ok(());
            }
            0x01 => {
                // Encryption request: serverId, public key, verify
                // token, shouldAuthenticate. LAN worlds DO request
                // encryption (key exchange only; no Mojang session
                // check offline).
                let mut r = Reader::new(&payload);
                let _server_id = r.string();
                let Some(klen) = r.varint() else { return Ok(()) };
                let Some(key) = r.bytes(klen.max(0) as usize) else { return Ok(()) };
                let Some(tlen) = r.varint() else { return Ok(()) };
                let Some(token) = r.bytes(tlen.max(0) as usize) else { return Ok(()) };
                let secret = random_secret(port);
                let mut state = (secret[0] as u64) << 8 | secret[1] as u64;
                let mut rnd = || {
                    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                    let mut z = state;
                    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                    ((z ^ (z >> 27)) >> 11) as u8
                };
                let Some(enc_secret) = rsa_encrypt(key, &secret, &mut rnd) else {
                    disconnect(&tx, "RSA key parse failed".into());
                    return Ok(());
                };
                let Some(enc_token) = rsa_encrypt(key, token, &mut rnd) else {
                    disconnect(&tx, "RSA token encrypt failed".into());
                    return Ok(());
                };
                let mut out = Vec::new();
                write_varint(&mut out, enc_secret.len() as i32);
                out.extend_from_slice(&enc_secret);
                write_varint(&mut out, enc_token.len() as i32);
                out.extend_from_slice(&enc_token);
                // The response itself is sent in plaintext, then both
                // directions switch to AES/CFB8.
                w.send_raw(0x01, &out)?;
                wire.read_cipher = Some(Cfb8::new(&secret, true));
                *write_cipher.lock().unwrap() = Some(Cfb8::new(&secret, false));
            }
            _ => {}
        }
    }
    w.send_raw(0x03, &[])?; // login acknowledged

    // Configuration: client_information, then drive until finish.
    {
        let mut out = Vec::new();
        write_string(&mut out, "en_us");
        write_varint(&mut out, 4); // view distance (byte-sized varint)
        write_varint(&mut out, 0); // chat visibility full
        out.push(1); // chat colors
        write_varint(&mut out, 0x7f); // skin parts
        write_varint(&mut out, 1); // main hand right
        out.push(0); // text filtering
        out.push(1); // allow server listings
        write_varint(&mut out, 0); // particles all
        w.send_raw(0x00, &out)?;
    }
    let mut biome_order: Vec<String> = Vec::new();
    loop {
        let Some((pid, payload)) = wire.read_packet()? else {
            disconnect(&tx, "server closed during configuration".into());
            return Ok(());
        };
        match pid {
            0x03 => break, // finish_configuration
            0x02 => {
                let text = component_text(&payload);
                disconnect(&tx, format!("configuration disconnect: {text}"));
                return Ok(());
            }
            0x07 => {
                // registry_data: record biome order (informational).
                let mut r = Reader::new(&payload);
                if let Some(reg) = r.string() {
                    if reg == "minecraft:worldgen/biome" {
                        if let Some(n) = r.varint() {
                            for _ in 0..n {
                                match r.string() {
                                    Some(id) => biome_order.push(id),
                                    None => break,
                                }
                                let _ = r.u8();
                            }
                        }
                    }
                }
            }
            0x0e => {
                // select_known_packs: entries are (namespace, id,
                // version) triples (jar `bag`); echo every pack the
                // server listed as known.
                let mut r = Reader::new(&payload);
                let mut packs = Vec::new();
                if let Some(n) = r.varint() {
                    for _ in 0..n {
                        match (r.string(), r.string(), r.string()) {
                            (Some(ns), Some(id), Some(ver)) => packs.push((ns, id, ver)),
                            _ => break,
                        }
                    }
                }
                let mut out = Vec::new();
                write_varint(&mut out, packs.len() as i32);
                for (ns, id, ver) in &packs {
                    write_string(&mut out, ns);
                    write_string(&mut out, id);
                    write_string(&mut out, ver);
                }
                w.send_raw(0x07, &out)?;
            }
            0x13 => {
                w.send_raw(0x09, &[])?; // accept code of conduct
            }
            0x04 => {
                // keep_alive (config): echo as 0x04.
                w.send_raw(0x04, &payload)?;
            }
            0x05 => {
                w.send_raw(0x05, &payload)?; // pong echo
            }
            _ => {}
        }
    }
    w.send_raw(0x03, &[])?; // finish_configuration ack
    let _ = tx.send(JavaEvent::Connected);

    // Play loop.
    let mut player_loaded_sent = false;
    // uuid -> name from player_info_update (for player_chat rendering).
    let mut player_names: std::collections::HashMap<[u8; 16], String> =
        std::collections::HashMap::new();
    loop {
        let Some((pid, payload)) = wire.read_packet()? else {
            disconnect(&tx, "server closed the connection".into());
            return Ok(());
        };
        match pid {
            0x46 => {
                // player_position
                let mut r = Reader::new(&payload);
                let tid = r.varint().unwrap_or(0);
                let (x, y, z, dx, dy, dz, yaw, pitch) = (
                    r.f64(), r.f64(), r.f64(), r.f64(), r.f64(), r.f64(), r.f32(), r.f32(),
                );
                if let (Some(x), Some(y), Some(z), Some(yaw), Some(pitch)) = (x, y, z, yaw, pitch) {
                    let _ = (dx, dy, dz);
                    let _ = tx.send(JavaEvent::Teleport { id: tid, x, y, z, yaw, pitch });
                }
            }
            0x30 => {
                // play login: extract gamemode (0 survival, 1 creative,
                // 2 adventure, 3 spectator). Layout: entityId i32,
                // hardcore u8, dimensions (varint count + strings),
                // maxPlayers/viewDist/simDist varints, 3 bools,
                // dimensionType varint, dimensionName string,
                // hashedSeed i64, gamemode u8, previousGamemode u8.
                let mut r = Reader::new(&payload);
                let _eid = r.i32_be();
                let _hardcore = r.u8();
                let mut gamemode: Option<u8> = None;
                if let Some(n) = r.varint() {
                    let mut ok = n >= 0;
                    for _ in 0..n.max(0) {
                        if r.string().is_none() {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        let _max = r.varint();
                        let _vd = r.varint();
                        let _sd = r.varint();
                        let _rd = r.u8();
                        let _sd2 = r.u8();
                        let _lc = r.u8();
                        let _dt = r.varint();
                        let _dn = r.string();
                        let _seed = r.i64();
                        gamemode = r.u8();
                    }
                }
                if let Some(g) = gamemode {
                    let _ = tx.send(JavaEvent::GameMode(g));
                }
            }
            0x44 => {
                // player_info_update: action bitflags u8, entry count
                // varint; per entry uuid + (add_player: name + props).
                // Only the name map is kept (chat sender rendering).
                let mut r = Reader::new(&payload);
                if let (Some(actions), Some(n)) = (r.u8(), r.varint()) {
                    for _ in 0..n.max(0) {
                        let Some(uuid) = r.bytes(16) else { break };
                        let uuid: [u8; 16] = uuid.try_into().unwrap_or([0; 16]);
                        if actions & 0x01 != 0 {
                            let name = r.string();
                            if let Some(nprops) = r.varint() {
                                for _ in 0..nprops.max(0) {
                                    let _pn = r.string();
                                    let _pv = r.string();
                                    if r.u8().unwrap_or(0) != 0 {
                                        let _sig = r.string();
                                    }
                                }
                            }
                            if let Some(name) = name {
                                player_names.insert(uuid, name);
                            }
                        }
                        if actions & 0x02 != 0 {
                            // chat session: expiry i64, pubkey bytes
                            // (varint len), signature bytes (varint len).
                            let _ = r.i64();
                            if let Some(k) = r.varint() {
                                let _ = r.bytes(k.max(0) as usize);
                            }
                            if let Some(s) = r.varint() {
                                let _ = r.bytes(s.max(0) as usize);
                            }
                        }
                        if actions & 0x04 != 0 {
                            let _ = r.varint();
                        }
                        if actions & 0x08 != 0 {
                            let _ = r.u8();
                        }
                        if actions & 0x10 != 0 {
                            let _ = r.varint();
                        }
                        if actions & 0x20 != 0 {
                            if r.u8().unwrap_or(0) != 0 {
                                skip_nbt_tag(&mut r);
                            }
                        }
                        if actions & 0x40 != 0 {
                            let _ = r.u8();
                        }
                        if actions & 0x80 != 0 {
                            let _ = r.varint();
                        }
                    }
                }
            }
            0x50 => {
                // respawn (SpawnInfo + data-kept byte): fields unused;
                // teleport + health follow in their own packets.
                let _ = tx.send(JavaEvent::Respawn);
            }
            0x2c => {
                if let Some((cx, cz, bytes)) = decode_chunk(&payload) {
                    let _ = tx.send(JavaEvent::Chunk { cx, cz, bytes });
                }
            }
            0x25 => {
                let mut r = Reader::new(&payload);
                if let (Some(cx), Some(cz)) = (r.i32_be(), r.i32_be()) {
                    let _ = tx.send(JavaEvent::ForgetChunk { cx, cz });
                }
            }
            0x08 => {
                let mut r = Reader::new(&payload);
                if let Some(pv) = r.i64() {
                    let (x, y, z) = decode_block_pos(pv);
                    let st = r.varint().unwrap_or(0) as u32;
                    let _ = tx.send(JavaEvent::BlockUpdate {
                        x, y, z,
                        block: block_from_vanilla_state(st),
                    });
                }
            }
            0x52 => {
                // section_blocks_update
                let mut r = Reader::new(&payload);
                if let (Some(cx), Some(cz), Some(sec_y)) = (r.i32_be(), r.i32_be(), r.i16()) {
                    let base_y = sec_y as i32 * 16;
                    if let Some(n) = r.varint() {
                        for _ in 0..n {
                            let Some(packed) = r.varint() else { break };
                            let Some(st) = r.varint() else { break };
                            let lx = packed & 15;
                            let lz = (packed >> 4) & 15;
                            let ly = (packed >> 8) & 15;
                            let _ = tx.send(JavaEvent::BlockUpdate {
                                x: cx * 16 + lx,
                                y: base_y + ly,
                                z: cz * 16 + lz,
                                block: block_from_vanilla_state(st as u32),
                            });
                        }
                    }
                }
            }
            0x0b => {
                // chunk_batch_finished: ack with a healthy rate.
                let mut out = Vec::new();
                out.extend_from_slice(&20.0f32.to_be_bytes());
                let _ = w.send_raw(0x0a, &out);
                if !player_loaded_sent {
                    player_loaded_sent = true;
                    let _ = w.send_raw(0x2b, &[]); // player_loaded
                }
            }
            0x2b => {
                // keep_alive
                let mut r = Reader::new(&payload);
                if let Some(v) = r.i64() {
                    let _ = w.send_raw(0x1b, &packet_keep_alive_resp(v));
                }
            }
            0x3b => {
                let mut r = Reader::new(&payload);
                if let Some(v) = r.i64() {
                    let _ = w.send_raw(0x2c, &packet_pong(v));
                }
            }
            0x77 => {
                let text = component_text(&payload);
                if !text.is_empty() {
                    let _ = tx.send(JavaEvent::Chat(text));
                }
            }
            0x3f => {
                // player_chat: globalIndex varint, sender uuid, index
                // varint, signature option (bool + 256B), message
                // string, timestamp i64, salt i64, previousMessages
                // bitset, unsignedContent option, filterType, type...
                // We only need sender + plain message.
                let mut r = Reader::new(&payload);
                let _global = r.varint();
                let uuid_b = r.bytes(16).map(|b| <[u8; 16]>::try_from(b).unwrap_or([0; 16]));
                let _index = r.varint();
                if r.u8().unwrap_or(0) != 0 {
                    let _ = r.bytes(256);
                }
                if let Some(msg) = r.string() {
                    let name = uuid_b
                        .and_then(|u| player_names.get(&u).cloned())
                        .unwrap_or_else(|| "Player".to_string());
                    let _ = tx.send(JavaEvent::Chat(format!("<{name}> {msg}")));
                }
            }
            0x20 => {
                let text = component_text(&payload);
                disconnect(&tx, format!("disconnected: {text}"));
                return Ok(());
            }
            0x74 => {
                disconnect(&tx, "server requested re-configuration (unsupported)".into());
                return Ok(());
            }
            0x12 => {
                // container_set_content: window, state, slots, carried.
                let mut r = Reader::new(&payload);
                if let Some(window) = r.varint() {
                    let _state = r.varint();
                    if let Some(n) = r.varint() {
                        let mut slots = Vec::with_capacity(n.max(0) as usize);
                        for _ in 0..n {
                            slots.push(read_slot(&mut r));
                        }
                        let _ = tx.send(JavaEvent::InventoryContent { window, slots });
                    }
                }
            }
            0x14 => {
                // container_set_slot: window byte, state, slot short, stack.
                let mut r = Reader::new(&payload);
                let window = r.u8().unwrap_or(0) as i32;
                let _state = r.varint();
                if let Some(slot) = r.i16() {
                    let item = read_slot(&mut r);
                    let _ = tx.send(JavaEvent::InventorySlot {
                        window,
                        slot: slot as i32,
                        item,
                    });
                }
            }
            0x67 => {
                let mut r = Reader::new(&payload);
                if let Some(slot) = r.varint() {
                    let _ = tx.send(JavaEvent::HeldSlot { slot: slot as i16 });
                }
            }
            0x5e => {
                let mut r = Reader::new(&payload);
                let item = read_slot(&mut r);
                let _ = tx.send(JavaEvent::CursorItem(item));
            }
            0x6a => {
                // set_player_inventory: slots list + carried.
                let mut r = Reader::new(&payload);
                if let Some(n) = r.varint() {
                    let mut slots = Vec::with_capacity(n.max(0) as usize);
                    for _ in 0..n {
                        slots.push(read_slot(&mut r));
                    }
                    let _ = tx.send(JavaEvent::InventoryContent { window: 0, slots });
                }
            }
            0x66 => {
                let mut r = Reader::new(&payload);
                if let Some(health) = r.f32() {
                    let food = r.varint().unwrap_or(20);
                    let _ = tx.send(JavaEvent::SetHealth { health, food });
                }
            }
            0x01 => {
                // add_entity: id, uuid, type, pos, pitch, yaw, head yaw,
                // data, velocity.
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    let _uuid = r.bytes(16);
                    if let Some(type_id) = r.varint() {
                        if let (Some(x), Some(y), Some(z), Some(pitch), Some(yaw)) =
                            (r.f64(), r.f64(), r.f64(), r.f32(), r.f32())
                        {
                            let _head_yaw = r.f32();
                            let _data = r.varint();
                            let type_name = crate::javaproto_data::entity_type_name(type_id as u32);
                            let _ = tx.send(JavaEvent::EntitySpawn {
                                id,
                                type_name,
                                x,
                                y,
                                z,
                                yaw,
                                pitch,
                            });
                        }
                    }
                }
            }
            0x4b => {
                let mut r = Reader::new(&payload);
                let mut ids = Vec::new();
                while let Some(id) = r.varint() {
                    ids.push(id);
                }
                let _ = tx.send(JavaEvent::EntityRemove(ids));
            }
            0x23 => {
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    if let (Some(x), Some(y), Some(z)) = (r.f64(), r.f64(), r.f64()) {
                        let _ = (r.f64(), r.f64(), r.f64());
                        let yaw = r.f32().unwrap_or(0.0);
                        let pitch = r.f32().unwrap_or(0.0);
                        let _ = tx.send(JavaEvent::EntityTeleport { id, x, y, z, yaw, pitch });
                    }
                }
            }
            0x33 => {
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    if let (Some(dx), Some(dy), Some(dz)) = (r.i16(), r.i16(), r.i16()) {
                        let _ = tx.send(JavaEvent::EntityMove { id, dx, dy, dz, yaw: None, pitch: None });
                    }
                }
            }
            0x34 => {
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    if let (Some(dx), Some(dy), Some(dz)) = (r.i16(), r.i16(), r.i16()) {
                        let yaw = r.f32();
                        let pitch = r.f32();
                        let _ = tx.send(JavaEvent::EntityMove { id, dx, dy, dz, yaw, pitch });
                    }
                }
            }
            0x36 => {
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    let yaw = r.f32();
                    let pitch = r.f32();
                    let _ = tx.send(JavaEvent::EntityMove { id, dx: 0, dy: 0, dz: 0, yaw, pitch });
                }
            }
            0x7b => {
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    if let (Some(x), Some(y), Some(z)) = (r.f64(), r.f64(), r.f64()) {
                        let _ = (r.f64(), r.f64(), r.f64());
                        let yaw = r.f32().unwrap_or(0.0);
                        let pitch = r.f32().unwrap_or(0.0);
                        let _ = tx.send(JavaEvent::EntityTeleport { id, x, y, z, yaw, pitch });
                    }
                }
            }
            0x61 => {
                // set_entity_data: id + metadata entries; only the item
                // stack (index 8) is decoded.
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    let mut item = None;
                    loop {
                        let Some(header) = r.u8() else { break };
                        let index = header & 0x1f;
                        let ty = r.varint().unwrap_or(0);
                        if index == 8 && ty == 7 {
                            item = read_slot(&mut r);
                        } else if !skip_metadata_value(&mut r, ty) {
                            break;
                        }
                        if header & 0x80 == 0 {
                            break;
                        }
                    }
                    if item.is_some() {
                        let _ = tx.send(JavaEvent::ItemEntityData { id, item });
                    }
                }
            }
            0x7a => {
                // take_item_entity: item entity id, collector, count.
                let mut r = Reader::new(&payload);
                if let Some(id) = r.varint() {
                    let _ = tx.send(JavaEvent::EntityRemove(vec![id]));
                }
            }
            _ => {}
        }
    }
}

/// Skip one entity-metadata value by serializer type id (jar
/// EntityDataSerializers registry order). Only the common scalar types
/// are needed; unknown types end the metadata parse.
fn skip_metadata_value(r: &mut Reader, ty: i32) -> bool {
    match ty {
        0 => { r.bytes(1); true } // byte
        1 => { r.varint(); true } // int
        2 => { r.bytes(8); true } // long
        3 => { r.bytes(4); true } // float
        4 => { r.bytes(8); true } // double
        5 => { r.varint(); true } // string
        6 => { r.varint(); r.varint(); true } // component (nbt-ish: skip lenient)
        7 => { read_slot(r); true } // item stack
        8 => { r.bytes(1); true } // boolean
        9 => { r.bytes(12); true } // rotation (3 floats)
        10 => { r.varint(); true } // block pos
        11 => { r.varint(); true } // optional block pos
        12 => { r.varint(); true } // direction
        13 => { r.varint(); true } // optional living entity ref
        14 => { r.varint(); true } // block state
        15 => { r.varint(); true } // optional block state
        16 => { skip_nbt_tag(r); true } // particle (inline)
        17 => { r.varint(); true } // particles
        18 => { r.varint(); r.varint(); r.varint(); true } // villager data
        19 => { r.varint(); true } // optional unsigned int
        20 => { r.varint(); true } // pose
        21 => { r.varint(); true } // cat variant
        22 => { r.varint(); true } // cow variant
        23 => { r.varint(); true } // wolf variant
        24 => { r.varint(); true } // frog variant
        25 => { r.varint(); true } // pig variant
        26 => { r.varint(); true } // chicken variant
        27 => { r.varint(); true } // zombie nautilus variant
        28 => { r.varint(); true } // wolf sound variant
        29 => { r.varint(); true } // painting variant
        30 => { r.varint(); true } // sniffer state
        31 => { r.bytes(3); true } // vector3 (floats)
        32 => { r.bytes(4); true } // quaternion
        _ => false,
    }
}

/// Forever LAN listener for the menu server list: every Java LAN
    /// announcement (MOTD + advertised address) is forwarded. Exits
    /// silently if the multicast bind is unavailable.
    pub fn discover_lan_forever(tx: mpsc::Sender<(String, String)>) {
        use std::net::{Ipv4Addr, UdpSocket};
        let Ok(socket) = UdpSocket::bind("0.0.0.0:4445") else { return };
        if socket
            .join_multicast_v4(&Ipv4Addr::new(224, 0, 2, 60), &Ipv4Addr::UNSPECIFIED)
            .is_err()
        {
            return;
        }
        let mut buf = [0u8; 2048];
        loop {
            let Ok((n, src)) = socket.recv_from(&mut buf) else { return };
            let s = String::from_utf8_lossy(&buf[..n]);
            let Some(ai) = s.find("[AD]") else { continue };
            let Some(aj) = s[ai + 4..].find("[/AD]") else { continue };
            let ad = s[ai + 4..ai + 4 + aj].trim().to_string();
            if ad.is_empty() {
                continue;
            }
            let addr = if ad.contains(':') {
                ad
            } else {
                match src.ip() {
                    std::net::IpAddr::V4(v4) => format!("{v4}:{ad}"),
                    std::net::IpAddr::V6(v6) => format!("[{v6}]:{ad}"),
                }
            };
            let motd = s
                .strip_prefix("[MOTD]")
                .and_then(|r| r.split("[/MOTD]").next())
                .unwrap_or("Minecraft LAN")
                .to_string();
            if tx.send((motd, addr)).is_err() {
                return;
            }
        }
    }

/// One slot (jar `dlt.h`): VarInt count (0 = empty), then item id and
/// the data-component patch (added/removed counts + added NBT), which
/// is skipped (we only need id+count).
fn read_slot(r: &mut Reader) -> Option<SlotItem> {
    let count = r.varint()?;
    if count <= 0 {
        return None;
    }
    let item = r.varint()? as u32;
    let added = r.varint().unwrap_or(0);
    let _removed = r.varint().unwrap_or(0);
    if added > 0 {
        skip_nbt_tag(r);
    }
    Some(SlotItem { item, count })
}

fn decode_block_pos(v: i64) -> (i32, i32, i32) {
    let x = ((v >> 38) as i32) << 6 >> 6;
    let z = (((v >> 12) & 0x3ff_ffff) as i32) << 6 >> 6;
    let y = ((v & 0xfff) as i32) << 20 >> 20;
    (x, y, z)
}

/// Non-straddling unpacking (jar `SimpleBitStorage`): 64 / bits
/// values per long, each value fully inside one long.
fn unpack_longs(longs: &[i64], bits: u32, count: usize) -> Vec<u32> {
    if bits == 0 {
        return Vec::new();
    }
    let per_long = (64 / bits) as usize;
    let mask: u64 = if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let word = i / per_long;
        let off = ((i % per_long) as u32) * bits;
        let v = ((longs.get(word).copied().unwrap_or(0) as u64) >> off) & mask;
        out.push(v as u32);
    }
    out
}

/// Palette-container data: no longs count on the wire (beta.6.18) —
/// derived as ceil(count / (64/bits)), matching the vanilla capture.
/// (Heightmaps are the exception: their `long[]` codec carries a
/// varint count, handled in `decode_chunk`.)
fn read_packed(r: &mut Reader, bits: u32, count: usize) -> Vec<u32> {
    if bits == 0 {
        return Vec::new();
    }
    let per_long = (64 / bits) as usize;
    let n = count.div_ceil(per_long);
    let mut longs = Vec::with_capacity(n);
    for _ in 0..n {
        match r.i64() {
            Some(v) => longs.push(v),
            None => break,
        }
    }
    unpack_longs(&longs, bits, count)
}

/// Decode one palette container into `count` ids (global state ids for
/// blocks; registry indices for biomes, discarded by caller).
fn decode_container(r: &mut Reader, count: usize, direct_min_bits: u32) -> Option<Vec<u32>> {
    let bits = r.u8()? as u32;
    if bits == 0 {
        let single = r.varint()? as u32;
        return Some(vec![single; count]);
    }
    if bits < direct_min_bits {
        let n = r.varint()?;
        if n <= 0 || n > 4096 {
            return None;
        }
        let mut palette = Vec::with_capacity(n as usize);
        for _ in 0..n {
            palette.push(r.varint()? as u32);
        }
        let idxs = read_packed(r, bits, count);
        if idxs.len() < count {
            return None;
        }
        return Some(
            idxs.iter()
                .map(|&i| palette.get(i as usize).copied().unwrap_or(0))
                .collect(),
        );
    }
    Some(read_packed(r, bits, count))
}

fn decode_chunk(payload: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    let mut r = Reader::new(payload);
    let cx = r.i32_be()?;
    let cz = r.i32_be()?;
    // Heightmaps map (skip).
    let nmaps = r.varint()?;
    for _ in 0..nmaps {
        let _key = r.varint()?;
        let nlongs = r.varint()?;
        for _ in 0..nlongs {
            r.i64()?;
        }
    }
    let blob_len = r.varint()? as usize;
    let blob = r.bytes(blob_len)?.to_vec();
    let mut br = Reader::new(&blob);
    let mut bytes: Vec<u8> = Vec::with_capacity(2 * 16 * 384 * 16);
    for _sec in 0..24 {
        let _non_air = br.bytes(2)?;
        let cells = decode_container(&mut br, 4096, 9)?;
        let _biomes = decode_container(&mut br, 64, 4)?;
        for &st in &cells {
            let b = block_from_vanilla_state(st);
            bytes.extend_from_slice(&b.id().to_le_bytes());
        }
    }
    if bytes.len() != 2 * 16 * 384 * 16 {
        return None;
    }
    // Block entities: count + entries (skip NBTs).
    let nbe = r.varint().unwrap_or(0);
    for _ in 0..nbe {
        let _ = r.u8();
        let _ = r.varint();
        let _ = r.varint();
        if r.u8().unwrap_or(0) != 0 {
            skip_nbt_tag(&mut r);
        }
    }
    Some((cx, cz, bytes))
}

/// Skip one NBT tag payload (the type byte is consumed by caller for
/// compound contents; here the full tag incl. type byte is read).
fn skip_nbt_tag(r: &mut Reader) {
    let Some(t) = r.u8() else { return };
    skip_nbt_payload(r, t);
}

fn skip_nbt_payload(r: &mut Reader, t: u8) {
    match t {
        1 => { r.bytes(1); }
        2 => { r.bytes(2); }
        3 => { r.bytes(4); }
        4 => { r.bytes(8); }
        5 => { r.bytes(4); }
        6 => { r.bytes(8); }
        7 => {
            if let Some(n) = r.i32_be() {
                if n >= 0 { r.bytes(n as usize); }
            }
        }
        8 => {
            if let Some(n) = r.u16_be() {
                r.bytes(n as usize);
            }
        }
        9 => {
            if let (Some(et), Some(n)) = (r.u8(), r.i32_be()) {
                for _ in 0..n.max(0) {
                    skip_nbt_payload(r, et);
                }
            }
        }
        10 => {
            loop {
                let Some(nt) = r.u8() else { return };
                if nt == 0 { return; }
                let Some(nl) = r.u16_be() else { return };
                if r.bytes(nl as usize).is_none() { return; }
                skip_nbt_payload(r, nt);
            }
        }
        11 => {
            if let Some(n) = r.i32_be() {
                if n >= 0 { r.bytes(4 * n as usize); }
            }
        }
        12 => {
            if let Some(n) = r.i32_be() {
                if n >= 0 { r.bytes(8 * n as usize); }
            }
        }
        _ => {}
    }
}

/// Extract a plain-text approximation from a component NBT at the
/// first tag in `payload` (finds "text" strings anywhere in the tree,
/// plus string-form roots). Good enough for disconnect/chat lines.
pub fn component_text(payload: &[u8]) -> String {
    let mut r = Reader::new(payload);
    let Some(t) = r.u8() else {
        return String::new();
    };
    render_component(&mut r, t).chars().take(512).collect()
}

fn render_component(r: &mut Reader, t: u8) -> String {
    match t {
        8 => {
            let Some(n) = r.u16_be() else { return String::new() };
            match r.bytes(n as usize) {
                Some(b) => String::from_utf8_lossy(b).into_owned(),
                None => String::new(),
            }
        }
        9 => {
            let (Some(et), Some(n)) = (r.u8(), r.i32_be()) else {
                return String::new();
            };
            let mut out = String::new();
            for _ in 0..n.max(0) {
                out.push_str(&render_component(r, et));
            }
            out
        }
        10 => {
            let mut text: Option<String> = None;
            let mut translate: Option<String> = None;
            let mut with_args: Vec<String> = Vec::new();
            let mut extra = String::new();
            loop {
                let Some(nt) = r.u8() else { break };
                if nt == 0 { break; }
                let Some(nl) = r.u16_be() else { break };
                let name = match r.bytes(nl as usize) {
                    Some(b) => String::from_utf8_lossy(b).into_owned(),
                    None => break,
                };
                match (name.as_str(), nt) {
                    ("text", 8) => text = Some(render_component(r, 8)),
                    ("translate", 8) => translate = Some(render_component(r, 8)),
                    ("with", 9) => {
                        let (Some(et), Some(n)) = (r.u8(), r.i32_be()) else { break };
                        for _ in 0..n.max(0) {
                            with_args.push(render_component(r, et));
                        }
                    }
                    ("extra", 9) => {
                        let (Some(et), Some(n)) = (r.u8(), r.i32_be()) else { break };
                        for _ in 0..n.max(0) {
                            extra.push_str(&render_component(r, et));
                        }
                    }
                    _ => skip_nbt_payload(r, nt),
                }
            }
            let base = match translate {
                Some(key) => {
                    // %s substitution (vanilla translation format is
                    // %-style for the chat keys we care about, e.g.
                    // chat.type.text = "<%s> %s").
                    if key.contains("%s") {
                        let mut out = String::new();
                        let mut rest = key.as_str();
                        let mut args = with_args.iter();
                        while let Some(pos) = rest.find("%s") {
                            out.push_str(&rest[..pos]);
                            match args.next() {
                                Some(a) => out.push_str(a),
                                None => out.push_str("%s"),
                            }
                            rest = &rest[pos + 2..];
                        }
                        out.push_str(rest);
                        out
                    } else if !with_args.is_empty() {
                        with_args.join(" ")
                    } else {
                        key
                    }
                }
                None => text.unwrap_or_default(),
            };
            format!("{base}{extra}")
        }
        _ => {
            skip_nbt_payload(r, t);
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_joins_voxel_server_and_gets_chunks() {
        use std::time::Duration;
        // Free port for the in-process server.
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let p = l.local_addr().unwrap().port();
            drop(l);
            p
        };
        std::thread::spawn(move || {
            let _ = crate::javaproto::run_server(1337, port, 1);
        });
        std::thread::sleep(Duration::from_millis(300));
        let (tx, rx) = std::sync::mpsc::channel();
        let writer = spawn(&format!("127.0.0.1:{port}"), "Tester", tx).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(180);
        let (mut connected, mut teleported, mut chunks, mut stone_seen) = (false, false, 0, false);
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(JavaEvent::Connected) => connected = true,
                Ok(JavaEvent::Teleport { .. }) => teleported = true,
                Ok(JavaEvent::Chunk { bytes, .. }) => {
                    chunks += 1;
                    let stone = Block::Stone.id().to_le_bytes();
                    if bytes.windows(2).any(|w| w == stone) {
                        stone_seen = true;
                    }
                    if chunks >= 9 && connected && teleported {
                        break;
                    }
                }
                Ok(JavaEvent::Disconnect(m)) => panic!("disconnected: {m}"),
                Ok(_) => {}
                Err(_) => panic!("timeout waiting for java events"),
            }
        }
        assert!(connected, "Connected event");
        assert!(teleported, "Teleport event");
        assert!(chunks >= 9, "expected >=9 chunks, got {chunks}");
        assert!(stone_seen, "stone present in decoded chunks");
        // Outbound still works (destroy at origin sends without panic).
        writer.destroy(0, 60, 0, 0, 1, 1);
        writer.chat("hello from test");
    }

    #[test]
    fn unpack_roundtrip() {
        // values [5, 17, 0, 255] at 8 bits: longs little-endian bit order
        let longs = [0xFF00_11u64 as i64 ^ 0x05];
        let _ = longs; // (hand-checked below via decode_container path instead)
        let vals = unpack_longs(&[0x0000_0000_0011_0205u64 as i64], 8, 4);
        assert_eq!(vals, vec![5, 2, 17, 0]);
    }
}
