# v1.0 worldgen plan — Java 1.21.11 observable-equivalence (seed-identical)

Date: 2026-12-13. Scope: Rust clone in `voxel-skeleton` (clean-room: no Mojang
code copied; observable behavior must match Java 1.21.11 for the same seed).
Method: synthesis of `jar-worldgen-report.md` (2026-12-12, data-file readings),
the v1.0 roadmap + optimization strategy specs, a scan of current
`src/world.rs` / `src/noise.rs` / `src/save.rs` / `src/block.rs`, and 3 targeted
bytecode disassembly runs against the local 1.21.11 client jar (Mojang-mapped
names): (1) `OverworldBiomeBuilder`+`Climate$Parameter`+`Climate$ParameterPoint`+
`Climate`, (2) `WorldgenRandom`+`XoroshiroRandomSource`(+positional factory),
(3) `BlendedNoise`+`NormalNoise`+`PerlinNoise`. Class-by-class member lists were
read from the mappings file (not a disasm run). Anti-loop rule honored: every
fact below is either extracted, or marked `TODO-extract` with the exact
class/method to pull later — nothing was re-retried.

Obfuscated names below are given as `NamedClass (obf)` so later extraction
passes can find them without re-deriving the mapping.

---

## 1. Current state vs Java gaps

Current generator (`src/world.rs`, `src/noise.rs`), verified by reading:

| Aspect | Ours today | Java 1.21.11 | Gap severity |
|---|---|---|---|
| Height range | `CHUNK_Y=64`, y 0..63, `SEA_LEVEL=30`, `height_at = clamp(34 + fbm(x·0.012,z·0.012,4)·10, 4, 56)` | y −64..319 (384 rows, `min_y=-64 height=384 size_horizontal=1 size_vertical=2`), sea level 63 | **Hard blocker for equivalence.** No negative Y, no real mountains/ocean depth. |
| Terrain shape | Single 2D heightmap field (`Noise2` value-noise fbm, 4 octaves, f32). Surface = column top; no overhangs | 3D density field: 15-slot noise router (`NoiseGeneratorSettings (euv)`), `final_density` crosses zero at surface; continents/erosion/depth/ridges splines shape amplitude; `base_3d_noise = old_blended_noise` (xz 0.25, y 0.125, xz_factor 80, y_factor 160, smear 8) | Shape class differs: no cliffs, peaks, valleys, overhangs, floating terrain |
| Biomes | 7-value enum (`Ocean, Desert, SnowyPlains, Taiga, Jungle, Forest, Plains`); selection = `biome_for(temp, downfall, surface_y)` thresholds on two ad-hoc `Noise2` fields (seeds `seed^0x7E57`, `seed^0x8BAD`), ocean forced when `h<30` | 65 biome JSONs in jar registry; `MultiNoiseBiomeSource (dyb)` + `Climate (dxx)` 6-parameter fitness over temperature/humidity/continentalness/erosion/depth/weirdness (+offset), sampled from router densities at the block's Y; underground biomes (lush_caves, dripstone_caves, deep_dark) exist | Count 7 vs 65; no continentalness/erosion/weirdness/depth axes; no underground biomes; biome identity will diverge almost everywhere except by luck |
| Caves | **None.** Solid below surface (only comment in `ensure_chunk` notes "generated terrain has no caves"). no carvers, no aquifers | Density caves: `entrances, noodle, pillars, spaghetti_2d, spaghetti_2d_thickness_modulator, spaghetti_roughness_function` (6 files under `density_function/overworld/caves/`) capping `final_density`, plus carvers (`CaveWorldCarver (ewt)`, `CanyonWorldCarver (ewo)`, `CarvingContext (ewr)`) and aquifers (`Aquifer (euc)`, `NoiseBasedAquifer (euc$c)`) | Entire cave system missing |
| Ores | Implemented (v0.6): 19-row remapped table (`ORE_ROWS`) on a 64-high world, triangular approx. of trapezoid, single-variant ores, hosts Stone/Deepslate only. Three rows hand-retuned after measurement (copper ×0.3, gold_extra ×0.25, emerald mountain-gate `h>=40`) — these hacks are artifacts of the remap, not vanilla | 32 configured ore files; placed features with true-Y height rules (uniform/trapezoid, absolute/above_bottom/below_top), vein random walk w/ air-discard, hosts stone tag {stone, granite, diorite, andesite} + deepslate tag {deepslate, tuff}; large ore veins via `OreVeinifier (eva)` in the density stage; decoration order via `WorldgenRandom.setDecorationSeed` | Mechanism is right, coordinates/densities are not seed-equivalent; host blocks granite/diorite/andesite/tuff don't exist in our block set; no large veins, no deepslate ore variants |
| Sea level / fluids | Water = height fill to y=30. No lava, no aquifers, no fluid pockets in stone | sea_level 63 in noise settings; water fills below; aquifers add water/lava pockets underground (`fluid_level_floodedness/spread`, `lava` router slots + `Aquifer (euc)`) | Underwater caves/lava lakes impossible today |
| Surface blocks | Per-column recipe (grass/dirt×3/stone, sand beach/desert+sandstone, SnowyGrass); below subsoil `y<=11` → Deepslate. 25 block ids total (0..24) | Surface-rule tree (`SurfaceRules (evh)` inside `overworld.json`): 137 conditions, 24 result blocks (calcite, coarse_dirt, gravel, ice, mud, mycelium, packed_ice, podzol, powder_snow, red_sand(_stone), snow_block, terracotta set, white_terracotta, …) | ~15 terrain block types missing; no gravel/mud patches, badlands strata, snow caps by altitude/temperature, steep-cliff stone |
| Structures | **None** (no structure code in `world.rs` at all) | Structure sets + jigsaw + `Beardifier (eud)` terrain blending, `ChunkGeneratorStructureState (eqh)`, large-feature seeds (`setLargeFeatureSeed`) | Entire system missing; also feeds back into terrain (beardifier marker in density) |
| Vegetation | Per-biome tree chance (6 rows), one `Log`/`Leaves` pair, blob + spruce-cone builders, cactus sprinkle in desert | Per-biome placed-feature lists (41 `patch_*`, 16 flower, 24 grass, 47 tree placed features sampled in prior report §5), 8+ tree species placers (trunk/foliage placers with base+rand), weighted counts per chunk (plains 0.05 … jungle 50.1) | Species/plant blocks missing (`Log`/`Leaves` unsplit); densities are tuned guesses, not vanilla expected counts at true scale |
| Noise / RNG | `Noise2`: own SplitMix64 lattice hash, value noise + smoothstep, amplitude 0.5/octave, **f32**. Ore/tree RNG: own SplitMix streams keyed `hash64(seed^0x4F52, cx, cz, salt)`. Deterministic but unrelated to Java | `ImprovedNoise (fkc)` permutation-gradient noise; `PerlinNoise (fkf)` octave sets by `firstOctave`+amplitudes (per noise JSON, 60 files); `NormalNoise (fke)` = two Perlin fields; `BlendedNoise (fkb)` for `old_blended_noise`; RNG = Xoroshiro128++ (`evq`/`evr`) seeded via `RandomSupport$Seed128bit (evf$a)`; per-purpose reseeding (`WorldgenRandom (evp)`) | **Nothing is seed-compatible.** Even a perfect density graph on this noise base would produce a different world |
| Seed handling | `World::new(seed: u64)` → same seed fed to 3 `Noise2`s with xor masks; `DEFAULT_SEED=1337`. No sub-seed derivation | World seed (long) → `Seed128bit` → Xoroshiro state; each registered noise gets its own sub-seed stream consumed in registry order (`PerlinNoise` creation consumes the RNG); each chunk decoration reseeds via `setDecorationSeed(seed, cx, cz)` | Seed semantics differ at every level |
| Persistence | Save v1: `meta.json` (`SAVE_FORMAT_VERSION=1`) + raw block bytes per chunk (`<cx>_<cz>.bin`, exactly `CHUNK_VOLUME`=16384 bytes, no header/palette). `load_meta` returns `None` on version mismatch (old saves silently invisible, no migration path) | (Reference only — our format is our own; roadmap requires v2 for 384 height) | Height change breaks this format completely; see §4 |

