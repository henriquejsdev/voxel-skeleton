//! Java Edition protocol server (beta.6.5): a vanilla 1.21.11
//! (protocol 774) client can log into this process and see the
//! Rust-generated world. Packet IDs and codecs transcribed from the
//! 1.21.11 client jar (CFR): handshake/status/login builders
//! (akk/alu/akv), common (abu) + configuration (aco/acp) + play
//! (ahz/aia) packet tables, chunk/light codecs (aer/aeq/aev).
//!
//! Scope (MVP): offline-mode login (no encryption/auth), minimal
//! configuration sync (datapack registries from `javaproto_data`,
//! vanilla feature flag, no tags/select-known-packs packets), play
//! login + position + chunk streaming around the player, creative
//! instant break/place with block-update broadcast, movement and
//! chat relay, keep-alives. The world is the same seeded
//! deterministic `World` the game uses; edits apply to it live.
//! Compression is never enabled.

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::block::Block;
use crate::javaproto_data::{SYNCED_REGISTRIES, SYNCED_TAGS, VANILLA_BLOCK_RANGES, VANILLA_STATE_BY_BLOCK_ID};
use crate::world::{World, CHUNK_X, CHUNK_Y, SEA_LEVEL};

pub const PROTOCOL_VERSION: i32 = 774;
pub const DEFAULT_PORT: u16 = 25565;

// Packet IDs (builder registration order, jar classes noted above).
mod id {
    // status clientbound
    pub const STATUS_RESPONSE: u8 = 0x00;
    pub const PONG_RESPONSE: u8 = 0x01;
    // login clientbound
    pub const LOGIN_DISCONNECT: u8 = 0x00;
    pub const LOGIN_FINISHED: u8 = 0x02;
    // login serverbound
    pub const LOGIN_HELLO: u8 = 0x00;
    pub const LOGIN_ACKNOWLEDGED: u8 = 0x03;
    // configuration clientbound
    pub const CFG_DISCONNECT: u8 = 0x02;
    pub const CFG_FINISH: u8 = 0x03;
    pub const CFG_KEEP_ALIVE: u8 = 0x04;
    pub const CFG_REGISTRY_DATA: u8 = 0x07;
    pub const CFG_UPDATE_FEATURES: u8 = 0x0c;
    pub const CFG_UPDATE_TAGS: u8 = 0x0d;
    // configuration serverbound
    pub const CFG_S_FINISH: u8 = 0x03;
    // play clientbound
    pub const PB_BLOCK_CHANGED_ACK: u8 = 0x04;
    pub const PB_BLOCK_UPDATE: u8 = 0x08;
    pub const PB_CHUNK_BATCH_FINISHED: u8 = 0x0b;
    pub const PB_CHUNK_BATCH_START: u8 = 0x0c;
    pub const PB_KEEP_ALIVE: u8 = 0x2b;
    pub const PB_PING: u8 = 0x3b;
    pub const PB_CHUNK: u8 = 0x2c;
    pub const PB_LOGIN: u8 = 0x30;
    pub const PB_PLAYER_INFO_UPDATE: u8 = 0x44;
    pub const PB_PLAYER_POSITION: u8 = 0x46;
    pub const PB_FORGET_CHUNK: u8 = 0x25;
    pub const PB_SET_HEALTH: u8 = 0x66;
    /// clientbound respawn (`afy` = SpawnInfo + data-kept byte).
    pub const PB_RESPAWN: u8 = 0x50;
    pub const PB_SET_HELD_SLOT: u8 = 0x67;
    pub const PB_CACHE_CENTER: u8 = 0x5c;
    pub const PB_CACHE_RADIUS: u8 = 0x5d;
    pub const PB_SYSTEM_CHAT: u8 = 0x77;
    // play serverbound
    pub const PS_MOVE_POS: u8 = 0x1d;
    pub const PS_MOVE_POS_ROT: u8 = 0x1e;
    pub const PS_MOVE_ROT: u8 = 0x1f;
    pub const PS_PLAYER_ACTION: u8 = 0x28;
    pub const PS_CHAT: u8 = 0x08;
    pub const PS_CHAT_COMMAND: u8 = 0x06;
    pub const PS_SET_CARRIED_ITEM: u8 = 0x34;
    pub const PS_USE_ITEM_ON: u8 = 0x3f;
    /// serverbound client_command: varint action (0 = perform respawn).
    pub const PS_CLIENT_COMMAND: u8 = 0x0b;
}

// ---- wire primitives ------------------------------------------------

pub fn write_varint(out: &mut Vec<u8>, v: i32) {
    let mut x = v as u32;
    loop {
        if x & !0x7f == 0 {
            out.push(x as u8);
            break;
        }
        out.push(((x & 0x7f) | 0x80) as u8);
        x >>= 7;
    }
}

pub fn write_string(out: &mut Vec<u8>, s: &str) {
    write_varint(out, s.len() as i32);
    out.extend_from_slice(s.as_bytes());
}

pub fn write_bool(out: &mut Vec<u8>, v: bool) {
    out.push(v as u8);
}

pub fn write_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_be_bytes());
}

pub fn write_i64(out: &mut Vec<u8>, v: i64) {
    out.extend_from_slice(&v.to_be_bytes());
}

pub fn write_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_be_bytes());
}

