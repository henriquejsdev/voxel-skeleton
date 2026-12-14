# Vanilla 1.21.11 worldgen data → our v0.6 generation slice

Method: in-memory reads only, via PowerShell `System.IO.Compression.ZipFile`
(`OpenRead`, stream-read per entry). Nothing extracted or copied into the
project, nothing executed, no classes decompiled. Jar confirmed:
`C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar`,
`version.json` inside it reports id `1.21.11`, world version 4671,
protocol 774. This report goes deeper than the 2026-12-12 shallow pass
(same jar): noise router structure, density-function concepts, full biome
climate/spawner set, ore replaced-host tags, tree placers, surface-rule
census — then a concrete adoption plan for our engine
(`voxel-skeleton`: chunk 16×64×16, `SEA_LEVEL = 30`, heightmap `fbm`
height 34±10 clamped 4..56, `Noise2` value-noise in `src/noise.rs`,
blocks ids 0..12 in `src/block.rs`: air, grass, dirt, stone, planks, log,
leaves, sand, glass, water, bedrock, cobblestone, crafting_table;
terrain+trees in `src/world.rs::generate_chunk`).
All constants below are summarized in my own words/tables; no JSON file
is reproduced whole.

---

## 1. Noise settings: the overworld router

`data/minecraft/worldgen/noise_settings/overworld.json` top level:
`sea_level = 63`, `default_block = minecraft:stone`,
`default_fluid = minecraft:water`, plus a `noise` sub-object giving the
vertical cell grid (`min_y = -64`, `height = 384`, `size_horizontal = 1`,
`size_vertical = 2` — i.e. vanilla Y spans −64…319 in 384 rows),
`aquifers_enabled`, `ore_veins_enabled`, `disable_mob_generation`,
`legacy_random_source`, `spawn_target`, `surface_rule`, and the
`noise_router` with **15 slots**. In my own words, the graph:

| Router slot | Kind | Role (sampled shape) |
|---|---|---|
| `temperature` | shifted_noise | climate field; noise `minecraft:temperature`, `xz_scale 0.25`, `y_scale 0` (purely 2D), sample point warped by `shift_x`/`shift_z` fields, `shift_y 0` |
| `vegetation` | shifted_noise | humidity analogue; same shape (`minecraft:vegetation`, 0.25 × 0) |
| `continents` | file ref | `overworld/continents` — land/ocean field (low-freq shifted noise, below) |
| `erosion` | file ref | `overworld/erosion` — ruggedness field |
| `depth` | file ref | `overworld/depth` — essentially "how far below the top are we": a Y ramp (1.5 at Y −64 → −1.5 at Y 320) plus the `offset` field |
| `ridges` | file ref | `overworld/ridges` — ridge/mountain noise |
| `preliminary_surface_level` | inline `find_top_surface` | approximate surface height per column: scans a density expression (base 3D noise blended with a Y-clamp gradient at the bottom) over `lower_bound -64` up to a clamped/blended upper estimate, 8-high cells. Used by surface rules and aquifers, not the final terrain |
| `final_density` | inline tree | the terrain solidity function: `min( squeeze( const × interpolated( blend_density( add(...) ) ) ), caves/noodle )`. Positive ⇒ solid. The inner blend wraps the sloped-cheese cave/terrain mass; a separate noodle-cave density caps it |
| `barrier`, `fluid_level_floodedness`, `fluid_level_spread`, `lava` | plain `noise` | aquifer inputs: `aquifer_barrier` (xz 1.0, y 0.5), fluid-level flooded/spread (y ≈0.67 / 0.714), lava (1.0/1.0) — all 3D, finer than climate |
| `vein_toggle` | interpolated `range_choice` on Y | large-vein switch: inside Y range [−60, 51) it uses the `ore_veininess` noise, outside it is constant 0 |
| `vein_gap` | plain noise | `ore_gap`, xz/y scale 1.0 |
| `vein_ridged` | add/max/abs of two interpolated range_choices | ridged combination of `ore_vein_a` / `ore_vein_b` noises, gated to the same Y window |

Referenced density files sampled:

- `overworld/continents`, `overworld/erosion`, `overworld/ridges` are each
  `flat_cache(cache_2d(shifted_noise(<field noise>, shift_x, 0, shift_z,
  xz_scale 0.25, y_scale 0)))` — i.e. the 2D climate/continent fields are
  domain-warped by the shared `offset` noise (see §2).
