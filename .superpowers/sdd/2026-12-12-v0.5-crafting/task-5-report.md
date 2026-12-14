# Task 5 Report — Verificação final + snapshot v0.5.0-crafting + README

## Step 0 — Stale atlas-dimension asserts (done, source scope only)

In `src/resourcepack.rs`, the two compose tests from before the atlas grew
(T2: 256×16 → 256×32, 32 tiles):

- L454 `compose_uses_pack_texture_and_keeps_procedural_elsewhere`:
  `(atlas.width, atlas.height), (256, 16)` → `(256, 32)`
- L480 `compose_handles_32x32_square_and_animated_strip`:
  `(atlas.width, atlas.height), (256, 16)` → `(256, 32)`

One adjacent line **in the same second test** also hard-coded the old
height and had to move with it, or that test cannot pass: L481
`atlas.rgba.len(), 256 * 16 * 4` → `256 * 32 * 4` (the T4 report's
follow-up note anticipated exactly this pair of expectations). No
behavior changed; no other source file was touched in this task.

## Step 1 — Full tests + release build (done, all green)

Build envs as briefed (game `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`,
launcher `C:\Users\atale\voxel-launcher-target`, PATH prefixed with
`.cargo\bin` + `mingw64\bin`):

- Game `cargo test` (workdir root): **lib 190 passed / 0 failed**,
  **bin 20 passed / 0 failed**, doc-tests 0 → **total 210**. First
  invocation's shell wrapper reported exit 1 only because PowerShell
  wrapped cargo's stderr (the two pre-existing dead-code warnings) as a
  NativeCommandError while every test still printed `ok`; a filtered
  re-run confirmed the real result: `test result: ok` ×3 and `EXIT=0`.
- Launcher `cargo test` (workdir `launcher/`): **lib 45 passed / 0
  failed**, bin 0, doc-tests 0, `EXIT=0`.
- Game `cargo build --release`: **EXIT=0** in 32.79 s, only the 2
  pre-existing warnings (`NewWorld`/`SaveWorld` never constructed;
  `fov`/`render_distance`/`sensitivity` never read).
  Release exe: `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`,
  **28,107,850 bytes**, SHA-256
  `55224D0D5662B7C0243F4A4A6E27143B1ABEF8AE69F457E8FD89682D168D91B5`.

## Step 3 (done before smokes, per job order) — Snapshot v0.5.0-crafting

- Created `versions/v0.5.0-crafting/voxel-skeleton.exe` (copy of the
  release exe; hash re-verified identical to the release artifact:
  28,107,850 bytes, SHA-256 `55224D0D…D91B5`).
- Created `versions/v0.5.0-crafting/manifest.json` (14,544 bytes) in the
  v0.4 schema: `previous_version: "0.4.0-classic-ui"`, snapshot_date
  2026-12-13, real counts (`lib 190 / bin 20 / total 210`), SHA-256 +
  bytes above, mechanics updated for the crafting slice (7 recipes,
  2×2/3×3 grids + cursor semantics, tool divisor/speed/durability,
  per-block drops incl. 0,5% apple, eating, crafting table block,
  item model + persisted durability, 256×32 atlas / 32 tiles), scope
  notes (launcher suite 45+0 green), limitations updated (no
  furnace/ingots, no recipe book, no shift-craft, glass drops nothing,
  death keeps inventory, homeless cursor/grid leftover stays in memory)
  and roadmap pruned.
- Manifest validated by parsing it back (`ConvertFrom-Json`): version /
  previous_version / counts / SHA / bytes all read back as written, and
  the executable hash matches the manifest value exactly.

## Step 2 — Smokes (temp `VOXEL_WORLDS_DIR`, snapshot exe, screenshots)

All smokes ran the **snapshot** exe from
`versions/v0.5.0-crafting/voxel-skeleton.exe` with cwd and
`VOXEL_WORLDS_DIR` inside a temp container
(`%TEMP%\voxel-t5-smoke`, removed at cleanup). Synthetic input was
Win32 (`keybd_event` / `mouse_event` / `SetCursorPos`) with an
AttachThreadInput + Alt-tap foreground fix (plain `SetForegroundWindow`
was blocked by the foreground lock — the first title screenshot caught
the app behind the game; after the fix `fg_match=True` on every shot).
Screenshots live in `task-5-smokes/` next to this report. Note: a
desktop VTuber overlay (top-right) and the "Ativar o Windows"
watermark (bottom-right) intrude into the captures — desktop overlays,
not game content.

