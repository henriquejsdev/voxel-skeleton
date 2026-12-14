# F8a — Player physics rewrite to Minecraft Java constants

**Status:** complete for the PLAYER side (`src/player.rs` only). 27/27 player tests pass,
296/296 lib tests pass. The bin suite has one failure in `src/main.rs`
(`hand_arm_corners_project_inside_ndc_at_rest`, hand-render geometry) that is unrelated to
player physics and is owned by the parallel `main.rs` agent.

**Files changed:** `voxel-skeleton/src/player.rs` (only).

## Model

Fixed 20 Hz tick driven by an accumulator inside `Player::update(world, input, dt)`
(`src/player.rs:163`). `dt` is clamped to 0.25 s (5 ticks, spiral-of-death guard); whole
ticks run back to back and the leftover fraction is carried to the next call. One tick
(`src/player.rs:183`) integrates in vanilla order:

1. wish direction (yaw basis, normalized) → jump impulse → horizontal acceleration;
2. move x, then z, then y (collisions clamp the AABB and zero that axis);
3. gravity and drag applied **after** the move (this ordering is what makes the jump apex
   1.2522 blocks: the first airborne tick moves the full 0.42 before gravity touches it).

`vel` is blocks/second = Minecraft `deltaMovement` at the end of the last tick × 20
(post-drag). Horizontal displacement of the next tick is `vel/20 + accel`, vertical is
`vel/20` before that tick's gravity.

## Constants (all per tick, blocks)

| constant | value | source | line |
|---|---|---|---|
| `TICKS_PER_SECOND` | 20 | Minecraft tick rate | player.rs:9 |
| `MAX_TICKS_PER_UPDATE` | 5 | accumulator anti-spiral cap | player.rs:13 |
| `GRAVITY_PER_TICK` | 0.08 | vanilla gravity b/t² | player.rs:20 |
| `VERTICAL_DRAG` | 0.98 | vanilla vertical drag | player.rs:21 |
| `JUMP_VELOCITY` | 0.42 | vanilla jump impulse | player.rs:23 |
| `SPRINT_JUMP_BOOST` | 0.2 | vanilla sprint-jump forward kick | player.rs:25 |
| `GROUND_FRICTION` | 0.546 (0.6×0.91) | slipperiness × air friction | player.rs:27 |
| `AIR_FRICTION` | 0.91 | vanilla air friction | player.rs:28 |
| `WALK_SPEED_PER_TICK` | 0.21585 | 4.317 m/s ÷ 20 | player.rs:31 |
| `SPRINT_SPEED_PER_TICK` | 0.2806 | 5.612 m/s ÷ 20 | player.rs:32 |
| `WALK_ACCEL` | ≈0.098 | `speed × (1 − friction)` → terminal = 4.317 m/s | player.rs:34 |
| `SPRINT_ACCEL` | ≈0.1274 | same derivation → 5.612 m/s | player.rs:35 |
| `AIR_ACCEL` | 0.02 | vanilla air control | player.rs:37 |
| `WATER_DRAG` | 0.8 | vanilla-ish water drag | player.rs:39 |
| `WATER_GRAVITY` | 0.02 | water gravity | player.rs:40 |
| `WATER_UP_ACCEL` | 0.04 | jump-in-water impulse | player.rs:41 |
| `WATER_ACCEL` | 0.02 | swim horizontal accel | player.rs:42 |
| `SNEAK_SPEED` | 1.31 m/s | pinned cap, kept (≈vanilla crouch) | player.rs:48 |
| `FLY_SPEED` | 10.0 | kept from pre-rewrite (creative flight) | player.rs:49 |
| `EYE_HEIGHT` / `SNEAK_HEIGHT` / `SNEAK_EYE_HEIGHT` | 1.62 / 1.5 / 1.27 | unchanged | player.rs:44-46 |

Note: the acceleration is `speed × (1 − friction)`, not the raw 0.1/0.13, because with a
move-then-friction ordering `a/(1−f)` is the steady-state displacement; 0.1/0.13 would
overshoot to 4.405/5.727 m/s. 0.098/0.1274 reproduce the documented 4.317/5.612 exactly.

## Changes by area

- Constants block rewritten (`player.rs:5-49`): removed `WALK_SPEED`, `SPRINT_SPEED`,
  `GRAVITY`, `JUMP_SPEED`, `SWIM_SPEED`, `TERMINAL_VELOCITY`, `MAX_DT`.
