# Task 1 report — Loader/resolução de modelos + fallbacks (v0.8)

## Summary

Implemented exactly the pinned Task 1 contract:

- `src/model.rs` (new): `ModelDir` (+`normal()`/`from_name()`), `ModelFace`,
  `ModelElement` (face order Down, Up, North, South, West, East),
  `ResolvedModel`, `resolve_block_model` (blockstate variant choice, parent
  inheritance with cycle/missing-parent tolerance, merged texture variables
  with `#var` chain resolution and object-form unwrapping, default UVs,
  rotation normalized to the nearest 90° multiple), and
  `fallback_elements` hardcoded shapes per the v0.7 research table.
- `src/resourcepack.rs`: appended `load_pack_models` (+ segment-search
  helpers and folder/zip collectors) in its own area before the test
  module; existing texture loading untouched.
- `src/lib.rs`: one line, `pub mod model;`.

No other files touched (block.rs/texture.rs/mesher.rs changes seen during
the run are the parallel T2/T3 agents).

## TDD evidence

Build env for every run:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"` (workdir `voxel-skeleton/`).

1. RED (model): wrote `model.rs` tests against stubs
   (`resolve_block_model` -> `None`, `fallback_elements` -> `vec![]`), then
   `cargo test --lib model::` →
   `FAILED. 1 passed; 12 failed` (only `ModelDir` basics passed).
2. GREEN (model): full implementation →
   `cargo test --lib model::` → `13 passed; 0 failed`.
3. RED (loader): appended the three `load_pack_models` tests in
   `resourcepack.rs` before the loader existed →
   `cargo test --lib load_pack_models` → compile error
   `E0425: cannot find function load_pack_models` (×3).
4. GREEN (loader): implemented the loader →
   `cargo test --lib load_pack_models` → `3 passed; 0 failed`
   (one wait-and-rerun was needed mid-run for a sibling mesher.rs
   mid-write error `v1`/`_v1`, per brief).
5. Full suite: `cargo test --lib` → `234 passed; 0 failed`, `CARGO_EXIT=0`
   (T2 tiles 44–47 and T3 mesher had landed by then; their tests, including
   the cactus-fallback vertex-count test, pass against this module).

## Files changed

- `src/model.rs` — new (~560 lines incl. 13 tests).
- `src/resourcepack.rs` — `load_pack_models` + helpers/collectors appended
  after the texture collectors; 3 loader tests appended to the existing
  test module. No existing code modified.
- `src/lib.rs` — +1 line `pub mod model;` (re-read immediately before edit).

## Behavior notes (implementation choices within the brief)

- Loader keys: models = path after the `models/` segment
  (`models/block/<n>.json` → `"block/<n>"`, subpaths kept), blockstates =
  path after `blockstates/` (`"grass_block"`); segment search at any depth,
  case-insensitive segments and `.json` suffix, keys lowercased; later
  packs overwrite; invalid/unreadable JSON skipped with `eprintln!`.
- `resolve_block_model`: variant `""` wins, else lexicographically smallest
  key; list-valued variants use the first entry. Parent chain stops at a
  missing/broken ancestor or a cycle (visited set, 64-deep cap). Textures
  merged root→leaf (child wins); texture values and face `texture` fields
  accept both strings and `{"texture": …}` / `{"sprite": …}` objects.
  `#var` chains resolve iteratively with cycle protection; unresolvable →
  `""`. Elements come from the nearest non-empty `elements` definition;
  a model with no elements anywhere (vanilla water) resolves to
  `Some(ResolvedModel { elements: [] })` — callers must treat empty as
  "use fallback" (T3 mesher does; full suite green).
- Default UV convention (documented in code): Up/Down project x/z extents;
  North/South project x and inverted y (`16−to.y .. 16−from.y`);
  West/East project z and inverted y. Full 0–16 cube → `[0,0,16,16]` on
  all faces (tested). Explicit UVs pass through unclamped (mesher clamps).
- Rotation: nearest multiple of 90, ties away from zero (45 → 90, tested).
- `fallback_elements`: full cubes via the `TILE_PATHS` inverse
  (`tile_path()` strips `.png`; explicit tile numbers 44/45/46/47 with
  canonical-path fallback for deepslate_top/sandstone_top/
  sandstone_bottom/cactus_bottom so it is correct regardless of T2 merge
  timing). Grass/SnowyGrass = single bottom_top cube (snow top =
  `block/snow`, tile 23 path; grass top tintindex 0; sides
  `grass_block_side`/`grass_block_snow`; bottom `block/dirt`); Log and
  Deepslate = column (own end textures); Sandstone = bottom_top;
  CraftingTable = single cube West=`block/crafting_table_front`,
  Down=`block/oak_planks`, Up=`block/crafting_table_top`, N/S/E side;
  Water = full cube `block/water_still`; Leaves carry tintindex 0 on all
  faces; Air → no elements.
- Cactus (3 boxes, brief bounds): core `[1,0,1]-[15,16,15]` (all faces,
  cull=self; Up `block/cactus_top`, Down `block/cactus_bottom`, sides
  `block/cactus_side`), N/S slab `[0,0,1]-[16,16,15]` and E/W slab
  `[1,0,0]-[15,16,16]` with only their side faces and **no cullface**.
  10 faces total, which also satisfies T3's ">36 vertices" expectation.

