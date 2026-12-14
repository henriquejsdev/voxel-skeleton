# Task 3 report — setter do atlas egui (Step 0) + verificação visual + snapshot v0.7.0-pack-gui + README

**Status: DONE_WITH_CONCERNS** (one precise visual defect, see §3a; no fix attempted beyond Step 0, per scope)

Run note: the first attempt crashed mid-smoke (upstream endpoint failure). This
run resumed idempotently after an on-disk audit: `set_atlas` already landed
once (not duplicated), snapshot exe already equaled the release build, no
`task-3-report.md` existed yet, README was not yet updated. **All test/build
evidence below was re-executed in this completed run**; smoke evidence is the
`r2-*` screenshots in `task-3-smoke/` (pre-crash `a-*/b-*/c-*/d-*` shots from
the crashed attempt remain in the same folder as supporting artifacts).

Build env (both crates): `PATH` prefixed with
`%USERPROFILE%\.cargo\bin;%USERPROFILE%\mingw64\bin`; game
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`, launcher
`CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target`; PowerShell.

## Step 0 — `set_atlas` (verified present, not duplicated)

- `src/menu.rs:614`: `pub fn set_atlas(&mut self, ctx: &egui::Context, atlas: &AtlasImage)`
  using the same conversion as `GameMenu::new`
  (`ColorImage::from_rgba_unmultiplied([width, height], &atlas.rgba)` +
  `load_texture("atlas", …, TextureOptions::NEAREST)`), assigning
  `self.atlas_texture`.
- `src/main.rs:1336` (`reload_resource_packs`): called with the freshly
  composed atlas together with `set_gui_buttons` (1337) and
  `set_hud_sprites` (1338).
- Deviation from the brief's literal signature
  (`&crate::texture::AtlasImage`): `menu.rs` is part of the **bin** crate, so
  `crate::texture` does not exist there (first attempt failed with E0433). The
  landed signature uses the already-imported `AtlasImage`
  (`voxel_skeleton::texture::AtlasImage`) — the same type. No other source
  changes were made in either attempt.

## Step 1 — tests + release build (this run)

- Game `cargo test`: lib **211 passed**, bin **20 passed**, doc 0 — total **231**, 0 failed.
- Launcher `cargo test`: lib **45 passed**, bin 0, doc 0 — 0 failed.
- Game `cargo build --release`: `Finished release profile` (incremental, source
  unchanged since Step 0), exit 0. Two pre-existing dead-code warnings in
  `menu.rs` (unused `NewWorld`/`SaveWorld` variants, unread `MenuUiState`
  fields) — not introduced by Step 0.

## Step 2 — snapshot `versions/v0.7.0-pack-gui/` (verified at finish)

- `voxel-skeleton.exe`: **28,203,216 bytes**, SHA-256
  `B9CAB0E3870EF4C710712DB87C138754A9D209BCDA53BCEAB7A91429690CB8F0`
  (byte-identical copy of `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`;
  re-copied idempotently this run, hash unchanged).
- `manifest.json`: same schema as v0.6.0, `previous_version: "0.6.0-generation"`,
  version `0.7.0-pack-gui`, `snapshot_date: 2026-12-13`, binary sha256/bytes
  **match the exe on disk at finish** (re-verified programmatically after
  cleanup: `match=True` for both), `tests: lib 211 / bin 20 / total 231`
  (this run's counts), mechanics extended with HUD-by-sprites (per-group
  all-or-none + fallbacks), faithful centered-title intent, Resource Packs
  screen with runtime reload, `disabled_packs`/`pack_order`. Directory
  contains only `manifest.json` + `voxel-skeleton.exe` at finish.

## Step 3 — smokes (temp worlds only; synthetic pack only)

Harness: `task-3-smoke/smoke.ps1` — launches a given exe with temp cwd /
`VOXEL_WORLDS_DIR` (and optionally `VOXEL_WORLD`), waits for a responsive
window, PrintWindow-captures screenshots, stops **only the pid it started**
(verified `exited=True` each run). Synthetic pack (generated, solid colors,
never the user's real packs): `button.png` red, `button_highlighted.png`
green, `button_disabled.png` blue, HUD: yellow crosshair, magenta hotbar,
cyan selection, gray/red/pink hearts, brown/orange/lime food, plus
`pack.mcmeta` ("smokepack synthetic task3").

Input honesty: `SetCursorPos`+`mouse_event` synthetic input proved unreliable
this run (foreground window stuck on another hwnd; the 1280×760 window placed
at 80,60 extended below the 1366×768 screen so the bottom row was physically
unreachable). Final evidence uses **PostMessage** `WM_MOUSEMOVE` /
`WM_LBUTTONDOWN`/`UP` / `WM_KEYDOWN` (`pmclickrel`/`pmhoverrel`/`pmkey` steps,
client coords at scale 1.0) delivered directly to the game/launcher hwnd —
no foreground needed. Scale probes 1.25/1.5/2.0 all missed; scale 1.0 hit.

### (a) Title, no pack — `r2-a-title-nopack.png`
Logo "VOXEL SKELETON" + yellow splash ("100% Rust!"), **Um Jogador** /
**Multijogador** (disabled, gray), footer "Voxel Skeleton 0.7.0-pack-gui"
(bottom-left) and fan credit (bottom-right). **No HUD leak** (no
hearts/hotbar/crosshair over the title). **Ephemeral confirmed**: after close,
the temp root contained only the pre-created empty `saves/` directory — zero
files, no world, no `options.json`.
**DEFECT (concern): the bottom row is NOT centered as a group** — PT ·
Opções… · Sair do jogo · A11y render at the bottom-**left** edge, and the
"A11y" label is clipped by its square button's right edge. Same defect visible
in every title shot of this slice (pack, post-reload, launcher-child). The
painted rects are where the buttons look, but the row does not sit centered
as the brief/reference require. Not fixed (scope: Step 0 only).

### (b) Pause via Esc — `r2-b-pause-pack.png`
In-world session (fresh temp world `smoke2` via `VOXEL_WORLD`), synthetic
Esc (`pmkey`, posted `WM_KEYDOWN/UP`): pause opens over the **dimmed world**
(darkened sky/grass), "Menu do Jogo" with Voltar ao Jogo (red), disabled
pairs/LAN/Mods (blue), Salvar e voltar ao título (red) — pack button sprites
active in pause too; LAN tooltip text visible.

### (c) Synthetic sprite pack — title states, HUD, procedural return
- Title colors: `r2-title-pack.png` — normal buttons solid **red** (bottom-row
  red bbox x 8–374, y 685–714 in the 1280×740 capture), disabled Multijogador
  solid **blue**; hover: `r2-hover-s1.png` — Um Jogador solid **green**
  (8,914 pure-green px, bbox x 470–809, y 259–286) after a posted mouse-move
  onto it. All three states proven by pixel measurement.
- In-game HUD: `r2-c-ingame-hud-pack.png` — magenta hotbar bar bottom-center,
  cyan selection square on slot 0, yellow crosshair block center screen, red
  full hearts row (left), lime full food row (right), "Salvando…" toast
  top-right: every synthetic HUD group visibly active.
- Procedural return: proven two ways — the no-pack title (a) and, stronger,
  the runtime disable in (d) (`r2-d-title-after.png`: gray procedural title
  buttons in the same process after Done). Honest note: physically deleting
  the pack folder and relaunching was **not** separately executed this run;
  the disable path and the empty-cwd path exercise the same loader outcome.

### (d) Resource Packs page — toggle persisted, runtime reload
One process, posted clicks: title Opções… (0.090, 0.945) →
`r2-d-options-main.png` (Opções main, pack-red buttons, Dificuldade disabled
blue) → Pacotes de Recursos… (0.500, 0.6655) →
`r2-d-packs-page.png` (☑ **smokepack** checked + "smokepack synthetic task3"
description, ↑/↓ disabled blue, Abrir pasta/Cancelar/Concluído) → checkbox
(0.342, 0.497) → `r2-d-packs-unchecked.png` (checkbox now empty; buttons
still red — draft only) → Concluído (0.551, 0.568) →
`r2-d-after-reload.png` (back on Opções main with **procedural gray buttons —
reload happened in the same process, no restart**) → Concluído →
`r2-d-title-after.png` (procedural title). Temp `options.json` read from disk
after close: `"disabled_packs": ["smokepack"]`, `"pack_order": ["smokepack"]`
(rest defaults) — persisted exactly as required.

### (e) Launcher — `r2-e-launcher-list.png`, `r2-e-launcher-after-jogar.png`, `r2-e-game-from-launcher.png`
Root `launcher.exe` lists **7** versions ("7 encontrada(s)"), not 5 as the
brief expected — the brief is stale; disk holds v0.1.0…v0.7.0 (7 manifests).
v0.7.0-pack-gui selected at top; detail pane shows previous 0.6.0-generation,
exe 28203216 bytes / 28.2 MB matching the manifest, SHA-256
`B9CAB0E3…CB8F0`, tests lib 211 · bin 20 · total 231 — all matching disk.
Posted click on Jogar (0.170, 0.169): launcher status becomes
"Voxel iniciado: 0.7.0-pack-gui · perfil "default"" and the spawned game
(pid 8032, ours) opened on the title screen (procedural buttons, footer
0.7.0-pack-gui, same bottom-row defect) — screenshot taken via PrintWindow
on the child hwnd, then the child was stopped (verified gone). The
launcher-created `versions/v0.7.0-pack-gui/profiles/default/` (absent
before) was removed in cleanup.

## Step 4 — README (`README.md` updated)

- Intro: current snapshot now `v0.7.0-pack-gui`; HUD sprites + Resource
  Packs runtime reload mentioned.
- Title bullet footer: "Voxel Skeleton 0.7.0-pack-gui".
- Opções: new *Pacotes de Recursos…* flow (where it lives, draft semantics,
  ↑/↓ order, toggle effect, Concluído persists `disabled_packs`/`pack_order`
  and reloads without restart, Cancelar discards, Abrir pasta, old
  `options.json` compatibility); Principal button list updated.
- Resource packs usage: step 4 now documents the no-restart page path;
  new **Sprites de HUD (v0.7)** subsection (crosshair / hotbar+selection /
  hearts / food groups, all-or-none each, fallbacks, procedural crosshair
  when hotbar sprite suppresses the 3D pass).
- Testes: 211 lib + 20 bin = 231 (launcher 45 + 0 unchanged).
- Limitações: no click sounds; HUD armor/air/XP sprites out; `atlas.png`
  override still loads no GUI/HUD sprites (existing bullet kept).

## Cleanup verification

- All temp dirs removed: `voxel-t3-a`, `voxel-t3-b` (crashed attempt) and
  `voxel-t3r2-a/b/c` (this run) under `%TEMP%\opencode\` — 0 remaining.
- `versions/v0.7.0-pack-gui/profiles/` (created only by the launcher Jogar
  smoke; absent before) removed; v0.7 dir = exe + manifest only.
- Processes: every harness-launched pid stopped and verified `exited=True`;
  launcher child game pid 8032 stopped and verified gone. One `launcher`
  pid **11240** (started 11:52:15, after our sessions ended ~11:51, title
  "Voxel Launcher") is the operator's own instance — **not started by us,
  left running untouched**.
- Real saves untouched: no `saves/` exists at project root (absent before
  and after; game smokes used `VOXEL_WORLDS_DIR` in temp, resource-pack
  smoke used temp cwd only, synthetic sprites only — the user's real pack
  folders/zips were never read or copied).

## Concerns

1. **Title bottom-row defect:** the language·Options·Quit·accessibility row
   renders bottom-left instead of centered as a group, and the "A11y" label
   clips at its button edge (all title screenshots). Needs a menu.rs layout
   fix in a future slice — out of Task 3 scope (Step 0 only), not attempted.
2. Brief Step 3(e) expected the launcher to list five versions; it lists
   seven (v0.1…v0.7 on disk, v0.7 selected). Brief count is stale; behavior
   itself is correct.
3. `set_atlas` signature uses the imported `AtlasImage` alias instead of the
   brief's literal `crate::texture::AtlasImage` (bin-crate path does not
   exist; E0433 observed). Same type, compiles, called from the reload path.
4. Physical pack-folder removal → relaunch not separately executed; the
   runtime-disable reload (d) and empty-cwd no-pack title (a) prove the
   procedural fallback through the same loader.
