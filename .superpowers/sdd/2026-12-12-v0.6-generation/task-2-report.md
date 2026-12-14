# Task 2 Report — Itens de minério + drops/velocidades estendidos (`src/inventory.rs` only)

## Summary
Implemented the brief exactly, touching only `src/inventory.rs`:
- 8 new `Item` variants appended after `Apple` (existing variants untouched): `Coal`, `RawIron`, `RawCopper`, `RawGold`, `Redstone`, `Lapis`, `Diamond`, `Emerald`.
- `canonical_name()`: `minecraft:coal`, `raw_iron`, `raw_copper`, `raw_gold`, `redstone`, `lapis_lazuli`, `diamond`, `emerald` (all `minecraft:`-prefixed).
- `icon_tile()`: 36, 37, 38, 39, 40, 41, 42, 43 respectively.
- `max_durability() = None` and `is_tool() = false` for the 8 (falls out of the existing wildcard/`matches!` arms; asserted in tests).
- `from_canonical_name`: covers the 8 new items **and** the 12 new T1 blocks as `Item::Block` using T1's pinned canonical names — including the non-obvious `SnowyGrass → minecraft:snow_block` (`sandstone`, `cactus`, `deepslate`, `coal_ore`, `iron_ore`, `copper_ore`, `gold_ore`, `redstone_ore`, `lapis_ore`, `diamond_ore`, `emerald_ore`).
- `tool_speed_for`: pickaxes (wood 2 / stone 4) extended to `{Sandstone, Deepslate, CoalOre, IronOre, CopperOre, GoldOre, RedstoneOre, LapisOre, DiamondOre, EmeraldOre}` (plus existing Stone/Cobblestone); axes unchanged (Log/Planks/CraftingTable); everything else 1.
- `is_correct_tool_for`: pickaxe ⇒ `{Stone, Cobblestone, Sandstone, Deepslate, all 8 ores}`; axe ⇒ `{Log, Planks, CraftingTable}`; else false. (SnowyGrass/Cactus deliberately not pickaxe-correct.)
- `break_drops` extended: `Sandstone ⇒ pickaxe ? [Sandstone] : []`; `SnowyGrass ⇒ [Dirt]` (hand OK); `Cactus ⇒ [Cactus]` (hand OK); `Deepslate ⇒ pickaxe ? [Deepslate] : []`; `CoalOre ⇒ [Coal]`, `IronOre ⇒ [RawIron]`, `CopperOre ⇒ [RawCopper ×3]`, `GoldOre ⇒ [RawGold]`, `RedstoneOre ⇒ [Redstone ×4]`, `LapisOre ⇒ [Lapis ×6]`, `DiamondOre ⇒ [Diamond]`, `EmeraldOre ⇒ [Emerald]` — all ore drops gated on correct pickaxe, ×N as N equal entries (`vec![Item::RawCopper; 3]` etc., with fixed-count comments).

## TDD evidence
- **RED (Step 1–2):** Extended the in-file tests first (`ALL_BLOCKS` 13→25, `NON_BLOCK_ITEMS` 6→14, added `ORE_BLOCKS`/`PICKAXE_BLOCKS` consts; pinned-string tables for all 8 items + 12 blocks; icon 36–43; speed/correct loops incl. axe-on-ore = 1/incorrect and stick-on-ore incorrect; full `break_drops` table incl. hand-on-ore ⇒ `[]`, wooden pickaxe on IronOre ⇒ `[RawIron]`, copper ⇒ 3× RawCopper, SnowyGrass hand ⇒ `[Dirt]`, Cactus hand ⇒ `[Cactus]`, Deepslate no-pick ⇒ `[]` / pick ⇒ `[Deepslate]`). Ran `cargo test --lib inventory` → **FAIL** (exit 1): `no variant … Sandstone/SnowyGrass/Cactus/Deepslate/*Ore found for enum Block` and missing new `Item` variants — T1 had not landed yet.
- **Implementation (Step 3):** Production code above. Intermediate reruns failed only on T1/T3 files (missing `Block` variants, then T3's in-progress `world.rs`); grep confirmed **zero `inventory.rs` errors** while blocked, then waited/pollled (~1 min) per brief instead of changing contracts.
- **GREEN (Step 4):** Final `cargo test --lib inventory` → `running 35 tests … test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 167 filtered out` (EXIT:0). The pinned-string assertions also verify T1's landed `canonical_name()` values match (incl. `snow_block`).

## Files changed
- `src/inventory.rs` only (production + its tests). No other source file touched. (This report is the only other write.)
- Also ran full `cargo test --lib` for awareness: 200 passed, 2 failed in `resourcepack::tests` (`compose_*`, atlas height `(256, 48)` vs old expected `(256, 32)`) — T1/atlas territory, untouched by this task, presumably T1's to reconcile.

## Self-review
- Brief-vs-code line by line: variant order/names, canonical strings, icon tiles 36–43, `None`/`false` for durability/tool, speed 2/4 sets, correct-tool sets, every drop arm and count (3/4/6) verified against brief lines 5–13; all covered by passing tests.
- `break_drops` match remains exhaustive over `Block` (compiler-verified post-T1).
- Existing behavior preserved: all 35 inventory tests pass, including the 27 pre-existing ones (stacking, durability, save roundtrip unchanged).
- `rustfmt` check not run: component not installed for this toolchain (`rustfmt.exe is not installed … stable-x86_64-pc-windows-gnu`). New code follows the file's existing formatting style manually.

## Concerns
- Full `--lib` is not green due to the 2 `resourcepack` atlas-height tests noted above — outside T2 scope/file allowance; flagging for parent/T1.
- No other concerns. Contracts were programmed against T1's pinned names from `task-1-brief.md` and confirmed by the now-landed `block.rs`.