- `overworld/depth` = `add(y_clamped_gradient(from 1.5 @ −64 to −1.5 @ 320),
  overworld/offset)`.
- `overworld/sloped_cheese` = `add( mul(const, quarter_negative(
  mul(add(depth, mul(jaggedness, factor)), factor)) ), base_3d_noise )` —
  terrain "cheese" mass that slopes with depth and is roughened by the
  3D base noise.
- `overworld/base_3d_noise` is the legacy `old_blended_noise`
  (xz_scale 0.25, y_scale 0.125, xz_factor 80, y_factor 160, smear 8) —
  the fine 3D lumpiness of caves/terrain.
- `overworld/factor` / `offset` / `jaggedness` are cache-wrapped
  arithmetic over splines keyed on `continents` (and nested splines keyed
  on `erosion`): they turn the continent value into terrain shaping
  amplitudes. Sampled spline over `continents` (10 points, input −1.1…1.0):
  flat-ish shelves near −0.12…−0.22 in the ocean range, then several
  points whose value is itself a sub-spline over `erosion`. So continents
  selects a regime, erosion fine-tunes it.

Takeaway: vanilla terrain is **not** a heightmap — it is a 3D density
field whose surface emerges where the field crosses zero, modulated by
continent/erosion/depth spline shaping and capped by cave densities.
Our clone's heightmap is a deliberate simplification (§7.5).

## 2. Density functions: inventory and concepts

`data/minecraft/worldgen/density_function/` holds only **35 files**:
root 4 (`shift_x`, `shift_z`, `y`, `zero`), `overworld/` 16,
`overworld_large_biomes/` 7, `overworld_amplified/` 5, `end/` 2,
`nether/` 1. The `overworld/` set = the shaping fields above plus
`caves/` (entrances, noodle, pillars, spaghetti_2d + its thickness
modulator, spaghetti roughness). Type census across those 35 files
(counts of every `type` node): add 50, mul 37, noise 19, flat_cache 16,
blend_alpha 12, cache_once 12, cache_2d 11, spline 9, abs 6,
y_clamped_gradient 6, shifted_noise 5, range_choice 5, interpolated 4,
max 3, quarter_negative 3, weird_scaled_sampler 3, old_blended_noise 3,
blend_offset 3, half_negative 3, cube 2, clamp 2, min 1, shift_a/shift_b 1
each, end_islands 1.

Concepts, in my own words:

