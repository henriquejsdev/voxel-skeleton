# Task 8 report — Menus egui, inventário visual e HUD de sobrevivência

Status: **done** (with one deliberate, evidence-forced deviation on egui version numbers — see Concerns 1).

## Files changed

- `src/menu.rs` (new, binary module): `Screen`, `MenuAction`, `MenuUiState` (verbatim from brief), `GameMenu`, all screens (Title/Pause/Options/Inventory/Dead, PT-BR), HUD painter.
- `src/main.rs`: `mod menu;`, screen state machine + event routing + frozen gameplay, `options.json` load/persist, `load_world_from` refactor of the T7 boot reused by Load/New, death → Dead screen, title yaw drift, sensitivity/FOV/render-distance wiring.
- `Cargo.toml`: egui dependency lines added (version deviation below).
- `Cargo.lock`: updated automatically by cargo for the new dependencies (unavoidable consequence of adding them; no manual edits).

No lib module and no `render.rs` were touched (verified by file mtimes: only `main.rs`/`menu.rs` are newer than the T7 files).

## ⚠ Deviation: egui 0.31 instead of the brief's 0.29

The brief's `egui-wgpu = "0.29"` cannot work with this game's wgpu 24:

- `egui-wgpu 0.29.1`'s manifest pins `wgpu = "22.1.0"` (checked in the registry source). Cargo therefore put **two** wgpu majors in the graph, and every cross-boundary call (`Renderer::new`, `update_buffers`, `render`) failed with mismatched `Device`/`CommandEncoder`/`TextureView` types — reproduced in a real build attempt.
- crates.io dependency metadata: egui-wgpu 0.30 → wgpu ^23, **0.31 → wgpu ^24**, 0.32 → wgpu ^25. So 0.31.1 is the wgpu-24-aligned release; after switching, `cargo tree` shows a single `wgpu v24.0.5` shared by the game and egui-wgpu.

I therefore used `egui/egui-wgpu/egui-winit = "0.31"` (resolved 0.31.1). `MenuAction`/`Screen`/`MenuUiState` are unchanged verbatim; only internal API drift was absorbed in `menu.rs`/`main.rs` (0.31 renames: `begin_pass`/`end_pass`, `CornerRadius::same(u8)`, `Margin::same(i8)`, `Frame::NONE`). This is the one place I knowingly went beyond the brief text — please confirm acceptance; the alternative (0.29) does not compile against the game's device/surface at all.

## egui pass wiring

- `GameMenu` is created in `resumed()` (device/format only exist there): `App` holds `Option<GameMenu>` plus a pending `start_at_title` flag, and owns the `egui::Context` passed to `GameMenu::new`/`show`. The atlas is uploaded once via `ctx.load_texture("atlas", ColorImage::from_rgba_unmultiplied(...), TextureOptions::NEAREST)`; `AtlasImage` pixels are copied there, so nothing is retained.
- Brief-signature drift handled inside `menu.rs` only: `State::new` in egui-winit 0.31 also takes a display target and `take_egui_input`/`on_window_event` take the `Window`, so `GameMenu` stores an `Arc<Window>` (one extra `new` parameter). `handle_event(&ctx, &event) -> bool` and `show(ctx, device, queue, view, size, state) -> MenuAction` keep the briefed shapes. `ScreenDescriptor` is `{ size_in_pixels, pixels_per_point }` (no format field in 0.31 either); the format went to `Renderer::new` at construction.
- Per frame, after the 3D `Renderer::draw` and before `present()`: `take_egui_input(window)` → `begin_pass` → open screen (dim `CentralPanel` + centred dark translucent `Window`) or, when playing, only the HUD painter (10 hearts left / 10 hunger icons right above where the 3D hotbar sits — bottom 9% of the screen, x 5%..95%; half icons via `with_clip_rect`) → `end_pass` → `tessellate` → `update_texture`/`free_texture` → own encoder: `update_buffers(...)` then a `LoadOp::Load`/`StoreOp::Store` render pass on the **same** surface view, `renderer.render(pass.forget_lifetime(), ...)` → `queue.submit`. No depth attachment (egui pass is independent of the 3D pass, per brief).
- Routing: resizes are always forwarded to egui; every other event only while a screen is open. Gameplay keys/mouse/wheel are processed only in `Playing`. Esc in play → Paused (+cursor release + centralized input reset); Esc/E in Paused/Inventory → back to play (cursor free, next click recaptures via the existing grab-on-click path); E in play → Inventory. Title ignores Esc/E at the app level (E is text input for the new-world name); inventory 1–9 hotkeys are detected inside `show` via `ctx.input(key_pressed)` + hovered slot, which works because digit events are forwarded while the screen is open.
- Freeze: with a screen open, `render_frame` skips player update, survival tick, time-of-day advance, breaking and autosave (chunk streaming/meshing still runs so the 3D backdrop behind menus is built; on Title the camera yaw drifts slowly at 0.05 rad/s). Death after the survival tick opens `Dead`, releases the cursor and clears input/sprint/LMB/crack through one `reset_input()` also reused by focus-loss and screen opens. Saves happen only on SaveWorld/ExitToTitle/Quit/Load/New switches/CloseRequested (close saves with a screen open too) and the in-play autosave.
- World switching: boot logic extracted to `load_world_from(dir, seed_override, load_radius)` returning a `LoadedWorld`; `switch_to_world` saves the current world first, swaps world/player/survival/inventory/spawn/time, clears renderer meshes via `chunk_keys()`+`remove_chunk()` (no `render.rs` change needed, avoids stale old-world meshes), writes meta for brand-new worlds, and enters play with the mouse free. New-world creation refuses invalid names and loads instead if the name already has a meta. Edge decision: continuing a dead player from the title (ExitToTitle saved health 0) respawns at spawn with inventory kept, matching the boot path.
- Options: `options.json` at `worlds_root().parent()/options.json`, tolerant/clamped load at boot (defaults FOV 75, render 5, sensitivity 0.0025). Render distance drives load radius = render+1 and mesh-scan/draw radius = render (`set_draw_radius` on change and at resume). **Sensitivity units interpretation:** `MenuUiState`/`OptionsChanged` carry the actual radians-per-pixel value; the slider displays it as a 0.5×–2.5× factor of the 0.0025 base and converts back on save, so the brief's 0.5–2.5 slider range never reaches the look code unscaled (0.0025 × factor, clamped). The mouse look uses `App::mouse_sensitivity` instead of the old constant.
- Inventory mapping (documented in the UI hint text): click hotbar slot → `SelectSlot`, click backpack slot → `InventorySwap(slot, selected)`, keys 1–9 over a slot → `InventoryHotkey`. Icons are `Image::from_texture((atlas_id, 36px)).uv(atlas tile rect)` inside `ImageButton`s, selected slot highlighted, count overlaid, PT-BR tooltips. Backpack rows render above the hotbar row.

