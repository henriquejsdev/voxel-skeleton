# Task 1 Report — Registro de blocos

## Status
DONE_WITH_CONCERNS (concerns are minor unspecified-edge assumptions; all binding values/signatures from the brief are implemented verbatim — see Concerns).

## What was implemented
- `src/lib.rs`: `pub mod block;` (only line).
- `src/block.rs`:
  - `pub enum Face { Top, Bottom, North, South, East, West }` with `normal(self) -> [i32; 3]` using the brief's fixed convention (Top `[0,1,0]`, Bottom `[0,-1,0]`, North `[0,0,-1]`, South `[0,0,1]`, East `[1,0,0]`, West `[-1,0,0]`).
  - `pub enum Block { Air, Grass, Dirt, Stone, Planks, Log, Leaves, Sand, Glass, Water, Bedrock, Cobblestone }` in the fixed order (ids 0..=11).
  - `Block::from_id(u8) -> Block` (unknown id → `Air`), `id(self) -> u8`, `name(self) -> &'static str`, `canonical_name(self) -> &'static str` with all 12 `minecraft:*` values from the brief.
  - `is_opaque` (all except Air/Glass/Water), `is_solid` (opaque + Glass + Leaves), `is_transparent` (Glass/Water/Air).
  - `tile(self, face) -> u16`: Grass Top 0 / sides 1 / Bottom 2; Dirt 2; Stone 3; Planks 4; Log sides 5 / Top 6; Leaves 7; Sand 8; Glass 9; Water 10; Bedrock 11; Cobblestone 12.
  - `pub const HOTBAR: [Block; 9] = [Grass, Dirt, Stone, Cobblestone, Planks, Log, Leaves, Glass, Sand]`.
  - Both enums derive `Clone, Copy, Debug, PartialEq, Eq` (needed by consumers/tests; no contract change).
- `#[cfg(test)]` tests in `src/block.rs`: id roundtrip for all 12 blocks (+ unknown ids 12/255 → Air), Water/Glass/Air/Leaves/Grass opaque/solid/transparent flags, grass tile per face, all other tiles, all 12 canonical names (incl. the brief-required `Grass == "minecraft:grass_block"`, `Log == "minecraft:oak_log"`), face normals, HOTBAR contents.
- `src/main.rs` untouched. No git commit (per ruling: no git on this machine). No extra modules (no worldgen/mesher).

## TDD evidence

Build prefix used in every cargo command (PowerShell, workdir `voxel-skeleton`):
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`

### RED — `cargo test --lib block` (tests written, implementation absent)
Result: FAIL (exit 1), expected because `Block`, `Face` and `HOTBAR` did not exist yet.
Excerpt:
```
error[E0425]: cannot find type `Block` in this scope
 --> src\block.rs:5:17
error[E0425]: cannot find value `HOTBAR` in this scope
error[E0433]: cannot find type `Block` in this scope
...
error: could not compile `voxel_skeleton` (lib test) due to 84 previous errors; 1 warning emitted
```

### GREEN — `cargo test --lib block` (after implementation)
```
Compiling voxel_skeleton v0.1.0
Finished `test` profile [unoptimized + debuginfo] target(s) in 4.77s
running 7 tests
test block::tests::block_face_normals ... ok
test block::tests::block_grass_tiles_by_face ... ok
test block::tests::block_canonical_names ... ok
test block::tests::block_hotbar ... ok
test block::tests::block_ids_roundtrip ... ok
test block::tests::block_tiles ... ok
test block::tests::block_water_and_glass_flags ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

### Full suite — `cargo test --lib`
Same 7 tests, all passing (`7 passed; 0 failed`). No failures, no warnings in the lib test build.

## Files changed
- Created: `src/lib.rs`
- Created: `src/block.rs`
- Created (this report): `.superpowers/sdd/2026-12-12-rust-voxel-skeleton/task-1-report.md`
- Unchanged: `src/main.rs`, `Cargo.toml`

## Self-review against the brief's interface list
- Face variant order and all six `normal()` values: match brief exactly. ✓
- Block variant order (ids 0..=11), `from_id` fallback to Air, `id()`: match. ✓
- `canonical_name()`: all 12 `minecraft:*` strings match brief exactly. ✓
- `is_opaque` / `is_solid` / `is_transparent`: match brief parentheticals (Leaves is opaque — also corroborated by the plan's T3 note "folhas … alfa cheio, pois é opaca"). ✓
- `tile()`: all specified tile ids match (grass 0/1/2, dirt 2, stone 3, planks 4, log 5/6, leaves 7, sand 8, glass 9, water 10, bedrock 11, cobble 12). ✓
- `HOTBAR`: exact order/contents from brief. ✓
- `lib.rs` declares the module; `main.rs` untouched; nothing extra implemented. ✓

## Concerns (unspecified edges — flagged for controller review, not silently varied on specified values)
1. `Block::name()` values are not enumerated anywhere in the brief/plan. Chosen: lowercase variant names (`"air"`, `"grass"`, `"planks"`, `"log"`, `"cobblestone"`, …). If a later task expects different strings (e.g. canonical suffixes), this is a one-line-per-variant change.
2. `Log.tile(Face::Bottom)`: brief specifies only "lado 5 / topo 6". Implemented Bottom → 6 (end-grain on both ends, as in Minecraft). If Bottom was meant to be 5, test + impl change together.
3. `Air.tile(...)`: not specified; implemented as 0 (unused — Air is never meshed). No test asserts it.
