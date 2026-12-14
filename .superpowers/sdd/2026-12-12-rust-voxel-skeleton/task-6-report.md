# Task 6 Report — Player: physics, flight and edit rules (AABB)

## Implementation summary

Created `src/player.rs` implementing the brief's binding contract exactly:

- `InputState { forward, back, left, right, jump, down }` (all `pub bool`, `#[derive(Default)]` → all false).
- `Player { pos, vel, yaw, pitch, on_ground, flying }` with `pos` = centre of the feet;
  `Player::new(spawn)` zeroes vel/yaw/pitch and clears `on_ground`/`flying`.
- `eye_pos()` = `pos + [0, 1.62, 0]`; `look_dir()` =
  `[sin(yaw)*cos(pitch), sin(pitch), cos(yaw)*cos(pitch)]` (yaw 0 = +Z, pitch > 0 looks up).
- Associated functions `Player::half_width() -> 0.3` and `Player::height() -> 1.8`.
- `block_cell_intersects_player(player, cell)`: strict AABB×cell overlap on all three axes
  (touching faces do not count), cell AABB `[x,x+1)×[y,y+1)×[z,z+1)`.

### `update(world, input, dt)` behaviour

- `dt` clamped to `[0.0, 0.05]` inside `update`.
- Horizontal velocity is set directly (no acceleration) from the yaw basis
  forward = `[sin(yaw), 0, cos(yaw)]`, right = `[-cos(yaw), 0, sin(yaw)]`:
  4.3 m/s walking, 10 m/s flying. The combined wish direction is normalised so the
  horizontal speed magnitude stays at the stated speed on diagonals.
- Vertical velocity: gravity 28 m/s² with terminal velocity −40; jump sets `vel.y = 8.5`
  only when grounded; flying ignores gravity and `jump`/`down` set `vel.y = ±10`;
  water in the feet cell uses gravity ×0.25 and `jump` sets `vel.y = 3.0` (swim) instead
  of gravity/jump. Flight takes precedence over water when both apply.

### Collision approach (axis-separated, x → z → y)

After setting velocities, the player is moved along one axis at a time. For each axis the
solid cells strictly overlapped by the player AABB (0.6 wide, 1.8 tall from the feet,
sampled over the floored AABB cell range) are collected via `World::get_block(...).is_solid()`.
On overlap the position is snapped to the nearest colliding block boundary along that axis
(min cell face when moving positive, max cell face + 1 when moving negative; for Y the feet
land exactly on the block top, or the head stops height below a ceiling) and that axis'
velocity is zeroed. A downward Y collision sets `on_ground = true`; `on_ground` is reset to
`false` immediately before the Y axis each update, while the jump decision uses the previous
update's `on_ground` value (otherwise a standing player could never jump). Strict overlap
means standing exactly on a floor face does not count as a wall for horizontal axes.

## TDD evidence

