# Final Fix-Wave Report — game v0.5.0-crafting snapshot

Scope: exactly the five review findings + repackage/verify. Build env:
`PATH` prefixed with `.cargo\bin` + `mingw64\bin`,
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`. No git, no subagents.

## Finding 1 — Tool durability visibility (`src/menu.rs`)

- `slot_response` (inventory/crafting/result cells): tool stacks no
  longer paint count text; instead `paint_durability_bar` draws a small
  bar under the icon (dark track, fill ∝ durability/max_durability,
  green→red lerp). Non-tools keep the count exactly as before.
  `src/menu.rs:2104-2107`, helper at `src/menu.rs:2132`.
- Cursor-stack painter: same treatment — tools get the bar under the
  cursor icon and no count; non-tools unchanged. `src/menu.rs:763-766`.
- Hover text (`paint_stack_hover`): tools now read
  `"<name> (durabilidade 45/59)"` / `"<name> (durability 45/59)"` via
  the existing `t()` PT/EN pattern; non-tools keep `"<name> × <count>"`.
  `src/menu.rs:~2168-2178` (label at line 2174).
- 3D HUD hotbar bar intentionally untouched (out of scope).

## Finding 2 — Full-inventory break pre-check (`src/main.rs`)

On survival break completion (`update_breaking`, `src/main.rs:1887-1925`):
drops are computed via `break_drops(block, held)` plus the leaves-apple
roll first, then simulated onto a cloned inventory (same clone-sim
pattern as craft-result delivery). If anything would leftover, progress
is reset via `reset_breaking()` and the break aborts untouched — no
`set_block`, no durability damage, no exhaustion, no apple credited —
with one log line (`inventory full: break aborted, drops did not fit
(leftover N)`, line 1904). Only when everything fits: `set_block(Air)`,
real drop adds, `damage_selected_tool()` once, `add_exhaustion(0.005)`,
apple if rolled. Creative path unchanged (instant, no drops).

## Finding 3 — Tool-switch mid-break (`src/main.rs`)

`break_target` is now keyed by `([i32; 3], Option<Item>)` — block
position + held item identity (`src/main.rs:895`). `held` is the
selected stack's `Item` (tools and blocks alike; empty slot = `None`
hand). Key construction/comparison at `src/main.rs:1875-1876`: any held
item change mid-break restarts progress/crack, so hand→pickaxe can no
longer finish a hand-started break instantly.

## Finding 4 — Cheap tests (+3 lib)

- `src/crafting.rs:346` `consume_mirrored_axe_decrements_only_mirrored_pattern_cells`:
  mirrored wooden axe with counts >1 (planks ×3/×4, sticks ×2) plus a
  count-0 cobble on the pattern's `_` cell; asserts only the mirrored
  pattern cells decrement and everything else (incl. the ghost) is
  untouched; result is a full-durability (59) wooden axe.
- `src/crafting.rs:370` `axe_vertical_flip_is_none`: upside-down axe
  (`_S`/`PS`/`PP`) returns `None`.
- `src/texture.rs:974` `compose_atlas_pack_crafting_table_top_lands_at_row1_tile16`:
  a solid-color pack `block/crafting_table_top.png` lands on every
  pixel of tile 16 via `compose_atlas`; tiles 15 and 17 stay procedural.

## Finding 5 — README alignment (`README.md`)

- Crafting delivery sentence (`README.md:203-207`): result delivery now
  described as completing existing partial stacks first (up to 64),
  then empty slots, then the cursor — matching `add_item` behavior.
- Controls break row (`README.md:61`): added the creative exception
  (instant break, no drops) in the same row.
- Follow-on consistency fix in the same doc: the "Inventário cheio ao
  minerar" limitation (`README.md:574`) previously said the broken
  block is destroyed; it now describes the new abort/keep-intact
  behavior (and the tool-switch progress reset). No other doc claims
  were changed.

## Repackage + verify (item 6)

- `cargo test` (full game): **lib 193 passed / 0 failed**, **bin 20
  passed / 0 failed**, doc-tests 0 → **total 213**, exit 0. (193 = 190
  previous + 3 new tests above.)
- `cargo build --release`: exit 0 (only the 2 pre-existing dead-code
  warnings).
- Snapshot exe recopied to `versions/v0.5.0-crafting/voxel-skeleton.exe`:
  **28,108,552 bytes**, SHA-256
  `A64C01D2FEC8D2F1FB12D3E700BAE49AB7507AE6DB77867D4E2FAA8F9D1987AF`.
- `versions/v0.5.0-crafting/manifest.json`: only `binary.sha256`,
  `binary.bytes`, and `tests` (193/20/213) updated; all other fields
  preserved. Verified by parsing the manifest back and re-hashing the
  exe: SHA and bytes match exactly.
- `README.md:470` test-count line updated to 193 + 20 = 213.

## Bounded smoke (item 7) — what actually ran

Snapshot exe, temp `VOXEL_WORLDS_DIR` + temp cwd under `%TEMP%`
(both temp containers removed afterwards; real `saves/` does not exist
in the project and was never touched; no game processes left):

- **Title run — PASS.** Launched with no `VOXEL_WORLD`, alive after
  6 s with window title "Voxel Skeleton", 0 files written to the temp
  worlds dir, clean `CloseMainWindow` exit, empty stderr.
  Screenshot: `final-fix-smokes/title.png` (478,344 B) — logo, splash
  "Cuidado com creepers!", Um Jogador/Multijogador over the ephemeral
  world. (Desktop VTuber overlay intrudes top-right; not game content.)
- **In-world + synthetic E — attempted twice, inventory did NOT open.**
  Run 1 (`VOXEL_WORLD=fixsmoke`, ~10 s wait, `AppActivate` + SendKeys
  `e`) and run 2 (world created, temp meta seeded with a worn wooden
  pickaxe 45/59 in slot 0, reopened, ~16 s wait, same key send) both
  captured the playing HUD (hearts/hunger, autosave toast) with the
  inventory still closed — the synthetic keystroke did not reach the
  game window (foreground-lock; this run had no AttachThreadInput fix).
  Those attempt screenshots were deleted rather than kept as evidence.
  **Therefore the durability bar was NOT visually verified in smoke**;
  it is verified by code inspection (shared `slot_response` painter +
  cursor painter) and the green suites only. No synthetic
  break/place/craft gameplay is claimed beyond the launches above. No
  panic or stderr output in any run.

## Cleanup

- Temp smoke containers (`%TEMP%\voxel-fixwave-smoke`,
  `%TEMP%\voxel-fixwave-smoke2`) and both smoke scripts removed
  (verified absent); temp worlds (incl. the seeded meta) gone with them.
- `voxel-skeleton` processes after smokes: 0 (`CloseMainWindow` clean
  exits; no force-kill needed).
- Real saves untouched: project `saves/` still does not exist;
  `versions/v0.5.0-crafting/` holds exactly `voxel-skeleton.exe` +
  `manifest.json`.
- Retained evidence: `final-fix-smokes/title.png` only.

## Concerns

1. Durability-bar rendering is not covered by an automated/render test
   (egui painters aren't unit-tested in this codebase) and was not
   captured in smoke (see above) — acceptance rests on code review of
   `paint_durability_bar` + the hover-text change.
2. The full-inventory pre-check intentionally does not credit the slot
   that `damage_selected_tool()` might free by breaking the tool —
   follows the brief (clone-sim of current inventory only).
3. On an aborted break the apple roll's RNG state has advanced (roll
   is computed first, per brief); retries re-roll.
