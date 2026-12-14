# Task 4 Report — Mesher de chunk (face culling)

Status: **DONE_WITH_CONCERNS** (concerns are documented below; none block the
mesher contract — the only red tests in a full run belong to a parallel task's
in-progress stub, see "Concerns").

## Implementation summary

Created `src/mesher.rs` and added `pub mod mesher;` to `src/lib.rs`. Nothing in
T1–T3 (`block.rs`, `world.rs`, `texture.rs`, `noise.rs`, `resourcepack.rs`) was
modified; they are consumed exactly as briefed.

Public API (verbatim per brief):

- `#[repr(C)] Vertex { pos: [f32; 3], uv: [f32; 2], shade: f32 }` with
  `Clone, Copy, Debug, Default, PartialEq`, plus manual
  `unsafe impl bytemuck::Pod / Zeroable` (24 bytes, no padding).
- `MeshData { opaque: Vec<Vertex>, transparent: Vec<Vertex> }` — non-indexed
  triangle soup, 6 vertices per emitted face.
- `build_chunk_mesh(world: &World, cx: i32, cz: i32) -> MeshData`
- `dirty_chunks_for_edit(x: i32, z: i32) -> Vec<(i32, i32)>`

### Face-table approach

`FACES: [FaceDef; 6]` (Top, Bottom, North, South, East, West — enum order)
carries, per direction, the `Face`, its shading constant, and the four
unit-cube `[0,1]^3` corners. Corners are ordered counter-clockwise as seen
from outside the face, starting at the top-left corner as seen from outside:

| Face | shade | corners (c0..c3) |
|---|---|---|
| Top (+y) | 1.0 | (0,1,0) (0,1,1) (1,1,1) (1,1,0) |
| Bottom (−y) | 0.55 | (0,0,1) (0,0,0) (1,0,0) (1,0,1) |
| North (−z) | 0.65 | (1,1,0) (1,0,0) (0,0,0) (0,1,0) |
| South (+z) | 0.65 | (0,1,1) (0,0,1) (1,0,1) (1,1,1) |
| East (+x) | 0.8 | (1,1,1) (1,0,1) (1,0,0) (1,1,0) |
| West (−x) | 0.8 | (0,1,0) (0,0,0) (0,0,1) (0,1,1) |

Each face is triangulated `(0,1,2)(0,2,3)`, so both triangles' geometric
normal points outward along `Face::normal()` (verified by a dedicated test,
see below). UV corners paired with c0..c3 are always
`(u0,v0), (u0,v1), (u1,v1), (u1,v0)` from `atlas_uv(block.tile(face))`.
For lateral faces c0/c3 are the y+1 (top) vertices and receive v0, so with
atlas v=0 at the image top the top strip of a side texture (the green band
of grass side, tile 1) stays on top — textures are upright and unmirrored
when viewed from outside. On the top face u increases east and v increases
south (north-up map orientation). Tile selection is entirely via
`Block::tile(face)`; shading is hard-coded per direction as briefed
(Top 1.0, Bottom 0.55, East/West 0.8, North/South 0.65).

### Culling / assembly

- Iterates local lx 0..16, lz 0..16, ly 0..64 → world coords
  `(cx*16+lx, ly, cz*16+lz)`; skips `Air`.
- The world is read **only** via `World::get_block` (production code: 2 call
  sites — the block itself and the neighbour at `pos + face.normal()`).
  The private chunk `HashMap` and `Chunk.data` are never touched, so a
  future server-backed world can reuse this mesher unchanged.
- Face of block `B` toward neighbour `N` is emitted iff
  `!N.is_opaque() && N != B` (coded as `continue` when
  `neighbour.is_opaque() || neighbour == block`).
- Emitted faces go to `opaque` when `B.is_opaque()`, else `transparent`
  (Glass/Water — note Leaves is opaque per T1 and lands in `opaque`).
  Water is a full cube (top at y+1), as briefed for this slice.
- `pos` is world coordinates (block metre = 1 unit), not chunk-relative.

### `dirty_chunks_for_edit`

`cx/cz` via `div_euclid(16)`, locals via `rem_euclid(16)` (correct for
negative coordinates). Result: own chunk first, then the west/east neighbour
when `lx == 0`/`lx == 15`, then north/south neighbour when `lz == 0`/`lz == 15`.
Returns `[(1,0)]` exactly for (24, 8); (16, 0) → `[(1,0), (0,0), (1,-1)]`.

## TDD evidence