- **`noise`** — samples a registered Perlin field
  (`worldgen/noise/*.json`, 60 files). Each declares `firstOctave`
  (lowest octave exponent; octave *k* has frequency 2^(firstOctave+k)
  per block before this node's `xz_scale`/`y_scale` multipliers) and a
  sparse `amplitudes` list (0 = octave skipped). Sampled:
  temperature firstOctave −10 (dominant octaves ≈1st, 2nd, 5th),
  vegetation −8, continentalness −9 (many octaves), erosion −9,
  offset −3 (fine grain — it is the domain warp), aquifer_barrier −3,
  cave_entrance −7, noodle −8. Low firstOctave + xz_scale 0.25 is why
  climate/continent features span hundreds of blocks.
- **`shifted_noise`** — `noise` sampled at a displaced point
  (`shift_x/y/z` are themselves density functions). `shift_x`/`shift_z`
  files = `flat_cache(cache_2d(shift_a/shift_b(offset)))`: the shared
  offset field warps every climate/continent sample. `y` file is a
  `y_clamped_gradient` from −4064 @ −4064 to 4062 @ 4062 (identity-like
  Y passthrough); `zero` is the constant-0 function used as a no-op shift.
- **`y_clamped_gradient`** — linear ramp between `from_value@from_y`
  and `to_value@to_y`, clamped outside the interval. Used for depth and
  bedrock-style fades.
- **`spline`** — a smooth curve: `coordinate` (another density) mapped
  through sorted `(location → value)` points; a point's value may be a
  constant or a nested spline over a second field. This is how
  continent/erosion regimes become terrain amplitudes.
- **`interpolated`** — trilinear interpolation of a 3D density between
  grid-cell corners (cheap smooth 3D). `final_density` and the vein
  fields use it.
- **`blend_density` / `blend_alpha` / `blend_offset`** — smooth
  cross-fades between old and new noise versions near chunk borders.
  Semantics-preserving nicety; irrelevant to a clean-room clone.
- **caches** (`flat_cache`, `cache_2d`, `cache_once`) — memoization only.
- **`range_choice`** — if input ∈ [min, max) use `when_in_range`, else
  `when_out_of_range` (the vein Y-gating).
- Arithmetic shaping: `add/mul/min/max/abs/clamp/squeeze/cube/
  quarter_negative/half_negative/invert` — cheap curve bending of fields.

None of this needs porting literally; §7 keeps only the *roles*:
low-freq continent height, two 2D climate fields, optional warp.

## 3. Biomes (the 10 sampled)

All ten: `effects` contains **only** `water_color = #3f76e4` — no
`sky_color`/`fog_color` keys in these 1.21.11 JSONs (sky/fog tinting is
not a per-biome-JSON field here). Climate:

| Biome | temp | downfall | precip | Creature spawns (weight:maxCount) | Monster divergence from the common pool |
|---|---|---|---|---|---|
| plains | 0.8 | 0.4 | yes | sheep12, pig10, chicken10, cow8, horse5, donkey1 | common pool (below) |
| desert | 2.0 | 0.0 | **no** | rabbit12, camel1 | husk80, parched50, skeleton50 (zombie19) |
| forest | 0.7 | 0.8 | yes | sheep/pig/chicken/cow + wolf5 | common pool |
| snowy_plains | 0.0 | 0.5 | yes (snow) | rabbit10, polar_bear1 | stray80, skeleton20 |
| taiga | 0.25 | 0.8 | yes | farm four + wolf8, rabbit4, fox8 | common pool |
| jungle | 0.95 | 0.9 | yes | farm four ×2 entries (chicken listed twice), parrot40, panda1 | common + ocelot2 filed under monster |
| ocean | 0.5 | 0.5 | yes | none; water: cod10 (ambient), squid1, dolphin1, nautilus5 | common pool + drowned5 |
| river | 0.5 | 0.5 | yes | none; salmon5 ambient, squid2 | common pool but drowned100 |
| mushroom_fields | 0.9 | 1.0 | yes | mooshroom8 only | **no monsters at all** |
| deep_dark | 0.8 | 0.4 | yes* | none | **every category empty** |

Common monster pool (plains/forest/taiga/ocean/river base):
spider100, zombie90–95, skeleton100, creeper100, slime100,
zombie_villager5, zombie_horse5, enderman10, witch5 — weights are
relative picker weights, not counts or percents; group sizes are mostly
1–4. `ambient` everywhere = bat8; `underground_water_creature` =
glow_squid 4–6. *deep_dark has precipitation=true in JSON but is an
underground biome; its vegetation step (generation step 9) oddly lists
the same plains refs (tall grass patch, plains trees, plains flowers) —
inert in practice underground, noted as observed.

Feature step 9 (vegetation) per biome, filtered to trees/flowers/grass:
plains → `trees_plains, flower_plains, patch_grass_plain,
patch_tall_grass_2`; desert → `flower_default, patch_grass_badlands,
patch_dry_grass_desert` (no trees); forest →
`trees_birch_and_oak_leaf_litter, forest_flowers, flower_default,
patch_grass_forest`; snowy_plains → `trees_snowy, flower_default,
patch_grass_badlands`; taiga → `trees_taiga, flower_default,
patch_grass_taiga_2`; jungle → `trees_jungle, flower_warm,
patch_grass_jungle`; ocean/river → `trees_water` + seagrass variants;
mushroom_fields → no step-9 tree/flower/grass hits at all.

## 4. Ores: configured veins + placed bands + hosts

Configured `ore_*` (32 files total in the jar; the 8 overworld families
requested): vein `size` = max blocks placed per attempt (random walk),
`discard_chance_on_air_exposure` = probability to abort when the walk
touches air. Every overworld family has exactly two targets:
`tag_match minecraft:stone_ore_replaceables → <ore>` and
`tag_match minecraft:deepslate_ore_replaceables → deepslate_<ore>`.
Tag contents sampled: stone tag = **stone, granite, diorite, andesite**;
deepslate tag = **deepslate, tuff**. (Nether ores target `netherrack`
directly; out of scope here.)

| Family / variant | size | discard | Placed tries/chunk (vanilla) | Vanilla height rule |
|---|---|---|---|---|
| coal (upper) | 17 | 0 | 30 | uniform Y 136…top |
| coal_buried (lower) | 17 | 0.5 | 20 | trapezoid 0…192 |
| iron | 9 | 0 | 90 upper + 10 middle | trap. 80…384 / trap. −24…56 |
| iron_small | 4 | 0 | 10 | uniform bottom…72 |
| copper_small | 10 | 0 | 16 | trapezoid −16…112 |
| copper_large | 20 | 0 | 16 | trapezoid −16…112 |
| gold (extra) | 9 | 0 | 50 | uniform 32…256 |
| gold_buried | 9 | 0.5 | 4 (+ lower: uniform-count 0–1 tries, uniform −64…−48) | trapezoid −64…32 |
| redstone | 8 | 0 | 4 | uniform bottom…15 |
| redstone (lower) | 8 | 0 | 8 | trapezoid above_bottom −32…32 |
| lapis | 7 | 0 | 2 | trapezoid −32…32 |
| lapis_buried | 7 | 1.0 | 4 | uniform bottom…64 |
| diamond_small | 4 | 0.5 | 7 | trapezoid above_bottom −80…80 |
| diamond_buried | 8 | 1.0 | 4 | trapezoid above_bottom −80…80 |
| diamond_medium | 8 | 0.5 | 2 | uniform −64…−4 |
| diamond_large | 12 | 0.7 | rarity_filter 1/9 chunks | trapezoid above_bottom −80…80 |
| emerald | 3 | 0 | 100 | trapezoid −16…480 (most tries land in air above terrain — that is the rarity mechanism) |

Height vocabulary: `absolute` Y, `above_bottom`/`below_top` relative to
the world box −64…319, shapes `uniform` and `trapezoid` (plateau-centred
distribution). Note the above_bottom bands centred on 0 hug the world
bottom (above_bottom 0 = Y −64); remapping must clamp overflow.

## 5. Trees and surface vegetation

Configured single-species tree features sampled (trunk block / placer
with base height and random additions; foliage block / placer):

| Species | Trunk | Trunk placer (base +randA +randB) | Foliage placer |
|---|---|---|---|
| oak | oak_log | straight: 4 + 0..2 | blob r2, offset0 |
| fancy_oak | oak_log | fancy: 3 + 0..11 | fancy r2, offset4 |
| birch | birch_log | straight: 5 + 0..2 | blob r2, offset0 |
| spruce | spruce_log | straight: 5 + 0..2 (+1) | spruce: radius uniform 2–3, offset uniform 0–2, corner-thinning |
| pine | spruce_log | straight: 6 + 0..4 | pine: radius1, offset1 (narrow conical) |
| jungle_tree | jungle_log | straight: 4 + 0..8 (tall!) | blob r2, offset0 |
| mega_jungle_tree | jungle_log | mega_jungle 2×2: 10 + 0..2 (+19 two-block steps) | jungle r2 |
| dark_oak | dark_oak_log | dark_oak: 6 + 0..2 (+1) | dark_oak r0-offset style |

Per-biome tree *placement* is a `trees_*` placed feature wrapping a
`random_selector` configured feature, with a **weighted_list count**
per chunk. Sampled expectations (weighted): plains 0.05/chunk
(0×19/20, 1×1/20; selector mostly `oak_bees_005`, ⅓-chance fancy oak,
1.25% fallen oak), snowy 0.1, savanna 1.1, forest (birch+oak litter)
10.1, taiga 10.1 (selector: spruce default, ⅓ pine, fallen spruce),
**jungle 50.1** (selector: jungle_tree default, 50% jungle_bush,
⅓ mega jungle, 10% fancy oak), sparse jungle 2.1. Placement also runs
`surface_water_depth_filter + heightmap + biome` filters.

Vegetation placed-feature counts (names only, per brief):
`patch_*` **41** (incl. patch_grass_plain/forest/taiga/taiga_2/jungle/
savanna/meadow/badlands/normal, patch_tall_grass(_2), patch_large_fern,
patch_cactus(_desert/_decorated), patch_dead_bush(_2/_badlands),
patch_dry_grass_desert/badlands, sugar cane/melon/pumpkin patches…),
`*flower*` **16**, `*grass*` **24** (incl. 8 seagrass variants),
tree-ish placed **47**, `*vegetation*`/`*plant*` **10** (bamboo,
mushroom island, lush caves, warm ocean…). We will not model cross-shaped
plants in v0.6 (§7.5); counts exist to size the feature zoo we skip.

## 6. Surface rules (inside `noise_settings/overworld.json`)

The surface painter is a tree of rules evaluated top-down; first match
wins. Node census over the whole `surface_rule` tree: condition 137,
block 100, sequence 48, biome 39, noise_threshold 33, stone_depth 23,
water 20, y_above 10, steep 5, not 4, hole 3, bandlands 2,
vertical_gradient 2, above_preliminary_surface 1, temperature 1.
Result blocks painted (24 distinct): air, bedrock, calcite,
coarse_dirt, deepslate, dirt, grass_block, gravel, ice, mud, mycelium,
orange_terracotta, packed_ice, podzol, powder_snow, red_sand,
red_sandstone, sand, sandstone, snow_block, stone, terracotta, water,
white_terracotta.

Concepts in my own words:

- **`sequence`** — ordered list; **`condition`** (`if_true` test +
  `then_run` rule) — the branching glue; **`block`** — the leaf that sets
  a block state.
- **`stone_depth`** — "within N blocks of the surface" test
  (`offset`, `surface_type` floor/ceiling, `add_surface_depth`,
  `secondary_depth_range`): this builds the grass→dirt→stone sandwich
  (surface block at depth 0, subsoil for a few blocks, stone below).
- **`water`** — depth below/above water level test (ocean floors,
  beach sand); **`y_above`** — only above an anchor Y (`absolute` or
  relative), with a stone-depth multiplier (e.g. snow caps on high ground);
  **`temperature`** — freeze-line test (snow vs grass).
- **`biome`** — biome-is-in-list gate (39 uses: most surface paint is
  biome-scoped — desert sand, badlands terracotta bands, mushroom
  mycelium…); **`bandlands`** — horizontal strata bands by Y for mesa
  colours; **`steep`** — slope test (cliff faces stay stone/gravel);
  **`hole`** — "no surface above" (cave ceilings); **`noise_threshold`**
  — gate on a named noise's value band (e.g. `surface` noise patches of
  gravel/mud); **`vertical_gradient`** — probabilistic blend between two
  Y anchors (sampled: bedrock floor, true at/below above_bottom 0,
  false at/above 5); **`above_preliminary_surface`** — uses the router's
  approximate surface estimate for cheap tests.