## Self-review vs Step-1 test list

Loader: zip with root wrapper (`wrap/models/block/dirt.json` + blockstate)
keys correctly ✓; folder with wrapper subfolder ✓; broken JSON skipped ✓
(+ case-insensitive names and later-pack-overrides tests).
Resolution: blockstate `""` wins ✓ (+ smallest-key fallback test);
synthetic cube_all inheritance with child texture override ✓; parent
cycle terminates ✓; missing `#var` → texture `""` without failing ✓;
object form `{"texture": …}` resolved ✓ (+ `{"sprite": …}`); default UV
of full cube = `[0,0,16,16]` ✓; rotation 45 → 90 ✓.
Fallbacks: cactus 3 elements with the brief `from/to`, arm sides without
cullface, core top/bottom textures ✓; crafting West = front,
Down = `block/oak_planks` ✓; deepslate top ≠ lateral ✓ (+ sandstone /
grass / snowy / log shape assertions).

## Concerns

1. Crafting-table North face: research §3.6 says North is also the front
   texture (tile 18), but the v0.8 plan (Task 2 line) and the T2 brief pin
   North/South/East = side (17) with the front on West only. I followed
   plan/T2 (West-only front) for consistency with `Block::tile`. If the
   integrator wants the literal research map, flip North to
   `block/crafting_table_front` in `fallback_elements` (one string).
2. Cactus core faces: research el0 is a full `[0,0,0]-[16,16,16]` box with
   only Up/Down faces; the brief instead pins the inset core
   `[1,0,1]-[15,16,15]`. I used the brief bounds and gave the core all six
   faces (the report's face presence was kept for the two arm slabs). If
   a strict report-faithful fallback is wanted, the core would need its
   side faces dropped — but then the emitted count equals a plain cube
   (36 verts) and T3's cactus test would fail, so the current shape is
   the one consistent with both briefs as written.
3. `resolve_block_model` returns `Some(empty)` for elementless models
   (water). T4 wiring must map empty → `fallback_elements` (T3 mesher
   already does for water). Returning `None` there would also work but
   contradicts the brief's enumerated `None` conditions.
4. Within a single pack, duplicate model keys from different namespaces
   are not given the texture loader's "minecraft wins" treatment (folder
   walk is sorted, zip is index order; later packs still win). The brief
   only specifies pack order, so this matches spec; flagged for T4/none.
5. Element `rotation` is ignored (no default model uses it, per research);
   face `rotation` is fully normalized/handled. Texture strings are
   extensionless (`block/dirt`) per the pinned `ModelFace` spec, so the
   mesher's tile lookup must normalize the `.png` in `TILE_PATHS` — T3's
   implementation demonstrably does (full suite green).

## Fix round 1 (review) — cactus core vanilla el0 caps-only

Important finding fixed: the old cactus core (`[1,0,1]-[15,16,15]`, all six
faces) duplicated the arm side faces coplanar over x/z 1-15 with different
UV stretch (z-fighting when both emit against air). Integrator decision
(research-literal vanilla el0) applied:

- `src/model.rs:498-516` — cactus core is now the full `[0,0,0]-[16,16,16]`
  box with ONLY Down/Up faces (`None` for North/South/West/East). Textures
  unchanged: Down = `tile_path(47, "block/cactus_bottom")`, Up =
  `tile_path(block.tile(Face::Top), "block/cactus_top")` (still `std_face`,
  i.e. cullface = own direction). This also makes the caps full 16x16
  (was 14x14). The two arm boxes are byte-for-byte unchanged (side faces
  only, no cullface, bounds `[0,0,1]-[16,16,15]` and `[1,0,0]-[15,16,16]`).
- `src/model.rs:696-709` (test `fallback_cactus_has_three_boxes_with_research_bounds`)
  — core bounds asserts updated to `[0,0,0]`/`[16,16,16]` plus a new assert
  that `els[0].faces[2..]` are all `None`; arm bounds/texture/cullface
  asserts unchanged.
- `src/mesher.rs:807-830` (test `cactus_fallback_three_boxes_emit_fractional_vertices`,
  the one mesher expectation depending on the old shape) — replaced the
  `>36` assertion with the exact count computed from the new emission:
  core caps 2 faces + arm sides 4 faces = 6 faces x 6 verts =
  **36 opaque vertices exactly** (was 60 with core sides). Fractional
  arm vertices at `x = 8+1/16` and `x = 8+15/16` still asserted, plus
  transparent mesh empty. Old analytic prediction matched the emitted
  count exactly; test was not weakened.

Crafting-table faces untouched (North stays side per landed
`Block::tile`; documented deviation stands).

Test output (fresh, this round; workdir `voxel-skeleton/`, pinned env):

- `cargo test --lib model::` -> `test result: ok. 13 passed; 0 failed` (EXIT=0)
- `cargo test --lib mesher::` -> `test result: ok. 19 passed; 0 failed` (EXIT=0)
- `cargo test --lib` (extra full check) -> `test result: ok. 234 passed; 0 failed` (EXIT=0)

No sibling mid-write failure was hit this round (parallel `menu.rs` edits
compiled cleanly in all three runs; no wait/retry needed).

New cactus vertex count: **36** opaque vertices for a lone cactus in air
(2 cap faces + 4 arm side faces), with arm vertices at fractional
`x = 8+1/16` and `x = 8+15/16` still present.