pub fn write_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// Cursor over one packet payload.
pub struct Reader<'a> {
    pub buf: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    pub fn varint(&mut self) -> Option<i32> {
        let mut result: u32 = 0;
        let mut shift = 0;
        loop {
            let b = *self.buf.get(self.pos)?;
            self.pos += 1;
            result |= ((b & 0x7f) as u32) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 35 {
                return None;
            }
        }
        Some(result as i32)
    }
    pub fn string(&mut self) -> Option<String> {
        let len = self.varint()? as usize;
        let end = self.pos.checked_add(len)?;
        let s = std::str::from_utf8(self.buf.get(self.pos..end)?).ok()?.to_owned();
        self.pos = end;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        let v = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
    pub fn i16(&mut self) -> Option<i16> {
        let b = self.buf.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(i16::from_be_bytes([b[0], b[1]]))
    }
    pub fn i32_be(&mut self) -> Option<i32> {
        let b = self.buf.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(i32::from_be_bytes(b.try_into().ok()?))
    }
    pub fn u16_be(&mut self) -> Option<u16> {
        let b = self.buf.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }
    pub fn i64(&mut self) -> Option<i64> {
        let b = self.buf.get(self.pos..self.pos + 8)?;
        self.pos += 8;
        Some(i64::from_be_bytes(b.try_into().ok()?))
    }
    pub fn f32(&mut self) -> Option<f32> {
        let b = self.buf.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(f32::from_be_bytes(b.try_into().ok()?))
    }
    pub fn f64(&mut self) -> Option<f64> {
        let b = self.buf.get(self.pos..self.pos + 8)?;
        self.pos += 8;
        Some(f64::from_be_bytes(b.try_into().ok()?))
    }
    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }
}

pub fn read_packet(stream: &mut TcpStream) -> io::Result<Option<(i32, Vec<u8>)>> {
    let mut byte = [0u8; 1];
    let mut len: u32 = 0;
    let mut shift = 0;
    loop {
        match stream.read(&mut byte) {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(e) => return Err(e),
        }
        len |= ((byte[0] & 0x7f) as u32) << shift;
        if byte[0] & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift > 35 || len > 1 << 24 {
            return Ok(None);
        }
    }
    if len == 0 {
        return Ok(Some((0, Vec::new())));
    }
    let mut buf = vec![0u8; len as usize];
    stream.read_exact(&mut buf)?;
    let mut r = Reader::new(&buf);
    let id = r.varint().unwrap_or(0);
    let payload = buf[r.pos..].to_vec();
    Ok(Some((id, payload)))
}

pub fn send_packet(w: &Arc<Mutex<TcpStream>>, id: u8, payload: &[u8]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(payload.len() + 8);
    write_varint(&mut frame, (payload.len() + 1) as i32);
    write_varint(&mut frame, id as i32);
    frame.extend_from_slice(payload);
    let mut s = w.lock().unwrap();
    s.write_all(&frame)
}

// ---- shared state ---------------------------------------------------

struct Shared {
    world: Mutex<World>,
    clients: Mutex<Vec<Arc<Mutex<TcpStream>>>>,
    next_entity: AtomicI32,
    online: AtomicUsize,
    seed: u64,
    view_distance: i32,
}

impl Shared {
    fn broadcast(&self, id: u8, payload: &[u8]) {
        let list = self.clients.lock().unwrap().clone();
        for c in &list {
            let _ = send_packet(c, id, payload);
        }
    }
    fn spawn_pos(&self) -> (f64, f64, f64) {
        let w = self.world.lock().unwrap();
        let mut best = (0.5, 80.0, 0.5);
        'scan: for r in (0..=256i32).step_by(8) {
            for x in (-r..=r).step_by(8) {
                for z in (-r..=r).step_by(8) {
                    if r > 0 && x.abs() < r && z.abs() < r {
                        continue;
                    }
                    let h = w.height_at(x, z);
                    if h >= SEA_LEVEL + 1 {
                        let jy = (h - 64 + 2) as f64;
                        best = (x as f64 + 0.5, jy, z as f64 + 0.5);
                        break 'scan;
                    }
                }
            }
        }
        best
    }
}

// ---- chunk encoding --------------------------------------------------

fn vanilla_state(b: Block) -> u32 {
    VANILLA_STATE_BY_BLOCK_ID
        .get(b.id() as usize)
        .copied()
        .unwrap_or(1)
}

/// Reverse map: vanilla state id -> our nearest `Block` (default-state
/// hits win; other states in a vanilla block's range map to our first
/// variant with that canonical name — facings collapse to the default
/// variant in this MVP).
pub fn block_from_vanilla_state(id: u32) -> Block {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<u32, Block>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        let mut m: HashMap<u32, Block> = HashMap::new();
        for (i, &st) in VANILLA_STATE_BY_BLOCK_ID.iter().enumerate() {
            m.entry(st).or_insert_with(|| Block::from_id(i as u16));
        }
        // Representative per vanilla block name: first of our variants
        // whose canonical name matches.
        let mut by_name: HashMap<String, Block> = HashMap::new();
        for i in 0..VANILLA_STATE_BY_BLOCK_ID.len() {
            let b = Block::from_id(i as u16);
            by_name.entry(b.canonical_name().to_owned()).or_insert(b);
        }
        for &(lo, hi, name) in VANILLA_BLOCK_RANGES {
            let key = format!("minecraft:{name}");
            if let Some(&rep) = by_name.get(&key) {
                for st in lo..=hi {
                    m.entry(st).or_insert(rep);
                }
            }
        }
        m
    });
    map.get(&id).copied().unwrap_or(Block::Air)
}

/// Packed BlockPos long (Java coordinates).
pub fn block_pos_long(x: i32, y: i32, z: i32) -> i64 {
    (((x as i64) & 0x3ff_ffff) << 38) | (((z as i64) & 0x3ff_ffff) << 12) | ((y as i64) & 0xfff)
}

/// Serverbound play payloads (beta.6.6 client side).
pub fn packet_move_pos_rot(x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) -> Vec<u8> {
    let mut out = Vec::new();
    write_f64(&mut out, x);
    write_f64(&mut out, y);
    write_f64(&mut out, z);
    write_f32(&mut out, yaw);
    write_f32(&mut out, pitch);
    out.push(if on_ground { 1 } else { 0 });
    out
}

pub fn packet_player_action(action: i32, x: i32, y: i32, z: i32, face: i32, seq: i32) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint(&mut out, action);
    write_i64(&mut out, block_pos_long(x, y, z));
    out.push(face as u8);
    write_varint(&mut out, seq);
    out
}

