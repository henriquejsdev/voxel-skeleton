# v0.3/v0.4 fidelity fixes — biome tint, button 9-slice, sky dim (repackage)

Date: 2026-12-13. Scope touched only: `src/texture.rs`,
`src/resourcepack.rs` (needed-keys only), `src/menu.rs` (sprite drawing
only), `src/main.rs` (sky dim only), `versions/v0.3.0-menus/manifest.json`
+ snapshot exe copy. No git, no subagents.

## Fix 1 — Biome tint for pack-sourced tiles

- `src/texture.rs:13-14` — `GRASS_TINT = [0x91, 0xBD, 0x59]`,
  `FOLIAGE_TINT = [0x48, 0xB5, 0x18]` (plains); `:17` overlay key const;
  `:20-28` rounded helpers `tint_channel` (`(c*t+127)/255`) / `tint_px`
  (RGB only, alpha unchanged).
- `src/texture.rs:292` `compose_atlas`: `:299-310` prepares the
  grass-side overlay once (top-left square crop, nearest resize to 16x16);
  `:337-342` tints only inside the pack-replacement branch — tile 0 by
  `GRASS_TINT`, tile 7 by `FOLIAGE_TINT`, tile 1 only rows `y < 4` by
  `GRASS_TINT`; procedural tiles never enter this branch.
- `src/texture.rs:347-371` — overlay compositing, only for a pack-sourced
  tile 1: `tinted_overlay = overlay * GRASS_TINT/255` (rounded);
  `result = (side*(255-a) + (side*tinted_overlay/255 rounded)*a + 127)/255`
  per RGB channel, where `side` is the current (pasted/tinted) tile pixel
  and `a` is overlay alpha (alpha 0 ⇒ unchanged); side alpha kept.
- `src/resourcepack.rs:67-79` — `needed_texture_keys` doc updated and
  `keys.insert("block/grass_block_side_overlay.png")` added, so the loader
  does not filter the overlay out before decode.
- Tests `src/texture.rs:624` `compose_atlas_tints_pack_grass_top_and_leaves`
  (pack top (200,200,200,255) → (114,148,70,255); pack leaves
  (160,160,160) → (45,114,15); empty map == procedural atlas),
  `:649` `compose_atlas_tints_only_top_rows_of_pack_grass_side` (row 0
  tinted like grass, row 8 unchanged (200,200,200)), `:663`
  `compose_atlas_composites_grass_side_overlay` (overlay top half
  (128,128,128,255) → top row (33,55,12,255), darker than tint-only
  (114,148,70); bottom half alpha 0 → rows 8/15 unchanged (200,200,200)).

## Fix 2 — Button sprite 9-slice

- `src/menu.rs:72-79` — `GuiButtons` gains `pub size: Vec2`;
  `src/menu.rs:93` captures it from the normal image
  (`normal_img.width()/height()`) in `gui_buttons_from_pack` before
  conversion (hover/disabled assumed same size); field threaded into the
  struct construction (`:99-116` region).
- `src/menu.rs:124-174` — new `paint_button_sprite_9slice`: source corner
  margin 4px clamped to ≤25% of source dims per axis (`:142-143`);
  destination corner = margin × (`dest_h/src_h`) clamped to ≤45% of
  dest w/h (`:144-146`); draws the 3×3 quads via `painter.image` with
  matching UV sub-rects (`:147-173`). Falls back to the previous
  full-rect stretch when the source size is unknown/tiny
  (non-finite or < 9px on either axis) or the dest rect is degenerate
  (`:132-141`). Procedural branch unchanged.
- `src/menu.rs:540` — sprite branch of `mc_button_sized` now calls the
  9-slice painter with `sprites.size` instead of the full-rect stretch.

## Fix 3 — Sky dimming with pause

- `src/main.rs:1818-1828` — the sky clear color RGB is scaled by the same
  `pause_dim` factor (0.55 for pause/inventory/dead, 1.0 otherwise)
  already applied to `effective_daylight` for terrain; alpha unchanged;
  then `renderer.set_sky_color(sky)`.