Net: today we have a *stable, deterministic, playable* voxel world whose
*distribution* loosely echoes vanilla (from the v0.6 report), but zero
seed-level equivalence with Java at any layer (noise, biome, height, cave, ore).

---

## 2. Phased implementation plan (~half-day slices)

Ordering principle: primitives first (they're independently testable and
unblock everything), then the density graph as *column outputs* (biome +
heightmap) provable against operator-collected Java samples **without**
touching storage, then the storage/height/save-format jump, then caves/
aquifers/ores at true Y, then surface painting at true fidelity, then
features/structures. Constants marked ✅ were extracted this pass; `TODO-extract`
names the exact class/method for a future single disasm run.

### P0 — Exact RNG primitives (1 half-day)

Replicate behaviorally (reimplement from the algorithm, do not copy code):

- `Xoroshiro128PlusPlus (evq)`: 128-bit state (two longs), `nextLong()` =
  rotl(s0+s1, 23) + s0 style Xoroshiro128++ step. ✅ class/state identified
  (`evr` holds one `evq` + a `MarsagliaPolarGaussian (eus)`).
  `TODO-extract evq.<init>(JJ)` and `evq.nextLong (g)` opcode slice to confirm
  rotations/shift constants and the seed-mixing used when constructed from a
  single long.
- `XoroshiroRandomSource (evr)`: ✅ `nextFloat` = 24-bit draw × `5.960464477539063e-08`
  (1/2^24); `nextDouble` = 53-bit × `1.1102230246251565e-16`; `nextInt(bound)`
  uses mask `4294967295` + rejection loop (constants seen in bytecode);
  `nextLong = (nextInt()<<32)+nextInt()` composition to confirm via
  `TODO-extract evr.nextLong (g)`. `nextGaussian` delegates to `eus`
  (Marsaglia polar) — needed later for any gaussian consumers.
- `RandomSupport$Seed128bit (evf$a)`: how a world `long` seed becomes
  (seedLo, seedHi). `TODO-extract evf.convertSeed` / `evr.<init>(J)` (the
  128-bit split/multiply constants). This is *the* entry point for Java seed
  compatibility — get it wrong and nothing matches downstream.
