# F8b — Mob physics rewrite to the fixed-tick Minecraft model

**Status:** complete (`src/main.rs` only). Full `cargo test`: **304 lib passed, 103 bin
passed, 0 failed** (was 304 + 99 before; 4 new mob tests). All 10 mob tests green, no old
test re-pinned.

**Files changed:** `voxel-skeleton/src/main.rs` (only).

## Root cause of the "animals bug when climbing a block"

`step_mob` teleported the mob **+1.0 block in Y** whenever the horizontal destination was
blocked and the cell above it was free (`mob.pos[1] += 1.0`, old main.rs:1152-1155). Three
faults compounded:

1. **Teleport, not a jump.** The mob popped up a full block instantly: no arc, no gravity,
   no AABB validation on the Y move (only the horizontal destination cell was tested), so a
   mob could be shoved into a block face or onto a sliver of a ledge.
2. **Fight with the ground scan.** Landing used `mob_ground_top` (a column scan from the
   mob's centre cell). After a teleport the centre could sit over a different column than
   the AABB, so the next frame snapped the mob back down and the following frame teleported
   it up again - the visible up/down jitter/stuck loop at ledges and walls.
3. **No inertia model.** Gravity was a continuous 28 b/s^2 integrator with no drag and no
   terminal velocity; horizontal movement set the position directly each frame.

The rewrite deletes the teleport entirely: a blocked mob now gets the vanilla 0.42 jump
impulse and gravity carries the arc (apex 1.2522) over the one-block ledge.

## Tick model (mirrors `src/player.rs` / F8a)

`step_mob` is an accumulator: `tick_accumulator += dt.clamp(0, 0.25)`, whole 1/20 s ticks
run back to back (max 5), leftover fraction carried. AI timers, walk-anim, flap and graze
stay per frame (they already scale by `MOB_TICK_HZ`).

One tick (`mob_tick`, main.rs:1225): horizontal accel from the AI state speed ->
`mob_move_axis(0)`, `mob_move_axis(2)` -> jump if grounded && moving && an axis was blocked
-> `mob_move_axis(1)` -> gravity + drag. Axis moves are AABB-based (species half-width
0.45 / chicken 0.2, species height) with the same inset (1e-3) `mob_cell_blocked` uses, so a
face clamped onto a cell boundary is touching, not overlapping.

**Ordering note:** the task bullet said `vy -= 0.08` *before* the move. That ordering gives
an apex of only **0.849** blocks (first move 0.34 instead of 0.42), which cannot clear a
one-block wall - the required jump test is impossible under it. I used the vanilla/player
ordering documented in the F8a report ("accel/jump → move → gravity & drag"), which pins the
apex at 1.2522. Everything else from the bullet is exact: gravity 0.08, drag 0.98 after the
move, `vy = 0` on vertical collision, terminal by drag only.

## Constants (all per tick, blocks) - main.rs:1001-1026

| constant | value | note |
|---|---|---|
| `MOB_TICK` | 0.05 s | 1/20 s, shared with `MOB_TICK_HZ` |
| `MOB_MAX_TICKS_PER_UPDATE` | 5 | same anti-spiral cap as the player |
| `MOB_MAX_FRAME_DT` | 0.25 s | accumulator clamp |
| `MOB_TICK_EPSILON` | 1e-6 | float remainder slack |
| `MOB_GRAVITY_PER_TICK` | 0.08 | vanilla gravity |
| `MOB_VERTICAL_DRAG` | 0.98 | terminal fall 3.92 b/tick (78.4 b/s), no hard clamp |
| `MOB_JUMP_VELOCITY` | 0.42 | apex 1.2522 |
| `MOB_GROUND_FRICTION` | 0.546 | 0.6 x 0.91 |
| `MOB_AIR_FRICTION` | 0.91 | |
| `MOB_WALK_PER_TICK` | 0.2 | wander (4 b/s) |
| `MOB_FOLLOW_PER_TICK` | 0.24 | follow (4.8 b/s) |
| `MOB_FLEE_PER_TICK` | 0.3 | flee (6 b/s) |
| `MOB_COLLIDE_EPS` | 1e-3 | AABB inset on every face |

Acceleration is `speed x (1 - friction)` so the steady state is exactly the state speed
(same derivation as the player). Horizontal speed per state replaces the old
`MOB_WALK_SPEED`/`MOB_FOLLOW_SPEED`/`MOB_FLEE_SPEED`; `MOB_GRAVITY` (28.0) is gone.

## Changes by area

- `Mob.vel` doc + `Mob.tick_accumulator` field (`main.rs:951-978`); initializers at
  `main.rs:1457` (spawn) and `main.rs:6934` (test helper).
- Constants block `main.rs:1001-1026`.
- Old `step_mob` replaced by `mob_solid_colliders` (`main.rs:1144`), `mob_move_axis`
  (`main.rs:1190`), `mob_tick` (`main.rs:1225`) and the accumulator `step_mob`
  (`main.rs:1274`).
- Untouched: `update_mobs` state machine/timers/graze/flap/anim/despawn, `try_spawn_mob`,
  spawn table/light rules, `mob_cell_blocked`, `mob_ground_top`, `attack_mob`, `feed_mob`,
  `aim_mob`, `tick_mobs`, rendering/`pose_at`.

## Tests

Extended: `mob_falls_and_lands_on_the_floor` now also asserts the grounded gravity residual
(`vel.y = -0.08*0.98`) and that the mob stays on the floor for 120 more frames.

New:
- `mob_blocked_by_one_block_wall_jumps_over_it` (main.rs:7076) - the RED test (failed on
  the old code with max_y = 12.0, the teleport). Wall at x=10, one block tall, floor top
  y=11. Trace: mob walks east, clamps at x=9.55, jump sets vy=0.42; y goes
  11.42 -> 11.753 -> 12.001 -> ... apex 12.2522 (above the 12.0 wall top), x stays clamped
  until the AABB clears y=12, then the mob lands on the wall top, walks east and drops to
  y=11 on the far side. Asserts `max_y > 12.0`, ends at x>11.5, y=11, on_ground, and
  `!mob_cell_blocked` **every tick** (never inside a solid block).
- `mob_walking_off_a_ledge_does_not_jitter_or_step_back_up` (main.rs:7108) - one-block
  platform, walks off: y never increases, x never snaps back, settles at y=11.
- `mob_physics_runs_on_the_fixed_tick_accumulator` (main.rs:7001) - 3 x 1/60 s == one
  MOB_TICK; a 10 s frame is capped at 5 ticks.
- `mob_fall_speed_approaches_drag_terminal_without_a_hard_clamp` (main.rs:7028) - after 300
  ticks of free fall `vel.y` is within 0.01 of -3.92 (drag-capped, no clamp constant).

## Concerns

1. **Ordering deviation** from the literal bullet (gravity before move) is deliberate and
   argued above; without it a 1-block ledge is not clearable.
2. `update_mobs` still clamps `dt` to the frame `MAX_DT` (0.05 s) before `step_mob`, so in
   game the accumulator runs at most one tick per frame (the 5-tick cap only matters for
   direct calls). That is the existing frame-dt discipline, unchanged.
3. `Mob.vel` is now blocks/tick (was blocks/s). Only `step_mob` and tests read it - verified
   by grep - so no external contract broke, but it is not the Player::vel per-second unit.
4. The old `pos[1].max(0.0)` floor is gone (it would be a hard position clamp). A mob that
   leaves the loaded world now falls without a bottom stop - despawn is horizontal-distance
   only and void handling was out of scope, so this is left as a documented gap.
5. A jumping mob has no horizontal momentum left (the wall collision zeroed the axis), so it
   lands on top of a 1-block wall and walks off the far side rather than clearing it in one
   arc - the same behavior as vanilla pigs, and the required test's end state.
