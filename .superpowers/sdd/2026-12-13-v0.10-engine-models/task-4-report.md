# Task 4 report — Luz por vértice + fog no pipeline (v0.10)

Workdir: `voxel-skeleton` (wgpu 24). Files touched: `src/mesher.rs`, `src/render.rs`,
`src/main.rs` only. `menu.rs` untouched (parallel fix agent owns it); no other file edited.

## Summary

- **Mesher (`src/mesher.rs`)**: `Vertex` gained `pub light: [f32; 2]` = `[sky, block]`,
  each normalised level/15. `emit_elements` samples
  `world.light_at(wx, wy, wz)` / `world.block_light_at(wx, wy, wz)` **once at the owning
  block's cell** and stamps it on every emitted vertex — all faces, opaque and transparent
  meshes, full-cube fallback and resolved model elements alike (all go through
  `emit_elements`). Documented simplification in code: model elements sample the block
  cell, not their sub-cell position, so all elements of one block share one light pair.
  Vertex stride is now 32 bytes (pos 0, uv 12, shade 20, light 24).
- **Renderer (`src/render.rs`)**:
  - Vertex layout gains `@location(3)` `Float32x2` at offset 24.
  - `VertexOutput` carries `@location(2) light: vec2` and `@location(3) world_pos: vec3`;
    `vs_main` fills both from the input, `vs_hud` passes them through (world_pos = clip
    pos, dummy — HUD ignores fog/light).
  - `Uniforms` (CPU mirror + WGSL, 32 floats / 128 bytes, up from 20/80): `view_proj`,
    `params`, `fog_color: vec4`, `fog_range: vec4` (near, far, unused, unused),
    `cam_pos: vec4` (eye xyz, w unused). Uniform buffer size and bind-group
    `min_binding_size` updated to 128. `draw` packs indices 20..24 / 24 / 25 / 28..31.
  - New `Renderer::set_camera_pos([f32;3])` and `Renderer::set_fog(color, near, far)`
    (far forced past near so WGSL `smoothstep` stays defined). Defaults: sky-blue fog at
    the default draw radius 5 range (44 / 76), camera at origin — main overwrites both
    every frame before draw.
  - `fs_main`: sentinel branch (`uv.x < 0`, selection lines) unchanged. Atlas branch:
    `lvl` + curve (see below), then linear fog
    `smoothstep(fog_range.x, fog_range.y, distance(world_pos, cam_pos.xyz))` mixed last,
    alpha preserved.
  - **New `fs_hud`** (HUD pipeline only, via a new `fragment_entry_point` parameter on the
    internal `make_pipeline` closure): byte-for-byte legacy behaviour — sentinel
    white × shade, atlas × shade × `params.x`, **no** vertex-light curve, **no** fog.
    This is what "HUD visualmente intocado" requires: with a single shared `fs_main`,
    `light: [1,1]` HUD icons would have been fogged by clip-space distance to a
    world-space camera and un-dimmed at night. `vs_hud`/`fs_hud` ignore fog/light and
    only pass the varyings, per brief.
  - Every `Vertex` constructor in render.rs now sets `light: [1.0, 1.0]`: crack overlay
    (`build_crack_vertices`), selection-box lines, and all four HUD quads in `push_quad`.
- **Main (`src/main.rs`, uniforms + relight hook only)**:
  - `world.apply_light_dirty()` wired at every meshing entry point:
    1. in `render_frame` immediately before `mesh_batch` (drains generation/edit relight
       queued since last frame; no-op when clean),
    2. at the top of `remesh_dirty` (covers edit-driven remeshes from
       `update_breaking`/`place_block` between frames — those run *after* the frame's
       `mesh_batch`, so the render-frame call alone would leave edited chunks stale),
    3. before the remesh-all loop in `reload_resource_packs`.
  - Per-frame fog via the pure helper `frame_fog(underwater, sky, render_distance)`:
    dry air → colour = the frame's sky colour (same value already fed to
    `set_sky_color`, pause-dim included, now hoisted into a `sky` local),
    near = `render_distance*16*0.55`, far = `render_distance*16*0.95`;
    underwater → constant `(UNDERWATER_FOG_COLOR = [0.05, 0.25, 0.35, 1.0], near 1, far 14)`.
    Underwater is decided by `get_block` at the floored camera-eye cell.
  - Camera position captured alongside `view_proj` (player eye + bob offset, or
    `panorama_eye` on the title screen — the same eye that built the matrix) and pushed
    via `set_camera_pos` + `set_fog` right before `renderer.draw`.