For us: this whole apparatus collapses to a per-column recipe (§7.2).

---

## 7. v0.6 adoption plan for OUR engine

Current state to build on: `height_at = clamp(34 + fbm(x·0.012, z·0.012,
4)·10, 4, 56)`; column = bedrock@0, grass top (sand if `h ≤ SEA+1`),
dirt 3, stone, water fill to 30; trees: per-column hash chance 0.008 on
grass, margin 2, straight trunk 4–5, blob canopy (5×5 corners-cut ×2 +
3×3 ×2) — i.e. today every column is oak-blob at forest density.

### 7.1 Y-remap: vanilla −64…319 → our 0…63

A uniform ×(64/384) squash is wrong: it would put sea level at 10, crush
the underground to ~11 rows, and make surface relief ±2 blocks. Instead
use a **piecewise-linear remap anchored on landmarks**, matching our
actual height distribution (surface concentrated just above sea 30):

| Vanilla Y | −64 (bottom) | 0 | 63 (sea) | 128 | 256 | 320 (top) |
|---|---|---|---|---|---|---|
| Our Y | 1 | 12 | 30 | 44 | 56 | 63 |

`y' = 30 + (y−63)·0.215` in the sea band is the main segment; below-sea
slope is 11/64 ≈ 0.172, 0…63 slope 0.286, above-128 slopes ≈0.09–0.11
(mountains compress hardest — we have no mountains). Clamp ore centres
to 1…62. Bonus alignment: vanilla deepslate terrain lives roughly
below Y 0, which maps to our **y ≤ 11** — adopt a horizontal rule
"stone at y ≤ 11 renders as the new Deepslate block", giving depth
readability for free and a natural host split for ores.

