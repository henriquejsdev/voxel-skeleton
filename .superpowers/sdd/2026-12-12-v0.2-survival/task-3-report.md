# Task 3 Report — Modelo de inventário (`src/inventory.rs`)

## Summary

Implemented the pure inventory module exactly per `task-3-brief.md`: 36 slots
(9 hotbar + 27 backpack), stack topping before empty slots, leftover return,
selected-slot consumption, guarded selection/swap, and save roundtrip helpers.
Also added the single line `pub mod inventory;` to `src/lib.rs` (re-read
immediately before editing). No other modules or `Cargo.toml` touched. No git.

## Files changed

- `src/inventory.rs` (new, 313 lines incl. 15 tests)
- `src/lib.rs` (1 line by this task: `pub mod inventory;` between `block` and
  `mesher`; `save`/`survival` lines visible now are parallel siblings' edits)

## TDD evidence

Exact build env used in every run:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`;
`$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton`.

1. **RED attempt** — wrote tests + `unimplemented!()` stub, then:
   `cargo test --lib inventory` → FAIL, but compilation was blocked by a parallel
   sibling mid-write, not by inventory: 32 errors in `src/block.rs`
   (`hardness`/`break_ticks_hand`/`break_seconds_hand`/`is_survival_breakable`
   tests landed before their impl).
2. **Implement** — replaced stub with the real two-pass `add_block` etc.
3. **GREEN attempt 1** — `cargo test --lib inventory` → FAIL again on sibling
   mid-write: 66 errors in `src/save.rs`/`src/world.rs` (`WorldMeta`,
   `dirty_chunks`, `ensure_world_dir`, … not yet implemented). No inventory errors.
4. **Wait-and-rerun** — after `Start-Sleep -Seconds 60`, reran
   `cargo test --lib inventory` → `15 passed; 0 failed` (PowerShell pipe made the
   shell report exit 1 despite the ok result; stderr lock-wait noise).
5. **GREEN clean rerun** — exact command `cargo test --lib inventory` →
   `test result: ok. 15 passed; 0 failed; 0 ignored; 100 filtered out`, no warnings.

Honest note: a clean assertion-level RED for the stub was obscured by the
parallel siblings' mid-write compile failures; the RED run was attempted
(stub in place) before implementing, per instructions to wait-and-rerun.

## Self-review vs interface list

| Brief item | Status |
|---|---|
| `MAX_STACK: u8 = 64`, `HOTBAR_SLOTS: usize = 9`, `INV_SLOTS: usize = 36` | ✓ verbatim |
| `ItemStack { block: Block, count: u8 }`, invariant count ≥ 1 documented | ✓ pub fields; derives `Clone, Copy, Debug, PartialEq, Eq` (additive) |
| `Inventory { slots: [Option<ItemStack>; 36], selected: usize }` | ✓ pub fields; `new()` empty/selected 0; `Default = new()` |
| `add_block(&mut self, Block, u32) -> u32` leftover; fill existing stacks to 64 first, then empty slots; `count=0` ⇒ 0, no change | ✓ true two-pass (tested with empty slot before a partial stack) |
| `count_of(&self, Block) -> u32` | ✓ sums all stacks |
| `selected_stack(&self) -> Option<ItemStack>` copy | ✓ `get().copied().flatten()` — no panic even if `selected` is force-set out of range |
| `take_selected(&mut self) -> Option<Block>` decrements selected; zero ⇒ `None`; empty ⇒ `None` | ✓ only the selected slot is consumed (tested vs same block in hotbar + backpack) |
| `set_selected(idx)` ignores `idx >= 9` | ✓ tested 8 (accepts), 9 and 999 (keep) |
| `swap_slots(a, b)` any index ≥ 36 ⇒ ignore | ✓ tested grid↔hotbar swap, 36/999 both sides |
| `to_saved(&self) -> Vec<Option<(Block, u8)>>` 36 items | ✓ |
| `from_saved(&[Option<(Block, u8)>]) -> Inventory` pad `None`, truncate 36, count 0 ⇒ empty | ✓ all three tested; `selected = 0` |

Test coverage (15): constants; new/Default; add 70 Dirt ⇒ [64, 6]; add 0;
partial 10 + 60 ⇒ [64, 6]; full 36×64 + 1 ⇒ leftover 1, unchanged; existing-stack
priority over earlier empty slot; `count_of`; `take_selected` decrement/empty/block;
empty-slot `None`; selected-only consumption; `set_selected` guard; `swap_slots`
swap + out-of-bounds; roundtrip; pad/truncate/zero-count.

## Concerns / decisions

- `from_saved` does **not** clamp counts > 64 down to 64 — brief only specifies
  pad/truncate/count-0 handling, so values are preserved verbatim.
- `take_selected` also treats a (invariant-violating) present stack with
  `count == 0` as 1→empty instead of underflowing; identical behavior for all
  valid stacks.
- No special-casing of `Block::Air` in `add_block` — brief specifies none.
- `rustfmt` component is not installed for this toolchain, so formatting was
  kept manually rustfmt-style; last `cargo test` run showed no warnings.

## Fix section — review findings (appended 2026-12-12)

Supersedes the second and third concern bullets above. Edited only
`src/inventory.rs`:

1. **IMPORTANT — `from_saved` count clamp:** loaded stacks now use
   `count.min(MAX_STACK)` (was verbatim `count`), so counts 65–255 load as 64
   and `to_saved` no longer perpetuates over-max stacks. Regression test
   `from_saved_clamps_counts_above_max_stack`: `(Block::Dirt, 200)` loads as
   count 64 and roundtrips as 64.
2. **MINOR — `take_selected` zero-count minting:** match arms now distinguish
   `count: 2..=u8::MAX` (decrement, return block), `count: 1` (clear slot,
   return block), and `count: 0` (clear slot, return `None`). Previously the
   count-0 arm cleared the slot but returned `Some(block)`. Regression test
   `take_selected_on_zero_count_stack_returns_none_and_clears_slot` constructs
   a zero-count stack via public fields and asserts `None` + slot cleared.
   (First attempt kept a `count > 1` guard arm, which broke exhaustivity
   E0004; replaced with the explicit range pattern.)

Command (workdir `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; cargo test --lib inventory
```

Output (tail):

```
running 17 tests
test inventory::tests::from_saved_clamps_counts_above_max_stack ... ok
test inventory::tests::take_selected_on_zero_count_stack_returns_none_and_clears_slot ... ok
test inventory::tests::take_selected_decrements_and_empties_at_zero_returning_block ... ok
... (all other inventory tests ok)
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 104 filtered out; finished in 0.00s
```
