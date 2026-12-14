# F4b report — mob/entity light sampling (main.rs)

Status: done. Every named light-sample site now samples the entity's body
centre instead of its feet cell.

## Root cause

Mob rendering sampled light at the feet cell, `floor(pos.y)`. Feet rest on a
block top, and physics settles them a fraction below it (e.g. 10.999 on a
floor whose top is 11.0), so `floor` lands in the solid ground block under
the entity. That block has no sky light, so the whole entity shaded dark
even standing in full daylight. The F4 chicken hit it hardest: its legs are
already a thin sliver in the vanilla texture, so a dark tint reads as "no
foot at all".

## Changes (file:line)

- `src/main.rs:1082-1097` new pure helper `entity_light_cell(pos, height)`:
  `[floor(x), floor(y + height*0.5), floor(z)]` — the body-centre cell.
  `height` is feet-to-top (`mob_height`); a zero height samples the point
  itself.
- `src/main.rs:4845-4846` F6 preview entity: `entity_light_cell(pos,
  mob_height(kind))`.
- `src/main.rs:4874-4875` mob loop: `entity_light_cell(m.pos,
  mob_height(m.kind))`.
- `src/main.rs:4948-4953` third-person player model: was the feet cell,
  now `entity_light_cell(self.player.pos,
  mob_height(EntityKind::PlayerWide))` (body centre at +0.9).
- `src/main.rs:5003-5010` item entities (`item_draws`): was the feet cell,
  now `entity_light_cell(e.pos, 0.5)` = `pos.y + 0.25` floored. Resting
  drops hover just above the ground, so the +0.25 sample stays in the air
  cell when `pos.y` settles a hair under the surface. (Item stacks are
  small; half their height is the natural offset and shares the helper.)

## Tests

- `entity_light_cell_samples_the_body_centre_not_the_feet` (bin tests):
  - 0.9-tall mob at y=11.0 samples y=11 (air), not y=10 (floor);
  - 0.7-tall chicken at y=10.999 samples y=11 (the wedged-feet case);
  - 2-block-tall entity at y=11.0 samples y=12 (its centre);
  - X/Z stay the entity's own column.
- TDD: the test was written first against a feet-cell stub and failed with
  `left: 10, right: 11` (the wedged chicken), then passed after the helper
  was fixed.
- Full `cargo test` after the edits: **lib 311 passed**, **bin 109 passed**,
  **0 doc tests**, 0 failed (420 total).

## Concerns

- The first-person hand (`build_hand_vertices`, `src/main.rs:3131-3135`)
  still samples the player's feet cell for the arm and held item. Same
  class of bug, but it was not in this task's named sites; left untouched.
  It should sample the eye cell (`player.eye_pos()`) if fixed later.
- The debug overlay (`DebugInfo` light readout) intentionally keeps the
  player position cell: it reports where the player is, not entity shading.
- No GPU in this environment: no screenshot. Verified by unit test plus the
  full suite; the sample cell is pure arithmetic.