pub fn packet_use_item_on(
    hand: i32, x: i32, y: i32, z: i32, face: i32,
    hx: f64, hy: f64, hz: f64, inside: bool, seq: i32,
) -> Vec<u8> {
    // Cursor is 3x f32 (BlockHitResult location), then insideBlock and
    // worldBorderHit bools (1.21.11 `ake`/`fti` wire form — f64 cursor
    // left 11 trailing bytes and the vanilla server kicked us).
    let mut out = Vec::new();
    write_varint(&mut out, hand);
    write_i64(&mut out, block_pos_long(x, y, z));
    write_varint(&mut out, face);
    write_f32(&mut out, hx as f32);
    write_f32(&mut out, hy as f32);
    write_f32(&mut out, hz as f32);
    write_bool(&mut out, inside);
    write_bool(&mut out, false); // worldBorderHit
    write_varint(&mut out, seq);
    out
}

pub fn packet_chat(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, &text.chars().take(256).collect::<String>());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    write_i64(&mut out, now);
    write_i64(&mut out, 0); // salt
    write_bool(&mut out, false); // signature absent
    // Last-seen acknowledged (jar `aik` -> `yp.b`): offset varint,
    // acknowledged BitSet of FIXED 20 bits (3 bytes), checksum varint.
    // (Earlier variants wrote a lone varint / wrong byte order and
    // the vanilla server kicked us on chat decode.)
    write_varint(&mut out, 0); // offset
    out.extend_from_slice(&[0u8; 3]); // acknowledged bitset (20 bits, empty)
    write_varint(&mut out, 0); // checksum (0 = unchecked, yp.b.a)
    out
}

pub fn packet_set_carried_item(slot: i16) -> Vec<u8> {
    slot.to_be_bytes().to_vec()
}

fn bits_needed(max: u32) -> u32 {
    if max == 0 {
        0
    } else {
        32 - max.leading_zeros()
    }
}

/// Non-straddling bit packing (jar `SimpleBitStorage`): values per
/// long = 64 / bits, each value fully inside one long. The straddling
/// variant desynced the vanilla client's chunk decode ("VarInt too
/// big") because it expected ceil(256 / (64/9)) = 37 heightmap longs
/// while we sent 36.
fn pack_values(values: &[u32], bits: u32) -> Vec<i64> {
    if bits == 0 {
        return Vec::new();
    }
    let per_long = 64 / bits;
    let mask = if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
    let longs = (values.len() as u32).div_ceil(per_long);
    let mut out = vec![0u64; longs as usize];
    for (i, &v) in values.iter().enumerate() {
        let word = i as u32 / per_long;
        let off = (i as u32 % per_long) * bits;
        out[word as usize] |= ((v as u64) & mask) << off;
    }
    out.into_iter().map(|x| x as i64).collect()
}

fn write_packed(out: &mut Vec<u8>, values: &[u32], bits: u32) {
    let longs = pack_values(values, bits);
    write_varint(out, longs.len() as i32);
    for l in longs {
        write_i64(out, l);
    }
}

/// Palette-container data (beta.6.18 fix): the longs count is NOT on
/// the wire — the receiver derives it from bits + cell count
/// (ceil(4096 / (64/bits)) for blocks, 64 cells for biomes). This is
/// the asymmetry vs the heightmap `long[]` codec (which does carry a
/// varint count), confirmed byte-for-byte against a vanilla 1.21.11
/// server capture: our count-prefixed variant desynced the client
/// ("VarInt too big" in level_chunk_with_light).
fn write_packed_raw(out: &mut Vec<u8>, values: &[u32], bits: u32) {
    for l in pack_values(values, bits) {
        write_i64(out, l);
    }
}

/// One block/biome palette container: bits byte + (single | palette+data).
fn write_palette_container(out: &mut Vec<u8>, cells: &[u32], direct_threshold: u32) {
    let mut palette: Vec<u32> = Vec::new();
    let mut idxs: Vec<u32> = Vec::with_capacity(cells.len());
    for &c in cells {
        let ix = match palette.iter().position(|&p| p == c) {
            Some(i) => i as u32,
            None => {
                palette.push(c);
                (palette.len() - 1) as u32
            }
        };
        idxs.push(ix);
    }
    if palette.len() == 1 {
        out.push(0);
        write_varint(out, palette[0] as i32);
        return;
    }
    let bits = bits_needed((palette.len() - 1) as u32).max(4);
    if bits > 8 && palette.len() as u32 > direct_threshold {
        // Direct palette: global ids packed. Only reached with very
        // rich sections; bits cover the largest id present.
        let maxid = cells.iter().copied().max().unwrap_or(0);
        let dbits = bits_needed(maxid).max(9);
        out.push(dbits as u8);
        write_packed_raw(out, cells, dbits);
        return;
    }
    let bits = bits.min(8);
    out.push(bits as u8);
    write_varint(out, palette.len() as i32);
    for &p in &palette {
        write_varint(out, p as i32);
    }
    write_packed_raw(out, &idxs, bits);
}

fn biome_index_plains() -> i32 {
    let biomes = SYNCED_REGISTRIES
        .iter()
        .find(|(id, _)| *id == "minecraft:worldgen/biome")
        .map(|(_, e)| *e)
        .unwrap_or(&[]);
    biomes.iter().position(|(n, _)| *n == "plains").unwrap_or(0) as i32
}

