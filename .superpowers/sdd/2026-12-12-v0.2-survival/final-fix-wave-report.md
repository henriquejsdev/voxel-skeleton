# Final fix wave — game v0.2 (post whole-branch review)

Single scoped wave, 9 findings (game 1–6, launcher 7, docs 8–9) + repackage/smokes (10–11).
No git. No subagents dispatched.

## Per-finding changes

### 1. HUD/inventory sync
- `src/render.rs:27` — `HudData.tiles: [u16; 9]` → `[Option<u16>; 9]` (doc updated :21-26).
- `src/render.rs:991-1000` — icon quad pushed only `if let Some(tile)`; background quad (incl. selected shade) always drawn, unchanged.
- `src/main.rs:187` — new `hud_tiles(&Inventory) -> [Option<u16>; 9]` from slots 0..9 via `stack.block.tile(Face::North)`, `None` for empty.
- `src/main.rs:1270` — HUD built with `tiles: hud_tiles(&self.inventory)` (was `HOTBAR[i]`; `HOTBAR` import removed, `src/main.rs:13`).
- Covering test: `src/main.rs:1679` `hud_tiles_derive_from_inventory_slots` (slot0 Planks×16 ⇒ `Some(Planks.tile(North))`, slot1+ ⇒ `None`) — passed in `cargo test` (bin 8/8).
- Smoke (b) below: slot 1 shows planks icon only.

### 2. Title Continue loads most-recent world
- `src/main.rs:725-742` (`ContinueSelected`): when `screen() == Title`, takes first entry of `list_worlds(&worlds_root())` (already modified-desc, `src/save.rs:204`); if its dir differs from `self.world_dir`, `save_all()` + `switch_to_world(&most_recent.dir, None)` and return. Paused ⇒ falls through to plain resume; no worlds / same dir ⇒ current world as before.
- Evidence: code inspection + title smoke (a) shows Continuar/list; the live click-to-switch path was **not** driven (no synthetic input claimed). Dead-respawn on that path is handled inside `switch_to_world`/`load_world_from`.

### 3. Sprint FOV relative to base
- `src/main.rs:1244` — target `(self.fov_base + 10.0).min(110.0)` replacing hardcoded `SPRINT_FOV_Y_DEG = 85.0` (const removed, was `main.rs:48`); stale comments updated (`:1240-1242`, view-proj doc `:475`).
- Evidence: code inspection; full test suite green (no dedicated FOV unit test existed/added — formula is a single inline expression).

### 4. Corrupt-meta chunk quarantine
- `src/main.rs:308` — new `quarantine_chunks_if_meta_invalid(dir, meta_ok) -> bool`: no-op when `meta_ok` or no parseable chunk `.bin`s (`chunk_file_names` empty); otherwise renames `chunks/` → `chunks-corrupt-backup`, then `-2`, `-3`, … if taken; loud `eprintln!` (`WARNING: …`) on success and on rename failure. Returns whether quarantined.
- `src/main.rs:352` — called in `load_world_from` immediately after `load_meta`, **before** the `chunk_file_names` scan/load loop. `load_world_from` is the shared boot (`App::new`) and switch (`switch_to_world`) path, so both log.
- Covering test: `src/main.rs:1689` `quarantine_chunks_if_meta_invalid_renames_only_when_invalid` (temp dir): invalid+2 bins ⇒ backup preserved, `chunk_file_names` empty after; valid ⇒ untouched; backup-taken ⇒ `-2` suffix. Passed (bin 8/8).

### 5. NewWorld naming current world while dead
- `src/main.rs:715` — new shared `respawn_if_dead()` (player→spawn, fresh `Survival`, inventory kept).
- `src/main.rs:777` — `NewWorld` same-dir branch now calls it (same handling as `LoadWorld` at `:751` and Continue at `:744`) before reset/screen-clear, so no loop back to Dead.
- Evidence: code inspection (all three same-dir entry paths now share the helper); no live death/NewWorld click driven.

### 6. VOXEL_WORLD title-skip alignment
- `src/main.rs:213` — `voxel_world_env_present()` now requires `!name.is_empty() && valid_world_name(&name)`, i.e. the same validity `resolve_world_name()` (`:186-198`) applies. Invalid env ⇒ falls back to `default` **and** `start_at_title` stays true.
- Evidence: extra smoke (d) below (invalid `VOXEL_WORLD="bad name!"` ⇒ title shown) + valid-env smoke (b) still skips title.

### 7. Launcher env scrub
- `launcher/src/launch.rs:80` — `"VOXEL_WORLDS_DIR"` appended to `remove_envs` after `VOXEL_MEMORY_MB`.
- `launcher/src/launch.rs:385` — exact-list test `remove_envs_exato_e_sem_texture_dir` updated with the new entry; the test's second assertion (VOXEL_TEXTURE_DIR **not** removed) unchanged.
- Doc consistency (same pass): env lists in `README.md:205` and `launcher/README.md:171` updated.
- Evidence: launcher `cargo test` 45 lib + 0 bin green (see §10).

### 8. Root README
- `README.md:72-73` — options ranges corrected to FOV **60–100** / render **3–8** (matches `GameOptions::clamped` `src/main.rs:229-230` and the menu sliders `src/menu.rs:268-270`).
- `README.md:263-273` — new limitation lines: full-inventory mining destroys the block (logged); saves non-atomic (crash mid-autosave can corrupt chunk ⇒ regenerates, or meta ⇒ starts fresh with chunks quarantined — see `README.md:113-116`); selected hotbar slot resets to 0 on reopen (not persisted).
- `README.md:249` — typo `grampa` → `grama`.
- Consistency updates in the same pass: sprint control line now base+10°/110 (`README.md:49`), test counts 138 (`README.md:215-217`), launcher scrub list (`README.md:205`).

