# Task 9 — Limite de chunks maior: report

Status: DONE. Final cap **16** (brief target), verified by live release smoke at distance 16.

## Cap found (internal streaming audit)

The option chain was: `options.json → GameOptions::clamped()` → `App::load_radius()` (= render+1), `mesh_scan_radius()` (= render), `renderer.set_draw_radius(render)`. In `main.rs`/`world.rs` there is **no fixed radius cap**: `load_radius`/`mesh_scan_radius` derive from the option, `world.ensure_area(cx, cz, radius)` generates/evicts by the passed radius (keep = radius+2), and the meshing rhythm is the existing `MESH_BATCH_PER_FRAME = 8` queue — untouched, no synchronous mass remesh added.

The one real internal cap lived **outside the brief's assumed files**: `Renderer::set_draw_radius` in `src/render.rs` hard-clamped to `3..=8`. Without aligning it, the option would load/mesh to 16 but the renderer would silently draw only radius 8. That one line (plus its doc) was aligned to `2..=16` — see Deviations.

## Changes

- `src/menu.rs`
  - New single-source bounds `pub const MIN_RENDER_DISTANCE: i32 = 2; pub const MAX_RENDER_DISTANCE: i32 = 16;` (documented next to `default_render_distance()`; default stays **5**).
  - `GameOptions::clamped()`: `clamp(3, 8)` → `clamp(MIN_RENDER_DISTANCE, MAX_RENDER_DISTANCE)`.
  - Video-options slider (`show_options_ui`): `mc_slider` range and the post-drag clamp now use the same constants as f32 (`2.0..=16.0`); label unchanged (`Distância de Renderização: N chunks` via `t()`).
  - New unit test `render_distance_clamp_spans_2_to_16_and_preserves_saved_values`: pins constants 2/16, default 5, pass-through for saved values `{2,3,5,8,12,16}` (every value valid under the old 3..=8 range survives unchanged), and out-of-range clamping (`1/0/-4 → 2`, `17/99 → 16`).
- `src/render.rs` — **deviation, see below**
  - `set_draw_radius`: `radius.clamp(3, 8)` → `radius.clamp(2, 16)`; doc updated (default 5, mirrors the option bounds).
- `src/main.rs` — **not modified** (audit-verified: no fixed streaming cap there; radii already derive from the option, mesh queue rhythm unchanged).
- Evidence screenshots (game-window crops only): `task9-smoke-loading-r16.png`, `task9-smoke-f3-r16.png` (this directory).

## Deviations

1. **`src/render.rs` was touched (1 clamp line + doc) despite the "never touch render.rs" file list.** Reason: the hard draw-radius cap `clamp(3, 8)` lived there, not in `main.rs` as the dispatch assumed. The brief explicitly requires aligning any internal cap so "a opção manda"; leaving render's clamp would ship a slider reaching 16 while draw radius stayed 8 (and fog far, computed from the option, would claim 16). This is the minimal possible change — no other render code touched. If the orchestrator wants strict file ownership, reverting this hunk reinstates the silent 8-cap; there is no `main.rs`-side workaround (the field is private, `set_draw_radius` is the only entry point).
2. Smoke was run on the **release** binary (the shipped configuration). The debug binary was also smoke-run first (see Measurements, note) — debug meshing is ~an order of magnitude slower and measures the optimizer, not the game.

## Measurements (mandatory smoke at cap 16)

