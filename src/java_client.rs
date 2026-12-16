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
    block_from_vanilla_state, offline_uuid_bytes, packet_chat, packet_keep_alive_resp,
    packet_move_pos_rot, packet_pong, packet_player_action, packet_set_carried_item,
    packet_use_item_on, read_packet_compressed, send_packet, write_string, write_varint, Reader,
};

/// Events from the reader thread to the game loop.
pub enum JavaEvent {
    Connected,
    /// Java coordinates (y = index - 64).
    Teleport { id: i32, x: f64, y: f64, z: f64, yaw: f32, pitch: f32 },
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
}

impl JavaWriter {
    pub fn send_raw(&self, id: u8, payload: &[u8]) -> io::Result<()> {
        let threshold = self.compression.load(Ordering::SeqCst);
        crate::javaproto::send_packet_maybe_compressed(
            &self.stream,
            threshold,
            id,
            payload,
        )
    }
    pub fn move_pos_rot(&self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) {
        let _ = self.send_raw(0x1e, &packet_move_pos_rot(x, y, z, yaw, pitch, on_ground));
    }
    pub fn destroy(&self, x: i32, y: i32, z: i32, face: i32, seq: i32) {
        let _ = self.send_raw(0x28, &packet_player_action(0, x, y, z, face, seq));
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
    pub fn accept_teleport(&self, id: i32) {
        let mut out = Vec::new();
        write_varint(&mut out, id);
        let _ = self.send_raw(0x00, &out);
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
        let (n, _) = socket.recv_from(&mut buf)?;
        let s = String::from_utf8_lossy(&buf[..n]);
        if let Some(i) = s.find("[AD]") {
            if let Some(j) = s[i + 4..].find("[/AD]") {
                let addr = s[i + 4..i + 4 + j].trim().to_string();
                if !addr.is_empty() {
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
    let mut addrs = addr.to_socket_addrs()?;
    let sa = addrs.next().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no address"))?;
    let stream = TcpStream::connect_timeout(&sa, std::time::Duration::from_secs(10))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(60)));
    let writer_stream = Arc::new(Mutex::new(stream.try_clone()?));
    let compression = Arc::new(AtomicI32::new(-1));
    let w = JavaWriter {
        stream: writer_stream,
        compression: compression.clone(),
    };
    let wclone = w.clone();
    let name = name.to_owned();
    std::thread::spawn(move || {
        let _ = session(stream, wclone, name, tx);
    });
    Ok(w)
}

fn session(
    mut stream: TcpStream,
    w: JavaWriter,
    name: String,
    tx: mpsc::Sender<JavaEvent>,
) -> io::Result<()> {
    let disconnect = |tx: &mpsc::Sender<JavaEvent>, msg: String| {
        let _ = tx.send(JavaEvent::Disconnect(msg));
    };
    // Handshake (login) + hello.
    {
        let mut out = Vec::new();
        write_varint(&mut out, crate::javaproto::PROTOCOL_VERSION);
        write_string(&mut out, "localhost");
        out.extend_from_slice(&25565u16.to_be_bytes());
        write_varint(&mut out, 2);
        crate::javaproto::send_framed(&w.stream, 0x00, &out)?;
    }
    {
        let mut out = Vec::new();
        write_string(&mut out, &name);
        out.extend_from_slice(&offline_uuid_bytes(&name));
        w.send_raw(0x00, &out)?;
    }
    let mut compression_read: Option<i32> = None;
    // Login: expect login_finished (0x02), maybe compression (0x03) first.
    let mut finished = false;
    while !finished {
        let Some((pid, payload)) = read_packet_compressed(&mut stream, &mut compression_read)? else {
            disconnect(&tx, "server closed during login".into());
            return Ok(());
        };
        if compression_read.is_some() {
            w.compression
                .store(compression_read.unwrap_or(-1), Ordering::SeqCst);
        }
        match pid {
            0x03 => {
                let mut r = Reader::new(&payload);
                if let Some(thr) = r.varint() {
                    compression_read = Some(thr);
                    w.compression.store(thr, Ordering::SeqCst);
                }
            }
            0x02 => finished = true,
            0x00 => {
                let mut r = Reader::new(&payload);
                let text = component_text(&payload);
                disconnect(&tx, format!("login disconnect: {text}"));
                let _ = r;
                return Ok(());
            }
            0x01 => {
                disconnect(&tx, "server requested encryption (online-mode) — not supported yet".into());
                return Ok(());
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
        let Some((pid, payload)) =
            read_packet_compressed(&mut stream, &mut compression_read)?
        else {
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
                // select_known_packs: echo all as known.
                let mut r = Reader::new(&payload);
                let mut out = Vec::new();
                let mut packs = Vec::new();
                if let Some(n) = r.varint() {
                    for _ in 0..n {
                        if let (Some(id), Some(ver)) = (r.string(), r.string()) {
                            packs.push((id, ver));
                        }
                    }
                }
                write_varint(&mut out, packs.len() as i32);
                for (id, ver) in &packs {
                    write_string(&mut out, id);
                    write_string(&mut out, ver);
                    out.push(1);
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
    loop {
        let Some((pid, payload)) =
            read_packet_compressed(&mut stream, &mut compression_read)?
        else {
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
                // play login: nothing needed (spawn arrives via position).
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
                let text = component_text(&payload);
                if !text.is_empty() {
                    let _ = tx.send(JavaEvent::Chat(text));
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
            _ => {}
        }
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
            let Ok((n, _)) = socket.recv_from(&mut buf) else { return };
            let s = String::from_utf8_lossy(&buf[..n]);
            let Some(ai) = s.find("[AD]") else { continue };
            let Some(aj) = s[ai + 4..].find("[/AD]") else { continue };
            let addr = s[ai + 4..ai + 4 + aj].trim().to_string();
            if addr.is_empty() {
                continue;
            }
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

fn decode_block_pos(v: i64) -> (i32, i32, i32) {
    let x = ((v >> 38) as i32) << 6 >> 6;
    let z = (((v >> 12) & 0x3ff_ffff) as i32) << 6 >> 6;
    let y = ((v & 0xfff) as i32) << 20 >> 20;
    (x, y, z)
}

fn unpack_longs(longs: &[i64], bits: u32, count: usize) -> Vec<u32> {
    if bits == 0 {
        return Vec::new();
    }
    let mask: u64 = (1u64 << bits) - 1;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let bitpos = i as u32 * bits;
        let word = (bitpos / 64) as usize;
        let off = bitpos % 64;
        let mut v = ((longs.get(word).copied().unwrap_or(0) as u64) >> off) & mask;
        if off + bits > 64 {
            v |= ((longs.get(word + 1).copied().unwrap_or(0) as u64) << (64 - off)) & mask;
        }
        out.push(v as u32);
    }
    out
}

fn read_packed(r: &mut Reader, bits: u32, count: usize) -> Vec<u32> {
    let Some(n) = r.varint() else { return Vec::new() };
    let mut longs = Vec::with_capacity(n.max(0) as usize);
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
    let mut out = String::new();
    collect_component(&mut r, &mut out);
    out.chars().take(512).collect()
}

fn collect_component(r: &mut Reader, out: &mut String) {
    // The component tag: type byte, then payload (no name on the wire).
    let Some(t) = r.u8() else { return };
    collect_payload(r, t, out, true);
}

fn collect_payload(r: &mut Reader, t: u8, out: &mut String, root: bool) {
    match t {
        8 => {
            let Some(n) = r.u16_be() else { return };
            if let Some(b) = r.bytes(n as usize) {
                if root {
                    out.push_str(&String::from_utf8_lossy(b));
                }
            }
        }
        9 => {
            if let (Some(et), Some(n)) = (r.u8(), r.i32_be()) {
                for _ in 0..n.max(0) {
                    collect_payload(r, et, out, true);
                }
            }
        }
        10 => {
            loop {
                let Some(nt) = r.u8() else { return };
                if nt == 0 { return; }
                let Some(nl) = r.u16_be() else { return };
                let name = match r.bytes(nl as usize) {
                    Some(b) => String::from_utf8_lossy(b).into_owned(),
                    None => return,
                };
                if name == "text" && nt == 8 {
                    if let Some(n) = r.u16_be() {
                        if let Some(b) = r.bytes(n as usize) {
                            out.push_str(&String::from_utf8_lossy(b));
                        }
                    }
                } else if name == "translate" && nt == 8 {
                    if let Some(n) = r.u16_be() {
                        if let Some(b) = r.bytes(n as usize) {
                            out.push_str(&String::from_utf8_lossy(b));
                        }
                    }
                } else {
                    collect_payload(r, nt, out, false);
                }
            }
        }
        _ => skip_nbt_payload(r, t),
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
        writer.destroy(0, 60, 0, 1, 1);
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
