//! Density-function evaluator for the 1.21.11 overworld graph
//! (beta.3): walks the transcribed `final_density` tree
//! (`density_data.rs`, generated from the mc-jar data files) over
//! `NormalNoise` climate fields plus an `old_blended_noise` base
//! field. Surface height = highest y with `final_density > 0`,
//! sampled directly (no 4×8 cell interpolation yet). Since
//! beta.5 the cave densities are real nodes and chunk generation
//! carves where `CAVE_RANGE` goes non-positive (see `world.rs`).
//!
//! Documented approximations vs the jar (see
//! `docs/worldgen-1.21.11-params.md`): blend zones are identities
//! (`blend_alpha`=1, `blend_offset`=0, `blend_density`=identity).
//! `interpolated` nodes are trilinearly interpolated over the
//! jar's 4×8 cells (beta.5 fix for the Farlands-style spikes that
//! direct sampling produced); `squeeze`, ShiftA/ShiftB and
//! `BlendedNoise.compute` are CFR-exact (`euk`/`fkb`).

use crate::noise::{NormalNoise, PerlinNoise};
use crate::rng::Xoroshiro128PlusPlus;
use std::collections::HashMap;
use std::sync::Mutex;

/// One spline control point: location on the coordinate axis, a
/// value density (constant or full subtree), and the derivative.
pub struct SplinePoint {
    pub location: f64,
    pub value: &'static DensityNode,
    pub derivative: f64,
}

