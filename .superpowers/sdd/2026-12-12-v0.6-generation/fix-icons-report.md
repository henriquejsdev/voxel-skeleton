# v0.6 snapshot fix — ore item icons (tiles 36-43)

Date: 2026-12-13. Scope touched only: `src/texture.rs`,
`versions/v0.6.0-generation/manifest.json`, and the snapshot exe copy.
No git. No other source files edited.

## Changes (src/texture.rs)

- `TILE_PATHS` (lines 80-87): tiles 36-43 now carry pack paths
  `item/coal.png`, `item/raw_iron.png`, `item/raw_copper.png`,
  `item/raw_gold.png`, `item/redstone.png`, `item/lapis_lazuli.png`,
  `item/diamond.png`, `item/emerald.png` (were `None`). Tiles 44-47
  remain `None` (magenta filler). Loader needed-keys derive from
  `TILE_PATHS` automatically; `resourcepack.rs` untouched.
- New procedural icon helpers, seeded-hash jitter style matching the
  existing item tiles (13-21), all on transparent background:
  - `in_lump_cluster` (line 262): overlapping lump circles mid-tile.
  - `in_gem_cluster` (~line 271): overlapping chunky blocks (lapis).
  - `cluster_pixel` (line 279): base/light/dark jittered coloring.
  - `redstone_pixel` (line 299): small mound widening to the base row
    plus base specks.
  - `diamond_pixel` (line 319): faceted gem, wide crown tapering to a
    bottom point, bright top facet / central ridge / dark point.
  - `emerald_pixel` (line 348): green rectangle gem, four corners cut,
    light top-left facets, dark bottom-right facet.
- `tile_pixel` match arms (lines 612-649): 36 coal (black/dark-gray
  lumps, light speckles), 37 raw iron (gray-beige nuggets), 38 raw
  copper (orange/salmon nuggets), 39 raw gold (yellow nuggets),
  40 redstone (red dust pile), 41 lapis (deep blue cluster, lighter
  speckles), 42 diamond (cyan gem), 43 emerald (green gem).
  Outside each shape the pixel is `[0,0,0,0]`; no shape touches a corner.
- Doc comment for `TILE_PATHS` updated to mention ore icons 36-43.

## Tests (src/texture.rs #[cfg(test)])

- Updated `tile_paths_match_block_registry_tiles`: full-array expected
  value now lists the 8 item paths at 36-43 (4 `None` remain at 44-47),
  plus individual pins `TILE_PATHS[36..=43]` (lines ~1244-1251).
- New `generated_ore_item_tiles_36_to_43_transparent_corners_not_magenta`
  (line 1127): every tile 36-43 has >= 10 opaque pixels, all four corners
  alpha 0, and no pixel is magenta `(255,0,255)` in any alpha.
- New `compose_atlas_ore_item_pack_texture_lands_at_tile36` (line 1159):
  a pack map with `item/coal.png` solid `[12,34,56,255]` lands exactly on
  tile 36; tile 37 stays procedural. This proves the pack path wiring.

## Test evidence (actual runs)

Build env: `PATH` prepended with `%USERPROFILE%\.cargo\bin` and
`%USERPROFILE%\mingw64\bin`; `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`.

- `cargo test` (full): **lib 207 passed, bin 20 passed, doc-tests 0;
  total 227; 0 failed** (exit 0 on the logged rerun). Previous manifest
  counts were lib 205 / bin 20 / total 225 — the +2 lib tests are the two
  new texture tests above; the updated full-array TILE_PATHS test kept
  its single test slot.
- `cargo build --release`: green (exit 0, 36.46s; only the 2 pre-existing
  `menu.rs` dead-code warnings, unrelated to this change).

## Snapshot repackage

- Exe recopied: `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`
  -> `versions/v0.6.0-generation/voxel-skeleton.exe`.
- New snapshot: **28129254 bytes**, SHA-256
  `82EDC6D876B8ED30145D2A6F2F040BCAEA031F3B37E034E0D64727ECD9511C4A`
  (computed with `Get-FileHash` on the copied file).
- `manifest.json`: only `binary.sha256`, `binary.bytes`, and
  `tests {lib:207, bin:20, total:227}` updated (lines 8-9 and 58-62).
  All other fields and mechanics text preserved verbatim per brief —
  note the older mechanics/limitations entries that describe tiles
  36-43 as magenta filler therefore still read as written; the code
  and tests above are the current truth for those tiles.

## Smoke

Temp `VOXEL_WORLDS_DIR` under `%TEMP%\voxel-smoke-icons-10176\worlds`,
cwd = that temp dir, `VOXEL_WORLD`/`VOXEL_TEXTURE_DIR` unset, snapshot
exe launched: process alive after ~6s at the title screen (window title
reported empty). `CloseMainWindow` was sent but the process did not exit
within 5s, so it was stopped with `Stop-Process`; afterwards **zero**
`voxel-skeleton` processes remained. Real project `saves/` was absent
before and after (unchanged); the temp worlds dir stayed empty (title
screen is ephemeral, nothing written).

Honesty note: inventory icons are only visible with ore items in the
inventory/hotbar, which this title-screen smoke does not reach — the
unit tests (`generated_ore_item_tiles_36_to_43_*`,
`compose_atlas_ore_item_pack_texture_lands_at_tile36`) are the proof for
the icon drawing and pack wiring, not the smoke.
