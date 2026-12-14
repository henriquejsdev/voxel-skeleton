# v0.4 final fix-wave report (single wave, no second wave)

Date: 2026-12-13. Workdir: `voxel-skeleton/`. Build env: cargo/MinGW PATH prefix + `CARGO_TARGET_DIR=C:\Users\atale\voxel-target` (per task).

## Per-finding changes

### 1. water.png fallback starvation (Important) — FIXED
- `src/resourcepack.rs:67-83` — `needed_texture_keys()` doc comment now lists `block/water.png` as the tile-10 fallback used by `compose_atlas` when `block/water_still.png` is absent (lines 71-72); new `keys.insert("block/water.png");` at line 81, alongside the grass overlay insert and the GUI button sprites.
- `src/resourcepack.rs:90` — `load_pack_textures` doc updated to match ("tile textures, the `block/water.png` fallback, the grass overlay, and GUI button sprites").
- New LOADER-level regression test `folder_pack_with_only_water_png_loads_and_composes_into_tile_10` at `src/resourcepack.rs:675-703`: a folder pack containing ONLY `assets/minecraft/textures/block/water.png` (solid `[12,34,200,180]`) asserts `load_pack_textures` keeps exactly that one key (`map.len()==1`, key present, pixel equal) AND `compose_atlas` tile 10 equals that color on every pixel.
- Existing compose-only fallback test untouched: `compose_atlas_water_falls_back_to_water_png` (`src/texture.rs:603`).

### 2. Title footer version string — FIXED
- `src/menu.rs:1011-1012` — both footer literals (shadow + main painter.text calls) changed from `"Voxel Skeleton 0.4.0-menus"` to `"Voxel Skeleton 0.4.0-classic-ui"`. No constant composed the string; exactly 2 replacements, both in the title footer.

### 3. README fixes — FIXED
- (a) Test counts: `README.md:365` now reads `lib (147 testes) + binario (14 testes) = 161 no jogo` (real counts from the final `cargo test` run below; launcher part of the line preserved).
- (b) Wrapper instructions: `README.md:275-281` reworded — the `<pack>/assets/...` layout guidance is kept, but it no longer tells the operator to promote the inner folder out of a wrapper; it states the loader tolerates the wrapper automatically for both zip and extracted folder ("não é preciso promover a pasta interna: o loader tolera o embrulho automaticamente — funciona com ou sem ele").

## Test / build evidence (actual runs)
- `cargo test` (full game, EXIT 0):
  - lib: `147 passed; 0 failed` (was 146 before this wave; +1 = the new loader regression test, listed passing as `resourcepack::tests::folder_pack_with_only_water_png_loads_and_composes_into_tile_10 ... ok`).
  - bin (`src/main.rs`): `14 passed; 0 failed`.
  - doc-tests: 0. Total game tests: **161**.
- `cargo build --release` (EXIT 0, `Finished release profile in 34.15s`). Only the 2 pre-existing warnings (dead-code `MenuAction::NewWorld`/`SaveWorld` variants and unread `MenuUiState` fields in `src/menu.rs`), unchanged by this wave.

## Repackage
- Copied `C:\Users\atale\voxel-target\release\voxel-skeleton.exe` → `versions/v0.4.0-classic-ui/voxel-skeleton.exe` (source and destination SHA-256 verified identical after copy).
- New snapshot: **SHA-256 `E515F84D573E195EC2B857F3B9560F2641CB35A609AB89CB636D5E639C1366F6`, bytes `27987723`**.
- `versions/v0.4.0-classic-ui/manifest.json` surgically updated only where required: `binary.sha256` (line 8), `binary.bytes` (line 9), `tests.lib` 147 (line 42), `tests.total` 161 (line 44; `tests.bin` stays 14). All other fields preserved verbatim, including `previous_version: "0.3.0-menus"` (line 4) and the already-corrected tint/9-slice limitation wording. Manifest re-parsed as valid JSON after the edits and matches the on-disk exe hash/size.

## Bounded smoke — honesty
Setup: temp root `%TEMP%\voxel-v04-fix-smoke-76313158` with `cwd/` as working directory, `VOXEL_WORLDS_DIR` pointed at a temp `worlds/`, `VOXEL_WORLD`/`VOXEL_TEXTURE_DIR` cleared for the child. The only pack was the synthetic folder `cwd/resourcepacks/wateronly/` containing ONLY `assets/minecraft/textures/block/water.png` (16x16 solid magenta, 147 bytes). The snapshot folder has no exe-side `resourcepacks/`, so no other pack could load. Snapshot exe launched ~6 s per attempt, then force-killed and waited on; `voxel-skeleton` process count verified 0 after every attempt.

- Attempt 1: alive/responding after 6 s, main window title `Voxel Skeleton`; full-screen screenshot was obscured by whatever desktop app held the foreground (game not visible) — discarded as evidence.
- Attempts 2-3: `PrintWindow` and foreground-of-main-handle both captured the console-host window (black, 0 magenta-ish pixels) instead of the winit window — discarded.
- Attempt 4: enumerated the process's windows, picked the visible `Voxel Skeleton` window (1296x759), brought it to foreground (verified `FG_IS_TARGET:True`), captured its rect. Valid title frame: `VOXEL SKELETON` logo, yellow splash ("Cuidado com creepers!"), Um Jogador / Multijogador buttons over the 3D grass/trees/sky backdrop. Stdout/stderr logs empty (no panic, no pack-load error).
- **Water visibility: NOT visible in frame, honestly.** The title backdrop in this capture is grass, tree canopies/trunks and sky — no water surface in view, so no magenta water could be seen. Pixel sampling of the capture (every 2nd pixel): exact magenta 0; magenta-ish 13 of 246240, attributable to the desktop anime overlay visible in the capture's top-right corner, not to in-game water. This smoke therefore proves the snapshot exe launches to a responding title screen with only-`water.png` pack present and no errors; the visual water proof rests on the loader-level unit test in finding 1, not on this frame.

## Cleanup / untouched guarantees
- Temp tree removed entirely (`TEMP_REMOVED:True`); it contained only the synthetic pack PNG, empty logs, screenshots, and an empty temp `worlds/` (title is ephemeral — nothing was written to any worlds dir).
- No `voxel-skeleton` processes left (final count 0).
- Real saves untouched: `versions/v0.2.0-survival/profiles/default/saves` (4 files, latest `meta.json` 2026-12-12T23:12:56-03:00) and `versions/v0.3.0-menus/profiles/default/saves` (1 file, latest `meta.json` 2026-12-13T08:59:24-03:00) — identical before/after.
- Operator's real pack zip untouched: `versions/v0.3.0-menus/profiles/default/resourcepacks/minecraft-assets-26.4.zip` SHA-256 `11D195471D5D0DFE61AF83B69C2138878759397535D02365BCD9222CFAB848C8`, mtime `2026-12-13T08:39:16-03:00` — identical before/after.

## Known residuals (deliberately untouched, per exact scope)
- Prose quotes of the old footer string remain at `README.md:82` and `versions/v0.4.0-classic-ui/manifest.json:24` (mechanics). The wave scope limited README to items 3a/3b and instructed preserving all other manifest fields, so neither was edited; the rendered title footer itself is now `0.4.0-classic-ui` (`src/menu.rs:1011-1012`).
- The 2 pre-existing dead-code warnings in `src/menu.rs` remain (out of scope).