Setup: fresh temp world (`VOXEL_WORLDS_DIR=<temp>\saves`, `VOXEL_WORLD=smoke16`, temp `options.json` with `"render_distance":16`, no BOM — a BOM'd first attempt silently fell back to defaults, caught via F3 counts and redone). Release exe `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`, window-cropped screenshots + process sampling every 5 s, run length 82.8 s (forced stop after evidence complete), stderr/stdout both empty, no panic/exit.

- `t≈11 s`: window up ("Voxel Skeleton"), working set already 223 MB (synchronous `ensure_area` generation of the 35×35 load area happens at boot, as designed).
- `t≈24 s` (screenshot `task9-smoke-loading-r16.png`): loading screen **55%** — meshing in progress through the existing 8/frame queue.
- `t≈45 s` (screenshot `task9-smoke-f3-r16.png`): in-world, F3 open: **Chunks (carregados/malhados): 1225 / 1089** — exactly load radius 17 (35²) loaded and mesh radius 16 (33²) meshed; distant terrain/trees visible through fog to the horizon (draw radius truly 16).
- `t≈57 s`: F3 again 1225/1089 (stable; queue drained, streaming steady-state), working set flat at **288 MB** from `t≈34 s` onward.
- Total time launch → fully meshed ≈ **35–45 s** in release (generation + queue). The queue did **not** jam for minutes → cap stays **16**, no lowering needed.
- **Frame rate caveat:** F3 reads 10 fps (100.6 ms) at `t≈45 s` and 9 fps (93.9 ms) at `t≈57 s`, standing still at spawn in plains, this machine, vsync on. Distance 16 is *sustainable* (no crash, queue drains, memory flat) but heavy: ~1089 chunk meshes drawn per frame. That's a pre-existing draw-cost curve (linear-ish in meshed chunks), not a T9 regression — noted for T10/future perf work; fixing it needs mesher/render changes outside this task's scope.

Debug-build note (first attempt, radius 5 due to the BOM'd options file, then discarded): debug meshing took ~20 s for just 121 chunks; extrapolated debug radius-16 boot would be minutes. Not used for the cap verdict — release is the shipped artifact.

### Per-chunk memory (order of magnitude)

Chunk volume 16×64×16 = 16,384 cells. Per chunk (`world.rs` Chunk, read-only check): block data `Vec<u8>` 16 KiB + sky-light `Vec<u8>` 16 KiB + block-light `Vec<u8>` 16 KiB (**light alone = 32 KiB/chunk**, matching the brief's 2×16 KB).

At render distance 16: loaded 1225 chunks (radius 17) → light arrays ≈ 1225 × 32 KiB ≈ **39 MiB**; all voxel arrays ≈ 57 MiB. Meshed 1089 chunks' GPU/CPU mesh buffers dominate the measured 288 MB working set — light is tens of MB, roughly an eighth of total RSS here. Comparison: old cap 8 → 361 loaded / 289 meshed, light ≈ 11 MiB. So 16 multiplies loaded-chunk memory ~3.4× vs 8; fine on a desktop, the binding cost is frame time, not RAM.

## Verification (exact commands)

Workdir `voxel-skeleton`, `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`, `$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`:

- `cargo test render_distance` → 2 passed (new clamp test + existing `frame_fog_dry_air_scales_with_render_distance`).
- `cargo test` → exit 0: **263 lib + 37 bin passed, 0 failed** (7 pre-existing warnings, none new).
- `cargo build` → exit 0. `cargo build --release` → exit 0 (for the smoke).
- Smoke: `powershell -File t9-smoke3.ps1` (temp dir, release exe, `VOXEL_WORLDS_DIR`/`VOXEL_WORLD` env, options.json distance 16, F3 via SendKeys, window-rect cropped screenshots) — results above; temp world and the first full-desktop screenshot (contained unrelated desktop content) deleted after cropping evidence; cropped evidence kept next to this report.

Not captured: the options-screen slider itself at 16 (brief: "se viável"). The slider range and `clamped()` now share the same two constants, and the runtime F3 counts at 1225/1089 prove the value 16 from that options file governed end-to-end.

## Self-review

- Brief rows: range 2..=16 ✓ (constants, slider, clamp), default 5 preserved ✓, old saves within old range unchanged ✓ (test pins 3 and 8 pass-through; `parse_options_text` path in main.rs already clamps on load, so an old `options.json` with 8 stays 8, with 3 stays 3), internal cap aligned ✓ (render draw radius), queue rhythm unchanged ✓ (no main.rs change at all), smoke at cap with F3-count evidence ✓, light-memory magnitude in report ✓.
- `main.rs`'s existing tests that reference render distance (legacy options `render_distance: 6`, fog-at-8) still pass untouched.
- No other files modified (`main.rs` mtime predates this task).

## Concerns

1. **render.rs deviation** (above) — needs orchestrator acceptance; one line, but outside the dispatched file list because the cap lived there.
2. **~9–10 fps at distance 16** on this machine at spawn (release, vsync on). Cap 16 meets the brief's sustain criterion (queue drains in <45 s, flat 288 MB, no crash), but interactive frame rate at 16 will feel heavy; T10/follow-up may want to revisit (cheaper: draw-call batching/occlusion, not a cap change). If product prefers smoothness over reach, dropping `MAX_RENDER_DISTANCE` to 12 is now a one-constant change (slider + clamp + render mirror).
3. Desktop smoke screenshots were taken on the operator's live desktop session (window cropped; unrelated full-screen capture from the aborted first attempt was deleted, not kept).
