# Task 4 — Item entities + Q drop/pickup — report

Status: done. Binary crate only (`src/main.rs`, `src/render.rs`); `src/inventory.rs` untouched (existing `add_item`/`return_stack_to_inventory` were sufficient). No forbidden files touched (`menu.rs`/`world.rs`/`mesher.rs`/`texture.rs`/`block.rs`/`model.rs`/`entity.rs`/`player.rs`/`resourcepack.rs`/`lib.rs`/`Cargo.toml`).

## Runtime (`main.rs`)

- `ItemEntity { stack: ItemStack, pos: [f32;3] /* centre */, vel, age, on_ground }` in `App.item_entities: Vec<ItemEntity>`. Runtime-only: never saved; cleared in both world-switch entry points (`start_loading`, `load_ephemeral_backdrop`).
- Physics (`step_item_entity`, `dt` clamped to frame `MAX_DT`): gravity 28 (player's family), terminal −40; per-axis horizontal move cancelled when the destination centre cell is solid (no step-up/wall clip at centre height); landing by column scan (`item_ground_top`: highest solid at/below centre cell → rest at top + `ITEM_REST_OFFSET` 0.15); grounded horizontal damping `exp(−6·dt)`; support removal → falls again. Entities in unloaded chunks hold position (age still advances); `pos.y < −10` despawns.
- Despawn: age ≥ 300 s (`ITEM_DESPAWN_AGE`) or below `ITEM_VOID_Y`.
- Pickup (`update_item_entities(world, items, inventory, player_pos /*feet*/, dt)`): after stepping, age ≥ 0.5 s (`ITEM_PICKUP_MIN_AGE`) and centre distance to player body centre (feet + 0.9) ≤ 1.2 (`ITEM_PICKUP_RADIUS`) → `return_stack_to_inventory` (existing helper): stackables top existing stacks to 64 then empty slots, leftover stays on the ground as a reduced entity; worn tools land whole with durability in the first empty slot, else stay put. No duplication (leftover returned, never re-added).
- Q (`KeyCode::KeyQ` in gameplay-only `handle_key`, so never in menus/pause/inventory): `drop_selected_item` takes 1 from the selected hotbar slot — tools via `take_selected` (durability preserved), others via `decrement_selected` — and spawns at eye + look·0.5 with vel = look·2.5 + up·1.5. Both survival and creative consume the unit (documented simplification); empty/Air selected slot = no-op. Ticked only while playing (frozen under screens, like other gameplay).
- Free helpers factored for tests / T3 reuse: `push_item_entity(&mut Vec<ItemEntity>, ItemStack, pos, vel) -> bool`, `step_item_entity`, `update_item_entities`, `drop_selected_item`.

## Spawn API for the mob task (T3)

```rust
// App methods (main.rs); call from within App/impl code:
fn spawn_dropped_item(&mut self, item: Item, count: u8, pos: [f32; 3], vel: [f32; 3]) -> bool
fn spawn_dropped_stack(&mut self, stack: ItemStack, pos: [f32; 3], vel: [f32; 3]) -> bool
```

- `spawn_dropped_item` (primary for mob drops): count clamped 1..=64; tools forced count 1 at full durability; returns `false` only for `Item::Block(Block::Air)` (spawns nothing). `pos` = entity centre (e.g. mob pos + ~0.5 y), `vel` blocks/s (zero = falls from rest).
- `spawn_dropped_stack`: exact stack (preserves tool durability, used by Q); same clamping/Air rules.
- Both carry `#[allow(dead_code)]` until T3 consumes them. `age` starts 0 (0.5 s pickup immunity applies to mob drops too).

## Rendering (`render.rs`)

Choice made (documented simplification decided per brief, then upgraded where cheap): block items are a real mini cube, but through the *atlas*, not the entity-mesh path — the entity texture cache is keyed by species with no atlas bind group, whereas the world bind group already samples the atlas. So:

- `build_item_entity_vertices(&[ItemDraw]) -> (cubes, sprites)` (pure, unit-tested). `ItemDraw { item, pos, age, light }` built per frame in `main` (light sampled at the entity cell like the F6 preview; hidden on Title/Select/Create/Loading, frozen-visible on pause/inventory backdrops).
- Block items: 0.25 cube spinning around Y, per-face atlas tiles (`Block::tile(face)`) and mesher-like face shades (top 1.0 / bottom 0.55 / N-S 0.65 / E-W 0.8), drawn with the opaque pipeline on the atlas bind group. Glass cubes keep the shape but go to the transparent list (alpha tiles); block `Water` (cannot normally exist as an item) falls back to a flat sprite.
- Flat items: vertical quad (half 0.13) spinning around Y at `item_spin_angle(age) = age · 2.0`, sampling `Item::icon_tile()` (same path as the HUD), drawn double-sided (every pipeline here culls nothing) with the transparent (alpha-blend) pipeline so transparent atlas pixels show through.
- Bob: `item_bob_offset(age) = sin(age · 4.0) · 0.08` added to Y at render only.
- `Renderer::set_item_entities(cubes, sprites)` stores per-frame vertex vecs; drawn after opaque chunks + player model, sprites before transparent chunks (same per-frame buffer pattern as entity preview/player model).

## TDD evidence

RED first, then GREEN, per plan:

1. Initial RED: 10 new tests (8 `main.rs` + 2 `render.rs`) → `cargo test --bin` failed to compile, 45 errors (missing `ItemEntity`/helpers/`ItemDraw`/builders/constants). Tests: landing stays on top solid; falls when support removed; Q reduces stack + look impulse ahead/up; Q tool preserves durability; pickup age/radius gates; pickup tops to 64 leaving remainder when full; pickup fills empty slot after topping; spawn clamps (200→64, tool→1, Air rejected) + despawn at 300 s; flat sprite icon-tile/bob/spin; block mini-cube face tiles/bounds.
2. Glass refinement RED: `item_vertices_glass_cube_goes_to_transparent_list` failed (`glass must not draw opaque-solid`) → routed glass cubes to the transparent list → green.
3. Edge RED: unloaded-chunk void-fall + below-void linger both failed → guards added (`world.loaded` hold, `ITEM_VOID_Y` despawn) → green.
4. Final: `cargo test` exit 0 — lib 278 passed, bin 57 passed (44 pre-existing + 13 new), doc-tests 0. `rustfmt`/`clippy` components are not installed for this toolchain (`stable-x86_64-pc-windows-gnu`), so those checks were not run (not installed to avoid disturbing parallel agents).

## Self-review

- Gating: Q only reachable via `handle_key` (no screen open); tick only in `playing`; draw list empty on title/select/create/loading; entities drawn frozen behind pause/inventory like other world objects.
- World switch: cleared in `start_loading` and `load_ephemeral_backdrop` (the two swap paths); boot starts empty; exiting to title keeps the (hidden, unsaved) list for the same loaded world — correct.
- No-loss pickups: full-inventory partial pickup leaves the exact remainder entity; tool pickup never recreates a full-durability copy (exact stack placement).
- Forbidden files untouched; parallel footer-fix agent's `menu.rs`/snapshot work not overlapped (draw/debug snapshot code in `main.rs` was only appended to, not edited).

## Concerns

1. No visual/GPU smoke in this environment (headless subagent): geometry/pipelines are unit-tested and follow the entity-preview buffer pattern, but T9 screenshots should verify spin/bob look, glass transparency, and item scale in-world.
2. Physics is deliberately simple: horizontal collision only at the centre cell (no step-up onto 1-high ledges — item rests against the step; high velocities could tunnel, bounded by toss/mob-drop speeds), no water buoyancy (sinks to the bottom), landing scan starts at the centre cell.
3. Spin/bob constants (`ITEM_SPIN_SPEED` 2.0 rad/s, bob freq 4.0, amplitude 0.08) are documented choices for 0.11, not jar values — T1 research may supersede them; they are single constants in `render.rs` for easy retuning.
4. Creative Q with an empty selected slot (HOTBAR palette block, no stack) is a no-op — there is no stack to consume/drop.
5. Pickup radius is centre-to-centre (player feet + 0.9): standing on the same ground as a resting item leaves ~0.94 blocks of horizontal budget (0.75 of the 1.2 is vertical). May feel tighter than vanilla AABB pickup; retune `ITEM_PICKUP_RADIUS` after smoke if needed.
6. Item↔item merging not implemented: each drop is its own entity (mob multi-drops will spawn several neighbouring entities). Out of plan scope for T4; note for T3/T9.
7. Per-frame vertex-buffer creation follows the existing preview pattern; fine at expected drop counts, revisit only if counts grow large.

## Fix round 1

Review fixes (localized to `src/main.rs` + `src/render.rs` and their tests; launcher/menu/world/entity untouched):

1. **Terminal-velocity tunneling — swept landing scan** (chosen over clamping per-step travel, so terminal velocity itself is preserved). `item_ground_top(world, pos, prev_y)` (`src/main.rs:659`) now scans down from `max(new_centre_cell, prev_centre_cell)` (clamped to `CHUNK_Y-1`), covering every cell swept between the previous and new centre; `step_item_entity` captures `prev_y` before the vertical move (`src/main.rs:708`) and passes it in. One `MAX_DT` step at terminal velocity travels 2.0 blocks and can no longer skip a 1-block-thick platform. Documented on both `item_ground_top` and `step_item_entity`.
2. **Bob-trough clipping — rest offset raised to 0.22, single-sourced in render.** New `pub(crate) const ITEM_MIN_REST_OFFSET = ITEM_SPRITE_HALF + ITEM_BOB_AMPLITUDE + 0.01` (`src/render.rs:65`; derivation documented there: sprite half 0.13 > cube half 0.125, + bob 0.08 + 0.01 epsilon; trough clearance = 0.22 − 0.13 − 0.08 = 0.01 for sprites, 0.015 for cubes). `main`'s `ITEM_REST_OFFSET` now aliases it (`src/main.rs:600`, was 0.15 — trough clipped 0.055/0.06 into the support). All existing landing/pickup tests use the constant symbolically and pass unchanged.
3. **Spawn docs** (`src/main.rs:1862-1866` `spawn_dropped_item`, `src/main.rs:1884-1886` `spawn_dropped_stack`): `pos` is now documented as "the entity centre (not feet)" in both App spawn methods before T3 consumes them.

Tests (RED first, then GREEN):

- RED: `item_entity_at_terminal_velocity_lands_on_one_thick_platform` (`src/main.rs:4813`) — cleared world, lone stone platform at y=20 over void, entity at terminal velocity from y=29.2 (centre cells 29,27,25,23,21,19 skip cell 20 under the old scan) — plus `item_rest_offset_clears_bob_trough_for_both_shapes` (`src/render.rs:1724`) asserting offset ≥ half-size + amplitude for both shapes and == 0.22. Pre-fix run: compile failure (5 errors, missing `ITEM_MIN_REST_OFFSET`) for the suite run containing both.
- GREEN targeted: `cargo test --bin voxel-skeleton -- terminal_velocity rest_offset_clears item_entity_lands item_entity_falls` → 4 passed.
- GREEN full: `cargo test` exit 0 on the first run (no sibling mid-write rerun needed) — lib 278 passed, bin 59 passed (57 + 2 new), doc-tests 0.