## Test / build evidence

Commands run with the brief's env (`PATH` incl. cargo+mingw, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`):

- `cargo test` — **130 lib + 6 bin tests passed, 0 failed** (final run after all edits).
- `cargo build` — green; `cargo check` after touching sources — green, no warnings shown.
- `cargo tree -i wgpu` — single `wgpu v24.0.5` (game + egui-wgpu 0.31.1).

## Smoke evidence (honest)

Brief smoke (temp `VOXEL_WORLDS_DIR`, no `VOXEL_WORLD`, 6 s): process alive and responding after 6 s, screenshot shows the centred Title window over the 3D world (`VOXEL SKELETON`, Continuar, saved world `default • seed 1337 • <date>`, Novo mundo name/seed inputs, Opções, Sair). Graceful `CloseMainWindow` → exit within 10 s (the save-on-close path), stderr/stdout empty, **0 leftover processes**, only `<temp>/worlds/default/meta.json` created — no `./saves` in the repo, real saves untouched. (First screenshot exposed the ScrollArea making the title window full-width; fixed with `max_width` on the scroll area + window, second screenshot confirms the centred window.)

Extended smokes beyond the brief (temp dirs, direct play via `VOXEL_WORLD=default`):

- Play HUD screenshot: red hearts row above the hotbar on the left, hunger icons on the right — rendered live, no panic over many frames.
- Esc → Pause screenshot; real-cursor click on **Opções** → sliders screenshot (FOV 75 / render 5 / sensitivity 1.00); **Salvar** → `options.json` written in the temp root with exactly those defaults.
- E → Inventory screenshot (starter planks ×16 in selected hotbar slot); **click** a backpack slot → planks swapped there; hover + key `1` → planks swapped back to hotbar slot 1. Both `InventorySwap` and `InventoryHotkey` verified visually.
- Every run: graceful exit, empty stderr, 0 leftover processes.

Automation caveats: synthetic `PostMessage` mouse clicks did **not** drive egui (missed buttons) — switched to real `SetCursorPos`+`mouse_event` clicks, which worked; that's a test-harness limitation, not app behaviour (real user input is the SetCursorPos path). The game window was lifted 70 px in extended smokes because on this 720p screen the bottom hotbar strip sits under the Windows taskbar in screenshots. The user's always-on-top Lumi overlay occludes parts of some screenshots; all screens were still identifiable.

Not live-exercised: the Death screen/Respawn (no quick automation path to kill the player), LoadWorld/NewWorld button clicks (same egui `clicked()` mechanism proven live on Opções/Salvar/inventory; their handlers share `load_world_from`, proven at boot and by direct-play launch), and actual slider dragging (only Salvar/persistence with untouched values). These are code-reviewed but not screenshot-proven — Task 10 can cover Death/Load/New visually.

## Concerns

1. **egui version deviation (0.31 vs brief 0.29)** — forced by the wgpu 22/24 split proven above; needs reviewer acceptance. `MenuAction`/`Screen` surface is untouched.
2. Sensitivity is carried in actual rad/px units with the 0.5–2.5 slider as a multiplier (see wiring notes) — if the reviewer expected raw slider values in `OptionsChanged`, this is the place to re-decide; functionally the look then cannot spin 1000× too fast.
3. Title world dates are formatted in UTC (no tz dependency added) — cosmetic, can show tomorrow's date late at night in UTC-3.
4. Cosmetic/pre-existing: the 3D crosshair/hotbar still render behind the title screen (`render.rs` untouched per scope); the 1280×720 window bottom clips under the taskbar on this 720p display (pre-existing window defaults).
5. `list_worlds` is read from disk every frame while the Title screen is open (only then) — fine for a handful of worlds.
