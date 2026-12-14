# Task 2 report — AO por vértice (src/mesher.rs)

## Summary

Per-vertex ambient occlusion implemented in `src/mesher.rs` only:

- New `ao_multiplier(world, block_pos, normal, corner)` helper: for one face
  corner, looks at the 3 cells in the layer across the face
  (`block_pos + normal`), offset along each tangent axis signed by the
  corner (side A, side B) and along both tangents (diagonal AB), counted
  via the existing `World::get_block` API (`is_opaque()` occludes;
  air/glass/water do not).
- In `emit_elements`, opaque blocks now emit
  `shade = face_shade(direction) * ao(corner)` per vertex; non-opaque
  blocks (glass, water) keep AO = 1.0 (plain face shade, unchanged mesh).
  Model elements go through the same path, so element faces of opaque
  blocks get the same AO; neighbours come only from the world, so elements
  of the same block never shade each other.
- Diagonal flip: legacy 0–2 diagonal kept when
  `ao[0]+ao[2] >= ao[1]+ao[3]`; otherwise the quad is triangulated across
  the 1–3 diagonal as `(0,1,3),(1,2,3)`. Emission (culling, cullface,
  vertex counts) untouched — only shade values and, where the flip fires,
  triangle order changed.
- 7 new tests in the mesher test module covering brief items (a)–(d),
  the flip (keep and flip branches), transparent blocks, opaque-only
  occluders, and model-element faces.

## AO table used (documented in code)

Multiplier by occluder count among {side A, side B, diagonal AB}:

| occluders | level | multiplier |
|---|---|---|
| 3 | 0 | ×0.45 |
| 2 (A+B, or AB+one side) | 1 | ×0.65 |
| 1 | 2 | ×0.8 |
| 0 | 3 | ×1.0 |

This is the brief's count table implemented literally (see Concerns on
the vanilla both-sides special case).

## TDD evidence