- `WorldgenRandom (evp)` reseeding — ✅ mostly decoded:
  - `setDecorationSeed(seed, x, z) (a(JII)J)`: reseeds from
    `(long)x * (nextLong()|1) + (long)z * (nextLong()|1)) ^ seed` family —
    bytecode shows two `nextLong|1` draws after `setSeed(seed)`, long-mul by
    x and z, xor with seed, returns the mixed seed. `TODO-extract` one slice
    to pin operand order (x-term first) — formula shape confirmed.
  - `setFeatureSeed(seed, x, z) (b(JII)V)`: constant `10000` present
    (sipush). `TODO-extract evp.b(JII)V` to decode exact combination
    (x/z multipliers and whether xor or add).
  - `setLargeFeatureSeed(seed, x, z) (c(JII)V)`: same shape as decoration
    minus the `|1`. `TODO-extract` confirm.
  - `setLargeFeatureWithSalt(seed, x, z, salt) (a(JIII)V)`: ✅ constants
    `341873128712` (x multiplier) and `132897987541` (z multiplier).
    `TODO-extract` confirm the salt term (salt² vs salt+salt in the opcode
    reading was ambiguous).
  - `seedSlimeChunk(x, z, seedChunk, seed) (a(IIJJ))`: ✅ constants
    `4987142`, `5947611`, `4392871`, `389711`.
- `XoroshiroRandomSource$XoroshiroPositionalRandomFactory (evr$a)`:
  `at(x, y, z)` derives a per-position source from (seedLo, seedHi) —
  `TODO-extract evr$a.a(III)` (the position mixing). Needed if/when we use
  positional randomness (some features); can defer behind a trait.

Deliverable: `src/rng.rs` (or `src/worldgen/rng.rs`) + hand-computed unit
vectors (§3). No world behavior changes.

### P1 — Exact noise primitives (2 half-days)

- `ImprovedNoise (fkc)`: permutation table (256-entry shuffle driven by the
  `RandomSource`), gradient noise `noise(x,y,z)` + `noiseWithDerivative`.
  `TODO-extract fkc.<init>(Lbgr;)` (shuffle loop + `nextInt(256)` consumption
  order) and `fkc.a(DDD)D` (fade/gradient math). Known-shape classic Perlin,
  but the *shuffle consumption order* is what makes seeds match — extract,
  don't assume.
- `PerlinNoise (fkf)`: constructed from (RandomSource, firstOctave,
  amplitudes list) or an IntStream of octaves; ✅ constants seen:
  `wrap` uses `33554432.0` (2^25) lattice wrap, octave frequency doubling
  (`2.0` factors), `edgeValue` 2.0. `TODO-extract fkf.<init>(Lbgr;Pair;Z)`
  (how many ImprovedNoise octaves are created and in what RNG order —
  levels ascending from firstOctave, zero amplitudes skipped) and
  `fkf.getValue(DDD)D` (summation + amplitude normalization order).
