# Task 4 Report — Dureza e tempo de quebra à mão (`src/block.rs`)

## Summary
Implemented exactly the brief's additions to `Block` in `src/block.rs` (only file touched):

- `hardness(self) -> f32` — exhaustive match over all 12 variants: Grass 0.5, Dirt 0.5, Sand 0.5, Stone 1.5, Cobblestone 2.0, Planks 2.0, Log 2.0, Leaves 0.2, Glass 0.3, Bedrock −1.0, Air 0.0, Water 0.0.
- `break_ticks_hand(self) -> Option<u32>` — `None` for Air/Water/Bedrock; otherwise `ceil(hardness × 30.0) as u32` (documented in doc comment as the v0.2 hand formula).
- `break_seconds_hand(self) -> Option<f32>` — `break_ticks_hand() / 20.0`.
- `is_survival_breakable(self) -> bool` — `break_ticks_hand().is_some()`.

Plus 4 new tests in the existing `#[cfg(test)]` module: `block_hardness` (all 12 blocks),
`block_break_ticks_hand` (Dirt/Grass/Sand 15, Stone 45, Cobblestone/Planks/Log 60, Leaves 6, Glass 9; Bedrock/Air/Water `None`),
`block_break_seconds_hand` (0.75 / 2.25 / 3.0 / 0.3 / 0.45 s cases + `None` cases; compared with 1e-6 tolerance),
`block_is_survival_breakable` (true for the 9 breakable blocks, false for Bedrock/Air/Water, and consistent with `break_ticks_hand().is_some()`).

## TDD evidence
Build env (all runs):
```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
```
Workdir: `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`

1. **RED** — after adding only the tests:
   `cargo test --lib block` → FAIL (compile), 32 × E0599 `method not found`: `hardness` / `break_ticks_hand` / `break_seconds_hand` / `is_survival_breakable` not found in `block::Block`. Exit 1.
2. **First post-implementation run** — `cargo test --lib block` → FAIL in sibling code only:
   20 errors in `src/world.rs` (`dirty_chunks` / `put_chunk_bytes` not found, E0425/E0583/E0599) — a parallel agent was mid-write in `world.rs`/`save.rs`. No errors in `block.rs`. Per instructions, waited and re-ran.
3. **GREEN (block filter)** — after `Start-Sleep 30` + rerun of `cargo test --lib block` (background `sh_26cc2edaf001TjIjP3uzCSKkU1`):
   `test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 84 filtered out`
   (filter `block` also matches tests in other modules containing "block"; all 11 `block::tests` pass, including pre-existing registry tests).
4. **GREEN (full)** — final verification run capturing cargo's real exit code (piped runs report a spurious PowerShell exit 1):
   `cargo test --lib > $env:TEMP\voxel-task4-test.log 2>&1; Write-Output "CARGO_EXIT=$LASTEXITCODE"`
   → `CARGO_EXIT=0`, `test result: ok. 115 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`.

## Files changed
- `src/block.rs` only (additive): 4 new `pub` methods on `impl Block` (after `is_transparent`) + 4 new tests. No existing method, variant, id, tile, name, flag, or `HOTBAR` changed; no other file touched by this task. No git operations.

## Self-review
- Re-read the edited region: `hardness` match is exhaustive (compiler-enforced, no wildcard); `break_ticks_hand` uses an explicit `Air | Water | Bedrock => None` arm as specified.
- Values checked one-by-one against the brief table (including Bedrock −1.0 and Air/Water 0.0 hardness, which still report `None` ticks).
- Float note: `0.2f32 × 30.0` and `0.3f32 × 30.0` round to exactly `6.0`/`9.0` in f32 arithmetic, so the brief's `ceil(hardness × 30.0)` yields the specified 6/9 ticks — confirmed by the passing tests, no epsilon hack needed.
- Pre-existing registry tests (`block_ids_roundtrip`, flags, tiles, canonical names, face normals, hotbar) are untouched and passing within the full 115-test GREEN run.

## Concerns
- None for `block.rs`. Transient sibling mid-write failures in `world.rs` during parallel work resolved on wait-and-rerun; final full `--lib` suite (including siblings' `save`/`survival`/`inventory` tests present at run time) is green at 115 passed.