fn encode_chunk(shared: &Shared, cx: i32, cz: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 << 16);
    write_i32(&mut out, cx);
    write_i32(&mut out, cz);
    let (heights, sections) = {
        let mut w = shared.world.lock().unwrap();
        w.ensure_chunk(cx, cz);
        // heights (WORLD_SURFACE_WG only): top non-air/non-fluid cell + 1
        let mut heights = [0u32; 256];
        let mut sections: Vec<Vec<u32>> = Vec::with_capacity(24);
        for z in 0..16 {
            for x in 0..16 {
                let wx = cx * 16 + x as i32;
                let wz = cz * 16 + z as i32;
                let mut top = 0u32;
                for y in (0..CHUNK_Y as i32).rev() {
                    let b = w.get_block(wx, y, wz);
                    if b != Block::Air && b != Block::Water && b != Block::Lava {
                        top = (y + 1) as u32;
                        break;
                    }
                }
                heights[z * 16 + x] = top;
            }
        }
        for sec in 0..24u32 {
            let mut cells = Vec::with_capacity(4096);
            for y in 0..16u32 {
                for z in 0..16u32 {
                    for x in 0..16u32 {
                        let b = w.get_block(
                            cx * 16 + x as i32,
                            (sec * 16 + y) as i32,
                            cz * 16 + z as i32,
                        );
                        cells.push(vanilla_state(b));
                    }
                }
            }
            sections.push(cells);
        }
        (heights, sections)
    };
    // Heightmaps map: same three keys the vanilla server sends
    // (registry ids 1, 4, 5), each packed with 9 bits (world height
    // 384 needs ceil(log2(385)) bits).
    write_varint(&mut out, 3);
    for key in [1i32, 4, 5] {
        write_varint(&mut out, key);
        write_packed(&mut out, &heights, 9);
    }
    // Sections blob.
    let plains = biome_index_plains();
    let mut blob = Vec::new();
    for cells in &sections {
        let non_air = cells.iter().filter(|&&s| s != 0).count() as u16;
        blob.extend_from_slice(&non_air.to_be_bytes());
        write_palette_container(&mut blob, cells, 256);
        // Biome container: single plains for every section.
        blob.push(0);
        write_varint(&mut blob, plains);
    }
    write_varint(&mut out, blob.len() as i32);
    out.extend_from_slice(&blob);
    write_varint(&mut out, 0); // block entities
    // Light: all sky data present (0xFF), block light uniformly empty.
    let nsec = 24u64;
    write_varint(&mut out, 1);
    write_i64(&mut out, ((1u64 << nsec) - 1) as i64); // sky mask
    write_varint(&mut out, 0); // block mask
    write_varint(&mut out, 0); // empty sky mask
    write_varint(&mut out, 1);
    write_i64(&mut out, ((1u64 << nsec) - 1) as i64); // empty block mask
    write_varint(&mut out, nsec as i32);
    // Light arrays are length-prefixed (varint 2048 + bytes), per the
    // vanilla `aam.a(2048)` byte-array codec — confirmed against a
    // vanilla capture (fixed-size raw arrays desync the client).
    let bright = [0xffu8; 2048];
    for _ in 0..nsec {
        write_varint(&mut out, bright.len() as i32);
        out.extend_from_slice(&bright);
    }
    write_varint(&mut out, 0); // block light arrays
    out
}

// ---- per-connection session ------------------------------------------

struct Session {
    name: String,
    uuid_bytes: [u8; 16],
    entity_id: i32,
    pos: (f64, f64, f64),
    yaw: f32,
    pitch: f32,
    sent_chunks: HashSet<(i32, i32)>,
    center: (i32, i32),
}

pub fn offline_uuid_bytes(name: &str) -> [u8; 16] {
    offline_uuid(name)
}

