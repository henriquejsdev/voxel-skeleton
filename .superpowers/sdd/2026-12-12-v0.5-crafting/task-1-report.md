# Task 1 Report — Item geral + pilhas com durabilidade

## Summary

Implemented the v0.5 Task 1 brief exactly, touching only `src/inventory.rs`
and the `SavedStack.durability` field (plus its test literals/new test) in
`src/save.rs`:

- `Item` enum (`Block(Block)`, `Stick`, `WoodenPickaxe`, `StonePickaxe`,
  `WoodenAxe`, `StoneAxe`, `Apple`) with `canonical_name`,
  `from_canonical_name` (all 13 blocks incl. `minecraft:crafting_table` +
  the 6 non-block items), `icon_tile` (Block ⇒ `tile(Face::North)`;
  13/14/15/19/20/21 for the items), `max_durability` (59/131, else `None`),
  `is_tool`, `tool_speed_for`, `is_correct_tool_for`.
- `break_drops(block, held)` per the full spec table: a held item only counts
  when it is the correct tool (pickaxe⇒Stone/Cobblestone, axe⇒Log/Planks/
  CraftingTable); Grass⇒Dirt, Dirt⇒Dirt, Sand⇒Sand, Log/Planks/CraftingTable
  ⇒self, Leaves/Glass/Bedrock/Air/Water⇒[].
- `ItemStack { item, count, durability }` with `new` (tools forced to count 1
  — 0 treated as 1 — at full durability; others keep count, durability `None`)
  and `is_tool_stack`.
- `Inventory`: `add_block` replaced by `add_item` (existing stacks first —
  stacks with `durability: Some` are never stacking targets — then empty
  slots; tools take one slot each at full durability; returns leftover),
  `count_of(Item)`, `selected_stack`, `take_selected` (whole stack),
  `decrement_selected` (tools leave whole; others decrement, empty at zero),
  `damage_selected_tool` (−1 per call, `true` + removal only when it breaks),
  `set_selected`/`swap_slots` unchanged, `to_saved`/`from_saved` with the
  `(Item, u8, Option<u16>)` triple (pad/truncate 36, count 0⇒empty,
  non-tool clamp 64, tool count=1 with durability clamped to 1..=max or max
  when `None`).
- `save.rs`: `SavedStack { block, count, #[serde(default)] durability }`;
  the `block` field name is unchanged (now holds the item's canonical name,
  old block-name saves stay valid).

Existing inventory tests were migrated to the new model and extended with all
brief Step-1 cases (canonical roundtrip, icon tiles, tool tables, full
`break_drops` table, stacking/tool-slot/leftover rules, take/decrement,
59-hit durability break, saved roundtrip with durability, old-save
`from_saved`, clamps). A serde test in `save.rs` covers old saves without the
field (`durability: None`) and worn-tool roundtrip.

## TDD evidence

- **RED:** wrote the new inventory tests against the old model first, then
  `cargo test --lib inventory` failed to compile (exit 1) with the expected
  missing-API errors: unresolved `Item`, no `ItemStack::new`, no
  `item`/`durability` fields (also visible from the parallel T3
  `crafting.rs` referencing the same new API), and `Block::CraftingTable`
  not yet present (T2 still in flight).
- **Wait for T2:** per instructions, waited instead of changing the contract.
  One intermediate run failed inside T2's in-progress `texture.rs`
  (`TILE_PATHS` length mismatch, E0277 at texture.rs:610); after ~45 s T2's
  slices landed (`Block::CraftingTable` id 12, canonical name, tiles).
- **GREEN (module):** `cargo test --lib inventory` → **35 passed, 0 failed**.
  `cargo test --lib save::` → **13 passed, 0 failed** (includes the new
  `saved_stack_durability_defaults_for_old_saves_and_roundtrips`).
- **Full lib:** `cargo test --lib` → **188 passed, 2 failed** (exit 101).
  Both failures are in `resourcepack::tests` (T2's area, see Concerns):
  `compose_uses_pack_texture_and_keeps_procedural_elsewhere` and
  `compose_handles_32x32_square_and_animated_strip`, asserting atlas size
  `(256, 16)` but getting `(256, 32)` after the atlas grew. No inventory or
  save test fails.
- **Bin (expected broken):** `cargo check --bin voxel-skeleton` fails with
  13 errors, all in `main.rs` old call sites (`stack.block`, `add_block`,
  type mismatches on `take_selected`/`to_saved`/`from_saved`, missing
  `durability` in a `SavedStack` literal, non-exhaustive match on
  `Block::CraftingTable`). This is the scheduled T4 migration; `main.rs`
  was not touched.

## Files changed

- `src/inventory.rs` — new `Item`/`break_drops`/`ItemStack` model, rewritten
  `Inventory` API, migrated + extended tests (35 tests).
- `src/save.rs` — `durability` field on `SavedStack` only (+ test literals
  updated with `durability: None` and one new serde-default test).
- This report: `.superpowers/sdd/2026-12-12-v0.5-crafting/task-1-report.md`.

No other files touched (no `lib.rs`, `Cargo.toml`, `main.rs`, `menu.rs`,
`block.rs`, `texture.rs`, `crafting.rs` edits).

## Self-review

Checked against the brief line by line:

- Signatures/value tables verbatim: canonical names, icon tiles
  13/14/15/19/20/21, durability 59/131, tool speeds 2/4, `break_drops`
  table, `ItemStack::new` forcing, clamp rules, 36-slot pad/truncate.
- `damage_selected_tool` returns `true` only on the breaking hit (59th for
  wood), per Step 1's "a última retorna true"; non-tool/empty ⇒ `false`,
  unchanged.
- Zero-count manual stacks: `take_selected`/`decrement_selected` clear the
  slot and return `None` (preserves the pre-existing invariant behavior);
  `from_saved` treats count 0 as empty for tools too, before forcing
  count 1.
- `from_saved` normalizes a stray durability on non-tools to `None`
  (`ItemStack::new` semantics); tool durability `Some(0)` clamps to 1.
- `add_item` never tops up a stack carrying `durability: Some` (tested with
  a manually filed Dirt stack with `durability: Some(5)`).

## Concerns

1. **2 pre-existing-to-T1 lib failures in `resourcepack`** (atlas now
   `(256, 32)` vs tests expecting `(256, 16)`) — caused by T2's atlas
   growth; fix belongs to T2/`resourcepack.rs` tests, outside T1's files.
   All T1-owned tests (inventory + save) pass.
2. **Bin does not compile until T4** — 13 errors in `main.rs` (listed
   above), expected per brief; `cargo test --lib` is the judge.
3. Brief Step 1 says "canonical roundtrip dos 7 itens" while the interface
   lists six non-block items; I tested the six plus `Item::Block` over all
   13 blocks (the `Block` wrapper is plausibly the seventh).
4. `rustfmt` component is not installed for this toolchain, so no fmt check
   was run; the code follows the existing file style manually.
5. Defensive edge not in the brief: `damage_selected_tool` on a manually
   filed tool stack with `durability: None` treats it as full (max−1 after
   the hit); `Some(0)` breaks immediately. Neither affects any
   brief-specified path.
