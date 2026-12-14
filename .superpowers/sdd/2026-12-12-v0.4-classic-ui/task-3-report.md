# Task 3 report — Verificação visual + snapshot v0.4.0-classic-ui + README

Status: **DONE** (all brief steps executed; no product visual defect found.
Harness difficulties and honest caveats are documented below — none required
a source change, and none was made.)

Scope honoured: **no source code touched** (`src/*.rs` mtimes all predate
this task's edits — newest `main.rs` 08:56:19, i.e. T1/T2 landing; this task
changed only the snapshot artifacts, the game `README.md`, smoke
screenshots, and this report). No subagents/reviewers dispatched. No git.

## Step 1 — Tests + release build (real counts)

Envs per brief (game `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`,
launcher `C:\Users\atale\voxel-launcher-target`, PATH cargo+MinGW):

| Crate | `cargo test` | `cargo build --release` |
|---|---|---|
| game | **141 lib + 14 bin + 0 doc = 155 passed, 0 failed** (exit 0) | OK (exit 0) |
| launcher | **45 lib + 0 bin + 0 doc = 45 passed, 0 failed** (exit 0) | n/a (`launcher.exe` at root untouched) |

Release exe: `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`,
**27,961,026 bytes**, SHA-256
`CD272B75E26E0B684ABC9A3AD42D9B1C8F82CA45C15A61CCE457133D01C30E50`.
Only the 2 pre-existing `menu.rs` dead-code warnings remain (never-constructed
`NewWorld`/`SaveWorld`, unread `MenuUiState` fields) — T1 territory.

## Step 2 — Snapshot `v0.4.0-classic-ui` (BEFORE the launcher smoke) ✓

- `versions/v0.4.0-classic-ui/voxel-skeleton.exe`: copy of the release exe
  above (27,961,026 B, SHA-256 `CD272B75…C30E50`, verified identical to the
  target-dir original with `Get-FileHash`, re-verified at cleanup).
- `manifest.json` in the v0.3 schema: `version: "0.4.0-classic-ui"`,
  `previous_version: "0.3.0-menus"`, `snapshot_date: "2026-12-13"`,
  `binary.{sha256,bytes}` as above, `tests: {lib:141, bin:14, total:155}`,
  24 `mechanics` entries including all brief-required novelties (faithful
  classic title; faithful pause order; procedural vanilla buttons; optional
  local-pack GUI sprites normal/hover/disabled, all-three-or-procedural;
  0.55× pause/inventory/death dimming). JSON parse validated and
  hash/bytes matched against the exe (`ConvertFrom-Json`: match=True).
- Created **before** Step 3(d) so the launcher smoke lists 4 versions. ✓

## Step 3 — Smokes (all in temp; snapshot exe; real saves untouched)

Harness: temporary PowerShell script (in `%TEMP%\opencode`, deleted at
cleanup) — `Start-Process` with explicit env, screenshots via
`PrintWindow(PW_RENDERFULLCONTENT)` on the hwnd located by title
("Voxel Skeleton" / "Voxel Launcher", pid-verified via `EnumWindows`;
needed because the redirected console window otherwise shadows
`MainWindowHandle`), real clicks via `SetCursorPos`+`mouse_event`, Esc via
`keybd_event`. Screenshots preserved in
`.superpowers/sdd/2026-12-12-v0.4-classic-ui/task-3-smoke/` (16 PNGs).
Every game launch used `VOXEL_WORLDS_DIR=<temp>` and a temp cwd; worlds
`a-worlds` accumulated **0 files** (ephemeral title wrote nothing);
`VOXEL_WORLD=smoke-t3` only for the pause phase (temp world, `meta.json`
confirmed created in temp). Real project `saves/` was absent before and
after (see Step 5).

### (a) Title without pack — PASS

