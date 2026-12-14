# Task 1 (v0.9) — HUD ancorada + inventário/bancada com GUI do pack — report

## Summary

Implemented exactly the task-1 brief in `src/menu.rs` (plus the allowed
compile-only `main.rs` adjustment):

- **`ContainerSprites`** (`#[derive(Default)]`, both fields `None` by
  default) and **`container_sprites_from_pack(ctx, textures)`** — each
  texture independent (`gui/container/inventory.png`,
  `gui/container/crafting_table.png`), NEAREST upload via
  `to_rgba8()`/`ColorImage`, `None` when absent/empty.
- **`GameMenu::new(..., container_sprites)`** (new last parameter),
  **`set_container_sprites`** (+ a `container_sprites()` getter, mirroring
  `hud_sprites()`), stored field. `main.rs` passes
  `ContainerSprites::default()` for now (real wiring is T2).
- **`paint_hud` anchored**: hearts/food rows now sit immediately above the
  hotbar rect in **both** modes, hearts left-aligned to the rect's left
  edge, food right-aligned to its right edge. Sprite mode reuses the drawn
  frame; procedural mode uses the matching 3D hotbar rect (45% width
  centered, top edge at bottom 9% — clip y −1..−0.82 in `render.rs`).
  `half_level` math, 18px icons, 20px step, container-layer sprite
  painting, and crosshair logic untouched. Anchor extracted as pure
  `hud_anchor_rect(screen, sprite_frame)`.
