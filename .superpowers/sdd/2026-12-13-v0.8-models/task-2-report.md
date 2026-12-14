# Task 2 — Correções de tiles (bancada/deepslate/arenito/cacto) + tiles 44–47

## Summary

Implemented exactly the brief in `src/block.rs` and `src/texture.rs` only:

- `Block::tile()` corrected:
  - CraftingTable: Top 16, **West 18** (front), North/South/East 17, **Bottom 4** (oak_planks).
  - Deepslate: Top/Bottom **44**, sides 27.
  - Sandstone: Top **45**, Bottom **46**, sides 22.
  - Cactus: sides 25, Top 26, **Bottom 47**.
  - SnowyGrass unchanged: Top 23, Bottom 2, sides 24. All other tiles unchanged.
- `TILE_PATHS[44..48]` = `"block/deepslate_top.png"`, `"block/sandstone_top.png"`,
  `"block/sandstone_bottom.png"`, `"block/cactus_bottom.png"` (array still `[Option<&str>; 48]`).
- Procedural `tile_pixel` arms 44–47 in `generate_atlas` (all alpha 255, no magenta filler):
  - 44 deepslate_top: dark blue-gray (base 64/66/74) with diagonal/horizontal streaks — darker than side 27.
  - 45 sandstone_top: smooth light tan (233/219/176) with a darker horizontal band at y=7..=8.
  - 46 sandstone_bottom: mid tan (196/182/140) with a darker horizontal band at y=7..=8.
  - 47 cactus_bottom: dark ribbed green (base 38/98/38), vertical ribs every 4 columns.

## TDD evidence

Build env for all runs (PowerShell, workdir `voxel-skeleton`):
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`

### RED (tests first, before implementation)

Command: `cargo test --lib -- block:: texture::`

Result: `FAILED. 32 passed; 4 failed` — exactly the expected failures:

- `block_crafting_table_properties`: `left: 18, right: 17` (North still front 18)
- `block_v06_tiles_by_face`: `left: 22, right: 45` (Sandstone Top still 22)
- `generated_tiles_44_to_47_opaque_distinct_and_not_magenta`: tile 44 was `[255,0,255,255]` magenta filler
- `tile_paths_match_block_registry_tiles`: `TILE_PATHS[44..48]` still `None×4`

### Intermediate sibling mid-write failures (wait-and-rerun, per instructions)

- 1st GREEN attempt: compile failed in `src/mesher.rs` (T3): unresolved `crate::model`,
  missing `build_chunk_mesh_with_models` — T1's `model.rs` did not exist yet.
- After `Start-Sleep 30` + rerun: compile failed in `src/model.rs:147` (T1 mid-write):
  mismatched closing delimiter / unclosed `format!`.
- After `Start-Sleep 45` + rerun: siblings' code compiled; GREEN (below).

### GREEN

Command: `cargo test --lib -- block:: texture::` (clean rerun, exit captured via `$LASTEXITCODE`)

Result: **`test result: ok. 36 passed; 0 failed; 0 ignored; 195 filtered out`, `EXIT=0`**

Note: an earlier piped run showed shell exit 1 purely from PowerShell stderr wrapping;
the clean rerun confirms `EXIT=0`. The 2 compile warnings in that run are in sibling files
(`mesher.rs` unused `v1`, `model.rs` dead `name()`), not in block.rs/texture.rs.

## Files changed

- `src/block.rs` — `tile()` arms for CraftingTable/Sandstone/Cactus/Deepslate; updated
  `block_crafting_table_properties` and `block_v06_tiles_by_face` tests (SnowyGrass asserts kept).
- `src/texture.rs` — `TILE_PATHS[44..48]` paths (+ doc-comment mention of v0.8 tiles);
  new `tile_pixel` arms 44–47; updated `tile_paths_match_block_registry_tiles` expected array
  + per-index asserts 44–47; new test `generated_tiles_44_to_47_opaque_distinct_and_not_magenta`
  (opaque 255, non-magenta, ≥1 differing pixel vs neighbours 27/22/25 and also 26 for tile 47).

No other files touched. No git used. No subagents/reviewers dispatched.

## Self-review

- [x] CraftingTable West18/Bottom4, Deepslate Top/Bottom44, Sandstone Top45/Bottom46,
      Cactus Bottom47 — all asserted per-face in tests.
- [x] SnowyGrass Top23/Side24/Bottom2 unchanged (code untouched, tests still assert it).
- [x] `TILE_PATHS[44..48]` exact strings; array length still 48.
- [x] Tiles 44–47 opaque (alpha 255 everywhere) and distinct from 27/22/25 (test checks ≥1 pixel).
- [x] Nothing else changes: only added `tile_pixel` arms 44–47 (tiles 0–43 code untouched);
      only the four named `tile()` matches changed in block.rs.
- [x] Scope: only `src/block.rs` + `src/texture.rs` edited by this task.

## Concerns

- Full test suite / bin were not run by this task (brief: bin may break until T4 — expected).
  The filtered `--lib` run compiles the whole lib (incl. sibling `model.rs`/`mesher.rs` as of
  the GREEN run) and passes 36/36 in block+texture; full-suite green is for T4/integration.
- Pre-existing consumer to be aware of (out of my touch scope): `src/inventory.rs` renders block
  item icons via `tile(Face::North)`, so the CraftingTable icon now shows side tile 17 instead of
  front 18. That follows the brief's West=front correction; flagging in case T4 wants the icon
  face handled deliberately.
- Procedural drawings for 44–47 follow the brief's qualitative descriptions; real pack textures
  override them via the new `TILE_PATHS` entries when present.
