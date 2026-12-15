//! Vanilla climate sampling from the 26.x jar parameters (beta.1
//! foundation slice of the seed-identical worldgen — see
//! `docs/worldgen-26x-params.md` for the extracted tables and the
//! remaining TODO-extract items).
//!
//! Each field is a legacy-synth `PerlinNoise` built from the new
//! 26.x noise JSON shape (`base_octave` + `amplitude_modifiers` ×
//! `base_amplitude`, read from `worldgen/noise/*.json` in the assets
//! dump), sampled like the jar's density noise nodes
//! (`xz_scale = 0.25`, `y_scale = 0`, no shift terms yet — shift
//! semantics are a documented TODO). All fields draw octaves
//! sequentially from one `Xoroshiro128PlusPlus` seeded by the 128-bit
//! conversion of the legacy world seed, so the whole climate is a
//! pure function of the world seed.

use crate::noise::PerlinNoise;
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

/// `ridges_folded` density from the jar data:
/// `-3 * (| |ridge| - 2/3 | - 1/3)`.
pub fn ridges_folded(ridge: f64) -> f64 {
    -3.0 * ((ridge.abs() - 0.6666667).abs() - 0.33333334)
}

/// `depth` density gradient part: 1.5 at y=-64 → -1.5 at y=320,
/// plus the offset field at the column (sampled plain here; the
/// jar blends it via `blend_alpha`/`blend_offset` — TODO).
pub fn depth_at(y: i32, offset: f64) -> f64 {
    let gradient = 1.5 + (y as f64 + 64.0) * (-3.0 / 384.0);
    gradient + offset
}

pub struct ClimateSampler {
    temperature: PerlinNoise,
    humidity: PerlinNoise,
    continentalness: PerlinNoise,
    erosion: PerlinNoise,
    ridge: PerlinNoise,
    offset: PerlinNoise,
}

impl ClimateSampler {
    /// Builds every field from one Xoroshiro128++ stream seeded by
    /// the 128-bit conversion of the legacy world seed, in jar
    /// noise-registry order (temperature, humidity, continents,
    /// erosion, ridge, offset — approximation of the registry walk).
    pub fn from_legacy_seed(seed: i64) -> Self {
        let seed128 = Seed128bit::from_legacy_seed(seed);
        let mut rng = Xoroshiro128PlusPlus::new(seed128);
        // (base_octave, amplitude_modifiers, base_amplitude) from
        // worldgen/noise/*.json in the 26.4 dump. Humidity rides the
        // `vegetation` noise (26.x has no separate humidity noise).
        let temperature = PerlinNoise::new_legacy(
            &mut rng,
            -10,
            vec![1.5, 0.0, 1.0, 0.0, 0.0, 0.0],
        );
        let humidity = PerlinNoise::new_legacy(
            &mut rng,
            -8,
            vec![1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        );
        let continentalness = PerlinNoise::new_legacy(
            &mut rng,
            -9,
            vec![1.0, 1.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0],
        );
        let erosion = PerlinNoise::new_legacy(
            &mut rng,
            -9,
            vec![1.0, 1.0, 0.0, 1.0, 1.0],
        );
        let ridge = PerlinNoise::new_legacy(
            &mut rng,
            -7,
            vec![1.0, 2.0, 1.0, 0.0, 0.0, 0.0],
        );
        let offset = PerlinNoise::new_legacy(&mut rng, -3, vec![1.0, 1.0, 1.0, 0.0]);
        Self {
            temperature,
            humidity,
            continentalness,
            erosion,
            ridge,
            offset,
        }
    }

    fn field(noise: &PerlinNoise, x: f64, z: f64, base_amplitude: f64) -> f64 {
        noise.get(x * 0.25, 0.0, z * 0.25) * base_amplitude
    }

    /// Samples all five climate axes at a world column (block coords).
    pub fn sample(&self, x: i32, z: i32) -> ClimateParams {
        let ridge_raw = Self::field(&self.ridge, x as f64, z as f64, 0.9147152149950137);
        ClimateParams {
            temperature: Self::field(&self.temperature, x as f64, z as f64, 1.2453007926713473),
            humidity: Self::field(&self.humidity, x as f64, z as f64, 0.9494731054427978),
            continentalness: Self::field(
                &self.continentalness,
                x as f64,
                z as f64,
                0.8880832896205223,
            ),
            erosion: Self::field(&self.erosion, x as f64, z as f64, 1.063180125160734),
            weirdness: ridges_folded(ridge_raw),
        }
    }

    /// The `offset` noise field at a column (plain sample; the jar's
    /// `blend_alpha`/`blend_offset` lerp is a documented TODO).
    pub fn offset_at(&self, x: i32, z: i32) -> f64 {
        Self::field(&self.offset, x as f64, z as f64, 0.9381732587751005)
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