All cargo commands used the mandatory prefix
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`
with workdir `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`.

### Step 1–2: RED

Wrote `src/mesher.rs` tests first (13 tests, synthetic empty chunk via
`ensure_chunk` + sweep `set_block(.., Air)`, as briefed) against a compilable
stub (correct types, empty mesh / empty dirty list), and declared the module.

```
cargo test --lib mesher
running 13 tests
test result: FAILED. 1 passed; 12 failed; 0 ignored; 0 measured; 36 filtered out
```

Failures included: single stone `left: 0, right: 36`, adjacent stones
`right: 60`, water pair `right: 60`, glass `right: 36`, surrounded block
`right: 180`, shading/UV/tile/border tests, dirty chunks `[]`.
(The 1 pass was `empty_chunk_emits_no_vertices`, trivially true for the stub.
An early version of the winding test passed vacuously on the stub; I added an
`opaque.len() == 36` assertion and re-ran RED — 12 failed / 1 passed — before
implementing.)

### Step 3–4: GREEN (mesher)

Implemented the face table above. First run: 12 passed, 1 failed — the
surrounded-block test itself was wrong (it counted individual vertices inside
the centre cube's range; neighbouring blocks share corner/edge vertices with
that range, giving 72). Fixed the test to count whole 6-vertex faces lying on
the centre block; no implementation change was needed.

```
cargo test --lib mesher
running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 36 filtered out
```

### Step 4: full suite

```
cargo test --lib
running 59 tests
test result: FAILED. 49 passed; 10 failed; 0 ignored
```

All 10 failures are `player::tests::*` (T6). `src/player.rs` did not exist
when this task started (the tree had exactly 36 tests at RED time) — it and
its `pub mod player;` line appeared mid-run from parallel T6 work
(file timestamps: `mesher.rs` 19:31, `player.rs` 19:32; its `update()` is
still an empty stub). None of the 36 pre-existing T1–T3 tests regressed, and
all 13 mesher tests pass. Excluding the unrelated parallel module:

```
cargo test --lib -- mesher block:: world:: texture:: noise:: resourcepack::
running 49 tests
test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out
```

No git commit step (per ruling: no git on this machine).

## Files changed

- `src/mesher.rs` — **created** (~480 lines: implementation + 13 tests).
- `src/lib.rs` — **modified**: added `pub mod mesher;` (line 2). (The
  `pub mod player;` line now also present was added by the parallel T6 work,
  not by this task.)

## Self-review findings

- Vertex counts match the brief: single stone 36 opaque / 0 transparent;
  two adjacent stones 60 (10 faces); single glass 36 transparent / 0 opaque;
  two adjacent water 60 transparent (water–water internal face culled via the
  `N != B` clause); empty chunk 0/0.
- Surrounded block: centre stone emits **0 faces** (whole-face count);
  six stone neighbours each emit their 5 outward faces → 180 vertices total.
  See Concerns re the brief's "0 vértices" phrasing.
- UVs: all vertices of both meshes asserted within [0,1] (chunk (0,0) and
  negative chunk (−1,−1) scenarios); lateral UV test asserts y+1 vertices
  carry v0 and y vertices carry v1 (grass side tile); per-face tile test
  asserts grass top→tile 0, bottom→tile 2, sides→tile 1 via `atlas_uv` ranges.
- No vertex outside the requested chunk: positions asserted within
  x∈[cx·16, cx·16+16], y∈[0,64], z∈[cz·16, cz·16+16] (inclusive, so a block
  at local 15 legitimately emits vertices at the +16 boundary) for both
  chunk (0,0) and (−1,−1).
- Winding: for a single stone, every face's first-triangle cross product
  dots positively (> 0.49) with the outward direction — triangles face
  outward on all six directions.
- Shading: exactly 6 verts each at 1.0 and 0.55, 12 at 0.8, 12 at 0.65.
- Cross-chunk culling: stone at x=15 (chunk 0) + stone at x=16 (chunk 1)
  → 30 verts in each chunk's mesh (shared face culled through `get_block`),
  proving neighbours are read across chunk borders and for unloaded chunks
  (Air) boundary faces still emit.
- `dirty_chunks_for_edit`: (16,0) contains (0,0) and (1,0); (24,8) == [(1,0)];
  also covered east edge (31,8) and negative corner (−1,−1).
- Production code reads the world only via `get_block` (grep-verified);
  tests use `ensure_chunk`/`set_block` only for scenario setup, as briefed.
- No warnings from the compiler in the mesher module.

## Concerns

1. **Surrounded-block "0 vértices" interpretation.** The brief's literal
   total of 0 for a surrounded block is not achievable under the briefed
   culling rule: the six surrounding opaque neighbours legitimately emit
   their outward faces (and any block at y=0/y=63 also faces Air outside
   the world's y-range). I implemented the culling rule verbatim and the
   test asserts the centre block contributes 0 faces (total 180 from the
   neighbours). Flagging in case the controller intended a different
   scenario.
2. **`dirty_chunks_for_edit` diagonals.** Only orthogonal neighbour chunks
   are returned (own chunk + per-axis border neighbours), no diagonal chunk
   at corners: the mesher never reads diagonal blocks, so a diagonal chunk's
   faces cannot change when a corner block is edited. If the controller
   prefers the conservative diagonal-inclusive variant, it is a 4-line
   change — but as briefed ("vizinhos quando lx==0||15 / lz==0||15") the
   orthogonal reading is the literal one. Ordering is own, west/east, then
   north/south.
3. **Bottom-face UV rotation.** The brief pins only lateral uprightness
   (v0 at top). The bottom face uses v decreasing south→north (upright when
   viewed from below); grass bottom is dirt (tile 2), so this is visually
   inert in this slice.
4. **Full-suite run red due to parallel work.** `cargo test --lib` currently
   fails 10 `player::tests` from the concurrently-added T6 stub
   (`src/player.rs`, not touched by this task). All 36 pre-existing tests
   plus the 13 new mesher tests pass (49/49 in the filtered run above).
