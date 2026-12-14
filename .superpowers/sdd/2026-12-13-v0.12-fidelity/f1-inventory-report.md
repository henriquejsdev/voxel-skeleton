# F1 inventory report (v0.12 fidelity)

**Status: DONE_WITH_CONCERNS** — every fix that lives in this package's file
scope is done and tested; the remaining operator complaints (RMB half-pickup,
hotbar keys with a held stack, hotbar LMB pickup) are implemented in
`main.rs`, which this package is explicitly forbidden to touch (see
Concerns with the exact required change).

Env: `$env:PATH` with `.cargo\bin` + `mingw64\bin`;
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`. Workdir `voxel-skeleton/`.
No git, no subagents. No screenshot: this subagent has no display, so the
visual claims are backed by the pure-geometry tests below, not by a shot.

## What was broken and why

1. **Steve doll area (textured path).** `paint_paper_doll` built the skin mesh
   in a 39x60 box at texture (30,12) centred on x=49.5, while the model area is
   the 8..75 rect. The head-top parallelogram reached y≈3 (above the rect top
   8) and the head's right-side slant reached x≈85 (outside the rect right
   75), painting over the panel and the recipe-book button. Vanilla anchors the
   player at GUI x=51, feet on y=75, with scale 30 × the living renderer's
   0.9375, i.e. 28.125 × 56.25 texture px for the 16 × 32 model units.
2. **Recipe-book button.** It had `Sense::hover` (never clickable), sat at
   (77,15) instead of the vanilla (152,62), always drew the procedural book,
   and the recipe-book texture key was never in `needed_texture_keys` so the
   pack asset could never reach the menu.
3. **No hover highlight** on any slot (vanilla paints `0x80FFFFFF` over the
   16x16 item area).
4. **Empty slots showed a permanent "Empty"/"Vazio" tooltip** on hover, which
   vanilla does not do.
5. **Slot interactions.** The cursor-stack semantics live in `main.rs`
   (`cursor_left_click`/`cursor_right_click`, `handle_inventory_slot_click`,
   `handle_craft_result_click`): LMB pick/place and the craft result are
   already implemented; RMB takes 1 instead of half, hotbar LMB selects
   instead of picking up, and hotbar keys are ignored while a stack is held.

## Changes (file:line)

`src/menu.rs`:
- `292` `ContainerSprites::recipe_book` field; `325` loads the first present
  candidate of `RECIPE_BOOK_TEXTURE_KEYS`.
- `641` `skin_doll_mesh_rect(model)` — vanilla anchor geometry for the
  textured doll (pure, tested).
- `3485` `show_inventory_ui` reworked: horizontal layout with the recipe panel,
  book button at the vanilla (152,62) 20x18 rect, click toggles the panel,
  vanilla hover highlight on the 2x2/3x3 cells, result, all 36 slots and the
  armor/offhand frames.
- `3740` `show_recipe_book_panel` — recipe list with availability tint,
  selection outline and ingredient tooltip.
- `3881`-`4005` recipe-book constants, the 7-entry display mirror of
  `crafting.rs`, ingredient/availability helpers and
  `container_panel_scale_reserving` (scale reserves the side panel's width
  while it is open).
- `4543`/`4572` `paint_paper_doll` draws the textured mesh at
  `skin_doll_mesh_rect(model)`; the painted fallback (shadow + painter doll) is
  untouched and byte-identical when no skin is present.
- `4661` `recipe_book_button` (pack texture top-left 20x18 region, else the
  procedural book unchanged at `4706`), hover lighten, pressed overlay when
  open, click returned to the caller.
- `4817` `slot_highlight_rect`/`paint_slot_hover`; `paint_stack_hover` no
  longer tooltips empty cells.

`src/resourcepack.rs`:
- `134` `RECIPE_BOOK_TEXTURE_KEYS`: `gui/container/recipe_book.png` (the path
  named by the brief) then `gui/sprites/recipe_book/button.png` (what the 26.4
  pack actually ships; verified in minecraft-assets-26.4.zip: no
  `gui/container/recipe_book.png`, `gui/recipe_book.png` is the 147x166
  panel).
- `191` `needed_texture_keys()` extends with the candidates.
- `1035` loader test for folder + zip packs.

## Tests

New (6): `slot_highlight_rect_covers_the_item_area`,
`container_panel_scale_reserving_shrinks_for_recipe_book`,
`skin_doll_mesh_rect_matches_vanilla_anchor_and_fits_model` (asserts every
mesh vertex inside the model rect),
`recipe_book_entries_mirror_crafting` (every mirrored pattern matches
through the real `match_recipe`), `recipe_availability_counts_inventory_and_grid`,
and the resourcepack `folder_and_zip_pack_recipe_book_texture_is_kept`.

Final full `cargo test` (shared workspace, includes parallel agents' work):
**lib 305 passed, bin 91 passed, doc 0, 0 failed.** One intermediate run hit a
sibling mid-write failure in `texture::tests::tmp_real_pack_probe` ("sun from
pack"); wait-and-rerun is green. My package contributes exactly 6 tests
(menu 16 -> 21, resourcepack +1).

## Concerns

1. **RMB half-pickup is in main.rs, not menu.rs.** `cursor_right_click`
   (`main.rs:1488-1541`) takes 1 with an empty cursor; vanilla takes
   ceil(n/2) (5 -> 3 held / 2 left, 4 -> 2). Required change there: take
   `picked.count = (stack.count + 1) / 2` and leave `stack.count - picked.count`.
   The brief's "cursor_left_click/right_click already exist" helpers are in
   main.rs, which this package may not touch, so I could not extend them.
2. **Hotbar keys with a held stack** do nothing: `menu.rs:3701` guards on
   `state.cursor.is_none()` and `main.rs:3315-3318` ignores `InventoryHotkey`
   with a cursor. Placing the held stack into hotbar slot N needs the main.rs
   handler.
3. **LMB on a hotbar slot with an empty cursor selects instead of picking the
   stack** (`main.rs:3334-3339`) — vanilla picks the stack up.
4. **Recipe rows only select/highlight** (documented in `show_recipe_book_panel`):
   filling the crafting grid requires mutating `craft_grid`, which
   `MenuUiState` exposes read-only and no `MenuAction` carries; main.rs owns it.
5. Recipe-book asset path: the brief's `gui/container/recipe_book.png` does not
   exist in the operator's pack, so the second candidate (the real 20x18 button
   sprite) is what draws. Both candidates are loaded; order is documented in
   `resourcepack.rs`.
6. The textured doll (vanilla anchor, 56.25 px tall) and the painted fallback
   (60 px tall at the historic rect) differ slightly by design: the brief
   required the painted fallback to stay byte-identical.
