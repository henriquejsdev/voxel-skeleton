# Task 1 (v0.6) — Blocos novos + atlas 256×48 — Report

## Summary

Implemented exactly the brief in `src/block.rs` + `src/texture.rs` only:

- **12 new `Block` variants, ids 13–24** appended after `CraftingTable(12)` (existing ids untouched):
  `Sandstone(13), SnowyGrass(14), Cactus(15), Deepslate(16), CoalOre(17), IronOre(18), CopperOre(19), GoldOre(20), RedstoneOre(21), LapisOre(22), DiamondOre(23), EmeraldOre(24)`.
  - `from_id`/`id` roundtrip for 13–24; out-of-range now falls back to `Air` at 25 (was 13).
  - `name()` short snake_case: `sandstone, snowy_grass, cactus, deepslate, coal_ore, iron_ore, copper_ore, gold_ore, redstone_ore, lapis_ore, diamond_ore, emerald_ore`.
  - `canonical_name()`: `minecraft:sandstone`, **`minecraft:snow_block` for SnowyGrass** (its top tile is the pack `snow.png`), `minecraft:cactus`, `minecraft:deepslate`, `minecraft:coal_ore`, `minecraft:iron_ore`, `minecraft:copper_ore`, `minecraft:gold_ore`, `minecraft:redstone_ore`, `minecraft:lapis_ore`, `minecraft:diamond_ore`, `minecraft:emerald_ore`.
  - Flags: all opaque + solid, not transparent (the pre-existing default impls already give this; Cactus included as a full cube, per brief).
  - Hardness: Sandstone 1.5, SnowyGrass 0.5, Cactus 0.4, Deepslate 3.0, all 8 ores 3.0.
  - `tile()`: Sandstone 22 (all); SnowyGrass Top 23 / Bottom 2 (dirt) / sides 24; Cactus sides 25 / Top 26 / Bottom 26; Deepslate 27; CoalOre 28, IronOre 29, CopperOre 30, GoldOre 31, RedstoneOre 32, LapisOre 33, DiamondOre 34, EmeraldOre 35. Tiles 13–21 unchanged.
- **Atlas 48 tiles / 3 rows**: `ATLAS_TILES = 48`, `ATLAS_H = 48` (`ATLAS_W = 256` unchanged). `atlas_uv` is row-major 16×3 (`col = tile % 16`, `row = tile / 16`, half-texel inset on both axes); tiles 0–21 keep texel-space-equivalent UVs (same texel numerators, v denominator 32→48). Out-of-range clamps to tile 47.
- **`TILE_PATHS: [Option<&str>; 48]`**: indices 0–21 unchanged, 22–35 = `block/sandstone.png`, `block/snow.png`, `block/grass_block_snow.png`, `block/cactus_side.png`, `block/cactus_top.png`, `block/deepslate.png`, `block/coal_ore.png`, `block/iron_ore.png`, `block/copper_ore.png`, `block/gold_ore.png`, `block/redstone_ore.png`, `block/lapis_ore.png`, `block/diamond_ore.png`, `block/emerald_ore.png`; 36–47 `None`. (Needed-keys in `resourcepack.rs` derive from `TILE_PATHS` automatically — file untouched.)
- **`generate_atlas`**: tiles 0–21 untouched; new procedural drawings 22–35 (all fully opaque): 22 light warm sandstone with horizontal banding; 23 white snow; 24 snowy-grass side = snow cap (with drip) over dirt; 25 cactus side = ribbed green with pale spine specks; 26 cactus top = darker rim / lighter centre; 27 dark streaked deepslate; 28–35 ores = stone background (same 4×4-cell gray as tile 3) with 2×2-cell speckles in the ore colour (coal near-black, iron peachy tan, copper orange-brown, gold yellow, redstone red, lapis blue, diamond cyan, emerald green). Biome tint in `compose_atlas` remains pack-branch tiles 0/1/7 only (unchanged code).
- **`compose_atlas` / override**: work through the constants, no signature change — the pack-paste loop already iterates `TILE_PATHS` with `tile % 16` / `tile / 16`, so pack textures for tiles 22–35 land in rows 1–2 automatically. **Override note (per brief): an old 256×32 `atlas.png` override now stretches to 256×48** because `load_atlas_override` resizes with `resize_exact(ATLAS_W, ATLAS_H)` (`FilterType::Nearest`); documented in the fn doc comment too.

Only files touched: `src/block.rs`, `src/texture.rs` (plus this report). No other module edited.

## TDD evidence

