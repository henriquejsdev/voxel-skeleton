# Task 5 — F3 debug overlay: report

Status: DONE (code + unit tests + build green; no visual smoke run — see Concerns).

## Yaw convention found (read from `player.rs`, not assumed)

- `Player::look_dir` (src/player.rs:78-86): `look_dir = [sin(yaw)*cos(pitch), sin(pitch), cos(yaw)*cos(pitch)]`, yaw/pitch in **radians**, yaw unbounded (mouse accumulates: `player.yaw -= dx*sens` in main.rs `device_event`). Player::new yaw=0; test in player.rs:399 comments "yaw 0 = +Z".
- World convention (src/world.rs:6): **+X east, +Z south, −Z north, −X west**.

Cardinal mapping (degrees, yaw 0 = +Z):

| yaw_deg | look dir | cardinal (PT) | EN |
|---|---|---|---|
| 0 | +Z | sul | south |
| 45 | +X+Z | sudeste | southeast |
| 90 | +X | leste | east |
| 135 | +X−Z | nordeste | northeast |
| 180 | −Z | norte | north |
| 225 | −X−Z | noroeste | northwest |
| 270 | −X | oeste | west |
| 315 | −X+Z | sudoeste | southwest |

8-wind sectors of 45° centered on each heading (south = [337.5°,360°) ∪ [0°,22.5°)); input wrapped with `rem_euclid(360)` so multi-turn/negative accumulated yaw works; non-finite yaw falls back to south. Display yaw = `player.yaw.to_degrees().rem_euclid(360.0)`; pitch displayed raw (`player.pitch.to_degrees()`, positive = up per `look_dir`, unlike Java — documented in code).

## What was built

### `src/menu.rs`
- `pub struct DebugInfo` with every brief field (`fps`, `frame_ms`, `pos`, `chunk`, `yaw_deg`, `pitch_deg`, `cardinal`, `biome_label`, `target: Option<String>`, `seed`, `time_label`, `mode_label`, `difficulty_label`, `light_sky`, `light_block`, `chunks_loaded`, `chunks_meshed`) plus `frame_times_ms: Vec<f32>` (ring snapshot for the minigraph). Display strings are filled localized by main with the current language each frame.
- `pub fn cardinal_from_yaw(yaw_deg) -> &'static str` (PT, brief signature) + `pub fn cardinal_label(lang, yaw_deg)` (PT/EN) — PT wrapper delegates to the lang version.
- `pub fn biome_label(lang, biome) -> String`: the game's code had **no** PT/EN biome naming (only `world::Biome` variants Plains/Desert/SnowyPlains/Taiga/Jungle/Forest/Ocean), so the small table now lives in menu.rs: Planície/Plains, Deserto/Desert, Planície Nevada/Snowy Plains, Taiga, Selva/Jungle, Floresta/Forest, Oceano/Ocean.
- `GameMenu::set_debug(info)`, `toggle_debug() -> bool`, `debug_overlay()` getter, fields `debug_overlay: bool` + `debug_info: Option<DebugInfo>`. `toggle_debug` is a no-op while any screen is open; toggling off drops the snapshot. `set_screen` to Title/SelectWorld/CreateWorld/Loading force-clears the overlay (in-world only).
- `paint_debug_overlay` (called at the end of `paint_hud`, which only runs with no screen open): translucent black panel top-left, white text with 1px black shadow, rows via `t(lang, pt, en)`: FPS (fps + ms), XYZ, Chunk, Block (extra Java-F3-style line derived from `pos`), Facing (cardinal + yaw°/pitch°), Biome, Targeted Block (`—` when `None`), Seed, Time, Mode, Difficulty (line only when non-empty), Light (sky/block), Chunks (loaded/meshed). **Minigraph implemented**: strip at the column bottom, polyline via `painter.line_segment` over `frame_times_ms`, dynamic scale (min 16.7 ms, faint 16.7 ms reference line when exceeded), white-alpha outline.
- `game_mode_label`/`difficulty_label` widened to `pub(crate)` so main fills localized mode/difficulty strings with the existing tables (Sobrevivência/Criativo, Pacífica/Fácil/Normal/Difícil).

