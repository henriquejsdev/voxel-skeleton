//! Vanilla climate sampling from the **1.21.11** jar parameters
//! (the jar in hand: the `mc-jar` extraction — see
//! `docs/worldgen-1.21.11-params.md` for every extracted constant
//! and the remaining TODO-extract items).
//!
//! Each field is a `NormalNoise` (two legacy `PerlinNoise` fields
//! averaged) built from the 1.21.11 noise JSONs
//! (`{firstOctave, amplitudes}`), sampled like the jar's
//! `shifted_noise` density nodes: `xz_scale = 0.25`, `y_scale = 0`,
//! with `shift_a`/`shift_b` offsets from the shared `offset` noise
//! (ShiftB swaps the sample axes — documented approximation of the
//! exact shift semantics, TODO-extract `DensityFunctions$Shift*`).
//! All fields draw octaves sequentially from one
//! `Xoroshiro128PlusPlus` seeded by the 128-bit conversion of the
//! legacy world seed (plan P0 order approximation), so the whole
//! climate is a pure function of the world seed.

use crate::noise::NormalNoise;
use crate::rng::{Seed128bit, Xoroshiro128PlusPlus};

/// One climate sample: the five axes the multi-noise biome source
/// fits against (depth is Y-dependent and sampled separately).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClimateParams {
    pub temperature: f64,
    pub humidity: f64,
    pub continentalness: f64,
    pub erosion: f64,
    pub weirdness: f64,
}

/// `ridges_folded` density from the 1.21.11 data:
/// `-3 * (| |ridge| - 2/3 | - 1/3)`.
pub fn ridges_folded(ridge: f64) -> f64 {
    -3.0 * ((ridge.abs() - 0.6666666666666666).abs() - 0.3333333333333333)
}

/// `depth` density gradient part: 1.5 at y=-64 → -1.5 at y=320,
/// plus the offset field at the column (sampled plain here; the
/// jar blends it via `blend_alpha`/`blend_offset` — TODO).
pub fn depth_at(y: i32, offset: f64) -> f64 {
    let gradient = 1.5 + (y as f64 + 64.0) * (-3.0 / 384.0);
    gradient + offset
}

pub struct ClimateSampler {
    temperature: NormalNoise,
    humidity: NormalNoise,
    continentalness: NormalNoise,
    erosion: NormalNoise,
    ridge: NormalNoise,
    offset: NormalNoise,
}

impl ClimateSampler {
    /// Builds every field from one Xoroshiro128++ stream seeded by
    /// the 128-bit conversion of the legacy world seed. Parameters
    /// are the 1.21.11 `worldgen/noise/*.json` values (mc-jar):
    /// temperature (-10, [1.5,0,1,0,0,0]); humidity rides the
    /// `vegetation` noise (-8, [1,1,0,0,0,0]) as in the jar's
    /// router; continentalness (-9, [1,1,2,2,2,1,1,1,1]);
    /// erosion (-9, [1,1,0,1,1]); ridge (-7, [1,2,1,0,0,0]);
    /// offset (-3, [1,1,1,0]).
    pub fn from_legacy_seed(seed: i64) -> Self {
        let seed128 = Seed128bit::from_legacy_seed(seed);
        // Beta.6.12: same name-forked noises as DensityFields (jar
        // `eve.a` -> `euz.a`), so climate and terrain agree.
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
        Self {
            temperature,
            humidity,
            continentalness,
            erosion,
            ridge,
            offset,
        }
    }

    /// `shifted_noise` sampling: field at `(x*0.25 + shiftA, 0,
    /// z*0.25 + shiftB)` where the shifts sample the offset noise
    /// at raw block coords (ShiftA (x,0,z); ShiftB (z,x,0) — CFR
    /// `euk$t`/`euk$u`, beta.5 fix).
    fn shifted(noise: &NormalNoise, offset: &NormalNoise, x: i32, z: i32) -> f64 {
        let (fx, fz) = (x as f64, z as f64);
        let shift_x = offset.get(fx, 0.0, fz);
        let shift_z = offset.get(fz, fx, 0.0);
        noise.get(fx * 0.25 + shift_x, 0.0, fz * 0.25 + shift_z)
    }

    /// Samples all five climate axes at a world column (block coords).
    pub fn sample(&self, x: i32, z: i32) -> ClimateParams {
        let ridge_raw = Self::shifted(&self.ridge, &self.offset, x, z);
        ClimateParams {
            temperature: Self::shifted(&self.temperature, &self.offset, x, z),
            humidity: Self::shifted(&self.humidity, &self.offset, x, z),
            continentalness: Self::shifted(&self.continentalness, &self.offset, x, z),
            erosion: Self::shifted(&self.erosion, &self.offset, x, z),
            weirdness: ridges_folded(ridge_raw),
        }
    }

    /// The `offset` noise field at a column (plain sample; the jar's
    /// `blend_alpha`/`blend_offset` lerp is a documented TODO).
    pub fn offset_at(&self, x: i32, z: i32) -> f64 {
        self.offset.get(x as f64, 0.0, z as f64)
    }

    /// Depth axis at height `y` (recentres on Java Y: our world Y is
    /// index-based with index 0 == Java -64, so callers pass the Java
    /// height `y_index - 64`).
    pub fn depth_at(&self, x: i32, y_java: i32, z: i32) -> f64 {
        depth_at(y_java, self.offset_at(x, z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn climate_is_deterministic_and_seed_dependent() {
        let a = ClimateSampler::from_legacy_seed(1337);
        let b = ClimateSampler::from_legacy_seed(1337);
        let c = ClimateSampler::from_legacy_seed(42);
        assert_eq!(a.sample(100, -200), b.sample(100, -200));
        assert_ne!(a.sample(100, -200), c.sample(100, -200));
    }

    #[test]
    fn climate_fields_stay_in_climate_ranges() {
        let s = ClimateSampler::from_legacy_seed(1337);
        for x in (-400..=400).step_by(37) {
            for z in (-400..=400).step_by(41) {
                let p = s.sample(x, z);
                for (name, v) in [
                    ("temperature", p.temperature),
                    ("humidity", p.humidity),
                    ("continentalness", p.continentalness),
                    ("erosion", p.erosion),
                    ("weirdness", p.weirdness),
                ] {
                    assert!(v.is_finite(), "{name} at ({x},{z}) = {v}");
                    assert!(
                        (-2.5..=2.5).contains(&v),
                        "{name} at ({x},{z}) out of climate range: {v}"
                    );
                }
            }
        }
    }

    #[test]
    fn ridges_folded_extremes_match_the_jar_formula() {
        assert!((ridges_folded(0.0) + 1.0).abs() < 1e-5);
        assert!((ridges_folded(2.0 / 3.0) - 1.0).abs() < 1e-5);
        assert!((ridges_folded(-2.0 / 3.0) - 1.0).abs() < 1e-5);
        // depth gradient endpoints (offset 0).
        assert!((depth_at(-64, 0.0) - 1.5).abs() < 1e-9);
        assert!((depth_at(320, 0.0) + 1.5).abs() < 1e-9);
    }
}