- `Player` gains private `tick_accumulator` (`player.rs:117`); public field set unchanged
  (`pos`, `vel`, `yaw`, `pitch`, `on_ground`, `flying`, `sprinting`, `sneaking`).
- `tick_fraction()` added (`player.rs:153`) for a future render-layer interpolation.
- `update()` → accumulator + `tick()` loop (`player.rs:163`).
- New `tick()` (`player.rs:183`) and `finish_move()` (`player.rs:322`) for events/fall-peak.
- `move_axis()` behavior unchanged; step-up note added (`player.rs:360`).
- Water: drag 0.8 on all axes, gravity 0.02, swim-up 0.04, horizontal accel 0.02.
- Sneak: 1.31 m/s cap (hard clamp, also in air), never sprints, height 1.5 / eye 1.27 and
  edge protection untouched.

## Events contract (preserved)

`PlayerEvents` fields unchanged and still consumed by main:
`sprinted_distance` (horizontal distance accumulated while `sprinting`), `swam_distance`
(3D distance while feet are in water), `jumped` / `sprint_jumped` (true if any tick in the
frame jumped), `landed_fall_distance` (fall from the airborne peak; **summed** when a frame
contains more than one landing, otherwise identical to the old single value).

## Tests

`cargo test --lib player::tests` → **27 passed, 0 failed**. `cargo test --lib` → **296
passed, 0 failed**. Full `cargo test` → bin: 79 passed, 1 failed (the unrelated `main.rs`
hand test above).

New tests: `fixed_tick_walk_speed_matches_minecraft_4_317`,
`fixed_tick_sprint_speed_matches_minecraft_5_612`, `jump_apex_is_about_1_25_blocks`,
`fixed_tick_is_deterministic_across_call_patterns`,
`accumulator_runs_one_tick_per_twentieth_of_a_second`,
`frame_dt_is_clamped_to_five_ticks`, `sprint_jump_adds_vanilla_0_2_boost`.

Adapted (same intent, new model): tests that pinned the old continuous integrator's exact
velocities (walk/sprint/jump/swim/sneak stored delta, dt clamp 0.05, water decay) now pin
the new tick values or measure steady-state displacement; `sneak_is_ignored_while_flying…`
uses a tick-sized dt because a 1/60 s frame no longer contains a tick. Unchanged:
sneak height/eye/edge, wall clamps, fall events, flying, water landing, block intersection.

## What the mob task in main.rs should mirror

- The same tick constants and the same ordering: accel/jump → move (x, z, y) → gravity &
  drag. Mob gravity/drag are the same 0.08/0.98 family (quadrupeds use the same vanilla
  gravity; babies/small mobs share it).
- `on_ground` = downward AABB clamp from the Y axis pass; jump gated on last tick's value.
- Ground friction 0.546 / air 0.91, water drag 0.8 + gravity 0.02.
- No auto step-up: 1-block steps are not climbable, which is why mobs "bug out" at a block
  edge today — a mob needs a jump (0.42) to clear one block, and a 0.42 jump apex is 1.25.
- Keep public `vel` per-second (tick × 20) if the mob exposes one; integrate per tick.

## Concerns

1. `vel` semantics changed: it is end-of-tick deltaMovement (post-drag) in blocks/s, not
   the instantaneous movement speed. No gameplay code reads `player.vel` (only a respawn
   unit test writes it), but the mob/mirror code should not assume `vel` equals m/s.
2. No partial-tick render interpolation: extrapolating into `pos` would double-count time
   (the next tick integrates from the extrapolated position), and a display/view split
   would change the public `pos` contract main.rs depends on. Position updates at 20 Hz;
   `tick_fraction()` is exposed for a render-layer interpolation follow-up.
3. Frame dt clamp moved from 0.05 to 0.25 s (5 ticks). A frame longer than 250 ms makes the
   world slow down instead of catching up.
4. Water movement is now much slower (vanilla-ish): ~2 m/s horizontal / swim-up, ~1.6 m/s
   sink. Feeding, escaping a pool, and `swam_distance` exhaustion values shift accordingly.
5. The explicit terminal-velocity clamp (−40 b/s) is gone; drag caps the fall at −78.4 b/s
   (vanilla). The `y < −10` respawn threshold is unaffected.
6. The bin test `hand_arm_corners_project_inside_ndc_at_rest` fails at main.rs:6425; it is
   hand-render geometry, untouched by this change, and belongs to the main.rs agent.
