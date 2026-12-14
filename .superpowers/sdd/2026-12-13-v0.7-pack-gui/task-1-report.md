# Task 1 Report — HUD por sprites + título centrado + página Resource Packs (`src/menu.rs`)

## Summary

Implemented the full T1 brief in `src/menu.rs` only:

- **HudSprites / HudHotbarSprites + `hud_sprites_from_pack`** — groups are
  all-or-none (crosshair alone; hotbar pair; heart trio `[container, full, half]`;
  food trio `[empty, half, full]`), presence pre-checked via `contains_key`
  before any upload, each sprite uploaded via `to_rgba8()` → `ColorImage` →
  `load_texture(..., TextureOptions::NEAREST)` under its own key. Keys:
  `gui/sprites/hud/crosshair.png`, `.../hud/hotbar.png`,
  `.../hud/hotbar_selection.png`, `.../hud/heart/{container,full,half}.png`,
  `.../hud/food_{empty,half,full}.png`. `HudSprites` derives `Default`
  (all groups `None`).
- **`GameMenu` API** — `new(..., hud_sprites: HudSprites)` (new last param,
  stored field), `set_hud_sprites`, `hud_sprites() -> &HudSprites`, and
  `set_gui_buttons(Option<GuiButtons>)` (no equivalent setter existed before).
