# Task 3 Report — Receitas e matcher de crafting (`src/crafting.rs`)

## Summary

Implemented the pure crafting matcher exactly per `task-3-brief.md`:
`match_recipe` / `consume_recipe` over a row-major `width`×`width` grid
(2 or 3), with shapeless log→4 planks tried first, then the six shaped
Java patterns (stick, crafting table, wooden/stone pickaxes, wooden/stone
axes) matched after trimming empty borders and also accepted mirrored
horizontally. Matching compares only `item` + `count >= 1` per cell
(count-0 stacks are empty; ingredient durability is ignored — no pattern
uses a tool ingredient). `consume_recipe` decrements exactly 1 from each
pattern-consumed cell (clearing at zero), leaves every other cell
untouched, returns tool results at full durability via
`ItemStack::new` (59 wooden / 131 stone, count 1), and mutates nothing
when there is no match.

## TDD evidence

- **RED (Step 1–2):** wrote `src/crafting.rs` with the 20 brief tests plus
  `None` stubs for both functions, added `pub mod crafting;` to
  `src/lib.rs`, ran `cargo test --lib crafting` → failed to compile
  (exit 101) because T1/T2 had not landed yet (old Block-only
  `inventory.rs`, no `Block::CraftingTable`); 283 errors across the
  in-flight parallel modules. Per brief, waited ~45 s and re-checked:
  T1's `Item`/`ItemStack`/`max_durability` and T2's `CraftingTable`
  (id 12) had landed with the exact pinned signatures (verified by
  reading `inventory.rs` lines 1–161 before implementing — no contract
  changes needed on my side).
- **GREEN (Step 3–4):** implemented the matcher, then
  `cargo test --lib crafting` → **20 crafting tests passed**
  (21 line items incl. 1 `block` test whose name contains "crafting";
  0 failed).
- **Full-lib interference check:** `cargo test --lib` → 188 passed,
  2 failed. Both failures are in `resourcepack::tests`
  (`compose_handles_32x32_square_and_animated_strip`,
  `compose_uses_pack_texture_and_keeps_procedural_elsewhere`) expecting
  the old 256×16 atlas after T2's 256×32 change — outside my permitted
  files (`resourcepack.rs` untouched); all crafting tests pass in that
  run too.

## Files changed

- **Created** `src/crafting.rs` — matcher + 20 `#[cfg(test)]` tests.
  Implementation: `cell_item` (occupied = count ≥ 1), bounding-box trim,
  shapeless check, `SHAPED` pattern table with `P`/`C`/`S`/`_` legend,
  normal + mirrored comparison, consumed-cell indices mapped back to the
  original grid (mirror flips the column offset) so `consume_recipe`
  touches pattern cells only. No I/O, no state.
- **Modified** `src/lib.rs` — one line, `pub mod crafting;` (re-read
  immediately before editing; inserted alphabetically after `block`).

No other files touched (`inventory.rs`, `save.rs`, `block.rs`,
`texture.rs`, `main.rs`, `menu.rs`, `Cargo.toml` untouched).

## Self-review vs Step-1 test list

| Brief item | Test(s) | Result |
|---|---|---|
| 2×2: 1 log → 4 planks | `shapeless_single_log_in_2x2_gives_4_planks` (log bottom-right) | ✅ |
| Stick vertical, columns 1 and 2 | `stick_vertical_in_either_column_of_2x2` (both columns) | ✅ |
| Crafting table 2×2 | `crafting_table_2x2_all_planks` | ✅ |
| Wooden pickaxe 3×3 doesn't fit 2×2 ⇒ `None` | `wooden_pickaxe_pattern_does_not_fit_2x2` (+ positive 3×3 test) | ✅ |
| Stone pickaxe 3×3 | `stone_pickaxe_3x3_full_durability` (durability 131) | ✅ |
| Wood/stone axes + mirrored axe accepted | `wooden_axe_3x3`, `stone_axe_3x3`, `mirrored_axe_is_accepted` (both axes mirrored) | ✅ |
| Negative: horizontal stick | `stick_horizontal_is_none` | ✅ |
| Negative: pickaxe with cobble instead of stick | `pickaxe_with_cobble_instead_of_stick_is_none` | ✅ |
| Negative: 2 logs shapeless | `shapeless_two_logs_is_none` | ✅ |
| Negative: empty grid | `empty_grids_are_none` (2×2 and 3×3) | ✅ |
| Negative: count-0 ingredient = empty (manual stack via public fields) | `count_zero_slot_is_treated_as_empty` | ✅ |
| `consume_recipe`: count-3 slot → 2, out-of-pattern slots intact | `consume_shapeless_decrements_log_by_one_only`, `consume_stick_decrements_only_pattern_cells` (count-0 ghost outside pattern untouched), `consume_wooden_pickaxe_full_durability_and_pattern_cells_only` (count-0 ghost on a `_` pattern cell untouched) | ✅ |
| Tool results count 1, full durability 59/131 | wooden pickaxe consume (59), stone pickaxe consume (131, all cells cleared), match-side durability asserts | ✅ |
| No match ⇒ `None` without mutating | `consume_no_match_mutates_nothing` | ✅ |
| Trim before comparing | `stick_offset_in_3x3_is_trimmed`, mirrored axes placed at column offset 1 | ✅ |
| Shapeless precedence | code order in `find` (shapeless checked before shaped loop) | ✅ |

## Concerns

1. **Full-lib suite has 2 pre-existing failures** in
   `resourcepack::tests` (old 256×16 expectations vs T2's 256×32 atlas).
   Not caused by or fixable within my file scope; flagged for T2/T4.
2. Grid slices longer than `width*width` are tolerated (only the first
   `width*width` cells are read); shorter slices return `None` instead
   of panicking. Widths other than 2/3 still work through the same trim
   logic (e.g. a 1×1 log shapeless-crafts) — harmless generalization.
3. Result durability relies on T1's pinned `ItemStack::new`
   (tool ⇒ count 1, `durability = max_durability()`), verified in
   `inventory.rs:142-156`; crafting tests assert 59/131 explicitly so a
   future T1 change would surface here.