## Daylight-semantics reconciliation

Current semantics before this task (read in `main.rs`/`render.rs`):

- `daylight_at(t)`: sine, **0.18 at midnight … 1.0 at noon**.
- `render::effective_daylight(daylight, brightness)` = clamp(daylight × brightness,
  0..2); main further multiplies by `pause_dim` (0.55 in pause/inventory/death).
  That product is `params.x` — the **final** day multiplier, already including the Video
  brightness option and pause dimming.
- Old `fs_main` atlas branch: `tex × shade × params.x` (loose multiply, applied once).

Reconciliation (documented in the shader): the loose `* uniforms.params.x` is **removed**
and `params.x` is used **only** as `day_factor` inside
`lvl = max(light.x * params.x, light.y)`. The night dimming therefore still applies
exactly once — through the curve — instead of being squared (curve applied on top of a
loose ×0.18 would double-darken). Consequences, all intended by the brief formula:

- Block light is **not** day-scaled: artificial light stays lit at night
  (`max` picks the block term when it wins).
- Brightness > 1 still brightens the sky term (day_factor up to 2.0); it no longer
  boosts pure block-light areas (block term is unscaled). At the default brightness 1.0
  there is no change of meaning.
- `fs_hud` keeps the loose `* params.x` for HUD icons, so the HUD dims at night exactly
  as before.

## Curve chosen

