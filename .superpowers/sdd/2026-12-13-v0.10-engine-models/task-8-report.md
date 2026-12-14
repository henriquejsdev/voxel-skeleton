# Task 8 report — Sistema de modelos de entidade + preview F6

Status: **done**. Entity geometry (pig/cow/sheep+wool/chicken), runtime texture
cache with procedural fallback, and the F6 static preview are implemented,
tested (RED → GREEN), built, and boot-smoked without panic. The live F6 key
press / screenshot was **not** captured (see Concerns) — evidence for the
preview path is unit tests + the clean boot smoke.

## Summary

- New `src/entity.rs`: `EntityKind {Pig, Cow, Sheep, Chicken}` with jar
  `texture_size()` (pig/cow 64×64, sheep/chicken 64×32) and 26.4-pack
  `pack_texture_keys()` (loader key form, research §2.2); literal temperate
  tables in `model_for()`; `build_entity_mesh` / `build_entity_mesh_with_size`
  / `build_entity_layer_mesh` producing `crate::mesher::Vertex` soup
  (6 verts/face, 36/box) with pivot + base-rotation, feet-origin placement,
  body yaw, footprint-UV slicing (mirror flips U per face), mesher shade
  table by dominant world normal, caller-supplied `light` on every vertex.
- `src/render.rs`: entity texture cache + per-(kind, layer) bind groups on
  the **existing world bind-group layout** (uniform + texture + sampler,
  shared NEAREST atlas sampler — no second pipeline was needed);
  `set_entity_texture` / `set_entity_texture_layer` (NEAREST upload, no
  resize); the static preview draws right after the chunks with
  `pipeline_opaque` (normal depth test/write).
- `src/main.rs`: boot (`resumed`) and pack-reload (`reload_resource_packs`)
  upload all entity layers from the pack map, falling back to a procedural
  solid tint per species at jar size; F6 cycles
  off→Pig→Cow→Sheep→Chicken→off, preview placed 3 blocks ahead of the
  player on the local column ground, yaw = player yaw, hidden while any
  screen is open and cleared on world switch. Debug visual only — no
  AI/spawn/collision (0.11).
- `src/lib.rs`: one line (`pub mod entity;`).
- **`src/resourcepack.rs` was touched** (allowed conditionally by the brief):
  added the 5 entity texture keys to the loader's needed-keys set (see
  Files). Without this the pack map would never contain the entity textures.

## Per-kind table provenance (research report sections)

All numbers are the literal jar constants from
`entity-models-report.md`; nothing was invented. `EntityBox.uv` stores the
resolved **footprint rect** `(u0,v0,u1,v1)` from the research tables
(`texOffs` origin + §1 formula `w=2dz+2dx, h=dz+dy`); the six per-face rects
listed in the research are exactly what the §1 formula produces from that
footprint plus the undeformed size, and the builder slices them that way.
This choice is the same for all four species (documented in `entity.rs`
module docs), because the single `uv` field cannot hold six rects.

| Kind | Source | Parts / boxes | Notes carried into code |
|---|---|---|---|
| Pig (temperate) | §3 | 6 parts / 7 boxes | Head `(0,12,-6)` box 8³@(0,0) + snout 4×3×1; body `(0,11,2)` xRot=π/2 10×16×8; legs at y=18, right unmirrored / left mirrored |
| Cow (temperate) | §4 | 6 parts / 10 boxes | Head `(0,4,-8)` 8×8×6 + nose + **two 1×3×1 horn boxes** (−5,−5,−5) and (4,−5,−5), texOffs (22,0), both sides; no ear boxes; body + tail in `(0,5,2)` xRot=π/2; legs y=12, left mirrored |
| Sheep + wool | §6 | 6 base + 6 wool parts / 12 boxes | Base as §6 (right legs mirrored, left not — opposite of pig/cow); wool layer as separate parts with **deform**: head 0.6 (→7.2³), body 1.75 (→11.5×19.5×9.5), legs 0.5 with the shorter 4×6×4 box (→5×7×5), same pivots; two textures (`sheep.png`, `sheep_wool.png`) |
| Chicken (temperate) | §7 | 8 parts / 8 boxes | Head `(0,15,-4)`; **beak** 4×2×2 and **wattle** (`red_thing`) 2×2×2 present; body xRot=π/2; shared leg builder; wings with mirrored *geometry offsets* (no mirror flag) |

Deviations from the brief's struct sketch (both deliberate, documented in
code):

