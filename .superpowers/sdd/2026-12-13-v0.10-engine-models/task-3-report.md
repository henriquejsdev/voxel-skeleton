# Task 3 — Motor de luz do céu propagada (`world.rs`)

## Summary

Implemented propagated sky light in `src/world.rs` only, per brief verbatim:

- `Chunk` gained `sky_light: Vec<u8>` and `block_light: Vec<u8>`, both `CHUNK_VOLUME`, zero-initialized (`Chunk::new` and the new `Chunk::from_data` load helper). Block light is reserved at 0, never propagated.
- `World::light_at(x, y, z) -> u8` (sky) and `World::block_light_at(...) -> u8` (reserved 0) are the mesher contract. Unloaded/out-of-world rule (documented on the methods): `y < 0` → 0; `y >= CHUNK_Y` → 15; unloaded chunk inside the world → 0.
- Propagation is from-scratch recompute (zero → column seed → BFS −1 through the 6 neighbours), so edits can never leave stale light; there is no incremental removal pass.
- Edit path: `set_block` marks the edited chunk + loaded adjacent chunks in a new `light_dirty` set. `apply_light_dirty()` (or `take_light_dirty()` + `recompute_light(cx, cz)` per coordinate) runs the relight. Generation (`ensure_chunk`) and load (`put_chunk_bytes`) recompute the entering chunk immediately and queue its neighbourhood for a converged region pass.
- Light is derived, never serialized: `chunk_bytes`/`put_chunk_bytes` format is unchanged; loaded chunks start zeroed and are recomputed on entry.

## Propagation design

Core worker `recompute_chunks(targets)` computes fresh arrays for a set of loaded target chunks, then assigns them:

1. **Column seeding** — per (x, z) column, walk down from `y = CHUNK_Y-1` writing 15 into every non-opaque cell (enqueued as BFS sources); the first opaque cell stores 15 as a terminal and ends the seed for that column. This is inherently per-column global (every column's blocks live in its own chunk), so open columns are 15 from the top to the surface regardless of chunk borders.
2. **Border inflow** — target border cells adjacent to a loaded non-target neighbour seed from that neighbour's stored light (non-opaque target: value−1, enqueued; opaque target: entry value, terminal). Opaque neighbours never act as sources.
3. **BFS −1** — 6-neighbour flood restricted to target chunks. Stepping into a non-opaque cell offers value−1 (re-enqueue on improvement); stepping into an opaque cell stores the entry value but never enqueues — **opaque cells receive, they do not spread** (brief semantics-verbatim). Unreached cells stay 0.

Entry points:

- `recompute_light(cx, cz)` (public): single-chunk from-scratch recompute with border inflow from currently loaded neighbours. Used at generation and load ("born lit"), and available to the integrator per drained dirty coordinate.
- `apply_light_dirty()` (public): drains `light_dirty`, expands each dirty chunk to its loaded 3×3 neighbourhood, and recomputes the union in one cross-chunk BFS (order-independent border convergence). Preferred integrator hook.
- `take_light_dirty()` (public): sorted drain of the pending set.

**Why deferred instead of synchronous in `set_block`:** the brief allows either form ("expose `take_light_dirty` ou recalcula sync… escolha a forma simples correta"). Synchronous per-edit recompute is O(chunk volume) per call, and existing mass-edit paths call `set_block` once per cell (e.g. mesher/player/raycast test helpers clear a chunk with 16 384 `set_block` calls) — that would make those paths quadratic. Deferred marking coalesces N edits into one region recompute. Consequence: after `set_block`, `light_at` over the edited neighbourhood keeps its previous values until `apply_light_dirty()` runs (documented on `set_block` and `light_at`).

**Integrator scope (not done here, per brief):** one hook in `main.rs` — call `world.apply_light_dirty()` after gameplay edits / before the mesher samples `light_at` for dirty chunks (naturally beside the existing mesh-dirty drain). T4 (mesher wiring) consumes `light_at`/`block_light_at` as-is.

Opacity uses the existing `Block::is_opaque` (Air/Glass/Water transparent; Leaves opaque, so canopies are terminals with sideways decay underneath). No new crates; BFS uses a local `VecDeque`.

## TDD evidence

Step 1 RED: added 7 tests first — `sky_light_open_column_is_15_from_top_to_surface`, `sky_light_decays_under_opaque_ceiling` (shaft 15 → edge under ceiling 14 → centre 9), `sky_light_opaque_block_does_not_propagate_behind_it`, `sky_light_edit_removing_ceiling_relights_and_replacing_restores` (open → 15, reseal → back to shaded value, no stale light), `sky_light_unloaded_chunk_and_block_light_rules`, `sky_light_derived_on_load_and_solid_chunk_does_not_spread`, `light_dirty_marks_edited_chunk_plus_loaded_adjacent_and_drains`.

Step 2 RED run (exact command below): compile failure, 32 errors — all `light_at`/`block_light_at`/`apply_light_dirty`/`take_light_dirty` not found. Confirmed FAIL.

Step 4 GREEN runs (env `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`, `$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton`):

- `cargo test --lib world` → **33 passed, 0 failed** (includes 4 pre-existing `save::` tests matched by the `world` filter; finished ~11.5 s).
- `cargo test --lib` (full suite, extra regression check) → **254 passed, 0 failed** (~14 s).
- `cargo check` → exit 0; 3 pre-existing warnings in `menu.rs`/`player.rs` (none in `world.rs`; the one new warning from the first GREEN run, an unused `mut` in a test, was fixed).

No sibling mid-write failures were hit (parallel `mesher.rs` work compiled cleanly throughout).

## Files changed

- `src/world.rs` only: `Chunk` light arrays + `Chunk::from_data`; `World.light_dirty` field; `light_at`/`block_light_at`; `recompute_light`/`take_light_dirty`/`apply_light_dirty`/`mark_light_dirty_neighborhood`/`recompute_chunks`; hooks in `set_block` (mark), `ensure_chunk` (recompute + mark), `ensure_area` (retain light_dirty on eviction), `put_chunk_bytes` (derived-on-load recompute + mark); 7 new tests + `air_world`/`build_roofed_room` helpers.

## Self-review

- Brief checklist: arrays ✓; `light_at`/`block_light_at` contract with documented unloaded rule ✓; column seeding + BFS −1 through non-opaque, opaque stores-but-doesn't-spread ✓; edit marks chunk+adjacent with full-recompute correction (no stale light, proven by reseal assertion returning to the exact shaded value) ✓; derived-on-load with zero-init arrays and recompute on entry ✓; generation bulk path does one recompute at the end, no per-cell propagation ✓.
- `set_block` failed-edit behaviour unchanged (marks nothing) — covered indirectly by existing tests (`generated_chunks_are_clean_set_block_marks_dirty_sorted`, `negative_coords_roundtrip…`) still green.
- `put_chunk_bytes` wrong-size path untouched (early return before any light work) — existing test green.
- Eviction: `ensure_area` retains both dirty sets to loaded chunks only.
- Overflow: border/coordinate math uses `wrapping_add`/`wrapping_mul` consistent with `generate_chunk`.

## Concerns

1. **Integrator hook required (expected, per brief):** `main.rs` does not yet call `apply_light_dirty()`. Until T4/integrator wires it, gameplay edits leave `light_at` stale in the edited neighbourhood by design (deferred). One line beside the existing mesh-dirty handling suffices.
2. **Brief vs plan discrepancy noted:** plan Task 3 suggested "no chunk → 0 if y<SEA else 15"; the brief (authoritative here) specifies "unloaded → 15 if `y >= CHUNK_Y` else 0", which is what was implemented and documented.
3. **Opaque entry-value semantics:** an opaque cell stores the full entry value (no −1), so a sunlit surface/wall cell reads 15. This follows the brief's "guarda o valor de entrada" and test (a) "15 from top to surface"; T4's face sampling will treat sunlit faces at full brightness. Flagged in case the integrator prefers attenuation on entry.
4. **Border convergence at generation:** `ensure_chunk` runs a single-chunk recompute (exact for generated terrain — no caves are generated; columns seed locally), with the 3×3 region pass queued for `apply_light_dirty`. A player-dug cave loaded chunk-by-chunk from a save gets its single-chunk pass on entry plus the queued region refinement.
5. **Perf:** one region recompute is O(target chunks × volume) with small constants; full lib suite runtime stayed ~14 s (was comparable pre-change), so generation-time recompute adds no measurable regression.

## Fix round 1

Tests + doc comments only in `src/world.rs`; no propagation logic changed.

1. **Two-chunk exact-value test** — new `sky_light_crosses_chunk_border_and_opaque_wall_blocks_it` (`src/world.rs:1809`): all-Air chunks (0,0)+(1,0); floor y=28 / ceiling y=30 over x=0..=22, z=2..=13 with the ceiling cell at x=16 omitted (open shaft in chunk (1,0)); interior layer y=29. After `apply_light_dirty()` asserts exact decayed values computed from the shaft cell (16,29,8)=15: border cell (15,29,8) in chunk (0,0), 1 step → **14**; deep cell (11,29,8), 5 steps → **10** (the around-slab-edge path via seeded (x,29,14) reaches both at 15−6=9, so the shaft values dominate and these pin real cross-border inflow/BFS, not a local seed). Then plugs the shaft with an opaque wall (16,29,z), z=2..=13: wall cell stores entry **15**, border and deep cells fall back to the around-edge path only → **9** each (through-opaque spread would keep 14/10). Note: initial expected post-wall value was written as 8 (7 steps from z=1); the run caught it — correct shortest around-edge path is 6 steps from z=14 → 9, and the asserts/comments were corrected to 9.
2. **Exact behind-pillar values** — `sky_light_opaque_block_does_not_propagate_behind_it` (`src/world.rs:1779`) strengthened from inequalities to exact asserts, verified independently from the setup (shaft = whole seeded line x=2, z=2..=13 at y=29, value 15): source (3,29,8) = 1 step → **14**; pillar (6,29,8) stores best entry from (5,29,8) → **12**; behind (7,29,8): shortest path around the pillar from the shaft line is Manhattan |7−2|+|8−7| = 6 steps (via row z=7) → 15−6 = **9**, matching the reviewer's computed 9. A spread-through-opaque implementation would give ≥ pillar−1 = 11, so exact 9 discriminates where inequalities did not.
3. **Doc warning** — `take_light_dirty` doc (`src/world.rs:440`) now states explicitly that take + one-pass `recompute_light` loop is NOT convergent as a sole integrator hook (each single-chunk pass seeds border inflow from neighbours' stored values, so order decides freshness) and that `apply_light_dirty()` is the required call before meshing; `recompute_light` doc (`src/world.rs:421`) adjusted likewise — repositioned as the generation/load birth pass, with the per-coordinate-driver suggestion removed.

Test output: first run hit a sibling file lock at link (`Permission denied` on the test exe while another agent held it), waited ~20 s and reran; that run failed only the new border test on the 8-vs-9 expectation above (assert `left: 9, right: 8` at `src/world.rs:1849`), fixed as described. Final run of the prescribed command (env as in the original report, workdir `voxel-skeleton`): `cargo test --lib world` → **34 passed; 0 failed** (222 filtered out, ~10.1 s, EXIT=0).