### `src/main.rs`
- Pure helpers: `fps_average(frames, window_secs)` (0 for zero/non-finite/non-positive windows) and `debug_time_label(ticks)` (tick 0 = sunrise 06:00 per `daylight_at`'s phase — 0→06:00, 6000→12:00, 12000→18:00, 18000→00:00, wraps at 24000).
- App fields `fps_window_start/fps_window_frames/fps_rolling/frame_times_ms: VecDeque<f32>` (only App literal updated). In `render_frame`, right after the existing `last_frame` dt computation: raw (unclamped) frame ms pushed to the 120-cap ring; frame counted into the 0.5 s window, rolled via `fps_average` on completion. When the overlay is closed this is a push + integer compare per frame — no `DebugInfo` is constructed.
- F3 in `handle_key`: `KeyCode::F3 if pressed && !event.repeat => menu.toggle_debug()`. `handle_key` is only dispatched when no screen is open (`window_event` screen_open branch — same guard as E/Esc/F/digits), and `toggle_debug` re-checks `screen.is_none()` internally.
- `build_debug_info(frame_ms)` (next to `aim_hit`): pos from player; chunk via existing `player_chunk` (= floor(pos/16) euclid); biome via `world.biome_at(cell.x, cell.z)` → `menu::biome_label(options.lang, …)`; target via existing `aim_hit()` raycast → `Block::canonical_name()` stripped of `minecraft:`; seed = `self.seed`; time via `debug_time_label(self.time_of_day)`; mode/difficulty via the menu label helpers (difficulty `""` in Creative); light via `world.light_at`/`block_light_at` at the player cell; `chunks_loaded = world.loaded_chunk_positions().len()`, `chunks_meshed = renderer.chunk_keys().len()` (meshes currently in memory — the existing counter, no re-scan).
- Call site just before `menu.show(...)` in `render_frame`: only if `menu.debug_overlay()` and `screen().is_none()`, build + `set_debug`. The HUD paint in that same pass therefore shows a fresh snapshot; while paused/inventory the stale snapshot is never painted (paint_hud doesn't run) and refreshes on resume.

## TDD evidence

Step 1 RED first: added `menu::tests::debug_cardinal_matches_player_yaw_convention` (4 points + 4 diagonals + sector edges 22.4/22.5/67.5/337.4/337.5 + wrap 360/−90/−10/765 + EN labels) and `tests::debug_fps_average_and_time_label` (fps_average rates/zero-safety + time labels incl. wrap 25000→07:00) **before** any implementation, then:

- RED: `$env:PATH=…; $env:CARGO_TARGET_DIR="C:\Users\atale\voxel-target"; cargo test debug_` → exit 101, 33 E0425 errors (`cardinal_from_yaw`, `cardinal_label`, `fps_average`, `debug_time_label` not found).
- GREEN (filtered): same command → `2 passed; 0 failed` (both new tests).
- GREEN (full): `cargo test` → lib **263 passed**, bin **36 passed** (34 before + 2 new), 0 failed.
- Build: `cargo build` → exit 0. Warnings back to the 7 pre-existing bin warnings (none from this task; an initial `cardinal_from_yaw is never used` warning was fixed by using it for the PT path in `build_debug_info`).

Exact commands (workdir `voxel-skeleton`, PowerShell):
```
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; cargo test debug_
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; cargo test
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; cargo build
```

## Files changed

- `src/menu.rs` — DebugInfo, cardinal/biome helpers, GameMenu debug state + set/toggle, paint_debug_overlay (+paint_hud call), set_screen clear, pub(crate) label helpers, cardinal test.
- `src/main.rs` — fps_average/debug_time_label helpers + test, App FPS fields/init, F3 key arm, render_frame window/ring update + set_debug call site, build_debug_info.

Nothing else touched (player/render/world/mesher/texture/block/model/resourcepack/inventory/lib/Cargo.toml untouched).

## Self-review

- Brief rows all present; pitch is shown inside the Facing line (`yaw°, pitch°`) since DebugInfo carries it. Extra "Block" XYZ line goes slightly beyond the row list but is derived from `pos` at zero cost and is standard F3 content.
- Guards verified in code: F3 dispatch (`handle_key` only when `!screen_open`), menu-side re-check, paint only via `paint_hud`, snapshot refresh only when `screen().is_none()`, force-clear on Title/Select/Create/Loading. Consequence: F3 pressed while paused/inventory does nothing — close the screen, then toggle (same as other gameplay keys).
- Closed-overlay per-frame cost: one VecDeque push/pop (cap 120) + counter/window compare. `DebugInfo` (with its String/Vec allocations and raycast/biome/light/chunk scans) is built only while open.

## Concerns

1. **No visual/runtime smoke**: paint path and F3 toggle were not exercised in a live window (no display session used); evidence is unit tests for the pure helpers + full build. The egui calls used (`layout_no_wrap`, `galley`, `line_segment`, `rect_stroke`, `from_white_alpha`) compile against egui 0.31, but layout/legibility on a real screen is unverified — recommend a quick manual F3 screenshot in Task 10's verification pass.
2. `fps_rolling` reads 0.0 until the first 0.5 s window completes after boot (and for 0.5 s after each window boundary it shows the previous window's value — intended rolling behavior).
3. Frame ring/Window upkeep runs even with the overlay closed (brief-sanctioned "ring mantido em main", needed so the graph/FPS are already warm on open); cost is trivial but nonzero.
4. Pitch sign convention (+ = up) differs from Java F3 (noted in code); yaw/pitch numbers are our internal degrees.