1. `EntityBox` gains `pub deform: f32` and `EntityPart` gains
   `pub wool: bool`. The brief's field list has nowhere to put the §6
   deformation or to mark which sheep parts sample the wool texture.
   `offset`/`size` stay the literal jar numbers; the builder expands
   geometry by `deform` (`effective_offset/size`) while slicing UVs with
   the undeformed size (deform does not change UVs, §6) — baking inflation
   into offset/size would corrupt the face-rect slicing for wool boxes.
2. The render cache is keyed `(EntityKind, wool_layer)` instead of just
   `EntityKind`, because the sheep legitimately has two textures (§6);
   `set_entity_texture(kind, …)` from the brief exists and delegates to
   layer `false`. Bind groups likewise per (kind, layer).

Cold/warm variants (§8) are out of scope and noted in the code.

## Normalization decisions

- **Feet origin**: every species' legs bottom out at root model y=24
  (pig 18+6, cow/sheep 12+12, chicken 19+5), uniform for all four kinds.
  `pos` = feet point under the entity centre; world Y above `pos` is
  `(24 − y_root)/16`. Resulting model tops: pig 1.0 block (y=8), cow
  1.5625 (horn tips y=−1), sheep 1.375 base / 1.4125 wool head (deformed
  wool head top y=1.4 — the sheep's minimum), chicken 0.9375 (head y=9).
  All asserted in tests (mesh min Y == pos.y exactly, pig/cow tops).
- **Model → engine**: root model `(x, y-down, z-front=−Z)` →
  engine-local `(x, 24−y, −z)/16` (proper rotation, front becomes +Z),
  then yaw about Y. `yaw_deg` uses the player convention (0 = +Z south,
  +90 = +X east, matching `Player::yaw` degrees), so main passes
  `player.yaw.to_degrees()` directly and the entity faces the way the
  player faces. Part base rotations apply X→Y→Z (only single-axis X
  rotations exist in these tables). Shade uses the rotated normal's
  dominant axis.
- **Shade table**: mesher parity (`mesher.rs` FACES: top 1.0, bottom 0.55,
  north/south **0.65**, east/west **0.8**). ⚠ The brief's parenthetical
  ("norte/sul 0.8, leste/oeste 0.65") transposes the last two pairs
  relative to the actual mesher code; since the brief says "the same table
  as the mesher", the mesher code won and the discrepancy is commented in
  `entity.rs::shade_for_normal` and asserted by a test.
- **UVs / real image size**: normalized as `rect_px / jar texture_size`
  by default. `build_entity_mesh_with_size` / the layer builder take the
  real pixel size and compute `(rect × real/jar) / real` — for a uniformly
  scaled pack image (HD 2× or scaled-down file, research §2's baby-texture
  warning) this is exactly the supported mapping and stays in [0,1]²
  (asserted in the sized-builder test at half size). No resize at upload.
  A non-uniform canvas (layout padded/cropped rather than scaled) is not
  supported — documented in code. Upload uses the shared NEAREST atlas
  sampler. Adult pack images are jar-sized, so in practice real == jar.
- **F6 placement**: 3 blocks ahead along the horizontal look direction,
  feet at `World::height_at(col)+1` (same column-height function spawn
  uses), light sampled at the feet cell (`light_at`/`block_light_at` /15),
  yaw = player yaw. Cleared in `start_loading` and
  `load_ephemeral_backdrop` (the two world-swap entry points), hidden
  while any screen is open.

## TDD evidence

- **RED** (brief Step 1): wrote `entity.rs` tests first against stub
  `model_for`/builders (empty model/mesh), `cargo test --lib entity::` →
  **10 failed, 3 passed** (the 3 passes were the texture-size/key table,
  which was already final, and two vacuous checks over the empty stub).
  Failing: pig 6-parts/head box, cow horns, sheep wool inflated layer,
  chicken beak/wattle, mirror flags, part/box counts, mesh counts/UV
  range, pig/cow heights, layer split, yaw/extents.
- **GREEN**: implemented tables + builder → `cargo test --lib entity::` →
  **14 passed**.
- **Full suite**: `cargo test` → lib **277 passed** (263 pre-existing + 14
  new), bin **39 passed** (37 + 2 new: F6 cycle order, preview feet
  position), doc-tests 0. `cargo build` clean; the bin still emits 7
  pre-existing warnings from other modules (menu/player), none from the
  touched files (two dead-code/mut warnings my first cut introduced were
  fixed by using `set_entity_texture` in the upload helper, removing an
  unneeded `mut`, and calling `clear_entity_preview` on world switch).
- **Boot smoke**: launched the debug binary, it stayed alive 8 s with
  empty stderr/stdout, then was killed. This exercises renderer creation
  and the boot entity-texture upload (real pack discovery). No panic.

## Files changed

| File | Change |
|---|---|
| `src/entity.rs` | **New** (~700 lines incl. 14 tests): kinds, literal tables, mesh builders, shade/UV/footprint logic |
| `src/lib.rs` | +1 line: `pub mod entity;` |
| `src/render.rs` | Entity texture cache `(kind, wool) → Texture` + bind groups on the world layout; `set_entity_texture` / `set_entity_texture_layer` (NEAREST, no resize, returns pixel size); `set_entity_preview` / `clear_entity_preview`; preview draw after chunks with `pipeline_opaque` (same layout, so no second pipeline) |
| `src/main.rs` | `next_entity_preview` / `entity_preview_feet` / `upload_entity_textures` helpers (+2 tests); App state `entity_preview`, `entity_texture_sizes`; boot upload in `resumed`, refresh in `reload_resource_packs`; F6 handling in gameplay keys; per-frame preview build (feet pos, yaw, feet-cell light, real sizes) gated on no screen open; cleared (+ renderer clear) in `start_loading` / `load_ephemeral_backdrop` |
| `src/resourcepack.rs` | **Needed-keys only** (per brief allowance): added `ENTITY_TEXTURE_KEYS` (5 keys: `entity/pig/pig_temperate.png`, `entity/cow/cow_temperate.png`, `entity/sheep/sheep.png`, `entity/sheep/sheep_wool.png`, `entity/chicken/chicken_temperate.png`) to `needed_texture_keys()` + doc mention. No other loader behavior changed |

Untouched as required: `world.rs`, `mesher.rs` (only `Vertex` consumed),
`menu.rs`, `player.rs`, `texture.rs`, `block.rs`, `model.rs`,
`inventory.rs`, `Cargo.toml`.

## Self-review

- Brief checklist: tables literal from research incl. wool inflated layer
  separate from base ✓; mirror per box ✓ (incl. sheep's inverted leg
  pattern); pivot+base rotation+yaw ✓; feet normalization documented per
  kind ✓; UV by jar `texture_size` with real-size handling ✓; NEAREST
  upload from pack keys, no resize ✓; procedural solid-tint fallback per
  kind (declared tints in `EntityKind::fallback_tint`, generated at jar
  size in main) ✓; F6 cycle Pig→Cow→Sheep→Chicken→off, 3 ahead on local
  ground, yaw = player yaw, cleared on world switch ✓; boot/reload
  refresh ✓.
- Reused the world pipeline/bind-group layout (uniform+texture+sampler)
  for entities — layouts were identical, including the sampler, so no
  second pipeline was created. Entity draw restores the world bind group
  afterward (crack/lines unaffected).
- Sheep two-texture reality is handled as two layers end-to-end (tables
  flagged `wool`, layer builder, two cache entries/bind groups, two
  draws); `build_entity_mesh` (all layers) exists per the brief for
  geometry consumers, but a single-texture draw of the combined sheep
  mesh would sample wool boxes from the base skin — main deliberately
  uses the layer builder.
- Winding: corners are emitted CCW-from-outside in model space and all
  transforms are proper rotations (det +1), so winding stays outward;
  the pipeline has `cull_mode: None` regardless (§6 of research notes the
  same caution).

## Concerns

1. **No live F6 screenshot.** The synthetic-input attempt was not made
   beyond the boot smoke: driving the game into a world and pressing F6
   needs VOXEL_WORLD boot (which creates a world folder) plus synthesized
   key events into the winit window. Evidence instead: unit tests for
   cycle/feet/mesh/UVs, full suite green, and an 8 s boot smoke with the
   real pack discovery path (no panic, exercising the texture upload).
   A human screenshot pass (Task 10) should capture the pig preview —
   research §10 gap 1 explicitly recommends a visual smoke for front/back
   orientation and one mirrored leg.
2. **Face-UV corner orientation** follows the standard box-unwrap
   convention (side faces upright, v0 on top; u increasing to the
   viewer's right from outside). The research gives rects, not
   corner→UV pairings; the animal front faces are symmetric patterns, so
   a left-right flip would be near-invisible, but top-face orientation
   (u along +X, v along +Z chosen) is an assumption.
3. **Shade pair discrepancy** (brief parenthetical vs mesher code) —
   resolved in favour of `mesher.rs`; flagging in case the parent session
   wants the brief's literal numbers instead.
4. **Preview ground** uses `height_at` (terrain column height), so trees
   in the target column are ignored — the preview can clip a trunk or sit
   under a canopy. Matches the brief's "altura da coluna" wording.
5. Pack images at non-jar sizes that are *not* uniform scalings of the jar
   layout (padded/cropped canvases) will sample wrong regions; adult
   26.4 pack images are jar-sized, so the normal path is unaffected.
