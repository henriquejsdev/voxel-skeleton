# Task 2 report — Bloco Bancada + atlas 256×32 com ícones

## Summary

Implemented exactly the brief in `src/block.rs` and `src/texture.rs` only:

- `Block::CraftingTable` as new id **12** (last variant): `name() = "crafting_table"`
  (short-name pattern of the enum), `canonical_name() = "minecraft:crafting_table"`,
  opaque + solid, not transparent, `hardness() = 2.5` (→ 75 ticks / 3.75 s hand-break
  via the existing formula), tiles Top 16 / North 18 / South+East+West 17 / Bottom 17.
- Atlas grown to **256×32**: `ATLAS_TILES = 32`, `ATLAS_H = 32` (`ATLAS_W = 256` unchanged).
- `atlas_uv(tile)` is now row-major over a 16×2 grid (`col = tile % 16`, `row = tile / 16`)
  with half-texel insets on both axes. Tiles 0–12 keep the exact same **u** spans as the
  old single-row atlas and sit in row 0 (v spans the top half of the taller atlas,
  i.e. `v0 = (row*16 + 0.5)/32`, `v1 = ((row+1)*16 − 0.5)/32`).
- `TILE_PATHS: [Option<&'static str>; 32]`: indices 0–12 unchanged;
  13 `item/stick.png`, 14 `item/wooden_pickaxe.png`, 15 `item/stone_pickaxe.png`,
  16 `block/crafting_table_top.png`, 17 `block/crafting_table_side.png`,
  18 `block/crafting_table_front.png`, 19 `item/wooden_axe.png`,
  20 `item/stone_axe.png`, 21 `item/apple.png`, 22–31 `None`.
  (`resourcepack.rs` derives needed keys from `TILE_PATHS`, so the new paths flow
  through automatically — no edit there, per brief.)
- Procedural drawings for tiles 13–21 in `tile_pixel` (+ small helpers):
  13 stick (diagonal brown band), 14 wooden pickaxe (handle + light-brown arc head),
  15 stone pickaxe (gray arc head), 16 crafting-table top (planks + dark grid lines),
  17 crafting-table side (planks + dark bottom strip), 18 front (planks + grid +
  two dark tool silhouettes), 19 wooden axe (handle + brown wedge), 20 stone axe
  (gray wedge), 21 apple (red circle + brown stem + green leaf).
  Item tiles (13–15, 19–21) have alpha 0 everywhere off-drawing (corners included);
  crafting tiles 16–18 are fully opaque. All drawings are deterministic (seeded hash).
- `generate_atlas` and `compose_atlas` now pack/paste row-major (col/row offsets);
  biome tint behavior for tiles 0/1/7 and the water fallback are unchanged.
  `load_atlas_override` already resized via `ATLAS_W × ATLAS_H`, so it now targets
  256×32: an old 256×16 `atlas.png` override stretches vertically to 256×32
  (acceptable per brief, noted here as required).

## TDD evidence