Build env for every command (PowerShell):
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton`.

1. **Step 1 — failing tests written first** (in the same two files): extended `ALL` to 25 blocks + canonical table; new tests `block_v06_ids_names_and_flags` (ids 13–24 roundtrip, short+canonical names, opaque/solid flags), `block_v06_hardness_table` (1.5/0.5/0.4/3.0/ores 3.0 + break ticks), `block_v06_tiles_by_face` (SnowyGrass Top23/Bottom2/Side24, Cactus Side25/Top26/Bottom26, all-face tiles for sandstone/deepslate/ores); texture: dimensions 256×48/`ATLAS_TILES=48`, `atlas_uv(32)` in row 2 (`v0 = 32.5/48 ≥ 2/3`), tile-0 texel equivalence, clamp at 47, tiles 22–35 fully opaque + semantic spot-checks (snow bright, deepslate dark, cactus green-dominant, sandstone warm order, ore speckles / coal dark), `TILE_PATHS[48]` exact array; updated pre-existing 256×32 assertions in these two modules to 48.
2. **Step 2 — RED confirmed**: `cargo test --lib -- block texture` → exit 1, `error: could not compile voxel_skeleton (lib test) due to 173 previous errors` (E0599: new `Block` variants not found; E0277: `[Option<&str>; 32]` vs `[…; 48]`).
3. **Step 3 — implemented** (production edits described above).
4. **Step 4 — GREEN**:
   - `cargo test --lib -- block:: texture::` → **`33 passed; 0 failed`** (all `block::` + `texture::` tests).
   - `cargo test --lib -- block texture` (substring filter also pulls in inventory/mesher/resourcepack tests mentioning "block"/"texture") → 62 passed, 1 failed: `resourcepack::tests::compose_uses_pack_texture_and_keeps_procedural_elsewhere` (see Concerns — pre-existing hardcoded expectation in a file outside my scope).
   - `cargo test --lib` (full) → **200 passed; 2 failed**, both in `src/resourcepack.rs` (`:454` and `:480`) asserting `(256, 32)` where the atlas is now `(256, 48)` — expected cross-module constant update for T4; `resourcepack.rs` was explicitly off-limits for this task.
   - `cargo check` → bin fails with 2 non-exhaustive-match errors in `src/menu.rs` (new `Block` variants + T2's new `Item` variants lack label arms) — expected until T4, per brief ("o bin pode quebrar até a T4").

No sibling mid-write retries were needed after implementation settled (T2 `inventory` and T3 `world` tests pass in the full run above).

## Self-review (vs brief, item by item)

- [x] Ids 13–24 adjacent after `CraftingTable(12)`, none renumbered (existing `ALL` order preserved; `block_ids_roundtrip` still asserts 0–12 then 25/255 → Air).
- [x] `canonical_name()` exact strings incl. `SnowyGrass = minecraft:snow_block`.
- [x] All new blocks opaque + solid (Cactus too); tested.
- [x] Hardness table exact; tested incl. `break_ticks_hand` derivation (45/15/12/90…).
- [x] `tile()` per-face exact; tiles 13–21 untouched (existing crafting/item tile tests still pass).
- [x] `ATLAS_TILES=48`, `ATLAS_H=48`, `ATLAS_W=256`; `atlas_uv` 16×3 row-major, half-texel inset both axes; tiles 0–21 texel-equivalent (tested in texel space, not just fractions).
- [x] `TILE_PATHS[48]` exact entries 22–35, rest `None`; tested by full-array equality.
- [x] Procedural 22–35 drawn per brief descriptions; deterministic (seeded hash, no RNG) — `generated_atlas_is_deterministic` still passes over the whole 256×48 buffer.
- [x] Biome tint still only tiles 0/1/7 in the pack branch (code untouched; existing tint tests pass).
- [x] `compose_atlas`/override via constants; old 256×32 override stretches to 256×48 (documented here + in `load_atlas_override` doc).
- [x] Only `src/block.rs` and `src/texture.rs` modified (no `lib.rs`/`Cargo.toml`/`resourcepack.rs`/`inventory.rs`/`world.rs`/`main.rs`/`menu.rs` edits; no git used).

## Concerns

1. **Additive `Hash` derive on `Block`** (one word, in my file): T3's `world.rs` tests use `HashMap<Block, usize>` and failed to compile against the brief's enum shape (`error[E0599]: … doesn't satisfy block::Block: Hash`). Adding `Hash` to the existing derive list is purely additive and unblocks the parallel tasks; flagging here in case the integrator prefers T3 to switch to id-keyed counts instead — either way it's a one-line revert.
2. **`SnowyGrass` short name `snowy_grass`** is inferred from the existing snake_case pattern (`CraftingTable → crafting_table`); the brief pins only its canonical name (`minecraft:snow_block`). If T2/T4 expect a different short name, it's a one-line change in `name()` (pinned by my new test).
3. **Expected T4 leftovers** (outside my touch-list, intentionally not fixed): two `resourcepack.rs` tests still assert `(256, 32)` (lines 454, 480) and `menu.rs` label matches are non-exhaustive for the new `Block`/`Item` variants — both will fail until T4 updates them. Everything in `block::`/`texture::` is green.