Remapped ore bands (centre ranges) and **volume-corrected tries**.
Copying vanilla tries 1:1 would multiply ore density per stone block
~4× (our underground is ~30 rows vs vanilla ~127 below sea), and upper
bands waste most tries in air in both worlds. So scale tries by
band-span ratio: `E_ours = E_vanilla × (span_ours / span_vanilla)`,
implemented fractionally (floor + Bernoulli remainder per chunk).
Vein sizes and discard chances carry over unchanged.

| Ore row | Remapped Y band | Vanilla tries | Expected tries/chunk (ours) | size / discard |
|---|---|---|---|---|
| coal_buried | 12–50 | 20 | ≈4.0 | 17 / 0.5 |
| coal (upper) | 45–62 | 30 | ≈2.9 | 17 / 0 |
| iron (upper) | 34–62 | 90 | ≈10.9 | 9 / 0 |
| iron (middle) | 8–28 | 10 | ≈2.5 | 9 / 0 |
| iron_small | 1–32 | 10 | ≈2.3 | 4 / 0 |
| copper_small | 9–41 | 16 | ≈4.0 | 10 / 0 |
| copper_large | 9–41 | 16 | ≈4.0 | 20 / 0 |
| gold_buried | 1–21 | 4 | ≈0.8 | 9 / 0.5 |
| gold_lower | 1–4 | ~0.5 | ≈0.1 (fold into gold_buried; keep row, it self-rarities) | 9 / 0.5 |
| gold_extra | 21–56 | 50 | ≈7.8 | 9 / 0 |
| redstone | 1–16 | 4 | ≈0.8 | 8 / 0 |
| redstone_lower | 1–7 | 8 | ≈0.8 | 8 / 0 |
| lapis | 7–21 | 2 | ≈0.4 | 7 / 0 |
| lapis_buried | 1–30 | 4 | ≈0.9 | 7 / 1.0 |
| diamond_small | 1–17 | 7 | ≈0.7 | 4 / 0.5 |
| diamond_buried | 1–17 | 4 | ≈0.4 | 8 / 1.0 |
| diamond_medium | 1–11 | 2 | ≈0.3 | 8 / 0.5 |
| diamond_large | 1–17 | 1/9 chunks | ≈0.01 (≈1 per 90 chunks) | 12 / 0.7 |
| emerald | 9–62 | 100 | ≈16 attempts, most in air ⇒ effective rarity preserved | 3 / 0 |

