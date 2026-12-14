# F1b main-inventory report (v0.12 fidelity)

**Status: DONE** — every inventory input deviation reachable from `main.rs`
is fixed and tested; the rest need protocol changes in files this package
may not touch (listed under Remains).

Env: `$env:PATH` with `.cargo\bin` + `mingw64\bin`;
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`. Workdir `voxel-skeleton/`.
No git, no subagents. Only `src/main.rs` touched.

## Deviations found and fixed

1. **RMB pick was 1, not half** (`cursor_right_click`). Now vanilla
   `AbstractContainerMenu` PICKUP button-1: empty cursor picks
   `CEIL(n/2)` (4 -> 2 held, 5 -> 3 held / 2 left, single unit moves whole
   with its durability).
2. **RMB place topped up to 64**. Now places exactly 1 per click into an
   empty or same-item non-tool target below 64; a full same-item target
   and a different item stay no-ops. Tools never merge.
3. **LMB always swapped**. Now vanilla: a held stack merges into a
   same-item stackable target up to 64; different item / tool /
   durability-carrying stack swaps.
4. **Hotbar keys 1-9 ignored while a cursor stack is held** (`menu.rs`
   suppresses the action when `cursor` is occupied). `main.rs` now
   intercepts the digit key while the inventory screen is open with a
   held stack and swaps the cursor with that hotbar slot.
5. **Hotbar key over an empty hovered slot swapped instead of
   selecting**. Empty cursor now selects the hotbar slot when the
   hovered slot is empty (vanilla), swaps when it has an item.
6. **Hotbar LMB with a held stack "selects"** did **not** reproduce:
   the select branch already required `cursor_stack.is_none()`, so a
   held stack went through the cursor swap. Behavior kept and pinned
   with a pure test.
7. **Q on a held cursor stack did nothing**. Now tosses one unit into
   the world ahead of the player (a single unit or a tool leaves whole
   with its durability).
8. **F5 follow-up:** added `renderer.set_time_of_day(self.time_of_day);`
   next to `set_sky_color` so the sun/moon orbit follows the clock.

## Changes (file:line)

`src/main.rs` only:
- `1540` `cursor_left_click` — vanilla merge-or-swap.
- `1579` `cursor_right_click` — vanilla half-pick and place-one.
- `1635` `inventory_slot_click` — new pure slot-click decision
  (hotbar-select only with an empty cursor; everything else edits the
  cursor/target pair).
- `1657` `swap_cursor_with_hotbar`, `1669` `digit_hotkey` — new helpers.
- `1687` `drop_cursor_item` — new Q-on-cursor toss.
- `2775` `drop_cursor_hotbar_item` — App wrapper.
- `3509` `MenuAction::InventoryHotkey` arm — held cursor swaps with the
  hotbar; empty cursor selects when the hovered slot is empty.
- `3534` `handle_inventory_slot_click` now delegates to
  `inventory_slot_click` (hotbar LMB with a held stack places/swaps).
- `3897`-`3904` `handle_screen_key` — Digit1-9 / Q while the inventory is
  open with a held stack.
- `4521` `renderer.set_time_of_day(self.time_of_day);`.

## Tests

Re-pinned (with justification comment in the test): the old
`cursor_clicks_pick_swap_place_one_and_top_up` encoded the wrong vanilla
behavior (RMB = 1, RMB top-up to 64, LMB always swap), replaced by
`cursor_clicks_match_vanilla_pickup_semantics` (`6114`).

New (3): `inventory_slot_click_selects_hotbar_only_with_empty_cursor`
(`6199`), `hotbar_key_with_held_cursor_swaps_with_hotbar_slot` (`6239`),
`q_on_cursor_drops_one_unit_and_a_tool_whole` (`6266`).

Final full `cargo test` (shared workspace, includes parallel agents'
work): **lib 304 passed, bin 94 passed, doc 0 passed, 0 failed**
(`cargo exit: 0`). Bin went 91 -> 94 (one re-pinned + three new).
One intermediate run hit a sibling mid-write failure in `menu.rs`
(`show_select_world_screen` / `show_create_world_screen` undefined);
wait-and-rerun is green.

## Remains (need files outside this package's scope)

- **Double-click** gather-matching-items-to-cursor: `menu.rs` reports
  single clicks only; needs a double-click signal or a new `MenuAction`.
- **Shift-click** quick-move: `SlotButton` carries no modifier.
- **Click outside the panel with a held stack** (vanilla throws it into
  the world): `menu.rs` emits no action for outside clicks.
- **Closing with a full inventory**: leftover cursor/grid stacks stay
  parked and reappear on the next open (documented "never vanishes")
  instead of being spilled into the world like vanilla.
- **Craft-result click** routes the result into the inventory instead of
  onto the cursor (vanilla takes it to the cursor); needs a menu/main
  protocol change.
- **Ctrl+Q** (drop the whole carried stack): no modifier state is
  tracked while a screen is open, so Q drops one unit.
- **Recipe-book row click** cannot fill the crafting grid (`menu.rs`
  exposes the grid read-only).

Note on the held-cursor hotbar key: it is implemented as the brief
specified (cursor <-> hotbar slot N). Vanilla's `ClickType.SWAP` applies
to the hovered slot, which `main.rs` cannot see while `menu.rs`
suppresses the action; wiring the hovered slot would be a `menu.rs`
change.
