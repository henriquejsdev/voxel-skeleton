# P6 inventory input report (v0.12.1 visual parity, main.rs)

**Status: DONE** - all four items green. Items 1-3 were already implemented
(with tests) in the tree; item 4 (outside-click drop, close-with-stack) was
missing and is now wired. Only `src/main.rs` was edited.

Env: `$env:PATH` with `.cargo\bin` + `mingw64\bin`;
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`. Workdir `voxel-skeleton/`.

## Per item

1. **Hotbar LMB with a held cursor stack places/swaps instead of selecting.**
   DONE (verified, no change needed). `inventory_slot_click` (main.rs:2061)
   returns the select affordance only for `Left` on `slot < HOTBAR_SLOTS` with
   an empty cursor; every other press edits the cursor/target pair through the
   vanilla `cursor_left_click` / `cursor_right_click`. `handle_inventory_slot_click`
   routes `InventorySlotClick` through it. Test:
   `inventory_slot_click_selects_hotbar_only_with_empty_cursor` (main.rs:6840).

2. **Hotbar keys 1-9 with a held cursor stack swap with that hotbar slot.**
   DONE (verified, no change needed). `swap_cursor_with_hotbar` (main.rs:2111)
   runs from both paths: `MenuAction::InventoryHotkey` (menu emits it only with
   an empty cursor) and `handle_screen_key`, which owns the held-cursor case
   (main.rs:4396-4399). Test: `hotbar_key_with_held_cursor_swaps_with_hotbar_slot`.

3. **Q with a held cursor stack throws one unit (tool whole).**
   DONE (verified, no change needed). `drop_cursor_item` (main.rs:2141) is
   wired to Q while the inventory is open and a cursor stack is held
   (`drop_cursor_hotbar_item`, main.rs handle_screen_key). With no cursor the
   gameplay Q path (`drop_selected_hotbar_item`) is unchanged. Test:
   `q_on_cursor_drops_one_unit_and_a_tool_whole`.

4. **Outside-click drops the stack; closing with a stack returns or drops it.**
   DONE (new).
   - `throw_stack` (main.rs:892): shared spawn math (eye + look/2, forward +
     up impulse), now used by Q (hotbar and cursor) and every new drop path.
   - `outside_press_throws` (main.rs:2083) + `press_over_panel` (main.rs:2091):
     pure decision - a press with a carried stack that missed the container
     panel throws. "Panel" = any non-background egui layer (the `menu-window`
     area); the dim backdrop is the background layer.
   - `throw_cursor_stack` (main.rs:2097) / `App::drop_cursor_stack`
     (main.rs:3278) / `App::pointer_over_panel` (main.rs:3284).
   - Event wiring (main.rs:5759-5780): while `Screen::Inventory` is open, a
     press outside the panel throws the carried stack - left: whole stack,
     right: one unit (vanilla `AbstractContainerMenu` slot -999).
   - `return_cursor_or_throw` (main.rs:2199) called from `close_inventory`
     (main.rs:3191): vanilla `placeItemBackInInventory` - the carried stack
     merges back into the inventory, and the overflow is thrown into the world
     instead of staying on the hidden cursor. Grid leftovers keep their
     existing return-to-grid-cell behavior.
   - Tests: `outside_press_throws_only_with_a_cursor_outside_the_panel`
     (main.rs:6957), `outside_click_throws_the_whole_carried_stack`
     (main.rs:6973), `closing_returns_the_cursor_stack_or_throws_the_overflow`
     (main.rs:6999).

## Test summary

Full `cargo test` (this tree): lib **312 passed, 0 failed**; bin
**131 passed, 0 failed**; `cargo exit: 0`. The two hand-rendering failures
listed in the P1 report are not present in the current tree. The sibling
agent's `menu.rs` was mid-edit at run time (unused-method warnings only, no
errors).

## Deferred / notes

- Right-click outside also drops one unit (vanilla), beyond the required
  left-click whole-stack behavior.
- "Outside" is the layer under the press: a tooltip floating past the panel
  edge still counts as inside.
- Other container-exit paths (quit, exit-to-title, window close, death) still
  use `return_cursor_and_grid`, which keeps a homeless leftover on the cursor
  across screens; only the Esc/E inventory close was changed per the brief.
- Dropped item entities are runtime-only (never saved), so a thrown overflow
  is lost across a save/load - it is visible in the world for the session.
