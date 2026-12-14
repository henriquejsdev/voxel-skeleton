# F3 — Steve model, walk animation, first-person hand

Subagent report, 2026-12-13. Files touched: `src/entity.rs` (tests only),
`src/main.rs`. `src/render.rs` was **not** needed — the hand draw already
binds the player texture + cutout pipeline; only the CPU vertices changed.

## Root causes

1. **No walk animation (F5).** The third-person player model was built with
   the *unposed* builder (`build_entity_layer_mesh`, no pose) and the app had
   no player walk state at all: `App` only carried `bob_phase` for the
   first-person eye. The pose engine (`entity::pose_at` +
   `build_player_mesh_posed`) existed but was never fed for the player.

2. **First-person hand invisible.** The arm quad hung straight down from
   `HAND_ANCHOR = [0.56, -0.52, -0.72]` (y 0..-0.75, only the swing pitch,
   zero at rest). At z = -0.72 with a 70° vertical fov the visible
   half-height is `tan(35°)·0.72 = 0.504`, so the whole quad (y -0.52..-1.27)
   sat below the frustum. There was no base orientation lifting it into view.

3. **Steve texture looked bugged.** Two real defects in the player path:
   - F5 always used **wide** geometry, even for a slim skin (arm front is
     4 px wide in the texture but the slim arm is 3 px → the arm region is
     stretched 4/3 on the mesh).
   - The hand normalized its skin rect by the **uploaded image** size while
     `entity::build_entity_mesh_with_size` normalizes by the **jar layout**
     size. Identical for a 64×64 skin, wrong for an HD skin: a 128×128 skin
     would halve every UV and sample the wrong region.
   The §5 face rects themselves are correct (verified below by a test on
   the emitted UVs), and the inventory doll's UV helper in `menu.rs`
   (`skin_face_uv`, `rect/64`) is also correct — if the doll looks broken
   it is not shared geometry code, it is menu.rs (F4's file).

## Changes

`src/main.rs`
- `1005` `step_walk_anim()`: the research §1 walk blend
  (`target = min(blocks_per_tick·4, 1)`, 0.4/tick approach, position at
  20 ticks/s), extracted so mobs and player share one formula.
- `1260` `update_mobs` now calls `step_walk_anim` (behaviour identical;
  `lerp` is still used for the yaw turn).
- `2354-2364` new `App` fields `player_anim_pos / player_anim_speed /
  player_age`; initialized at `2483-2485`; reset with the other world-local
  state in `start_loading` and the ephemeral/title world path.
- `4281-4291` the fields accumulate every played frame from the player's
  **actual horizontal displacement** (`horizontal`, already computed for
  bobbing but now independent of the bobbing option/perspective).
- `4634-4658` F5 player model: real `AnimState` (walk pos/speed, swing from
  `swing_timer`, `head_pitch = -player.pitch`, `head_yaw = 0` because the
  body follows the look, `age_ticks = player_age·20`) → `pose_at` →
  `build_player_mesh_posed(self.player_skin_slim, …)`. Slim skins now get
  slim arms.
- `1393-1404` hand constants: anchor y -0.52 → **-0.42**, quad 0.25×0.75 →
  **0.2×0.6** (4:12 aspect kept exactly), new `HAND_BASE_PITCH = -70°`.
  The quad now extends **+Y** from the shoulder anchor (texture v0 =
  shoulder, v1 = hand) and the negative X pitch carries the hand end up and
  forward (verified by the NDC test).
- `1455-1477` `hand_arm_uv()`: right-arm front (44,20)-(48,32) wide /
  (44,20)-(47,32) slim, normalized by the **jar** layout size (64×64), with
  the reasoning in the doc comment: an HD skin is a uniform scale of the
  same layout, so `rect·real/jar / real` cancels to `rect/jar`; dividing by
  the real size is only right when real == jar.
- `1479-1499` `hand_rotate()` / `hand_camera_point()`: base pitch + swing
  rotations in one place; the held-block cube and the flat item sprite use
  the same transform (`hand_end` is now the quad's far end,
  `[0.1, 0.6, 0]`).

`src/entity.rs` (tests only, no production change)
- `1717` `uv_bounds` helper; `1734`
  `player_emitted_face_uvs_match_section5_and_hd_normalization`; `1771`
  `player_positive_head_pitch_tips_the_face_down`.

## Tests

Full `cargo test` (both targets) after the final edit:

```
running 304 tests   (lib)
test result: ok. 304 passed; 0 failed; 0 ignored
running 91 tests    (bin)
test result: ok. 91 passed; 0 failed; 0 ignored
```

New tests (all passing):
- `entity::tests::player_emitted_face_uvs_match_section5_and_hd_normalization`
  — emitted (not stored) UV bounds: head front (8,8)-(16,16), right-arm
  front (44,20)-(48,32); front-face V upright (top vertices carry the
  smaller v); a 128×128 upload yields UVs identical to 64×64.
- `entity::tests::player_positive_head_pitch_tips_the_face_down` — documents
  why main negates `Player::pitch`.
- `tests::hand_arm_corners_project_inside_ndc_at_rest` — projects the four
  arm corners through the real `look_at_view_proj` matrix (aspect 16/9,
  fov 70). Captured output:
  ```
  corner 0: ndc = [0.62481475, -0.8330863]
  corner 1: ndc = [0.65412253, -0.6963168]
  corner 2: ndc = [0.19300379, -0.24343243]
  corner 3: ndc = [0.11584698, -0.27420676]
  ```
  Every corner is inside [-1, 1]; the hand-end corners (2, 3) are in the
  lower-right quadrant (x > 0, y < 0), and the hand end is above and
  further than the shoulder.
- `tests::hand_uvs_are_the_right_arm_front_of_the_player_model` — derives
  the expected rect from `model_for(PlayerWide)` instead of duplicating
  numbers; slim keeps the 3-px width.
- `tests::walk_anim_blend_matches_the_mob_formula` — 4.3 blocks/s settles
  at speed ≈ 0.86, sprint clamps to 1, standing decays and only the
  momentum tail moves, dt = 0 is a no-op.

## Concerns

- No live screenshot was possible from this subagent: the hand look is
  verified by projection tests, not by eye. The depth behaviour is
  unchanged (the hand is still depth-tested against the world, so standing
  flush against a wall can clip it) and the arm is still a flat quad, not a
  3D box — both pre-existing documented approximations.
- The 0.6 length (vs the true 12 px = 0.75) shortens the forearm; width was
  scaled with it so the texture is not squashed.
- Sibling agents were mid-write in `texture.rs`/`resourcepack.rs` during my
  runs (`AuxTextures::procedural`, missing `RECIPE_BOOK_TEXTURE_KEYS`); the
  final run above is green across the whole workspace.
- The operator's "Steve texture bugged" may partly be the inventory doll,
  which lives in `menu.rs` (F4). Nothing in the shared entity geometry
  helpers is at fault per the emitted-UV test.
