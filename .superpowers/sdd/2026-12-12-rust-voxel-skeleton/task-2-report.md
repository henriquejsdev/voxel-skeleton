# Task 2 Report — Ruído, chunks e geração de mundo

## Implementation summary

Implemented the procedural infinite world exactly to the brief's interface contract:

- **`src/noise.rs`**
  - `pub struct Noise2 { seed: u64 }` (seed field private), `Noise2::new(seed: u64)`.
  - `noise2(&self, x: f32, z: f32) -> f32`: deterministic value noise. Lattice points are
    hashed from `(seed, ix, iz)` with a SplitMix64-style finalizer (negative lattice coords
    preserve two's-complement bits via `as u32`), remapped to `[0, 1)`, bilinearly
    interpolated with smoothstep (`t*t*(3-2t)`) weights, remapped `*2-1`, clamped to
    `[-1, 1]`.
  - `fbm(&self, x: f32, z: f32, octaves: u32) -> f32`: lacunarity 2, gain 0.5, normalized
    by the sum of amplitudes, clamped to `[-1, 1]`. `octaves == 0` returns `0.0`
    (brief unspecified; avoids division by zero).

- **`src/world.rs`**
  - Constants verbatim: `CHUNK_X = 16`, `CHUNK_Y = 64`, `CHUNK_Z = 16` (`usize`),
    `SEA_LEVEL = 30` (`i32`), `DEFAULT_SEED = 1337` (`u64`).
  - `Chunk { data: Vec<u8> }` (field private; layout is internal/free per brief):
    `index(x, y, z)`, `get(x, y, z)`, `set(x, y, z, block)` over local `usize` coords,
    layout `(y * CHUNK_Z + z) * CHUNK_X + x`, mutually consistent, initialized to
    `Block::Air`; `Chunk::new()` provided (plus a `Default` impl).
  - `World::new(seed)`, `height_at(x, z) = clamp(34 + (fbm(x*0.012, z*0.012, 4) * 10.0) as i32, 4, 56)`
    (formula verbatim, single `f32` casts/multiplies).
  - `get_block` returns `Air` for unloaded chunks and for `y` outside `0..64`;
    `set_block` returns `false` in those cases. World→chunk conversion uses
    `div_euclid`/`rem_euclid` (x = east, y = up, z = south), so negative coordinates
    roundtrip correctly (verified at `(-1, *, -1)` → chunk `(-1, -1)`).
  - `ensure_chunk(cx, cz)` is idempotent (an already-loaded chunk is not regenerated,
    preserving edits); `ensure_area(cx, cz, radius)` loads the `[-radius, radius]^2`
    square and removes chunks with Chebyshev distance `> radius + 2` from `(cx, cz)`;
    `loaded(cx, cz)` reports presence. `chunks` stays private to `world.rs`.
  - Generation per column: `y=0` Bedrock; Stone up to `h-4`; Dirt up to `h-1`
    (i.e. `h-3..=h-1`); surface block at `y=h` is Grass, or Sand when
    `h <= SEA_LEVEL + 1`; when `h < SEA_LEVEL`, Water fills `h+1..=SEA_LEVEL`.
  - Trees: deterministic hash of `(x, z, seed)` (separate salted hash), ~0.8% chance
    (`value < 0.008`), margin 2 from chunk borders (local `2..=13` on both axes),
    only where the surface block is Grass, trunk height 4–5 from a second hash value,
    canopy = partial 5×5 layers (corners skipped) at `top-2`/`top-1` plus 3×3 layers
    at `top`/`top+1`. Leaves are written only into `Air` and only inside the owning
    chunk (`set_leaf` bounds-checks); the trunk is written after the canopy.

- **`src/lib.rs`**: added `pub mod noise;` and `pub mod world;` (existing `pub mod block;`
  untouched). `src/block.rs` was consumed as-is and not modified.

## TDD evidence

### RED (tests first, no production code)

Created `src/noise.rs` / `src/world.rs` containing only their `#[cfg(test)]` modules
(brief Step 1 list: same-seed determinism in separate worlds, bedrock at origin, water
at `SEA_LEVEL` in a below-sea column, `ensure_area(0,0,2)` = 25 chunks + `Air` outside,
noise/fbm range+determinism, negative-coordinate roundtrip, plus unload-rule, height
clamp, chunk consistency, constants, and tree-existence tests) and declared the modules
in `lib.rs`, then ran the mandatory command:

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; cargo test --lib
```

Failing output (expected — the API under test did not exist yet):

```
error[E0425]: cannot find value `CHUNK_X` in this scope
error[E0425]: cannot find value `SEA_LEVEL` in this scope
error[E0425]: cannot find value `DEFAULT_SEED` in this scope
error[E0433]: cannot find type `Noise2` in this scope
error[E0433]: cannot find type `Chunk` in this scope
error[E0433]: cannot find type `World` in this scope
error: could not compile `voxel_skeleton` (lib test) due to 35 previous errors
```

Why expected: this is the brief's Step 2 FAIL — tests reference `Noise2`, `World`,
`Chunk` and the constants, none of which existed. Compilation failing on the missing
API (rather than test assertions) is the correct RED state for brand-new modules.

One intermediate compile error during GREEN iteration was also fixed before the passing
run: `E0689: can't call method abs on ambiguous numeric type` in the canopy loops,
resolved by annotating the loop ranges as `i32` (`-2..=2_i32`, `-1..=1_i32`).

### GREEN

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; $ErrorActionPreference = 'Continue'; cargo test --lib; "cargo exit: $LASTEXITCODE"
```

Passing output (final run, after minor manual formatting tweaks):

```
running 19 tests
test block::tests::block_canonical_names ... ok
test block::tests::block_face_normals ... ok
test block::tests::block_grass_tiles_by_face ... ok
test block::tests::block_hotbar ... ok
test block::tests::block_tiles ... ok
test block::tests::block_ids_roundtrip ... ok
test block::tests::block_water_and_glass_flags ... ok
test noise::tests::noise2_is_deterministic_and_in_range ... ok
test world::tests::bedrock_at_origin ... ok
test world::tests::chunk_get_set_index_are_consistent ... ok
test noise::tests::fbm_is_deterministic_and_in_range ... ok
test world::tests::constants_match_brief ... ok
test world::tests::height_at_is_clamped ... ok
test world::tests::negative_coords_roundtrip_in_chunk_minus_1_minus_1 ... ok
test world::tests::ensure_area_unloads_beyond_radius_plus_two ... ok
test world::tests::ensure_area_loads_square_and_unloaded_is_air ... ok
test world::tests::water_at_sea_level_below_sea ... ok
test world::tests::same_seed_same_height_and_blocks_in_separate_worlds ... ok
test world::tests::trees_exist_in_sampled_area ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s

cargo exit: 0
```

(Note: in earlier piped PowerShell runs the harness reported exit code 1 due to
PowerShell wrapping cargo's stderr as `NativeCommandError`, even though the test result
was `ok`; the final clean run above exits 0.)

## Files changed

| File | Change |
|---|---|
| `src/noise.rs` | Created: `Noise2` with `new`/`noise2`/`fbm` + unit tests. |
| `src/world.rs` | Created: constants, `Chunk`, `World` (terrain + trees) + unit tests. |
| `src/lib.rs` | Modified: added `pub mod noise;` and `pub mod world;`. |
| `.superpowers/sdd/2026-12-12-rust-voxel-skeleton/task-2-report.md` | Created: this report. |

No other files were modified (`src/block.rs`, `Cargo.toml`, `src/main.rs` untouched).
No commit was made, per the ruling replacing Step 5 (no git on this machine).

## Self-review findings

Checked against the brief's interface list before reporting:

- [x] Signatures: `Noise2::new(seed: u64)`, `noise2(&self, f32, f32) -> f32`,
      `fbm(&self, f32, f32, u32) -> f32`; `World::new(seed)`, `height_at(i32, i32) -> i32`,
      `get_block(i32, i32, i32) -> Block`, `set_block(i32, i32, i32, Block) -> bool`,
      `ensure_chunk(i32, i32)`, `ensure_area(i32, i32, i32)`, `loaded(i32, i32) -> bool`.
      Names/types exactly as briefed; nothing from `block.rs` redefined.
- [x] Constants: `CHUNK_X/CHUNK_Y/CHUNK_Z = 16/64/16`, `SEA_LEVEL = 30`,
      `DEFAULT_SEED = 1337` (test asserts each value).
- [x] `height_at` formula verbatim with clamp `4..=56` (sampled-grid test over
      `-200..200` passes).
- [x] Unload rule: `ensure_area(0,0,1)` retains Chebyshev `<= 3 == radius+2` and drops
      Chebyshev 4 and 10 (dedicated test); `ensure_area(0,0,2)` loads exactly the
      25 chunks of `[-2, 2]^2` (dedicated test).
- [x] Negative-coordinate roundtrip: `set_block(-1, 10, -1, Stone)` after
      `ensure_chunk(-1, -1)` reads back through chunk `(-1, -1)`; `div_euclid`/
      `rem_euclid` used for all world→chunk conversion.
- [x] Generation layers: bedrock `y=0`, stone ≤ `h-4`, dirt ≤ `h-1`, grass/sand top,
      water up to `SEA_LEVEL` when `h < SEA_LEVEL` (dedicated tests).
- [x] Determinism: two separate `World`s with the same seed produce identical heights
      and blocks over a sampled multi-chunk area; noise/fbm deterministic and in
      `[-1, 1]` over a sampled grid.
- [x] Trees stay within their own chunk (margin 2 + bounds-checked leaf writes) and
      exist in a sampled `ensure_area(0,0,4)` (dedicated test finds a trunk with a
      vertical log neighbor and adjacent leaves).
- [x] Full `cargo test --lib` green: 19 passed (7 pre-existing `block` tests + 12 new),
      0 failed, no compiler warnings in the final run.

## Concerns / interpretation decisions

No blocking concerns. The following points were underspecified in the brief; the chosen
interpretation is documented here (not silent) for reviewer confirmation:

1. **Surface height `h`**: read as the y of the surface (top) block, matching
   "pedra até h-4, terra até h-1, topo grama" — Stone `1..=h-4`, Dirt `h-3..=h-1`,
   Grass/Sand at `y=h`, Water `h+1..=SEA_LEVEL` when `h < SEA_LEVEL`. The brief's
   required water assertion (`Water` at `y == SEA_LEVEL` when `height_at < SEA_LEVEL`)
   holds under this reading.
2. **Trees**: "only on Grass" is implicit (no trees on sand/under water); the canopy
   phrase "3×3×2/5×5 parcial" is implemented as two partial 5×5 layers (corners
   skipped) plus two full 3×3 layers. Exact canopy shape is not part of the
   integration contract (T4 consumes blocks via `World::get_block`).
3. **`Chunk` local API**: `index`/`get`/`set` take local `usize` coords and `data` is
   private, per the brief's "layout interno livre" — only `World` is the integration
   boundary for T4/T5/T6. `Chunk::new` (and `Default`) added as the obvious constructor.
4. **Degenerate inputs** (unspecified): `fbm(.., 0)` returns `0.0`; negative
   `ensure_area` radius is clamped to 0.
5. **`cargo fmt` unavailable**: `cargo fmt -- --check` fails with
   "'cargo-fmt.exe' is not installed for the toolchain 'stable-x86_64-pc-windows-gnu'".
   Code was formatted manually in rustfmt style; formatting could not be machine-checked.