Build env for every command:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton`.

1. RED — tests added first, then
   `cargo test --lib mesher`:
   22 passed, 4 failed (`ao_corner_darkens_only_touching_vertex`,
   `ao_tunnel_corner_reaches_minimum`,
   `ao_flips_diagonal_when_alternate_pair_is_brighter`,
   `ao_applies_to_model_element_faces_of_opaque_block`), all on shade
   value asserts (left 1.0 vs expected darkened). Legacy suite intact.
2. Implementation as above. Two follow-up failures were errors in my new
   flip-test geometry (a shared occluder cell touches two corners of the
   same face edge — west cell touches NW+SW corners, north cell touches
   NW+NE) — expectations corrected with comments; implementation
   unchanged. Intermediate results: 25 passed / 1 failed (flip test) twice.
3. Sibling mid-write failure: one rerun failed to compile `src/world.rs`
   (T3's tests referenced `light_at`/`apply_light_dirty` before the
   methods landed). Waited 50 s, confirmed `pub fn light_at` present via
   grep, reran per instructions. No `world.rs` changes by me.
4. GREEN — final clean run `cargo test --lib mesher`:
   **26 passed; 0 failed** (19 legacy + 7 new AO tests). One pre-existing
   sibling warning (`unused_mut` in a `world.rs` test) is unrelated.

Legacy shade asserts updated: **none**. `shading_matches_face_direction`,
`lateral_faces_have_upright_uvs_v0_at_top` and
`grass_tiles_are_selected_per_face` pass unmodified because an isolated
block has AO = 1.0 at every corner and a tie keeps the legacy diagonal,
so legacy output is byte-identical there.

## Files changed

- `src/mesher.rs` (only file touched): `ao_multiplier` helper, AO +
  flip in `emit_elements`, doc comments, 7 new tests.
- This report.

No changes to `world.rs`, `block.rs`, `texture.rs`, `model.rs`,
`render.rs`, `main.rs`, `menu.rs`, `player.rs`, `resourcepack.rs`,
`lib.rs`, `Cargo.toml`.

## Self-review

- Corner geometry verified by hand for top, east (and by axis-generic
  construction, all six faces): side cells are the cells adjacent to the
  across-face base cell along each tangent; signs from unit-cube corner
  coordinates (≥0.5 → +1). Quina/tunnel tests pin exact values per corner.
- Flip branch verified by triangle position sets `{c0,c1,c3}` +
  `{c1,c2,c3}`; keep branch verified in the quina test
  (`{c0,c1,c2}` + `{c0,c2,c3}`). Winding stays outward in both branches
  (legacy `triangles_wind_outward_from_block_centre` passes; flipped
  triangles reuse CCW corner order).
- Transparent path: glass test asserts top shades stay 1.0 under tunnel
  occluders; water shares the same `!is_opaque` branch.
- Glass-as-occluder test asserts transparent cells never darken.
- Counts: isolated block stays 36 vertices; all legacy count tests pass.

## Concerns

1. **Tie handling (interpretation):** the brief says keep the diagonal
   when `ao(v0)+ao(v2) > ao(v1)+ao(v3)`, "senão inverte" (otherwise
   flip). I implemented `>=` (keep on tie) so the mandated
   "mesher suite intact except shade asserts" holds — a literal
   flip-on-tie would also break the legacy UV-order asserts
   (`uv_rotation_90_permutates_face_corners`, `uv_subrect_maps_into_tile`
   read `opaque[2]`), which are not shade asserts. Strict `>` governs
   every unequal case exactly as briefed; on a tie both diagonals
   interpolate the same total brightness. Flagging in case the reviewer
   prefers the literal reading.
2. **Count table vs vanilla both-sides rule:** vanilla Java forces
   AO level 0 when both side neighbours are opaque (regardless of the
   diagonal). The brief explicitly groups "A+B" with the other
   2-occluder cases at ×0.65, so I implemented the brief's count table
   literally and documented it in code. If Java-faithful both-sides
   handling is wanted later, it is a one-line change in `ao_multiplier`
   (both sides opaque → 0.45) plus the quina test expectation.
3. Partial elements (e.g. cactus arms, half slabs) receive AO from the
   block's unit-cube corner signs, not sub-element positions — this is
   the brief's "same way as blocks" reading; neighbours are world cells
   only, so same-block elements never self-shade.
4. AO at chunk borders reads neighbouring cells through
   `World::get_block` exactly like culling does; unloaded neighbour
   chunks read as non-opaque (same behaviour as face culling today).

## Fix round 1 — vanilla both-sides rule

Reviewer fix applied (resolves Concern 2 above; superseded): when both
side cells of a corner are opaque, AO is level 0 (×0.45) regardless of
the diagonal. Otherwise the existing count table applies
(3→0.45 / 2→0.65 / 1→0.8 / 0→1.0).

### Changes (src/mesher.rs only)

- `src/mesher.rs:78-81` — doc table now states the both-sides rule
  before the count table.
- `src/mesher.rs:109-117` — `ao_multiplier` tracks side A/B solidity
  separately (`side_a`, `side_b`); `if side_a && side_b { return 0.45; }`
  before the diagonal lookup; count fallthrough unchanged. Emission,
  culling, counts untouched.
- `src/mesher.rs:1017-1020` (approx., test-module comment) — AO table
  comment updated with the rule.
- `src/mesher.rs:1089` — quina test
  `ao_corner_darkens_only_touching_vertex` updated (below).
- `src/mesher.rs:1139` — flip test geometry narrowed (below).
- `src/mesher.rs:1043` — new `east_face_of` test helper.
- `src/mesher.rs:1170` — new test `ao_both_sides_rule_on_east_face`.

### Recomputed expectations (from geometry, pre-implementation)

Quina (top face of stone at (8,32,8); occluders east (9,33,8) and
south (8,33,9) in the layer above; diagonal (9,33,9) empty):
c0 NW sides W/N empty → 1.0; c1 SW south side only → 0.8;
c2 SE **both sides solid → 0.45** (was 0.65 by count);
c3 NE east side only → 0.8.
Sums: ao(c0)+ao(c2) = 1.45 < ao(c1)+ao(c3) = 1.60 → diagonal now
**flips** to c1–c3 (was kept): triangles {c0,c1,c3} and {c1,c2,c3}.

Flip test: the old geometry put occluders on both sides of NE c3
(east+north), which under the new rule makes ao(c3)=0.45 and the sums
tie at 1.25 vs 1.25 (keep) — the test would no longer exercise the
flip branch. Geometry narrowed by removing the east occluder
(9,33,8): c0 NW both sides+diagonal → 0.45; c1 SW west side only
(shared cell) → 0.8; c2 SE none → 1.0; c3 NE north side only → 0.8.
Sums 1.45 < 1.60 → strict flip, same flipped triangle sets as before.

New east-face test (stone at (8,32,8), face shade 0.8; occluders up
(9,33,8) and south (9,32,9) in the x=9 layer; diagonal (9,33,9) empty):
c0 top-south both sides solid → 0.8×0.45 = **0.36** (count rule alone
would give 0.52 — the test distinguishes the rule);
c1 bottom-south south only → 0.64; c2 bottom-north none → 0.8;
c3 top-north up only → 0.64. Sums 1.45 < 1.60 → flip asserted.

Tunnel/element tests unchanged in value: their SE corner has both
sides solid plus the diagonal, so ×0.45 under either rule.

### TDD evidence (fix round)

Same build env/command as above, workdir `voxel-skeleton`.

1. RED (tests updated first, rule not yet implemented):
   `cargo test --lib mesher` → 25 passed, 2 failed:
   `ao_corner_darkens_only_touching_vertex` (left 0.65 vs right 0.45)
   and `ao_both_sides_rule_on_east_face` (expected 0.36). The narrowed
   flip test already passed under the old rule, confirming its geometry.
2. Implemented the rule at `src/mesher.rs:109-117`.
3. GREEN: `cargo test --lib mesher` → **27 passed; 0 failed**
   (19 legacy + 8 AO). No sibling mid-write failures this round
   (one "Blocking waiting for file lock" from parallel agents only).
