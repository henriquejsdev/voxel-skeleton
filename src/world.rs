use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};

/// FxHash-style hasher (rustc-hash algorithm): SipHash on tiny integer
/// tuple keys in the hot path (chunk lookups run millions of times per
/// second across mesher/physics/raycast) dominated frame time. Pure
/// mixing only — same maps, same iteration semantics for our uses
/// (no iteration-order dependence anywhere in World).
#[derive(Default)]
pub struct FxHasher {
    hash: u64,
}

const FX_SEED: u64 = 0x517c_c1b7_2722_0a95;

impl FxHasher {
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
    }
}

impl Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.hash
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.add(u64::from(b));
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.add(u64::from(n));
    }
    fn write_u16(&mut self, n: u16) {
        self.add(u64::from(n));
    }
    fn write_u32(&mut self, n: u32) {
        self.add(u64::from(n));
    }
    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }
    fn write_i32(&mut self, n: i32) {
        self.add(n as u32 as u64);
    }
    fn write_i64(&mut self, n: i64) {
        self.add(n as u64);
    }
}

pub type FxBuildHasher = BuildHasherDefault<FxHasher>;
pub type FxMap<K, V> = HashMap<K, V, FxBuildHasher>;
pub type FxSet<K> = HashSet<K, FxBuildHasher>;

use crate::block::Block;
use crate::inventory::ItemStack;
use crate::javarandom::JavaRandom;
use crate::noise::{ImprovedNoise, Noise2};

/// World convention: x = east, y = up, z = south.
///
/// v0.24 (worldgen P4-lite): internal Y is the chunk-column index
/// 0..383 (0 = bedrock). Java 1.21.11 spans Y −64..319, so
/// `java_y = index + MIN_Y` and `index = java_y − MIN_Y`; sea level
/// index 127 == Java 63. Public block coordinates in this codebase
/// stay index-based for now (density/P2 becomes the Y authority later);
/// generation targets Java heights through that mapping.
pub const CHUNK_X: usize = 16;
pub const CHUNK_Y: usize = 384;
pub const CHUNK_Z: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_X * CHUNK_Y * CHUNK_Z;
pub const MIN_Y: i32 = -64;
pub const SEA_LEVEL: i32 = 127;
/// Pre-v0.24 chunk image size (64 layers × 256). `put_chunk_bytes`
/// still accepts it and pads with air above (bedrock-anchored, so old
/// columns keep their shape; regenerated neighbours grow taller).
pub const OLD_CHUNK_VOLUME: usize = 16 * 64 * 16;
pub const DEFAULT_SEED: u64 = 1337;
/// Global ore-density tuning knob: multiplies every row's expected tries.
pub const ORE_DENSITY_SCALE: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Ocean,
    Desert,
    SnowyPlains,
    Taiga,
    Jungle,
    Forest,
    Plains,
}

impl Biome {
    /// Biome water tint (`water_color`): `#3f76e4` for every variant.
    ///
    /// Source: `jar-worldgen-report.md` §3, line 133 — in the 10 sampled
    /// 1.21.11 biomes, `water_color = #3f76e4` is identical in all of
    /// them, and all 7 local biomes (Ocean, Desert, SnowyPlains, Taiga,
    /// Jungle, Forest, Plains) are among the sampled set, so a constant
    /// tint is faithful to the jar. If a future biome ships a different
    /// water color (e.g. swamp), per-vertex biome tinting becomes its
    /// own task.
    pub fn water_color(&self) -> [u8; 3] {
        match self {
            Biome::Ocean
            | Biome::Desert
            | Biome::SnowyPlains
            | Biome::Taiga
            | Biome::Jungle
            | Biome::Forest
            | Biome::Plains => [0x3F, 0x76, 0xE4],
        }
    }
}

/// Pure biome selection (report §7.2). Decision order matters: the first
/// matching rule wins, and `surface_y < SEA_LEVEL` is always Ocean floor.
pub fn biome_for(temperature: f32, downfall: f32, surface_y: i32) -> Biome {
    if surface_y < SEA_LEVEL {
        Biome::Ocean
    } else if temperature >= 1.35 && downfall <= 0.35 {
        Biome::Desert
    } else if temperature <= 0.18 {
        Biome::SnowyPlains
    } else if temperature < 0.48 && downfall >= 0.50 {
        Biome::Taiga
    } else if temperature >= 0.82 && downfall >= 0.62 {
        Biome::Jungle
    } else if downfall >= 0.58 && temperature >= 0.42 {
        Biome::Forest
    } else {
        Biome::Plains
    }
}

/// Maps a jar biome name (multi-noise selection, beta.4) onto the
/// local generation profile. Surface recipes/trees key on the
/// local profile; the jar name stays available via
/// `jar_biome_at` for underground rules (deep dark in chunk gen).
/// Peaks/shores/rivers fold into neighboring profiles until the
/// per-biome surface-rule pass (beta.4b+).
pub fn local_biome(jar: &str) -> Biome {
    match jar {
        "ocean" | "deep_ocean" | "cold_ocean" | "deep_cold_ocean" | "frozen_ocean"
        | "deep_frozen_ocean" | "lukewarm_ocean" | "deep_lukewarm_ocean" | "warm_ocean" => {
            Biome::Ocean
        }
        "desert" | "badlands" | "eroded_badlands" | "wooded_badlands" => Biome::Desert,
        "snowy_plains" | "ice_spikes" | "snowy_taiga" | "snowy_slopes" | "frozen_peaks"
        | "grove" | "snowy_beach" => Biome::SnowyPlains,
        "taiga" | "old_growth_pine_taiga" | "old_growth_spruce_taiga" => Biome::Taiga,
        "jungle" | "bamboo_jungle" | "sparse_jungle" => Biome::Jungle,
        "forest" | "birch_forest" | "dark_forest" | "flower_forest" | "pale_garden"
        | "cherry_grove" | "savanna" | "savanna_plateau" | "swamp" | "mangrove_swamp"
        | "lush_caves" | "dripstone_caves" => Biome::Forest,
        // plains family, meadow, windswept, peaks, shores, rivers,
        // mushroom fields, deep dark (surface sample fallback)
        _ => Biome::Plains,
    }
}

/// Borrowed per-chunk slices for the mesher snapshot (blocks + both
/// light layers, same layout as `Chunk::data`).
pub struct ChunkSlices<'a> {
    pub data: &'a [u16],
    pub sky_light: &'a [u8],
    pub block_light: &'a [u8],
}