- **(a) Title ephemeral — PASS.** Launched with an empty temp worlds
  dir and no `VOXEL_WORLD`: window `Voxel Skeleton`, still alive after
  8 s, **0 files** in the temp worlds dir (and 0 anywhere in the temp
  container) before and after a clean `CloseMainWindow` (exit 0).
  `a-title.png` (458,513 B, sha256 `5BE90A7B…AA62A`): VOXEL SKELETON
  logo, yellow splash "Cuidado com creepers!", Um Jogador /
  Multijogador buttons over the ephemeral 3D world.
- **(b) In-game HUD + starter kit — PASS.** `VOXEL_WORLD=t5smoke` in a
  fresh temp dir (Survival, seed 1337 from the create path): by the
  first screenshot (~6 s) loading was already done and the world was
  playable. `b-game-hud-captured.png` (380,527 B, `312AFC67…B1C2D107A347`):
  crosshair centered, 10 hearts bottom-left, hunger icons
  bottom-right, "Salvando…" autosave toast top-right, and the planks
  icon in hotbar slot 1 (the hotbar row's bottom edge is clipped by
  the Windows taskbar at this window placement — slot 1's icon and
  count area are visible, and the kit is also proven by meta below).
  The autosaved `meta.json` showed slot 1 = `minecraft:oak_planks` ×16,
  everything else empty, survival/normal.
- **(c) Inventory E + synthetic stick crafting — PASS (full craft).**
  Synthetic `E` opened the inventory: `c-inventory-e.png` (375,641 B,
  `96F20107…F53F5BCCC2E5F921E`) shows "Inventário", the **Fabricar 2×2**
  grid + result slot, the 36 slots, and tábuas ×16 in slot 1. Then,
  with clicks at the measured cell centers (fractions of the window):
  right-click tábuas slot (pick 1) → left-click craft cell A →
  right-click tábuas slot → left-click craft cell B (below A) →
  left-click result. `craft-4-place2.png` (397,131 B, `8FC4B0C8…024731F8C5DB8A`)
  shows both grid cells holding 1 tábua each, tábuas ×14 in the hotbar,
  and the result slot showing **4 gravetos**; `craft-5-result.png`
  (378,243 B, `2B2EFEBB…05521A9CCACDDBF14E64DD05CF35`) after the result
  click shows the grid consumed/empty and **graveto ×4 in slot 2**.
  Meta after clean close confirmed the same: tábuas 16→14,
  `minecraft:stick` ×4 (durability null) in slot 2.
- **(d) Persistence — PASS.** In the first game run the process was
  force-killed only **after** the autosave `meta.json` existed
  (tábuas ×16 kit); after the craft run's clean close the meta carried
  the sticks; a reopen run (`d-reopen-inventory.png`, 380,677 B,
  `87D262CA…06ED`) came back with tábuas ×14 + graveto ×4 in the
  inventory and closed cleanly (exit 0), no panic. Final temp meta at
  cleanup check: 1,027 bytes, SHA-256
  `C42C2F61…F6F6F06ED` (hash prefix as recorded):
  `C42C2F61069EB4F0A6B54673687FFA9752AE3D576FFF7A457ADF88A7CF6315E8`.
- **(e) Launcher discovery (extra, snapshot-first) — PASS as manifest
  discovery.** A temp copy of the root `launcher.exe` next to temp
  `versions/` folders holding only the five `manifest.json`s listed
  **5 encontradas**, selected `0.5.0-crafting`, and showed its details
  (versão anterior 0.4.0-classic-ui, SHA-256
  `55224D0D…`, testes lib 190 · bin 20 · total 210, mechanics list):
  `e-launcher-list.png` (80,877 B, `6946AC9D…BF00`). Honest limits:
  "exe ausente" flags are expected in that temp copy (only manifests
  were copied — binary presence/discovery of the actual exe was proven
  by running the snapshot exe directly in (a)–(d)); the launcher
  auto-created a `default` profile inside the **temp** copy only. The
  user's already-running root launcher (PID 12756, started 08:41,
  before this session's builds) was not touched.

