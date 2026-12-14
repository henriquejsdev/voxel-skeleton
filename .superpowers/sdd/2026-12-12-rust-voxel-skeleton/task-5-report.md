# Task 5 Report — Raycast voxel (DDA)

## Implementation summary

Created `src/raycast.rs` with the exact brief interface:

- `pub struct RayHit { pub block: [i32; 3], pub normal: [i32; 3], pub dist: f32 }`
  (additionally `#[derive(Clone, Copy, Debug, PartialEq)]`).
- `pub fn raycast(world: &World, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<RayHit>`
  implementing Amanatides & Woo voxel traversal:
  - Origin cell is `floor(origin)` per axis (correct for negative coordinates).
  - The initial cell is tested first: if hittable, returns it with
    `normal == [0, 0, 0]` and `dist == 0.0`.
  - A block is hittable iff it is neither `Air` nor `Water` (Water is passed
    through, including when it occupies the origin cell).
  - Per-axis `t_max` (first boundary parameter) and `delta` (`1/|dir|`,
    infinite for a zero component) are advanced smallest-first; ties resolve
    x, then y, then z. On crossing an axis boundary, `normal` is the opposite
    of the step on that axis and `dist` is the traversal parameter `t`.
  - `max_dist` cutoff: a crossing with `t > max_dist` returns `None`;
    `t == max_dist` still hits. Negative `max_dist` also yields `None`.
  - Zero direction (`dir == [0, 0, 0]`) returns `None` before any traversal.
    Non-finite `dir`/`origin` components also return `None` (defensive guard;
    the caller passes finite, normalized directions, so `dist` is Euclidean
    distance in normal use).
- Tests use the brief's synthetic-world helper: `ensure_chunk(0, 0)` (and
  `ensure_chunk(-1, -1)` for the negative-coordinate test), sweep every cell
  to `Air` via `set_block`, then place targets. 11 tests cover: +X hit at
  distance 2.5 with `normal == [-1, 0, 0]`; sky miss; beyond-`max_dist` miss
  (plus exact-`max_dist` hit); diagonal (45° in XZ from `(2.5, 10.5, 2.8)`)
  entering the target at `(4, 10, 4)` through its west face at
  `z = 4.3`, `dist = 1.5·√2`; Water in path not blocking; zero-dir guard
  (including inside a solid); initial-cell hit (`normal [0,0,0]`, `dist 0`);
  initial Water cell ignored; −X hit (east face); −Y hit (top face);
  negative-coordinate hit.

Modified `src/lib.rs` with the single line `pub mod raycast;` (re-read the
file immediately before the targeted edit; no other lines touched).

All cargo commands used the mandatory prefix:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`
run from `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`.

## TDD evidence

### RED — stub returning `None` + full test suite

Command: `cargo test --lib raycast` (exit code 1, as expected)

```
running 11 tests
test raycast::tests::downward_ray_hits_top_face ... FAILED
test raycast::tests::hits_block_along_positive_x_with_west_normal ... FAILED
test raycast::tests::diagonal_ray_hits_expected_west_face ... FAILED
test raycast::tests::initial_cell_hit_has_zero_normal_and_dist ... FAILED
test raycast::tests::hits_block_at_negative_coordinates ... FAILED
test raycast::tests::initial_water_cell_is_ignored ... FAILED
test raycast::tests::misses_to_sky_when_no_block ... ok
test raycast::tests::negative_x_ray_hits_east_face ... FAILED
test raycast::tests::target_beyond_max_dist_returns_none ... FAILED
test raycast::tests::zero_direction_returns_none ... ok
test raycast::tests::water_in_path_does_not_block ... FAILED
test result: FAILED. 2 passed; 9 failed; 0 ignored; 0 measured; 59 filtered out
```

(The 2 passing tests are the `None`-expecting cases the stub trivially
satisfies.)

### GREEN — after implementing the DDA

Command: `cargo test --lib raycast`

```
running 11 tests
test raycast::tests::downward_ray_hits_top_face ... ok
test raycast::tests::diagonal_ray_hits_expected_west_face ... ok
test raycast::tests::hits_block_along_positive_x_with_west_normal ... ok
test raycast::tests::initial_cell_hit_has_zero_normal_and_dist ... ok
test raycast::tests::initial_water_cell_is_ignored ... ok
test raycast::tests::hits_block_at_negative_coordinates ... ok
test raycast::tests::target_beyond_max_dist_returns_none ... ok
test raycast::tests::misses_to_sky_when_no_block ... ok
test raycast::tests::negative_x_ray_hits_east_face ... ok
test raycast::tests::water_in_path_does_not_block ... ok
test raycast::tests::zero_direction_returns_none ... ok
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out
```

### Regression — full library suite

Command: `cargo test --lib` — **70 passed; 0 failed** (block, mesher, noise,
texture, resourcepack, world, raycast — and the parallel T6 `player` tests,
which had landed green by the time of this run). No previously-green module
regressed.

Note: `rustfmt --check src\raycast.rs` could not be run — rustfmt is not
installed for the `stable-x86_64-pc-windows-gnu` toolchain in this
environment. Style follows the surrounding modules manually.

## Files changed

- Created: `src/raycast.rs` (implementation + `#[cfg(test)]` suite).
- Modified: `src/lib.rs` — one added line, `pub mod raycast;`.
- No changes to T1/T2/T3/T4 files; no other files touched.

## Self-review vs interface list

- `RayHit` fields/types/order exactly as briefed; `block` is the hit cell,
  `normal` is opposite-step on the crossed axis (or `[0,0,0]` for the initial
  cell), `dist` is traversal `t`. ✔ Placement contract `block + normal` works
  for T7 for every non-initial hit.
- Signature exactly as briefed (`&World`, `[f32;3]`, `[f32;3]`, `f32` →
  `Option<RayHit>`). ✔
- Air and Water ignored, everything else hittable. ✔
- Zero-dir ⇒ `None`. ✔ (Checked before the initial cell — see Concerns.)
- Initial cell tested first with `normal [0,0,0]`, `dist 0`. ✔
- `max_dist` cutoff on `t`, inclusive at equality. ✔
- Diagonal expectation derived independently from ray geometry (entry point
  on the west face at `z = 4.3`, inside the target's z-range), not from the
  implementation's output. ✔
- Negative coordinates handled via `floor()` (tested, would fail under
  truncation). ✔
- `lib.rs` edit was a single targeted line after re-reading; final file
  re-verified intact alongside T6's `pub mod player;`. ✔

## Concerns

1. **Zero-dir vs initial-cell precedence (interpretation):** the brief states
   both "`dir` zero ⇒ `None`" and "the initial cell is tested first". I
   implemented the zero-dir guard first, so a zero direction with the origin
   inside a solid returns `None`, not the initial-cell hit. A test pins this
   reading. If T7/tests expect the opposite precedence, this is a one-line
   reorder — flagging for the integrator.
2. **Tie-breaking unspecified:** when `t_max` values are exactly equal
   (ray through a voxel edge/corner), axes resolve x → y → z. The brief does
   not specify this case; the diagonal test deliberately avoids ties.
3. **Non-finite guards** (NaN/inf in `dir` or `origin` ⇒ `None`) go slightly
   beyond the brief but cannot affect spec-conforming callers; without them
   a NaN direction would loop forever. Note `max_dist = f32::INFINITY` is
   left functional: a finite target within reach still hits, but an empty
   infinite ray would traverse forever — inherent to DDA with unbounded
   reach; T7 is expected to pass a finite block reach.
4. No git commit (per ruling, replaced by this report).
