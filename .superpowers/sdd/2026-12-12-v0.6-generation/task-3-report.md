# Task 3 report — Geração por bioma + minérios + árvores/cactos (`src/world.rs`)

## Summary

Implemented the full brief in `src/world.rs` only:

- `pub enum Biome { Ocean, Desert, SnowyPlains, Taiga, Jungle, Forest, Plains }`
  (`Copy/Clone/Debug/PartialEq/Eq`) and pure `pub fn biome_for(temperature,
  downfall, surface_y)` with the §7.2 order/thresholds exactly (Ocean when
  `surface_y < SEA_LEVEL`; Desert `temp ≥ 1.35 && down ≤ 0.35`; SnowyPlains
  `temp ≤ 0.18`; Taiga `temp < 0.48 && down ≥ 0.50`; Jungle `temp ≥ 0.82 &&
  down ≥ 0.62`; Forest `down ≥ 0.58 && temp ≥ 0.42`; else Plains).
- `World` gains `temp_noise = Noise2::new(seed ^ 0x7E57)` and
  `hum_noise = Noise2::new(seed ^ 0x8BAD)`; `height_noise`/`height_at` are
  untouched (byte-identical). Added `temperature_at` (`-0.15 + 2.05*(…)` over
  `fbm(x*0.0022, z*0.0022, 4)`) and `downfall_at` (`0.05 + 0.95*(…)` over
  `fbm(x*0.0031, z*0.0031, 3)`), and `biome_at = biome_for(temp, down, height)`.
- `generate_chunk` restructured per column: bedrock at y=0; below the
  subsoil `y ≤ 11 ⇒ Deepslate`, else `Stone` (all biomes, below subsoil
  only); surface recipes per §7.2 — Ocean floor Sand + Sand×1, Beach
  (`SEA_LEVEL ≤ h ≤ SEA_LEVEL+1`, biomes ignored) Sand + Sand×2, Desert
  Sand + Sand×3 + Sandstone×2, SnowyPlains SnowyGrass + Dirt×3, everything
  else Grass + Dirt×3; water fills to `SEA_LEVEL` only where `h < SEA_LEVEL`.
- Ore pass after terrain, before trees: `pub const ORE_DENSITY_SCALE: f64
  = 1.0`, the §7.1 remapped table (band / expected tries / size / discard),
  fractional tries `floor(E) + Bernoulli(E − floor(E))`, uniform or
  triangular-trapezoid Y per row, random walk bounded by `size × 3` steps
  replacing only `Stone`/`Deepslate`, Air-discard abort, clipped to the
  chunk and Y 1..=62. Deterministic from `(seed, cx, cz, row-salt)` via a
  generalized `hash64` (extracted SplitMix finalizer, `seed ^ 0x4F52`
  domain, distinct salt per row) feeding a SplitMix stream; no RNG state
  on `World`. `tree_hash` keeps its exact previous outputs/behavior.
- Trees per biome on the existing pass shape (margin 2, `set_leaf`,
  surface check): Plains 0.0004 blob trunk 4–6; Forest 0.035 blob with oak
  ⅔ (4–6) / birch ⅓ (5–7) by hash; Taiga 0.035 spruce cone trunk 5–8;
  SnowyPlains 0.001 spruce cone 5–8; Jungle 0.10 tall blob trunk 4–12 with
  `h ≤ 46` gate; Desert/Ocean/Beach zero. Blob builder = the pre-existing
  canopy extracted verbatim, parameterized by trunk; new spruce cone =
  radius-2 corner-cut layers at `top−3/top−2`, radius-1 layers at
  `top−1/top`, plus a 1-block tip leaf at `top+1`. All species reuse
  `Log`/`Leaves`.
- Cactus pass: Desert sand columns only, margin 1, chance 0.004 (own
  `tree_hash` salts `0xCA07`/`0xCA08`), height 1–3, never horizontally
  adjacent to Water at the base height.
- Saved-chunk behavior untouched: `put_chunk_bytes`/`dirty` code paths were
  not edited (verified by inspection; no git in this workspace).

## TDD evidence