All cargo commands used the mandatory prefix:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`

Synthetic-world test helper: `World::new`, `ensure_chunk(0, 0)`, sweep the whole chunk to
`Air` with `set_block`, then build floor/walls/water as needed. 10 tests in `src/player.rs`:
new/defaults/eye/look/dimensions, landing on floor top with `on_ground`, jump leaves ground
and returns over ~2 s at 60 Hz, terminal velocity without blocks, flying jump/down/hover,
`block_cell_intersects_player` (feet cell true, above-head cell false, supporting cell below
only touches), wall blocking the +X axis at `pos.x = 9.7`, forward/right basis + walk speed,
water swim-up and ×0.25 gravity, and dt clamping.

### RED — `cargo test --lib player` (stub implementation: no-op `update`, constant `look_dir`, `block_cell_intersects_player = false`)

```
running 10 tests
test player::tests::block_cell_intersects_player_feet_and_above_head ... FAILED
test player::tests::falling_without_blocks_reaches_terminal_velocity ... FAILED
test player::tests::dt_is_clamped_to_0_05_inside_update ... FAILED
test player::tests::falling_lands_on_floor_top_and_on_ground ... FAILED
test player::tests::flying_jump_rises_and_down_descends_without_gravity ... FAILED
test player::tests::forward_and_right_match_yaw_basis_and_walk_speed ... FAILED
test player::tests::new_defaults_eye_look_and_dimensions ... FAILED
test player::tests::jump_leaves_ground_and_returns ... FAILED
test player::tests::wall_ahead_blocks_horizontal_axis ... FAILED
test player::tests::water_swim_up_and_reduced_gravity ... FAILED
test result: FAILED. 0 passed; 10 failed; 0 ignored; 0 measured; 49 filtered out
```

(The run first printed "Blocking waiting for file lock on build directory" from the parallel
mesher agent — expected, not a failure.)

### GREEN (focused) — `cargo test --lib player`

First full implementation run: 9 passed, 1 failed. The failure was in my water test's
expectation, not the physics: after releasing swim-jump the upward velocity (+3) decays at
7 m/s², so the player briefly keeps rising (~0.6 m) before sinking; the test asserted
`pos.y < risen` after 0.5 s. Fixed the test to assert `vel.y ≈ −0.5` after 0.5 s and
`vel.y ≈ −4.0` with `pos.y < risen` after 1.0 s. Re-run:

```
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out
```

### Full suite — `cargo test --lib`

```
running 59 tests
test result: ok. 59 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Includes the parallel T4 mesher tests (13) — all green, no transient failures.

## Files changed

- Created: `src/player.rs` (implementation + `#[cfg(test)]` tests).
- Modified: `src/lib.rs` — added only `pub mod player;` (file re-read immediately before the
  one-line edit; `pub mod mesher;` from the parallel agent was already present and untouched).
- No other files touched (`mesher.rs`, `world.rs`, `block.rs` unchanged).

## Self-review findings (vs the brief's interface list)

- Signatures/values verified one by one: `InputState` fields + `Default`, `Player` fields,
  `new`, `eye_pos` (+1.62), `look_dir` formula, associated `half_width()`/`height()`,
  `update(&mut self, world: &World, input: &InputState, dt: f32)`, axis order x/z/y,
  speeds 4.3 / 10, gravity 28, terminal −40, jump 8.5, fly 10, swim 3, dt clamp 0.05,
  `block_cell_intersects_player` strict overlap. All match.
- Right-vector formula `[-cos(yaw), 0, sin(yaw)]` implemented verbatim; verified by test
  (yaw 0 + `right` input → −X at 4.3 m/s). T7 must use this same basis for its camera.
- Edge cases exercised: exact-touch faces are non-overlapping (standing on a floor doesn't
  block horizontal movement; placing under the feet plane is not an intersection),
  negative coordinates use `floor()` cell sampling, ceiling/floor snapping is exact
  (integer block tops are exact in f32, landing asserts `pos.y == 11.0`).

## Concerns / interpretations (documented, no contract breakage)

1. Diagonal input is normalised so horizontal speed magnitude equals 4.3/10 m/s. The brief
   states the speeds but does not explicitly discuss diagonals; single-axis behaviour is
   unaffected either way.
2. Jump gating uses the previous update's `on_ground` (reset happens just before the Y axis,
   per the brief). A player who presses jump on the exact frame after leaving a ledge does
   not jump — standard grounded-only jump.
3. The dt clamp also floors at 0.0 (`dt.clamp(0.0, 0.05)`); negative dt would otherwise
   rewind physics. No effect for dt ≥ 0.
4. No movement substepping: with dt clamped to 0.05 the largest per-axis displacement is
   2.0 (terminal fall), less than player height (1.8) + one block (1.0), so a 1-thick floor
   or wall cannot be tunnelled through in one update; horizontal flight moves ≤ 0.5/update.
5. `rustfmt` is not installed for this toolchain, so formatting was done manually to match
   surrounding style; `cargo test` compiles warning-free for this module.
