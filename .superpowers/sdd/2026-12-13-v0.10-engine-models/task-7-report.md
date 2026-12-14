# Task 7 report — Ícones 3D de blocos na hotbar/inventário

## Summary

Block items now paint as a 3D `egui::epaint::Mesh` in every menu-painted slot (pack-sprite
hotbar, inventory backpack + hotbar rows, crafting grid + result slot, and the cursor-held
stack). Non-block items (stick, food, tools, ores-as-items) keep the exact flat atlas sprite
they painted before; tools still get the durability bar and stacks still get counts, because
those code paths operate on the stack after the icon draw, unchanged. Empty slots, the
selection outline, and slot frames are untouched.

Wiring: `GameMenu` gained a `block_models: HashMap<Block, ResolvedModel>` field and
`pub fn set_block_models(&mut self, models: HashMap<Block, ResolvedModel>)`. `main.rs` feeds
it a clone of the App's map at exactly the two existing setter sites — after `GameMenu::new`
at boot (`menu.set_block_models(self.block_models.clone())`, next to the `build_block_models`
call) and inside `reload_resource_packs` alongside `set_atlas`/`set_hud_sprites`/
`set_container_sprites`. The App keeps its own copy for the mesher; no other `main.rs` change.

Model source per slot: the resolved model from the map when present with a non-empty element
list, otherwise `model::fallback_elements(block)` (the same rule the mesher applies to empty
resolutions, e.g. water). Air builds no mesh and stays flat.

## Angles chosen + rationale

Constants in `src/menu.rs`, pinned by test:

- `BLOCK_ICON_YAW_DEG = -30.0`
- `BLOCK_ICON_PITCH_DEG = 30.0`

Model space (per `model.rs`): x = east, y = up, z = south. The icon rotation applies yaw
about Y first, then pitch about X, to points recentered on the block center
(`(p - 8) / 8` per axis). Screen axes are the rotated x (right) and rotated y (up);
rotated z is toward the viewer.

With yaw −30° / pitch 30° the viewer sits south-east-above the block, so exactly three faces
are front-facing: Up, South, East. South projects wider than East (|cos 30| vs |sin 30|
horizontal extent), giving the asymmetric 3/4 view of the vanilla inventory icon rather than a
symmetric 45° isometric. Pitch 30° is the vanilla GUI display pitch and the plan's
"yaw −30°/pitch equivalente ao inventário vanilla"; the vanilla display Euler pair is a
different composition that yields the same three visible faces (documented in the code).

Projection helper (pure, no egui): `project_model_box(from, to, yaw_deg, pitch_deg) ->
[[f32; 2]; 8]`, corner order x fastest, then y, then z; y is up-positive. Normalization
divides by the bound of the full 0..16 cube under the same rotation (max |x|,|y| over its 8
rotated corners), so every element box shares the block's scale — a small element never grows
to fill the slot — and all corners stay inside [-1, 1]². It is `#[cfg(test)]`: the mesh builder
shares the same `BlockIconRotation` machinery (rotation + bound) directly, and the normalized
8-corner form is the test surface.

## Mesh painting (per block-item slot)

- Elements: resolved model elements, or `fallback_elements` (above). Degenerate elements
  (`from >= to` on any axis) are skipped, as in the mesher.
- Face corners/shade: copied from the mesher's `FACES` table (unit-cube corners in
  counter-clockwise-from-outside order, scaled by element from/to), re-indexed to model face
  order Down/Up/North/South/West/East. Shade table is the mesher's: Up 1.0, East/West 0.8,
  North/South 0.65, Bottom 0.55.
- UV: tile = reverse `TILE_PATHS` lookup of the resolved texture path (bare or `.png`,
  namespace stripped), falling back to `block.tile(dir_face)` for empty/unknown textures —
  the mesher's `resolve_tile` rule. The face `uv` (0..16, clamped) subdivides that tile's
  `atlas_uv` rectangle from `crate::texture`; face `rotation` (0/90/180/270) permutes corner
  UVs exactly like the mesher's `rotated_uv_corners`. A full-cube face therefore samples the
  whole tile inset, matching the flat icon.