- **`paint_hud`** (converted the old free `draw_hud` into a `GameMenu` method;
  no references to `draw_hud` remain):
  - Hotbar sprite: target width derived from the 3D row (`9 × 0.1` clip →
    45% of `screen_rect().width()`, centered, bottom-anchored), height
    proportional `182×22`; 9 atlas icons (`atlas_uv(icon_tile)` of
    `MenuUiState.inventory` slots) inset `2px × (slot/20 logical)`; selection
    sprite stretched over the selected slot rect, drawn after the icons.
  - Crosshair: sprite centered at `15 × frame_scale` (`frame_scale =
    frame_w/182`) when present; otherwise two thin procedural rects mirroring
    the 3D geometry (±0.02 length, ±0.0025 thickness) — emitted when the
    hotbar sprite is present, i.e. exactly when main suppresses the 3D HUD
    (verified against T2's gating in `main.rs:2354-2363`, read-only).
  - Hearts/food: per-icon container/empty base + full/half overlay using the
    unchanged `half_level` math; procedural `draw_heart`/`draw_hunger` kept
    as per-group fallback. Row Y adapts to the sprite hotbar top when present.
  - Autosave toast unchanged.
- **Title** — bottom row centered as a group with
  `s = (screen_w / 854.0).clamp(0.8, 1.6)`: language square `20s × 20s`
  (`PT`/`EN`), Options… and Quit Game at `98s` wide, accessibility square
  (`20s × 20s`, short text `"A11y"` + tooltip). Splash anchored to
  `logo_rect` (right − 105, bottom + 5), not a screen offset. Footer left:
  `"Voxel Skeleton 0.7.0-pack-gui"` (shadow + main passes).
- **Resource Packs page** — new `OptionsPage::ResourcePacks` subpage opened by
  a full-width "Resource Packs…" button on the Options main page. Opening
  copies `MenuUiState.packs` (`Vec<PackInfo>`, main-filled) into an internal
  draft. Each row: enabled checkbox (name as its label) + ↑/↓ buttons that
  swap the item in the draft + optional description label underneath; list in
  a 280px scroll area. Footer: **Open Folder** →
  `MenuAction::OpenResourcePacksFolder`; **Cancel** discards the draft and
  returns to the opening page; **Done** →
  `MenuAction::ResourcePacksChanged { disabled, order }` (`disabled` =
  unchecked names in displayed order, `order` = all draft names top-to-bottom)
  and syncs `opt.disabled_packs`/`opt.pack_order` so a later options Done
  preserves them.
- **`GameOptions`** gained `disabled_packs: Vec<String>` and
  `pack_order: Vec<String>` (`#[serde(default)]`, empty in `Default`).
- All pre-existing `MenuAction` variants and other screens' `mc_button`
  behavior untouched; the only action additions are the two pinned above.

## Files changed

- `src/menu.rs` — only file modified by this task.
- No `main.rs` adjustment was needed: the first build raced the parallel T2
  agent mid-write (see below); after its wiring landed, the meanwhile-pinned
  signatures matched as-is. Verified read-only that `main.rs` now imports and
  calls `hud_sprites_from_pack`, `set_hud_sprites`, `set_gui_buttons`,
  `hud_sprites()`, fills `MenuUiState.packs`, and handles both new actions.

## Build / test evidence

Environment (per brief, workdir = crate root):
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`;
`$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

1. First build (PowerShell form of the above + `cargo build`) — failed on:
   two real T1 errors (`painter.image` `ShapeIdx` vs `()` match arms in the
   hearts/food overlays — fixed by block-wrapping the arms) plus sibling
   mid-write errors in `main.rs`/`render.rs`/`texture.rs` from T2 (extra
   `draw` bool, `load_startup_atlas_and_packs` rename, missing `packs` field
   and `HudSprites` arg). Waited 30s per instructions and reran.
2. `cargo build` — **green** (`Finished dev profile`), only the two
   pre-existing binary-crate warnings (`NewWorld`/`SaveWorld` never
   constructed; `MenuUiState.fov/render_distance/sensitivity` never read).
3. `cargo test` — **green**: 211 lib tests + 20 bin tests + 0 doc-tests, all passing.
4. Final clean verification (after the scroll-area and crosshair-gating
   refinements), run via cmd to keep the exit code clean:
   `cmd /c 'set "PATH=..." && set "CARGO_TARGET_DIR=C:\Users\atale\voxel-target" && cargo build && cargo test 2>&1 | findstr /C:"test result" && echo VERIFY_EXIT=0'`
   → build finished, `211 passed` / `20 passed` / `0 passed` (doc), no failures.

No new unit tests were added (brief explicitly requires none).

## Self-review (against brief Steps 1–5)

- Step 1 ✔ structs, loader, new `new` signature, both setters + getter.
- Step 2 ✔ sprite hotbar/crosshair/hearts/food with per-group procedural
  fallback; `half_level` filling order preserved for both bars.
- Step 3 ✔ scaled, group-centered bottom row; splash anchored to logo rect;
  new footer version string.
- Step 4 ✔ packs subpage with draft, ↑/↓ reorder, Open Folder, Cancel/Done;
  entry button on Options main.
- Step 5 ✔ all other screens still use `mc_button`/`mc_button_sized`
  unchanged; existing action contracts preserved.

## Concerns

- **Selection sprite sizing:** `HudHotbarSprites` carries no source size
  (pinned struct), so the selection texture is stretched to the slot rect.
  A pack whose selection sprite includes padding beyond the slot frame would
  sit slightly inside the slot edges; acceptable under the pinned contract.
- **Accessibility label:** used short text `"A11y"` instead of a glyph
  (egui default-font glyph coverage for ♿ is not guaranteed; the brief allows
  short text when the glyph may not render). At the clamped minimum scale
  (`s = 0.8`, 16px-high button) the 11px-minimum font text can overflow the
  square slightly on very narrow windows — cosmetic only, tooltip present.
- **Extra HUD detail:** sprite-hotbar icons also paint stack counts (>1) and
  tool durability bars (reusing the inventory helpers), slightly beyond the
  brief's icons-only wording; the previous 3D hotbar showed neither.
- **Hearts/food X anchors** keep the pre-existing 5%-margin positions; only
  their Y adapts to the sprite hotbar. Unchanged vanilla-like anchoring over
  the hotbar ends was not in the brief.
- **Not exercised at runtime:** no GUI playtest/screenshot was run (headless);
  verification is compile + the existing test suite. Visual spacing of the
  new title row and sprite HUD should get one interactive pass.
