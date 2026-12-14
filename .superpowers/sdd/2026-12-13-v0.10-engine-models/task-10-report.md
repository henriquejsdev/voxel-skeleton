# Task 10 — Verificação final + snapshot v0.10.0-engine + README: report

Status: DONE (partial smoke battery, honestly labelled — see per-shot verdicts).

## Suites (my own release runs, this session)

Workdir `voxel-skeleton`, `$env:PATH` prefixed with cargo+mingw, game
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`, launcher
`C:\Users\atale\voxel-launcher-target`:

- Game `cargo test --release`: **lib 278 passed, bin 44 passed** (322 total), 0 failed.
- Launcher `cargo test --release --manifest-path launcher\Cargo.toml`: **lib 45 passed**, 0 failed.
- Identical to the controller's numbers (278 + 44 / 45) — no discrepancy.
- `cargo build --release` (game): exit 0 (7 pre-existing warnings, none new).

## Snapshot `versions/v0.10.0-engine/`

- `voxel-skeleton.exe`: release build copied from
  `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`.
  **SHA-256 `AAC08D11225E2B18105534188E388FE4967DDF433BDB870F8D5720E8EEB9A344`**,
  **29,374,102 bytes**. Re-verified after copy (and again after all edits):
  `Get-FileHash` equals the manifest value, length equals manifest bytes.
- `manifest.json`: v0.9.0-gui format (same top-level shape), with
  `version: 0.10.0-engine`, `previous_version: 0.9.0-gui`,
  `snapshot_date: 2026-12-13`, real test counts (278/44/322), sha+bytes above.
  Mechanics (57 entries): 10 new v0.10 entries prepended (per-vertex AO incl.
  the both-sides-solid ×0.45 rule and quad flip; propagated sky light 0–15 +
  per-vertex light + day curve; dry/underwater fog; inventory player skin
  model pack `entity/player/*` → `skin.png` → painted fallback, wide model;
  3D block icons hotbar/inventory/cursor; entity model system
  pig/cow/sheep+wool/chicken temperate tables from the jar, exercised via F6;
  F5 perspective cycle with in-world cutout player model; F3 debug overlay
  fps/graph/XYZ/chunk/facing/biome/target/seed/time/mode/light/chunk counts;
  render distance 2..=16, default 5, cap 16 opt-in ~9–10 fps on the dev
  machine) over the cumulative v0.9 mechanics, with stale bits fixed in place:
  render-distance range 3–8 → 2–16 (default 5) in the options mechanic,
  inventory doll note superseded by the skin doll, the v0.9 container-texture
  BUG entry corrected (keys now retained in `needed_texture_keys`, see below),
  title-footer string 0.7.0 → 0.9.0-gui (still not 0.10.0-engine in code),
  "sem mobs" limitation rewritten for models/preview, roadmap container item
  replaced. JSON re-parses cleanly (`ConvertFrom-Json`); no BOM (written via
  .NET UTF8-no-BOM, unicode-escaped by ConvertTo-Json as in prior manifests).

### Render-distance default discrepancy (flag for controller)

The dispatch text said "default 10 preserved" / README "default render
distance is 10". **Shipped code says 5**: `default_render_distance() -> 5`
(`src/menu.rs:622-624`) and the T9 test asserts
`GameOptions::default().render_distance == 5` (`src/menu.rs:4973`). The
progress ledger line 39 ("default real é 10") appears to be the source of the
error. Manifest and README therefore state the accurate **default 5, cap 16**.
No code was changed in this task, so nothing to fix here — flagging only.

## Launcher discovery (v0.10.0-engine picked up)

Evidence by code path + directory listing (GUI launch optional, not done):
`launcher/src/manifest.rs:100-147` `discover_versions(root)` scans
`<root>/versions/` with `read_dir`, keeps every subdirectory whose
`manifest.json` parses (`load_manifest`), and takes exe metadata from the
binary named in the manifest. `versions/v0.10.0-engine/` now sits alongside
the other 8 snapshot dirs with a parseable `manifest.json` (verified above)
and the exe it names, so it is discovered exactly like v0.9.0-gui was.
Minor cosmetic quirk (pre-existing, not fixed — no code changes allowed):
entries sort by `snapshot_date` desc then version **string** desc, so on the
same date "0.9.0-gui" sorts before "0.10.0-engine" lexicographically
('9' > '1'). Discovery itself is unaffected.

## Visual smoke battery (temp cwd, snapshot exe)

Setup: ASCII temp copy of the snapshot exe (hash verified identical:
`AAC08D11…B9A344`) run with cwd = temp dir, `resourcepacks` junction to
`versions/v0.3.0-menus/profiles/default/resourcepacks` (26.4 pack),
`VOXEL_WORLD=t10smoke`, `VOXEL_WORLDS_DIR=<temp>\saves`, centre-click to
capture, synthetic `SendKeys`, window-rect crops via `CopyFromScreen`.
First harness attempt failed harness-side only (PS 5.1 misread the accented
project path in `Start-Process` → file-not-found); rerun from the ASCII copy
captured everything below. Game stderr/stdout empty, no panic; process killed
after capture. Screenshots kept in
`.superpowers/sdd/2026-12-13-v0.10-engine-models/smoke/` (9 PNGs).

Per-shot verdicts (honest):

- **(a) AO corner + shaded cave/under-roof: NOT captured.** Spawn is open
  plains; no cave or under-roof spot reachable without building/moving blind.
  The F5-front shot incidentally shows a dirt step/trench face, but that is
  not claimed as AO proof. AO evidence for this snapshot = the T2 unit tests
  (mesher suite incl. both-sides ×0.45 and east-face asserts) + the shaded
  faces visible in normal play shots.
- **(b) Distance fog: PARTIAL.** Horizon haze is visible in
  `t10-a-gameplay.png` / `t10-e-f3.png` at the default RD 5 (terrain fading
  into sky at the mesh edge). No RD-16 high-place fog shot in this battery
  (T9's `task9-smoke-f3-r16.png` already shows RD-16 horizon fog from this
  same tree; not re-claimed here).
- **(c) Inventory skin doll with pack: CAPTURED** — `t10-c-inventory.png`:
  wide Steve from the pack (teal shirt, blue pants, face/hair) in the doll
  rect. Fallback without pack: not captured (not run; painted fallback is
  covered by code/tests).
- **(d) Hotbar block item 3D icon: CAPTURED** — slot 0 planks ×16 in
  `t10-a-gameplay.png` (small) and clearly as a shaded cube in the inventory
  slot in `t10-c-inventory.png`.
- **(e) F3 overlay: CAPTURED** — `t10-e-f3.png`: FPS 34 (33.6 ms) + frametime
  graph, XYZ 8.50/38.00/8.50, Chunk 0 0, Bloco 8 38 8, Direção sul,
  Bioma Planície, Bloco alvo —, Seed 1337, Hora 07:52, Modo Sobrevivência,
  Dificuldade Normal, Luz (céu/bloco) 15/0 (open sky at spawn), Chunks
  (carregados/malhados) 169/121.
- **(f) F6 pig preview with pack texture: CAPTURED** — `t10-f-f6.png`: pink
  pig model centred 3 blocks ahead (rear view, mottled pack texture).
- **(g) F5 front selfie with pack skin: CAPTURED** — `t10-g-f5-front.png`:
  face visible (eyes/mouth, hair), teal shirt, blue pants, no black shells;
  `t10-g1-f5-back.png` shows the back view. (Re-proves the T11 cutout fix on
  the release snapshot binary.)

No bug was revealed by the smoke; nothing in source was changed (per task
rules). Ambient note: the Windows activation watermark ("Ativar o Windows")
is visible in the desktop session corner of the crops — machine state, not
the game.

## README.md changes (current-scope text only; historical changelog kept)

- Header: v0.10 summary paragraph added; current version →
  `v0.10.0-engine` + manifest path (v0.9/v0.8 history retained).
- Controls table: F3 / F5 / F6 rows added.
- Inventory screen bullet: skin doll (pack/`skin.png`/painted fallback) and
  container texture now effective; Video options: render distance 2–16
  (default 5, cap-16 caveat).
- Testes section: counts fixed from the stale v0.9 line (239/26/265) to
  **278 lib + 44 bin = 322** (launcher 45 unchanged), descriptions extended
  with v0.10 items.
- Scope section renamed to v0.10.0-engine with a v0.10 novelty paragraph;
  out-of-scope updated (container textures effective since v0.10; functional
  mobs still out — models/preview/player-3P only).
- Resource-packs section: container paragraph corrected (fixed in v0.10) +
  entity-skin keys paragraph; title footer now reads 0.9.0-gui.
- Limitations: container bug marked corrected-in-v0.10; new bullets for
  RD-16 weight, static entities/player, stale title footer; "Sem mobs"
  rewritten. Roadmap container item replaced. Launcher section now says
  snapshot v0.10.0-engine.

## Cleanup

- Temp world/harness dir `C:\Users\atale\AppData\Local\Temp\opencode\t10-smoke`
  deleted entirely (junction removed first with `rmdir`, then recursive
  delete); verified gone (`Test-Path` False) and the pack target
  (`versions\v0.3.0-menus\profiles\default\resourcepacks\minecraft-assets-26.4.zip`)
  intact. No `voxel-skeleton` process left running. Generator/harness scripts
  in the Temp root deleted.
- Kept (deliberately, per dispatch): the 9 smoke PNGs under
  `.superpowers/sdd/2026-12-13-v0.10-engine-models/smoke/` and this report.
- Files changed in the project tree: `versions/v0.10.0-engine/voxel-skeleton.exe`
  (new), `versions/v0.10.0-engine/manifest.json` (new), `README.md` (edits),
  plus smoke PNGs + this report under `.superpowers/sdd/…`. No source changes.

## Concerns

1. **Default render distance is 5 in shipped code**, not 10 as the dispatch
   text stated (evidence above) — manifest/README say 5. Controller may want
   to correct the ledger line 39 note.
2. Shots (a) cave/under-roof AO and (b) RD-16 fog were not captured in this
   battery (partial HONEST labels above; T9's RD-16 F3 shot exists from the
   prior task). A human pass could grab a cave mouth / high fog view cheaply.
3. Title footer still reads `0.9.0-gui` in code (noted in manifest/README
   limitations; fixing it would be a source change, out of this task).
   **Fixed in the fix wave below.**
4. Launcher same-date version ordering is lexicographic (0.9 before 0.10) —
   cosmetic, pre-existing.

## Footer fix (fix wave, same dispatch chain)

- Change: `src/menu.rs:2313-2314` — both footer painter draws (shadow +
  white) changed `"Voxel Skeleton 0.9.0-gui"` → `"Voxel Skeleton 0.10.0-engine"`.
  Nothing else in code (grep `0.9.0-gui` in `src/` now returns 0 hits).
- Tests: game `cargo test` (debug profile, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`)
  → **lib 278 passed, bin 44 passed**, exit 0. `cargo build --release` → exit 0
  (7 pre-existing warnings). Manifest counts (278/44/322) already matched.
- Repackage: new release exe copied over `versions/v0.10.0-engine/voxel-skeleton.exe`;
  **new SHA-256 `0E449613B8A06B84A45B9D2E4B2E3CBA8B1E4E7724DE1FD57D035B04663E7B8C`**,
  bytes unchanged **29,374,102**. Only the `sha256` field was edited in
  `manifest.json` (bytes value already correct); JSON re-parses and
  hash/bytes re-verified equal to the manifest.
- Smoke: new exe booted to the title screen in a temp cwd (ASCII temp copy,
  hash-identical, no `VOXEL_WORLD`), alive after ~11 s with empty stderr, no
  panic; screenshot `smoke/t10-footer-title.png` shows the bottom-left footer
  reading **"Voxel Skeleton 0.10.0-engine"**. Temp staged exe/script/dir all
  deleted; no game process left.
- Note: per the "update ONLY sha/bytes" instruction, the manifest/README
  limitation lines that mention the old footer text were left untouched.
