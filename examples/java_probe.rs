//! Debug probe for the Java-protocol client (beta.6.7): connects to a
//! running Java server and logs the wire events without the game.
//!
//! Usage: cargo run --release --example java_probe -- [addr] [name]
//!   addr defaults to 127.0.0.1:1111 (a LAN world opened by the Java client).

use std::time::{Duration, Instant};

use voxel_skeleton::java_client::{spawn, JavaEvent};

fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:1111".into());
    let name = std::env::args().nth(2).unwrap_or_else(|| "VoxelPlayer".into());
    println!("probe: connecting to {addr} as {name}");
    let (tx, rx) = std::sync::mpsc::channel();
    let writer = match spawn(&addr, &name, tx) {
        Ok(w) => w,
        Err(e) => {
            println!("probe: connect failed: {e}");
            return;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut chunks = 0usize;
    let mut summoned = false;
    let mut tele: Option<(f64, f64, f64)> = None;
    let mut dumped = false;
    loop {
        if Instant::now() > deadline {
            println!("probe: DEADLINE (no more events)");
            break;
        }
        match rx.recv_timeout(Duration::from_secs(45)) {
            Ok(JavaEvent::Connected) => println!("probe: Connected"),
            Ok(JavaEvent::Chunk { cx, cz, bytes }) => {
                chunks += 1;
                if chunks <= 3 {
                    println!("probe: Chunk {cx},{cz} ({} bytes)", bytes.len());
                }
                // Diagnostic (beta.6.19 death-on-join): dump the decoded
                // column under the teleport point once its chunk lands.
                if !dumped {
                    if let Some((tx0, ty0, tz0)) = tele {
                        let pcx = (tx0 as i32).div_euclid(16);
                        let pcz = (tz0 as i32).div_euclid(16);
                        if (cx, cz) == (pcx, pcz) {
                            dumped = true;
                            let lx = ((tx0 as i32).rem_euclid(16)) as usize;
                            let lz = ((tz0 as i32).rem_euclid(16)) as usize;
                            let at = |y: usize| -> u16 {
                                let i = (y * 16 + lz) * 16 + lx;
                                u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]])
                            };
                            let mut top: Option<usize> = None;
                            for y in (0..384).rev() {
                                if at(y) != 0 {
                                    top = Some(y);
                                    break;
                                }
                            }
                            println!("probe: spawn col local=({lx},{lz}) tele_y={ty0} top_nonair_idx={top:?}");
                            let lo = 0usize;
                            let hi = top.map(|t| t + 2).unwrap_or(8).min(384);
                            for y in lo..hi.min(lo + 12) {
                                println!("probe:   y_idx={y} (java {}) block_id={}", y as i32 - 64, at(y));
                            }
                            if let Some(t) = top {
                                for y in t.saturating_sub(3)..=(t + 1).min(383) {
                                    println!("probe:   near-top y_idx={y} (java {}) block_id={}", y as i32 - 64, at(y));
                                }
                            }
                        }
                    }
                }
            }
            Ok(JavaEvent::ForgetChunk { cx, cz }) => println!("probe: ForgetChunk {cx},{cz}"),
            Ok(JavaEvent::BlockUpdate { x, y, z, block }) => {
                println!("probe: BlockUpdate {x},{y},{z} {block:?}")
            }
            Ok(JavaEvent::Chat(text)) => println!("probe: Chat {text}"),
            Ok(JavaEvent::Teleport { id, x, y, z, yaw, pitch }) => {
                tele = Some((x, y, z));
                println!("probe: Teleport id={id} ({x}, {y}, {z}) yaw={yaw} pitch={pitch}");
                writer.accept_teleport(id);
                writer.move_pos_rot(x, y, z, yaw, pitch, true);
            }
            Ok(JavaEvent::Disconnect(msg)) => {
                println!("probe: Disconnect: {msg}");
                break;
            }
            Ok(JavaEvent::InventoryContent { window, slots }) => {
                let filled = slots.iter().filter(|s| s.is_some()).count();
                println!("probe: InventoryContent window={window} slots={} filled={filled}", slots.len());
            }
            Ok(JavaEvent::InventorySlot { slot, item, .. }) => {
                println!("probe: InventorySlot {slot} -> {item:?}");
            }
            Ok(JavaEvent::HeldSlot { slot }) => println!("probe: HeldSlot {slot}"),
            Ok(JavaEvent::Respawn) => println!("probe: Respawn"),
            Ok(JavaEvent::GameMode(g)) => println!("probe: GameMode {g}"),
            Ok(JavaEvent::CursorItem(item)) => println!("probe: CursorItem {item:?}"),
            Ok(JavaEvent::EntitySpawn { id, type_name, x, y, z, .. }) => {
                println!("probe: EntitySpawn {id} {type_name} at ({x:.1}, {y:.1}, {z:.1})")
            }
            Ok(JavaEvent::EntityMove { id, .. }) => {
                let _ = id;
            }
            Ok(JavaEvent::EntityTeleport { id, x, y, z, .. }) => {
                println!("probe: EntityTeleport {id} -> ({x:.1}, {y:.1}, {z:.1})")
            }
            Ok(JavaEvent::EntityRemove(ids)) => println!("probe: EntityRemove {ids:?}"),
            Ok(JavaEvent::ItemEntityData { id, item }) => {
                println!("probe: ItemEntityData {id} {item:?}")
            }
            Ok(JavaEvent::SetHealth { health, food }) => {
                println!("probe: SetHealth {health} food={food}")
            }
            Err(e) => {
                println!("probe: recv error: {e}");
                break;
            }
        }
        if chunks >= 9 && !summoned {
            summoned = true;
            println!("probe: OK ({chunks} chunks)");
            // Live wire tests (beta.6.21): chat echo, break below spawn,
            // place back — watch for Disconnect / BlockUpdate echoes.
            writer.chat("probe hello");
            println!("probe: sent chat");
            if let Some((tx0, _ty0, tz0)) = tele {
                let bx = tx0 as i32;
                let bz = (tz0 as i32).div_euclid(16) * 16 + (((tz0 as i32).rem_euclid(16)) - 1).max(0);
                let _ = bz;
                let gx = (tx0 as i32).div_euclid(1);
                let gz = tz0.floor() as i32;
                writer.destroy(gx, -61, gz, 0, 1, 1);
                writer.destroy(gx, -61, gz, 2, 1, 2);
                println!("probe: sent destroy START at ({gx},-61,{gz})");
                writer.place(gx, -61, gz, 1, gx as f64 + 0.5, -60.0, gz as f64 + 0.5, 3);
                println!("probe: sent place on ({gx},-61,{gz}) face=1");
                writer.creative_slot(0, 1, 1);
                println!("probe: sent creative_slot (survival kick probe)");
            }
        }
    }
    println!("probe: done, chunks={chunks}");
}
