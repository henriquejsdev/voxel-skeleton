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
            }
            Ok(JavaEvent::ForgetChunk { cx, cz }) => println!("probe: ForgetChunk {cx},{cz}"),
            Ok(JavaEvent::BlockUpdate { x, y, z, block }) => {
                println!("probe: BlockUpdate {x},{y},{z} {block:?}")
            }
            Ok(JavaEvent::Chat(text)) => println!("probe: Chat {text}"),
            Ok(JavaEvent::Teleport { id, x, y, z, yaw, pitch }) => {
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
            // Try one summon to validate entity mirroring end to end
            // (needs cheats/op on the hosted world).
            writer.command("/summon pig ~ ~ ~");
            println!("probe: sent /summon pig");
        }
    }
    println!("probe: done, chunks={chunks}");
}
