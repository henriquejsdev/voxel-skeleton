# Task 4 — Água com colormap de bioma (world.rs + texture.rs)

## Summary
- `src/world.rs`: added `impl Biome { pub fn water_color(&self) -> [u8; 3] }` returning `[0x3F, 0x76, 0xE4]` for all 7 variants (exhaustive match arms), doc citing `jar-worldgen-report.md` §3 line 133 (#3f76e4 identical in all 10 sampled 1.21.11 biomes, local 7 among them; notes future per-biome/per-vertex tint as separate task).
- `src/texture.rs`: in `compose_atlas` pack branch only, tile 10 now `tint_px(&mut px, crate::world::Biome::Plains.water_color())` (existing `tint_px`/`tint_channel` rounding `(c*t+127)/255`, RGB only). Alpha behaviour unchanged: pack pixel alpha copied verbatim, exactly as before (read from current code; no alpha rewrite added). This includes the `block/water.png` fallback path, which shares the same tile-10 branch. Procedural tile 10 untouched (never tinted; `compose_atlas` with empty map == `generate_atlas` still pinned). No other tile changed. `compose_atlas` doc updated to state the water tint.

## TDD evidence
Build env for all runs: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton/`. Exact commands:

1. RED (texture, before impl): `cargo test --lib water`
   - `compose_atlas_tints_pack_water_tile10_preserving_alpha` FAILED: left `[200,200,200,180]` right `[49,93,179,180]` ((200·63+127)/255=49, (200·118+127)/255=93, (200·228+127)/255=179, alpha 180).
   - `compose_atlas_water_falls_back_to_water_png` FAILED: left `[12,34,200,180]` right `[3,16,179,180]` (expectation updated in this task: fallback image is tinted like any pack tile 10).
   - 9 passed, 2 failed.
2. RED (world): `cargo test --lib biome_water_color`
   - Compile error E0599: no method `water_color` found for enum `world::Biome` (2 errors at test asserts). (Run also printed "Blocking waiting for file lock on build directory" — sibling agent building in parallel.)
3. GREEN targeted: `cargo test --lib water_color` → 1 passed. `cargo test --lib water` → 11 passed, 1 failed (see Concerns; the failure is the out-of-scope resourcepack test).
4. GREEN full: `cargo test --lib` → **235 passed, 1 failed** (same single out-of-scope failure). All `world::` and `texture::` tests pass.

## Files changed
- `src/world.rs` — `Biome::water_color()` + doc; test `biome_water_color_all_variants_match_jar_report` pinning all 7 variants to `[63,118,228]`/`[0x3F,0x76,0xE4]`.
- `src/texture.rs` — tile-10 tint arm in `compose_atlas` pack branch + doc sentence; new test `compose_atlas_tints_pack_water_tile10_preserving_alpha` (synthetic gray 200,200,200,180 → [49,93,179,180], plus procedural-untinted equality); updated stale expectation in `compose_atlas_water_falls_back_to_water_png` to tinted `[3,16,179,180]` (its old raw-color assertion contradicts the brief's tint rule for the shared tile-10 branch).
- No other files touched (menu.rs/main.rs sibling work avoided; resourcepack.rs not edited per scope).

## Self-review
- Brief verbatim: constant `#3f76e4` for all variants ✓; doc cites jar report §3 ✓; tint via existing `tint_px`, expression `crate::world::Biome::Plains.water_color()` ✓; alpha exactly as today's pack-branch behaviour (verbatim pack alpha; tint_px touches RGB only) ✓; procedural tile 10 unaltered and pinned by empty-map equality ✓; no other tile arms changed ✓.
- Tint arithmetic independently recomputed by hand for both test colours (49/93/179 and 3/16/179) and matches test output.
- Exhaustive match means adding a biome breaks compilation until its water colour is chosen — intentional guard for the future per-biome task.

## Concerns
1. **Out-of-scope failing test (needs its file owner):** `src/resourcepack.rs:1005` `folder_pack_with_only_water_png_loads_and_composes_into_tile_10` asserts raw `[12,34,200,180]` at tile 10. Post-change actual is `[3,16,179,180]` (correct tinted value). That file was explicitly off-limits for this task, so the test was left failing and is the **only** failure in `cargo test --lib` (235 passed). Fix is one expected-value change in resourcepack.rs (or accept `[3,16,179,180]`).
2. Constant tint via `Biome::Plains` in texture.rs is per brief; if a differently-tinted biome is ever added, this becomes per-vertex tinting (already noted in `water_color` doc).