Total ≈ 60 attempts/chunk before air-waste; effective placed ore is far
less (upper bands mostly miss stone). One global `ORE_DENSITY_SCALE`
const (default 1.0) multiplies all E values for play tuning.

### 7.2 Biome selection on our Noise2 + surface recipes

Add two more `Noise2` instances to `World` (derived seeds, e.g.
`seed ^ 0x7E57`, `seed ^ 0x8BAD`, keeping the existing height noise
untouched so terrain heights don't shift):

```
t01 = temp_noise.fbm(wx*0.0022, wz*0.0022, 4)*0.5+0.5   // ~450-block cells, cf. vanilla firstOctave −10
h01 = hum_noise.fbm(wx*0.0031, wz*0.0031, 3)*0.5+0.5    // decorrelated scale
temperature = -0.15 + 2.05*t01      // spans snowy…desert range
downfall    =  0.05 + 0.95*h01
```

Select once per column in the terrain loop (only meaningful on land;
`h < SEA_LEVEL` ⇒ Ocean floor, capping the tree). Thresholds in vanilla
temperature/downfall units, decision order matters:

1. `temperature ≥ 1.35 && downfall ≤ 0.35` → **Desert**
2. `temperature ≤ 0.18` → **Snowy plains**
3. `temperature < 0.48 && downfall ≥ 0.50` → **Taiga**
4. `temperature ≥ 0.82 && downfall ≥ 0.62` → **Jungle** (mushroom_fields'
   hot+soaked corner lands here too — deliberately not carved out in v0.6)
5. `downfall ≥ 0.58 && temperature ≥ 0.42` → **Forest**
6. else → **Plains**

Surface recipe per column (replaces today's fixed grass/dirt; beach rule
generalized from the existing `h ≤ SEA+1` seed):

| Case | Top block | Subsoil | Below |
|---|---|---|---|
| Ocean floor (`h < SEA`) | Sand | Sand ×1 | Stone |
| Beach (any biome, `SEA ≤ h ≤ SEA+1`) | Sand | Sand ×2 | Stone |
| Desert | Sand | Sand ×3, then Sandstone ×2 (**new**) | Stone |
| Snowy plains | SnowyGrass (**new**, snow-capped grass) | Dirt ×3 | Stone |
| Taiga | Grass | Dirt ×3 (Podzol later tier) | Stone |
| Plains / Forest / Jungle | Grass | Dirt ×3 | Stone |

Water fill unchanged. Stone at `y ≤ 11` → Deepslate (**new**) everywhere
(below the subsoil only — subsoil dirt can poke below 11 on low columns,
which is fine).

New blocks to append (ids continue 13+, never renumber; each needs enum
variant, id/name/canonical maps, hardness/drop row, atlas tile):
13 Sandstone, 14 SnowyGrass, 15 Cactus (decoration-only in v0.6: column
1–3 on desert/beach sand, no damage mechanic yet), 16 Deepslate,
17 CoalOre, 18 IronOre, 19 CopperOre, 20 GoldOre, 21 RedstoneOre,
22 LapisOre, 23 DiamondOre, 24 EmeraldOre. Deferred tier: Gravel,
Podzol, CoarseDirt, per-species log/leaves, deepslate ore variants
(single-variant ores in v0.6 — host split is by terrain block only,
drops are identical). Cactus placement: reuse the tree-hash pass shape
— per sand column in Desert with hash chance ≈0.004, height 1–3, margin
1, never adjacent to water. SnowyGrass can ship as grass with a white
top tile if the atlas allows a second grass-top tile; otherwise a plain
white Snow block on top of Dirt — pick at texture time, one block either way.

### 7.3 Ore generation algorithm (chosen: placed tries + random walk)

Chosen over 3D-hash pockets: tries+walking is the vanilla mechanism,
reuses our existing SplitMix `tree_hash` style, is chunk-local and
deterministic, and the table above drops straight in as consts.
Per chunk, after terrain fill, before trees:

1. Generalize `tree_hash(seed,x,z,salt)` to
   `hash64(seed,cx,cz,salt)` (same SplitMix64 finalizer; keep the old
   tree call sites working by passing world x/z as before or migrating
   trees to chunk salts in the same pass — decide in implementation,
   but salts must not collide between ores and trees).
2. For each ore row: `E = expected_tries × ORE_DENSITY_SCALE`;
   `n = floor(E) + (rand01 < E−floor(E))`.
3. Per try: column uniform in chunk; Y by row shape — uniform rows:
   `min + rand·(max−min)`; trapezoid rows: triangular approximation
   `(u1+u2)/2` mapped into the band (vanilla trapezoid has a plateau;
   triangular is close enough at our scale and centre-weighted, which
   is the gameplay-relevant property).
4. Walk up to `size` placements: at each step, if the cell is Stone or
   Deepslate, set the ore block (recorded host irrelevant while ores are
   single-variant) and count it; else if cell is Air and
   `rand < discard`, abort the vein; else just step (bounded steps,
   e.g. `size×3` total moves so discarded veins terminate). Step =
   uniform 6-neighbour; clip at chunk borders and Y 1…62 (cross-border
   veins are lost, same clipping today's trees accept).
5. Emerald/copper_large etc. need no special casing — rarity falls out
   of band + size. Determinism: everything derives from
   `(seed, cx, cz, salt-sequence)`; no RNG state in `World`.

### 7.4 Trees per biome (adapt today's single-species pass)

Keep the current pass structure (margin 2, `set_leaf`, heightmap check)
but parameterize by biome. Vanilla expected trees/chunk converted to
per-interior-column chance (144 interior columns) and then softened for
dense biomes whose canopies would wall-off 64-high chunks:

| Biome | Species shape | Trunk (ours) | Vanilla trees/chunk | Adopted chance/column |
|---|---|---|---|---|
| Plains | oak blob (current) | 4–6 | 0.05 | 0.0004 (≈1 per 17 chunks) |
| Forest | oak ⅔ / birch ⅓ (same blob builder; birch trunk 5–7) | 4–7 | 10.1 | 0.035 |
| Taiga | spruce cone (styled below) | 5–8 | 10.1 | 0.035 |
| Snowy plains | spruce cone, sparse | 5–8 | 0.1 | 0.001 |
| Jungle | jungle oak (tall blob) | 4–12, gate `h ≤ 46` | 50.1 | 0.10 (capped from 0.35) |
| Desert / Ocean / Beach | none (cactus pass instead) | — | 0 | 0 |

Today's fixed 0.008 (≈1.2/chunk) is thus ~24× denser than vanilla
plains — the single biggest feel change in v0.6; forests keep roughly
today's density, plains become genuinely open. Canopy builders:
(a) blob = existing code, parameterized by trunk range (oak/birch/jungle
differ only in trunk height + species chance; jungle adds the height
gate so canopy + 2 fits under 64); (b) spruce cone (new): layered
radius shrinking 2→1→0 every 1–2 Y from top, corner-cut at radius 2,
plus a 1-block tip — approximates spruce_foliage_placer (radius 2–3,
offset 0–2) and pine (radius 1) with one builder and a radius param.
All species reuse the single `Log`/`Leaves` blocks in v0.6 (shape is
the differentiator; per-species materials are a texture-tier decision).

### 7.5 Deliberately not replicated (and why)

- **Full density router** (splines over continents/erosion, sloped
  cheese, `old_blended_noise`, `find_top_surface`): our heightmap
  cannot represent overhangs regardless; porting the graph would mean
  rewriting terrain as a 3D field for zero v0.6 gameplay gain. We keep
  only the roles: low-freq height amplitude (= continents proxy),
  2D climate fields, optional domain warp later.
- **Caves & carvers** (noodle/spaghetti/pillars/entrances densities,
  cave carvers): no 3D field to carve; revisit only if terrain goes 3D.
- **Aquifers** (barrier/fluid-level/lava slots): no saturated-stone or
  lava-fluid model; water is a height fill.
- **Large ore veins** (vein_toggle/gap/ridged): skip; small-vein rows
  in §7.1 cover the economy.
- **Full surface-rule tree**: replaced by the §7.2 per-column recipe;
  steep-cliff, cave-ceiling (`hole`), badlands strata (`bandlands`),
  mud/gravel noise patches, and `vertical_gradient` bedrock feathering
  have no counterpart in a column model (bedrock stays flat y=0).
- **65-biome registry & spawner tables**: 6 surface biomes + ocean
  floor in v0.6; deep_dark (underground-only) and mushroom_fields are
  excluded (their temp/downfall corners fold into jungle/temperate
  rules). Spawner data in §3 is recorded for when mobs exist.
- **Structures, decorators** (bees, vines, fallen trees, leaf litter),
  **cross-shaped vegetation** (41 patches/16 flowers/24 grass features):
  no plant blocks or decoration pass in v0.6 beyond cactus; trees use
  the selector's default species only.
- **Blend/cache node semantics**: implementation details of Mojang's
  sampler, not world properties.

### 7.6 Implementation touch points (for the v0.6 plan, not done here)

`src/block.rs`: append ids 13–24 (above) + hardness/name rows.
`src/world.rs`: `World` gains temp/humidity `Noise2`s; `biome_at(wx,wz)`
helper; terrain loop picks recipe (top/subsoil/deepslate band);
new ore pass (§7.3 const table) after terrain; tree pass takes
per-biome `(chance, trunk_range, canopy_kind)`; cactus sprinkle in the
desert recipe branch. `src/texture.rs`: tiles for the 12 new blocks
(snowy-grass top variant is the only non-recolor asset risk).
Tests: same-seed determinism over a multi-chunk world (existing style),
ore presence bands (no diamond above y17, no emerald below y9 in a
sampled 8×8 chunk area), biome recipe spot-checks by forcing… — biome
fields are seed-derived, so tests assert recipe invariants
(desert top = sand, snow top = SnowyGrass) conditional on `biome_at`,
not fixed coordinates.

## 8. Limits of this pass

Verified in-memory: router slot kinds for all 15 slots; sampled
structure of continents/erosion/depth/ridges/sloped_cheese/base_3d_noise/
factor/offset/jaggedness (type-path summaries, numeric leaves read
directly where load-bearing); density-function inventory (35) + type
census; noise registry count (60) with 12 fields sampled; all 10 biome
JSONs (climate, effects keys, spawner categories/weights, step-9 refs);
all 8 ore families configured (size/discard/both targets) and placed
(tries/rarity, height shape + bounds); host tag contents; 8 tree
species placers + 7 `trees_*` selectors/placed counts; surface-rule
type census + 24 result blocks + one sample per condition type.
Not verified: exact plateau behaviour of trapezoid sampling at runtime;
`spawn_target` contents; contents of the other 55 biome JSONs and the
nether/end noise settings; any runtime behaviour (nothing was executed).
Spawning/vein numbers are data readings, not playtests — §7.1's density
scaling is an engineering estimate to be tuned against feel.