- `NormalNoise (fke)`: two `PerlinNoise`s (first/second); ✅ `getValue(DDD)`
  contains constant `1.0181268882175227` (normalizer, seen 3× — confirm
  whether it's `(a+b)/1.018…` or per-octave), `expectedDeviation` uses `0.1`.
  `NoiseParameters (fke$a)` = (firstOctave:int, amplitudes:double[]).
  `TODO-extract fke.<init>(Lbgr;NoiseParameters;Z)` (mergeAmplitudes logic:
  it *merges* the two amplitude lists by interleaving — this determines the
  effective octave count for temperature/vegetation/continents fields).
- `BlendedNoise (fkb)` (the `old_blended_noise` node): ✅
  `create(RandomSource, xzScale, yScale, xzFactor, yFactor, smear)` builds
  three Perlin noises with first octaves **−15 (minLimit), −15 (maxLimit),
  −7 (main)** (bipush −15/−15/−7 in `<init>(Lbgr;DDDDD)V`); `toString`
  confirms the sampler grid **cellWidth=4, cellHeight=8** ("cellWidth=4,
  cellHeight=8" literal, also `NoiseChunk` interpolation); constants
  `684.412` (×2), `8.555150000000001`, `4.277575000000001`, thresholds
  `512.0`/`128.0`, `2.0`, `10.0`, `16`, smear default `8.0` in codec.
  `TODO-extract fkb.a(Leuj$b;)D` (`compute`) full slice — the overworld/
  underworld blending of min/max/main octaves with clamped interpolation is
  the one place a wrong constant silently changes every cave.
- Noise registry data: 60 noise JSONs (`firstOctave` + sparse `amplitudes`).
  Sampled values already in prior report §2 (temperature −10, vegetation −8,
  continentalness −9, erosion −9, offset −3, aquifer_barrier −3,
  cave_entrance −7, noodle −8, …). Full table = one data-extraction pass
  (see P2 data decision).

Deliverable: `Noise3`/`Perlin`/`Normal`/`Blended` types in Rust, **f64
everywhere** (Java density math is double; our current f32 `Noise2` cannot
match). Octave summation order must follow Java's loop order exactly —
floating-point addition is not associative and this is where "close" becomes
"different block at the surface".

### P2 — Density-function evaluator (2–3 half-days)

Implement the node types as a small tree-walking evaluator over a
`DensityContext {block_x, block_y, block_z, noise_chunk…}`:

Types to support (census from prior report §2: add 50, mul 37, noise 19,
flat_cache 16, blend_alpha 12, cache_once 12, cache_2d 11, spline 9, abs 6,
y_clamped_gradient 6, shifted_noise 5, range_choice 5, interpolated 4,
max 3, quarter_negative 3, weird_scaled_sampler 3, old_blended_noise 3,
blend_offset 3, half_negative 3, cube 2, clamp 2, min 1, shift_a/shift_b,
end_islands 1):

- arithmetic: add/mul/min/max/abs/clamp/squeeze/cube/quarter_negative/
  half_negative/invert (invert = −value… confirm via density classes
  `DensityFunctions$TwoArgumentSimpleFunction (euk$z)` / `$PureTransformer (euk$q)`)
- `noise (euk$p)`: sample registered Perlin/Normal field at
  (x·xz_scale, y·y_scale, z·xz_scale) — 2D noises have y_scale 0.
- `shifted_noise (euk$w)`: sample at point displaced by shift_x/shift_z
  sub-functions (which are `shift_a/shift_b (euk$t/$u)` of the shared
  `offset` noise, flat-cached as 2D).
- `y_clamped_gradient (euk$ab)`: linear ramp from→to over from_y→to_y,
  clamped outside.
- `spline (euk$x)`: coordinate density → sorted points, values constant or
  nested spline over a second coordinate. `TODO-extract euk$x$x$a`
  (`Spline$Coordinate` impls: `apply` = cubic Hermite between points?)
  — spline interpolation math must be exact (it's the continents→factor/
  offset/jaggedness shaping).
- `interpolated`: trilinear between cell corners on the 4×8×4 grid
  (`NoiseChunk$NoiseInterpolator (euu$i)`). For the column-strangler phase
  (below) evaluating directly per-point is mathematically identical **iff**
  we replicate the same trilinear formula in f64; keep the cell-grid
  implementation for the 3D phase (perf) but test point-eval == grid-eval.
- `range_choice (euk$r)`: input ∈ [min,max) ? in : out (vein gating).
- `weird_scaled_sampler (euk$aa)`: weirdness-shaped sampler used by ridges/
  depth fields. `TODO-extract euk$aa.a(...)` rarity mapping constants.
- `find_top_surface (euk$j)`: scans a density from `lower_bound=-64` up to
  an upper estimate in 8-high cells — needed for preliminary surface level
  (aquifers + surface rules later; for biome sampling Y in P3).
- `blend_density/blend_alpha/blend_offset (euk$e/$d/$f)`: border blending
  between "old" and "new" noise. **Known divergence risk:** vanilla blends
  near chunk borders using neighbor-chunk data (`NoiseChunk (euu)` blend
  state). A point-evaluator without blend state will differ near borders.
  `TODO-extract eut/euu` blend activation rule. Acceptable to defer: flag
  border columns as expected-mismatch in tests until blend is implemented.
- caches (`flat_cache/cache_2d/cache_once`): memoization only — implement as
  no-ops initially (correctness first), add memoization in the perf phase.
- markers: `BeardifierMarker (euk$b)`, `Marker (euk$m)` — return 0 until
  structures phase; terrain must match in structure-free areas first.

Data decision (needs operator call, fits clean-room rule "study semantics,
don't port code"): the router tree + spline point tables + noise registry are
*data*. Two options: (a) dev-time extractor script reads the jar's
`data/minecraft/worldgen/**` JSON entries in-memory (exactly like the prior
report pass did) and emits a Rust source file of const tables with provenance
comment — data transcribed, no Mojang code; (b) hand-type the ~35 density
files + `overworld.json` router by eye from summaries. Recommend (a): the
spline tables are too numerous to hand-type reliably, and option (a) is
auditable. `TODO-extract` (data pass, not disasm): full numeric trees of
`overworld/continents|erosion|depth|ridges|factor|offset|jaggedness|
sloped_cheese|base_3d_noise`, the 15-slot router from `noise_settings/
overworld.json`, and all 60 noise `firstOctave/amplitudes`.

### P3 — Climate + biome source at column level (2 half-days)

This is the strangler slice that proves seed-equivalence *before* the storage
jump: compute Java-exact climate fields per (x,z) column and select the biome
the way `MultiNoiseBiomeSource.getNoiseBiome` does, sampling depth at a
column Y (surface estimate). Storage stays 64-high; only `biome_at` changes.

- `Climate (dxx)`: ✅ `quantizeCoord(f)` = `(long)(f * 10000.0f)` (f2l
  truncation toward zero — opcode `fmul`+`f2l` seen), `unquantizeCoord(l)` =
  `(float)l / 10000.0f`. `PARAMETER_COUNT` field exists (value TODO from
  `<clinit>`).
- `Climate$Parameter (dxx$b)`: (min,max) longs; `point(f)`/`span(f,f)` build
  via quantize; `distance(v)` = 0 inside [min,max], else gap.
  `TODO-extract dxx$b.a(J)J` to confirm clamping edges.
- `Climate$ParameterPoint (dxx$d)`: ✅ `fitness(target)` decoded from
  bytecode: `square(dist_temp)+square(dist_humidity)+square(dist_cont)+
  square(dist_erosion)+square(dist_depth)+square(dist_weirdness)+
  square(offset)` — plain sum of squares, all six parameters weight 1,
  offset is the point's own long offset squared. Selection = argmin fitness
  over the parameter list (RTree in `Climate$RTree (dxx$e)` is an
  optimization; linear scan over ~65–200 points is fine and equivalent —
  tie-breaking = first-minimum wins; `TODO-extract dyb.getNoiseBiome` to
  confirm tie behavior).
- `OverworldBiomeBuilder (dye)` parameter tables — ✅ extracted from
  `<init>` bytecode (f32 ldc spans, pre-quantization):
  - temperatures: `[-1,-0.45), [-0.45,-0.15), [-0.15,0.2), [0.2,0.55), [0.55,1]`
  - humidities: `[-1,-0.35), [-0.35,-0.1), [-0.1,0.1), [0.1,0.3), [0.3,1]`
    (+one further span to 1.0 boundary — see TODO)
  - erosions: `[-1,-0.78), [-0.78,-0.375), [-0.375,-0.2225),
    [-0.2225,0.05), [0.05,0.45), [0.45,0.55), [0.55,1]`
  - continentalness named spans begin: `-1.2..-1.05, -1.05..-0.455,
    -0.455..-0.19, -0.19..-0.11, -0.11..0.55, -0.11..0.03, 0.03..0.3, 0.3..1`
    (mushroom-fields/deep-ocean/ocean/coast/inland/near-inland/mid-inland/
    far-inland fields `dye.u..B`).
  `TODO-extract dye.<init>` continuation past the erosions array
  (continentalness/weirdness named params, `FROZEN_RANGE/UNFROZEN_RANGE`,
  `temperatures[5]/humidities[6]/erosions[7]` exact lengths, and the static
  constants `VALLEY_SIZE, LOW_START, HIGH_START/END, PEAK_SIZE/START/END,
  NEAR/MID/FAR_INLAND_START, EROSION_INDEX_1/2_START,
  EROSION_DEEP_DARK_DRYNESS_THRESHOLD, DEPTH_DEEP_DARK_DRYNESS_THRESHOLD`)
  plus `dye.addBiomes` composition order: `addOffCoastBiomes(c) →
  addInlandBiomes(d) → addPeaks(a) → addHighSlice(b) → addMidSlice(c) →
  addLowSlice(d) → addValleys(e) → addUndergroundBiomes(e)` (method ids from
  mappings), and the pickers (`pickMiddleBiome`, `pickPeakBiome`,
  `pickSlopeBiome`, `pickBeachBiome`, `pickBadlandsBiome`, …). The full
  parameter-point list is generated by these calls — replicate the *calls*,
  not a hand-copied point list (65 biomes × 7 fields by hand is error-prone;
  the generator code path is ~40 lines of span arithmetic).
- `Climate$Sampler (dxx$f)`: holds the 6 router densities
  (temperature, humidity, continentalness, erosion, depth, weirdness) +
  spawnTarget list; `sample(x,y,z)` evaluates each. ✅ field order from
  mappings. Depth is Y-dependent (`depth = y_clamped_gradient(1.5@−64 →
  −1.5@320) + offset`), so column biome needs a Y: use preliminary surface
  Y from `find_top_surface` (P2) — and note vanilla `MultiNoiseBiomeSource`
  samples at quart coordinates (x>>2) with biome cells of 4×4; for
  column-level equivalence we sample at the surface cell. `TODO-extract
  dyb.getNoiseBiome` to confirm quart behavior + whether temperature is
  adjusted by... (temperature density already includes any modifiers in the
  router data).
- Spawn: `Climate.findSpawnPosition (dxx.a(List,Sampler))` +
  `Sampler.findSpawnPosition (dxx$f.a)` — `TODO-extract` both (search radius,
  `spawn_target` points from noise settings, ocean rejection). Roadmap
  criterion "same spawn" needs this; do it in this phase or the next.

Deliverable: `biome_at(x,z) -> BiomeId` (u16 registry id, not the 7-enum)
seed-identical to Java at operator-sampled points (§3). Surface recipes still
keyed off the old 7 biomes via a temporary mapping until P6 widens blocks.

### P4 — Height/storage/save jump: 64 → 384, y −64..319 (3–4 half-days) ⚠ big-bang

Do this **after** P3 proves column equivalence, and **before** caves/ores go
to true Y (otherwise every save written in between is thrown away).

- `CHUNK_Y 64 → 384`, `MIN_Y = -64`; index math `(y+64)*256 + …`; audit every
  `0..CHUNK_Y`, `y<0`, `y>=CHUNK_Y` site (world, mesher, raycast, player
  physics `get_block(x,-1,z)==Air` assumptions, spawn Y, light BFS seeds).
  `SEA_LEVEL 30 → 63`.
- Light memory: today 3 × `Vec<u8>` of 16384/chunk → 3 × 98304. Must land
  with (or just before) this phase: nibble-packed light (optimization
  strategy §2) at minimum, ideally section palettes for blocks. Budget this
  inside P4, not after — a naive 384 `Vec<u8>` world will fall over on the
  target weak-PC goal.
- Save format v2: design before writing chunks in the new format:
  version bump `SAVE_FORMAT_VERSION 1 → 2`; per-chunk file needs min_y/height
  metadata (or fixed 384 + palette sections). Recommend section-palette
  format now (16-height sections × 24) — retrofitting compression later is
  another migration. **Migration decision required from operator:**
  `load_meta` currently *rejects* mismatched versions (returns `None`, world
  list hides it). Options: (i) v1 worlds unsupported in 1.0 (clean bump, old
  saves orphaned — say so in release notes), (ii) convert v1 columns:
  v1 y0..63 → v2 y −34..29 (offset −34 keeps v1 sea 30 → Java −4?? no good
  anchor) or v1 surface columns re-based so v1 y=30 (old sea) → v2 y=63:
  `y_v2 = y_v1 + 33`, i.e. old terrain sits at −33..96 in new space with air
  above — playable but geologically disconnected from regenerated neighbors
  (visible seams at chunk borders where old meets new generation). Recommend
  (i) for 1.0 with a loud version-mismatch message instead of silent hide,
  unless operator has saves worth keeping.
- `World` gains `min_y` awareness in `generate_chunk`: column fill from
  density sign (P5 will add caves; at P4 it's still solid-below-surface):
  sample `final_density` per (x, y, z) on the 4×8×4 interpolated grid,
  top block at first y where density ≤ 0. Bedrock: surface rule
  `vertical_gradient` (true at ≤ above_bottom 0, false ≥ 5) handled in P6;
  for P4 keep flat bedrock −64..−61 as placeholder, note divergence.
- Player spawn fall: with true heights up to 319/max terrain ~200+, spawn
  finder (P3) + safe-landing logic must handle mountains.

Deliverable: same seed → same surface height function as Java at sampled
columns (§3 standing-Y oracle), in a 384-high world, v2 saves round-trip.

### P5 — Caves, aquifers, carvers (3–4 half-days)

- Density caves first (they're part of `final_density`): the 6 cave density
  files (`entrances`, `noodle`, `pillars`, `spaghetti_2d`,
  `spaghetti_2d_thickness_modulator`, `spaghetti_roughness_function`) —
  data pass from P2 covers their trees. `QuantizedSpaghettiRarity (eux$a)`
  in `NoiseRouterData (eux)` suggests spaghetti rarity quantization —
  `TODO-extract eux` static init for the rarity table.
- Aquifers: `Aquifer$NoiseBasedAquifer (euc$c)` + `FluidStatus (euc$b)` +
  `FluidPicker (euc$a)`: barrier noise creates pockets; flooded/spread/lava
  densities decide fluid + level. `TODO-extract euc$c` constructor +
  `computeFluid` (barrier threshold, fluid-level lerp, lava depth cutoff).
  Aquifers need the preliminary surface level (P2 `find_top_surface`) —
  another reason that node lands early.
- Carvers: `CaveWorldCarver (ewt)` / `CanyonWorldCarver (ewo)` via
  `ConfiguredWorldCarver (ewu)` + `CarvingContext (ewr)`. **Verify actual
  role in 1.21.11 first** — `TODO-extract eut (NoiseBasedChunkGenerator)`
  carver application points (`carve` / `applyCarvers`?) and check whether
  configured carvers in biome generation settings still run per-biome
  (`BiomeGenerationSettings` carver list) or are legacy. Canyon carvers were
  historically placed features; confirm before implementing. Carvers run
  after terrain fill, before features, with `setDecorationSeed`-family
  reseeding per carver.
- Order inside chunk generation must mirror Java: terrain (density +
  aquifers) → carvers → structures (P8) → features/ores (vegetation last)
  → light. `TODO-extract eut` stage order (`fillFromNoise`, `buildSurface`,
  `applyCarvers`, `generateFeatures`…) — one disasm slice, high value.

### P6 — Surface rules + block palette completion (2–3 half-days)

- Implement `SurfaceRules (evh)` evaluator: condition types from prior
  report §6 census (sequence/condition/block/stone_depth/water/y_above/
  temperature/biome/bandlands/steep/hole/noise_threshold/
  vertical_gradient/above_preliminary_surface) against
  (preliminary surface, final surface, water level, biome, Y, noise values).
  Data: the `surface_rule` tree inside `overworld.json` (data pass).
  `TODO-extract evh` rule-source construction only if the JSON tree shape is
  ambiguous — data-first.
- Block additions (append ids, never renumber — existing save compat within
  v2): granite, diorite, andesite, tuff, gravel, coarse_dirt, podzol, clay,
  terracotta + badlands set (orange/white/yellow…), red_sand, red_sandstone,
  snow, snow_block, ice, packed_ice, powder_snow, mycelium, mud, calcite,
  deepslate variants of ores (deepslate_coal_ore etc. — 8 more ids),
  raw blocks dropped by ores not needed yet. Each needs: enum variant,
  id/name maps, hardness/drop, atlas tile (resourcepack provides most).
  Stone-variant distribution (blob shapes underground) = placed features in
  P8 scope or simple noise-threshold blobs here — flag decision.
- Replace P3's temporary 7-biome surface recipes with rule-tree output.

### P7 — Ores at true Y (1–2 half-days)

- Delete the remapped `ORE_ROWS` hack table; implement placed-feature ore
  generation: per biome's feature list order (`addDefaultOres (rv)` in
  `OreFeatures` + biome generation settings), per placed feature:
  `WorldgenRandom.setDecorationSeed(worldSeed, chunkX, chunkZ)` once per
  decoration pass (confirm exact reseed points via `TODO-extract eut`
  decoration stage), then per-feature attempts: count tries, height rule
  (uniform/trapezoid over absolute/above_bottom/below_top in −64..319 box),
  random-walk vein placement with `discard_chance_on_air_exposure`, host
  tag match (stone vs deepslate tag → correct ore variant).
- Data pass: 32 configured ore files (size/discard/targets) + placed files
  (tries/height/rarity filters) — numbers already summarized in prior
  report §4; full placed-feature JSONs via the P2 data pass.
- Large veins: `OreVeinifier (eva)` + router `vein_toggle/vein_gap/
  vein_ridged` slots + `ore_vein_a/b/ore_veininess` noises — density-stage,
  gated by `ore_veins_enabled`. `TODO-extract eva` (vein type selection by
  ridged/gap values, block swap rules) + where `NoiseChunk (euu)` invokes it
  during fill. Do after small ores prove out.

### P8 — Vegetation features + structures (defer; 5+ half-days, likely post-1.0 core)

- Placed features per biome (trees with species placers — trunk placers
  straight/fancy/mega_jungle/dark_oak, foliage placers blob/spruce/pine/
  jungle/dark_oak/fancy from prior report §5; weighted counts; heightmap +
  surface-water-depth + biome filters), flowers/grass patches, lakes,
  springs, icebergs, fossils… This is a large zoo; implement the generic
  placed-feature runner (count/rarity/heightmap filters/RandomSource draw
  order) + tree placers first, patches second.
- Structures: structure sets, jigsaw pools, `Beardifier (eud)` (density
  marker `euk$b` + rigid `eud$a`), `setLargeFeatureSeed` per structure,
  `ChunkGeneratorStructureState (eqh)` start determination. Recommend
  explicitly scoping structures out of the first 1.0 worldgen milestone —
  they are the largest remaining system and terrain/biome equivalence (§3)
  does not depend on them except near structure sites (beardifier).

---

## 3. Equivalence test strategy (no jar-generated reference data)

Constraint: we cannot generate reference worlds from the Java jar (no running
decompiled/server harness in this workflow). Available oracles, cheapest
first:

1. **Deterministic-formula unit vectors (free, run in CI).** For RNG and
   noise/climate math, the *algorithm itself* is the oracle: write a tiny
   independent reference (e.g. a Python script kept in `tools/`) implementing
   Xoroshiro128++ / Perlin octave summation / Climate fitness from the
   extracted constants, generate expected vectors (nextLong streams for seed
   0/1/1337/−1, `quantizeCoord` tables, fitness of hand-picked parameter
   points, spline midpoints at known inputs, blended-noise outputs at fixed
   points), and assert the Rust code matches bit-for-bit (f64 equality).
   This catches implementation slips without any Java run. Caveat: both
   implementations are mine — it proves self-consistency + extracted-constant
   fidelity, which is exactly the part that must be right before operator
   samples mean anything.

2. **Operator-collected Java samples (the ground-truth oracle).** The
   operator runs real Minecraft Java 1.21.11 (already installed), creates a
   world with a fixed seed (suggest `1337` + one large random long), and
   records a small CSV we commit as a test fixture (provenance: "collected
   in Java 1.21.11 client, seed …, date …"):
   - *Height + biome per column:* teleport on a grid (e.g. every 128 blocks,
     x/z ∈ [−1024, 1024], ~289 points — 10 minutes of teleports, or fewer:
     17×17 at 256 spacing), let the game place the player on the surface,
     read F3: XYZ + biome name (F3 shows biome at player position). Standing
     Y − 1 = surface height (feet Y minus 1; note swimming/flying states
     corrupt this — stay on land points, skip ocean columns or record
     "ocean" with sea-floor via spectator dive only if cheap).
   - *Spawn:* record spawn XYZ from a fresh world (F3 at first spawn).
   - *Screenshots:* at 3–5 scenic points, same-seed Java screenshot +
     our screenshot from the same coords/angles/time — visual diff by eye
     (mountains vs plains regime errors are obvious).
   Our test then asserts: `height_at(x,z)` == recorded surface Y ±0 for
   land points (exact is achievable — density sign at integer Y is
   deterministic), `biome_at(x,z)` == recorded biome (exact at surface
   sampling point; allow a documented mismatch class for beach/coast cells
   if the Y-convention differs — investigate, don't silently tolerate).
   289 points is enough to catch wrong-noise-registry-order or wrong-spline
   bugs (they decorrelate immediately) while staying cheap to collect.
   Optional upgrade if operator is willing: also record F3 biome at a few
   underground points (spectator, /tp into a cave) — only after P5.

3. **Statistical distribution checks (free).** Over 1M sampled columns for a
   few seeds: biome frequency, height histogram (land fraction, mean/max),
   ore blocks per chunk by type. Compare against (a) frequencies computed
   from the operator's grid sample, (b) ordering sanity from prior report
   data (e.g. emerald rarity, jungle tree counts/chunk when P8 lands).
   Catches scale/weight errors (wrong firstOctave sign, xz_scale misread)
   before exact-point tests would even be debuggable.

4. **Internal determinism regression (existing style).** Same-seed two-world
   equality over multi-chunk areas (already the house test style in
   `world.rs`), chunk-border seam checks (adjacent chunks generate identical
   border columns regardless of generation order — critical once blend
   nodes exist), save/load round-trip per format version.

What we explicitly do **not** claim: block-for-block equality of a whole
Java world (we have no Java world dump, and P6/P8 fidelity determines
block-level identity). The equivalence claim per phase is scoped: P3 =
biome+height at sampled columns; P4 = heightmap everywhere sampled;
P5 = cave presence at sampled underground points (operator screenshot +
our block query at the same coords); P7 = ore *distribution* (can't sample
single blocks cheaply in Java without exposing the world — distribution is
the honest oracle here).

---

## 4. Risks and ordering

1. **Height + save format is the one big-bang.** `CHUNK_Y` is woven through
   index math, bounds checks, mesher, light arrays, physics, spawn, and the
   raw-bytes save format (`put_chunk_bytes` accepts exactly 16384 bytes).
   Landing it as its own phase (P4) *after* column-level proof (P3) and
   *before* true-Y content (P5/P7) minimizes throwaway work — but it cannot
   be split further: half-height storage with Java Y coordinates would need
   a `min_y` offset anyway, which is most of the churn. Budget the light
   nibble/sections work inside P4; a 6× light-memory spike on the weak-PC
   target is the main perf risk, and the optimization strategy doc already
   prescribes nibble light + section palettes.
2. **Save compatibility:** v1 → v2 is a hard break either way (16384 →
   98304 bytes/chunk raw, or a sectioned format). Current loader silently
   hides mismatched versions — replace with an explicit "old format"
   message. Decision needed: convert-on-load (seam artifacts, §P4) vs
   clean break. Recommendation: clean break for 1.0, keep the converter as
   a documented post-1.0 nicety. Also: do not let dev saves in v2 format
   accumulate before the format is frozen inside P4.
3. **Float determinism:** Java worldgen is f64 with specific summation
   order (octave loops, spline evaluation, trilinear interpolation). Rust
   f64 matches IEEE at the op level; mismatched *order* still diverges.
   Mitigation: mirror loop structure from extracted bytecode, never
   "optimize" a summation without an equivalence test (optimization
   strategy doc's law 2). Our current f32 `Noise2` must not leak into the
   new path.
4. **Chunk-border blending:** vanilla `blend_density` smooths noise-version
   seams near borders using cross-chunk state. Point-evaluation will
   mismatch there until blend state is modeled (`TODO-extract eut/euu`).
   Keep border columns flagged in tests rather than chasing early.
5. **Biome sampling Y:** Java biome is a 3D field (depth depends on Y,
   sampled on 4×4×4 quart cells). Column biome "at surface" is a
   convention we choose; if operator samples disagree systematically
   (e.g. beach/ocean edges), the fix is sampling-Y (preliminary vs final
   surface), not threshold tweaks — we have no thresholds to tweak once
   P3 is literal.
6. **Data extraction legality/process:** constants and JSON data values are
   observable behavior (the roadmap's stated basis), reimplemented in our
   own structures — the extractor must never emit decompiled Java. Keep the
   extractor (if adopted) reading only `data/**` entries from the jar zip,
   and record provenance in generated-file headers.
7. **RNG consumption order:** `PerlinNoise`/`ImprovedNoise` construction
   consumes the world RNG in registry order; any skipped/short-circuited
   octave (e.g. zero amplitude handling, `mergeAmplitudes` in NormalNoise)
   shifts every subsequent noise. This is the highest-leverage unknown —
   P1 extraction of the constructors is on the critical path and should not
   be approximated from memory of older versions (1.21.11 may differ).

Recommended order: **P0 → P1 → P2(data+evaluator) → P3 (column proof) →
P4 (384 + save v2 + nibble light) → P5 (caves/aquifers/carvers) → P6
(surface/blocks) → P7 (ores true-Y) → P8 (features/structures, deferred).**
P6 block additions (granite set etc.) can start in parallel with P4/P5
since they're additive ids — but surface-rule *evaluation* needs P4's
preliminary-surface plumbing.

---

## 5. Effort estimate + recommended first slice

Half-day = one focused ~4h block incl. tests. Estimates exclude operator
sample collection (~1h, overlappable).

| Phase | Slices | Notes |
|---|---|---|
| P0 RNG primitives | 1 | + formula vectors |
| P1 Noise primitives | 2 | Improved/Perlin/Normal (1), Blended (1) — constructor extraction is the risk |
| P2 Density evaluator + data pass | 3 | evaluator core (2), data extraction/transcription (1) |
| P3 Climate + biome source (column) | 2 | dye generator calls + sampler; spawn finder (0.5 of it) |
| P4 Height 384 + save v2 + light nibble | 4 | the big-bang; includes format design |
| P5 Caves + aquifers + carvers | 4 | density caves (2), aquifer (1), carver verify+impl (1) |
| P6 Surface rules + blocks | 3 | evaluator (1), block ids/tiles (1), recipe swap (1) |
| P7 Ores true-Y + large veins | 2 | small veins (1), OreVeinifier (1) |
| P8 Features + structures | 6+ | recommend post-1.0-core; trees-only sub-slice = 2 |

Total to P7: ~21 half-days ≈ 10–11 working days of focused effort (real-world
×1.5–2 with debugging against operator samples → plan 3–4 weeks). P8 is a
second program of work, not a tail.

**Recommended first shippable slice: P0+P1 (RNG + noise primitives with
formula-vector tests), ~3 half-days.** Rationale: zero behavior change to the
existing world (new modules, tested in isolation, mergeable immediately),
unblocks every later phase, and its tests are fully self-oracleable (no
operator time needed). It also front-loads the riskiest unknowns (constructor
RNG-consumption order) while they're cheap.

Second slice (first *visible* proof): **P2-subset + P3** — density evaluator
covering only the climate/continent fields (`temperature, vegetation,
continents, erosion, depth, weirdness, offset` + splines/factor/jaggedness),
`OverworldBiomeBuilder` point generation, and `biome_at(x,z)` compared
against the operator's F3 grid. Shippable as: real Java biomes drive our
existing surface recipes (via temporary mapping), terrain heights unchanged.
If that grid matches ~100%, seed-equivalence of the whole noise stack is
proven column-wise before the storage jump — the cheapest possible
de-risking of P4/P5.
