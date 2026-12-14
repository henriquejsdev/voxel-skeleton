# P1 inventory report (v0.12.1 visual parity)

**Status: DONE_WITH_CONCERNS** - every reported inventory defect reachable from
`src/menu.rs` is fixed and covered by tests; the offhand *stack* and the hotbar
LMB pickup need `main.rs` wiring, documented under "Deferred" below.

Env: `$env:PATH` with `.cargo\bin` + `mingw64\bin`;
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`. Workdir `voxel-skeleton/`.
Only `src/menu.rs` was edited. Verified against the shared pack
(`resourcepacks-shared/minecraft-assets-26.4.zip`) for the container texture
path and against a real Java 1.21.10 transcription for the layout.

## Root cause per reported bug

1. **Steve doll bugged / "follows the mouse pointer".** Three real defects:
   - the black preview box was painted at texture x=8..75 (it covered the armor
     column); vanilla draws it at x=26..75;
   - the painted fallback doll used a hand-tuned 39x60 rect at (30,12), centred
     on x=49.5, with crude proportions;
   - the textured doll painted 3/4 side slants and a head-top parallelogram, so
     the figure read as a skewed, broken doll instead of Java's front-facing one.
     No code path ever read the pointer for the doll (it is derived only from the
     panel rect); the moving thing the operator saw was the armor-frame hover
     highlight, which overlapped the preview because the preview started at x=8.
     Both paths now draw the front-facing doll at the vanilla anchor, and
     `container_doll_is_fixed_centered_and_pointer_independent` runs the real
     screen with two very different pointer positions and asserts every doll
     vertex is identical.

2. **Item icons overlap their slot bounds.** Off-by-one between the item origin
   and the 18x18 frame: slots were treated as the 18px frame starting at the item
   origin (x, y), then the icon was drawn inset by 1px - i.e. the 16px icon sat at
   x+1..x+17 while the vanilla/pack frame's item area is x..x+16. Every icon was
   shifted one texture px right/down and painted over the frame's light edge. The
   layout now stores the 16x16 item area (vanilla `InventoryMenu` coordinates) and
   derives frame = item expanded by 1; the HUD hotbar got the same treatment (the
   182x22 sprite is 9 slots of 20x20 at (1,1) with the item at +2,+2, not
   `width/9` with a 2px vertical inset).

3. **Hover highlight painted on top of the item.** `paint_slot_hover` was called
   *after* the icon. Java's `AbstractContainerScreen.renderSlot` paints the
   highlight first, then the item, then its decorations. The per-slot order is now
   frame -> highlight -> item -> count/durability, with the highlight exactly the
   16x16 item area at ~0.4 white (operator's 1.21.10 capture; the older constant
   was 0x80FFFFFF).

4. **LMB select/drag impossible.** Slots acted on `Response::clicked_by(Primary)`,
   which egui only fires on *release* (and not at all once the pointer moved far
   enough to become a drag) - while Java acts on *press* and the stack then follows
   the cursor. A press-and-drag therefore produced no pickup. Clicks are now
   detected on press, from raw pointer geometry against the slot rect
   (`pressed_slot_button`), for both buttons - so the already-working RMB half-pick
   goes through the same path and keeps its main.rs semantics. The geometry check
   also means a hover tooltip can never swallow the press.

5. **Offhand not functional.** It was a `Sense::hover` paint-only cell. It is now
   a real cell: paints the offhand stack (icon/count/durability) with the hover
   under it, and a press emits `MenuAction::InventorySlotClick { slot: 36 }`
   (`OFFHAND_SLOT_INDEX`). The stack itself has to live in main, which owns the
   cursor - see Deferred.

Also fixed while comparing with the Java reference: the instruction/summary line
under the panel is gone (Java has none), the "Crafting" label and the arrow are
drawn over the slots, the XP level number sits right of the bar's centre (1.21),
the carried stack is sized by the GUI scale and centred on the pointer like Java,
and the durability bar uses Java's 13x2 at (2,13) proportions.

## Changes (file:line, src/menu.rs)

- `678` `player_doll_rect(panel, scale)`: vanilla anchor (centre x=51, feet y=75,
  28.125x56.25 texture px) - replaces the model-rect-derived `skin_doll_mesh_rect`.
- `694` `skin_overlay_front_rect_px` + `skin_overlay_front_uv`: second skin layer
  (hat/jacket/sleeves/pants) sampled over the base fronts.
- `740` `build_skin_doll_mesh_for`: front faces only (6 parts) + the 6 overlay
  fronts; painter order legs, torso, arms, head.
- `803` `doll_hand_rect`: held-item rect at the doll's right hand.
- `1410` `GameMenu::offhand` field; `4132` `set_offhand` / `offhand` accessors.
- `1973` `draw_cursor_stack`: 16x16 GUI item at panel scale centred on the pointer.
- `2189` `paint_xp_bar`: level number left-aligned just right of the bar centre.
- `4097` `show_inventory_ui`: thin wrapper building `InventoryResources` /
  `InventoryUiState` from `GameMenu`.
- `4169` `InventoryUiState` (recipe book, selection, offhand).
- `4173` `slot_screen_rects`: texture px -> screen `(frame, item)`.
- `4183` `show_inventory_panel`: the whole screen as a free function (headless
  testable); slots in one loop, vanilla paint order, press routing, hotkey swap.
- `4342` `show_recipe_book_panel`: free function (no `GameMenu` needed).
- `4656` `OFFHAND_SLOT_INDEX = INV_SLOTS` (36).
- `4687` `inventory_slots(crafting_table)`: every panel cell at the vanilla
  coordinates (armor 8/8,26,44,62; offhand 77,62; 2x2 98,15; result 154,28;
  backpack 8,84; hotbar 8,142; table 3x3 30,17 + result 124,35).
- `4741` `inventory_slot_action`: slot kind -> `MenuAction`.
- `4758`/`4769` `pointer_over` / `pressed_slot_button`: geometry-only press.
- `5222` `paint_slot_stack`: icon + count/durability inside the 16x16 area.
- `5264` `paint_player_preview` (black box 26..75 x 8..75, doll, held item);
  `5299` `paint_paper_doll` rewritten as the classic 16x32 Steve.
- `5475` `paint_durability_bar`: Java geometry.
- `5513` `paint_slot_hover`: takes the item area, ~0.4 white.
- `5778` `hotbar_slot_rects`: HUD hotbar slot/item mapping.
- Tests: `container_state` / `ContainerHarness` (headless egui, real
  `egui::Window`), plus the new unit tests listed below.

## Java comparison (1.21.10 reference)

| element | Java | before | now |
|---|---|---|---|
| panel | 176x166, bevel | 176x166 | 176x166 (pack texture kept, same geometry) |
| preview box | x 26..75, y 8..75 | x 8..75 | x 26..75 |
| doll | front view + skin overlays, centre x=51, feet y=75, static, held item at the right hand | 3/4 slants; painted 39x60 at x=49.5 | front view + overlays, centre x=51, feet y=75, held item, pinned pointer-independent |
| armour | x=8, y=8/26/44/62 | same | same (paint-only, hover) |
| offhand | (77,62), functional | paint-only | clickable, emits slot index 36; stack wiring in main |
| crafting 2x2 | (98,15) + "Crafting" label | (98,15) | (98,15) + label |
| arrow | between grid and result | none | (135,37)-(152,38) |
| result | (154,28) | (154,28) | (154,28) |
| backpack | 9x3 at (8,84) | same | same |
| hotbar | 9 at (8,142) | same | same |
| hover | 16x16 under item, light | over item, 50% | under item, 40% |
| item icon | 16x16 at item origin | 16x16 at origin+1 | 16x16 at item origin |
| click | on press | on release | on press (both buttons) |
| count | bottom-right, shadow | bottom-right | bottom-right (font 0.5 slot) |
| durability | 13x2 at (2,13) | 12x3 at (2,10) | 13x2 at (2,13) |
| summary line | none | instruction label | removed |
| XP level | right of centre | centred | right of centre |
| HUD hotbar | 182x22 sprite, slots 20x20 at (1,1), item +2,+2 | width/9, 2px inset | exact sprite mapping |

## Deferred (need files outside this package)

1. **Offhand stack (main.rs, and optionally inventory.rs).** main owns the
   cursor, so the swap must happen there. Exact change:
   - `App`: add `offhand: Option<ItemStack>` (init `None`; keep it session-only,
     or persist it in `WorldMeta`/`SavedPlayer` for parity with the hotbar).
   - `handle_inventory_slot_click` (main.rs): before the `slot >= INV_SLOTS`
     early return, route `slot == voxel_skeleton::inventory::INV_SLOTS` to
     `cursor_left_click(&mut self.cursor_stack, &mut self.offhand)` /
     `cursor_right_click(...)` by `SlotButton`. menu.rs already emits exactly
     this action (`OFFHAND_SLOT_INDEX`) on press.
   - `MenuUiState`: add `offhand: Option<&ItemStack>` (menu.rs can then pass it
     to `GameMenu::set_offhand`, which already exists).
   This is also why the offhand cannot hold a stack from menu.rs alone: the menu
   can read the cursor but never write it, so a menu-owned offhand would either
   duplicate or lose items.
2. **Hotbar LMB with an empty cursor selects instead of picking up**
   (`inventory_slot_click`, main.rs). Java picks the stack up. menu.rs already
   emits `InventorySlotClick { slot, button: Left }` for it.
3. **Craft-result click** puts the result into the inventory instead of onto the
   cursor (Java: onto the cursor).
4. Shift-click quick-move, double-click gather, click-outside-to-drop, Ctrl+Q,
   closing with a full inventory (spilling) - unchanged, all listed by the v0.12
   f1b report.
5. The doll is a flat paper doll (front + overlay layer), not a 3D entity render;
   the painted fallback (no skin file) only shows hair, not the overlay colours.

## Tests

`cargo test` (full): lib **311 passed, 0 failed**; bin **121 passed, 2 failed** -
the two failures are `tests::hand_arm_projects_into_the_bottom_right_at_rest`
and `tests::hand_block_item_is_a_third_of_the_arm` in **main.rs** (hand
rendering, owned by a parallel agent; menu.rs does not touch them). All menu
tests pass: **40 passed, 0 failed** (29 -> 40, +11 new).

New tests (+11): `inventory_slot_layout_matches_java_reference` (exact vanilla
coordinates, no positive-area overlap, preview box clear of every slot, table
layout), `inventory_slot_action_routes_every_cell`,
`hotbar_slot_rects_map_the_vanilla_sprite`,
`container_press_routes_every_slot_kind` (LMB/RMB press on hotbar, backpack,
grid, offhand, armor through the real screen; outside press = None),
`container_left_press_still_routes_while_a_cursor_stack_is_held`,
`container_hover_is_under_the_item_and_covers_the_item_area` (shape order),
`container_block_icon_never_leaves_its_slot` (36 slots),
`container_doll_is_fixed_centered_and_pointer_independent`,
`container_hotkey_swaps_with_hotbar_when_cursor_is_empty`,
`container_craft_result_emits_only_when_a_recipe_matches`,
`container_offhand_stack_paints_inside_its_slot`.
Re-pinned to the new geometry: `container_tex_rect_scales_texture_px_to_panel`,
`slot_highlight_rect_covers_the_item_area`,
`skin_doll_mesh_is_the_front_faces_plus_overlays`,
`slim_doll_mesh_arms_are_three_units_wide`,
`player_doll_rect_matches_vanilla_anchor_and_fits_preview`.

## Concerns

- Live smoke verification was inconclusive: the harness can only focus the game
  window intermittently (the same click+E sequence opened the inventory in one
  run and not in later ones), so I could capture the pack-textured panel but not
  a deterministic click session. Interaction claims therefore rest on the
  headless egui harness above, which drives the real window/widget code.
- The vanilla 26.4 `inventory.png` already contains the preview box and slot
  frames; the procedural painter now draws the black box at the same place, so
  the geometry must stay in sync if the preview ever moves.
- Holding a mouse button over a slot does not repeat (Java repeats every tick
  while held).
- The hover alpha (0.4) follows the operator's 1.21.10 capture rather than the
  older 0x80FFFFFF constant.
- The recipe-book button is kept at the explicit (152, 62); the second reference
  describes it "level with the grid's bottom row", which would be ~13px higher.
- The 3D block icons are normalized to a square inside the 16x16 area, so tall
  models (plants, fences) shrink rather than overflow - unchanged behaviour.


## Fix round 2

All items below are in `src/menu.rs` only.

**IMPORTANT 1 - crafting-table arrow painted at the inventory's coordinates over the result slot: FIXED.**
- `craft_arrow_geometry(crafting_table)` (menu.rs:4359) now returns per-screen coordinates: inventory shaft (135, 37, 11, 3) with head (145,33)/(152,38.5)/(145,44) - between the 2x2 grid (ends x=132) and the result at 154,28; crafting table shaft (90, 41, 14, 3) with head (104,36)/(112,42.5)/(104,49) - between the 3x3 grid (ends x=82) and the result item area at 124..140 x 35..51.
- The procedural arrow is painted only when `bevel` is true, i.e. when the pack ships no container art for that screen (menu.rs:4335): `inventory.png` / `crafting_table.png` already contain their arrows, so the inventory arrow was doubled and the table arrow crossed its result slot.
- Pinned by `craft_arrow_geometry_stays_between_grid_and_result` (both coordinate sets start right of the grid and never overlap the result item area) and `container_arrow_is_procedural_only` (procedural panel paints the shaft at the exact scaled rect; with a container texture no arrow rect is emitted).

**IMPORTANT 2 - slim skins get wide overlay rects: FIXED.**
- `skin_overlay_front_rect_px(part, slim)` (menu.rs:695) and `skin_overlay_front_uv(part, skin_size, slim)` (menu.rs:711): slim right sleeve 44..47, left sleeve 52..55; wide unchanged (44..48, 52..56).
- `slim_doll_mesh_arms_are_three_units_wide` now checks the overlay quads too: right sleeve is quad 9 (vertex 36), left quad 10 (vertex 40) - 3px wide on slim, UV 44/64..47/64 and 52/64..55/64; wide stays 4px at 44..48.

**MINOR - durability bar only when damaged: FIXED (Java `ItemStack.isBarVisible` = damaged only, i.e. current < max).**
- `durability_bar_visible` (menu.rs:5517), `durability_frac` (5525), `durability_bar_rects` (5539); `paint_durability_bar` (5558) no-ops on pristine tools and non-tools.
- `durability_bar_only_shows_on_damaged_items_with_java_geometry`: pristine = no bar, half-damaged = bar, 1 left = bar, non-tool = no bar, track 13x2 at (2,13) of the item area, 1px fill at half, and the same proportions at 3x (39x6 track).

**MINOR - count text 1px outside at x+17: FIXED.**
- `item_count_pos` (menu.rs:5260) = `(item.right + 1 texture px, item.bottom)`, used by `paint_slot_stack` (5268). Java `renderItemDecorations` right-aligns the count at `x + 19 - 2 - textWidth` on the 18-slot origin, i.e. item x + 17, baseline at the item bottom.
- `item_count_sits_one_px_outside_the_item_area` pins (17, 16) at 1x and (51, 48) at 3x.

**MINOR - press/hover on the 16x16 item area instead of the 18x18 frame: FIXED.**
- `ui.interact` (menu.rs:4271), `pointer_over` (4280) and `pressed_slot_button` (4292) all use the item rect.
- `container_press_routes_every_slot_kind` additionally asserts that a point half a texture px outside the item area (still inside the frame) does not route.

**MINOR - legacy 64x32 skins sample overlay rows that do not exist: FIXED.**
- `skin_has_overlay_layer` (menu.rs:728), gating the overlay quads at menu.rs:797: 64x32 and 128x64 skins have no second layer, so their overlay quads are skipped instead of reading base pixels at v=36..64.
- `legacy_skin_has_no_overlay_quads`: 6 quads for 64x32, 12 for 64x64.

**MINOR - stale doc comments: FIXED.**
- `container_panel_scale` no longer mentions the removed instruction line (menu.rs:4645).
- `paint_xp_bar` drops the unverified "modern Java right-aligns it" claim (menu.rs:2202).
- `slot_highlight_rect` / `paint_slot_hover` state the ~40% alpha (menu.rs:5573/5580) and the slot-highlight test comment no longer cites `0x80FFFFFF` as current.

**MINOR - XP level position: REVERTED** to the previous centred-above layout (`paint_xp_bar`, menu.rs:2202) - the right-of-centre move was out of scope and unverified.

**MINOR - HUD hotbar mapping fix: KEPT and documented here.** `hotbar_slot_rects` (menu.rs:5843) maps the vanilla 182x22 hotbar sprite as nine 20x20 slots at (1,1) with the 16x16 item at +2,+2 (the old code used `width/9` and a 2px vertical inset, which made the icons drift out of their slots); `hotbar_slot_rects_map_the_vanilla_sprite` pins it.

**Documented main.rs follow-ups (unchanged):** the held-stack hotkey split and the offhand display push - see "Deferred" above. No new action variants were added (main.rs matches `MenuAction` exhaustively).

### Fix round 2 test output

- `cargo test --bin voxel-skeleton menu::` -> `test result: ok. 45 passed; 0 failed; 0 ignored; 0 measured; 83 filtered out` (40 -> 45, +5 new; all menu tests green).
- Full `cargo test` -> lib: `test result: ok. 311 passed; 0 failed`; bin: `running 128 tests` -> `127 passed; 1 failed`. The failure is `tests::hand_block_item_stays_small_in_the_lower_right` in **main.rs** (hand rendering, a parallel agent's file) - ignored per the brief; menu.rs does not touch it.

Report path: `.superpowers/sdd/2026-12-13-v0.12.1-visual-parity/p1-inventory-report.md`