1. **RED first.** Added the new `world::tests` (threshold table, biome
   recipes, deepslate, ores/determinism) before any implementation and ran
   `cargo test --lib world`. It failed to compile — at that moment T1's
   `Block` variants did not exist yet (`src/block.rs` tests already
   referenced `Sandstone`, `SnowyGrass`, `Cactus`, `Deepslate`, … while the
   enum was still ids 0–12), and the new world APIs (`Biome`, `biome_for`,
   `biome_at`, …) were absent. No contract was changed on our side; after
   T1's enum landed the same tests drove the implementation.
2. **GREEN (world module, final run, clean exit):**
   `cargo test --lib world::tests -- --nocapture` →
   **19 passed; 0 failed** (13 pre-existing + 6 new: `biome_for_threshold_table`,
   `biome_recipes_desert_and_snowy_columns`, `deepslate_below_subsoil_on_high_columns`,
   `ores_present_in_bands_never_at_surface_and_deterministic`,
   `cactus_columns_in_desert_area_sit_on_sand`,
   `taiga_spruce_cone_tree_exists`).
3. **Full lib:** `cargo test --lib` → **202 passed; 2 failed**. Both failures
   are `resourcepack::tests::*` asserting `(256, 32)` against the new
   `(256, 48)` atlas — pre-existing T1-induced failures in a file outside
   this task's touch-list, already documented as T4 work in
   `task-1-report.md` (lines 32–33, 56). No `world` failures.
4. **Measured ore counts** (printed by the ore test, seed 1337, 3×3 chunks =
   9 chunks, all y): CoalOre **363**, IronOre **272**, CopperOre **919**,
   GoldOre **313**, RedstoneOre **104**, LapisOre **84**, DiamondOre **56**,
   EmeraldOre **187** (total 2298 ore blocks). The test also asserts every
   DiamondOre has y ≤ 17, every ore of every type lies inside the union of
   its remapped bands, no ore sits at/above `height_at` of its column, and
   a second same-seed world reproduces identical per-type counts.
5. **Recipe/vegetation spot checks found by the tests on seed 1337:**
   a Desert column was found by grid scan with top Sand, Sand×3 below it,
   Sandstone×2 under that; a SnowyPlains column has SnowyGrass over Dirt×3;
   20 sampled high columns all have Deepslate-or-ore at y=5 (with Deepslate
   present); 4 cactus columns in the 3×3 chunks around the first desert
   column found `(-4096, 1840)` (each verified: base on Sand, height 1–3,
   Desert biome, no Water neighbor at base height); 27 spruce-cone trees in
   the 3×3 chunks around the first taiga column found `(-4096, -3904)`
   (each verified: trunk 5–8 on Grass, tip leaf above trunk top, radius-2
   leaf at `top−3`).

## Files changed

- `src/world.rs` — the only code file touched (implementation + tests).
- `.superpowers/sdd/2026-12-12-v0.6-generation/task-3-report.md` — this report.

No edits to `block.rs`/`texture.rs`/`inventory.rs`/`save.rs`/`main.rs`/
`menu.rs`/`problem.rs`/`lib.rs`/`Cargo.toml`. (Those files changed under
the parallel T1/T2 agents; `cargo test --lib world` initially blocked on
the shared target-dir lock while they compiled, then went green once T1's
variants landed.)

## Self-review

- Brief checklist: biome thresholds incl. Ocean-by-height ✓; temp/hum
  derived seeds with heights untouched ✓; column recipes incl. beach rule
  and deepslate-below-subsoil ✓; 18–19-row ore table with fractional
  Bernoulli tries, uniform/trapezoid Y, walk clipped to chunk/Y/hosts ✓;
  per-biome trees incl. spruce cone + cactus pass ✓; determinism from
  `(seed, cx, cz, salt)` only ✓ (no `World` RNG state; same-seed worlds
  produce identical blocks and ore counts).
- Ore/tree hash domains are separated: trees use `tree_hash(seed, wx, wz,
  salt)` with salts 0/1/2 (chance/trunk/species) and `0xCA07/0xCA08`
  (cactus); ores use `hash64(seed ^ 0x4F52, cx, cz, row_index + 1)`.
