# Task 4 report — Integração mínima v0.6 (main.rs/menu.rs/resourcepack.rs)

## Compile errors found (first `cargo build`, before any edit)

Exactly 2 errors, both non-exhaustive matches in `src/menu.rs`. No errors in
`main.rs` (old inventory call sites were already migrated in v0.5) and none in
`save.rs`:

1. `error[E0004]` at `src/menu.rs:2193` — `match item` in `item_name` missing
   `Item::Coal`, `Item::RawIron`, `Item::RawCopper` and 5 more (RawGold,
   Redstone, Lapis, Diamond, Emerald).
2. `error[E0004]` at `src/menu.rs:2205` — `match block` in `block_name` missing
   `Block::Sandstone`, `Block::SnowyGrass`, `Block::Cactus` and 9 more
   (Deepslate, CoalOre, IronOre, CopperOre, GoldOre, RedstoneOre, LapisOre,
   DiamondOre, EmeraldOre).

The stale resourcepack asserts were not compile errors (runtime test failures
waiting to happen); found by grep before running tests.

## Fixes per file

- `src/menu.rs:2192 item_name` — added the 8 new `Item` arms (lines 2201–2208)
  following the existing PT/EN pattern: Carvão/Coal, Ferro bruto/Raw Iron,
  Cobre bruto/Raw Copper, Ouro bruto/Raw Gold, Redstone, Lápis-lazúli/Lapis
  Lazuli, Diamante/Diamond, Esmeralda/Emerald.
- `src/menu.rs:2212 block_name` — added the 12 new `Block` arms (lines
  2227–2238): Arenito/Sandstone, Bloco de neve/Snow Block (matches the
  `minecraft:snow_block` canonical name of `SnowyGrass`), Cacto/Cactus,
  Ardósia profunda/Deepslate, and the 8 ores as "Minério de X" / "X Ore".
  No behavior invented; icons already went through `Item::icon_tile` /
  `Block::tile` generically (inventory.rs:95, block.rs:240), untouched.
- `src/resourcepack.rs:454,480` — atlas-dimension asserts `(256, 32)` →
  `(256, 48)`; `:481` buffer length `256 * 32 * 4` → `256 * 48 * 4`.
  Test expectations only.
- `src/main.rs` — no production-code change needed: `inventory_from_saved`
  (main.rs:168) already converts exclusively via `Item::from_canonical_name`
  filtering `Block(Air)` → empty, and `current_meta` (main.rs:1591) already
  writes via `item.canonical_name()`. Both therefore handle the 8 new items
  and 12 new blocks with zero code change. Extended the existing test
  `inventory_from_saved_filters_air_and_keeps_tool_durability` (~main.rs:2815)
  with saved stacks for all 8 new items plus sandstone/snow_block/cactus/
  deepslate/coal_ore/diamond_ore/emerald_ore blocks (slots 6–20 asserted).
  Old v0.5 saves still load through the same path (asserted by the pre-existing
  stick/pickaxe/crafting_table slots and by `save::tests` old-meta defaults).
- `src/save.rs` — untouched; no compile error required any change there.

No signatures changed in inventory.rs/block.rs/texture.rs/world.rs/
survival.rs/player.rs/render.rs/crafting.rs.

## Test / build evidence

- `cargo test` (full, before smoke): **205 lib tests passed** (incl. the two
  updated resourcepack asserts and all T1–T3 suites) + **20 bin tests passed**
  (incl. the extended `inventory_from_saved` test) + 0 doc-tests; 0 failed.
  Two pre-existing dead-code warnings in menu.rs (`MenuAction::NewWorld/
  SaveWorld` never constructed, unread `MenuUiState` fields) — present
  before this task, not introduced here.
- `cargo build`: green, EXIT=0 (same 2 pre-existing warnings).

## Smoke (temp `VOXEL_WORLDS_DIR` only, debug exe `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe`)

Honest execution notes: launched via PowerShell `Start-Process` with
stdout/stderr redirected to temp files; window brought forward with
`ShowWindow`/`SetForegroundWindow`; screenshots are `CopyFromScreen` crops of
the window rect (`task-4-smokes/` next to this report). Closed via
`CloseMainWindow` (waited, `HasExited=True` both runs; PS did not surface a
numeric exit code). No in-game input was synthesized beyond entering the
world — none was required by the brief.

- (a) Title ephemeral — PASS. No `VOXEL_WORLD`, empty temp worlds dir:
  window "Voxel Skeleton" alive after 6 s, stderr empty (no panic),
  `a-title.png` (213,782 B, SHA-256 `B8B79E6F…091A`) shows VOXEL SKELETON,
  splash "Blocos e mais blocos!", Um Jogador/Multijogador over terrain.
  **0 files** in the temp worlds dir after clean close.
- (b) Direct `VOXEL_WORLD=t4smoke` fresh temp world — PASS. After 12 s the
  process was alive with title "Voxel Skeleton", stderr empty, and
  `b-ingame.png` (110,000 B, SHA-256 `C2849730…E14F28DEDC78D7`) shows
  finished loading: crosshair, 10 hearts, hunger row, hotbar with oak_planks
  in slot 1 (hotbar bottom edge clipped by the Windows taskbar, as in v0.5),
  grass terrain with a sand shore at right. The fresh world in temp had
  `meta.json` (939 B): seed 1337, survival/normal, slot 1 =
  `minecraft:oak_planks` ×16, rest empty (starter kit unchanged). Clean
  close afterwards.
- Cleanup: temp smoke container removed (`TEMP_REMOVED=True`), real `saves/`
  untouched (all runs used the temp `VOXEL_WORLDS_DIR`), **0 voxel-skeleton
  processes left**. One mishap, fixed in-run: the first screenshot pass wrote
  PNGs under a mojibake twin of the project path (PS 5.1 read the UTF-8 smoke
  script as ANSI); the PNGs were moved to `task-4-smokes/` and the stray
  tree deleted and verified gone.

## Self-review

- Scope held: only menu.rs name tables, resourcepack.rs test asserts, and a
  main.rs test were touched. No new behavior, no signature changes, no
  save.rs edit.
- The new-item/new-block save path is proven by the extended main.rs test
  plus inventory.rs canonical round-trips (already green from T2).

## Concerns

- Menu display names for the new content are new strings (PT/EN) — wording is
  mine, following existing patterns; trivially adjustable if a canonical
  glossary exists elsewhere.
- `SnowyGrass` displays as "Snow Block"/"Bloco de neve", matching its
  canonical name and snow top tile rather than a grass variant — consistent
  with T1's naming choice, flagged here in case product copy prefers
  "Grama nevada/Snowy Grass".
- Smoke (b) screenshot shows slot-1 icon clipped by the taskbar (known v0.5
  window-placement artifact); starter kit additionally proven by meta.json.
