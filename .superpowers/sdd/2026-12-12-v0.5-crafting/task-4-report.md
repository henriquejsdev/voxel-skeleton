# Task 4 Report — Integração no loop e na UI (v0.5)

## Summary per brief step

- **Step 1 — Migration of bin call sites to the new Item model (done).**
  `inventory_from_saved` now converts via `Item::from_canonical_name`
  (`minecraft:*`), carries `count` + `durability` through
  `Inventory::from_saved`, and **filters `Item::Block(Block::Air)` to an
  empty slot** (no ghost stack from a hand-edited `minecraft:air` save);
  unknown names log and stay empty. `current_meta` writes each stack's
  canonical item name + durability via `to_saved`. `hud_tiles` returns
  `stack.item.icon_tile()` for slots 0..9. New-world starter kit is
  `add_item(Item::Block(Block::Planks), 16)` (Survival only, slot 0).
  Removed the now-obsolete `block_from_canonical` helper and its test;
  `menu.rs::block_name` gained the missing `Block::CraftingTable` arm and
  a new `item_name` covering all six non-block items; inventory cells use
  `icon_tile()` + `item_name` hover text.
- **Step 2 — Tool-aware breaking, consuming placement, eating (done).**
  Survival break time = `effective_break_seconds(block, held)`:
  `ceil(hardness × divisor / speed)` ticks / 20, divisor 30 if the held
  item is the correct tool **or** the block needs no specific tool
  (all but Stone/Cobblestone), else 100; speed = `tool_speed_for`
  (1 for non-tools/empty). On completion (survival): `break_drops(block,
  held)` each via `add_item` (leftover logged), `damage_selected_tool()`
  once, +0.005 mining exhaustion, and Leaves roll a deterministic 0.5%
  apple (`roll_leaves_apple` over `rng_state: u64` seeded by
  time^pid via `random_seed()`, xorshift64*). Creative stays instant,
  no drops/durability/exhaustion. Placement survival: peek selected
  stack; only `Item::Block(b)` with b ∉ {Air, Water} places, consumed
  via `decrement_selected` after all guards (refund via `add_item` if
  `set_block` fails); a selected tool/food places nothing. Creative:
  selected placeable block stack without consuming, empty slot →
  `HOTBAR[selected]` palette; tool/food selected → nothing.
  Eating: held RMB + `Item::Apple` selected + survival + food < 20
  accumulates 1.6 s (`update_eating`), suppressing placing and breaking;
  release, slot change (digits/wheel), or any screen reset cancels.
  Completion calls pure `try_eat` (consumes 1 apple via
  `decrement_selected`, `food = min(20, food+4)`,
  `saturation = min(food, saturation+2.4)`; refuses without consuming
  when full or no apple selected).
- **Step 3 — Crafting table, cursor stack, 2×2/3×3 grids (done).**
  RMB press aiming at `Block::CraftingTable` opens the inventory in
  table mode (`App::crafting_open`, `MenuUiState::crafting_table`)
  instead of placing. App holds `cursor_stack: Option<ItemStack>` and
  `craft_grid: [Option<ItemStack>; 9]`. New typed menu actions:
  `InventorySlotClick { slot, button }`, `CraftSlotClick { cell, button }`,
  `CraftResultClick` (kept `InventoryHotkey`, cursor-empty only in both
  menu emission and main handling). Semantics in pure helpers
  `cursor_left_click` / `cursor_right_click`: left = pickup whole / swap;
  hotbar left with empty cursor = select slot (v0.2 preserved); right =
  pickup 1 / place 1 / top up same non-tool item to 64 (tools never
  merge). Result cell shows `match_recipe` of the active grid slice
  (2×2 = cells 0..4, 3×3 = 0..9); left-click → fit pre-check, then
  `crafting::consume_recipe` + `add_item` of the result (tools land in
  an empty slot at full durability; a leftover goes to the cursor when
  it can hold it; if neither fits, nothing is consumed). The cursor
  stack is drawn at the pointer (icon + count, foreground layer).
  On close (Esc/E via `close_inventory`, death, world switch/load,
  backdrop swap, ExitToTitle/Quit/CloseRequested before save), cursor
  and grid leftovers return via `return_stack_to_inventory` (stackables
  merge, worn tools keep exact durability); anything still homeless
  **stays in the cursor/grid cell — never vanishes** — and the
  crafting-table flag clears.

## Files changed

- `src/main.rs` — helpers (`effective_break_seconds`, `next_rng`,
  `roll_leaves_apple`, `try_eat`, `cursor_left_click`,
  `cursor_right_click`, `return_stack_to_inventory`), save/load/HUD
  migration, App state (`rmb_held`, `eat_progress`, `cursor_stack`,
  `craft_grid`, `crafting_open`, `rng_state`), breaking/placing/eating
  loops, mouse routing (table open, eating precedence), menu-action
  handling, `MenuUiState` construction, bin tests.
- `src/menu.rs` — `SlotButton`, new `MenuAction` variants (removed
  `InventorySwap`/`SelectSlot`), `MenuUiState` fields
  (`crafting_table`, `craft_grid`, `cursor`), cursor painter, rewritten
  inventory screen (crafting grid + result slot + cursor clicks +
  1–9 hotkey gating), `item_name`/`block_name` update.

No lib modules or `Cargo.toml` touched.

## Test / build evidence

Build env as briefed (`PATH` + `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`).

- `cargo test --bin voxel-skeleton`: **20 passed, 0 failed**, including
  new pure tests: `try_eat_*` (3, incl. full-hunger and non-apple
  no-consume), `roll_leaves_apple_is_deterministic_and_advances_state`,
  `effective_break_seconds_tool_divisors_and_speeds`,
  `inventory_from_saved_filters_air_and_keeps_tool_durability`,
  `cursor_clicks_pick_swap_place_one_and_top_up`,
  `return_stack_to_inventory_keeps_leftover_when_full`,
  updated `hud_tiles_derive_from_inventory_slots_via_icon_tile`.