- The walk's band clip: a step that would leave the chunk, Y 1..=62, **or
  the row's own band** is rejected (walker stays, step counts). The brief
  text only names chunk/Y clips, but its own test requirement ("no ore
  outside its remapped band; DiamondOre all y ≤ 17") is unsatisfiable
  without the band clip, since an unclipped walk from y=17 steps upward
  into Stone. Reject-and-stay (rather than abort) keeps veins productive
  while guaranteeing the invariant.
- Row shapes (uniform vs trapezoid) follow the vanilla height rules behind
  each remapped row per report §4, since §7.1 lists bands/numbers but not
  per-row shapes: trapezoid for coal_buried, iron upper/middle, both
  coppers, gold_buried, redstone_lower, lapis, diamond_small/buried/large,
  emerald; uniform for coal upper, iron_small, gold_lower,
  gold_extra, redstone, lapis_buried, diamond_medium. Trapezoid is the
  §7.3 triangular `(u1+u2)/2` approximation.
- Emerald expected tries taken as 16.0/chunk ("≈16 attempts" in §7.1).
- Existing `trees_exist_in_sampled_area` still passes unmodified (the
  seed-1337 sampled area contains non-Plains biomes with tree chances).
  `height_at` and saved-chunk paths byte-untouched.

## Concerns

1. **Row count 18 vs 19.** The brief says "18 rows", but the §7.1 table in
   `jar-worldgen-report.md` actually lists **19** rows (the extra one is
   `gold_lower`, E≈0.1, whose own note says "fold into gold_buried; keep
   row"). I implemented all 19 rows verbatim from the report; if the
   reviewer intended gold_lower folded into gold_buried, deleting that one
   row (or merging its 0.1) is a one-line change with negligible effect.
2. **Ore density feel.** Measured counts are generous (e.g. CopperOre 919
   and EmeraldOre 187 blocks per 9 chunks) because upper/emerald bands are
   centered near the surface and the reject-and-stay clip keeps walks
   productive in-band. This matches the report's "most tries land in air"
   only partially; density tuning is exactly what `ORE_DENSITY_SCALE`
   exists for, but a playtest pass may want to lower it.
3. **Two pre-existing `resourcepack` test failures** remain for T4 (see
   TDD evidence §3); the bin's exhaustive matches are likewise T4's scope
   per the brief, so only `--lib` was run to green here.
4. **Forest species are mechanically invisible** in v0.6 (oak/birch share
   `Log`/`Leaves`; only trunk ranges differ, 4–6 vs 5–7) — per brief.
5. **Cactus water adjacency** is checked at the cactus base height against
   the 4 horizontal neighbors only; a shore column one block below sea
   level will not count as "adjacent" at base height. Matches the brief's
   "never adjacent to water" at the block level.
6. `rustfmt` is not installed for this toolchain (`rustfmt.exe` missing),
   so formatting was matched to the file manually; the one-line-per-row
   ore table exceeds 100 cols by design (it reads as the §7.1 table).

---

## Fix round 1 (post-review)

All changes in `src/world.rs` only; no other code file touched.

### CRITICAL — Emerald rarity restored

- `src/world.rs:146` — `OreRow` gains `mountain_only: bool` (false on every
  row except emerald, `src/world.rs:186`).
- `src/world.rs:186` — emerald `expected_tries` 16.0 → **2.0** (band 9–62,
  size 3, discard 0.0 unchanged), with the rarity-restoration rationale
  (pre-fix 187 blocks/9 chunks = 20.8/chunk, 43% of the 48/chunk max)
  documented at `src/world.rs:160-166`.
- `src/world.rs:404-429` — mountain gate in the try loop: for
  `mountain_only` rows the start column must satisfy
  `height_at(col) >= 44`; column picks retry up to 16 total picks
  (initial pick + re-picks), and if none qualifies the try is skipped
  (`continue`) before any Y draw.
- `src/world.rs:432-441` — start-host abort for the same flag: if the
  starting cell is not `Stone`/`Deepslate`, the try is skipped outright
  (no discard=0 walk salvaging air starts).
- `place_ores` doc comment updated (`src/world.rs:374-386`) to describe
  both gate halves.

### IMPORTANT — Copper / gold density (per-row E, global scale untouched)

Documented at `src/world.rs:151-159` with the measured pre-fix completion
rates; sizes/discards/bands unchanged, `ORE_DENSITY_SCALE` still 1.0:

- Copper small + large: E 4.0 → **1.2** each (×0.3) — `src/world.rs:173-174`.
  Pre-fix measured 919/9 chunks (~102/chunk vs 120/chunk theoretical max,
  ~85% completion). Post-fix measured **250/9 chunks ≈ 27.8/chunk**
  (target ≈30 ✓).
- Gold extra: E 7.8 → **1.95** (×0.25) — `src/world.rs:177`. Pre-fix all
  gold rows measured 313/9 chunks (~44% of 78.3/chunk max). Post-fix gold
  total measured **108/9 chunks** (extra row now ≈6–7/chunk of that
  total, per the ×0.25 scaling).

### MINOR — Deviation / structural comments

- Band-clip deviation: explicit `DEVIATION from §7.3` comment at the walk
  clip (`src/world.rs:467-474`) explaining §7.3 clips only chunk/Y while
  the brief's hard-band invariant (no ore outside its remapped band,
  DiamondOre always y ≤ 17) requires rejecting out-of-band steps.
- Cactus water check: comment at `src/world.rs:642-647` noting it is
  structurally guaranteed empty (Desert ⇒ h ≥ SEA_LEVEL ⇒ cactus base at
  y ≥ SEA_LEVEL+1, above any Water); the check remains as a defensive
  invariant. (This supersedes concern 5 above.)

### Tests updated (`src/world.rs`, `ores_present_in_bands_never_at_surface_and_deterministic`)

- Density bounds added after the presence asserts (`src/world.rs:1094-1110`),
  set at ~50% headroom over the measured post-fix counts on this fixture:
  CopperOre ≤ **375** (measured 250; catches pre-fix 919),
  GoldOre ≤ **162** (measured 108), EmeraldOre ≤ **25** (reviewer cap;
  measured 0 — 1.5× of zero is degenerate, and the fixture probe at
  `src/world.rs:1085-1089` shows why: **0 mountain columns (h≥44)** exist
  in the 3×3 seed-1337 fixture, so the gate legitimately yields none
  there; the bound still catches the pre-fix 187 and leaves the gate
  room to function in high chunks).
- Band invariant (incl. emerald 9–62, diamond ≤17), never-at-surface, and
  same-seed determinism asserts unchanged and passing.

### Measured post-fix ore counts (seed 1337, 3×3 chunks = 9 chunks)

| Ore | Pre-fix | Post-fix | Per chunk (post) |
|---|---|---|---|
| CoalOre | 363 | 363 | 40.3 |
| IronOre | 272 | 272 | 30.2 |
| CopperOre | 919 | **250** | **27.8** |
| GoldOre | 313 | **108** | 12.0 |
| RedstoneOre | 104 | 104 | 11.6 |
| LapisOre | 84 | 84 | 9.3 |
| DiamondOre | 56 | 56 | 6.2 |
| EmeraldOre | 187 | **0** | 0 (no h≥44 columns in fixture) |

Unchanged rows reproduce their pre-fix counts exactly (per-row RNG streams
are independent), confirming the cuts are scoped to copper/gold_extra/emerald.

### Test output (round 1)

- `cargo test --lib ores_present -- --nocapture` →
  `mountain columns (h>=44) in 3x3 fixture: 0`,
  `ore counts (3x3 chunks, seed 1337): {IronOre: 272, CopperOre: 250, CoalOre: 363, GoldOre: 108, LapisOre: 84, DiamondOre: 56, RedstoneOre: 104}`,
  `1 passed`.
- `cargo test --lib world` → **24 passed; 0 failed** (19 `world::tests` +
  5 save tests matching the filter).
- `cargo test --lib` (full) → **202 passed; 2 failed** — the same two
  pre-existing `resourcepack::tests` atlas-dimension failures
  ((256,32) vs (256,48)), T4 scope, unchanged by this fix round.

---

## Fix round 2 (emerald gate reachability)

All changes in `src/world.rs` only.

### Finding: h>=44 gate was unreachable (emerald extinct world-wide)

`height_at = 34 + (fbm*10) as i32` (clamped) over a normalized
weighted-average fbm in [-1, 1] needs fbm >= 1.0 for h>=44. Reviewer's
25M-column scan for seed 1337: max_h=43, count(h>=44)=0,
count(h>=40)=0.70%, count(h>=41)=0.14%.

### Changes

- `src/world.rs:175` — new `const EMERALD_MOUNTAIN_MIN_HEIGHT: i32 = 40;`
  (replacing the two `>= 44` literals), with the reachable-frequency
  rationale documented at `src/world.rs:168-174`: h>=40 ≈ 0.70% of
  columns, first found near (-2084, 1500) for seed 1337. Table comment
  (`src/world.rs:164`) and `place_ores` doc (`src/world.rs:393`) updated
  to name the const; inline gate comment (`src/world.rs:416-419`) notes
  h>=44 would be unreachable.
- Gate application unchanged otherwise (`src/world.rs:424,431` now
  compare against the const): E=2.0, host-start abort, ≤16 column picks,
  emerald band/size/discard and every other row untouched.
- Probe-scope label fix (`src/world.rs:1098-1107`): the fixture probe
  scanned world -16..48 while the generated 3×3 fixture (chunks
  cx,cz ∈ -1..=1) covers only [-16, 32) — label/range mismatch flagged
  in review. Probe now scans exactly (-16..32)² with the const
  threshold, and the eprintln label states the scope. The stale
  density-bound comment referencing h>=44 was updated likewise
  (`src/world.rs:1114-1120`).
- Positive engagement test added:
  `emerald_engages_in_highland_chunk` (`src/world.rs:1246-1300`) —
  scans step 17 over [-2500, 2500]² for a `height_at >= 40` column
  (seed 1337), generates each distinct highland chunk encountered
  (bounded at 8 checked chunks), and asserts EmeraldOre count > 0 in
  the chunk where it first engages. The existing 9-chunk fixture bound
  (EmeraldOre ≤ 25) remains asserted in
  `ores_present_in_bands_never_at_surface_and_deterministic`.

### Measured counts (round 2)

- **Highland chunk: EmeraldOre = 6** in chunk (-157, -27), reached via
  highland column (-2500, -426) with h=40 — the first highland chunk
  checked by the bounded scan (6 = both E=2.0 tries placing their full
  size-3 vein). The gate now engages positively where high ground
  exists, instead of being extinct.
- **9-chunk spawn fixture: EmeraldOre = 0** (expected ~0): probe over
  the corrected scope (world x,z ∈ [-16, 32)) counts 0 columns with
  h>=40, so no try can pass the gate near spawn. Bound ≤25 still holds.
- **Copper 250 / Gold 108 unchanged** (full fixture recount:
  CoalOre 363, IronOre 272, CopperOre 250, GoldOre 108, RedstoneOre
  104, LapisOre 84, DiamondOre 56, EmeraldOre 0) — emerald-row changes
  cannot perturb other rows (independent per-row RNG streams).

### Test output (round 2)

- `cargo test --lib emerald_engages -- --nocapture` →
  `highland chunk (-157, -27) (h>=40 col (-2500, -426) h=40): EmeraldOre=6`,
  `emerald engaged: chunk (-157, -27) … has 6 EmeraldOre block(s)`,
  `1 passed` (0.01s).
- `cargo test --lib ores_present -- --nocapture` →
  `mountain columns (h>=40) in 3x3 fixture (world x,z in -16..32): 0`,
  `ore counts (3x3 chunks, seed 1337): {CoalOre: 363, CopperOre: 250, GoldOre: 108, LapisOre: 84, RedstoneOre: 104, DiamondOre: 56, IronOre: 272}`,
  `1 passed`.
- `cargo test --lib world` → **25 passed; 0 failed** (20 `world::tests`
  including the new engagement test + 5 save tests matching the filter).
- `cargo test --lib` (full) → **203 passed; 2 failed** — the same two
  pre-existing `resourcepack::tests` (256,32) stale-assert failures,
  T4 scope, unchanged by this round.
