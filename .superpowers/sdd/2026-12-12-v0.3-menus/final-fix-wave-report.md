# Final fix wave (v0.3 whole-branch review) — Report

Status: **DONE** — the 3 scoped fixes applied, snapshot v0.3.0-menus
repackaged, full tests + release build green, bounded smokes run and
inspected, temp cleaned. No git in this workdir; no subagents dispatched.

Build env used for every cargo command:
`PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\mingw64\bin;...`,
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`, workdir
`voxel-skeleton/`.

## Finding 1 — Brightness clamp (Important)

- `src/render.rs:157-167` — new `clamp_daylight()` helper: `NaN -> 1.0`
  (guard kept), otherwise clamp `0.0..=2.0` (was `0.0..=1.0` in
  `set_daylight`, which silently capped the Video brightness option).
- `src/render.rs:169-173` — new `effective_daylight(daylight, brightness)`
  = `clamp_daylight(daylight * brightness)`.
- `src/render.rs:742-747` — `set_daylight` doc updated to `0.0-2.0` and
  body now delegates to `clamp_daylight`.
- `src/main.rs:1804-1812` — frame lighting now calls
  `renderer.set_daylight(render::effective_daylight(daylight, self.options.brightness))`
  (slider in `menu.rs:1163-1171` maps 0–100% linearly to the 0.5–2.0
  multiplier; `GameOptions::clamped` at `menu.rs:152-156` already limits
  brightness to 0.5–2.0, so the renderer ceiling now matches instead of
  truncating it).
- `README.md:116-118` — brightness text fixed: removed the incorrect
  "padrão 50% = 1.0"; now states the linear 0–100% → 0.5–2.0 mapping and
  that the default multiplier 1.0 corresponds to ~33% ((1.0-0.5)/1.5).
- Tests added:
  - `src/render.rs:1031-1045`
    `clamp_daylight_allows_brightness_above_one_and_guards_nan` (1.5 and
    2.0 survive, ceiling/floor/`NaN -> 1.0`).
  - `src/main.rs:2250-2265`
    `brightness_above_one_reaches_renderer_value_above_one_at_noon`
    (`effective_daylight(daylight_at(6000)=1.0, 1.5) = 1.5 > 1.0`, 2.0 ->
    2.0, 3.0 clamped to 2.0).

## Finding 2 — Autosave toast timestamps (Important)

Split the single `last_autosave` into clock vs toast:

- `src/main.rs:133-148` — `AUTOSAVE_TOAST_WINDOW` (2s) and pure helper
  `toast_visible(last_successful_save, now)`: `Some(t)` only if
  `now >= t` and age `< 2s`; `None`/future -> false.
- `src/main.rs:738-741` — new field `last_successful_save: Option<Instant>`
  (toast only), documented separately from `last_autosave`
  (clock/throttle only; loading completion + failure retry-arm).
- `src/main.rs:819-820` — initialised `None` in `App::new`;
  `src/main.rs:841-844` — cleared again after the boot
  `load_world_from` / fresh-world initial `save_all()` in `App::new`, so
  boot-initiated meta writes cannot toast on entering play.
- `src/main.rs:924-927` — `start_loading` clears it at entry (world
  switch/load entry point); `src/main.rs:944-954` — cleared again after
  a brand-new world's initial `save_all()`, before entering `Loading`.
- `src/main.rs:978` — `load_ephemeral_backdrop` clears it alongside
  `last_autosave = None`.
- `src/main.rs:1274-1282,1300-1308` — `save_all()`: a meta success still
  stamps the clock (existing throttle); the toast timestamp is stamped
  only on a fully successful save (`chunks_ok && meta_ok`, same instant),
  so a failed chunk write never toasts as saved. Doc comment updated.
- `src/main.rs:1198-1206` — `SetDifficulty` meta write: on `Ok(())` stamps
  both clock and `last_successful_save` (successful meta write).
- `src/main.rs:1683-1688` — autosave failure path arms ONLY
  `last_autosave` (retry throttle); comment updated (removed the old
  "toast honest-ish" wording). It does not stamp the toast timestamp.
- `src/main.rs:1715-1721` — loading completion updates ONLY
  `last_autosave`; the toast timestamp stays cleared from load.
- `src/main.rs:1897-1899` — `MenuUiState.show_autosave_toast =
  toast_visible(self.last_successful_save, now)`. `menu.rs` unchanged:
  it still gates drawing on `options.autosave_indicator`
  (`src/menu.rs:1804`).
- Test added: `src/main.rs:2267-2292`
  `toast_visible_only_for_recent_successful_save` (None -> false, now and
  1.5s -> true, exactly 2s/3s/future -> false).

## Finding 3 — Stale roadmap line

- `README.md:396` — roadmap bullet now reads only
  "Investigar o ritmo de frames (modo de apresentação da superfície).";
  the clause claiming hiding the hotbar/crosshair behind open menus is
  future work was removed (that gating shipped in the HUD fix-wave
  already in this snapshot: `show_hud = screen().is_none()` in main and
  the `show_hud` pass gate in render).

## Tests, release build, repackaging

- `cargo test` (full, run twice; second run clean exit):
  **139 lib passed + 14 bin passed + 0 doc-tests, 0 failed**
  (`EXIT=0`). New bin tests: render clamp test + main brightness-at-noon
  test + main toast test (11 -> 14 bin; total 150 -> 153). Pre-existing
  warnings only (`NewWorld`/`SaveWorld` never constructed; unused
  `MenuUiState` fields fov/render_distance/sensitivity) — untouched,
  out of scope.
- `cargo build --release` -> `Finished release profile`, `EXIT=0`
  (19.49s; same 2 pre-existing warnings).
- Recopied `C:\Users\atale\voxel-target\release\voxel-skeleton.exe` ->
  `versions/v0.3.0-menus/voxel-skeleton.exe`.
- New snapshot binary:
  - SHA-256: `7AD811AE2349AD16273ACADCDA08A3EB3BD34F87630F151E13D068B4113CADF0`
  - Bytes: `27951406` (previous: `E4C80DBE…FA8219` / 27950801)
  - Verified after copy: snapshot hash == release-target hash,
    manifest hash/bytes match the snapshot exe.
- `versions/v0.3.0-menus/manifest.json:8-9` — sha256/bytes regenerated;
  `:38-40` — tests `lib 139 / bin 14 / total 153`; nothing else removed,
  `previous_version` kept (`0.2.0-survival`, line 4). Manifest re-parsed
  with `ConvertFrom-Json` successfully.
- `README.md:308-310` — test counts updated to 139 + 14 = 153 (+ toast/
  brightness noted in the bin-tests parenthetical).
- Snapshot dir contains only `manifest.json` + `voxel-skeleton.exe`.

## Bounded smokes (temp only, inspected screenshots)

Harness: temporary PowerShell script (deleted in cleanup) using
`PrintWindow(PW_RENDERFULLCONTENT)` + `CopyFromScreen` (window moved to
0,0/topmost), launching the **snapshot** exe with
`VOXEL_WORLDS_DIR=C:\Users\atale\AppData\Local\Temp\opencode\voxel-finalfix-smoke\worlds`
and cwd = project. Real `saves/` untouched: it did not exist before or
after, and no root `options.json` exists before or after. (First harness
attempt failed to launch due to the accented project path being read
with the wrong encoding; the path was rebuilt via `[char]0x00E3` and the
run repeated — no game process was started by the failed attempt.)

- (a) **Title — PASS (captured, inspected):** screenshot at ~5s shows
  VOXEL SKELETON logo, yellow splash "Blocos e mais blocos!", Um Jogador /
  Multijogador / Idioma: Português / Opções… / Sair do jogo, both footers,
  3D backdrop, and no hotbar strip / crosshair. Temp worlds dir stayed
  empty after title (0 entries), stderr 0 bytes, graceful close.
- (b) **VOXEL_WORLD direct entry — PASS, with timing caveat stated:**
  series of captures ~0.5–1s apart from launch (`VOXEL_WORLD=smoke-finalfix`).
  Iteration 1 (logged elapsed 0.8s) still shows the Loading screen
  ("Carregando blocos…", 33%). Iteration 2 (logged 2.3s) is the first
  in-world frame (hearts/hunger/hotbar with planks, crosshair) and shows
  **no "Salvando…" toast** in the top-right. Honest bound: loading
  completed somewhere between those two captures, so the no-toast frame
  is within roughly <1.5s of completion — inside the old 2s window
  where the bug manifested. The code separation + unit test are the
  primary evidence; the screenshot corroborates.
- (c) **First real autosave toast — actually captured:** iteration 6
  (logged 6.1s) shows in-world with no toast; iteration 7 (logged 7.0s)
  shows "Salvando…" top-right, as does iteration 8 (8.0s) and again at
  the next ~5s cycle (iteration 13, logged 12.7s). This matches loading
  completion (+5s autosave clock) followed by a successful `save_all`.
  Claim made only because the toast is visibly present in those frames.
- Temporary world `smoke-finalfix` was created under the temp worlds
  dir only (`meta.json` present, 918 bytes after graceful close);
  both processes' stderr were 0 bytes; both closed gracefully
  (`CloseMainWindow`, no kills needed).

## Cleanup

- Processes `voxel-skeleton`: 0 before smokes, 0 after harness, 0 after
  final cleanup check.
- Removed `%TEMP%\opencode\voxel-finalfix-smoke\` (worlds + screenshots +
  logs) and the harness script; `Test-Path` = False for both afterwards.
- Real `saves/` and root `options.json`: absent before and after
  (verified). No other files outside the scoped fixes were changed
  (source: `src/render.rs`, `src/main.rs`; docs/manifest: `README.md`,
  `versions/v0.3.0-menus/manifest.json`; snapshot exe recopied).

## Concerns

- Smoke (b) timing granularity is the capture interval (~0.5–1s), as
  stated above; it is corroborating evidence, with code + unit test as
  the load-bearing proof for the toast fix.
- `save_all()` stamps the toast only when chunks AND meta both succeed
  (meta-only success stamps only the clock). This is stricter than the
  old meta-only toast and is documented at `src/main.rs:1279-1282`; if
  the re-review prefers meta-only stamping, it is a one-line change in
  `save_all` — but the stricter reading matches "successful save_all".
- Nothing else: no other defects observed; gameplay input beyond launch/
  close was not driven (covered by the green 153-test suite).