pub struct Chunk {
    data: Vec<u16>,
    /// Sky light 0..=15 per cell (same index layout as `data`). Derived
    /// state: never serialized (the save format stores block bytes only),
    /// recomputed from the blocks on every entry into the world
    /// (generation and `put_chunk_bytes` load). See `World::light_at`.
    sky_light: Vec<u8>,
    /// Block light 0..=15 per cell, same layout. Reserved: allocated zero
    /// and never propagated yet (no light-emitting blocks are wired up),
    /// so it reads 0 everywhere.
    block_light: Vec<u8>,
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            data: vec![0; CHUNK_VOLUME],
            sky_light: vec![0; CHUNK_VOLUME],
            block_light: vec![0; CHUNK_VOLUME],
        }
    }

    /// Chunk from raw block bytes (save/load path). Light arrays start
    /// zeroed; the caller recomputes sky light (it is derived, never
    /// stored). `data.len()` must be `CHUNK_VOLUME` (checked by
    /// `World::put_chunk_bytes`, the only caller).
    fn from_data(data: Vec<u16>) -> Self {
        Self {
            data,
            sky_light: vec![0; CHUNK_VOLUME],
            block_light: vec![0; CHUNK_VOLUME],
        }
    }

    /// Layout: `(y * CHUNK_Z + z) * CHUNK_X + x`.
    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_Z + z) * CHUNK_X + x
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        Block::from_id(self.data[self.index(x, y, z)])
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, block: Block) {
        let i = self.index(x, y, z);
        self.data[i] = block.id();
    }
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-block furnace state (input/fuel/output + burn/cook timers in
/// seconds). Stored in the world map keyed by block position; saved
/// with the world meta (see `save.rs`).
#[derive(Clone, Debug, Default)]
pub struct FurnaceState {
    pub input: Option<ItemStack>,
    pub fuel: Option<ItemStack>,
    pub output: Option<ItemStack>,
    pub cook_time: f32,
    pub burn_time: f32,
    pub burn_max: f32,
}

/// Per-block chest state (27 slots, vanilla single chest). Stored in
/// the world map keyed by block position like `FurnaceState` and saved
/// with the world meta (see `save.rs`); contents spill as dropped
/// items when the chest block is broken.
#[derive(Clone, Debug)]
pub struct ChestState {
    pub slots: [Option<ItemStack>; crate::inventory::CHEST_SLOTS],
}

impl Default for ChestState {
    fn default() -> Self {
        Self {
            slots: [None; crate::inventory::CHEST_SLOTS],
        }
    }
}

pub struct World {
    seed: u64,
    noise: Noise2,
    /// Jar-climate fields (temperature/humidity/... from the 26.x
    /// noise JSONs, beta.1): drives `temperature_at`/`downfall_at`
    /// and, from beta.2, the full multi-noise biome source.
    climate: crate::climate::ClimateSampler,
    /// Density fields for the final_density evaluator (beta.3):
    /// surface height comes from the jar density graph.
    density: crate::density::DensityFields,
    /// Aquifer post-processor (beta.6.1, jar `euc$c`): fills
    /// density-air cells with water/lava near aquifer centers.
    aquifer: crate::aquifer::AquiferSampler,
    /// Cave-carve fields (v0.24 interim until the P5 density caves):
    /// two Java-exact ImprovedNoise fields from the P1 extraction.
    cave_noise_a: ImprovedNoise,
    cave_noise_b: ImprovedNoise,
    chunks: FxMap<(i32, i32), Chunk>,
    dirty: FxSet<(i32, i32)>,
    /// Chunks whose sky light may be stale (edited or bordering a new/
    /// edited chunk). Drained by `take_light_dirty`/`apply_light_dirty`;
    /// see `set_block` for why relight is deferred instead of synchronous.
    light_dirty: FxSet<(i32, i32)>,
    /// Skip the born-lit solo pass on generated/loaded chunks
    /// (streaming path; the budgeted drain catches up and
    /// mesh_batch skips light-dirty chunks meanwhile).
    defer_born_light: bool,
    /// Last ensure_area_budgeted center+radius (retain gating).
    last_ensure: Option<(i32, i32, i32)>,
    /// Superflat generation (bedrock/dirt/dirt/grass everywhere).
    flat: bool,
    furnaces: FxMap<(i32, i32, i32), FurnaceState>,
    chests: FxMap<(i32, i32, i32), ChestState>,
    /// Redstone dust power per cell (v0.26; 0 = unpowered/absent).
    /// Derived state like sky light: recomputed from sources on power
    /// edits (`recompute_dust_around`), never serialized — loaded
    /// dust re-lights on the first nearby power edit.
    dust_power: FxMap<(i32, i32, i32), u8>,
    /// Repeater delay in redstone ticks (1..=4, default 1; v0.29).
    /// Derived from right-clicks; not serialized (resets to 1 on load).
    repeater_delay: FxMap<(i32, i32, i32), u8>,
    /// Trapped chests currently open (comparator live signal).
    trapped_open: FxSet<(i32, i32, i32)>,
}

/// SplitMix64 finalizer (the mixer the original `tree_hash` inlined).
fn splitmix_finalizer(mut h: u64) -> u64 {
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    h
}

fn tree_hash(seed: u64, x: i32, z: i32, salt: u64) -> u64 {
    let h = seed
        ^ (x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_mul(0x1656_6679_82C7_1D25);
    splitmix_finalizer(h)
}

/// Generalized chunk hash for ores: same mixer, keyed by `(seed, cx, cz,
/// salt)`. Ore call sites pass `seed ^ 0x4F52` so the domain never collides
/// with the tree hash (which keys on world x/z under the raw seed).
fn hash64(seed: u64, x: i32, z: i32, salt: u64) -> u64 {
    tree_hash(seed, x, z, salt)
}

/// Deterministic SplitMix64 stream seeded from `hash64`.
struct SplitMixRng {
    state: u64,
}

impl SplitMixRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        splitmix_finalizer(self.state)
    }

    /// Uniform in [0, 1) with 53-bit granularity (same recipe as `Noise2`).
    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

/// One row of the ore table (report §7.1): remapped Y band (inclusive),
/// volume-corrected expected tries per chunk, vein size, air-discard
/// chance, height shape (uniform vs triangular/trapezoid), and the
/// mountain gate (see the emerald row).
struct OreRow {
    block: Block,
    min_y: i32,
    max_y: i32,
    expected_tries: f64,
    size: u32,
    discard: f32,
    trapezoid: bool,
    mountain_only: bool,
}

/// The §7.1 table: remapped bands, expected tries, sizes, discards.
/// Shapes follow the vanilla height rules behind each row (§4 of the
/// report): trapezoid where vanilla uses trapezoid, uniform elsewhere.
/// Three rows deviate from §7.1 expected tries after play-density review
/// (measured on the seed-1337 3x3-chunk fixture, pre-fix totals):
/// - Copper (both rows ×0.3, E 4.0 -> 1.2): measured 919 blocks/9 chunks
///   = ~102/chunk against a theoretical max of 120/chunk (4×10 + 4×20),
///   an ~85% completion rate. Cut targets ~30 blocks/chunk.
/// - Gold extra (×0.25, E 7.8 -> 1.95): all gold rows measured 313/9
///   chunks (~44% of the 78.3/chunk theoretical max, dominated by the
///   extra row). Cut targets ~6-7 extra blocks/chunk.
/// - Emerald (E 16.0 -> 2.0, mountain_only): measured 187/9 chunks
///   = 20.8/chunk, 43% of the 48/chunk max — vanilla rarity-by-air-
///   exposure was destroyed by triangular Y centring on the surface and
///   discard=0 salvaging air starts. The mountain gate (column height
///   >= EMERALD_MOUNTAIN_MIN_HEIGHT, up to 16 column picks per try) plus
///   aborting tries whose start cell is not a host restores that rarity;
///   band/size/discard unchanged.
///
/// Threshold rationale (round 2): the gate was first set at h>=44, which
/// is UNREACHABLE — `height_at = 34 + (fbm*10) as i32` over a normalized
/// weighted-average fbm in [-1, 1] needs fbm >= 1.0 for h>=44, and a
/// 25M-column scan for seed 1337 found max_h=43 with count(h>=44)=0
/// (emerald extinct world-wide). At h>=40 the gate is rare but reachable:
/// count(h>=40) ≈ 0.70% of columns (count(h>=41) ≈ 0.14%), first found
/// near (-2084, 1500) for seed 1337.
/// v0.24: the old gate (h >= 40 of a 4..=56 field) becomes the same
/// highland fraction of the 65..=352 field: at/above SEA_LEVEL + 70
/// (index 197 == Java Y 133). Reachability is pinned by
/// `emerald_engages_in_highland_chunk`.
const EMERALD_MOUNTAIN_MIN_HEIGHT: i32 = SEA_LEVEL + 70;

/// Bands remapped old-index → v0.24 index by `old * 4 + 2` (bedrock
/// stays at the bottom, deep bands stay deep, high bands reach true
/// Java heights); tries/sizes/discards unchanged.
const ORE_ROWS: &[OreRow] = &[
    OreRow { block: Block::CoalOre, min_y: 50, max_y: 202, expected_tries: 4.0, size: 17, discard: 0.5, trapezoid: true, mountain_only: false },
    OreRow { block: Block::CoalOre, min_y: 182, max_y: 250, expected_tries: 2.9, size: 17, discard: 0.0, trapezoid: false, mountain_only: false },
    OreRow { block: Block::IronOre, min_y: 138, max_y: 250, expected_tries: 10.9, size: 9, discard: 0.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::IronOre, min_y: 34, max_y: 114, expected_tries: 2.5, size: 9, discard: 0.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::IronOre, min_y: 6, max_y: 130, expected_tries: 2.3, size: 4, discard: 0.0, trapezoid: false, mountain_only: false },
    OreRow { block: Block::CopperOre, min_y: 38, max_y: 166, expected_tries: 1.2, size: 10, discard: 0.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::CopperOre, min_y: 38, max_y: 166, expected_tries: 1.2, size: 20, discard: 0.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::GoldOre, min_y: 6, max_y: 86, expected_tries: 0.8, size: 9, discard: 0.5, trapezoid: true, mountain_only: false },
    OreRow { block: Block::GoldOre, min_y: 6, max_y: 18, expected_tries: 0.1, size: 9, discard: 0.5, trapezoid: false, mountain_only: false },
    OreRow { block: Block::GoldOre, min_y: 86, max_y: 226, expected_tries: 1.95, size: 9, discard: 0.0, trapezoid: false, mountain_only: false },
    OreRow { block: Block::RedstoneOre, min_y: 6, max_y: 66, expected_tries: 0.8, size: 8, discard: 0.0, trapezoid: false, mountain_only: false },
    OreRow { block: Block::RedstoneOre, min_y: 6, max_y: 30, expected_tries: 0.8, size: 8, discard: 0.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::LapisOre, min_y: 30, max_y: 86, expected_tries: 0.4, size: 7, discard: 0.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::LapisOre, min_y: 6, max_y: 122, expected_tries: 0.9, size: 7, discard: 1.0, trapezoid: false, mountain_only: false },
    OreRow { block: Block::DiamondOre, min_y: 6, max_y: 70, expected_tries: 0.7, size: 4, discard: 0.5, trapezoid: true, mountain_only: false },
    OreRow { block: Block::DiamondOre, min_y: 6, max_y: 70, expected_tries: 0.4, size: 8, discard: 1.0, trapezoid: true, mountain_only: false },
    OreRow { block: Block::DiamondOre, min_y: 6, max_y: 46, expected_tries: 0.3, size: 8, discard: 0.5, trapezoid: false, mountain_only: false },
    OreRow { block: Block::DiamondOre, min_y: 6, max_y: 70, expected_tries: 0.01, size: 12, discard: 0.7, trapezoid: true, mountain_only: false },
    OreRow { block: Block::EmeraldOre, min_y: 38, max_y: 250, expected_tries: 2.0, size: 3, discard: 0.0, trapezoid: true, mountain_only: true },
];

fn set_leaf(chunk: &mut Chunk, x: i32, y: i32, z: i32) {
    if !(0..CHUNK_X as i32).contains(&x)
        || !(0..CHUNK_Y as i32).contains(&y)
        || !(0..CHUNK_Z as i32).contains(&z)
    {
        return;
    }
    let (lx, ly, lz) = (x as usize, y as usize, z as usize);
    if chunk.get(lx, ly, lz) == Block::Air {
        chunk.set(lx, ly, lz, Block::Leaves);
    }
}

/// Oak/birch/jungle "blob" canopy (the pre-v0.6 canopy, parameterized only
/// by the trunk height the caller picked): two corner-cut 5x5 layers below
/// the trunk top, then two full 3x3 layers at/above it.
fn build_blob_canopy(chunk: &mut Chunk, lx: i32, lz: i32, top: i32) {
    for y in [top - 2, top - 1] {
        for dx in -2..=2_i32 {
            for dz in -2..=2_i32 {
                if dx.abs() == 2 && dz.abs() == 2 {
                    continue;
                }
                set_leaf(chunk, lx + dx, y, lz + dz);
            }
        }
    }
    for y in [top, top + 1] {
        for dx in -1..=1_i32 {
            for dz in -1..=1_i32 {
                set_leaf(chunk, lx + dx, y, lz + dz);
            }
        }
    }
}

/// Spruce cone canopy (report §7.4): radius 2 (corners cut) for the two
/// lowest canopy layers, radius 1 for the next two, then a 1-block tip
/// above the trunk top — radius shrinks 2 -> 1 -> 0 every two Y.
fn build_spruce_cone(chunk: &mut Chunk, lx: i32, lz: i32, top: i32) {
    for y in [top - 3, top - 2] {
        for dx in -2..=2_i32 {
            for dz in -2..=2_i32 {
                if dx.abs() == 2 && dz.abs() == 2 {
                    continue;
                }
                set_leaf(chunk, lx + dx, y, lz + dz);
            }
        }
    }
    for y in [top - 1, top] {
        for dx in -1..=1_i32 {
            for dz in -1..=1_i32 {
                set_leaf(chunk, lx + dx, y, lz + dz);
            }
        }
    }
    set_leaf(chunk, lx, top + 1, lz);
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut cave_rng_a = JavaRandom::new((seed ^ 0xCA11_1A17) as i64);
        let mut cave_rng_b = JavaRandom::new((seed ^ 0xCA11_1B22) as i64);
        Self {
            seed,
            noise: Noise2::new(seed),
            climate: crate::climate::ClimateSampler::from_legacy_seed(seed as i64),
            density: crate::density::DensityFields::from_legacy_seed(seed as i64),
            aquifer: crate::aquifer::AquiferSampler::new(seed as i64),
            cave_noise_a: ImprovedNoise::new(&mut cave_rng_a),
            cave_noise_b: ImprovedNoise::new(&mut cave_rng_b),
            chunks: FxMap::default(),
            dirty: FxSet::default(),
            light_dirty: FxSet::default(),
            flat: false,
            furnaces: FxMap::default(),
            chests: FxMap::default(),
            dust_power: FxMap::default(),
            repeater_delay: FxMap::default(),
            trapped_open: FxSet::default(),
            defer_born_light: false,
            last_ensure: None,
        }
    }

    /// Repeater delay (redstone ticks 1..=4) at a cell; default 1.
    pub fn repeater_delay_at(&self, x: i32, y: i32, z: i32) -> u8 {
        self.repeater_delay.get(&(x, y, z)).copied().unwrap_or(1)
    }

    pub fn set_repeater_delay(&mut self, x: i32, y: i32, z: i32, delay: u8) {
        let delay = delay.clamp(1, 4);
        if delay == 1 {
            self.repeater_delay.remove(&(x, y, z));
        } else {
            self.repeater_delay.insert((x, y, z), delay);
        }
    }

    /// Dust power at a cell (0 when unpowered or not dust).
    pub fn dust_level(&self, x: i32, y: i32, z: i32) -> u8 {
        self.dust_power.get(&(x, y, z)).copied().unwrap_or(0)
    }

    /// Recomputes dust levels in a box around (cx, cy, cz): sources
    /// (lever on / torch / pressed button or plate) seed 15 into
    /// adjacent dust, then −1 per dust step (6-neighbourhood). Dust
    /// outside the box keeps its stored level; radius 16 covers the
    /// maximum 15-step run from any source inside.
    pub fn recompute_dust_around(&mut self, cx: i32, cy: i32, cz: i32) {
        let r = 16;
        for _pass in 0..16 {
        // Scan the box once: collect dust cells, clear their levels,
        // and seed queue entries from adjacent active sources.
        // v0.35.2: comparator outputs computed from the pre-clear
        // dust snapshot (their back/side dust inputs), used as dust
        // seeds in the scan below.
        let mut comp_out: FxMap<(i32, i32, i32), u8> = FxMap::default();
        for x in cx - r..=cx + r {
            for y in cy - r..=cy + r {
                for z in cz - r..=cz + r {
                    if self.get_block(x, y, z).is_comparator() {
                        let out = self.comparator_output(x, y, z);
                        comp_out.insert((x, y, z), out);
                    }
                }
            }
        }
        let mut queue: VecDeque<(i32, i32, i32)> = VecDeque::new();
        for x in cx - r..=cx + r {
            for y in cy - r..=cy + r {
                for z in cz - r..=cz + r {
                    if self.get_block(x, y, z) != Block::RedstoneDust {
                        self.dust_power.remove(&(x, y, z));
                    } else {
                        self.dust_power.remove(&(x, y, z));
                        let mut seed = 0u8;
                        for (dx, dy, dz) in
                            [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
                        {
                            let nb = self.get_block(x + dx, y + dy, z + dz);
                            if nb.is_power_source_on() {
                                seed = seed.max(15);
                            // v0.29 diode: an ON repeater seeds only
                            // the dust cell it faces into.
                            } else if nb.is_repeater_on()
                                && nb.repeater_facing() == Some([-dx, -dy, -dz])
                            {
                                seed = seed.max(15);
                            // v0.35.2: an ON comparator seeds the dust
                            // it faces with its computed output.
                            } else if nb.is_comparator()
                                && nb.comparator_facing() == Some([-dx, -dy, -dz])
                            {
                                seed = seed.max(
                                    comp_out.get(&(x + dx, y + dy, z + dz)).copied().unwrap_or(0),
                                );
                            }
                        }
                        if seed > 0 {
                            self.dust_power.insert((x, y, z), seed);
                            queue.push_back((x, y, z));
                        }
                    }
                }
            }
        }
        while let Some((x, y, z)) = queue.pop_front() {
            let lvl = self.dust_level(x, y, z);
            if lvl <= 1 {
                continue;
            }
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if self.get_block(nx, ny, nz) == Block::RedstoneDust {
                    let cur = self.dust_level(nx, ny, nz);
                    if cur < lvl - 1 {
                        self.dust_power.insert((nx, ny, nz), lvl - 1);
                        queue.push_back((nx, ny, nz));
                    }
                }
            }
        }
        // v0.35.2: if comparator outputs moved once dust settled,
        // redo the pass with the fresh snapshot (a comparator chain
        // propagates one hop per pass; bounded, breaks when stable).
        let mut stable = true;
        for x in cx - r..=cx + r {
            for y in cy - r..=cy + r {
                for z in cz - r..=cz + r {
                    if self.get_block(x, y, z).is_comparator()
                        && self.comparator_output(x, y, z)
                            != comp_out.get(&(x, y, z)).copied().unwrap_or(0)
                    {
                        stable = false;
                    }
                }
            }
        }
        if stable {
            break;
        }
        }
    }

    /// Comparator-read signal of a container cell (wiki fullness
    /// formula): chest = 27 slots, furnace = 3 slots (input/fuel/
    /// output). Empty container = 0; otherwise
    /// `floor(1 + (sumFullness / slots) * 14)` clamped to 15.
    /// `None` when the cell holds no readable container.
    pub fn container_comparator_signal(&self, x: i32, y: i32, z: i32) -> Option<u8> {
        let b = self.get_block(x, y, z);
        let sig = |sum: f32, slots: f32, any: bool| -> u8 {
            if any {
                (1.0 + (sum / slots) * 14.0).floor() as u8
            } else {
                0
            }
            .min(15)
        };
        if b.is_trapped_chest() {
            // Vanilla: trapped chests output their viewer count.
            return Some(if self.trapped_open.contains(&(x, y, z)) {
                1
            } else {
                0
            });
        }
        if b.is_chest_like_container() {
            let (mut sum, mut any) = (0f32, false);
            let mut slots = crate::inventory::CHEST_SLOTS as f32;
            let mut cells = vec![(x, y, z)];
            if b.is_chest() {
                if let Some(partner) = self.chest_partner_pos(x, y, z) {
                    cells.push(partner);
                    slots = 54.0;
                }
            }
            for (cx, cy, cz) in cells {
                if let Some(chest) = self.chests.get(&(cx, cy, cz)) {
                    for slot in chest.slots.iter().flatten() {
                        sum += slot.count as f32 / slot.item.max_stack() as f32;
                        any = true;
                    }
                }
            }
            return Some(sig(sum, slots, any));
        }
        if b == Block::Furnace {
            let f = self.furnaces.get(&(x, y, z))?;
            let (mut sum, mut any) = (0f32, false);
            for slot in [f.input, f.fuel, f.output].iter().flatten() {
                sum += slot.count as f32 / slot.item.max_stack() as f32;
                any = true;
            }
            return Some(sig(sum, 3.0, any));
        }
        None
    }

    /// Point-to-point power reading used for comparator back/side
    /// inputs: dust level, active source (15), repeater/comparator
    /// feeding INTO `toward` (comparator output is depth-guarded).
    fn comparator_point_signal(
        &self,
        cell: (i32, i32, i32),
        toward: (i32, i32, i32),
        depth: u8,
    ) -> u8 {
        let b = self.get_block(cell.0, cell.1, cell.2);
        if b == Block::RedstoneDust {
            return self.dust_level(cell.0, cell.1, cell.2);
        }
        if b.is_power_source_on() {
            return 15;
        }
        let dir = [toward.0 - cell.0, toward.1 - cell.1, toward.2 - cell.2];
        if b.is_repeater_on() && b.repeater_facing() == Some(dir) {
            return 15;
        }
        if depth < 4 && b.is_comparator_on() && b.comparator_facing() == Some(dir) {
            return self.comparator_output_depth(cell.0, cell.1, cell.2, depth + 1);
        }
        0
    }

    /// Full comparator output at a cell (0 for non-comparators).
    /// Back input reads containers (directly or through one opaque
    /// conducting block); side inputs never read containers (wiki:
    /// only strongly-powering neighbours count). Compare mode:
    /// rear unless a side exceeds it. Subtract: rear - max(side).
    pub fn comparator_output(&self, x: i32, y: i32, z: i32) -> u8 {
        self.comparator_output_depth(x, y, z, 0)
    }

    fn comparator_output_depth(&self, x: i32, y: i32, z: i32, depth: u8) -> u8 {
        let b = self.get_block(x, y, z);
        let Some(f) = b.comparator_facing() else {
            return 0;
        };
        let back = (x - f[0], y - f[1], z - f[2]);
        let input = match self.container_comparator_signal(back.0, back.1, back.2) {
            Some(s) => s,
            None => {
                let bb = self.get_block(back.0, back.1, back.2);
                let through = if bb.is_opaque() {
                    let back2 = (back.0 - f[0], back.1 - f[1], back.2 - f[2]);
                    self.container_comparator_signal(back2.0, back2.1, back2.2)
                } else {
                    None
                };
                match through {
                    Some(s) => s,
                    None => self.comparator_point_signal(back, (x, y, z), depth),
                }
            }
        };
        let side_a = (x + f[2], y, z - f[0]);
        let side_b = (x - f[2], y, z + f[0]);
        let side = self
            .comparator_point_signal(side_a, (x, y, z), depth)
            .max(self.comparator_point_signal(side_b, (x, y, z), depth));
        if b.comparator_subtract() {
            input.saturating_sub(side)
        } else if input > side {
            input
        } else {
            0
        }
    }

    pub fn set_trap_open(&mut self, x: i32, y: i32, z: i32, open: bool) {
        if open {
            self.trapped_open.insert((x, y, z));
        } else {
            self.trapped_open.remove(&(x, y, z));
        }
    }

    pub fn is_trap_open(&self, x: i32, y: i32, z: i32) -> bool {
        self.trapped_open.contains(&(x, y, z))
    }

    /// Double-chest partner cell: the horizontally adjacent chest
    /// with the same facing (perpendicular to the front direction).
    /// Trapped chests never pair (vanilla), barrels neither.
    pub fn chest_partner_pos(&self, x: i32, y: i32, z: i32) -> Option<(i32, i32, i32)> {
        let b = self.get_block(x, y, z);
        if !b.is_chest() {
            return None;
        }
        let facing = b.chest_facing()?;
        let candidates = if facing[0] != 0 {
            [(x, y, z - 1), (x, y, z + 1)]
        } else {
            [(x - 1, y, z), (x + 1, y, z)]
        };
        for cand in candidates {
            if self.get_block(cand.0, cand.1, cand.2) == b {
                return Some(cand);
            }
        }
        None
    }

    pub fn furnace_at(&self, x: i32, y: i32, z: i32) -> Option<&FurnaceState> {
        self.furnaces.get(&(x, y, z))
    }

    pub fn furnace_mut(&mut self, x: i32, y: i32, z: i32) -> &mut FurnaceState {
        self.furnaces.entry((x, y, z)).or_default()
    }

    pub fn take_furnace(&mut self, x: i32, y: i32, z: i32) -> Option<FurnaceState> {
        self.furnaces.remove(&(x, y, z))
    }

    pub fn furnaces(&self) -> &FxMap<(i32, i32, i32), FurnaceState> {
        &self.furnaces
    }

    pub fn set_furnace(&mut self, x: i32, y: i32, z: i32, state: FurnaceState) {
        self.furnaces.insert((x, y, z), state);
    }

    pub fn chest_at(&self, x: i32, y: i32, z: i32) -> Option<&ChestState> {
        self.chests.get(&(x, y, z))
    }

    pub fn chest_mut(&mut self, x: i32, y: i32, z: i32) -> &mut ChestState {
        self.chests.entry((x, y, z)).or_default()
    }

    pub fn take_chest(&mut self, x: i32, y: i32, z: i32) -> Option<ChestState> {
        self.chests.remove(&(x, y, z))
    }

    pub fn chests(&self) -> &FxMap<(i32, i32, i32), ChestState> {
        &self.chests
    }

    pub fn set_chest(&mut self, x: i32, y: i32, z: i32, state: ChestState) {
        self.chests.insert((x, y, z), state);
    }

    pub fn furnace_lit(&self, x: i32, y: i32, z: i32) -> bool {
        self.furnaces
            .get(&(x, y, z))
            .is_some_and(|f| f.burn_time > 0.0)
    }

    pub fn mark_light_dirty_at(&mut self, x: i32, y: i32, z: i32) {
        let cx = x.div_euclid(CHUNK_X as i32);
        let cz = z.div_euclid(CHUNK_Z as i32);
        self.mark_light_dirty_neighborhood(cx, cz);
    }

    pub fn set_flat(&mut self, flat: bool) {
        self.flat = flat;
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    pub fn height_at(&self, x: i32, z: i32) -> i32 {
        if self.flat {
            return 3;
        }
        // Beta.3: surface from the jar `final_density` graph
        // (sloped cheese × depth/factor + blended base noise, caves
        // term skipped — see density.rs for the documented
        // approximations). Index Y (0 = Java −64), clamped inside
        // the world height.
        self.density.surface_height(x, z).clamp(2, 383)
    }

    pub fn temperature_at(&self, x: i32, z: i32) -> f32 {
        // Jar climate temperature field (1.21.11, beta.2): NormalNoise
        // octave stack from worldgen/noise/temperature.json, sampled
        // shifted at the density node's xz_scale of 0.25.
        // Linearly remapped into the legacy [-0.15, 1.9] band that
        // `biome_for` thresholds expect until the multi-noise selector
        // lands in beta.3 (NormalNoise fields run narrower than the
        // legacy Noise2 field did, hence the wider gain).
        let t = self.climate.sample(x, z).temperature as f32;
        (t * 1.6 + 0.85).clamp(-0.15, 1.9)
    }

    pub fn downfall_at(&self, x: i32, z: i32) -> f32 {
        // Humidity field (vegetation noise in 26.x) remapped onto the
        // legacy 0.05..1.0 downfall range biome_for expects.
        let h = self.climate.sample(x, z).humidity as f32;
        0.05 + 0.95 * ((h * 0.5 + 0.5).clamp(0.0, 1.0))
    }

    /// Jar biome name at a position (beta.4): multi-noise selection
    /// over the climate axes + depth density at `y` (index Y).
    /// Beta.5.4: axes sampled at quart-rounded coords and depth
    /// uses the offset *density spline* (jar `depth` node), not
    /// the raw offset noise — the audit showed ±0.5-1.0 depth
    /// error from the noise shortcut.
    pub fn jar_biome_at(&self, x: i32, y: i32, z: i32) -> &'static str {
        let s = self.climate.sample(x & !3, z & !3);
        let off = self
            .density
            .eval(&crate::density_data::NODE_OFFSET, x as f64, 0.0, z as f64);
        let depth = crate::climate::depth_at(y - 64, off);
        let cf = crate::multinoise::ColumnFitness::new(
            s.temperature,
            s.humidity,
            s.continentalness,
            s.erosion,
            s.weirdness,
        );
        cf.biome_at_depth(depth)
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Biome {
        if self.flat {
            return Biome::Plains;
        }
        let h = self.height_at(x, z);
        if h < SEA_LEVEL {
            return Biome::Ocean;
        }
        local_biome(self.jar_biome_at(x, h, z))
    }

    pub fn get_block(&self, x: i32, y: i32, z: i32) -> Block {
        if !(0..CHUNK_Y as i32).contains(&y) {
            return Block::Air;
        }
        let cx = x.div_euclid(CHUNK_X as i32);
        let cz = z.div_euclid(CHUNK_Z as i32);
        let lx = x.rem_euclid(CHUNK_X as i32) as usize;
        let lz = z.rem_euclid(CHUNK_Z as i32) as usize;
        match self.chunks.get(&(cx, cz)) {
            Some(chunk) => chunk.get(lx, y as usize, lz),
            None => Block::Air,
        }
    }

    /// Sky light (0..=15) at a world cell — the sampling contract for
    /// the mesher. Derived from the blocks (never saved): solid cells
    /// store the light that reaches them but never spread it, and light
    /// decays -1 per step through non-opaque cells from the open-sky
    /// columns (see `recompute_light`).
    ///
    /// Out-of-world / unloaded rules (documented contract):
    /// - `y < 0` -> 0; `y >= CHUNK_Y` -> 15 (open sky above the build
    ///   height), whether or not the chunk is loaded.
    /// - Chunk not loaded (y inside the world) -> 0.
    ///
    /// Note: values in a just-edited neighbourhood stay at their
    /// previous level until the deferred relight runs
    /// (`apply_light_dirty`); see `set_block`.
    pub fn light_at(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            return 0;
        }
        if y >= CHUNK_Y as i32 {
            return 15;
        }
        let cx = x.div_euclid(CHUNK_X as i32);
        let cz = z.div_euclid(CHUNK_Z as i32);
        let lx = x.rem_euclid(CHUNK_X as i32) as usize;
        let lz = z.rem_euclid(CHUNK_Z as i32) as usize;
        match self.chunks.get(&(cx, cz)) {
            Some(chunk) => chunk.sky_light[chunk.index(lx, y as usize, lz)],
            None => 0,
        }
    }

    /// Block light (0..=15) at a world cell, propagated from emitting
    /// blocks (`Block::light_emission`, glowstone today) by the same
    /// recompute that maintains sky light. Unloaded/out-of-world
    /// cells also read 0.
    pub fn block_light_at(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..CHUNK_Y as i32).contains(&y) {
            return 0;
        }
        let cx = x.div_euclid(CHUNK_X as i32);
        let cz = z.div_euclid(CHUNK_Z as i32);
        let lx = x.rem_euclid(CHUNK_X as i32) as usize;
        let lz = z.rem_euclid(CHUNK_Z as i32) as usize;
        match self.chunks.get(&(cx, cz)) {
            Some(chunk) => chunk.block_light[chunk.index(lx, y as usize, lz)],
            None => 0,
        }
    }

    /// Full sky-light recompute of one loaded chunk (the generation /
    /// load entry point — every chunk entering the world is born lit
    /// through this). Always recomputes from scratch — zero,
    /// column-seed, BFS — so light can never go stale inside the
    /// chunk; there is deliberately no incremental removal pass.
    /// Light leaking across the border is seeded from the currently
    /// loaded neighbours' *stored* values (opaque neighbours never
    /// act as sources), so a single-chunk pass is only as fresh as
    /// its neighbours: one pass over `take_light_dirty` coordinates
    /// in arbitrary order is NOT convergent (a chunk recomputed
    /// before its upwind neighbour keeps that neighbour's stale
    /// inflow, or misses fresh inflow entirely). The converged
    /// integrator path is `apply_light_dirty`, which recomputes the
    /// union of the dirty 3x3 neighbourhoods in a single BFS — call
    /// it before meshing/sampling edited areas.
    pub fn recompute_light(&mut self, cx: i32, cz: i32) {
        if !self.chunks.contains_key(&(cx, cz)) {
            return;
        }
        self.light_dirty.remove(&(cx, cz));
        self.recompute_chunks(&[(cx, cz)]);
    }

    /// Drains the pending-relight set, sorted ascending, WITHOUT
    /// relighting anything. Warning: looping `take_light_dirty` +
    /// one `recompute_light` pass per coordinate is NOT convergent
    /// as a sole integrator hook — each single-chunk pass seeds its
    /// border inflow from neighbours' stored values, so order
    /// decides whose fresh light a border cell sees, and a chunk
    /// recomputed before its upwind neighbour keeps stale inflow.
    /// The required call before meshing/sampling edited areas is
    /// `apply_light_dirty()` (one cross-chunk BFS over the dirty
    /// union). `take_light_dirty` exists for integrators that need
    /// the dirty coordinate list itself, not as a relight driver.
    pub fn take_light_dirty(&mut self) -> Vec<(i32, i32)> {
        let mut drained: Vec<(i32, i32)> = std::mem::take(&mut self.light_dirty).into_iter().collect();
        drained.sort_unstable();
        drained
    }

    /// Runs the deferred relight and discards the affected-chunk list;
    /// see [`World::apply_light_dirty_affected`] for the reporting
    /// variant integrators with baked per-vertex light should prefer.
    pub fn apply_light_dirty(&mut self) {
        let _ = self.apply_light_dirty_affected();
    }

    /// Runs the deferred relight: recomputes the union of every dirty
    /// chunk plus its loaded neighbours in a single cross-chunk BFS,
    /// so border inflow converges instead of depending on per-chunk
    /// order. This is the integrator hook: call it after edits (and
    /// before meshing/sampling `light_at` over edited areas). Mass
    /// edits coalesce — N `set_block` calls cost one region recompute.
    ///
    /// Returns the recomputed chunks whose stored sky light actually
    /// changed, sorted ascending: a subset of the recomputed 3×3
    /// union, detected by comparing each chunk's freshly computed
    /// `sky_light` array against the stored one at write-back (cheap
    /// next to the BFS). Empty when nothing was dirty or when the
    /// recompute rewrote identical values (e.g. an air→glass edit).
    /// Contract for integrators that bake sampled light into meshes:
    /// remesh exactly these chunks (intersected with loaded/meshed)
    /// after draining, or already-meshed neighbour chunks keep
    /// pre-edit light even though the world values are fresh.
    /// Loaded 3×3 neighbourhood union of `dirty` chunks, sorted.
    fn light_targets_for(&self, dirty: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let mut targets: HashSet<(i32, i32)> = HashSet::new();
        for &(cx, cz) in dirty {
            for dx in -1..=1_i32 {
                for dz in -1..=1_i32 {
                    let p = (cx.wrapping_add(dx), cz.wrapping_add(dz));
                    if self.chunks.contains_key(&p) {
                        targets.insert(p);
                    }
                }
            }
        }
        let mut targets: Vec<(i32, i32)> = targets.into_iter().collect();
        targets.sort_unstable();
        targets
    }

    pub fn apply_light_dirty_affected(&mut self) -> Vec<(i32, i32)> {
        let dirty: Vec<(i32, i32)> = std::mem::take(&mut self.light_dirty).into_iter().collect();
        if dirty.is_empty() {
            return Vec::new();
        }
        let targets = self.light_targets_for(&dirty);
        self.recompute_chunks(&targets)
    }

    /// Budgeted variant of [`World::apply_light_dirty_affected`]
    /// (v0.35.1): relights only the neighbourhoods of the first
    /// `max_dirty` dirty chunks (sorted order) and keeps the rest
    /// dirty for the next call, so streaming never pays a whole
    /// region recompute in one frame. Convergence is unchanged:
    /// every dirty chunk's processing recomputes its full 3×3
    /// neighbourhood, so a chunk processed early is recomputed again
    /// when a still-dirty neighbour is processed later — repeat
    /// until the dirty set is empty to reach the same fixed point
    /// as the unbudgeted drain.
    pub fn apply_light_dirty_affected_budgeted(
        &mut self,
        max_dirty: usize,
    ) -> Vec<(i32, i32)> {
        if max_dirty == 0 || self.light_dirty.len() <= max_dirty {
            return self.apply_light_dirty_affected();
        }
        let mut dirty: Vec<(i32, i32)> = self.light_dirty.iter().copied().collect();
        dirty.sort_unstable();
        // v0.35.9 perf: pick a pairwise non-adjacent subset
        // (Chebyshev >= 3 between picks) so the 3x3 unions are
        // disjoint this frame — overlapping picks recomputed the
        // same targets repeatedly while streaming. Skipped chunks
        // stay dirty for later frames; convergence to the same
        // fixpoint is unchanged (every pick recomputes its union).
        let mut picked: Vec<(i32, i32)> = Vec::with_capacity(max_dirty);
        let mut rest: Vec<(i32, i32)> = Vec::new();
        for c in dirty {
            let disjoint = picked
                .iter()
                .all(|&(px, pz)| (c.0 - px).abs() >= 3 || (c.1 - pz).abs() >= 3);
            if disjoint && picked.len() < max_dirty {
                picked.push(c);
            } else {
                rest.push(c);
            }
        }
        self.light_dirty = rest.into_iter().collect();
        let targets = self.light_targets_for(&picked);
        self.recompute_chunks(&targets)
    }

    /// Time-budgeted drain (v0.35.9 perf): like the budgeted
    /// variant but picks non-adjacent dirty chunks until the time
    /// slice is spent, so a large backlog drains as fast as the
    /// frame budget allows instead of a fixed 2 chunks/frame.
    /// Same fixpoint: every pick recomputes its full 3x3 union and
    /// picked chunks leave the dirty set; convergence when the
    /// set empties.
    pub fn apply_light_dirty_timed(
        &mut self,
        budget: std::time::Duration,
    ) -> Vec<(i32, i32)> {
        let start = std::time::Instant::now();
        let mut affected: Vec<(i32, i32)> = Vec::new();
        let mut picked_all: Vec<(i32, i32)> = Vec::new();
        loop {
            if self.light_dirty.is_empty() || picked_all.len() >= 64 {
                break;
            }
            if !picked_all.is_empty() && start.elapsed() >= budget {
                break;
            }
            let mut dirty: Vec<(i32, i32)> = self.light_dirty.iter().copied().collect();
            dirty.sort_unstable();
            let Some(next) = dirty.into_iter().find(|c| {
                picked_all
                    .iter()
                    .all(|&(px, pz)| (c.0 - px).abs() >= 3 || (c.1 - pz).abs() >= 3)
            }) else {
                break;
            };
            self.light_dirty.remove(&next);
            picked_all.push(next);
            let targets = self.light_targets_for(&[next]);
            affected.extend(self.recompute_chunks(&targets));
        }
        affected
    }

    /// Targeted relight around one chunk (edit path): recomputes
    /// only that chunk's 3x3 union now and clears those targets
    /// from the dirty set; the rest of the backlog stays for the
    /// per-frame budgeted drain (v0.35.9 perf — the old edit path
    /// drained the ENTIRE backlog synchronously on every edit).
    pub fn drain_light_around(&mut self, cx: i32, cz: i32) -> Vec<(i32, i32)> {
        let targets = self.light_targets_for(&[(cx, cz)]);
        for t in &targets {
            self.light_dirty.remove(t);
        }
        self.recompute_chunks(&targets)
    }

    /// Marks a chunk and its loaded 8-neighbours as needing a relight.
    fn mark_light_dirty_neighborhood(&mut self, cx: i32, cz: i32) {
        for dx in -1..=1_i32 {
            for dz in -1..=1_i32 {
                let p = (cx.wrapping_add(dx), cz.wrapping_add(dz));
                if self.chunks.contains_key(&p) {
                    self.light_dirty.insert(p);
                }
            }
        }
    }

    /// Core sky-light computation over a set of loaded target chunks.
    ///
    /// Algorithm (from scratch every call, so removal of light is
    /// exact — no stale values survive):
    /// 1. Column seeding: per (x,z) column, walk down from y=CHUNK_Y-1
    ///    writing 15 into every non-opaque cell and enqueueing them as
    ///    BFS sources; the first opaque cell met stores 15 as a
    ///    terminal (it does not spread) and ends the column seed.
    /// 2. Border inflow: a target border cell next to a loaded
    ///    non-target neighbour seeds from that neighbour's stored
    ///    light (non-opaque target: value-1; opaque target: value as
    ///    terminal). Opaque neighbours never act as sources.
    /// 3. BFS -1 through the 6 neighbours, restricted to target
    ///    chunks: stepping into a non-opaque cell offers value-1
    ///    (re-enqueue on improvement); stepping into an opaque cell
    ///    stores the entry value but never enqueues it — opaque cells
    ///    receive, they do not spread.
    /// Cells never reached stay 0. Block light runs the same shape
    /// afterwards: emission seeds + border inflow + -1 BFS.
    ///
    /// Returns the target chunks whose stored `sky_light` array changed
    /// under this recompute, sorted ascending (see
    /// [`World::apply_light_dirty_affected`]).
    fn recompute_chunks(&mut self, targets: &[(i32, i32)]) -> Vec<(i32, i32)> {
        if targets.is_empty() {
            return Vec::new();
        }
        let target_set: FxSet<(i32, i32)> = targets.iter().copied().collect();
        let mut new_light: FxMap<(i32, i32), Vec<u8>> =
            HashMap::with_capacity_and_hasher(targets.len(), FxBuildHasher::default());
        for &coord in targets {
            new_light.insert(coord, vec![0; CHUNK_VOLUME]);
        }
        let mut queue: VecDeque<(i32, i32, i32)> = VecDeque::new();

        // 1) Column seeding.
        for &(cx, cz) in targets {
            let chunk = &self.chunks[&(cx, cz)];
            let sky = new_light.get_mut(&(cx, cz)).expect("target chunk present");
            let base_x = cx.wrapping_mul(CHUNK_X as i32);
            let base_z = cz.wrapping_mul(CHUNK_Z as i32);
            for lx in 0..CHUNK_X {
                for lz in 0..CHUNK_Z {
                    for y in (0..CHUNK_Y).rev() {
                        let idx = chunk.index(lx, y, lz);
                        sky[idx] = 15;
                        if chunk.get(lx, y, lz).is_opaque() {
                            break;
                        }
                    }
                }
            }
        }

        // 1b) Frontier queue (v0.24 optimization, provably equivalent to
        // pushing every seeded cell): a seeded cell enters the BFS only
        // if it can actually improve some neighbour in a target chunk —
        // opaque neighbour storing `v`, or open neighbour taking `v-1`.
        // Pure-sky neighbourhoods (15 next to 15) change nothing, which
        // at height 384 is ~250 wasted queue entries per column. Cells
        // improved later are queued by the BFS itself exactly as before.
        for &(cx, cz) in targets {
            let base_x = cx.wrapping_mul(CHUNK_X as i32);
            let base_z = cz.wrapping_mul(CHUNK_Z as i32);
            let sky = new_light.get(&(cx, cz)).expect("target chunk present");
            let chunk = &self.chunks[&(cx, cz)];
            for lx in 0..CHUNK_X as i32 {
                for lz in 0..CHUNK_Z as i32 {
                    // Column-wise scan (v0.31 optimization): seeded sky
                    // only exists above the first opaque cell, and any
                    // cell that can improve a neighbour is in that run
                    // (cave mouths are inside it too — seeding passes
                    // through them). Below the surface the BFS and the
                    // border-inflow pass take over, exactly as before.
                    for y in (0..CHUNK_Y as i32).rev() {
                        if chunk.get(lx as usize, y as usize, lz as usize).is_opaque() {
                            break;
                        }
                        let idx = chunk.index(lx as usize, y as usize, lz as usize);
                        let v = sky[idx];
                        if v == 0 {
                            continue;
                        }
                        let (wx, wy, wz) = (base_x + lx, y, base_z + lz);
                        let improves = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
                            .iter()
                            .any(|&(dx, dy, dz)| {
                                let (nx, ny, nz) = (wx + dx, wy + dy, wz + dz);
                                if !(0..CHUNK_Y as i32).contains(&ny) {
                                    return false;
                                }
                                let nc = (nx.div_euclid(CHUNK_X as i32), nz.div_euclid(CHUNK_Z as i32));
                                if !target_set.contains(&nc) {
                                    return false;
                                }
                                let nlx = nx.rem_euclid(CHUNK_X as i32) as usize;
                                let nlz = nz.rem_euclid(CHUNK_Z as i32) as usize;
                                let nchunk = &self.chunks[&nc];
                                let nidx = nchunk.index(nlx, ny as usize, nlz);
                                let nsky = new_light[&nc][nidx];
                                if nchunk.get(nlx, ny as usize, nlz).is_opaque() {
                                    nsky < v
                                } else {
                                    nsky < v.saturating_sub(1)
                                }
                            });
                        if improves {
                            queue.push_back((wx, wy, wz));
                        }
                    }
                }
            }
        }

        // 2) Border inflow from loaded non-target neighbours.
        for &(cx, cz) in targets {
            let chunk = &self.chunks[&(cx, cz)];
            let base_x = cx.wrapping_mul(CHUNK_X as i32);
            let base_z = cz.wrapping_mul(CHUNK_Z as i32);
            for lx in 0..CHUNK_X as i32 {
                for lz in 0..CHUNK_Z as i32 {
                    for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let (wx, wz) = (
                            base_x.wrapping_add(lx).wrapping_add(dx),
                            base_z.wrapping_add(lz).wrapping_add(dz),
                        );
                        let nc = (wx.div_euclid(CHUNK_X as i32), wz.div_euclid(CHUNK_Z as i32));
                        if nc == (cx, cz) || target_set.contains(&nc) {
                            continue;
                        }
                        let Some(nchunk) = self.chunks.get(&nc) else {
                            continue;
                        };
                        let nlx = wx.rem_euclid(CHUNK_X as i32) as usize;
                        let nlz = wz.rem_euclid(CHUNK_Z as i32) as usize;
                        for y in 0..CHUNK_Y {
                            if nchunk.get(nlx, y, nlz).is_opaque() {
                                continue; // opaque cells never act as sources
                            }
                            let v = nchunk.sky_light[nchunk.index(nlx, y, nlz)];
                            if v == 0 {
                                continue;
                            }
                            let idx = chunk.index(lx as usize, y, lz as usize);
                            let sky =
                                new_light.get_mut(&(cx, cz)).expect("target chunk present");
                            if chunk.get(lx as usize, y, lz as usize).is_opaque() {
                                if v > sky[idx] {
                                    sky[idx] = v;
                                }
                            } else if v > 1 && v - 1 > sky[idx] {
                                sky[idx] = v - 1;
                                queue.push_back((
                                    base_x.wrapping_add(lx),
                                    y as i32,
                                    base_z.wrapping_add(lz),
                                ));
                            }
                        }
                    }
                }
            }
        }

        // 3) BFS -1 across target chunks; opaque cells are terminals.
        while let Some((x, y, z)) = queue.pop_front() {
            let cc = (x.div_euclid(CHUNK_X as i32), z.div_euclid(CHUNK_Z as i32));
            let (lx, lz) = (
                x.rem_euclid(CHUNK_X as i32) as usize,
                z.rem_euclid(CHUNK_Z as i32) as usize,
            );
            if self.chunks[&cc].get(lx, y as usize, lz).is_opaque() {
                continue;
            }
            let v = new_light[&cc][self.chunks[&cc].index(lx, y as usize, lz)];
            if v == 0 {
                continue;
            }
            for (dx, dy, dz) in [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ] {
                let (nx, ny, nz) = (
                    x.wrapping_add(dx),
                    y.wrapping_add(dy),
                    z.wrapping_add(dz),
                );
                if !(0..CHUNK_Y as i32).contains(&ny) {
                    continue;
                }
                let nc = (nx.div_euclid(CHUNK_X as i32), nz.div_euclid(CHUNK_Z as i32));
                if !target_set.contains(&nc) {
                    continue;
                }
                let nlx = nx.rem_euclid(CHUNK_X as i32) as usize;
                let nlz = nz.rem_euclid(CHUNK_Z as i32) as usize;
                let nidx = self.chunks[&nc].index(nlx, ny as usize, nlz);
                let nsky = new_light.get_mut(&nc).expect("target chunk present");
                if self.chunks[&nc].get(nlx, ny as usize, nlz).is_opaque() {
                    if v > nsky[nidx] {
                        nsky[nidx] = v;
                    }
                } else {
                    let cand = v.saturating_sub(1);
                    if cand > nsky[nidx] {
                        nsky[nidx] = cand;
                        queue.push_back((nx, ny, nz));
                    }
                }
            }
        }

        // 4) Block light: emission seeds, border inflow from stored
        //    neighbour values, then the same -1 BFS (opaque cells are
        //    terminals for spread, but an emitting cell always spreads).
        let mut new_block: HashMap<(i32, i32), Vec<u8>> = HashMap::with_capacity(targets.len());
        for &coord in targets {
            new_block.insert(coord, vec![0; CHUNK_VOLUME]);
        }
        let mut bqueue: VecDeque<(i32, i32, i32)> = VecDeque::new();
        for &(cx, cz) in targets {
            let chunk = &self.chunks[&(cx, cz)];
            let base_x = cx.wrapping_mul(CHUNK_X as i32);
            let base_z = cz.wrapping_mul(CHUNK_Z as i32);
            let block = new_block.get_mut(&(cx, cz)).expect("target chunk present");
            for lx in 0..CHUNK_X {
                for lz in 0..CHUNK_Z {
                    for y in 0..CHUNK_Y {
                        let cell_block = chunk.get(lx, y, lz);
                        let mut e = cell_block.light_emission();
                        if cell_block == Block::Furnace
                            && self
                                .furnaces
                                .get(&(
                                    base_x.wrapping_add(lx as i32),
                                    y as i32,
                                    base_z.wrapping_add(lz as i32),
                                ))
                                .is_some_and(|f| f.burn_time > 0.0)
                        {
                            e = 13;
                        }
                        if e > 0 {
                            block[chunk.index(lx, y, lz)] = e;
                            bqueue.push_back((
                                base_x.wrapping_add(lx as i32),
                                y as i32,
                                base_z.wrapping_add(lz as i32),
                            ));
                        }
                    }
                }
            }
        }
        // Border inflow: any loaded non-target neighbour cell with a
        // stored value seeds the target border (value-1 spread,
        // terminal store into opaque cells).
        for &(cx, cz) in targets {
            let chunk = &self.chunks[&(cx, cz)];
            let base_x = cx.wrapping_mul(CHUNK_X as i32);
            let base_z = cz.wrapping_mul(CHUNK_Z as i32);
            for lx in 0..CHUNK_X as i32 {
                for lz in 0..CHUNK_Z as i32 {
                    for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let (wx, wz) = (
                            base_x.wrapping_add(lx).wrapping_add(dx),
                            base_z.wrapping_add(lz).wrapping_add(dz),
                        );
                        let nc = (wx.div_euclid(CHUNK_X as i32), wz.div_euclid(CHUNK_Z as i32));
                        if nc == (cx, cz) || target_set.contains(&nc) {
                            continue;
                        }
                        let Some(nchunk) = self.chunks.get(&nc) else {
                            continue;
                        };
                        let nlx = wx.rem_euclid(CHUNK_X as i32) as usize;
                        let nlz = wz.rem_euclid(CHUNK_Z as i32) as usize;
                        for y in 0..CHUNK_Y {
                            let v = nchunk.block_light[nchunk.index(nlx, y, nlz)];
                            if v == 0 {
                                continue;
                            }
                            let idx = chunk.index(lx as usize, y, lz as usize);
                            let block =
                                new_block.get_mut(&(cx, cz)).expect("target chunk present");
                            if chunk.get(lx as usize, y, lz as usize).is_opaque()
                                && chunk.get(lx as usize, y, lz as usize).light_emission() == 0
                            {
                                if v > block[idx] {
                                    block[idx] = v;
                                }
                            } else if v > 1 && v - 1 > block[idx] {
                                block[idx] = v - 1;
                                bqueue.push_back((
                                    base_x.wrapping_add(lx),
                                    y as i32,
                                    base_z.wrapping_add(lz),
                                ));
                            }
                        }
                    }
                }
            }
        }
        while let Some((x, y, z)) = bqueue.pop_front() {
            let cc = (x.div_euclid(CHUNK_X as i32), z.div_euclid(CHUNK_Z as i32));
            let (lx, lz) = (
                x.rem_euclid(CHUNK_X as i32) as usize,
                z.rem_euclid(CHUNK_Z as i32) as usize,
            );
            let here = self.chunks[&cc].get(lx, y as usize, lz);
            if here.is_opaque() && here.light_emission() == 0 {
                continue; // terminal: receives, never spreads
            }
            let v = new_block[&cc][self.chunks[&cc].index(lx, y as usize, lz)];
            if v == 0 {
                continue;
            }
            for (dx, dy, dz) in [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ] {
                let (nx, ny, nz) = (
                    x.wrapping_add(dx),
                    y.wrapping_add(dy),
                    z.wrapping_add(dz),
                );
                if !(0..CHUNK_Y as i32).contains(&ny) {
                    continue;
                }
                let nc = (nx.div_euclid(CHUNK_X as i32), nz.div_euclid(CHUNK_Z as i32));
                if !target_set.contains(&nc) {
                    continue;
                }
                let nlx = nx.rem_euclid(CHUNK_X as i32) as usize;
                let nlz = nz.rem_euclid(CHUNK_Z as i32) as usize;
                let nidx = self.chunks[&nc].index(nlx, ny as usize, nlz);
                let nblock = new_block.get_mut(&nc).expect("target chunk present");
                if self.chunks[&nc].get(nlx, ny as usize, nlz).is_opaque() {
                    if v > nblock[nidx] {
                        nblock[nidx] = v;
                    }
                } else {
                    let cand = v.saturating_sub(1);
                    if cand > nblock[nidx] {
                        nblock[nidx] = cand;
                        bqueue.push_back((nx, ny, nz));
                    }
                }
            }
        }

        let mut changed = Vec::new();
        for (coord, sky) in new_light {
            if let Some(chunk) = self.chunks.get_mut(&coord) {
                if chunk.sky_light != sky {
                    chunk.sky_light = sky;
                    changed.push(coord);
                }
            }
        }
        for (coord, block) in new_block {
            if let Some(chunk) = self.chunks.get_mut(&coord) {
                if chunk.block_light != block {
                    chunk.block_light = block;
                    if !changed.contains(&coord) {
                        changed.push(coord);
                    }
                }
            }
        }
        changed.sort_unstable();
        changed
    }

    /// Gameplay edit. Marks the mesh-dirty chunk (existing behaviour)
    /// plus the light-dirty neighbourhood (edited chunk + loaded
    /// adjacent chunks). Relight is DEFERRED, deliberately not
    /// synchronous: mass edit paths (e.g. clearing a chunk cell by
    /// cell) would otherwise pay a full-chunk BFS per cell. The
    /// integrator drains the queue with `apply_light_dirty` (one
    /// coalesced region recompute) before sampling `light_at` over
    /// edited areas; until then the edited neighbourhood keeps its
    /// previous light values. Failed edits (unloaded chunk / y out
    /// of range) mark nothing, exactly like the mesh-dirty path.
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, block: Block) -> bool {
        if !(0..CHUNK_Y as i32).contains(&y) {
            return false;
        }
        let cx = x.div_euclid(CHUNK_X as i32);
        let cz = z.div_euclid(CHUNK_Z as i32);
        let lx = x.rem_euclid(CHUNK_X as i32) as usize;
        let lz = z.rem_euclid(CHUNK_Z as i32) as usize;
        match self.chunks.get_mut(&(cx, cz)) {
            Some(chunk) => {
                chunk.set(lx, y as usize, lz, block);
                self.dirty.insert((cx, cz));
                self.mark_light_dirty_neighborhood(cx, cz);
                true
            }
            None => false,
        }
    }

    pub fn ensure_chunk(&mut self, cx: i32, cz: i32) {
        if self.chunks.contains_key(&(cx, cz)) {
            return;
        }
        let chunk = self.generate_chunk(cx, cz);
        self.chunks.insert((cx, cz), chunk);
        // Born lit: one full recompute of the new chunk (bulk generation
        // writes blocks directly, so per-cell propagation never runs).
        // The neighbourhood is queued for a later `apply_light_dirty`
        // region pass so cross-border inflow converges once all
        // neighbours exist; generated terrain has no caves, so the
        // single-chunk pass is already exact for it.
        if !self.defer_born_light {
            self.recompute_light(cx, cz);
            // Own light is fresh: leave the dirty set (neighbours
            // still marked; this chunk re-enters their unions when
            // they drain, which is what convergence needs).
            self.light_dirty.remove(&(cx, cz));
        }
        self.mark_light_dirty_neighborhood(cx, cz);
    }

    /// O chamador deve salvar chunks dirty antes; edições de chunks evictados são descartadas.
    pub fn ensure_area(&mut self, cx: i32, cz: i32, radius: i32) {
        let radius = radius.max(0);
        let keep = radius as i64 + 2;
        self.chunks.retain(|&(x, z), _| {
            let chebyshev = (x as i64 - cx as i64)
                .abs()
                .max((z as i64 - cz as i64).abs());
            chebyshev <= keep
        });
        self.dirty.retain(|pos| self.chunks.contains_key(pos));
        self.light_dirty.retain(|pos| self.chunks.contains_key(pos));
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                self.ensure_chunk(cx + dx, cz + dz);
            }
        }
    }

    /// Budgeted streaming variant of [`World::ensure_area`] (v0.33):
    /// same eviction, but generates at most `max_new` missing chunks
    /// (nearest first) so crossing into ungenerated terrain can't
    /// hitch the frame for seconds. Returns chunks still missing.
    pub fn ensure_area_budgeted(&mut self, cx: i32, cz: i32, radius: i32, max_new: usize) -> usize {
        let radius = radius.max(0);
        // v0.35.9 perf: eviction retains only run when the
        // streaming center/radius actually changed (stationary
        // play repeats the same center every frame).
        let center_key = (cx, cz, radius);
        if self.last_ensure != Some(center_key) {
            self.last_ensure = Some(center_key);
            let keep = radius as i64 + 2;
            self.chunks.retain(|&(x, z), _| {
                let chebyshev = (x as i64 - cx as i64)
                    .abs()
                    .max((z as i64 - cz as i64).abs());
                chebyshev <= keep
            });
            self.dirty.retain(|pos| self.chunks.contains_key(pos));
            self.light_dirty.retain(|pos| self.chunks.contains_key(pos));
        }
        let mut missing: Vec<(i64, i32, i32)> = Vec::new();
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let (x, z) = (cx + dx, cz + dz);
                if !self.chunks.contains_key(&(x, z)) {
                    let d2 = (dx as i64) * (dx as i64) + (dz as i64) * (dz as i64);
                    missing.push((d2, x, z));
                }
            }
        }
        missing.sort_unstable();
        let remaining = missing.len().saturating_sub(max_new);
        self.defer_born_light = true;
        for &(_, x, z) in missing.iter().take(max_new) {
            self.ensure_chunk(x, z);
        }
        self.defer_born_light = false;
        remaining
    }

    pub fn is_light_dirty(&self, cx: i32, cz: i32) -> bool {
        self.light_dirty.contains(&(cx, cz))
    }

    pub fn set_defer_born_light(&mut self, on: bool) {
        self.defer_born_light = on;
    }

    /// Nearest missing chunk in the square (dist2, then x, then z —
    /// deterministic), for the unified load-or-generate loop.
    pub fn nearest_missing_chunk(&self, cx: i32, cz: i32, radius: i32) -> Option<(i32, i32)> {
        let mut best: Option<(i64, i32, i32)> = None;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let (x, z) = (cx + dx, cz + dz);
                if !self.chunks.contains_key(&(x, z)) {
                    let d2 = (dx as i64) * (dx as i64) + (dz as i64) * (dz as i64);
                    let cand = (d2, x, z);
                    if best.map_or(true, |b| cand < b) {
                        best = Some(cand);
                    }
                }
            }
        }
        best.map(|(_, x, z)| (x, z))
    }

    pub fn loaded(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
    }

    pub fn loaded_chunk_positions(&self) -> Vec<(i32, i32)> {
        let mut positions: Vec<(i32, i32)> = self.chunks.keys().copied().collect();
        positions.sort_unstable();
        positions
    }

    pub fn dirty_chunks(&self) -> Vec<(i32, i32)> {
        let mut positions: Vec<(i32, i32)> = self.dirty.iter().copied().collect();
        positions.sort_unstable();
        positions
    }

    /// On-disk chunk image (save format v3): block ids as u16 LE.
    pub fn chunk_bytes(&self, cx: i32, cz: i32) -> Option<Vec<u8>> {
        self.chunks.get(&(cx, cz)).map(|chunk| {
            let mut out = Vec::with_capacity(chunk.data.len() * 2);
            for id in &chunk.data {
                out.extend_from_slice(&id.to_le_bytes());
            }
            out
        })
    }

    /// Save/load entry point (block bytes only — the on-disk format is
    /// unchanged). Sky light is derived, never stored: the inserted
    /// chunk starts zeroed and is recomputed immediately, with its
    /// neighbourhood queued for a converged `apply_light_dirty` pass.
    pub fn put_chunk_bytes(&mut self, cx: i32, cz: i32, data: Vec<u8>) -> bool {
        // v3 (beta.5.5): u16 LE ids. Legacy v2 images (u8 ids,
        // incl. the pre-384 64-layer shape) are converted on load
        // so old worlds keep loading; anything else is rejected.
        let decode_u8 = |bytes: &[u8]| -> Vec<u16> {
            bytes.iter().map(|b| *b as u16).collect()
        };
        let decode_u16 = |bytes: &[u8]| -> Vec<u16> {
            bytes
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect()
        };
        let data = if data.len() == CHUNK_VOLUME * 2 {
            decode_u16(&data)
        } else if data.len() == CHUNK_VOLUME {
            decode_u8(&data)
        } else if data.len() == OLD_CHUNK_VOLUME {
            let mut padded = vec![0u16; CHUNK_VOLUME];
            padded[..OLD_CHUNK_VOLUME].copy_from_slice(&decode_u8(&data));
            padded
        } else {
            return false;
        };
        self.chunks.insert((cx, cz), Chunk::from_data(data));
        self.dirty.remove(&(cx, cz));
        if !self.defer_born_light {
            self.recompute_light(cx, cz);
            self.light_dirty.remove(&(cx, cz));
        }
        self.mark_light_dirty_neighborhood(cx, cz);
        true
    }

    pub fn mark_clean(&mut self, cx: i32, cz: i32) {
        self.dirty.remove(&(cx, cz));
    }

    /// Raw block-id slice of a loaded chunk (mesher fast path: own-chunk
    /// cells are read straight from the array instead of a hash lookup
    /// per cell — neighbours still go through `get_block`).
    pub fn chunk_data(&self, cx: i32, cz: i32) -> Option<&[u16]> {
        self.chunks.get(&(cx, cz)).map(|c| c.data.as_slice())
    }

    /// Blocks + light slices of a loaded chunk (mesher snapshot fast
    /// path: array reads instead of a hash probe per cell). `None`
    /// when the chunk is not loaded.
    pub fn chunk_slices(&self, cx: i32, cz: i32) -> Option<ChunkSlices<'_>> {
        self.chunks.get(&(cx, cz)).map(|c| ChunkSlices {
            data: &c.data,
            sky_light: &c.sky_light,
            block_light: &c.block_light,
        })
    }

    /// Topmost non-air Y index in a column (−1 when the chunk is not
    /// loaded or the column is all air). Mesher fast path: at height
    /// 384 most cells are air, so meshing stops at the column top
    /// instead of visiting every layer (identical output — air emits
    /// no faces).
    pub fn column_top(&self, x: i32, z: i32) -> i32 {
        let cx = x.div_euclid(CHUNK_X as i32);
        let cz = z.div_euclid(CHUNK_Z as i32);
        let lx = x.rem_euclid(CHUNK_X as i32) as usize;
        let lz = z.rem_euclid(CHUNK_Z as i32) as usize;
        let Some(chunk) = self.chunks.get(&(cx, cz)) else {
            return -1;
        };
        for y in (0..CHUNK_Y).rev() {
            if chunk.data[chunk.index(lx, y, lz)] != Block::Air.id() {
                return y as i32;
            }
        }
        -1
    }

    /// Ore pass (report §7.3): per row, fractional tries (`floor` plus a
    /// Bernoulli remainder), then tries + random walk. The walk replaces
    /// only Stone/Deepslate hosts, aborts on Air exposure per the row's
    /// discard chance, is bounded by `size * 3` steps, and is clipped to
    /// this chunk, Y 1..=62, and the row's own band (a rejected step
    /// leaves the walker in place) — the band clip is what keeps every
    /// placed ore inside its remapped band (see the deviation note at the
    /// clip below). Mountain-gated rows (emerald only) additionally
    /// require a start column with
    /// `height_at >= EMERALD_MOUNTAIN_MIN_HEIGHT` (40; up to 16 column
    /// picks per try, else the try is skipped) and abort the try when
    /// its start cell is not a Stone/Deepslate host, restoring vanilla's
    /// rarity-by-air-exposure. Fully determined by `(seed, cx, cz, row)`;
    /// no RNG state lives on `World`.
    fn place_ores(&self, chunk: &mut Chunk, cx: i32, cz: i32) {
        for (idx, row) in ORE_ROWS.iter().enumerate() {
            let mut rng = SplitMixRng::new(hash64(
                self.seed ^ 0x4F52,
                cx,
                cz,
                idx as u64 + 1,
            ));
            let expected = row.expected_tries * ORE_DENSITY_SCALE;
            let whole = expected.floor();
            let mut tries = whole as u32;
            if rng.next_f64() < expected - whole {
                tries += 1;
            }
            for _ in 0..tries {
                let mut start_x = (rng.next_u64() % CHUNK_X as u64) as i32;
                let mut start_z = (rng.next_u64() % CHUNK_Z as u64) as i32;
                if row.mountain_only {
                    // Mountain gate (emerald): the try's column must be
                    // high ground (height_at >= 40; h>=44 would be
                    // unreachable — see EMERALD_MOUNTAIN_MIN_HEIGHT).
                    // Re-pick the column up to 16 picks total; if none
                    // qualifies, skip the try.
                    let base_x = cx.wrapping_mul(CHUNK_X as i32);
                    let base_z = cz.wrapping_mul(CHUNK_Z as i32);
                    let mut eligible =
                        self.height_at(base_x + start_x, base_z + start_z) >= EMERALD_MOUNTAIN_MIN_HEIGHT;
                    let mut picks = 1;
                    while !eligible && picks < 16 {
                        start_x = (rng.next_u64() % CHUNK_X as u64) as i32;
                        start_z = (rng.next_u64() % CHUNK_Z as u64) as i32;
                        picks += 1;
                        eligible =
                            self.height_at(base_x + start_x, base_z + start_z) >= EMERALD_MOUNTAIN_MIN_HEIGHT;
                    }
                    if !eligible {
                        continue;
                    }
                }
                let span = (row.max_y - row.min_y + 1) as f64;
                let t = if row.trapezoid {
                    (rng.next_f64() + rng.next_f64()) * 0.5
                } else {
                    rng.next_f64()
                };
                let start_y = (row.min_y + (t * span).floor() as i32).clamp(row.min_y, row.max_y);

                if row.mountain_only {
                    // Emerald only: a non-host start cell aborts the try
                    // outright (no discard=0 walk salvaging air starts —
                    // that salvage was the rarity bug).
                    let start_block =
                        chunk.get(start_x as usize, start_y as usize, start_z as usize);
                    if start_block != Block::Stone && start_block != Block::Deepslate {
                        continue;
                    }
                }

                let (mut px, mut py, mut pz) = (start_x, start_y, start_z);
                let mut placed: u32 = 0;
                let mut steps: u32 = 0;
                let max_steps = row.size * 3;
                while placed < row.size && steps < max_steps {
                    steps += 1;
                    let cur = chunk.get(px as usize, py as usize, pz as usize);
                    if cur == Block::Stone || cur == Block::Deepslate {
                        chunk.set(px as usize, py as usize, pz as usize, row.block);
                        placed += 1;
                        if placed >= row.size {
                            break;
                        }
                    } else if cur == Block::Air && rng.next_f64() < row.discard as f64 {
                        break;
                    }
                    let (nx, ny, nz) = match rng.next_u64() % 6 {
                        0 => (px + 1, py, pz),
                        1 => (px - 1, py, pz),
                        2 => (px, py + 1, pz),
                        3 => (px, py - 1, pz),
                        4 => (px, py, pz + 1),
                        _ => (px, py, pz - 1),
                    };
                    // DEVIATION from §7.3, which clips the walk only to
                    // the chunk and Y 1..=62: the brief's hard-band
                    // invariant (no ore outside its remapped band, e.g.
                    // DiamondOre always y <= 17) requires also rejecting
                    // steps that leave the row's band. A rejected step
                    // leaves the walker in place (counts against the
                    // size*3 step budget), so no placement can ever land
                    // out of band.
                    if (0..CHUNK_X as i32).contains(&nx)
                        && (0..CHUNK_Z as i32).contains(&nz)
                        && (1..CHUNK_Y as i32 - 1).contains(&ny)
                        && ny >= row.min_y
                        && ny <= row.max_y
                    {
                        px = nx;
                        py = ny;
                        pz = nz;
                    }
                }
            }
        }
    }

    fn generate_chunk(&self, cx: i32, cz: i32) -> Chunk {
        let mut chunk = Chunk::new();
        let base_x = cx.wrapping_mul(CHUNK_X as i32);
        let base_z = cz.wrapping_mul(CHUNK_Z as i32);

        if self.flat {
            // Superflat (vanilla default layers): bedrock, dirt, dirt,
            // grass — no ores, trees or terrain variation.
            for lx in 0..CHUNK_X {
                for lz in 0..CHUNK_Z {
                    chunk.set(lx, 0, lz, Block::Bedrock);
                    chunk.set(lx, 1, lz, Block::Dirt);
                    chunk.set(lx, 2, lz, Block::Dirt);
                    chunk.set(lx, 3, lz, Block::Grass);
                }
            }
            return chunk;
        }

        // Per-column height/biome cache (v0.31 optimization): terrain,
        // caves, trees and cacti all read the same 256 values instead
        // of re-running three fbm fields per pass.
        let mut col_h = [0i32; CHUNK_X * CHUNK_Z];
        let mut col_biome = [Biome::Plains; CHUNK_X * CHUNK_Z];
        // Beta.4: per-column multi-noise fitness bases (reused for
        // the surface profile here and the deep-dark rule in the
        // fill loop), plus the depth offset and a cheap deep-dark
        // erosion gate (deep_dark needs erosion in [-1, -0.375]).
        let mut col_cf: Vec<crate::multinoise::ColumnFitness> = Vec::with_capacity(CHUNK_X * CHUNK_Z);
        let mut col_off = [0.0f64; CHUNK_X * CHUNK_Z];
        let mut col_temp = [0.0f64; CHUNK_X * CHUNK_Z];
        let mut col_dd = [false; CHUNK_X * CHUNK_Z];
        let mut col_lush = [false; CHUNK_X * CHUNK_Z];
        let mut col_drip = [false; CHUNK_X * CHUNK_Z];
        // Surface-rule override by jar biome (beta.4b): 0 none,
        // 1 river gravel bed, 2 stone peaks, 3 snowy peaks/slopes.
        let mut col_rule = [0u8; CHUNK_X * CHUNK_Z];
        for lx in 0..CHUNK_X {
            for lz in 0..CHUNK_Z {
                let wx = base_x + lx as i32;
                let wz = base_z + lz as i32;
                let idx = lx * CHUNK_Z + lz;
                let h = self.height_at(wx, wz);
                col_h[idx] = h;
                if self.flat {
                    col_biome[idx] = Biome::Plains;
                    col_cf.push(crate::multinoise::ColumnFitness::new(0.0, 0.0, 0.0, 0.0, 0.0));
                    continue;
                }
                let s = self.climate.sample(wx & !3, wz & !3);
                let off = self
                    .density
                    .eval(&crate::density_data::NODE_OFFSET, wx as f64, 0.0, wz as f64);
                col_off[idx] = off;
                col_temp[idx] = s.temperature;
                col_dd[idx] = (-1.0..=-0.375).contains(&s.erosion);
                col_lush[idx] = s.humidity >= 0.5;
                col_drip[idx] = s.continentalness >= 0.75;
                let cf = crate::multinoise::ColumnFitness::new(
                    s.temperature,
                    s.humidity,
                    s.continentalness,
                    s.erosion,
                    s.weirdness,
                );
                if h < SEA_LEVEL {
                    col_biome[idx] = Biome::Ocean;
                } else {
                    let depth = crate::climate::depth_at(h - 64, off);
                    let jar = cf.biome_at_depth(depth);
                    col_biome[idx] = local_biome(jar);
                    col_rule[idx] = match jar {
                        "river" | "frozen_river" => 1,
                        "jagged_peaks" | "stony_peaks" => 2,
                        "frozen_peaks" | "snowy_slopes" => 3,
                        _ => 0,
                    };
                }
                col_cf.push(cf);
            }
        }

        // Per-column biome-by-depth-slab memo (beta.5.1 hotfix):
        // the preset selection is a ~7k-entry scan; evaluating it
        // per stone cell made chunk generation take minutes.
        // Biome is constant per (column, 8-block slab) here —
        // depth at the slab bottom decides the whole slab.
        let mut biome_slab_cache: std::collections::HashMap<(usize, i32), &'static str> =
            std::collections::HashMap::new();

        // Aquifer top bound for this chunk (beta.6.1, jar ctor `I`):
        // max preliminary surface over the chunk rect widened by the
        // neighbor-sample reach, through the jar's cell-12 formula.
        let aquifer_top = self.aquifer.top_bound(
            &self.density,
            base_x - 48,
            base_z - 48,
            base_x + (CHUNK_X as i32) + 48,
            base_z + (CHUNK_Z as i32) + 48,
        );

        // Terrain, one column at a time. `h` is the y of the surface block.
        // Beta.6.2: the old per-biome top/subsoil recipes are gone —
        // solid cells fill as Stone (deepslate band kept) and the jar
        // surface-rule tree (`surface.rs`) restyles them right after
        // the column fill, as NoiseChunk + SurfaceSystem do.
        for lx in 0..CHUNK_X {
            for lz in 0..CHUNK_Z {
                let wx = base_x + lx as i32;
                let wz = base_z + lz as i32;
                let _ = (wx, wz);
                let h = col_h[lx * CHUNK_Z + lz];
                let _ = col_rule[lx * CHUNK_Z + lz];
                // Beta.5.3 density fill (NoiseChunk-style): a cell
                // is solid iff final_density > 0 there — caves,
                // overhangs and thin bands come out as the graph
                // dictates instead of heightmap mesas. The column
                // scan (h) still picks top/subsoil blocks; the
                // +16 window above the scan top catches thin
                // bands between scan samples. Beta.6.1: non-solid
                // cells go through the aquifer mapper (jar `euc$c`)
                // instead of the flat sea-level water fill.
                let fill_top = h.max(SEA_LEVEL + 16).min(383);
                for y in 0..=fill_top {
                    let density_v = if y == 0 {
                        1.0
                    } else {
                        self.density.final_density(wx, y - 64, wz)
                    };
                    let solid = y != 0 && density_v > 0.0;
                    let block = if y == 0 {
                        Block::Bedrock
                    } else if !solid {
                        self.aquifer
                            .aquifer_block(
                                &self.density,
                                wx,
                                y - 64,
                                wz,
                                density_v,
                                aquifer_top,
                            )
                            .unwrap_or(Block::Air)
                    } else if y <= SEA_LEVEL - 55 {
                        // Java stone->deepslate boundary at Y 8 (index 72);
                        // beta.4b: deep-dark sculk sprinkles here too.
                        let idx = lx * CHUNK_Z + lz;
                        if col_dd[idx] {
                            let depth = crate::climate::depth_at(y - 64, col_off[idx]);
                            let slab_biome = *biome_slab_cache
                                .entry((idx, y >> 3))
                                .or_insert_with(|| {
                                    let d = crate::climate::depth_at(
                                        ((y >> 3) << 3) - 64,
                                        col_off[idx],
                                    );
                                    col_cf[idx].biome_at_depth(d)
                                });
                            if depth > 0.85
                                && slab_biome == "deep_dark"
                                && tree_hash(self.seed, wx + y * 101, wz, 0x5C11) % 100 < 8
                            {
                                Block::Sculk
                            } else {
                                Block::Deepslate
                            }
                        } else {
                            Block::Deepslate
                        }
                    } else {
                        // Stone band with beta.4b cave-biome blocks:
                        // gated per column (erosion/humidity/continent)
                        // so the preset selection only runs where a
                        // cave biome can plausibly win.
                        let idx = lx * CHUNK_Z + lz;
                        let base = if col_dd[idx] || col_lush[idx] || col_drip[idx] {
                            let depth = crate::climate::depth_at(y - 64, col_off[idx]);
                            if depth > 0.1 && depth < 1.35 {
                                let slab_biome = *biome_slab_cache
                                    .entry((idx, y >> 3))
                                    .or_insert_with(|| {
                                        let d = crate::climate::depth_at(
                                            ((y >> 3) << 3) - 64,
                                            col_off[idx],
                                        );
                                        col_cf[idx].biome_at_depth(d)
                                    });
                                match slab_biome {
                                    "deep_dark" => Block::Deepslate,
                                    "lush_caves" => {
                                        if tree_hash(self.seed, wx + y * 101, wz, 0x4055) % 100 < 25 {
                                            Block::MossBlock
                                        } else {
                                            Block::Stone
                                        }
                                    }
                                    "dripstone_caves" => {
                                        if tree_hash(self.seed, wx + y * 101, wz, 0xD121) % 100 < 30 {
                                            Block::DripstoneBlock
                                        } else {
                                            Block::Stone
                                        }
                                    }
                                    _ => Block::Stone,
                                }
                            } else {
                                Block::Stone
                            }
                        } else {
                            Block::Stone
                        };
                        // Deep-dark sculk accents on converted stone.
                        if base == Block::Deepslate
                            && col_dd[idx]
                            && tree_hash(self.seed, wx + y * 101, wz, 0x5C11) % 100 < 8
                        {
                            Block::Sculk
                        } else {
                            base
                        }
                    };
                    // Ore veins (beta.6.3, jar `eva`): replace stone/
                    // deepslate only, after aquifer (fec chain order).
                    let block = if block == Block::Stone || block == Block::Deepslate {
                        self.aquifer
                            .ore_vein_block(&self.density, wx, y - 64, wz)
                            .unwrap_or(block)
                    } else {
                        block
                    };
                    if block != Block::Air {
                        chunk.set(lx, y as usize, lz, block);
                    }
                }
            }
        }

        // Beta.6.2 surface pass (jar `evi` SurfaceSystem): walk each
        // column down from preliminary+1 applying the rule tree to
        // Stone cells, with stoneDepth/surfaceDepth/minY counters
        // mirroring the jar loop (air resets, fluid sets minY once).
        for lx in 0..CHUNK_X {
            for lz in 0..CHUNK_Z {
                let idx = lx * CHUNK_Z + lz;
                let wx = base_x + lx as i32;
                let wz = base_z + lz as i32;
                let prelim_interp = self.density.preliminary_height_interp(wx, wz);
                let t_noise = self.density.prelim_noise_int(wx, wz);
                let prelim_ctx = prelim_interp + t_noise - 8;
                let steep = {
                    // Jar `evh$g$c`: final-surface heights of the
                    // clamped in-chunk neighbors — col_h already holds
                    // them (index heights; differences match Java Y).
                    let nz0 = (lz as i32 - 1).clamp(0, 15) as usize;
                    let nz1 = (lz as i32 + 1).clamp(0, 15) as usize;
                    let nx0 = (lx as i32 - 1).clamp(0, 15) as usize;
                    let nx1 = (lx as i32 + 1).clamp(0, 15) as usize;
                    let north = col_h[lx * CHUNK_Z + nz0];
                    let south = col_h[lx * CHUNK_Z + nz1];
                    let west = col_h[nx0 * CHUNK_Z + lz];
                    let east = col_h[nx1 * CHUNK_Z + lz];
                    south >= north + 4 || west >= east + 4
                };
                // Per-column noise-threshold samples (jar evh.j caches
                // these per column; names used by the rule tree).
                let col_noises: [(&str, f64); 7] = [
                    ("surface", self.density.noise_raw("surface", wx as f64, 0.0, wz as f64)),
                    ("surface_swamp", self.density.noise_raw("surface_swamp", wx as f64, 0.0, wz as f64)),
                    ("packed_ice", self.density.noise_raw("packed_ice", wx as f64, 0.0, wz as f64)),
                    ("ice", self.density.noise_raw("ice", wx as f64, 0.0, wz as f64)),
                    ("powder_snow", self.density.noise_raw("powder_snow", wx as f64, 0.0, wz as f64)),
                    ("calcite", self.density.noise_raw("calcite", wx as f64, 0.0, wz as f64)),
                    ("gravel", self.density.noise_raw("gravel", wx as f64, 0.0, wz as f64)),
                ];
                let cold = col_temp[idx] <= 0.0;
                let mut stone_depth = 0i32;
                let mut min_y: Option<i32> = None;
                let mut run_bottom: Option<i32> = None;
                // Jar `evi` loop start: final surface height + 1 (the
                // eqf prelim sampler tracks the density surface, NOT
                // the preliminary_surface_level tree — beta.6.2 debug
                // showed the tree can sit ~100 blocks below it).
                let start_java = col_h[idx] - 64 + 1;
                let mut y_java = start_java.min(319);
                while y_java >= -64 {
                    let iy = y_java + 64;
                    if !(0..384).contains(&iy) {
                        y_java -= 1;
                        continue;
                    }
                    let b = chunk.get(lx, iy as usize, lz);
                    if b == Block::Air {
                        stone_depth = 0;
                        min_y = None;
                        run_bottom = None;
                        y_java -= 1;
                        continue;
                    }
                    if b == Block::Water || b == Block::Lava {
                        if min_y.is_none() {
                            min_y = Some(y_java + 1);
                        }
                        run_bottom = None;
                        y_java -= 1;
                        continue;
                    }
                    stone_depth += 1;
                    if run_bottom.is_none() {
                        let mut by = y_java;
                        while by > -64 {
                            let bb = chunk.get(lx, (by - 1 + 64) as usize, lz);
                            if bb == Block::Air || bb == Block::Water || bb == Block::Lava {
                                break;
                            }
                            by -= 1;
                        }
                        run_bottom = Some(by);
                    }
                    if b == Block::Stone {
                        let surface_depth = y_java - run_bottom.unwrap() + 1;
                        let biome = col_cf[idx]
                            .biome_at_depth(crate::climate::depth_at(y_java, col_off[idx]));
                        let ctx = crate::surface::SurfaceCtx {
                            fields: &self.density,
                            x: wx,
                            y: y_java,
                            z: wz,
                            stone_depth,
                            surface_depth,
                            min_y,
                            prelim_noise_int: t_noise,
                            prelim_ctx_height: prelim_ctx,
                            biome,
                            steep,
                            cold,
                            col_noises: &col_noises,
                        };
                        if let Some(nb) =
                            crate::surface::eval(&crate::surface_data::SURFACE_RULE, &ctx)
                        {
                            chunk.set(lx, iy as usize, lz, nb);
                        }
                    }
                    y_java -= 1;
                }
            }
        }

        // Caves (beta.5.3): no separate carve pass — the density
        // fill above already leaves cave air exactly where
        // final_density <= 0 (cheese caverns, spaghetti, noodle,
        // pillars), like the jar's single density evaluation.

        // Ores after terrain, before trees: hosts Stone/Deepslate only, so
        // trees/cacti (placed afterwards) are never overwritten by ore.
        self.place_ores(&mut chunk, cx, cz);

        // Trees per biome (report §7.4): deterministic per world column,
        // margin 2 from the chunk border, surface checked against the
        // biome's top block, written only inside this chunk. Desert,
        // Ocean, and Beach (Sand top) get no trees.
        for lx in 0..CHUNK_X as i32 {
            for lz in 0..CHUNK_Z as i32 {
                if lx < 2
                    || lx >= CHUNK_X as i32 - 2
                    || lz < 2
                    || lz >= CHUNK_Z as i32 - 2
                {
                    continue;
                }
                let (ulx, ulz) = (lx as usize, lz as usize);
                let wx = base_x + lx;
                let wz = base_z + lz;
                let h = col_h[lx as usize * CHUNK_Z + lz as usize];
                if h < 1 {
                    continue;
                }
                let biome = col_biome[lx as usize * CHUNK_Z + lz as usize];
                let surface = chunk.get(ulx, h as usize, ulz);
                let (chance, mut trunk_min, mut trunk_max, is_cone): (f32, i32, i32, bool) =
                    match biome {
                        Biome::Plains if surface == Block::Grass => (0.0004, 4, 6, false),
                        Biome::Forest if surface == Block::Grass => (0.035, 4, 7, false),
                        Biome::Taiga if surface == Block::Grass => (0.035, 5, 8, true),
                        Biome::SnowyPlains if surface == Block::SnowyGrass => (0.001, 5, 8, true),
                        Biome::Jungle if surface == Block::Grass && h <= SEA_LEVEL + 40 => (0.10, 4, 12, false),
                        _ => continue,
                    };
                if biome == Biome::Forest {
                    // Oak 2/3 (trunk 4-6) vs birch 1/3 (trunk 5-7); same
                    // blob builder and Log/Leaves blocks in v0.6.
                    if tree_hash(self.seed, wx, wz, 2) % 3 == 0 {
                        trunk_min = 5;
                        trunk_max = 7;
                    } else {
                        trunk_min = 4;
                        trunk_max = 6;
                    }
                }
                let roll = tree_hash(self.seed, wx, wz, 0);
                let roll_chance = ((roll >> 11) as f32) * (1.0 / ((1u64 << 53) as f32));
                if roll_chance >= chance {
                    continue;
                }
                let trunk_range = (trunk_max - trunk_min + 1) as u64;
                let trunk_h = trunk_min + (tree_hash(self.seed, wx, wz, 1) % trunk_range) as i32;
                let top = h + trunk_h;
                if top + 1 >= CHUNK_Y as i32 {
                    continue;
                }

                if is_cone {
                    build_spruce_cone(&mut chunk, lx, lz, top);
                } else {
                    build_blob_canopy(&mut chunk, lx, lz, top);
                }
                for y in h + 1..=top {
                    chunk.set(ulx, y as usize, ulz, Block::Log);
                }
            }
        }

        // Cacti in the desert: own hash salts (fields the tree pass never
        // uses), margin 1, only on Sand, never horizontally adjacent to
        // Water at the cactus base height.
        for lx in 1..CHUNK_X as i32 - 1 {
            for lz in 1..CHUNK_Z as i32 - 1 {
                let (ulx, ulz) = (lx as usize, lz as usize);
                let wx = base_x + lx;
                let wz = base_z + lz;
                let h = col_h[lx as usize * CHUNK_Z + lz as usize];
                if h < 1 || h + 1 >= CHUNK_Y as i32 {
                    continue;
                }
                if col_biome[lx as usize * CHUNK_Z + lz as usize] != Biome::Desert {
                    continue;
                }
                if chunk.get(ulx, h as usize, ulz) != Block::Sand {
                    continue;
                }
                let base_y = (h + 1) as usize;
                // Structurally guaranteed empty: Desert requires
                // h >= SEA_LEVEL (below that biome_at is Ocean), so the
                // cactus base sits at y >= SEA_LEVEL + 1, above the
                // waterline — no neighbor can be Water at base_y. The
                // check is kept as a defensive invariant, not a filter
                // that can currently fire.
                let touches_water = [(lx - 1, lz), (lx + 1, lz), (lx, lz - 1), (lx, lz + 1)]
                    .iter()
                    .any(|&(nx, nz)| {
                        chunk.get(nx as usize, base_y, nz as usize) == Block::Water
                    });
                if touches_water {
                    continue;
                }
                let roll = tree_hash(self.seed, wx, wz, 0xCA07);
                let chance = ((roll >> 11) as f32) * (1.0 / ((1u64 << 53) as f32));
                if chance >= 0.004 {
                    continue;
                }
                let cactus_h = 1 + (tree_hash(self.seed, wx, wz, 0xCA08) % 3) as i32;
                for y in h + 1..=h + cactus_h {
                    if y >= CHUNK_Y as i32 {
                        break;
                    }
                    if chunk.get(ulx, y as usize, ulz) == Block::Air {
                        chunk.set(ulx, y as usize, ulz, Block::Cactus);
                    }
                }
            }
        }

        chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;

    #[test]
    fn constants_match_brief() {
        assert_eq!(CHUNK_X, 16);
        assert_eq!(CHUNK_Y, 384);
        assert_eq!(CHUNK_Z, 16);
        assert_eq!(SEA_LEVEL, 127);
        assert_eq!(MIN_Y, -64);
        assert_eq!(DEFAULT_SEED, 1337);
        assert_eq!(ORE_DENSITY_SCALE, 1.0);
    }

    #[test]
    fn chunk_get_set_index_are_consistent() {
        let mut chunk = Chunk::new();
        // Fresh chunk is all Air.
        assert_eq!(chunk.get(0, 0, 0), Block::Air);
        assert_eq!(chunk.get(15, 383, 15), Block::Air);

        chunk.set(1, 2, 3, Block::Stone);
        chunk.set(15, 383, 15, Block::Glass);
        chunk.set(0, 0, 0, Block::Bedrock);
        assert_eq!(chunk.get(1, 2, 3), Block::Stone);
        assert_eq!(chunk.get(15, 383, 15), Block::Glass);
        assert_eq!(chunk.get(0, 0, 0), Block::Bedrock);
        // Distinct local coords must not alias.
        assert_eq!(chunk.get(2, 2, 3), Block::Air);
        assert_eq!(chunk.get(1, 3, 3), Block::Air);
        assert_ne!(chunk.index(1, 2, 3), chunk.index(2, 2, 3));
        assert_ne!(chunk.index(1, 2, 3), chunk.index(1, 3, 3));
        assert_ne!(chunk.index(1, 2, 3), chunk.index(1, 2, 4));
    }

    #[test]
    fn same_seed_same_height_and_blocks_in_separate_worlds() {
        let mut w1 = World::new(DEFAULT_SEED);
        let mut w2 = World::new(DEFAULT_SEED);
        w1.ensure_chunk(0, 0);
        w2.ensure_chunk(0, 0);

        for x in -8..16 {
            for z in -8..16 {
                assert_eq!(
                    w1.height_at(x, z),
                    w2.height_at(x, z),
                    "height mismatch at ({x}, {z})"
                );
                let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
                if !w1.loaded(cx, cz) {
                    w1.ensure_chunk(cx, cz);
                }
                if !w2.loaded(cx, cz) {
                    w2.ensure_chunk(cx, cz);
                }
                for y in [0, 1, 5, 20, 30, 40, 63] {
                    assert_eq!(
                        w1.get_block(x, y, z),
                        w2.get_block(x, y, z),
                        "block mismatch at ({x}, {y}, {z})"
                    );
                }
            }
        }
    }

    #[test]
    fn bedrock_at_origin() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        assert_eq!(w.get_block(0, 0, 0), Block::Bedrock);
        assert_eq!(w.get_block(15, 0, 15), Block::Bedrock);
    }

    #[test]
    fn water_at_sea_level_below_sea() {
        // Beta.6.1 aquifer semantics (jar `euc$c`): the sea-level cell
        // (Java 63) itself is AIR (fluid level 63 fills y < 63), and
        // ocean columns carry Water at SEA_LEVEL-1 where the aquifer
        // centers are wet. The pre-aquifer blanket fill put Water AT
        // SEA_LEVEL, one block higher than the jar.
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_area(0, 0, 4);
        let mut water_below_sea = 0;
        let mut ocean_columns = 0;
        for x in -64..64 {
            for z in -64..64 {
                if w.height_at(x, z) < SEA_LEVEL {
                    ocean_columns += 1;
                    if w.get_block(x, SEA_LEVEL - 1, z) == Block::Water {
                        water_below_sea += 1;
                    }
                }
            }
        }
        assert!(ocean_columns > 0, "sampled grid must contain ocean columns");
        assert!(
            water_below_sea > 0,
            "aquifer must fill water below sea level in ocean columns"
        );
    }

    #[test]
    fn ensure_area_loads_square_and_unloaded_is_air() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_area(0, 0, 2);
        let mut count = 0;
        for cx in -2..=2 {
            for cz in -2..=2 {
                assert!(w.loaded(cx, cz), "chunk ({cx}, {cz}) should be loaded");
                count += 1;
            }
        }
        assert_eq!(count, 25);
        // Outside any loaded chunk -> Air; y outside 0..384 -> Air.
        assert_eq!(w.get_block(1000, 10, 1000), Block::Air);
        assert_eq!(w.get_block(0, -1, 0), Block::Air);
        assert_eq!(w.get_block(0, 384, 0), Block::Air);
    }

    #[test]
    fn ensure_area_unloads_beyond_radius_plus_two() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_area(0, 0, 1);
        w.ensure_chunk(3, 0);
        w.ensure_chunk(4, 0);
        w.ensure_chunk(10, 0);
        assert!(w.loaded(3, 0));
        assert!(w.loaded(4, 0));
        assert!(w.loaded(10, 0));

        // Re-ensuring radius 1 retains Chebyshev <= 1+2 = 3 only.
        w.ensure_area(0, 0, 1);
        assert!(w.loaded(3, 0), "Chebyshev 3 == radius+2 must be retained");
        assert!(!w.loaded(4, 0), "Chebyshev 4 > radius+2 must be unloaded");
        assert!(!w.loaded(10, 0), "Chebyshev 10 > radius+2 must be unloaded");
    }

    #[test]
    fn negative_coords_roundtrip_in_chunk_minus_1_minus_1() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(-1, -1);
        assert!(w.loaded(-1, -1));
        assert!(w.set_block(-1, 10, -1, Block::Stone));
        assert_eq!(w.get_block(-1, 10, -1), Block::Stone);
        // Corner of that chunk: local (0,0) == world (-16,-16) offset.
        assert!(w.set_block(-16, 20, -16, Block::Glass));
        assert_eq!(w.get_block(-16, 20, -16), Block::Glass);
        // set_block fails cleanly when chunk is absent or y is outside.
        assert!(!w.set_block(1000, 10, 1000, Block::Stone));
        assert!(!w.set_block(-1, -1, -1, Block::Stone));
        assert!(!w.set_block(-1, 384, -1, Block::Stone));
    }

    #[test]
    fn height_at_is_clamped() {
        let w = World::new(DEFAULT_SEED);
        for x in (-200..200).step_by(7) {
            for z in (-200..200).step_by(7) {
                let h = w.height_at(x, z);
                assert!(
                    (65..=352).contains(&h),
                    "height {h} out of 65..=352 at ({x}, {z})"
                );
            }
        }
    }

    #[test]
    fn trees_exist_in_sampled_area() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_area(0, 0, 4);
        let mut found_log: Option<(i32, i32, i32)> = None;
        'outer: for x in -64..80 {
            for z in -64..80 {
                for y in 1..CHUNK_Y as i32 {
                    if w.get_block(x, y, z) == Block::Log {
                        found_log = Some((x, y, z));
                        break 'outer;
                    }
                }
            }
        }
        let (x, y, z) = found_log.expect("sampled area must contain at least one tree trunk");
        // A trunk is vertical and canopy leaves sit next to its top.
        assert_eq!(w.get_block(x, y + 1, z), Block::Log);
        let mut has_leaves = false;
        for dx in -2..=2 {
            for dz in -2..=2 {
                for dy in 0..=3 {
                    if w.get_block(x + dx, y + dy, z + dz) == Block::Leaves {
                        has_leaves = true;
                    }
                }
            }
        }
        assert!(has_leaves, "tree at ({x}, {y}, {z}) must have a leaf canopy");
    }

    #[test]
    fn generated_chunks_are_clean_set_block_marks_dirty_sorted() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        w.ensure_chunk(-1, 0);
        assert_eq!(w.loaded_chunk_positions(), vec![(-1, 0), (0, 0)]);
        assert!(w.dirty_chunks().is_empty(), "generated chunks must be clean");

        assert!(w.set_block(3, 10, 4, Block::Stone));
        assert_eq!(w.dirty_chunks(), vec![(0, 0)]);

        assert!(w.set_block(-1, 10, 0, Block::Glass));
        assert_eq!(w.dirty_chunks(), vec![(-1, 0), (0, 0)]);

        // Failed edits must not mark anything dirty.
        assert!(!w.set_block(1000, 10, 1000, Block::Stone));
        assert!(!w.set_block(3, 384, 4, Block::Stone));
        assert_eq!(w.dirty_chunks(), vec![(-1, 0), (0, 0)]);

        w.mark_clean(0, 0);
        assert_eq!(w.dirty_chunks(), vec![(-1, 0)]);
        w.mark_clean(0, 0);
        assert_eq!(w.dirty_chunks(), vec![(-1, 0)]);
    }

    #[test]
    fn chunk_bytes_copy_and_put_roundtrip_clean() {
        let mut w1 = World::new(DEFAULT_SEED);
        w1.ensure_chunk(0, 0);
        assert!(w1.set_block(0, 0, 0, Block::Glass));

        let mut bytes = w1.chunk_bytes(0, 0).expect("loaded chunk has bytes");
        assert_eq!(bytes.len(), CHUNK_VOLUME * 2);
        bytes[0] = Block::Stone.id() as u8;
        // chunk_bytes is a copy: mutating it must not touch the world.
        assert_eq!(w1.get_block(0, 0, 0), Block::Glass);
        assert!(w1.chunk_bytes(9, 9).is_none());

        let bytes = w1.chunk_bytes(0, 0).unwrap();
        let mut w2 = World::new(DEFAULT_SEED);
        assert!(w2.put_chunk_bytes(0, 0, bytes));
        assert!(w2.loaded(0, 0));
        assert_eq!(w2.get_block(0, 0, 0), Block::Glass);
        assert!(w2.dirty_chunks().is_empty(), "put_chunk_bytes inserts clean");
    }

    fn is_ore_block(b: Block) -> bool {
        matches!(
            b,
            Block::CoalOre
                | Block::IronOre
                | Block::CopperOre
                | Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre
        )
    }

    #[test]
    fn biome_for_threshold_table() {
        // Ocean wins by height, whatever the climate says.
        assert_eq!(biome_for(0.8, 0.4, SEA_LEVEL - 1), Biome::Ocean);
        assert_eq!(biome_for(2.0, 0.0, 65), Biome::Ocean);
        assert_eq!(biome_for(0.0, 1.0, SEA_LEVEL - 1), Biome::Ocean);
        // surface_y == SEA_LEVEL is land, not ocean.
        assert_ne!(biome_for(0.8, 0.4, SEA_LEVEL), Biome::Ocean);

        // Desert: temp >= 1.35 && down <= 0.35 (both bounds inclusive).
        assert_eq!(biome_for(1.35, 0.35, SEA_LEVEL + 10), Biome::Desert);
        assert_eq!(biome_for(2.0, 0.0, SEA_LEVEL + 10), Biome::Desert);
        assert_eq!(biome_for(1.34, 0.0, SEA_LEVEL + 10), Biome::Plains);
        assert_eq!(biome_for(1.35, 0.36, SEA_LEVEL + 10), Biome::Plains);

        // SnowyPlains: temp <= 0.18, checked before Taiga/Forest.
        assert_eq!(biome_for(0.18, 0.0, SEA_LEVEL + 10), Biome::SnowyPlains);
        assert_eq!(biome_for(0.0, 0.9, SEA_LEVEL + 10), Biome::SnowyPlains);
        assert_eq!(biome_for(0.19, 0.9, SEA_LEVEL + 10), Biome::Taiga);

        // Taiga: temp < 0.48 && down >= 0.50.
        assert_eq!(biome_for(0.47, 0.50, SEA_LEVEL + 10), Biome::Taiga);
        assert_eq!(biome_for(0.25, 0.8, SEA_LEVEL + 10), Biome::Taiga);
        assert_eq!(biome_for(0.47, 0.49, SEA_LEVEL + 10), Biome::Plains);
        // temp == 0.48 exits Taiga; wet enough there falls through to Forest.
        assert_eq!(biome_for(0.48, 0.8, SEA_LEVEL + 10), Biome::Forest);

        // Jungle: temp >= 0.82 && down >= 0.62.
        assert_eq!(biome_for(0.82, 0.62, SEA_LEVEL + 10), Biome::Jungle);
        assert_eq!(biome_for(0.95, 0.9, SEA_LEVEL + 10), Biome::Jungle);
        assert_eq!(biome_for(0.82, 0.61, SEA_LEVEL + 10), Biome::Forest);
        assert_eq!(biome_for(0.81, 0.9, SEA_LEVEL + 10), Biome::Forest);

        // Forest: down >= 0.58 && temp >= 0.42 (and not Jungle above).
        assert_eq!(biome_for(0.70, 0.58, SEA_LEVEL + 10), Biome::Forest);
        assert_eq!(biome_for(0.70, 0.57, SEA_LEVEL + 10), Biome::Plains);

        // Else Plains (vanilla plains climate and a mild temperate cell).
        assert_eq!(biome_for(0.8, 0.4, SEA_LEVEL + 10), Biome::Plains);
        assert_eq!(biome_for(0.5, 0.5, SEA_LEVEL + 10), Biome::Plains);
    }

    #[test]
    fn biome_water_color_all_variants_match_jar_report() {
        // jar-worldgen-report §3 (line 133): all 10 sampled 1.21.11
        // biomes have water_color = #3f76e4 == [63, 118, 228]; all 7
        // local variants are among the sampled set.
        for biome in [
            Biome::Ocean,
            Biome::Desert,
            Biome::SnowyPlains,
            Biome::Taiga,
            Biome::Jungle,
            Biome::Forest,
            Biome::Plains,
        ] {
            assert_eq!(
                biome.water_color(),
                [63, 118, 228],
                "{biome:?} water_color must be #3f76e4"
            );
            assert_eq!(biome.water_color(), [0x3F, 0x76, 0xE4]);
        }
    }

    #[test]
    fn biome_recipes_desert_and_snowy_columns() {
        let mut w = World::new(DEFAULT_SEED);
        let mut desert: Option<(i32, i32, i32)> = None;
        let mut snowy: Option<(i32, i32, i32)> = None;
        'scan: for x in (-4096..4096).step_by(16) {
            for z in (-4096..4096).step_by(16) {
                let h = w.height_at(x, z);
                if h <= SEA_LEVEL + 1 {
                    continue; // beach recipe would mask the biome recipe
                }
                // Beta.5: skip columns whose subsoil the density
                // cave carve would eat (recipe asserts below need
                // the intact stack).
                let subsoil_intact = (1..=5)
                    .all(|k| w.density.cave_value(x, h - 64 - k, z) > 0.0);
                match w.biome_at(x, z) {
                    Biome::Desert if desert.is_none() && subsoil_intact => {
                        desert = Some((x, z, h))
                    }
                    Biome::SnowyPlains if snowy.is_none() && subsoil_intact => {
                        snowy = Some((x, z, h))
                    }
                    _ => {}
                }
                if desert.is_some() && snowy.is_some() {
                    break 'scan;
                }
            }
        }
        let (dx, dz, dh) = desert.expect("grid must contain a Desert column above beach");
        w.ensure_chunk(dx.div_euclid(16), dz.div_euclid(16));
        assert_eq!(w.get_block(dx, dh, dz), Block::Sand, "desert top");
        assert_eq!(w.get_block(dx, dh - 1, dz), Block::Sand);
        // Jar desert rule: sandstone where stone_depth(ceiling) <= 1,
        // i.e. at solid-segment bottoms — within the next cells a
        // sandstone must appear, everything above it sand.
        let band: Vec<Block> = (0..=5).map(|k| w.get_block(dx, dh - k, dz)).collect();
        assert!(
            band.iter().all(|b| *b == Block::Sand || *b == Block::Sandstone),
            "desert column must be sand/sandstone only: {band:?}"
        );
        assert!(
            band.contains(&Block::Sandstone),
            "desert column must reach sandstone within 5 cells: {band:?}"
        );

        let (sx, sz, sh) = snowy.expect("grid must contain a SnowyPlains column above beach");
        w.ensure_chunk(sx.div_euclid(16), sz.div_euclid(16));
        // Jar snowy_plains surface is grass_block (snowy=false); the
        // snow layer on top is weather, not a surface rule (beta.6.2).
        assert_eq!(w.get_block(sx, sh, sz), Block::Grass, "snowy top");
        // Below the top the jar rules are depth/biome driven; at a
        // biome boundary the 3D biome can flip to a neighbour whose
        // branch yields Stone (beta.6.2 debug) — accept Dirt or Stone.
        assert!(
            matches!(w.get_block(sx, sh - 1, sz), Block::Dirt | Block::Stone),
            "snowy sh-1"
        );
        assert!(
            matches!(
                w.get_block(sx, sh - 3, sz),
                Block::Dirt | Block::Stone | Block::Grass | Block::SnowyGrass
            ),
            "snowy sh-3"
        );
    }

    #[test]
    fn deep_dark_biome_selected_underground_somewhere() {
        // Beta.4: the multi-noise selector must reach deep_dark
        // underground (depth point 1.1 + erosion r[0..1]) within a
        // reasonable scan of the default seed.
        let w = World::new(DEFAULT_SEED);
        let mut found = false;
        'scan: for x in (-2048..2048).step_by(32) {
            for z in (-2048..2048).step_by(32) {
                let s = w.climate.sample(x, z);
                if !(-1.0..=-0.4).contains(&s.erosion) {
                    continue;
                }
                if w.jar_biome_at(x, 10, z) == "deep_dark" {
                    found = true;
                    break 'scan;
                }
            }
        }
        assert!(found, "grid must contain a deep_dark underground column");
    }

    #[test]
    fn cave_biome_blocks_generate() {
        // Beta.4b: deep_dark columns yield Sculk, lush_caves yield
        // MossBlock, dripstone_caves yield DripstoneBlock in the
        // generated chunk stone band.
        let mut w = World::new(DEFAULT_SEED);
        let mut counts = (0u32, 0u32, 0u32);
        let mut found = (false, false, false);
        'scan: for x in (-4096..4096).step_by(32) {
            for z in (-4096..4096).step_by(32) {
                let s = w.climate.sample(x, z);
                let want_dd = !found.0 && (-1.0..=-0.4).contains(&s.erosion);
                let want_lush = !found.1 && s.humidity >= 0.5;
                let want_drip = !found.2 && s.continentalness >= 0.8;
                if !(want_dd || want_lush || want_drip) {
                    continue;
                }
                let h = w.height_at(x, z);
                let mut hit = (false, false, false);
                if want_dd && w.jar_biome_at(x, 85, z) == "deep_dark" {
                    hit.0 = true;
                }
                if want_lush
                    && h > 115
                    && [90, 110, 130].iter().any(|&y| w.jar_biome_at(x, y, z) == "lush_caves")
                {
                    hit.1 = true;
                }
                if want_drip
                    && h > 115
                    && [90, 110, 130]
                        .iter()
                        .any(|&y| w.jar_biome_at(x, y, z) == "dripstone_caves")
                {
                    hit.2 = true;
                }
                if !(hit.0 || hit.1 || hit.2) {
                    continue;
                }
                w.ensure_chunk(x.div_euclid(16), z.div_euclid(16));
                let (cx, cz) = (x.div_euclid(16) * 16, z.div_euclid(16) * 16);
                for bx in cx..cx + 16 {
                    for bz in cz..cz + 16 {
                        for by in 0..h {
                            match w.get_block(bx, by, bz) {
                                Block::Sculk => counts.0 += 1,
                                Block::MossBlock => counts.1 += 1,
                                Block::DripstoneBlock => counts.2 += 1,
                                _ => {}
                            }
                        }
                    }
                }
                found.0 |= hit.0;
                found.1 |= hit.1;
                found.2 |= hit.2;
                if found.0 && found.1 && found.2 {
                    break 'scan;
                }
            }
        }
        assert!(found.0 && counts.0 > 0, "deep_dark columns must yield Sculk (found={found:?} counts={counts:?})");
        assert!(found.1 && counts.1 > 0, "lush_caves columns must yield MossBlock (found={found:?} counts={counts:?})");
        assert!(found.2 && counts.2 > 0, "dripstone_caves columns must yield DripstoneBlock (found={found:?} counts={counts:?})");
    }

    #[test]
    fn density_caves_carve_pockets_below_surface() {
        // Beta.5: the density-graph cave carve must open pockets
        // below the surface while the surface cell stays solid.
        let mut w = World::new(DEFAULT_SEED);
        let mut cave_air = 0u32;
        let mut checked_cols = 0u32;
        for cx in -2..=2 {
            for cz in -2..=2 {
                w.ensure_chunk(cx, cz);
            }
        }
        for x in -32..32 {
            for z in -32..32 {
                let h = w.height_at(x, z);
                assert_ne!(
                    w.get_block(x, h, z),
                    Block::Air,
                    "surface cell must stay solid at ({x},{z})"
                );
                for y in 24..h.saturating_sub(1) {
                    if w.get_block(x, y, z) == Block::Air {
                        cave_air += 1;
                    }
                }
                checked_cols += 1;
            }
        }
        assert!(checked_cols > 0);
        assert!(
            cave_air > 20,
            "density caves must carve pockets near origin, got {cave_air} air cells"
        );
    }

    #[test]
    fn surface_heights_are_smooth_not_farlands() {
        // Beta.5 regression: direct sampling of the density graph
        // produced one-block spikes (thin positive bands found by
        // the height scan). With jar-style 4x8 interpolation the
        // surface must be locally smooth on the seeds that broke.
        for seed in [777u64, 2024, DEFAULT_SEED] {
            let w = World::new(seed);
            let mut prev = w.height_at(0, 0);
            for x in 1..64 {
                let h = w.height_at(x, 0);
                assert!(
                    (h - prev).abs() < 48,
                    "seed {seed}: height jump {} -> {h} at x={x} (farlands spike)",
                    prev
                );
                prev = h;
            }
        }
    }

    #[test]
    fn deepslate_below_subsoil_on_high_columns() {
        let mut w = World::new(DEFAULT_SEED);
        let mut checked = 0;
        let mut saw_deepslate = false;
        'scan: for x in (-128..128).step_by(8) {
            for z in (-128..128).step_by(8) {
                let h = w.height_at(x, z);
                if h < 25 {
                    continue; // y=5 must sit below every recipe's subsoil (max depth 5)
                }
                w.ensure_chunk(x.div_euclid(16), z.div_euclid(16));
                let b = w.get_block(x, 5, z);
                assert!(
                    b == Block::Deepslate || is_ore_block(b),
                    "y=5 below subsoil at ({x}, {z}) h={h} must be Deepslate \
                     (or an ore replacing it), got {b:?}"
                );
                saw_deepslate |= b == Block::Deepslate;
                checked += 1;
                if checked >= 20 {
                    break 'scan;
                }
            }
        }
        assert!(checked >= 20, "need at least 20 high columns, got {checked}");
        assert!(saw_deepslate, "sampled y=5 cells must include Deepslate");
    }

    #[test]
    fn ores_present_in_bands_never_at_surface_and_deterministic() {
        let mut w1 = World::new(DEFAULT_SEED);
        let mut counts1: std::collections::HashMap<Block, usize> = std::collections::HashMap::new();
        for cx in -1..=1 {
            for cz in -1..=1 {
                w1.ensure_chunk(cx, cz);
            }
        }
        for cx in -1..=1 {
            for cz in -1..=1 {
                for lx in 0..16 {
                    for lz in 0..16 {
                        let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                        // Beta.5.3: with density fill, solid bands can
                        // float above the height_at scan top — "below
                        // surface" means below the column's actual
                        // top solid cell in the generated chunk.
                        let col_top = (0..CHUNK_Y as i32)
                            .rev()
                            .find(|&y| w1.get_block(x, y, z).is_solid())
                            .unwrap_or(0);
                        for y in 0..CHUNK_Y as i32 {
                            let b = w1.get_block(x, y, z);
                            if !is_ore_block(b) {
                                continue;
                            }
                            *counts1.entry(b).or_default() += 1;
                            // No ore above the column's top solid
                            // cell. (An ore may cap exposed stone —
                            // cliff faces and floating bands show
                            // ores in vanilla too; grass tops are
                            // never hosts by construction.)
                            assert!(
                                y <= col_top,
                                "ore {b:?} above column top ({x}, {z}) y={y} top={col_top}"
                            );
                            // v0.24 bands: unions of the remapped ORE_ROWS.
                            let in_band = match b {
                                Block::CoalOre => (50..=250).contains(&y),
                                Block::IronOre => (6..=250).contains(&y),
                                Block::CopperOre => (38..=166).contains(&y),
                                Block::GoldOre => (6..=226).contains(&y),
                                Block::RedstoneOre => (6..=66).contains(&y),
                                Block::LapisOre => (6..=122).contains(&y),
                                Block::DiamondOre => (6..=70).contains(&y),
                                Block::EmeraldOre => (38..=250).contains(&y),
                                _ => unreachable!(),
                            };
                            assert!(in_band, "ore {b:?} out of remapped band at y={y} ({x}, {z})");
                        }
                    }
                }
            }
        }
        // Probe scope matches the generated fixture exactly: chunks
        // cx,cz in -1..=1 cover world x,z in [-16, 32).
        let mountain_cols = (-16..32)
            .flat_map(|x| (-16..32).map(move |z| (x, z)))
            .filter(|&(x, z)| w1.height_at(x, z) >= EMERALD_MOUNTAIN_MIN_HEIGHT)
            .count();
        eprintln!(
            "mountain columns (h>={EMERALD_MOUNTAIN_MIN_HEIGHT}) in 3x3 fixture \
             (world x,z in -16..32): {mountain_cols}"
        );
        eprintln!("ore counts (3x3 chunks, seed {DEFAULT_SEED}): {counts1:?}");
        assert!(counts1.get(&Block::CoalOre).copied().unwrap_or(0) >= 1, "expected >=1 CoalOre");
        assert!(counts1.get(&Block::IronOre).copied().unwrap_or(0) >= 1, "expected >=1 IronOre");

        // Density bounds (round-1 fix): measured post-fix on this fixture
        // are CopperOre 250 (~27.8/chunk) and GoldOre 108 total; bounds sit
        // ~50% above those measurements and still catch the pre-fix
        // CopperOre 919. EmeraldOre here is bounded by the reviewer's
        // 25 cap rather than 1.5x of its (near-zero) fixture count; it
        // catches the pre-fix 187 while leaving the h>=40 mountain gate
        // room to function — positive engagement in highland chunks is
        // pinned by emerald_engages_in_highland_chunk below.
        let copper = counts1.get(&Block::CopperOre).copied().unwrap_or(0);
        let gold = counts1.get(&Block::GoldOre).copied().unwrap_or(0);
        let emerald = counts1.get(&Block::EmeraldOre).copied().unwrap_or(0);
        assert!(copper <= 375, "CopperOre density too high: {copper} > 375");
        assert!(gold <= 162, "GoldOre density too high: {gold} > 162");
        assert!(emerald <= 25, "EmeraldOre density too high: {emerald} > 25");

        // Same seed => identical ore counts (and blocks) in a second world.
        let mut w2 = World::new(DEFAULT_SEED);
        let mut counts2: std::collections::HashMap<Block, usize> = std::collections::HashMap::new();
        for cx in -1..=1 {
            for cz in -1..=1 {
                w2.ensure_chunk(cx, cz);
                for lx in 0..16 {
                    for lz in 0..16 {
                        let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                        for y in 0..CHUNK_Y as i32 {
                            let b = w2.get_block(x, y, z);
                            if is_ore_block(b) {
                                *counts2.entry(b).or_default() += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(counts1, counts2, "same seed must reproduce identical ore counts");
    }

    #[test]
    fn cactus_columns_in_desert_area_sit_on_sand() {
        let mut w = World::new(DEFAULT_SEED);
        // Anchor on a dense desert patch (beta.4: biome_at is the
        // jar multi-noise selection mapped to the local profile).
        // Climate-only prefilter first — biome_at pays a density
        // height scan plus a preset fitness build per column, far
        // too slow over a ±4096 grid in debug. Jar desert sits in
        // the hottest temperature band with low erosion; candidates
        // are confirmed through biome_at itself, early-exit once a
        // column has >= 20 desert neighbors in its 5x5 patch.
        let desertish = |s: &crate::climate::ClimateParams| s.temperature >= 0.45;
        let mut found: Option<(i32, i32)> = None;
        'scan: for x in (-4096..4096).step_by(16) {
            for z in (-4096..4096).step_by(16) {
                if !desertish(&w.climate.sample(x, z)) {
                    continue;
                }
                if w.height_at(x, z) <= SEA_LEVEL + 1 || w.biome_at(x, z) != Biome::Desert {
                    continue;
                }
                let neighbors = (-2..=2)
                    .flat_map(|ox| (-2..=2).map(move |oz| (ox, oz)))
                    .filter(|&(ox, oz)| w.biome_at(x + ox * 16, z + oz * 16) == Biome::Desert)
                    .count();
                if neighbors >= 10 {
                    found = Some((x, z));
                    break 'scan;
                }
            }
        }
        let (dx, dz) = found.expect("grid must contain a dense Desert patch above beach");
        for cx in dx.div_euclid(16) - 1..=dx.div_euclid(16) + 1 {
            for cz in dz.div_euclid(16) - 1..=dz.div_euclid(16) + 1 {
                w.ensure_chunk(cx, cz);
            }
        }
        let mut cactus_columns = 0;
        for x in dx - 24..dx + 24 {
            for z in dz - 24..dz + 24 {
                // Base of a cactus column: Cactus with no Cactus below it.
                if w.get_block(x, w.height_at(x, z) + 1, z) != Block::Cactus {
                    continue;
                }
                cactus_columns += 1;
                let h = w.height_at(x, z);
                assert_eq!(w.get_block(x, h, z), Block::Sand, "cactus base at ({x}, {z})");
                assert_eq!(w.biome_at(x, z), Biome::Desert, "cactus biome at ({x}, {z})");
                let mut height = 0;
                while w.get_block(x, h + 1 + height, z) == Block::Cactus {
                    height += 1;
                }
                assert!((1..=3).contains(&height), "cactus height {height} at ({x}, {z})");
                for (nx, nz) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                    assert_ne!(
                        w.get_block(nx, h + 1, nz),
                        Block::Water,
                        "cactus adjacent to water at ({x}, {z})"
                    );
                }
            }
        }
        eprintln!("cactus columns in 3x3 chunks around desert ({dx}, {dz}): {cactus_columns}");
        assert!(cactus_columns >= 1, "desert area must contain at least one cactus");
    }

    #[test]
    fn taiga_spruce_cone_tree_exists() {
        let mut w = World::new(DEFAULT_SEED);
        let mut found: Option<(i32, i32)> = None;
        'scan: for x in (-4096..4096).step_by(16) {
            for z in (-4096..4096).step_by(16) {
                if w.height_at(x, z) > SEA_LEVEL + 1 && w.biome_at(x, z) == Biome::Taiga {
                    found = Some((x, z));
                    break 'scan;
                }
            }
        }
        let (tx, tz) = found.expect("grid must contain a Taiga column above beach");
        for cx in tx.div_euclid(16) - 1..=tx.div_euclid(16) + 1 {
            for cz in tz.div_euclid(16) - 1..=tz.div_euclid(16) + 1 {
                w.ensure_chunk(cx, cz);
            }
        }
        let mut cones = 0;
        for x in tx - 24..tx + 24 {
            for z in tz - 24..tz + 24 {
                if w.biome_at(x, z) != Biome::Taiga {
                    continue;
                }
                let h = w.height_at(x, z);
                if w.get_block(x, h, z) != Block::Grass {
                    continue;
                }
                let mut top = h;
                while w.get_block(x, top + 1, z) == Block::Log {
                    top += 1;
                }
                let trunk = top - h;
                if !(5..=8).contains(&trunk) {
                    continue;
                }
                // Cone signature: tip leaf above the trunk top and a
                // radius-2 leaf at top-3 (the cone's widest low layer).
                if w.get_block(x, top + 1, z) == Block::Leaves
                    && w.get_block(x + 2, top - 3, z) == Block::Leaves
                {
                    cones += 1;
                }
            }
        }
        eprintln!("spruce cones in 3x3 chunks around taiga ({tx}, {tz}): {cones}");
        assert!(cones >= 1, "taiga area must contain at least one spruce cone tree");
    }

    #[test]
    fn emerald_engages_in_highland_chunk() {
        // Positive engagement for the emerald mountain gate: h>=40
        // columns are rare (~0.7% for seed 1337, first near (-2084, 1500))
        // but must actually produce EmeraldOre. Scan a bounded grid
        // (step 17 over [-2500, 2500]^2), generate each distinct highland
        // chunk encountered until one yields emerald (bounded at 8
        // checked chunks; deterministically the first or second).
        let mut w = World::new(DEFAULT_SEED);
        let mut checked: HashSet<(i32, i32)> = HashSet::new();
        let mut found: Option<((i32, i32), usize, i32, i32)> = None;
        'scan: for x in (-2500..=2500).step_by(17) {
            for z in (-2500..=2500).step_by(17) {
                let h = w.height_at(x, z);
                if h < EMERALD_MOUNTAIN_MIN_HEIGHT {
                    continue;
                }
                let c = (x.div_euclid(16), z.div_euclid(16));
                if !checked.insert(c) {
                    continue;
                }
                w.ensure_chunk(c.0, c.1);
                let mut count = 0usize;
                for lx in 0..16 {
                    for lz in 0..16 {
                        for y in 0..CHUNK_Y as i32 {
                            if w.get_block(c.0 * 16 + lx, y, c.1 * 16 + lz) == Block::EmeraldOre {
                                count += 1;
                            }
                        }
                    }
                }
                eprintln!(
                    "highland chunk {c:?} (h>={EMERALD_MOUNTAIN_MIN_HEIGHT} col ({x}, {z}) h={h}): \
                     EmeraldOre={count}"
                );
                if count > 0 {
                    found = Some((c, count, x, z));
                    break 'scan;
                }
                if checked.len() >= 8 {
                    break 'scan;
                }
            }
        }
        let ((cx, cz), count, x, z) = found.expect(
            "emerald mountain gate must engage: EmeraldOre > 0 in a checked highland chunk",
        );
        assert!(count > 0, "emerald count in highland chunk ({cx}, {cz}) must be > 0");
        eprintln!(
            "emerald engaged: chunk ({cx}, {cz}) via highland column ({x}, {z}) \
             has {count} EmeraldOre block(s)"
        );
        // The 9-chunk spawn-fixture bound (EmeraldOre <= 25) is asserted
        // in ores_present_in_bands_never_at_surface_and_deterministic.
    }

    #[test]
    fn put_chunk_bytes_wrong_size_leaves_world_untouched() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        assert!(w.set_block(0, 0, 0, Block::Glass));
        assert_eq!(w.dirty_chunks(), vec![(0, 0)]);

        assert!(!w.put_chunk_bytes(0, 0, vec![0u8; 100]));
        assert_eq!(w.get_block(0, 0, 0), Block::Glass);
        assert_eq!(w.dirty_chunks(), vec![(0, 0)], "wrong size must not touch");

        assert!(!w.put_chunk_bytes(4, 4, vec![0u8; 100]));
        assert!(!w.loaded(4, 4));
    }

    #[test]
    fn caves_carve_air_pockets_below_surface() {
        // v0.24: the ImprovedNoise worm carve must remove a real volume
        // of stone below the surface (and never breach the top 5 cells
        // or the bedrock floor). Count over a 3x3-chunk fixture.
        let mut w = World::new(DEFAULT_SEED);
        let mut carved = 0usize;
        for cx in -1..=1 {
            for cz in -1..=1 {
                w.ensure_chunk(cx, cz);
            }
        }
        for x in -16..32 {
            for z in -16..32 {
                let h = w.height_at(x, z);
                for y in 6..h - 5 {
                    let b = w.get_block(x, y, z);
                    assert_ne!(b, Block::Bedrock, "caves must not reach bedrock");
                    if b == Block::Air {
                        carved += 1;
                    }
                }
                // Surface band untouched by the carve.
                assert_ne!(w.get_block(x, h, z), Block::Air, "surface intact");
            }
        }
        assert!(carved > 0, "expected carved cave pockets, got 0");
    }

    #[test]
    fn dust_levels_decay_from_source() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        assert!(w.set_block(2, 10, 5, Block::LeverOn));
        for x in 3..=7 {
            assert!(w.set_block(x, 10, 5, Block::RedstoneDust));
        }
        w.recompute_dust_around(5, 10, 5);
        assert_eq!(w.dust_level(3, 10, 5), 15);
        assert_eq!(w.dust_level(4, 10, 5), 14);
        assert_eq!(w.dust_level(7, 10, 5), 11);
        // Source off: the whole run dies.
        assert!(w.set_block(2, 10, 5, Block::Lever));
        w.recompute_dust_around(5, 10, 5);
        assert_eq!(w.dust_level(3, 10, 5), 0);
        assert_eq!(w.dust_level(7, 10, 5), 0);
    }

    #[test]
    fn put_chunk_bytes_migrates_old_64_high_image() {
        // Pre-v0.24 image: 64 layers; the same cell must land at the
        // same index, air above, and oversize/garbage stays rejected.
        let mut w = World::new(DEFAULT_SEED);
        let mut old = vec![0u8; OLD_CHUNK_VOLUME];
        // (x=1,y=2,z=3) in the (y*16+z)*16+x layout.
        old[(2 * 16 + 3) * 16 + 1] = Block::Stone.id() as u8;
        old[(0 * 16 + 0) * 16 + 0] = Block::Bedrock.id() as u8;
        assert!(w.put_chunk_bytes(0, 0, old));
        assert_eq!(w.get_block(1, 2, 3), Block::Stone);
        assert_eq!(w.get_block(0, 0, 0), Block::Bedrock);
        assert_eq!(w.get_block(1, 200, 3), Block::Air, "padded air above old top");
        assert_eq!(w.column_top(1, 3), 2);
        assert!(!w.put_chunk_bytes(1, 1, vec![0u8; OLD_CHUNK_VOLUME + 1]));
    }

    #[test]
    fn column_top_matches_surface_and_edits() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        let scan_top = |w: &World, x: i32, z: i32| {
            (0..CHUNK_Y as i32)
                .rev()
                .find(|&y| w.get_block(x, y, z) != Block::Air)
                .unwrap_or(-1)
        };
        assert_eq!(w.column_top(3, 4), scan_top(&w, 3, 4));
        assert!(w.set_block(3, 383, 4, Block::Glass));
        assert_eq!(w.column_top(3, 4), 383);
        assert_eq!(w.column_top(1000, 1000), -1, "unloaded chunk");
    }

    // ---- Comparator (v0.35.2) ----

    #[test]
    fn comparator_reads_chest_fullness_and_modes() {
        let mut w = air_world();
        // Comparator at (5,10,5) outputting south; chest behind it.
        assert!(w.set_block(5, 10, 5, Block::ComparatorSouth));
        assert!(w.set_block(5, 10, 4, Block::ChestSouth));
        assert_eq!(w.comparator_output(5, 10, 5), 0, "empty chest reads 0");
        let stack = || Some(ItemStack::new(crate::inventory::Item::Block(Block::Stone), 64));
        w.chest_mut(5, 10, 4).slots[0] = stack();
        assert_eq!(w.comparator_output(5, 10, 5), 1, "one full stack of 27 -> 1");
        for i in 1..13 {
            w.chest_mut(5, 10, 4).slots[i] = stack();
        }
        // 13/27 full: floor(1 + 13/27*14) = floor(7.74) = 7.
        assert_eq!(w.comparator_output(5, 10, 5), 7);
        for i in 13..27 {
            w.chest_mut(5, 10, 4).slots[i] = stack();
        }
        assert_eq!(w.comparator_output(5, 10, 5), 15, "full chest -> 15");
        // Compare mode with a stronger side input (lever east) shuts off.
        assert!(w.set_block(6, 10, 5, Block::LeverOn));
        for i in 13..27 {
            w.chest_mut(5, 10, 4).slots[i] = None;
        }
        assert_eq!(w.comparator_output(5, 10, 5), 0, "compare: side 15 > rear 7 -> 0");
        // Subtract mode: rear 7 - side 15 saturates to 0; with the
        // lever off the side reads 0 and subtract passes the rear 7.
        assert!(w.set_block(5, 10, 5, Block::ComparatorSouthSubtract));
        assert_eq!(w.comparator_output(5, 10, 5), 0, "subtract: 7 - 15 saturates");
        assert!(w.set_block(6, 10, 5, Block::Lever));
        assert_eq!(w.comparator_output(5, 10, 5), 7, "subtract: 7 - 0 = 7");
        // A lever directly behind reads as a plain 15 input.
        assert!(w.set_block(5, 10, 4, Block::LeverOn));
        assert!(w.set_block(5, 10, 5, Block::ComparatorSouth));
        assert_eq!(w.comparator_output(5, 10, 5), 15, "lever behind -> 15");
    }

    #[test]
    fn double_chest_and_trapped_comparator_signals() {
        let mut w = air_world();
        // Two south-facing chests side by side along x form a double.
        assert!(w.set_block(5, 10, 5, Block::ComparatorSouth));
        assert!(w.set_block(5, 10, 4, Block::ChestSouth));
        assert!(w.set_block(4, 10, 4, Block::ChestSouth));
        assert_eq!(w.chest_partner_pos(5, 10, 4), Some((4, 10, 4)));
        assert_eq!(w.chest_partner_pos(4, 10, 4), Some((5, 10, 4)));
        // One half full (27/54) -> floor(1 + 0.5*14) = 8.
        for i in 0..27 {
            w.chest_mut(5, 10, 4).slots[i] =
                Some(ItemStack::new(crate::inventory::Item::Block(Block::Stone), 64));
        }
        assert_eq!(w.comparator_output(5, 10, 5), 8);
        // Trapped chest: 0 closed, 1 while open (viewer count).
        assert!(w.set_block(7, 10, 4, Block::TrappedChestSouth));
        assert!(w.set_block(7, 10, 5, Block::ComparatorSouth));
        assert_eq!(w.comparator_output(7, 10, 5), 0);
        w.set_trap_open(7, 10, 4, true);
        assert_eq!(w.comparator_output(7, 10, 5), 1);
        assert_eq!(w.chest_partner_pos(7, 10, 4), None, "trapped never pairs");
    }

    #[test]
    fn barrel_reads_as_container_for_comparator() {
        let mut w = air_world();
        // Barrel behind a comparator: full 27 slots -> signal 15.
        assert!(w.set_block(5, 10, 5, Block::ComparatorSouth));
        assert!(w.set_block(5, 10, 4, Block::Barrel));
        assert_eq!(w.comparator_output(5, 10, 5), 0, "empty barrel");
        for i in 0..27 {
            w.chest_mut(5, 10, 4).slots[i] =
                Some(ItemStack::new(crate::inventory::Item::Block(Block::Stone), 64));
        }
        assert_eq!(w.comparator_output(5, 10, 5), 15, "full barrel -> 15");
    }

    #[test]
    fn comparator_seeds_front_dust_with_output() {
        let mut w = air_world();
        // Lever -> dust (15) -> comparator (compare) -> dust front.
        // Layout along z: lever (5,10,3), dust (5,10,4) on stone,
        // comparator at (5,10,5) facing south, dust at (5,10,6).
        assert!(w.set_block(5, 9, 3, Block::Stone));
        assert!(w.set_block(5, 9, 4, Block::Stone));
        assert!(w.set_block(5, 9, 5, Block::Stone));
        assert!(w.set_block(5, 9, 6, Block::Stone));
        assert!(w.set_block(5, 10, 3, Block::LeverOn));
        assert!(w.set_block(5, 10, 4, Block::RedstoneDust));
        assert!(w.set_block(5, 10, 5, Block::ComparatorSouth));
        assert!(w.set_block(5, 10, 6, Block::RedstoneDust));
        w.recompute_dust_around(5, 10, 5);
        assert_eq!(w.dust_level(5, 10, 4), 15, "back dust powered by lever");
        assert_eq!(w.dust_level(5, 10, 6), 15, "front dust seeded by comparator");
    }

    // ---- Sky-light propagation (v0.10 Task 3) ----

    /// All-Air chunk (0,0) inserted through the save/load entry point:
    /// light is derived, so it must be computed by `put_chunk_bytes`
    /// itself with no extra relight call.
    fn air_world() -> World {
        let mut w = World::new(DEFAULT_SEED);
        assert!(w.put_chunk_bytes(0, 0, vec![0u8; CHUNK_VOLUME]));
        w
    }

    /// Roofed single-layer room in chunk (0,0), built through the public
    /// edit path: stone floor at y=28 (x,z in 2..=13), air interior at
    /// y=29, stone ceiling at y=30 covering x in 3..=13 (the x=2 column
    /// stays an open sky shaft). Light enters only sideways from the
    /// shaft, so it must decay -1 per step into the room.
    fn build_roofed_room(w: &mut World) {
        for x in 2..=13 {
            for z in 2..=13 {
                assert!(w.set_block(x, 28, z, Block::Stone));
            }
        }
        for x in 3..=13 {
            for z in 2..=13 {
                assert!(w.set_block(x, 30, z, Block::Stone));
            }
        }
        w.apply_light_dirty();
    }

    #[test]
    fn flat_world_generates_superflat_layers() {
        let mut w = World::new(42);
        w.set_flat(true);
        w.ensure_chunk(0, 0);
        assert_eq!(w.height_at(3, 5), 3);
        assert_eq!(w.biome_at(3, 5), Biome::Plains);
        assert_eq!(w.get_block(3, 0, 5), Block::Bedrock);
        assert_eq!(w.get_block(3, 1, 5), Block::Dirt);
        assert_eq!(w.get_block(3, 2, 5), Block::Dirt);
        assert_eq!(w.get_block(3, 3, 5), Block::Grass);
        assert_eq!(w.get_block(3, 4, 5), Block::Air);
        // Every column identical (no ores/trees in superflat).
        assert_eq!(w.get_block(15, 3, 15), Block::Grass);
        assert_eq!(w.get_block(15, 10, 15), Block::Air);
    }

    #[test]
    #[test]
    fn glowstone_emits_block_light_that_decays_and_dies_with_the_source() {
        let mut w = air_world();
        assert!(w.set_block(8, 10, 8, Block::Glowstone));
        w.apply_light_dirty();
        assert_eq!(w.block_light_at(8, 10, 8), 15, "source cell");
        assert_eq!(w.block_light_at(9, 10, 8), 14, "one step");
        assert_eq!(w.block_light_at(11, 10, 8), 12, "three steps");
        assert_eq!(w.block_light_at(8, 13, 8), 12, "three up");
        // Fully enclosed air cell stays dark (opaque cells never spread).
        for (x, y, z) in [
            (10, 10, 8),
            (12, 10, 8),
            (11, 10, 7),
            (11, 10, 9),
            (11, 9, 8),
            (11, 11, 8),
        ] {
            assert!(w.set_block(x, y, z, Block::Stone));
        }
        w.apply_light_dirty();
        assert_eq!(w.block_light_at(11, 10, 8), 0, "enclosed cell gets nothing");
        // Removing the source kills the light (from-scratch recompute).
        assert!(w.set_block(8, 10, 8, Block::Air));
        w.apply_light_dirty();
        assert_eq!(w.block_light_at(9, 10, 8), 0, "source removed");
    }

    #[test]
    fn sky_light_open_column_is_15_from_top_to_surface() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        // First column whose cells above the surface block are all Air
        // (no tree canopy in the way).
        let mut col: Option<(i32, i32, i32)> = None;
        'scan: for x in 0..16 {
            for z in 0..16 {
                let h = w.height_at(x, z);
                if w.get_block(x, h + 1, z) == Block::Air
                    && w.get_block(x, CHUNK_Y as i32 - 1, z) == Block::Air
                {
                    col = Some((x, z, h));
                    break 'scan;
                }
            }
        }
        let (x, z, h) = col.expect("chunk (0,0) must contain a tree-free column");
        assert_eq!(w.light_at(x, CHUNK_Y as i32 - 1, z), 15, "top cell");
        assert_eq!(w.light_at(x, h + 1, z), 15, "first air cell above surface");
        // The surface (first opaque) cell itself stores the full entry
        // value: it is the terminal of the seeded sky column.
        assert_eq!(w.light_at(x, h, z), 15, "surface cell");
    }

    #[test]
    fn sky_light_decays_under_opaque_ceiling() {
        let mut w = air_world();
        build_roofed_room(&mut w);
        // Open shaft column: full sky light down to the floor.
        assert_eq!(w.light_at(2, 29, 8), 15, "shaft cell");
        // One step sideways under the ceiling: 15-1.
        let edge = w.light_at(3, 29, 8);
        assert_eq!(edge, 14, "first cell under the ceiling");
        assert!(edge <= 14);
        // Centre of the room: six steps from the shaft -> 15-6.
        let centre = w.light_at(8, 29, 8);
        assert_eq!(centre, 9, "room centre");
        assert!(centre < edge, "centre {centre} must be darker than edge {edge}");
    }

    #[test]
    fn sky_light_opaque_block_does_not_propagate_behind_it() {
        let mut w = air_world();
        build_roofed_room(&mut w);
        // Single opaque pillar in the room's middle row, between the
        // shaft (entry edge at x=3) and the cell behind it (x=7).
        assert!(w.set_block(6, 29, 8, Block::Stone));
        w.apply_light_dirty();
        let source = w.light_at(3, 29, 8);
        let pillar = w.light_at(6, 29, 8);
        let behind = w.light_at(7, 29, 8);
        // Exact values, computed from the geometry (the shaft is the
        // whole seeded line x=2, z=2..=13 at y=29, value 15):
        // - source (3,29,8): 1 step from the shaft -> 14.
        // - pillar (6,29,8): best entry from (5,29,8) at 12 (3 steps
        //   from (2,29,8)) -> stores 12, spreads nothing.
        // - behind (7,29,8): shortest path around the pillar from
        //   the shaft line is Manhattan |7-2| + |8-7| = 6 steps
        //   (via row z=7) -> 15-6 = 9.
        // A spread-through-opaque implementation would hand the cell
        // behind at least pillar-1 = 11, so the exact 9 pins the
        // no-spread rule (bare inequalities would not).
        assert_eq!(source, 14, "first cell inside the room");
        assert_eq!(pillar, 12, "opaque cell stores its entry light");
        assert_eq!(
            behind, 9,
            "cell behind the opaque block must get only the around-path value"
        );
    }

    #[test]
    fn sky_light_crosses_chunk_border_and_opaque_wall_blocks_it() {
        // Two all-Air chunks; a roofed room spans the x=15|16 border
        // (chunk (0,0) local x=15 touches chunk (1,0) local x=0).
        // Floor y=28 and ceiling y=30 cover x=0..=22, z=2..=13, except
        // the ceiling cell at x=16 — an open sky shaft in chunk (1,0).
        // The room interior is the single air layer y=29.
        let mut w = World::new(DEFAULT_SEED);
        assert!(w.put_chunk_bytes(0, 0, vec![0u8; CHUNK_VOLUME]));
        assert!(w.put_chunk_bytes(1, 0, vec![0u8; CHUNK_VOLUME]));
        for x in 0..=22 {
            for z in 2..=13 {
                assert!(w.set_block(x, 28, z, Block::Stone));
                if x != 16 {
                    assert!(w.set_block(x, 30, z, Block::Stone));
                }
            }
        }
        w.apply_light_dirty();

        // Exact values from the shaft (16,29,8)=15, decaying -1/step:
        // border cell (15,29,8) in chunk (0,0) is 1 step west -> 14;
        // deep cell (11,29,8) is 5 steps west -> 10. (The around-the-
        // slab-edge path via the seeded z=1/z=14 columns reaches both
        // at 15-6=9 via z=14, so the shaft values dominate and these
        // asserts pin real cross-border inflow, not a local seed.)
        assert_eq!(w.light_at(16, 29, 8), 15, "shaft cell in chunk (1,0)");
        assert_eq!(w.light_at(15, 29, 8), 14, "border cell in chunk (0,0)");
        assert_eq!(w.light_at(11, 29, 8), 10, "deep room cell in chunk (0,0)");

        // Plug the shaft with an opaque wall at the interior level on
        // the chunk-(1,0) side of the border. The wall cells store
        // their entry light (15 from the seeded shaft column above)
        // but must not pass any of it west: both cells fall back to
        // the around-the-edge path only (seeded (x,29,14)=15, 6 steps
        // to z=8 -> 9). Through-opaque spread would keep 14/10.
        for z in 2..=13 {
            assert!(w.set_block(16, 29, z, Block::Stone));
        }
        w.apply_light_dirty();
        assert_eq!(w.light_at(16, 29, 8), 15, "wall cell stores entry light");
        assert_eq!(w.light_at(15, 29, 8), 9, "border cell: shaft path walled off");
        assert_eq!(w.light_at(11, 29, 8), 9, "deep cell: shaft path walled off");
    }

    #[test]
    fn sky_light_edit_removing_ceiling_relights_and_replacing_restores() {
        let mut w = air_world();
        build_roofed_room(&mut w);
        let shaded = w.light_at(8, 29, 8);
        assert!(shaded < 15, "under-ceiling centre starts shaded, got {shaded}");

        // Open a hole in the ceiling directly above the centre.
        assert!(w.set_block(8, 30, 8, Block::Air));
        w.apply_light_dirty();
        assert_eq!(
            w.light_at(8, 29, 8),
            15,
            "centre must rise to open-sky value once the ceiling opens"
        );

        // Seal it again: the full recompute must erase the stale 15.
        assert!(w.set_block(8, 30, 8, Block::Stone));
        w.apply_light_dirty();
        assert_eq!(
            w.light_at(8, 29, 8),
            shaded,
            "centre must fall back to the shaded value, no stale light"
        );
    }

    #[test]
    fn sky_light_unloaded_chunk_and_block_light_rules() {
        let w = World::new(DEFAULT_SEED);
        // Documented rule: unloaded chunk -> 15 at/above CHUNK_Y, else 0.
        assert_eq!(w.light_at(1000, CHUNK_Y as i32, 1000), 15);
        assert_eq!(w.light_at(1000, 200, 1000), 0, "inside build height, unloaded chunk");
        assert_eq!(w.light_at(1000, CHUNK_Y as i32 - 1, 1000), 0);
        assert_eq!(w.light_at(1000, 10, 1000), 0);
        assert_eq!(w.light_at(1000, -1, 1000), 0);
        // Reserved block light is 0 everywhere (loaded or not).
        assert_eq!(w.block_light_at(1000, 200, 1000), 0);
        assert_eq!(w.block_light_at(1000, 10, 1000), 0);

        let w2 = air_world();
        assert_eq!(w2.block_light_at(8, 32, 8), 0, "loaded chunk block light reserved 0");
        assert_eq!(w2.light_at(8, CHUNK_Y as i32, 8), 15, "above world height");
        assert_eq!(w2.light_at(8, -1, 8), 0, "below world");
    }

    #[test]
    fn sky_light_derived_on_load_and_solid_chunk_does_not_spread() {
        // Solid stone chunk via the load path: top cell is the seeded
        // terminal (15); everything below stores 0 because opaque cells
        // never spread light to their neighbours.
        let mut w = World::new(DEFAULT_SEED);
        assert!(w.put_chunk_bytes(0, 0, vec![Block::Stone.id() as u8; CHUNK_VOLUME]));
        assert_eq!(w.light_at(8, CHUNK_Y as i32 - 1, 8), 15, "top terminal cell");
        assert_eq!(w.light_at(8, 32, 8), 0, "deep opaque cell receives nothing");
    }

    #[test]
    fn light_dirty_marks_edited_chunk_plus_loaded_adjacent_and_drains() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        w.ensure_chunk(1, 0);
        w.apply_light_dirty(); // clear any generation marks
        assert!(w.take_light_dirty().is_empty());

        // Edit on the shared border column x=15 of chunk (0,0): marks
        // the edited chunk and its loaded adjacent (1,0) only.
        assert!(w.set_block(15, 10, 8, Block::Stone));
        assert_eq!(w.take_light_dirty(), vec![(0, 0), (1, 0)]);
        assert!(w.take_light_dirty().is_empty(), "second take drains nothing");
    }

    #[test]
    fn apply_light_dirty_affected_reports_chunks_whose_light_changed_across_border() {
        // Same two-chunk roofed room spanning the x=15|16 border as
        // `sky_light_crosses_chunk_border_and_opaque_wall_blocks_it`:
        // shaft at (16,29,8) in chunk (1,0) lights both chunks.
        let mut w = World::new(DEFAULT_SEED);
        assert!(w.put_chunk_bytes(0, 0, vec![0u8; CHUNK_VOLUME]));
        assert!(w.put_chunk_bytes(1, 0, vec![0u8; CHUNK_VOLUME]));
        for x in 0..=22 {
            for z in 2..=13 {
                assert!(w.set_block(x, 28, z, Block::Stone));
                if x != 16 {
                    assert!(w.set_block(x, 30, z, Block::Stone));
                }
            }
        }
        w.apply_light_dirty();
        assert!(
            w.apply_light_dirty_affected().is_empty(),
            "nothing dirty -> no affected chunks"
        );

        // Plug the shaft: chunk (1,0) loses its seeded column light and
        // chunk (0,0) falls back from 14/10 to the around-the-edge 9 —
        // both chunks' stored sky light changes, across the border.
        for z in 2..=13 {
            assert!(w.set_block(16, 29, z, Block::Stone));
        }
        let affected = w.apply_light_dirty_affected();
        assert_eq!(
            affected,
            vec![(0, 0), (1, 0)],
            "both chunks changed light (sorted ascending)"
        );
        assert_eq!(w.light_at(15, 29, 8), 9, "border cell really relit");
        assert!(
            w.apply_light_dirty_affected().is_empty(),
            "drain is consumed: a second call reports nothing"
        );
    }

    #[test]
    fn apply_light_dirty_affected_empty_when_edit_changes_no_light() {
        let mut w = air_world();
        w.apply_light_dirty();
        // Glass is non-opaque and propagates sky light exactly like the
        // air it replaces: the recompute rewrites identical values, so
        // no chunk counts as affected even though the edit marked the
        // chunk dirty.
        assert!(w.set_block(8, 10, 8, Block::Glass));
        assert_eq!(w.light_at(8, 10, 8), 15, "pre-drain stored value sanity");
        let affected = w.apply_light_dirty_affected();
        assert!(affected.is_empty(), "identical light -> empty, got {affected:?}");
        assert_eq!(w.light_at(8, 10, 8), 15);
    }

    #[test]
    fn budgeted_light_drain_converges_to_full_drain() {
        // Same edits on two identical worlds: one drains the relight
        // in a single pass, the other drains one dirty chunk per
        // budgeted call. The fixed points must agree everywhere.
        fn build() -> World {
            let mut w = World::new(DEFAULT_SEED);
            assert!(w.put_chunk_bytes(0, 0, vec![0u8; CHUNK_VOLUME]));
            assert!(w.put_chunk_bytes(1, 0, vec![0u8; CHUNK_VOLUME]));
            for x in 0..=22 {
                for z in 2..=13 {
                    assert!(w.set_block(x, 28, z, Block::Stone));
                    if x != 16 {
                        assert!(w.set_block(x, 30, z, Block::Stone));
                    }
                }
            }
            w.apply_light_dirty();
            for z in 2..=13 {
                assert!(w.set_block(16, 29, z, Block::Stone));
            }
            w
        }
        let mut full = build();
        let _ = full.apply_light_dirty_affected();
        assert!(full.light_dirty.is_empty());
        let mut budgeted = build();
        let mut calls = 0;
        while !budgeted.light_dirty.is_empty() {
            let _ = budgeted.apply_light_dirty_affected_budgeted(1);
            calls += 1;
            assert!(calls < 50, "budgeted drain must converge");
        }
        assert!(calls > 1, "budget of 1 dirty chunk must spread over frames, took {calls}");
        for x in 0..=22 {
            for y in [27, 29, 31] {
                for z in 2..=13 {
                    assert_eq!(
                        budgeted.light_at(x, y, z),
                        full.light_at(x, y, z),
                        "light mismatch at ({x},{y},{z})"
                    );
                }
            }
        }
    }
}