pub fn packet_keep_alive_resp(v: i64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

pub fn packet_pong(v: i64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

/// Uncompressed framed send (handshake/login pre-compression).
pub fn send_framed(w: &Arc<Mutex<TcpStream>>, id: u8, payload: &[u8]) -> io::Result<()> {
    send_packet(w, id, payload)
}

/// One framed packet (compressed per the threshold, -1 = never).
pub fn build_frame(threshold: i32, id: u8, payload: &[u8]) -> Vec<u8> {
    let mut plain = Vec::new();
    write_varint(&mut plain, id as i32);
    plain.extend_from_slice(payload);
    let mut frame = Vec::new();
    if threshold < 0 || (plain.len() as i32) < threshold {
        if threshold >= 0 {
            write_varint(&mut frame, plain.len() as i32 + 1);
            write_varint(&mut frame, 0);
            frame.extend_from_slice(&plain);
        } else {
            write_varint(&mut frame, plain.len() as i32);
            frame.extend_from_slice(&plain);
        }
    } else {
        use std::io::Write as _;
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        if enc.write_all(&plain).is_err() {
            return frame;
        }
        let Ok(comp) = enc.finish() else { return frame };
        let mut body = Vec::new();
        write_varint(&mut body, plain.len() as i32);
        body.extend_from_slice(&comp);
        write_varint(&mut frame, body.len() as i32);
        frame.extend_from_slice(&body);
    }
    frame
}

/// Framed send honoring the negotiated compression threshold
/// (-1 = never compress).
pub fn send_packet_maybe_compressed(
    w: &Arc<Mutex<TcpStream>>,
    threshold: i32,
    id: u8,
    payload: &[u8],
) -> io::Result<()> {
    let frame = build_frame(threshold, id, payload);
    let mut s = w.lock().unwrap();
    s.write_all(&frame)
}

/// Framed read with optional zlib compression (threshold learned
/// from the login_compression packet by the caller).
pub fn read_packet_compressed(
    stream: &mut TcpStream,
    compression: &mut Option<i32>,
) -> io::Result<Option<(i32, Vec<u8>)>> {
    use std::io::Read as _;
    let mut byte = [0u8; 1];
    let mut len: u32 = 0;
    let mut shift = 0;
    loop {
        match stream.read(&mut byte) {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(e) => return Err(e),
        }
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
    stream.read_exact(&mut buf)?;
    let packet: Vec<u8> = match compression {
        None => buf,
        Some(_) => {
            let mut r = Reader::new(&buf);
            let Some(ulen) = r.varint() else { return Ok(None) };
            if ulen == 0 {
                buf[r.pos..].to_vec()
            } else {
                let mut dec = flate2::read::ZlibDecoder::new(&buf[r.pos..]);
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

fn offline_uuid(name: &str) -> [u8; 16] {
    let mut input = Vec::with_capacity(name.len() + 16);
    input.extend_from_slice(b"OfflinePlayer:");
    input.extend_from_slice(name.as_bytes());
    let mut h = crate::rng::md5(&input);
    h[6] = (h[6] & 0x0f) | 0x30;
    h[8] = (h[8] & 0x3f) | 0x80;
    h
}

fn write_uuid(out: &mut Vec<u8>, u: &[u8; 16]) {
    out.extend_from_slice(u);
}

fn write_profile(out: &mut Vec<u8>, uuid: &[u8; 16], name: &str) {
    write_uuid(out, uuid);
    write_string(out, name);
    write_varint(out, 0); // properties
}

fn text_component(out: &mut Vec<u8>, text: &str) {
    // NBT compound {"text": ...} (type byte 10, no root name).
    // NOTE: the tag name length must be 4 ("text") — a hardcoded 7
    // desynced the client's NBT reader ("fieldSize too long").
    out.push(10);
    out.push(8);
    out.extend_from_slice(&4u16.to_be_bytes());
    out.extend_from_slice(b"text");
    out.extend_from_slice(&(text.len() as u16).to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.push(0);
}

fn decode_block_pos(v: i64) -> (i32, i32, i32) {
    let x = ((v >> 38) as i32) << 6 >> 6;
    let z = (((v >> 12) & 0x3ff_ffff) as i32) << 6 >> 6;
    let y = ((v & 0xfff) as i32) << 20 >> 20;
    (x, y, z)
}

fn face_offset(face: i32) -> (i32, i32, i32) {
    match face {
        0 => (0, -1, 0),
        1 => (0, 1, 0),
        2 => (0, 0, -1),
        3 => (0, 0, 1),
        4 => (-1, 0, 0),
        _ => (1, 0, 0),
    }
}

fn send_chunks_around(shared: &Shared, w: &Arc<Mutex<TcpStream>>, sess: &mut Session) {
    let cxi = sess.pos.0.floor() as i32;
    let czi = sess.pos.2.floor() as i32;
    let (ccx, ccz) = (cxi.div_euclid(16), czi.div_euclid(16));
    let r = shared.view_distance;
    let mut missing: Vec<(i32, i32)> = Vec::new();
    for cz in (ccz - r)..=(ccz + r) {
        for cx in (ccx - r)..=(ccx + r) {
            if !sess.sent_chunks.contains(&(cx, cz)) {
                missing.push((cx, cz));
            }
        }
    }
    if missing.is_empty() && sess.center == (ccx, ccz) {
        return;
    }
    if sess.center != (ccx, ccz) {
        let mut p = Vec::new();
        write_varint(&mut p, ccx);
        write_varint(&mut p, ccz);
        let _ = send_packet(w, id::PB_CACHE_CENTER, &p);
        sess.center = (ccx, ccz);
    }
    if !missing.is_empty() {
        let _ = send_packet(w, id::PB_CHUNK_BATCH_START, &[]);
        for (cx, cz) in &missing {
            let bytes = encode_chunk(shared, *cx, *cz);
            let _ = send_packet(w, id::PB_CHUNK, &bytes);
            sess.sent_chunks.insert((*cx, *cz));
        }
        // Payload is the batch size as a VarInt (jar `ado`: wx.l/c),
        // NOT a float — a 4-byte float left 3 bytes unread and the
        // Java client crashed ("3 bytes extra").
        let mut p = Vec::new();
        write_varint(&mut p, missing.len() as i32);
        let _ = send_packet(w, id::PB_CHUNK_BATCH_FINISHED, &p);
    }
    // Forget far chunks.
    let far: Vec<(i32, i32)> = sess
        .sent_chunks
        .iter()
        .filter(|&&(cx, cz)| (cx - ccx).abs() > r + 1 || (cz - ccz).abs() > r + 1)
        .copied()
        .collect();
    for (cx, cz) in far {
        let mut p = Vec::new();
        write_i32(&mut p, cx);
        write_i32(&mut p, cz);
        let _ = send_packet(w, id::PB_FORGET_CHUNK, &p);
        sess.sent_chunks.remove(&(cx, cz));
    }
}

fn handle_connection(mut stream: TcpStream, shared: Arc<Shared>) -> io::Result<()> {
    let _ = stream.set_nodelay(true);
    let writer = Arc::new(Mutex::new(stream.try_clone()?));
    // Handshake.
    let Some((_, payload)) = read_packet(&mut stream)? else {
        return Ok(());
    };
    let mut r = Reader::new(&payload);
    let Some(proto) = r.varint() else { return Ok(()) };
    let _host = r.string();
    let _ = r.i16();
    let next_state = r.varint().unwrap_or(0);

    if next_state == 1 {
        // Status.
        loop {
            let Some((pid, p)) = read_packet(&mut stream)? else { return Ok(()) };
            match pid {
                0 => {
                    let online = shared.online.load(Ordering::SeqCst);
                    let json = format!(
                        "{{\"version\":{{\"name\":\"1.21.11\",\"protocol\":{PROTOCOL_VERSION}}},\"players\":{{\"max\":20,\"online\":{online},\"sample\":[]}},\"description\":{{\"text\":\"Voxel Skeleton (Rust) - Java protocol server\"}},\"enforcesSecureChat\":false}}"
                    );
                    let mut out = Vec::new();
                    write_string(&mut out, &json);
                    send_packet(&writer, id::STATUS_RESPONSE, &out)?;
                }
                1 => {
                    let mut rr = Reader::new(&p);
                    let v = rr.i64().unwrap_or(0);
                    let mut out = Vec::new();
                    write_i64(&mut out, v);
                    send_packet(&writer, id::PONG_RESPONSE, &out)?;
                }
                _ => {}
            }
        }
    }
    if next_state != 2 {
        return Ok(());
    }
    if proto != PROTOCOL_VERSION {
        let mut out = Vec::new();
        text_component(&mut out, "Unsupported protocol version: this server speaks 1.21.11 (774).");
        let _ = send_packet(&writer, id::LOGIN_DISCONNECT, &out);
        return Ok(());
    }

    // Login: hello (name16 + uuid).
    let Some((pid, payload)) = read_packet(&mut stream)? else { return Ok(()) };
    if pid != id::LOGIN_HELLO as i32 {
        return Ok(());
    }
    let mut r = Reader::new(&payload);
    let Some(name) = r.string() else { return Ok(()) };
    let name = name.chars().take(16).collect::<String>();
    if name.is_empty() {
        return Ok(());
    }
    let uuid = offline_uuid(&name);
    // Login finished (offline: no encryption/auth).
    {
        let mut out = Vec::new();
        write_profile(&mut out, &uuid, &name);
        send_packet(&writer, id::LOGIN_FINISHED, &out)?;
    }
    // Wait for login_acknowledged (ignore anything else).
    let mut hello_ok = false;
    while !hello_ok {
        let Some((pid, _)) = read_packet(&mut stream)? else { return Ok(()) };
        if pid == id::LOGIN_ACKNOWLEDGED as i32 {
            hello_ok = true;
        }
    }

    // Configuration sync.
    for (reg_id, entries) in SYNCED_REGISTRIES {
        let mut out = Vec::new();
        write_string(&mut out, reg_id);
        write_varint(&mut out, entries.len() as i32);
        for (entry_id, nbt) in *entries {
            write_string(&mut out, entry_id);
            write_bool(&mut out, true);
            out.extend_from_slice(nbt);
        }
        send_packet(&writer, id::CFG_REGISTRY_DATA, &out)?;
    }
    {
        let mut out = Vec::new();
        write_varint(&mut out, 1);
        write_string(&mut out, "minecraft:vanilla");
        send_packet(&writer, id::CFG_UPDATE_FEATURES, &out)?;
    }
    {
        // update_tags (config 0x0d): registry id -> tag id -> entry
        // indices (holder ids in the registry order just sent). The
        // Java client rejects unbound tags (timeline/...), so every
        // synced registry's tag files go out resolved.
        let mut out = Vec::new();
        write_varint(&mut out, SYNCED_TAGS.len() as i32);
        for (reg_id, tags) in SYNCED_TAGS {
            write_string(&mut out, reg_id);
            write_varint(&mut out, tags.len() as i32);
            for (tag_id, vals) in *tags {
                write_string(&mut out, tag_id);
                write_varint(&mut out, vals.len() as i32);
                for v in *vals {
                    write_varint(&mut out, *v);
                }
            }
        }
        send_packet(&writer, id::CFG_UPDATE_TAGS, &out)?;
    }
    send_packet(&writer, id::CFG_FINISH, &[])?;
    loop {
        let Some((pid, _)) = read_packet(&mut stream)? else { return Ok(()) };
        if pid == id::CFG_S_FINISH as i32 {
            break;
        }
    }

    // Play: announce self, login, spawn, chunks.
    let entity_id = shared.next_entity.fetch_add(1, Ordering::SeqCst);
    shared.online.fetch_add(1, Ordering::SeqCst);
    shared.clients.lock().unwrap().push(writer.clone());
    let spawn = shared.spawn_pos();
    let mut sess = Session {
        name: name.clone(),
        uuid_bytes: uuid,
        entity_id,
        pos: spawn,
        yaw: 0.0,
        pitch: 0.0,
        sent_chunks: HashSet::new(),
        center: (i32::MIN, i32::MIN),
    };
    // player_info_update (self): ADD_PLAYER | UPDATE_GAME_MODE | UPDATE_LISTED.
    {
        let mut out = Vec::new();
        write_varint(&mut out, 0b1101);
        write_varint(&mut out, 1);
        write_uuid(&mut out, &uuid);
        write_string(&mut out, &name);
        write_varint(&mut out, 0); // properties
        write_varint(&mut out, 1); // creative
        write_bool(&mut out, true); // listed
        let _ = send_packet(&writer, id::PB_PLAYER_INFO_UPDATE, &out);
    }
    // play login.
    {
        let mut out = Vec::new();
        write_i32(&mut out, entity_id);
        write_bool(&mut out, false); // hardcore
        write_varint(&mut out, 1);
        write_string(&mut out, "minecraft:overworld");
        write_varint(&mut out, 20); // maxPlayers
        write_varint(&mut out, shared.view_distance); // chunkRadius
        write_varint(&mut out, shared.view_distance); // simulationDistance
        write_bool(&mut out, false); // reducedDebugInfo
        write_bool(&mut out, true); // showDeathScreen
        write_bool(&mut out, false); // doLimitedCrafting
        write_varint(&mut out, 0); // dimensionType holder index (overworld first)
        write_string(&mut out, "minecraft:overworld");
        write_i64(&mut out, shared.seed as i64);
        out.push(1); // gamemode creative (GameType is a single byte)
        out.push(0xFF); // previous gamemode: -1 as byte (none)
        write_bool(&mut out, false); // isDebug
        write_bool(&mut out, false); // isFlat
        write_bool(&mut out, false); // lastDeathLocation absent
        write_varint(&mut out, 0); // portalCooldown
        write_varint(&mut out, 63); // seaLevel
        write_bool(&mut out, false); // enforcesSecureChat
        let _ = send_packet(&writer, id::PB_LOGIN, &out);
    }
    {
        let mut out = Vec::new();
        write_f32(&mut out, 20.0);
        write_varint(&mut out, 20);
        write_f32(&mut out, 20.0);
        let _ = send_packet(&writer, id::PB_SET_HEALTH, &out);
        let mut out = Vec::new();
        write_varint(&mut out, 0);
        let _ = send_packet(&writer, id::PB_SET_HELD_SLOT, &out);
    }
    // player position (teleport 1, absolute).
    {
        let mut out = Vec::new();
        write_varint(&mut out, 1);
        write_f64(&mut out, spawn.0);
        write_f64(&mut out, spawn.1);
        write_f64(&mut out, spawn.2);
        write_f64(&mut out, 0.0);
        write_f64(&mut out, 0.0);
        write_f64(&mut out, 0.0);
        write_f32(&mut out, sess.yaw);
        write_f32(&mut out, sess.pitch);
        // Relative-flags set: a fixed 4-byte int (jar `chz.m` ->
        // readInt), not a varint. Captured from the vanilla server:
        // 0x46 is 61 bytes = id(1) + 6 doubles(48) + 2 floats(8) + int(4).
        write_i32(&mut out, 0);
        let _ = send_packet(&writer, id::PB_PLAYER_POSITION, &out);
    }
    {
        let mut out = Vec::new();
        write_varint(&mut out, shared.view_distance);
        let _ = send_packet(&writer, id::PB_CACHE_RADIUS, &out);
    }
    send_chunks_around(&shared, &writer, &mut sess);

    // Welcome chat (also proves the channel).
    {
        let mut out = Vec::new();
        text_component(&mut out, &format!("{} joined the game (Voxel Skeleton Java server)", name));
        write_bool(&mut out, false);
        let _ = send_packet(&writer, id::PB_SYSTEM_CHAT, &out);
    }

    // Play loop.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
    let mut last_recv = Instant::now();
    let mut last_keepalive = Instant::now();
    let mut teleport_id: i32 = 1;
    let mut keepalive_id: i64 = 0;
    loop {
        match read_packet(&mut stream) {
            Ok(Some((pid, payload))) => {
                last_recv = Instant::now();
                let mut r = Reader::new(&payload);
                match pid {
                    x if x == id::PS_MOVE_POS as i32 => {
                        if let (Some(x), Some(y), Some(z)) = (r.f64(), r.f64(), r.f64()) {
                            sess.pos = (x, y, z);
                            send_chunks_around(&shared, &writer, &mut sess);
                        }
                    }
                    x if x == id::PS_MOVE_POS_ROT as i32 => {
                        if let (Some(x), Some(y), Some(z), Some(yaw), Some(pitch)) =
                            (r.f64(), r.f64(), r.f64(), r.f32(), r.f32())
                        {
                            sess.pos = (x, y, z);
                            sess.yaw = yaw;
                            sess.pitch = pitch;
                            send_chunks_around(&shared, &writer, &mut sess);
                        }
                    }
                    x if x == id::PS_MOVE_ROT as i32 => {
                        if let (Some(yaw), Some(pitch)) = (r.f32(), r.f32()) {
                            sess.yaw = yaw;
                            sess.pitch = pitch;
                        }
                    }
                    x if x == id::PS_PLAYER_ACTION as i32 => {
                        let _action = r.varint();
                        let pos = r.i64();
                        let _face = r.u8();
                        let seq = r.varint().unwrap_or(0);
                        if let Some(pv) = pos {
                            let (x, y, z) = decode_block_pos(pv);
                            let iy = y + 64;
                            if (0..CHUNK_Y as i32).contains(&iy) {
                                let mut w = shared.world.lock().unwrap();
                                w.set_block(x, iy, z, Block::Air);
                                drop(w);
                                let mut out = Vec::new();
                                write_i64(&mut out, pv);
                                write_varint(&mut out, vanilla_state(Block::Air) as i32);
                                shared.broadcast(id::PB_BLOCK_UPDATE, &out);
                                let mut out = Vec::new();
                                write_varint(&mut out, seq);
                                let _ = send_packet(&writer, id::PB_BLOCK_CHANGED_ACK, &out);
                            }
                        }
                    }
                    x if x == id::PS_USE_ITEM_ON as i32 => {
                        let _hand = r.varint();
                        let pv = r.i64();
                        let face = r.varint().unwrap_or(1);
                        if let Some(p) = pv {
                            let (x, y, z) = decode_block_pos(p);
                            let _ = r.f32();
                            let _ = r.f32();
                            let _ = r.f32();
                            let _ = r.u8(); // insideBlock
                            let _ = r.u8(); // worldBorderHit
                            let seq = r.varint().unwrap_or(0);
                            let (dx, dy, dz) = face_offset(face);
                            let (tx, ty, tz) = (x + dx, y + dy, z + dz);
                            let iy = ty + 64;
                            if (0..CHUNK_Y as i32).contains(&iy) {
                                let mut placed = false;
                                {
                                    let mut w = shared.world.lock().unwrap();
                                    if w.get_block(tx, iy, tz) == Block::Air {
                                        w.set_block(tx, iy, tz, Block::Stone);
                                        placed = true;
                                    }
                                }
                                if placed {
                                    let tpv: i64 = (((tx as i64) & 0x3ff_ffff) << 38)
                                        | (((tz as i64) & 0x3ff_ffff) << 12)
                                        | ((ty as i64) & 0xfff);
                                    let mut out = Vec::new();
                                    write_i64(&mut out, tpv);
                                    write_varint(&mut out, vanilla_state(Block::Stone) as i32);
                                    shared.broadcast(id::PB_BLOCK_UPDATE, &out);
                                }
                                let mut out = Vec::new();
                                write_varint(&mut out, seq);
                                let _ = send_packet(&writer, id::PB_BLOCK_CHANGED_ACK, &out);
                            }
                        }
                    }
                    x if x == id::PS_CHAT as i32 => {
                        if let Some(msg) = r.string() {
                            let line = format!("<{}> {}", sess.name, msg.chars().take(200).collect::<String>());
                            let mut out = Vec::new();
                            text_component(&mut out, &line);
                            write_bool(&mut out, false);
                            shared.broadcast(id::PB_SYSTEM_CHAT, &out);
                        }
                    }
                    x if x == id::PS_CLIENT_COMMAND as i32 => {
                        // action 0 = perform respawn: back to spawn at
                        // full health (respawn packet, health, teleport).
                        if r.varint().unwrap_or(1) == 0 {
                            teleport_id += 1;
                            sess.pos = spawn;
                            let mut out = Vec::new();
                            write_varint(&mut out, 0); // dimension type holder (overworld)
                            write_string(&mut out, "minecraft:overworld");
                            write_i64(&mut out, shared.seed as i64);
                            out.push(1); // gamemode byte (matches login)
                            out.push(0xFF); // previous gamemode none
                            write_bool(&mut out, false); // isDebug
                            write_bool(&mut out, false); // isFlat
                            write_bool(&mut out, false); // lastDeathLocation absent
                            write_varint(&mut out, 0); // portalCooldown
                            write_varint(&mut out, 63); // seaLevel
                            out.push(0); // dataKept flags
                            let _ = send_packet(&writer, id::PB_RESPAWN, &out);
                            let mut out = Vec::new();
                            write_f32(&mut out, 20.0);
                            write_varint(&mut out, 20);
                            write_f32(&mut out, 20.0);
                            let _ = send_packet(&writer, id::PB_SET_HEALTH, &out);
                            let mut out = Vec::new();
                            write_varint(&mut out, teleport_id);
                            write_f64(&mut out, spawn.0);
                            write_f64(&mut out, spawn.1);
                            write_f64(&mut out, spawn.2);
                            write_f64(&mut out, 0.0);
                            write_f64(&mut out, 0.0);
                            write_f64(&mut out, 0.0);
                            write_f32(&mut out, sess.yaw);
                            write_f32(&mut out, sess.pitch);
                            write_i32(&mut out, 0);
                            let _ = send_packet(&writer, id::PB_PLAYER_POSITION, &out);
                            send_chunks_around(&shared, &writer, &mut sess);
                        }
                    }
                    _ => {}
                }
            }
            Ok(None) => break,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                if last_keepalive.elapsed() >= Duration::from_secs(15) {
                    keepalive_id = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0);
                    let mut out = Vec::new();
                    write_i64(&mut out, keepalive_id);
                    if send_packet(&writer, id::PB_KEEP_ALIVE, &out).is_err() {
                        break;
                    }
                    last_keepalive = Instant::now();
                }
                if last_recv.elapsed() > Duration::from_secs(45) {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    shared.online.fetch_sub(1, Ordering::SeqCst);
    shared
        .clients
        .lock()
        .unwrap()
        .retain(|c| !Arc::ptr_eq(c, &writer));
    Ok(())
}

/// Blocking Java-protocol server loop (dedicated binary + game host).
pub fn run_server(seed: u64, port: u16, view_distance: i32) -> io::Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    let shared = Arc::new(Shared {
        world: Mutex::new(World::new(seed)),
        clients: Mutex::new(Vec::new()),
        next_entity: AtomicI32::new(1),
        online: AtomicUsize::new(0),
        seed,
        view_distance: view_distance.clamp(1, 8),
    });
    eprintln!(
        "voxel-server (Java protocol {PROTOCOL_VERSION}) listening on 0.0.0.0:{port} seed={seed}"
    );
    // Vanilla LAN announcement (beta.6.18): multicast ping on
    // 224.0.2.60:4445 so a Java client's multiplayer LAN list shows
    // this server, exactly like an integrated-server world. Format is
    // the vanilla `[MOTD]..[/MOTD][AD]<port>[/AD]` (port only; the
    // client takes the host IP from the packet source). Best-effort:
    // direct-connection joins work even if multicast is unavailable.
    std::thread::spawn(move || {
        let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else {
            return;
        };
        let _ = sock.set_multicast_loop_v4(true);
        let payload =
            format!("[MOTD]Voxel Server[/MOTD][AD]{port}[/AD]").into_bytes();
        loop {
            let _ = sock.send_to(&payload, ("224.0.2.60", 4445u16));
            std::thread::sleep(std::time::Duration::from_millis(1500));
        }
    });
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let sh = shared.clone();
                std::thread::spawn(move || {
                    let _ = handle_connection(s, sh);
                });
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for v in [0i32, 1, 127, 128, 255, 300, -1, -64, 123456789, i32::MIN, i32::MAX] {
            let mut buf = Vec::new();
            write_varint(&mut buf, v);
            let mut r = Reader::new(&buf);
            assert_eq!(r.varint(), Some(v), "varint {v}");
        }
    }

    #[test]
    fn block_pos_roundtrip() {
        for (x, y, z) in [(0, 64, 0), (-128, -59, 300), (8388607, 2047, -8388608), (-1, 0, -1)] {
            let v: i64 = (((x as i64) & 0x3ff_ffff) << 38)
                | (((z as i64) & 0x3ff_ffff) << 12)
                | ((y as i64) & 0xfff);
            assert_eq!(decode_block_pos(v), (x, y, z));
        }
    }

    #[test]
    fn vanilla_states_cover_blocks() {
        assert_eq!(VANILLA_STATE_BY_BLOCK_ID.len(), 256);
        assert_eq!(vanilla_state(Block::Air), 0);
        assert_eq!(vanilla_state(Block::Stone), 1);
        assert_eq!(vanilla_state(Block::Bedrock), 85);
    }

    #[test]
    fn pack_values_literals() {
        let longs = pack_values(&[1, 2, 3, 3], 2);
        assert_eq!(longs.len(), 1);
        assert_eq!(longs[0] as u64, 0b11_11_10_01);
        // straddle: value at offset 63 with 2 bits
        let mut vs = vec![0u32; 33];
        vs[32] = 3; // bitpos 64 -> word1 offset0
        let longs = pack_values(&vs, 2);
        assert_eq!(longs.len(), 2);
        assert_eq!(longs[1] as u64, 3);
    }
}