`brightness = 0.04 + 0.96 * pow(lvl, 1.5)` (the brief's example), justified in the shader:

- Monotonic in `lvl`; `lvl = 0 → 0.04` (near-black, silhouettes readable, never pure black);
  `lvl = 1 → 1.0` exactly — parity with the pre-light noon multiply at default brightness.
- `lvl > 1` (brightness past noon) brightens past 1.0, as before.
- The 1.5 exponent widens separation between successive sky-light steps so the
  cave/under-roof gradient reads. Worked values: midnight open sky lvl 0.18 → 0.113
  (old: ×0.18 — nights get somewhat darker, ~37% at the floor); mid sky-light 0.5 → 0.38.
  Known side effect, accepted: brightness extremes are amplified by the curve
  (noon brightness 1.5 → lvl 1.5 → 1.80 vs old 1.5; brightness 0.5 → 0.38 vs old 0.5).

## TDD evidence

Step 1 RED — added to `src/mesher.rs` tests:

- `vertex_light_open_sky_is_full_and_block_light_zero` (sanity-asserts
  `world.light_at == 15`, then every vertex `light == [1.0, 0.0]`),
- `vertex_light_under_opaque_roof_is_dimmed` (9×9 opaque ceiling at y=34 over the target;
  sanity-asserts `light_at < 15`, then all 36 target vertices `light[0] < 1.0`,
  `light[1] == 0.0`),
- `vertex_light_samples_cell_for_transparent_faces` (glass open sky → `[1.0, 0.0]` on the
  transparent mesh),
- bonus `ao_one_side_plus_diagonal_fallthrough_is_065` (east side + diagonal occluders,
  south empty → SE top corner shade exactly 0.65; neighbours 1.0/1.0/0.8).

RED run (before implementation):
`cargo test --lib vertex_light` →
**FAIL, exit 101, 8× `E0609: no field 'light' on type '&mesher::Vertex'`**
(available fields: `pos`, `uv`, `shade`), as expected.

GREEN runs (env `$env:PATH=cargo+mingw`, `$env:CARGO_TARGET_DIR=C:\Users\atale\voxel-target`):

- `cargo test --lib vertex_light` → 3 passed.
- `cargo test --lib ao_one_side_plus_diagonal` → 1 passed.
- `cargo test` (full) → **lib: 260 passed; bin: 31 passed; doc-tests: 0 — all ok, exit 0.**
  (Includes 2 new `frame_fog` unit tests in main.rs: dry-air scaling at RD 5 and 8,
  underwater constant 1/14.)
- `cargo build` → exit 0; only pre-existing warnings in `menu.rs` (dead variants/fields —
  the parallel agent's file, untouched here).

Each run was a single invocation; no sibling mid-write failures were hit (the parallel
menu.rs agent's edits compiled cleanly throughout).

## Smoke

`cargo build` binary `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` launched from
the crate dir with stdout/stderr redirected, left running **18 s** on the title screen,
then killed:

- Process **alive after 18 s** (no panic/exit), stderr and stdout **empty**.
- Honest scope: no input automation was used to click into a world, so the
  "inside a world" path was not driven by mouse. But title boot already constructs the
  `Renderer` (pipeline creation — WGSL compile errors surface there) and the title
  panorama streams/meshes the spawn area and draws world geometry through
  `vs_main`/`fs_main` every frame, so the new shader, vertex layout (location 3), widened
  uniform block (128 B), fog uniforms and the relight hook all executed per-frame for
  18 s with zero validation complaints in stderr. In-world play uses the identical
  pipelines/draw path.

## Self-review

- Brief checklist: `Vertex.light` ✓ sampled at block cell for all faces incl. model
  elements ✓ (single `emit_elements` path, documented simplification); render.rs
  constructors `[1.0, 1.0]` ✓ HUD unchanged ✓ (via `fs_hud`, stronger guarantee than
  `[1,1]` alone); `@location(3)` + world-pos varying ✓; fog uniforms mirrored CPU/GPU ✓
  (32-float block, layout comment both sides); `lvl = max(sky*day_factor, block)` ✓ with
  loose multiply removed, no double-darkening ✓; curve documented in shader ✓; fog
  linear smoothstep by distance, mixed last ✓; dry near/far proportional to render
  distance ✓, sky/horizon colour ✓; underwater dense fog on eye-cell Water ✓;
  `apply_light_dirty()` before meshing points ✓ (×3 entry points); ×0.65 AO assert ✓;
  RED→GREEN ✓; smoke ✓ (scope above).
- `cam_pos`: no view-proj inverse exists on the render side (`draw` receives only the
  matrix), so `cam_pos` was added to Uniforms per the brief's fallback and fed from main
  with the exact eye used to build `view_proj` (incl. bob offset / panorama eye).
- No `menu.rs`/`world.rs`/`block.rs`/`texture.rs`/`model.rs`/`player.rs`/
  `resourcepack.rs`/`lib.rs`/`Cargo.toml` edits. No subagents dispatched.

## Concerns

1. **Curve amplifies brightness extremes** (see above): noon ×1.5 brightness now yields
   1.80× instead of 1.5×; ×0.5 yields 0.38× instead of 0.5×. If the reviewer prefers
   brightness-option fidelity over step separation, `0.04 + 0.96*lvl` is a one-line swap —
   but the brief's example curve was adopted as-is.
2. **Nights darker than before** at the daylight floor (0.113 vs 0.18 open-sky). This is
   the curve + single-application outcome; nothing is double-applied.
3. **Block-light areas ignore the brightness option and pause dim** (block term unscaled
   by `params.x`). Torch-lit caves stay equally bright in the pause menu backdrop —
   consistent with the brief formula, flagged for awareness.
4. Crack overlay now renders at full light (`[1,1]` per brief) instead of daylight-dimmed;
   at night the crack stays bright against dark terrain. Brief-mandated.
5. Smoke did not click into a world (see Smoke scope); a human 30-second in-world look
   (roof/cave gradient + underwater dip) is the remaining visual check.

## Fix round 1 — stale sampled light in already-meshed neighbour chunks

Issue: `apply_light_dirty` recomputed a 3×3-neighbourhood union correctly, but main only
remeshed edit chunks / unmeshed chunks, so border strips of previously meshed neighbour
chunks kept pre-edit baked vertex light (e.g. opening a roof block left the room across
the chunk border dark).

### Contract (world.rs)

- New `World::apply_light_dirty_affected() -> Vec<(i32, i32)>` (`src/world.rs:470`):
  same drain + single-BFS union recompute as before, but returns the recomputed chunks
  whose stored `sky_light` array **actually changed**, sorted ascending. Detection is at
  write-back in `recompute_chunks` (`src/world.rs:525`, write-back compares the fresh
  `sky_light` vec against the stored one before assigning) — an exact per-chunk equality
  check, cheap next to the BFS, not an approximation. Empty when nothing was dirty or
  the recompute rewrote identical values. Documented integrator contract on the method:
  remesh exactly these chunks (∩ loaded/meshed) after draining.
- `World::apply_light_dirty()` (`src/world.rs:450`) now delegates
  (`let _ = self.apply_light_dirty_affected();`), so every pre-existing call site
  (world tests, mesher tests, generation paths) compiles and behaves identically.
  `recompute_light` (single-chunk, generation/load path) discards the list; its
  signature is unchanged.

### Main wiring (src/main.rs)

- New `App::remesh_light_affected(affected, skip)` (`src/main.rs:2088`): remeshes only
  affected chunks that are loaded **and already have a mesh** (the reload pattern);
  unmeshed affected chunks are left to `mesh_batch`, which builds them with fresh light.
  Bounded by the changed set (≤ the 5×5 drain union, typically a handful), never a
  full-world remesh.
- `remesh_dirty` (`src/main.rs:2112`): drains via `apply_light_dirty_affected()`,
  rebuilds the edit chunks as before, then calls `remesh_light_affected` with the edit
  chunks as `skip` (already rebuilt with fresh light this call — no double build).
- `render_frame` drain before `mesh_batch` (`src/main.rs:2448`): affected chunks are
  remeshed immediately after the drain, before `mesh_batch` runs.
- `reload_resource_packs` drain (`src/main.rs:1477`): uses the affected variant but
  takes no separate pass — the existing loop right below remeshes every loaded chunk
  with a mesh (a superset of the affected set) with the new model map and fresh light.
  Comment at the site records this.

### Tests (TDD)

RED first: two new world tests referencing `apply_light_dirty_affected` →
compile FAIL (exit 101, `E0599 no method named apply_light_dirty_affected`, 8 errors).

- `apply_light_dirty_affected_reports_chunks_whose_light_changed_across_border`
  (`src/world.rs:1953`): two-chunk roofed room spanning the x=15|16 border (values pinned
  exactly as in the existing cross-border test: shaft 15, border 14→9, deep 10→9 after
  plugging). Asserts: empty drain → `[]`; after plugging the shaft across the border the
  affected list is exactly `[(0,0), (1,0)]` (sorted, both chunks changed) and the border
  cell really relit to 9; second drain → `[]`.
- `apply_light_dirty_affected_empty_when_edit_changes_no_light`
  (`src/world.rs:1994`): air→glass edit (non-opaque, propagates identically) marks the
  chunk dirty but the recompute rewrites identical values → affected `[]`.

GREEN (env: cargo+mingw PATH, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`):

- First targeted run hit the parallel skin agent mid-write in `resourcepack.rs`
  (`pixel()` signature change, 4 compile errors, exit 101) — waited 45 s and reran
  (cargo also queued on the shared build-dir lock): `cargo test --lib
  apply_light_dirty_affected` → **2 passed**.
- Full `cargo test` → **lib: 263 passed; bin: 34 passed; doc-tests: 0; exit 0**
  (counts include the parallel agent's new tests landing concurrently; no failures,
  no new warnings from world.rs/main.rs).

### Scope / concerns

- Touched only `src/world.rs` + `src/main.rs` (+ this report). `mesher.rs`/`render.rs`
  needed no changes — the existing `apply_light_dirty()` delegate kept them compiling.
  `menu.rs`/`resourcepack.rs` untouched.
- Remesh cost is now paid only for chunks whose light values truly changed; a drain with
  no dirty chunks or no value changes costs one empty-set check (plus, on a real drain,
  the pre-existing BFS).
- One accepted redundancy: in `render_frame`, an affected meshed chunk is rebuilt by
  `remesh_light_affected` outside `mesh_batch`'s 8-per-frame cap. The affected set is
  bounded by genuinely changed chunks (edit drains normally already happened in
  `remesh_dirty`, so the render-frame drain usually sees only generation/border inflow),
  so worst-case extra builds per frame stay small and finite.
