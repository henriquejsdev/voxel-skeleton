# P5 — HUD & F1 (v0.12.1)

Status: **done** for items 1–3; item 4 documented (deferred, as allowed).
Files changed: `src/menu.rs`, `src/resourcepack.rs` only. `src/main.rs` was
read but not edited (sibling agent owns it).

## Items

| # | Item | Status | Where |
|---|---|---|---|
| 1 | F1 hides the HUD, F3 debug stays | **menu side done**, main wiring handed off | `menu.rs:1427`, `1586-1593`, `2270-2276` |
| 2 | Hearts/food vanilla geometry | **done** | `menu.rs:2320-2368`, helpers `5893-5920` |
| 3 | XP bar sprites requested from the loader | **done** | `resourcepack.rs:105-121`, test `1003` |
| 4 | Heart hurt-blink | **deferred** (documented below) | - |

### 1. F1

- `GameMenu.hud_hidden: bool` (default `false`, set in `GameMenu::new`), plus
  `pub fn set_hud_hidden(&mut self, hidden: bool)` / `pub fn hud_hidden(&self) -> bool`.
- `paint_hud` early-returns when hidden **after** painting the F3 overlay
  (`menu.rs:2270-2276`): the debug screen stays visible (vanilla), the
  autosave toast (non-vanilla HUD chrome) hides with the body.
- `MenuUiState` was **not** changed, so the sibling's literal construction in
  `main.rs:5366` keeps compiling.
- Exact one-line main.rs call, next to `set_offhand` (`main.rs:5410`):
  `menu.set_hud_hidden(self.hud_hidden);`
  (plus the F1 key handler in main toggling `self.hud_hidden`).
- No unit test: the flag is state + early return, not pure geometry; `GameMenu`
  cannot be constructed in tests (winit/wgpu).

### 2. Hearts/food geometry

Every number is derived from the 182-px hotbar frame via
`hud_icon_metrics(anchor) = (9 * w/182, 8 * w/182)`:

- icon 9x9 (was fixed 18 px), stride 8 (was fixed 20).
- hearts: `heart_icon_center` = `anchor.left() + icon/2 + i*stride` (left edge).
- food: `food_icon_center` = `anchor.right() - icon/2 - i*stride`, index 0 =
  rightmost, `half_level(food, i)` with i counted from the right → fills
  right-to-left (was left-to-right from a hand-tuned start x).
- vertical: XP bar directly on top of the hotbar (unchanged), icon row
  `hud_row_center_y = xp.top() - scale - icon/2` (one frame px gap; was a
  fixed 16 px offset). Hearts span 81 of 182 units from the left edge, food
  the mirrored 81 from the right edge, as vanilla.

**Pin correction:** the brief said "20px-per-icon stride". Ten icons at a
20-unit pitch span 200 units > the 182-unit hotbar, so that cannot be the
vanilla row. The audit's explicit sketch (`f6-menu-audit-report.md` HUD1:
`icon = frame_w*9/182`, `step = frame_w*8/182`) is vanilla's 9x9 sprite on an
8-px pitch and was used instead. No tuning by eye.

### 3. XP bar sprites

`HUD_TEXTURE_KEYS` grew 9 → 11 with `gui/sprites/hud/experience_bar_background.png`
and `..._progress.png`. `menu.rs::paint_xp_bar` already consumed the pair and
falls back to the procedural bar when absent; the loader was the only gap.
Verified entries in the pack zip (see below) - exact names match, no rename.

### 4. Hurt blink (deferred)

Not cheap today, documented instead of half-wired:

- `MenuUiState` (`menu.rs:1009-1037`) carries no damage timestamp, and it is
  built literally in `main.rs:5366` - adding a required field breaks the
  sibling's build. The only `hurt_timer` in main belongs to mobs
  (`main.rs:1051`), not the player; `survival.rs` has `damage()` but no
  timestamp.
- Exact wiring when main.rs is free: track the player's last damage time in
  `App` (set when `survival.damage` lands), pass `hurt_blink: bool`
  (0.3 s window = vanilla `hurtTime` 10 ticks) through `MenuUiState` or a
  `set_hurt_blink` setter next to `set_hud_hidden`, add the three blinking
  heart keys to `HUD_TEXTURE_KEYS` (`heart/container_blinking.png`,
  `full_blinking.png`, `half_blinking.png` - all present in the pack), and
  select them in the hearts loop while the flag is set.

## Pack entries verified

Zip: `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\resourcepacks-shared\minecraft-assets-26.4.zip`
(note: the brief said `..\..\resourcepacks-shared`; the real path is one level
up, `..\resourcepacks-shared`). Listed with System.IO.Compression:

- `assets/minecraft/textures/gui/sprites/hud/experience_bar_background.png` ✔
- `assets/minecraft/textures/gui/sprites/hud/experience_bar_progress.png` ✔
- `.../hud/heart/container_blinking.png`, `full_blinking.png`,
  `half_blinking.png` ✔ (for item 4)

## Changes (file:line)

- `src/menu.rs:1427` `hud_hidden` field; `:1490` init; `:1586` setter;
  `:1591` getter; `:2270-2276` F1 early return; `:2320-2368` hearts/food
  loops; `:5893-5920` `hud_icon_metrics` / `heart_icon_center` /
  `food_icon_center` / `hud_row_center_y`.
- `src/resourcepack.rs:105-121` `HUD_TEXTURE_KEYS` (11 entries);
  `:1003` new test.

## Tests

- `menu::tests::hearts_and_food_use_vanilla_9px_icons_and_8px_stride_from_the_frame`
  (replaces `xp_bar_stacks_above_hotbar_and_rows_above_it_in_both_modes`,
  both anchor modes: icon/stride proportions, edge alignment, food stride
  direction, bar stacking, no overlap).
- `resourcepack::tests::hud_texture_keys_request_the_xp_bar_pair`.
- Full `cargo test` (build env as given, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`):
  **lib 312 passed, bin 131 passed, 0 failed, exit 0.** Net +1 lib test from
  this slice (1 added, 1 replaced). No main.rs failures at run time.

## Concerns

- F1/4 depend on main.rs wiring owned by the sibling agent; the menu side is
  ready and documented above.
- Heart/food sprites are drawn at the derived 9x9 size; the pack sprites are
  natively 9x9, so no resampling artifacts beyond normal scaling.
- The XP progress fill assumes a full-width progress sprite (UV-clipped);
  unchanged from v0.12, see f7 report.