- **Inventory / crafting-table screens** rewritten as a centered container
  panel (the screen's egui window is now frameless for Inventory; the
  panel defines its size):
  - Panel: pack texture scaled to the drawn panel (native 176×166 at up
    to ~3×, clamped to the screen with reserve for the instruction line;
    `container_panel_scale`), cropped to the logical 176×166 top-left of
    a vanilla 256×256 sheet (full image for trimmed panels). Without a
    texture: light-gray `#C6C6C6` panel with gray border, **identical
    geometry**.
  - Slot rects are texture-px → screen via `tex_rect`/`tex_slot_rect`
    (18px slots): armor x=8, y=8/32/56/80 (`INVENTORY_ARMOR_Y`); model
    black rect x8..75/y8..75 + painter paper-doll (skin head/hair/eyes,
    shirt torso+sleeves, pants legs/shoes, ground shadow, doll standing
    right of the armor column); crafting 2×2 x=98 y=15 stride 18, result
    x=154 y=28; offhand x=77 y=62; backpack x=8+18c, y=84+18r; hotbar
    y=142. Crafting table: grid 3×3 x=30 y=17 stride 18, result x=124
    y=35, backpack/hotbar identical.
  - Procedural slots are beveled (dark top/left, light bottom/right);
    armor/offhand are empty frames with no interaction (bevel in
    procedural mode, thin outline over the texture's ghost frame in
    texture mode). Disabled recipe-book button beside the grid (green
    book rect + darker spine + pale page edge/title line, hover-only
    sense, tooltip "Livro de receitas (em breve)" / "Recipe book
    (coming soon)"): inventory at (77,15), crafting table at (8,17).
  - All existing interactions preserved verbatim (see Self-review): the
    old `slot_response` grid helper was replaced by `paint_container_slot`
    (same icon inset/count/durability behaviour); no new `MenuAction`.
- Unit tests added for the pure geometry: `hud_anchor_rect` (both modes),
  `container_panel_scale` (3× cap + screen fit), `tex_slot_rect` scaling
  (armor/backpack/hotbar/table-result/model coordinates).

## Build / test evidence

Env per brief (`PATH` + `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`),
workdir `voxel-skeleton`:

- `cargo build` — **exit 0**, `Finished dev profile`.
  4 warnings: 2 new expected dead-code (`container_sprites_from_pack`,
  `set_container_sprites`/`container_sprites` unused until T2 wires
  `main.rs`) + 2 pre-existing (`MenuAction::NewWorld/SaveWorld` never
  constructed, `MenuUiState` fov/render_distance/sensitivity never read).
- `cargo test` (final run) — **exit 0**: lib **236 passed**, bin
  **25 passed** (incl. the 4 `menu::tests`: pre-existing
  `title_bottom_row_rect_is_centered_on_screen` + new
  `hud_anchor_rect_matches_both_hotbar_modes`,
  `container_panel_scale_clamps_to_three_and_fits_screen`,
  `container_tex_rect_scales_texture_px_to_panel`), doc-tests 0.
- Intermediate runs (disclosed): first full `cargo test` showed 1 lib
  failure in `resourcepack::tests::folder_pack_with_only_water_png…`
  while a sibling v0.8 agent was mid-write on `resourcepack.rs`
  (mtime 12:38 during this session; cargo file-lock contention
  observed). Wait-and-rerun: that single test then passed, and the
  final full suite above is green. My first version of the
  panel-scale test used non-proportional screen dims (both fits can't
  be exact); fixed to 352×366 (both ratios = 2) — test bug only, no
  production-code change resulted.
- `cargo fmt --check` could not run: rustfmt component not installed
  for `stable-x86_64-pc-windows-gnu`. Style was matched manually to the
  surrounding code; not fmt-verified.

## Files changed

- `src/menu.rs` — everything above (+ tests).
- `src/main.rs` — compile-only, 2 spots: `ContainerSprites` added to the
  `menu::` import; `ContainerSprites::default()` passed as the new last
  `GameMenu::new` argument. Nothing else.

Not touched: player/render/texture/resourcepack/save/inventory/world/
block/mesher/model/crafting (read-only `render.rs` HUD geometry check
only). No subagents dispatched.

## Self-review

- **Interactions preserved exactly**: action precedence unchanged
  (craft cells → result → backpack/hotbar, first non-`None` wins);
  left = whole-stack / right = 1-or-top-up semantics stay main-side via
  the same `MenuAction`s; result click primary-only, "Sem receita"
  tooltip when no recipe; hover tooltips via the unchanged
  `paint_stack_hover` (name × count, tool durability, "Vazio");
  1–9 hotkey swap only while hovered + empty cursor + no action yet;
  cursor-stack drawing in `show()` untouched; tools get the durability
  bar and no count, non-tools always show count (as the old
  `slot_response` did); selected hotbar slot now a white outline stroke
  instead of egui's selected-button look.
- **HUD**: only `row_y`/`left_x`/`right_x` changed (anchor rect edges);
  icon size/step, half-level split, sprite layering (container under
  full/half; empty under food), creative hiding, autosave toast, and
  crosshair fallback all untouched.
- **Geometry**: panel scale derived from `ctx.screen_rect()`; slot
  rects are pure functions of (panel, scale) and unit-tested at scale 2.
  Texture crop: `size_vec2()` ≥176×166 → UV 176/src × 166/src (vanilla
  256 sheet), smaller → full UV, zero-size → procedural fallback.

## Concerns

1. **Armor slot 4 overlaps the backpack** under the brief's verbatim
   coordinates: armor y=80 (18 tall → 80..98) vs backpack row 1 y=84 at
   x=8. Kept exactly as specified; painted first, so the backpack slot
   covers most of armor frame 4. Real vanilla inventory art uses an
   18-stride for armor (y=8/26/44/62) — T2/fidelity review may want to
   reconcile; I did not deviate from the brief.
2. **Texture crop assumes vanilla-resolution sheets** (256×256 with the
   panel top-left, or a trimmed ≥176×166 panel). A doubled-resolution
   sheet (panel 352×332 inside 512×512) would be under-cropped.
3. **No visual playtest** (headless build/test only): panel centering,
   paper-doll proportions, texture alignment, and the frameless window
   look are unverified on screen. Recommend a T2 visual pass with a
   real pack (both container textures) and the no-pack fallback.
4. **Book button on the crafting table too** (at x=8,y=17): the brief
   names it under the inventory paragraph and says the table is "idem"
   for grid/result/backpack/hotbar; adding it to both seemed the safer
   reading — flagging the interpretation.
5. **Instruction line shortened** to one line under the panel
   (12pt, capped at panel width so it wraps on narrow screens) — the
   previous two-line help text no longer fits the Java-style panel.
6. **HUD rows on very narrow screens**: 10 icons × 20px step = 198pt
   wider than a 45%-width anchor below ~440pt screen width (rows can
   overlap each other). Pre-existing icon metrics, kept per brief.
7. **Sibling concurrency**: v0.8 agents were editing core modules (and
   holding the cargo lock) during this task; `main.rs` is theirs next.
   If their integration overwrites `main.rs`, the
   `ContainerSprites::default()` pass-through must be re-checked —
   T2's real wiring replaces it anyway. Final green build/test above
   was against the tree as of the last run.

## Fix round 1 — armor slot Y coordinates (review Important)

Review finding accepted: the brief's armor Ys (8/32/56/80, 24px stride)
misalign vs the vanilla inventory.png ghost frames and slot 4 overlapped
backpack row 1. Resolved Concern 1 above. Changes, `src/menu.rs` only:

- `src/menu.rs:2825` — `INVENTORY_ARMOR_Y` changed from
  `[8.0, 32.0, 56.0, 80.0]` to `[8.0, 26.0, 44.0, 62.0]` (vanilla 18px
  stride); doc comment updated at `src/menu.rs:2824`.
- `src/menu.rs:2622` — comment in `show_inventory_ui` updated to
  `armor slots (x=8, y=8/26/44/62)`.
- `src/menu.rs:3584-3594` — geometry test
  `container_tex_rect_scales_texture_px_to_panel`: comment updated
  (armor slot 4 at texture (8, 62), aligned with offhand y=62); armor-4
  min assertion now `Pos2::new(100.0 + 8.0 * 2.0, 50.0 + 62.0 * 2.0)`
  i.e. panel.min + (8·2, 62·2) at scale 2 (was (116, 210)); added
  no-overlap regression assertion `armor.max.y < backpack.min.y`
  (texture px: 62+18=80 < 84).
- Offhand sanity-checked unchanged: `src/menu.rs:2630`
  `tex_slot_rect(panel, scale, 77.0, 62.0)` — slot 4 now aligns with it.

Nothing else touched (interactions, HUD, panels unchanged).

Test output (menu tests live in the bin target, so `--bin` was used;
first attempt failed to compile due to a sibling v0.8 agent mid-write
on `main.rs` — `ContainerSprites`/`build_chunk_mesh` scope errors in
`main.rs` only, none in `menu.rs` — wait-and-rerun passed):

```
$ cargo test --bin voxel-skeleton menu::
running 4 tests
test menu::tests::container_panel_scale_clamps_to_three_and_fits_screen ... ok
test menu::tests::container_tex_rect_scales_texture_px_to_panel ... ok
test menu::tests::hud_anchor_rect_matches_both_hotbar_modes ... ok
test menu::tests::title_bottom_row_rect_is_centered_on_screen ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 21 filtered out

$ cargo build
warning: `voxel_skeleton` (bin "voxel-skeleton") generated 3 warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 38.33s
BUILD_EXIT=0
```