- `cargo build`: **exit 0**, only the 2 pre-existing warnings
  (`NewWorld`/`SaveWorld` variants never constructed;
  `fov`/`render_distance`/`sensitivity` fields never read) — no new
  warnings from this change.
- `cargo test` (full): **lib 188 passed, 2 failed** —
  `resourcepack::tests::compose_uses_pack_texture_and_keeps_procedural_elsewhere`
  and `resourcepack::tests::compose_handles_32x32_square_and_animated_strip`
  assert atlas `(256, 16)` / `256*16*4` bytes, but T2 changed the
  generated atlas to 256×32 (`left: (256, 32)`). These stale assertions
  live in `src/resourcepack.rs`, outside the "touch only main.rs +
  menu.rs" scope, and cannot be caused by this change (the lib test
  binary does not include bin code). One-line follow-up for whoever owns
  resourcepack tests: expect `(256, 32)` and `256*32*4`. All other lib
  tests (inventory/save/block/texture/crafting/survival/player/render/
  world/raycast/mesher) pass.

## Smoke honesty

Booted the built exe with a temp `VOXEL_WORLDS_DIR`
(`%TEMP%\voxel-smoke-t4-<pid>`, since removed) and no `VOXEL_WORLD`
(title/ephemeral path): after 8 s the process was alive with window
title `Voxel Skeleton`; `CloseMainWindow()` exited cleanly within the
10 s wait (no force-kill needed); **0 files** were persisted anywhere
in the temp root; real `saves/` untouched (0 files before and after);
0 leftover `voxel-skeleton` processes afterwards. A screenshot attempt
failed to load `System.Windows.Forms` in PowerShell, so there is no
visual capture — GUI interactions (right-click cursor ops, crafting
clicks, eating hold, table open) are covered by unit tests + compile,
not by automated clicking.

## Self-review

- Brief semantics re-checked against code: divisor/speed table, drop
  order (drops → damage → exhaustion → apple roll), creative
  instant/no-consume/no-drops, peek-then-decrement placement, table
  open instead of placing, cursor never vanishing, result consumes via
  `consume_recipe` on the active slice, eating precedence over
  placing/breaking while held.
- Edge cases handled beyond the literal brief: crafting result that
  cannot fit anywhere does not consume the grid; worn tools in the
  cursor/grid keep durability on return; right-click never merges
  tools; creative with a tool/food selected places nothing (palette
  only for empty slots, per brief wording).
- Grep-verified no old-model references remain in main.rs/menu.rs
  (`add_block`, `take_selected`, `stack.block`, `InventorySwap`,
  `SelectSlot`).

## Concerns

1. **2 stale lib tests** in `resourcepack.rs` (see evidence) — outside
   allowed files; full `cargo test` cannot be green until those
   expectations move to 256×32.
2. A cursor/grid leftover that cannot fit the inventory at process
   exit (Quit/CloseRequested) is attempted back into the inventory
   before saving, but if the inventory is completely full it remains
   only in memory; cross-world leftovers are carried in the cursor
   rather than destroyed. Both follow "never vanishes" over strict
   persistence; flagging in case the parent prefers drop/clear.
3. egui secondary-click on slot buttons relies on
   `Response::clicked_by(PointerButton::Secondary)`; compiled and
   reasoned, not GUI-click-verified.
4. `MenuAction::NewWorld`/`SaveWorld` dead variants and the unused
   `MenuUiState` fields remain as pre-existing warnings (kept to limit
   churn outside the brief).

## Fix round 1 (review findings)

- **IMPORTANT #1 — world-switch ordering (fixed).** `return_cursor_and_grid()`
  now runs before `save_all()` at all three switch sites, so leftovers
  land in the outgoing inventory *and* are included in its persisted
  save before `start_loading` swaps inventories (previously the save
  happened first and `start_loading`'s return attempt went into the
  about-to-be-discarded inventory). Sites:
  `src/main.rs:1314` (`create_new_world`, after dir creation succeeds,
  before `save_all()` at :1315), `src/main.rs:1355`
  (Continue-from-title most-recent-other path, before `save_all()`),
  `src/main.rs:1382` (LoadWorld-other path, before `save_all()`).
  Homeless leftovers still carry in the cursor/grid per the
  never-vanishes rule; `start_loading`'s own return attempt
  (`src/main.rs:1153`) remains as an idempotent guard.
- **MINOR #1 — Respawn route (fixed); `respawn_if_dead` (no change, by
  existing routing).** `MenuAction::Respawn` now calls
  `return_cursor_and_grid()` first (`src/main.rs:1456`). `respawn_if_dead`
  (`src/main.rs:1258-1263`) contains no return/reset of its own, but its
  only dead-state entry is the render-frame death handler
  (`src/main.rs:2160-2168`), which already calls
  `return_cursor_and_grid()` at :2170 before opening the Dead screen;
  the kept inventory is unchanged between death and the
  Continue (:1370) / LoadWorld-current (:1377) `respawn_if_dead()` calls,
  so the return was already attempted against identical inventory state
  — a retry there would be a duplicate no-op, hence left unchanged.

### Fix-round test evidence

Command (workdir = voxel-skeleton, env as briefed):
`cargo test` → lib: `188 passed; 2 failed` (same 2 pre-existing stale
`resourcepack` atlas-dimension asserts, out of scope, untouched);
supplementary `cargo test --bin voxel-skeleton` → `20 passed; 0 failed`.
Only `src/main.rs` changed in this round; `menu.rs` untouched.