/// Density tree node (generated shapes in `density_data.rs`).
pub enum DensityNode {
    Const(f64),
    Add(&'static DensityNode, &'static DensityNode),
    Mul(&'static DensityNode, &'static DensityNode),
    Min(&'static DensityNode, &'static DensityNode),
    Max(&'static DensityNode, &'static DensityNode),
    Abs(&'static DensityNode),
    Neg(&'static DensityNode),
    Square(&'static DensityNode),
    Cube(&'static DensityNode),
    Clamp(&'static DensityNode, &'static DensityNode, &'static DensityNode),
    Squeeze(&'static DensityNode),
    QuarterNegative(&'static DensityNode),
    HalfNegative(&'static DensityNode),
    Lerp(&'static DensityNode, &'static DensityNode, &'static DensityNode),
    Gradient {
        from_y: f64,
        from_value: f64,
        to_y: f64,
        to_value: f64,
    },
    RangeChoice {
        input: &'static DensityNode,
        min: f64,
        max: f64,
        when_in: &'static DensityNode,
        when_out: &'static DensityNode,
    },
    Spline {
        coordinate: &'static DensityNode,
        points: &'static [SplinePoint],
    },
    Noise {
        field: &'static str,
        xz_scale: f64,
        y_scale: f64,
    },
    ShiftedNoise {
        field: &'static str,
        xz_scale: f64,
        y_scale: f64,
        shift_x: &'static DensityNode,
        shift_y: &'static DensityNode,
        shift_z: &'static DensityNode,
    },
    ShiftA(&'static str),
    ShiftB(&'static str),
    /// `weird_scaled_sampler` (beta.5, CFR-exact `euk$aa`): rarity
    /// mapper (1 or 2) over the input value scales the sample.
    WeirdScaled {
        input: &'static DensityNode,
        field: &'static str,
        mapper_type: u8,
    },
    Blended {
        xz_scale: f64,
        y_scale: f64,
        xz_factor: f64,
        y_factor: f64,
        smear: f64,
    },
    BlendDensity(&'static DensityNode),
    BlendAlpha,
    BlendOffset,
    Interpolated(&'static DensityNode),
    Ref(&'static str),
    /// `find_top_surface` (beta.6.1, jar `euk$j`): scan `upper`
    /// (floored to a cell multiple) down to `lower` by `cell_height`
    /// for the first y where `density > 0`; returns that y, else `lower`.
    FindTopSurface {
        density: &'static DensityNode,
        upper: &'static DensityNode,
        lower: i32,
        cell_height: i32,
    },
}

/// `fkb` `BlendedNoise` (`old_blended_noise`), CFR-exact: three
/// legacy `PerlinNoise` fields (min/max: `rangeClosed(-15, 0)` →
/// firstOctave −15, 16 unit amplitudes; main: `rangeClosed(-7, 0)`)
/// drawn sequentially from the stream, blended by the main field's
/// normalized output (`t = (main/10 + 1)/2`), result scaled by 1/128.
pub struct BlendedNoise {
    min_limit: PerlinNoise,
    max_limit: PerlinNoise,
    main: PerlinNoise,
}

impl BlendedNoise {
    fn new<R: crate::noise::NoiseRandom>(rng: &mut R) -> Self {
        let min_limit = PerlinNoise::new_legacy(rng, -15, vec![1.0; 16]);
        let max_limit = PerlinNoise::new_legacy(rng, -15, vec![1.0; 16]);
        let main = PerlinNoise::new_legacy(rng, -7, vec![1.0; 8]);
        Self {
            min_limit,
            max_limit,
            main,
        }
    }

    /// `fkb.a(euj.b)` at block coords with the node's parameters.
    pub fn compute(
        &self,
        x: f64,
        y: f64,
        z: f64,
        xz_scale: f64,
        y_scale: f64,
        xz_factor: f64,
        y_factor: f64,
        smear: f64,
    ) -> f64 {
        use crate::noise::wrap;
        let j = 684.412 * xz_scale;
        let k = 684.412 * y_scale;
        let x1 = x * j;
        let y1 = y * k;
        let z1 = z * j;
        let xx = x1 / xz_factor;
        let yy = y1 / y_factor;
        let zz = z1 / xz_factor;
        let smear_base = k * smear;
        let smear_div = smear_base / y_factor;

        // Main field: 8 octaves, reversed index, freq halving.
        let mut main_sum = 0.0;
        let mut f = 1.0;
        for idx in 0..8 {
            if let Some(oct) = self.main.octave_from_top(idx) {
                main_sum += oct.noise_scaled(
                    wrap(xx * f),
                    wrap(yy * f),
                    wrap(zz * f),
                    smear_div * f,
                    yy * f,
                ) / f;
            }
            f /= 2.0;
        }
        let t = (main_sum / 10.0 + 1.0) / 2.0;
        let skip_min = t >= 1.0;
        let skip_max = t <= 0.0;

        let mut min_sum = 0.0;
        let mut max_sum = 0.0;
        let mut f = 1.0;
        for idx in 0..16 {
            let wx = wrap(x1 * f);
            let wy = wrap(y1 * f);
            let wz = wrap(z1 * f);
            let s = smear_base * f;
            if !skip_min {
                if let Some(oct) = self.min_limit.octave_from_top(idx) {
                    min_sum += oct.noise_scaled(wx, wy, wz, s, y1 * f) / f;
                }
            }
            if !skip_max {
                if let Some(oct) = self.max_limit.octave_from_top(idx) {
                    max_sum += oct.noise_scaled(wx, wy, wz, s, y1 * f) / f;
                }
            }
            f /= 2.0;
        }
        // bgj.b(t, a, b) = Mth.lerp.
        (min_sum / 512.0 + (max_sum / 512.0 - min_sum / 512.0) * t) / 128.0
    }
}

/// All noise fields the density graph samples, built in order from
/// one Xoroshiro128++ stream (temperature, humidity, continents,
/// erosion, ridge, offset, blended) — the same order the climate
/// sampler consumes, so shared fields agree between the two.
pub struct DensityFields {
    temperature: NormalNoise,
    humidity: NormalNoise,
    continentalness: NormalNoise,
    erosion: NormalNoise,
    ridge: NormalNoise,
    offset: NormalNoise,
    jagged: NormalNoise,
    cave_cheese: NormalNoise,
    cave_layer: NormalNoise,
    cave_entrance: NormalNoise,
    noodle: NormalNoise,
    noodle_ridge_a: NormalNoise,
    noodle_ridge_b: NormalNoise,
    noodle_thickness: NormalNoise,
    pillar: NormalNoise,
    pillar_rareness: NormalNoise,
    pillar_thickness: NormalNoise,
    spaghetti_2d: NormalNoise,
    spaghetti_2d_elevation: NormalNoise,
    spaghetti_2d_modulator: NormalNoise,
    spaghetti_2d_thickness: NormalNoise,
    spaghetti_3d_1: NormalNoise,
    spaghetti_3d_2: NormalNoise,
    spaghetti_3d_rarity: NormalNoise,
    spaghetti_3d_thickness: NormalNoise,
    spaghetti_roughness: NormalNoise,
    spaghetti_roughness_modulator: NormalNoise,
    blended: BlendedNoise,
    aquifer_barrier: NormalNoise,
    aquifer_floodedness: NormalNoise,
    aquifer_lava: NormalNoise,
    aquifer_spread: NormalNoise,
    // Surface-system fields (beta.6.2; mc-jar noise params).
    surface: NormalNoise,
    surface_secondary: NormalNoise,
    surface_swamp: NormalNoise,
    packed_ice_n: NormalNoise,
    ice_n: NormalNoise,
    powder_snow_n: NormalNoise,
    calcite_n: NormalNoise,
    gravel_n: NormalNoise,
    clay_bands_offset_n: NormalNoise,
    ore_veininess_n: NormalNoise,
    ore_vein_a_n: NormalNoise,
    ore_vein_b_n: NormalNoise,
    ore_gap_n: NormalNoise,
    /// Root positional factory (jar `eve.a`): forks by name/position
    /// for preliminary-noise, vertical gradients and clay bands.
    root_factory: crate::rng::PositionalFactory,
    /// Badlands clay-band table (`evi.a(bgr)`), 192 entries.
    clay_table: [crate::block::Block; 192],
    /// Corner-value memo for `interpolated` nodes, keyed by
    /// (subtree address, corner x/y/z). Cleared when it grows
    /// past a bound so long sessions do not accumulate corners.
    interp_cache: Mutex<HashMap<(usize, i32, i32, i32), f64>>,
    /// Preliminary-surface memo per column (beta.6.1).
    prelim_cache: Mutex<HashMap<(i32, i32), i32>>,
    /// Named positional factories for vertical-gradient conditions,
    /// computed once per name (the MD5 name fork is per-condition in
    /// the jar, not per cell; beta.6.2 perf fix).
    vg_factories: Mutex<HashMap<String, crate::rng::PositionalFactory>>,
}

/// Badlands clay-band table (jar `evi.a(bgr)`, beta.6.2): terracotta
/// base with orange sprinkles, yellow/brown/red bands and rare white
/// bands edged with light gray.
fn clay_bands_table(rng: &mut Xoroshiro128PlusPlus) -> [crate::block::Block; 192] {
    use crate::block::Block;
    let mut t = [Block::Terracotta; 192];
    let mut i = 0usize;
    while i < 192 {
        i += rng.next_int_bound(5) as usize + 1;
        if i < 192 {
            t[i] = Block::OrangeTerracotta;
        }
        i += 1;
    }
    let mut band = |count_param: i32, block: Block, t: &mut [Block; 192]| {
        let n = 6 + rng.next_int_bound(15 - 6 + 1);
        for _ in 0..n {
            let len = (count_param + rng.next_int_bound(3)) as usize;
            let start = rng.next_int_bound(192) as usize;
            for k in 0..len {
                if start + k < 192 {
                    t[start + k] = block;
                }
            }
        }
    };
    band(1, Block::YellowTerracotta, &mut t);
    band(2, Block::BrownTerracotta, &mut t);
    band(1, Block::RedTerracotta, &mut t);
    let whites = 9 + rng.next_int_bound(15 - 9 + 1);
    let mut p = 0usize;
    for _ in 0..whites {
        if p >= 192 {
            break;
        }
        t[p] = Block::WhiteTerracotta;
        if p > 1 && rng.next_boolean() {
            t[p - 1] = Block::LightGrayTerracotta;
        }
        if p + 1 < 192 && rng.next_boolean() {
            t[p + 1] = Block::LightGrayTerracotta;
        }
        p += rng.next_int_bound(16) as usize + 4;
    }
    t
}

impl DensityFields {
    pub fn from_legacy_seed(seed: i64) -> Self {
        let seed128 = crate::rng::Seed128bit::from_legacy_seed(seed);
        // Beta.6.12 seed fidelity: every noise is forked by registry
        // name from the root positional factory (jar `eve.a` ->
        // `euz.a`: `evd.a(key.location)`), NOT drawn sequentially.
        let root_factory = Xoroshiro128PlusPlus::new(seed128).positional_factory();
        let mut make = |name: &str, oct: i32, amps: Vec<f64>| {
            let mut f = root_factory.fork_named(name);
            NormalNoise::new(&mut f, oct, amps)
        };
        let temperature = make("minecraft:temperature", -10, vec![1.5, 0.0, 1.0, 0.0, 0.0, 0.0]);
        let humidity = make("minecraft:humidity", -8, vec![1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        let continentalness = make("minecraft:continentalness",
            -9,
            vec![1.0, 1.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0],
        );
        let erosion = make("minecraft:erosion", -9, vec![1.0, 1.0, 0.0, 1.0, 1.0]);
        let ridge = make("minecraft:ridge", -7, vec![1.0, 2.0, 1.0, 0.0, 0.0, 0.0]);
        let offset = make("minecraft:offset", -3, vec![1.0, 1.0, 1.0, 0.0]);
        // 1.21.11 mc-jar noise params for the remaining graph fields.
        let jagged = make("minecraft:jagged", -16, vec![1.0; 16]);
        let cave_cheese = make("minecraft:cave_cheese",
            -8,
            vec![0.5, 1.0, 2.0, 1.0, 2.0, 1.0, 0.0, 2.0, 0.0],
        );
        let cave_layer = make("minecraft:cave_layer", -8, vec![1.0]);
        // Beta.5 cave noise fields (mc-jar noise/*.json params).
        let cave_entrance = make("minecraft:cave_entrance", -7, vec![0.4, 0.5, 1.0]);
        let noodle = make("minecraft:noodle", -8, vec![1.0]);
        let noodle_ridge_a = make("minecraft:noodle_ridge_a", -7, vec![1.0]);
        let noodle_ridge_b = make("minecraft:noodle_ridge_b", -7, vec![1.0]);
        let noodle_thickness = make("minecraft:noodle_thickness", -8, vec![1.0]);
        let pillar = make("minecraft:pillar", -7, vec![1.0, 1.0]);
        let pillar_rareness = make("minecraft:pillar_rareness", -8, vec![1.0]);
        let pillar_thickness = make("minecraft:pillar_thickness", -8, vec![1.0]);
        let spaghetti_2d = make("minecraft:spaghetti_2d", -7, vec![1.0]);
        let spaghetti_2d_elevation = make("minecraft:spaghetti_2d_elevation", -8, vec![1.0]);
        let spaghetti_2d_modulator = make("minecraft:spaghetti_2d_modulator", -11, vec![1.0]);
        let spaghetti_2d_thickness = make("minecraft:spaghetti_2d_thickness", -11, vec![1.0]);
        let spaghetti_3d_1 = make("minecraft:spaghetti_3d_1", -7, vec![1.0]);
        let spaghetti_3d_2 = make("minecraft:spaghetti_3d_2", -7, vec![1.0]);
        let spaghetti_3d_rarity = make("minecraft:spaghetti_3d_rarity", -11, vec![1.0]);
        let spaghetti_3d_thickness = make("minecraft:spaghetti_3d_thickness", -8, vec![1.0]);
        let spaghetti_roughness = make("minecraft:spaghetti_roughness", -5, vec![1.0]);
        let spaghetti_roughness_modulator = make("minecraft:spaghetti_roughness_modulator", -8, vec![1.0]);
        let blended = {
            let mut f = root_factory.fork_named("minecraft:terrain");
            BlendedNoise::new(&mut f)
        };
        // beta.6.1 aquifer fields (mc-jar noise params; appended after
        // blended — stream position vs jar binding order unverified,
        // see aquifer.rs notes).
        let aquifer_barrier = make("minecraft:aquifer_barrier", -3, vec![1.0]);
        let aquifer_floodedness = make("minecraft:aquifer_fluid_level_floodedness", -7, vec![1.0]);
        let aquifer_lava = make("minecraft:aquifer_lava", -1, vec![1.0]);
        let aquifer_spread = make("minecraft:aquifer_fluid_level_spread", -5, vec![1.0]);
        let surface = make("minecraft:surface", -6, vec![1.0, 1.0, 1.0]);
        let surface_secondary = make("minecraft:surface_secondary", -6, vec![1.0, 1.0, 0.0, 1.0]);
        let surface_swamp = make("minecraft:surface_swamp", -2, vec![1.0]);
        let packed_ice_n = make("minecraft:packed_ice", -7, vec![1.0, 1.0, 1.0, 1.0]);
        let ice_n = make("minecraft:ice", -4, vec![1.0, 1.0, 1.0, 1.0]);
        let powder_snow_n = make("minecraft:powder_snow", -6, vec![1.0, 1.0, 1.0, 1.0]);
        let calcite_n = make("minecraft:calcite", -9, vec![1.0, 1.0, 1.0, 1.0]);
        let gravel_n = make("minecraft:gravel", -8, vec![1.0, 1.0, 1.0, 1.0]);
        let clay_bands_offset_n = make("minecraft:clay_bands_offset", -8, vec![1.0]);
        let ore_veininess_n = make("minecraft:ore_veininess", -8, vec![1.0]);
        let ore_vein_a_n = make("minecraft:ore_vein_a", -7, vec![1.0]);
        let ore_vein_b_n = make("minecraft:ore_vein_b", -7, vec![1.0]);
        let ore_gap_n = make("minecraft:ore_gap", -5, vec![1.0]);
        let clay_table = {
            let mut crng = root_factory.fork_named("minecraft:clay_bands");
            clay_bands_table(&mut crng)
        };
        Self {
            temperature,
            humidity,
            continentalness,
            erosion,
            ridge,
            offset,
            jagged,
            cave_cheese,
            cave_layer,
            cave_entrance,
            noodle,
            noodle_ridge_a,
            noodle_ridge_b,
            noodle_thickness,
            pillar,
            pillar_rareness,
            pillar_thickness,
            spaghetti_2d,
            spaghetti_2d_elevation,
            spaghetti_2d_modulator,
            spaghetti_2d_thickness,
            spaghetti_3d_1,
            spaghetti_3d_2,
            spaghetti_3d_rarity,
            spaghetti_3d_thickness,
            spaghetti_roughness,
            spaghetti_roughness_modulator,
            blended,
            aquifer_barrier,
            aquifer_floodedness,
            aquifer_lava,
            aquifer_spread,
            surface,
            surface_secondary,
            surface_swamp,
            packed_ice_n,
            ice_n,
            powder_snow_n,
            calcite_n,
            gravel_n,
            clay_bands_offset_n,
            ore_veininess_n,
            ore_vein_a_n,
            ore_vein_b_n,
            ore_gap_n,
            root_factory,
            clay_table,
            interp_cache: Mutex::new(HashMap::new()),
            prelim_cache: Mutex::new(HashMap::new()),
            vg_factories: Mutex::new(HashMap::new()),
        }
    }

    fn noise_field(&self, name: &str) -> &NormalNoise {
        // Density JSONs reference fields by resource id
        // ("minecraft:surface"); the registry below is keyed by the bare
        // path. Without the strip, namespaced nodes fell through to the
        // `offset` fallback (debug_assert in debug builds).
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        match name {
            "temperature" => &self.temperature,
            "humidity" | "vegetation" => &self.humidity,
            "continentalness" => &self.continentalness,
            "erosion" => &self.erosion,
            "ridge" => &self.ridge,
            "offset" => &self.offset,
            "jagged" => &self.jagged,
            "cave_cheese" => &self.cave_cheese,
            "cave_layer" => &self.cave_layer,
            "cave_entrance" => &self.cave_entrance,
            "noodle" => &self.noodle,
            "noodle_ridge_a" => &self.noodle_ridge_a,
            "noodle_ridge_b" => &self.noodle_ridge_b,
            "noodle_thickness" => &self.noodle_thickness,
            "pillar" => &self.pillar,
            "pillar_rareness" => &self.pillar_rareness,
            "pillar_thickness" => &self.pillar_thickness,
            "spaghetti_2d" => &self.spaghetti_2d,
            "spaghetti_2d_elevation" => &self.spaghetti_2d_elevation,
            "spaghetti_2d_modulator" => &self.spaghetti_2d_modulator,
            "spaghetti_2d_thickness" => &self.spaghetti_2d_thickness,
            "spaghetti_3d_1" => &self.spaghetti_3d_1,
            "spaghetti_3d_2" => &self.spaghetti_3d_2,
            "spaghetti_3d_rarity" => &self.spaghetti_3d_rarity,
            "spaghetti_3d_thickness" => &self.spaghetti_3d_thickness,
            "spaghetti_roughness" => &self.spaghetti_roughness,
            "spaghetti_roughness_modulator" => &self.spaghetti_roughness_modulator,
            "aquifer_barrier" => &self.aquifer_barrier,
            "aquifer_fluid_level_floodedness" => &self.aquifer_floodedness,
            "aquifer_lava" => &self.aquifer_lava,
            "aquifer_fluid_level_spread" => &self.aquifer_spread,
            "surface" => &self.surface,
            "surface_secondary" => &self.surface_secondary,
            "surface_swamp" => &self.surface_swamp,
            "packed_ice" => &self.packed_ice_n,
            "ice" => &self.ice_n,
            "powder_snow" => &self.powder_snow_n,
            "calcite" => &self.calcite_n,
            "gravel" => &self.gravel_n,
            "clay_bands_offset" => &self.clay_bands_offset_n,
            "ore_veininess" => &self.ore_veininess_n,
            "ore_vein_a" => &self.ore_vein_a_n,
            "ore_vein_b" => &self.ore_vein_b_n,
            "ore_gap" => &self.ore_gap_n,
            other => {
                debug_assert!(false, "density graph references unknown noise field {other:?}");
                &self.offset
            }
        }
    }

    /// Evaluates a density tree at block coords (y is Java height:
    /// our index y − 64).
    pub fn eval(&self, node: &DensityNode, x: f64, y: f64, z: f64) -> f64 {
        match node {
            DensityNode::Const(v) => *v,
            DensityNode::Add(a, b) => self.eval(a, x, y, z) + self.eval(b, x, y, z),
            DensityNode::Mul(a, b) => self.eval(a, x, y, z) * self.eval(b, x, y, z),
            DensityNode::Min(a, b) => self.eval(a, x, y, z).min(self.eval(b, x, y, z)),
            DensityNode::Max(a, b) => self.eval(a, x, y, z).max(self.eval(b, x, y, z)),
            DensityNode::Abs(a) => self.eval(a, x, y, z).abs(),
            DensityNode::Neg(a) => -self.eval(a, x, y, z),
            DensityNode::Square(a) => {
                let v = self.eval(a, x, y, z);
                v * v
            }
            DensityNode::Cube(a) => {
                let v = self.eval(a, x, y, z);
                v * v * v
            }
            DensityNode::Clamp(input, min, max) => self
                .eval(input, x, y, z)
                .clamp(self.eval(min, x, y, z), self.eval(max, x, y, z)),
            DensityNode::Squeeze(a) => {
                // Jar (`euk$l` case 6): t/2 - t³/24 with t clamped.
                let v = self.eval(a, x, y, z).clamp(-1.0, 1.0);
                v / 2.0 - v * v * v / 24.0
            }
            DensityNode::QuarterNegative(a) => {
                let v = self.eval(a, x, y, z);
                if v < 0.0 { v / 4.0 } else { v }
            }
            DensityNode::HalfNegative(a) => {
                let v = self.eval(a, x, y, z);
                if v < 0.0 { v / 2.0 } else { v }
            }
            DensityNode::Lerp(alpha, first, second) => {
                let t = self.eval(alpha, x, y, z);
                let a = self.eval(first, x, y, z);
                let b = self.eval(second, x, y, z);
                a + (b - a) * t
            }
            DensityNode::Gradient {
                from_y,
                from_value,
                to_y,
                to_value,
            } => {
                if y <= *from_y {
                    *from_value
                } else if y >= *to_y {
                    *to_value
                } else {
                    let t = (y - from_y) / (to_y - from_y);
                    from_value + (to_value - from_value) * t
                }
            }
            DensityNode::RangeChoice {
                input,
                min,
                max,
                when_in,
                when_out,
            } => {
                let v = self.eval(input, x, y, z);
                if v >= *min && v < *max {
                    self.eval(when_in, x, y, z)
                } else {
                    self.eval(when_out, x, y, z)
                }
            }
            DensityNode::Spline {
                coordinate,
                points,
            } => self.eval_spline(coordinate, points, x, y, z),
            DensityNode::Noise {
                field,
                xz_scale,
                y_scale,
            } => self
                .noise_field(field)
                .get(x * xz_scale, y * y_scale, z * xz_scale),
            DensityNode::ShiftedNoise {
                field,
                xz_scale,
                y_scale,
                shift_x,
                shift_y,
                shift_z,
            } => {
                let sx = self.eval(shift_x, x, y, z);
                let sy = self.eval(shift_y, x, y, z);
                let sz = self.eval(shift_z, x, y, z);
                self.noise_field(field)
                    .get(x * xz_scale + sx, y * y_scale + sy, z * xz_scale + sz)
            }
            DensityNode::WeirdScaled {
                input,
                field,
                mapper_type,
            } => {
                // `euk$aa.a(ctx, inputValue)`: s = rarity mapper,
                // result = s * |field(x/s, y/s, z/s)| (holder scale 1).
                let v = self.eval(input, x, y, z);
                let s = if *mapper_type == 1 {
                    // type_1 -> eux$a.b
                    if v < -0.5 {
                        0.75
                    } else if v < 0.0 {
                        1.0
                    } else if v < 0.5 {
                        1.5
                    } else {
                        2.0
                    }
                } else {
                    // type_2 -> eux$a.a
                    if v < -0.75 {
                        0.5
                    } else if v < -0.5 {
                        0.75
                    } else if v < 0.5 {
                        1.0
                    } else if v < 0.75 {
                        2.0
                    } else {
                        3.0
                    }
                };
                s * self.noise_field(field).get(x / s, y / s, z / s).abs()
            }
            DensityNode::ShiftA(field) => self.noise_field(field).get(x, 0.0, z),
            // CFR (`euk$u`): ShiftB samples (z, x, 0) — swapped
            // axes with the second coordinate as Y.
            DensityNode::ShiftB(field) => self.noise_field(field).get(z, x, 0.0),
            DensityNode::Blended {
                xz_scale,
                y_scale,
                xz_factor,
                y_factor,
                smear,
            } => self.blended.compute(x, y, z, *xz_scale, *y_scale, *xz_factor, *y_factor, *smear),
            DensityNode::BlendDensity(input) => self.eval(input, x, y, z),
            DensityNode::BlendAlpha => 1.0,
            DensityNode::BlendOffset => 0.0,
            DensityNode::Interpolated(input) => self.eval_interpolated(input, x, y, z),
            DensityNode::Ref(name) => match crate::density_data::NAMED_NODES
                .iter()
                .find(|(n, _)| n == name)
            {
                Some((_, node)) => self.eval(node, x, y, z),
                None => {
                    debug_assert!(false, "density graph references unknown node {name:?}");
                    0.0
                }
            },
            DensityNode::FindTopSurface {
                density,
                upper,
                lower,
                cell_height,
            } => {
                let cell = (*cell_height).max(1) as f64;
                let top = (self.eval(upper, x, y, z) / cell).floor() as i32 * (*cell_height).max(1);
                if top <= *lower {
                    return *lower as f64;
                }
                let mut yy = top;
                while yy >= *lower {
                    if self.eval(density, x, yy as f64, z) > 0.0 {
                        return yy as f64;
                    }
                    yy -= (*cell_height).max(1);
                }
                *lower as f64
            }
        }
    }

    /// `interpolated` node semantics (jar NoiseChunk): trilinear
    /// interpolation over 4×8 cells. At exact grid points this is
    /// the direct value, which also terminates nested corners.
    fn eval_interpolated(&self, node: &DensityNode, x: f64, y: f64, z: f64) -> f64 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let zi = z.floor() as i32;
        let cx = xi.div_euclid(4) * 4;
        let cy = yi.div_euclid(8) * 8;
        let cz = zi.div_euclid(4) * 4;
        let (fx, fy, fz) = (
            (xi - cx) as f64 / 4.0,
            (yi - cy) as f64 / 8.0,
            (zi - cz) as f64 / 4.0,
        );
        if fx == 0.0 && fy == 0.0 && fz == 0.0 {
            return self.eval(node, x, y, z);
        }
        let corner = |dx: i32, dy: i32, dz: i32| -> f64 {
            let key = (node as *const DensityNode as usize, cx + dx, cy + dy, cz + dz);
            if let Ok(cache) = self.interp_cache.lock() {
                if let Some(v) = cache.get(&key) {
                    return *v;
                }
            }
            let v = self.eval(node, (cx + dx) as f64, (cy + dy) as f64, (cz + dz) as f64);
            if let Ok(mut cache) = self.interp_cache.lock() {
                if cache.len() > 16384 {
                    cache.clear();
                }
                cache.insert(key, v);
            }
            v
        };
        let c000 = corner(0, 0, 0);
        let c100 = corner(4, 0, 0);
        let c010 = corner(0, 8, 0);
        let c110 = corner(4, 8, 0);
        let c001 = corner(0, 0, 4);
        let c101 = corner(4, 0, 4);
        let c011 = corner(0, 8, 4);
        let c111 = corner(4, 8, 4);
        let x00 = c000 + (c100 - c000) * fx;
        let x10 = c010 + (c110 - c010) * fx;
        let x01 = c001 + (c101 - c001) * fx;
        let x11 = c011 + (c111 - c011) * fx;
        let y0 = x00 + (x01 - x00) * fz;
        let y1 = x10 + (x11 - x10) * fz;
        y0 + (y1 - y0) * fy
    }

    fn eval_spline(
        &self,
        coordinate: &DensityNode,
        points: &[SplinePoint],
        x: f64,
        y: f64,
        z: f64,
    ) -> f64 {
        if points.is_empty() {
            return 0.0;
        }
        let c = self.eval(coordinate, x, y, z);
        if c <= points[0].location {
            return self.eval(points[0].value, x, y, z);
        }
        let last = &points[points.len() - 1];
        if c >= last.location {
            return self.eval(last.value, x, y, z);
        }
        for pair in points.windows(2) {
            let (p0, p1) = (&pair[0], &pair[1]);
            if c >= p0.location && c <= p1.location {
                let h = p1.location - p0.location;
                if h <= 0.0 {
                    return self.eval(p1.value, x, y, z);
                }
                let t = (c - p0.location) / h;
                let t2 = t * t;
                let t3 = t2 * t;
                let v0 = self.eval(p0.value, x, y, z);
                let v1 = self.eval(p1.value, x, y, z);
                let m0 = p0.derivative * h;
                let m1 = p1.derivative * h;
                return (2.0 * t3 - 3.0 * t2 + 1.0) * v0
                    + (t3 - 2.0 * t2 + t) * m0
                    + (-2.0 * t3 + 3.0 * t2) * v1
                    + (t3 - t2) * m1;
            }
        }
        self.eval(last.value, x, y, z)
    }

    /// The cave `range_choice` subtree of `final_density` at a
    /// point (Java Y): non-positive means the jar carves cave
    /// there (beta.5 chunk carve). Evaluated through the same
    /// 4×8 interpolation as the jar's `interpolated` wrapper —
    /// evaluating this tree per block directly measured minutes
    /// per chunk (the beta.5.1 hang); corner sharing makes the
    /// carve pass ~64× cheaper.
    pub fn cave_value(&self, x: i32, y_java: i32, z: i32) -> f64 {
        self.eval_interpolated(
            &crate::density_data::CAVE_RANGE,
            x as f64,
            y_java as f64,
            z as f64,
        )
    }

    /// `final_density` at a block column point (Java Y).
    pub fn final_density(&self, x: i32, y_java: i32, z: i32) -> f64 {
        self.eval(
            &crate::density_data::FINAL_DENSITY,
            x as f64,
            y_java as f64,
            z as f64,
        )
    }

    /// Preliminary surface height in Java Y (`euq` sampler `a(x,z)`:
    /// floor of `preliminary_surface_level` sampled at y=0; beta.6.1).
    /// Memoized per column (the find_top_surface scan is ~48 density
    /// evals; aquifer sampling re-asks overlapping neighborhoods).
    pub fn preliminary_height(&self, x: i32, z: i32) -> i32 {
        if let Some(v) = self.prelim_cache.lock().unwrap().get(&(x, z)) {
            return *v;
        }
        let v = self
            .eval(
                &crate::density_data::PRELIMINARY_SURFACE_LEVEL,
                x as f64,
                0.0,
                z as f64,
            )
            .floor() as i32;
        let mut cache = self.prelim_cache.lock().unwrap();
        if cache.len() > 1_000_000 {
            cache.clear();
        }
        cache.insert((x, z), v);
        v
    }

    /// Bilinear preliminary height at 16-cell corners (`evh$g.c()`
    /// without the noise offset; beta.6.2).
    pub fn preliminary_height_interp(&self, x: i32, z: i32) -> i32 {
        let cx = x >> 4;
        let cz = z >> 4;
        let u = (x & 15) as f64 / 16.0;
        let v = (z & 15) as f64 / 16.0;
        let h00 = self.preliminary_height(cx << 4, cz << 4) as f64;
        let h10 = self.preliminary_height((cx + 1) << 4, cz << 4) as f64;
        let h01 = self.preliminary_height(cx << 4, (cz + 1) << 4) as f64;
        let h11 = self.preliminary_height((cx + 1) << 4, (cz + 1) << 4) as f64;
        let top = h00 + (h10 - h00) * u;
        let bot = h01 + (h11 - h01) * u;
        (top + (bot - top) * v).floor() as i32
    }

    /// Preliminary-noise int `t` (`evi.a(x,z)`: surface noise scaled
    /// plus a positional-random jitter; beta.6.2).
    pub fn prelim_noise_int(&self, x: i32, z: i32) -> i32 {
        let n = self.surface.get(x as f64, 0.0, z as f64);
        let r = self.root_factory.fork_position(x, 0, z).next_double();
        (n * 2.75 + 3.0 + r * 0.25) as i32
    }

    /// `evi.b(x,z)`: surface_secondary noise at the column.
    pub fn surface_secondary_value(&self, x: i32, z: i32) -> f64 {
        self.surface_secondary.get(x as f64, 0.0, z as f64)
    }

    /// Raw registry-noise sample by name (surface rules).
    pub fn noise_raw(&self, name: &str, x: f64, y: f64, z: f64) -> f64 {
        self.noise_field(name).get(x, y, z)
    }

    pub fn root_factory(&self) -> crate::rng::PositionalFactory {
        self.root_factory
    }

    /// Positional factory for a named fork (`eve.a(name)` then
    /// `.e()`), memoized per name (beta.6.2 perf).
    pub fn named_positional_factory(&self, name: &str) -> crate::rng::PositionalFactory {
        if let Some(f) = self.vg_factories.lock().unwrap().get(name) {
            return *f;
        }
        let full_name;
        let name = if name.contains(':') {
            name
        } else {
            full_name = format!("minecraft:{name}");
            &full_name
        };
        let mut named = self.root_factory.fork_named(name);
        let f = named.positional_factory();
        self.vg_factories.lock().unwrap().insert(name.to_string(), f);
        f
    }

    pub fn clay_band(&self, idx: usize) -> crate::block::Block {
        self.clay_table[idx % 192]
    }

    /// Surface height (index Y, 0 = Java −64) of a column: scan
    /// `final_density` from the top in 8-block steps to bracket the
    /// crossing, then walk up block by block inside the band.
    /// Returns 0 when even the bottom sample is air (never in
    /// practice: the density is solid deep underground).
    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        // Bracket with 8-step samples, then scan DOWN from just above
        // the first solid sample for the highest solid index (the old
        // walk returned the band's lowest solid — beta.6.2 debug:
        // columns came back several blocks under the true top).
        let mut top_sample = 383i32;
        while top_sample > 0 && self.final_density(x, top_sample - 64, z) <= 0.0 {
            top_sample -= 8;
        }
        if self.final_density(x, top_sample - 64, z) <= 0.0 {
            return 0;
        }
        let mut yy = (top_sample + 8).min(383);
        while yy > top_sample && self.final_density(x, yy - 64, z) <= 0.0 {
            yy -= 1;
        }
        yy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_and_spline_semantics() {
        let fields = DensityFields::from_legacy_seed(1337);
        let g = DensityNode::Gradient {
            from_y: -64.0,
            from_value: 1.5,
            to_y: 320.0,
            to_value: -1.5,
        };
        assert_eq!(fields.eval(&g, 0.0, -64.0, 0.0), 1.5);
        assert_eq!(fields.eval(&g, 0.0, 320.0, 0.0), -1.5);
        assert!((fields.eval(&g, 0.0, 128.0, 0.0)).abs() < 1e-9);
        // Spline: linear ramp through Hermite with zero derivatives
        // must pass through the endpoints and stay monotone-ish.
        static PTS: &[SplinePoint] = &[
            SplinePoint {
                location: 0.0,
                value: &DensityNode::Const(0.0),
                derivative: 0.0,
            },
            SplinePoint {
                location: 1.0,
                value: &DensityNode::Const(2.0),
                derivative: 0.0,
            },
        ];
        let sp = DensityNode::Spline {
            coordinate: &DensityNode::Const(0.5),
            points: PTS,
        };
        assert_eq!(fields.eval(&sp, 0.0, 0.0, 0.0), 1.0);
    }

    #[test]
    fn final_density_surface_is_deterministic_with_mountains_and_ocean() {
        let f = DensityFields::from_legacy_seed(1337);
        let g = DensityFields::from_legacy_seed(1337);
        let mut max_h = 0i32;
        let mut min_h = i32::MAX;
        for x in (-8192..=8192).step_by(256) {
            for z in (-8192..=8192).step_by(256) {
                let h = f.surface_height(x, z);
                assert_eq!(h, g.surface_height(x, z), "deterministic at ({x},{z})");
                max_h = max_h.max(h);
                min_h = min_h.min(h);
            }
        }
        assert!(max_h > 220, "density terrain must raise mountains, max={max_h}");
        assert!(min_h < 127, "density terrain must dip below sea level, min={min_h}");
    }
}