- Visibility/order: faces whose rotated normal has toward-viewer z <= 0 are culled
  (backfaces, as a depth-tested render hides them); surviving faces are sorted by mean
  rotated depth — depth_away = −(mean toward-viewer z), descending, i.e. farthest first
  (painter's algorithm) — then emitted as two triangles per quad into one
  `Mesh::with_texture(atlas_texture.id())`, added via `egui::Shape::mesh`. egui does no
  backface culling, so winding is not load-bearing; the cull + order pair is.
- Fit: the normalized square maps uniformly onto the slot rect's short side
  (center + (x·half, −y·half); y flipped because slot space is y-down), preserving cube
  proportions in the non-square hotbar slots.

Shared entry points: `paint_item_icon` (block → 3D, else flat) used by the hotbar HUD loop,
`paint_container_slot` (new `block_models` parameter; all three call sites in
`show_inventory_ui` updated), and `draw_cursor_stack`.

## TDD evidence

Exact commands (build env per brief:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`;
`$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`; workdir `voxel-skeleton`):

1. RED — tests written first, no implementation:
   `cargo test --bin voxel-skeleton block_icon`
   → FAIL as expected: 6 `E0425` errors (`BLOCK_ICON_YAW_DEG`, `BLOCK_ICON_PITCH_DEG`,
   `project_model_box`, `build_block_icon_mesh` not found). No other errors.
2. GREEN — after implementation: same command →
   `2 passed; 0 failed` (`block_icon_projection_full_cube_fits_and_top_above_base`,
   `block_icon_mesh_paints_visible_faces_far_to_near_with_shade`).
   The mesh test pins the review-focus risks: only Up/South/East faces survive (12 vertices /
   18 indices), painter order far→near is East(0.8)/Up(1.0)/South(0.65) by vertex color, all
   UVs stay inside the dirt tile's `atlas_uv` rect, all positions stay inside the slot rect.
3. `cargo test --bin voxel-skeleton` → 28 passed, 0 failed.
4. `cargo test` (full) → lib 255 passed, bin 28 passed, 0 failed (run at a moment when the
   parallel T2/T3 files compiled cleanly; no sibling failure was hit).
5. `cargo build` → Finished; 3 pre-existing warnings only (dead `MenuAction` variants, unread
   `MenuUiState` fields, unused `container_sprites()` getter — all present before this task;
   an initial `project_model_box` dead-code warning in the non-test build was removed with
   `#[cfg(test)]`).

Note: the shell tool reported exit code 1 on some runs purely from PowerShell treating cargo's
stderr as a `NativeCommandError`; the test/build results above are taken from cargo's own
output lines.

## Files changed

- `src/menu.rs` — block icon section (angles, `BlockIconRotation`, `project_model_box[_raw]`,
  face defs, tile/UV helpers, `build_block_icon_mesh`, `paint_block_icon`, `paint_item_icon`),
  `GameMenu::block_models` field + `set_block_models`, hotbar HUD icon draw, cursor-stack draw,
  `paint_container_slot` signature/body + 3 call sites, 2 new tests.
- `src/main.rs` — only the two `menu.set_block_models(self.block_models.clone());` wiring
  lines (boot after `GameMenu::new`; reload next to the other setters).
- `src/model.rs` — **not modified**: `ModelFace` (line 76), `ModelElement` (line 87) and
  `ResolvedModel` (line 95) already derive `Clone`, which is all the clone needs.

No other files touched (mesher/world/render/texture/block/player/resourcepack/lib/Cargo.toml
untouched).

## Self-review

- Brief checklist: setter wired at boot + reload ✓; pure projection helper with named
  documented angles, full cube in [-1,1]², top corners above base corners ✓ (test asserts
  every top corner above every base corner, stronger than the brief); mesh from resolved
  elements with `fallback_elements` fallback ✓; UV into the egui atlas via `atlas_uv` ✓;
  per-direction shade from the mesher table ✓; painter's-algorithm depth order, descending
  depth_away (farthest first) ✓; non-block items keep the untouched flat sprite ✓; empty
  slot/selection/frame unchanged ✓ (same code paths, icon draw swapped only).
- Winding/depth (T7 review focus): backface culling by rotated normal plus far→near sort;
  both pinned by the mesh test (face count and shade order depend on both).
- Partial elements (slabs, cactus arms) scale by from/to like the mesher; cactus core caps +
  arm sides render as a cactus from this angle (top cap, south arm face, east arm face).
- Tint: `tintindex` is ignored, deliberately — grass/leaves tints are baked into the atlas
  tiles at compose time, and the flat icons sample the same tinted tiles.

## Concerns

1. **Sprite-less hotbar still flat.** When the pack has no hotbar sprite, `menu.rs` paints no
   hotbar icons at all and the 3D pass in `render.rs` draws the hotbar (out of this task's
   file scope). So with no pack hotbar sprite, in-world hotbar block items remain flat tiles
   while inventory/crafting/cursor icons are 3D. Sharing the mesh builder with `render.rs`
   would need a shared helper location decision (follow-up, not T7 scope).
2. **Cursor stack made 3D as well.** The brief names slots; the cursor-held stack is the same
   item draw inside the inventory screen and used the same `paint_item_icon` helper — flagging
   it here in case a strict slots-only reading is preferred (one-line revert in
   `draw_cursor_stack`).
3. **Transparent blocks** (glass, water) paint through the atlas alpha with painter sorting
   only — correct enough for glass borders, but stacked translucent faces can blend in sort
   order rather than depth order. Matches how a single-mesh egui pass can behave; no worse
   than the flat sprite for water (which used its side tile).
4. **No visual verification.** Headless environment: correctness is pinned by the pure tests
   (projection fit/order, mesh counts/colors/UV bounds) and compile, not by a screenshot.
   The T10 screenshot pass should eyeball one hotbar + inventory frame.
5. **rustfmt unavailable** on this toolchain (`rustfmt.exe is not installed for
   stable-x86_64-pc-windows-gnu`), so the new code was hand-formatted to match file style
   but not machine-checked.

## Fix round 1

Both review Minors fixed in `src/menu.rs` only (main.rs T7 wiring untouched).

1. **Transparent blocks keep back faces.** The backface cull in `build_block_icon_mesh` is
   now gated on `block.is_opaque()` (`src/menu.rs:3329`, `Block::is_opaque` at
   `src/block.rs:179` — false only for Air/Glass/Water). Opaque blocks cull exactly as
   before; glass/water keep all element faces, depth-sorted far→near in the blended mesh,
   so far-side faces show through as vanilla does. New test
   `block_icon_mesh_keeps_all_faces_for_transparent_block` (`src/menu.rs:4188`) pins it:
   glass cube = 24 vertices / 36 indices (RED before fix: 12 vertices, assertion
   `left: 12, right: 24`).
2. **`project_model_box` is the production entry point.** Dropped `#[cfg(test)]`
   (`src/menu.rs:3177`) and routed the mesh builder through it: per element box the builder
   calls `project_model_box(element.from, element.to, BLOCK_ICON_YAW_DEG,
   BLOCK_ICON_PITCH_DEG)` once (`src/menu.rs:3313`) and maps each face's unit corners to
   box-corner indices (x fastest, then y, then z); the old inline `rotate_point` +
   `/ rot.bound` projection in the builder is gone. To remove the last parallel path,
   `BlockIconRotation::new` no longer measures the bound via a raw corner loop —
   `project_model_box_raw` is deleted and the bound is the analytic cube maximum
   (`src/menu.rs:3137-3142`: sums of absolute coefficients of the x′/y′ linear forms).
   Depth still uses the same `BlockIconRotation` (face-center rotated z; for a linear
   rotation the face center's depth equals the mean corner depth). Test and production now
   share the one `project_model_box` function, and the non-test build shows no dead-code
   warning for it.

Test output (build env per brief, workdir `voxel-skeleton`):

- RED (glass test only, before fixes): `cargo test --bin voxel-skeleton block_icon` →
  `2 passed; 1 failed` — `block_icon_mesh_keeps_all_faces_for_transparent_block` panicked
  at `src/menu.rs:4188`, left 12 vs right 24.
- GREEN (after fixes): `cargo test --bin voxel-skeleton block_icon` →
  `running 3 tests … test result: ok. 3 passed; 0 failed` (re-run after the sibling merge
  below: same, 3 passed).
- `cargo test --lib block_icon` → `running 0 tests … 260 filtered out` (the menu tests live
  in the bin target, `src/main.rs`'s `mod menu`, so the filtered run above is the menu test
  evidence; --lib itself compiles/passes).
- `cargo build` → first attempt hit the parallel T4 agent mid-write
  (`missing field 'light' in initializer of 'mesher::Vertex'` ×6 in render.rs, not T7
  files); after a 45 s wait-and-rerun → `Finished`, only the 3 pre-existing warnings
  (dead `MenuAction` variants, unread `MenuUiState` fields, unused `container_sprites()`
  getter). No new warnings from menu.rs.