## Tests + release build

- `cargo test` (full, build env per brief): **lib 146 passed, bin 14
  passed, 0 failed** (doc-tests 0). Includes the 3 new texture tests
  above; existing procedural-compose tests still pass.
- `cargo build --release`: finished OK (2 unrelated dead-code warnings
  in the bin: `MenuUiState` fields / `MenuAction` variants). Exit 0.

## Repackage

- Recopied `C:\Users\atale\voxel-target\release\voxel-skeleton.exe` →
  `versions/v0.3.0-menus/voxel-skeleton.exe`. A stale snapshot process
  (pid 3344, started 08:51, locking the exe) was killed first, as required
  to replace the file.
- New snapshot: **SHA-256 `59ABE1EB16F3564575903FC5F563289E22428B566C43BC54C3CEF7C2223DCFA9`,
  27987668 bytes** (previous `28F42FF4…132D` / 27979980). Verified by
  re-hashing the copied exe after the copy.
- `versions/v0.3.0-menus/manifest.json:8-9` sha256/bytes and `:38-40`
  tests (`lib 146 / bin 14 / total 160`) updated; nothing else changed.

## Smokes (temp `VOXEL_WORLDS_DIR`, all processes killed, cleanup done)

Harness: temporary PowerShell in `%TEMP%\opencode\voxel-biomefix-smoke\`
(removed afterwards) using `PrintWindow(PW_RENDERFULLCONTENT)`, window
moved to 0,0/topmost, synthetic Esc via `keybd_event`. It logged non-fatal
`Refresh()` errors (function-return pollution in the harness), but all
captures succeeded from the real window handles and were inspected.
Both launches used the **snapshot exe** with cwd =
`versions/v0.3.0-menus/profiles/default` (user's
`resourcepacks/minecraft-assets-26.4.zip`, 434193817 bytes) and
`VOXEL_WORLDS_DIR` in temp; stderr logs were empty.

- (a) **Title — executed, inspected:** classic title over the ephemeral
  backdrop. Grass ground is vivid **green-tinted** (no longer gray),
  tree canopies are green foliage with the pack's dark speckle, log/dirt
  natural. Buttons render as gray pack sprites (9-slice path). **No HUD
  leak:** no hearts/hunger/hotbar/crosshair behind the title; splash,
  logo, PT/Opções…/Sair do jogo buttons and both footers visible.
- (b) **Esc → pause — executed, inspected:** second launch with
  `VOXEL_WORLD=smoke-biome` in the temp worlds dir. In-game capture shows
  HUD (hearts, hunger, hotbar with planks, crosshair), a grass-side block
  whose top strip is green over dirt, and light-blue sky; sky pixel
  (100,100) = RGB(148,175,209). After synthetic Esc, the pause capture
  shows the "Menu do Jogo" panel, HUD gone, terrain dimmed, and the sky
  visibly darkened to blue-gray; same pixel = RGB(86,103,124)
  (time-of-day advanced slightly between captures and the pause screen's
  own dim panel also applies — the clear-color scaling itself is in code
  at `src/main.rs:1822-1828`).

Cleanup: 0 `voxel-skeleton` processes after the smokes, temp smoke dir
removed (`Test-Path` = False). Real profile saves untouched:
`profiles/default/saves/novo-mundo/meta.json` mtime 08:59:24 predates the
smoke captures (09:00:15), and `profiles/default/options.json` mtime
08:42:06; the temp world `smoke-biome` existed only under the temp
`VOXEL_WORLDS_DIR`.

## Concerns

- Overlay mix uses the already-tinted side pixel as `side_rgb` (literal
  reading of the brief's THEN-composite sequence); rows under an opaque
  overlay therefore get the double multiply. If the intent was the
  original untinted side pixel, top-row values would differ (but remain
  darker than tint-only). The pinned tests document the implemented
  reading.
- 9-slice corner margin is per-axis (4px clamped to 25% of each source
  dim); hover/disabled sprites are assumed to share the normal sprite's
  size, per the brief.