### 9. Snapshot manifest wording
- `versions/v0.2.0-survival/manifest.json:23` — nonsense word “pegadinha” removed; mechanics line now describes HUD/inventory sync + “troca por clique ou tecla de atalho”. Sprint mechanic updated to base+10/110 (`:21`). Regenerated hashes/bytes/tests in §10 (same schema, `previous_version` unchanged).

## 10. Tests, builds, repackage

Build envs as instructed (game `voxel-target`, launcher `voxel-launcher-target`).

- Game `cargo test`: **EXIT 0 — lib 130 passed, bin 8 passed** (6 previous + 2 new), doc-tests 0. No warnings in log.
- Launcher `cargo test` (workdir `launcher/`): **EXIT 0 — lib 45 passed, bin 0 passed**. No warnings.
- Game `cargo build --release`: EXIT 0. Copied `C:\Users\atale\voxel-target\release\voxel-skeleton.exe` → `versions/v0.2.0-survival/voxel-skeleton.exe`.
- Launcher `cargo build --release`: EXIT 0. Copied `voxel-launcher-target\release\voxel-launcher.exe` → root `launcher.exe`;
  `launcher/README.md:42-43` hash/bytes updated.
- Manifest regenerated programmatically from the copied exe (SHA-256 recomputed, bytes, tests `{lib:130, bin:8, total:138}`); verified `pegadinha` absent and `previous_version` still `0.1.0-skeleton` (`manifest.json:4,8-9,30-34`).

### Repackaged artifacts (verified by recomputing SHA-256 of both copies and targets — identical)

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `versions/v0.2.0-survival/voxel-skeleton.exe` | 27,822,271 | `67E6AB46EAA5A488DAC164EB5F9B9D37991CE19C6CD220EDE462D23979E78339` |
| `launcher.exe` (root) | 13,649,096 | `B7E8CC3AA774981429D4A48890F8FFA7333DCA3812A1026CD9A0BEF57D05FE63` |

## 11. Smokes (executed, bounded, processes killed afterwards)

Temp worlds only: `VOXEL_WORLDS_DIR=C:\Users\atale\AppData\Local\Temp\opencode\voxel-final-smoke-worlds`
(fresh `default/` + `smokeworld/` created there, each `meta.json` inspected: inventory slot 0 = `minecraft:oak_planks`×16, rest empty).
**Real `saves/` untouched** — project root has no `saves/` before or after. All `voxel-skeleton`/`voxel-launcher`
processes verified gone after each run (`tasklist` → none). Screenshots (PrintWindow captures, inspected visually)
in `.superpowers/sdd/2026-12-12-v0.2-survival/final-fix-wave-smoke/`:

- **(a) Title** — `a-title-print.png` (295,627 B; pair `a-title-screen.png`): boot with no `VOXEL_WORLD` ⇒ title over the
  temp `default` world (world list “default • seed 1337”), Continuar/Novo mundo/Opções/Sair; HUD slot 1 already shows planks, slots 2–9 empty backgrounds.
- **(b) Temp-world boot / HUD sync** — `b-play-print.png` (215,347 B): `VOXEL_WORLD=smokeworld` (fresh) ⇒ straight into play
  (no title), hearts/food HUD, and **hotbar slot 1 shows the planks icon with slots 2–9 icon-less** — the inventory-sync fix is visible.
- **(c) Launcher** — `c-launcher-versions-print.png` (72,308 B): root `launcher.exe` versions page; v0.2.0-survival selected,
  manifest SHA/bytes rendered as `67E6AB46…78339` / 27822271 and “Testes: lib 130 · bin 8 · total 138”. (The smoke created
  `versions/v0.2.0-survival/profiles/default/`; that tree was deleted afterwards, restoring manifest+exe only. `v0.1.0-skeleton/profiles` pre-existed and was left alone.)
- **(d) Extra, for finding 6** — `d-invalid-env-title-print.png`: `VOXEL_WORLD="bad name!"` ⇒ title shown (fallback), list ordered `smokeworld` then `default`.

**Honesty note:** smokes were boot-and-screenshot only. No synthetic gameplay input was sent — no mouse capture, movement,
mining/placing, menu clicks (including Continuar-switch and NewWorld-while-dead), death, or launcher “Jogar” were driven.
Findings 2, 3, 5 are therefore covered by unit tests (1, 4, 7) + code inspection + the (a)/(b)/(d) visual evidence, not live interaction.

## Files changed

- `src/render.rs`, `src/main.rs` (findings 1–6)
- `launcher/src/launch.rs` (7)
- `README.md`, `launcher/README.md`, `versions/v0.2.0-survival/manifest.json` (8, 9, 7-doc, 10)
- `versions/v0.2.0-survival/voxel-skeleton.exe`, `launcher.exe` (repackaged, 10)
- Smoke PNGs under `final-fix-wave-smoke/` (11); temp smoke worlds in `%TEMP%\opencode\voxel-final-smoke-worlds` (outside repo)

## Concerns

- Findings 2/3/5 have no live-interaction smoke (see honesty note); their logic is small and shared-path, but a reviewer wanting click-level proof should drive Continuar-from-title with two worlds of different mtimes, and NewWorld-same-name while dead, manually.
- Quarantine triggers on *parseable* chunk names (`chunk_file_names`: `<cx>_<cz>.bin`), which is exactly the set the loader would scan; stray `*.bin` files with other names neither load nor trigger quarantine.
- Title-Continue switch calls `save_all()` before switching (mirrors `LoadWorld`); if the freshly-booted background world was brand-new it is already saved at boot, so this is a harmless re-save.