`a-title-nopack-print.png` (1296×759): **VOXEL SKELETON** logo with shadow,
yellow rotated splash ("Cuidado com creepers!"), **Um Jogador** (light gray
procedural vanilla button), **Multijogador** disabled (darker), bottom row
**PT | Opções… | Sair do jogo | Acessib.**, footers "Voxel Skeleton
0.4.0-menus" (left) and unofficial-fan credit (right), 3D world behind with
slow drift. **No HUD leaking**: no hotbar strip, no hearts/hunger, no
crosshair over the menu (the v0.3-era cosmetic defect is gone in this
build's title). Ephemeral: temp worlds dir held 0 files after ~7 s on the
title and after graceful close (WM_CLOSE to the game hwnd, exit OK).

### (b) Pause via synthetic Esc + dimming — PASS (with harness caveats below)

Entered temp world `smoke-t3` via `VOXEL_WORLD` (`b-ingame-before-esc-print.png`:
10 hearts, 10 hunger icons, hotbar with planks ×16, crosshair). Real
center-click captured the mouse (`b-after-capture-click-print.png`: block
highlight + crosshair). Synthetic **Esc** (`keybd_event` VK_ESCAPE) opened
the pause (`b-pause-after-esc-print.png`), in exact reference order:
**Menu do Jogo** → **Voltar ao Jogo** (full) → **Conquistas | Estatísticas**
(disabled) → **Dar Feedback | Reportar Bugs** (disabled) → **Abrir para LAN**
(full, disabled) → **Opções… | Opções de Mods…** (Mods disabled) →
**Salvar e voltar ao título**. No HUD behind the pause.

**Dimming quantified** (same camera, before/after Esc, mean RGB, grass
patch outside the panel): R/G/B 82.0/141.5/51.9 → 38.8/85.8/27.0
(ratios ≈0.47–0.61, centred on the specified 0.55); sky patch
86.5/119.5/112.1 → 62.0/83.9/82.5 (ratio ≈0.72 — sky colour is not dimmed
by the T2-pinned multiplier site, as T2 already noted; the terrain/world
behind the pause is visibly and measurably darkened).

Honesty notes on the synthetic Esc path:
- First staged attempt: the window **minimized** when the harness used
  `ShowWindow(SW_RESTORE)`+`SetForegroundWindow` before clicking, so the
  click/Esc missed (captures show a 160×28 titlebar). Reworked the harness
  (topmost `SetWindowPos` to 0,0 + real center-click) — that path worked.
- In that first run, Esc #1 (after capture-click) only released pointer
  capture (still in-game, autosave toast visible); a second Esc attempt
  then hit the minimize quirk and captured nothing usable
  (`b-pause-after-esc2-print.png`, 1,013 B titlebar-only — retained as
  evidence of the failed attempt, **not** used as pause evidence).
- Clean rerun (pid 4868): identical B1→B2 sequence opened the pause on
  Esc #1 — the screenshot above. Conclusion: synthetic Esc **can and did**
  open the faithful pause; the one release-only outcome is consistent with
  Windows pointer-lock Esc interception + harness focus state, not proven
  product behaviour. Real-user Esc-while-captured is the documented path
  and was exercised successfully in the rerun.

### (c) Synthetic sprite pack (temp cwd) — PASS, all three states

Pack created in temp cwd: `resourcepacks/smokepack/assets/minecraft/
textures/gui/sprites/widget/` with 200×20 solids —
`button.png` red (255,0,0), `button_highlighted.png` green (0,200,0),
`button_disabled.png` blue (0,0,255). Title screenshot
(`c-title-pack-print.png`): **Um Jogador red** (normal sprite),
**Multijogador blue** (disabled sprite), bottom row all red including the
narrow **PT** (~34 px) and **Acessib.** buttons. Bonus hover capture
(`c-title-pack-hover-print.png`, cursor placed over Um Jogador):
**Um Jogador turns green** (highlighted sprite) while Multijogador stays
blue — all three sprite states proven live. After removing the pack
(`resourcepacks/` left empty) and relaunching the same cwd
(`c-title-after-pack-removal-print.png`): buttons are **procedural gray
vanilla again** — pack removal cleanly restores the fallback.

Stretching observations: with solid-colour sprites, stretching is
invisible (the whole rect is one colour at any width) — the narrow PT /
Acessib. buttons were fully red, text centred and readable. A real pack
sprite's side bevels would be **crushed horizontally** on those narrow
buttons (no 9-slice — known limitation, now documented in README +
manifest). No other distortion observed: wide buttons (340 px) showed the
200×20 source stretched proportionally with no visible artefact on solids.

### (d) Launcher — PASS (4 versions + Jogar → title)

`launcher.exe` from the root (cwd=root, `VOXEL_*` scrubbed from env;
snapshot created in Step 2 first). `d-launcher-versions-print.png`:
**"4 encontrada(s)"** — `voxel-skeleton 0.4.0-classic-ui` selected,
`0.3.0-menus`, `0.2.0-survival`, `0.1.0-skeleton` — and the v0.4 manifest
details: previous 0.3.0-menus, date 2026-12-13, default seed 1337, exe path
under `versions\v0.4.0-classic-ui\`, size 27961026 bytes and SHA-256
`CD272B75…C30E50` (both = manifest), "Testes: lib 141 · bin 14 · total 155".
**Jogar** click spawned the v0.4 game (pid 12236, exe path verified);
`d-game-from-launcher-print.png` shows the **classic title** (not a world —
the launcher strips `VOXEL_WORLD`; ephemeral backdrop, nothing written to
the profile's saves). Both processes closed gracefully.

Click-delivery honesty: the first real-click attempts missed because the
**OpenCode desktop window itself was the topmost window** at the target
screen point (`WindowFromPoint` returned OpenCode's Chrome window), so
physical clicks landed on OpenCode, not the launcher (status bar never
changed; `PostMessage` mouse messages also don't drive egui, consistent
with T8 notes). Fixed with the `AttachThreadInput` foreground trick +
immediate real click (window-from-point then verified = launcher) — Jogar
fired on that click. This is a test-harness/foreground quirk of this
machine, not launcher behaviour (the launcher's own Jogar handler is
unchanged; a real user click on the visible, focused launcher is the
normal path).

### (e) Cleanup — see Step 5 below.

## Step 4 — README (game) updated

`README.md` only (launcher README untouched; its counts remain correct):
intro + snapshot pointer → `v0.4.0-classic-ui`; title bullet rewritten
(footer "Voxel Skeleton 0.4.0-menus", bottom row PT/EN · Opções… · Sair ·
Acessib., procedural vanilla buttons, ephemeral backdrop); pause bullet
rewritten with the full reference order + disabled states/tooltips + 0.55×
dimming (pause/inventory/death); resource-packs section retitled and
extended with (i) a **step-by-step for a user-downloaded pack** (extract →
`resourcepacks/<pack>/assets/...` beside the exe or in cwd/profile →
restart; what the engine uses: block textures + the three GUI button
sprites, all-three-or-procedural; explicit: **no official asset ships in
the snapshot**) and (ii) a GUI-sprites subsection (states, NEAREST,
atlas-override interaction, stretch/no-9-slice caveat); launcher section
v0.3→v0.4 env note; real test counts **141+14=155**; Escopo section →
v0.4 (vanilla buttons, optional pack sprites, faithful title/pause,
dimming) and Limitações gained bullets for disabled
Multijogador/LAN/mods and stretched sprites (no 9-slice); roadmap gained
the 9-slice item.

## Step 5 — Cleanup verification (executed)

- Removed: temp smoke root (`%TEMP%\opencode\voxel-t3-smoke`, worlds/cwds/
  logs/pid-files — `Test-Path` = False), harness script
  (`voxel-t3-harness.ps1` — False), and
  `versions/v0.4.0-classic-ui/profiles/` created by the launcher smoke
  (contained only `default/settings.json` + empty `saves/`/`resourcepacks/`
  dirs — False after removal). Snapshot now contains **only**
  `voxel-skeleton.exe` (27,961,026 B) + `manifest.json`; hash re-verified
  = manifest (match=True).
- **Real saves untouched**: project-root `saves/` absent before and after;
  no root `options.json` / `launcher-settings.json` / `resourcepacks/`
  created (all checked False at cleanup; launcher smoke created none).
  Synthetic packs lived only in the removed temp cwd.
- **Processes**: every process this task launched (game pids, launcher
  pid 1724) verified gone. Two **pre-existing** processes were present at
  baseline and never targeted: `launcher` pid 12756 (started 08:41,
  v0.3-era session) — still running untouched at cleanup; and a
  `voxel-skeleton` pid 3344 running the **v0.3.0** snapshot exe (started
  08:51) — observed during the smokes, absent at final check (closed by
  its owner meanwhile; all my close/filter operations targeted only my
  own pids / the v0.4 exe path). No `DONE`-blocking residue from this task.
- Screenshots retained (16) in `task-3-smoke/`; key evidence:
  `a-title-nopack-print`, `b-after-capture-click-print`,
  `b-pause-after-esc-print`, `c-title-pack-print`,
  `c-title-pack-hover-print`, `c-title-after-pack-removal-print`,
  `d-launcher-versions-print`, `d-game-from-launcher-print`.

## Concerns / observations (no unilateral fixes, per scope)

1. **Sky dimming is partial by design** (T2-pinned site): terrain dims to
   ~0.55× in pause (measured) but sky only to ~0.72×. Visually the pause
   still reads as "world darkened behind the menu"; flagged for the record.
2. **Splash contrast** depends on the 3D backdrop where it lands: over
   sky/grass it reads clearly (all title captures); in the
   launcher-spawned game frame it sits over bright leaves and is faint.
   Inherent to a splash over a live 3D background; no action taken.
3. **Synthetic-input caveats** (harness-side, documented in 3b/3d): Esc
   once only released pointer capture under synthetic focus conditions;
   physical clicks are intercepted by whichever window is genuinely
   topmost (here: OpenCode itself). Both paths were ultimately exercised
   successfully with screenshots; no gameplay input beyond
   capture-click/Esc/hover/button clicks is claimed.
4. Sprite stretching on narrow buttons is invisible with solid test
   sprites; with a real bevelled pack sprite the PT/Acessib. buttons will
   crush its sides (no 9-slice). Documented as a limitation in README +
   manifest, per brief.