**Not claimed:** gameplay-input smokes beyond the above were **not**
executed — no synthetic break/place/eat/table-open was driven, so
tool-aware break times, drops per block, durability wear, apple
eating, normal placement consumption and the 3×3 table mode are
covered by the unit suites (190 lib + 20 bin) and code review, not by
these smokes. No smoke defect was found in what was executed.

## Step 4 — README updates (done)

`README.md` (game root) updated: intro + snapshot pointer to
`v0.5.0-crafting`; controls table (tool-aware breaking + drops,
placement rules incl. tool/apple-selected and table-open, eating row,
cursor-aware hotkeys); starter-kit paragraph; Inventário tela bullet
(2×2/3×3, cursor semantics, result delivery, return-to-inventory);
survival-loop "no food" paragraph replaced with apple eating; **new
"Crafting, ferramentas e comida (v0.5)" section** — grids/cursor rules,
7-recipe table, tool speed/correct-tool/durability (59/131, persisted),
per-block drops table incl. pickaxe-only stone/cobble rule, glass
drops nothing, leaves 0,5% apple, crafting-table block, eating
(+4 fome / +2,4 saturação, 1,6 s, cancel conditions); Creative-mode
notes (no drops/tool wear, palette vs tool/apple placement); meta.json
stack shape (`{block, count, durability}`, old-save defaults);
resource-pack section (32-tile 256×32 atlas, new tile rows 13–21 for
items/table faces, 22–31 reserved, override resize to 256×32);
launcher note (v0.5); test counts (190 + 20 = 210; launcher 45 + 0);
Escopo/Limitações/Roadmap rewritten for v0.5 (limitations: no
furnace/ingots/recipe book/shift-craft/other gear, glass no-drop,
death keeps inventory, cursor/grid homeless-leftover note, updated
break-time formula).

## Step 5 — Cleanup verification (done)

- Temp container `%TEMP%\voxel-t5-smoke` and the smoke script
  (`%TEMP%\opencode\voxel-t5.ps1`) **removed** (verified absent).
- Processes: every process spawned by these smokes exited — title /
  craft / reopen / launcher runs closed cleanly (exit 0); the two
  game-mode runs were killed only after the autosaved meta existed,
  per brief (d). Final check: **voxel-skeleton processes = 0**. The
  one remaining `launcher` process (PID 12756, started 13/12/2026
  08:41, i.e. before this task's release build at 09:39) is the
  operator's pre-existing root launcher instance and was deliberately
  left untouched — it is not a leftover of these smokes (our launcher
  smoke used a temp copy, PID 10024, closed cleanly).
- Real saves untouched: `voxel-skeleton/saves/` did not exist before
  the task and still does not; `versions/v0.5.0-crafting/` contains
  exactly `voxel-skeleton.exe` + `manifest.json` (no `saves/`, no
  `profiles/` created by any smoke).
- Screenshot evidence retained in `task-5-smokes/` (14 PNGs with the
  sizes/hashes recorded above and in the session log).

## Concerns

1. Step 0 touched one line beyond the two named tuple asserts
   (`256 * 16 * 4` → `256 * 32 * 4` byte-length in the second compose
   test) — required for that test to pass at the new atlas size, and
   anticipated by the T4 follow-up note; flagged for the reviewer.
2. HUD screenshot hotbar is clipped by the Windows taskbar (window
   placement at 0,0 with a 759 px-tall window); slot 1 + hearts/hunger
   are visible and the kit is independently proven by the autosaved
   meta and the inventory shots.
3. Break/place/eat/table gameplay was not synthetic-smoked (see
   "Not claimed"); matcher/tool/eat logic rests on the green unit
   suites plus the one end-to-end synthetic craft above.
4. No smoke defect found in executed paths; nothing in this task
   required a source change beyond Step 0.