Build env for every command below:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`,
workdir `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`.

- **RED** (after adding failing tests only): `cargo test --lib block`
  → failed to compile (`could not compile voxel_skeleton (lib test) due to 283 previous
  errors`). The failures included the expected ones from this task (missing
  `Block::CraftingTable`, `TILE_PATHS` `[Option<&str>; 16]` vs `[; 32]` mismatch) mixed
  with sibling T1's in-progress `inventory.rs` rewrite landing at the same moment
  (undeclared `Item` type etc.). Per instructions this was treated as a sibling
  mid-write failure: implementation proceeded and the commands were re-run after
  the sibling files settled.
- **GREEN (this task's modules)**:
  - `cargo test --lib block::tests` → **12 passed, 0 failed** (includes new
    `block_crafting_table_properties`: id 12 roundtrip, canonical name, hardness 2.5,
    75 ticks / 3.75 s, survival-breakable, opaque+solid, tiles 16/18/17/17).
  - `cargo test --lib texture::tests` → **15 passed, 0 failed** (includes new
    `atlas_uv_row_major_second_row` — tile 16 in row 1 with `v0 >= 0.5`, tile 17 u > tile 16 u
    on the same row; `atlas_uv_first_row_tiles_0_to_12_equivalent`; and
    `generated_new_tiles_have_opaque_pixels_and_item_corners_transparent` —
    every tile 13–21 has an opaque pixel, item corners are alpha 0, crafting tiles
    fully opaque; determinism test covers the whole new atlas).
- **Full lib** (context): `cargo test --lib` → **188 passed, 2 failed**.
  Both failures are in `src/resourcepack.rs` tests
  (`compose_uses_pack_texture_and_keeps_procedural_elsewhere` at line 454 and
  `compose_handles_32x32_square_and_animated_strip` at line 480) asserting the old
  `(256, 16)` atlas size — outside this task's permitted files; expected to be
  updated by the T4 integration pass.
- **Bin**: `cargo check` → fails with 13 errors in the bin target, as expected
  before T4 (e.g. non-exhaustive `Block` match in `menu.rs:1989` not covering
  `CraftingTable`, and `main.rs` still calling the pre-T1 inventory API).
  The library itself compiles and its tests run.

`rustfmt` is not installed for this toolchain (`rustfmt.exe is not installed for
the toolchain 'stable-x86_64-pc-windows-gnu'`), so no format check was run;
code follows the existing file style manually.

## Files changed

- `src/block.rs` — `CraftingTable` variant (id 12) in enum/`from_id`/`id`/`name`/
  `canonical_name`/`hardness`/`tile`; tests widened (`ALL` 13 entries, unknown-id
  check now 13) plus the new properties test.
- `src/texture.rs` — `ATLAS_TILES`/`ATLAS_H`, `TILE_PATHS[32]`, row-major
  `atlas_uv`/`generate_atlas`/`compose_atlas`, procedural tiles 13–21 + helpers
  (`on_handle`, `pickaxe_pixel`, `axe_pixel`, `apple_pixel`, `crafting_base_pixel`);
  existing tests updated to 256×32 plus the new UV/icon tests; test helper
  `tile_pixel` updated to row-major addressing.
- `.superpowers/sdd/2026-12-12-v0.5-crafting/task-2-report.md` — this report.

No other files touched (no `lib.rs`, `Cargo.toml`, `inventory.rs`, `save.rs`,
`resourcepack.rs`, `main.rs`, `menu.rs`, `crafting.rs`).

## Self-review

- Brief checklist re-verified line by line: id/order, canonical name, hardness 2.5,
  exact tile mapping, atlas constants, `atlas_uv` grid + half-texel insets,
  `TILE_PATHS` verbatim strings, per-tile drawing descriptions, transparent item
  backgrounds, deterministic generation, tint/compose unchanged for tiles 0–12,
  override resize through the constants.
- Re-checked index math in all three packing sites (`generate_atlas`,
  `compose_atlas` paste loop, `atlas_uv`) — all use `col = tile % 16`, `row = tile / 16`.
  The grass-side overlay index in `compose_atlas` still uses the literal tile-1
  offset, which is unchanged because tile 1 is row 0, col 1.
- Tiles 22–31 have no drawing (brief specifies none); they fall through to the
  pre-existing magenta fallback, same as unused tiles did before.
- `Block::name()` choice: brief only said "follow the existing short-name pattern";
  `"crafting_table"` mirrors `canonical_name` without the namespace (cf. `cobblestone`).
  Flagging in case T4/UI expects a different label.

## Concerns

- Two `resourcepack.rs` tests still assert `(256, 16)` and fail the full `--lib` run
  (188 passed / 2 failed). Out of scope here by instruction; needs the T4 pass.
- The bin target does not compile until T4 (13 errors; includes the new
  non-exhaustive match on `CraftingTable` in `menu.rs`). Expected per brief.
- A pre-existing 256×16 `atlas.png` override will stretch to 256×32 on load
  (documented above; brief deemed this acceptable).
- Icon art is intentionally simple procedural silhouettes driven by the seeded
  hash for shading — recognizable shapes (per the brief's descriptions) but not
  faithful Minecraft textures; real packs override via `TILE_PATHS` keys.
- `atlas_uv` for tiles 0–12: u values are bit-identical to before; v values are
  the top-half equivalents under the doubled height (the only coherent reading of
  "equivalent, row 0" once `ATLAS_H = 32`). Locked in by
  `atlas_uv_first_row_tiles_0_to_12_equivalent`.
