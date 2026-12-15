//! Density-function evaluator for the 1.21.11 overworld graph
//! (beta.3): walks the transcribed `final_density` tree
//! (`density_data.rs`, generated from the mc-jar data files) over
//! `NormalNoise` climate fields plus an `old_blended_noise` base
//! field. Surface height = highest y with `final_density > 0`,
//! sampled directly (no 4×8 cell interpolation yet — beta.4) and
//! without the cave term (cave densities resolve to a large
//! constant so they never carve the surface; the interim carve in
//! `world.rs` still owns underground caves).
//!
//! Documented approximations vs the jar (see
//! `docs/worldgen-1.21.11-params.md`): blend zones are identities
//! (`blend_alpha`=1, `blend_offset`=0, `blend_density`=identity),
//! `interpolated` is identity under direct sampling, `squeeze` is
//! `x/sqrt(x²+1)`, ShiftB swaps axes. `BlendedNoise.compute` is
//! CFR-exact (transcribed from `fkb` in the 1.21.11 client jar).

use crate::noise::{NormalNoise, PerlinNoise};
use crate::rng::Xoroshiro128PlusPlus;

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
    blended: BlendedNoise,
}

impl DensityFields {
    pub fn from_legacy_seed(seed: i64) -> Self {
        let seed128 = crate::rng::Seed128bit::from_legacy_seed(seed);
        let mut rng = Xoroshiro128PlusPlus::new(seed128);
        let temperature = NormalNoise::new(&mut rng, -10, vec![1.5, 0.0, 1.0, 0.0, 0.0, 0.0]);
        let humidity = NormalNoise::new(&mut rng, -8, vec![1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        let continentalness = NormalNoise::new(
            &mut rng,
            -9,
            vec![1.0, 1.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0],
        );
        let erosion = NormalNoise::new(&mut rng, -9, vec![1.0, 1.0, 0.0, 1.0, 1.0]);
        let ridge = NormalNoise::new(&mut rng, -7, vec![1.0, 2.0, 1.0, 0.0, 0.0, 0.0]);
        let offset = NormalNoise::new(&mut rng, -3, vec![1.0, 1.0, 1.0, 0.0]);
        // 1.21.11 mc-jar noise params for the remaining graph fields.
        let jagged = NormalNoise::new(&mut rng, -16, vec![1.0; 16]);
        let cave_cheese = NormalNoise::new(
            &mut rng,
            -8,
            vec![0.5, 1.0, 2.0, 1.0, 2.0, 1.0, 0.0, 2.0, 0.0],
        );
        let cave_layer = NormalNoise::new(&mut rng, -8, vec![1.0]);
        let blended = BlendedNoise::new(&mut rng);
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
            blended,
        }
    }

    fn noise_field(&self, name: &str) -> &NormalNoise {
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
                let v = self.eval(a, x, y, z);
                v / (1.0 + v * v).sqrt()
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
            DensityNode::ShiftA(field) => self.noise_field(field).get(x, 0.0, z),
            DensityNode::ShiftB(field) => self.noise_field(field).get(z, 0.0, x),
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
            DensityNode::Interpolated(input) => self.eval(input, x, y, z),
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
        }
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

    /// `final_density` at a block column point (Java Y).
    pub fn final_density(&self, x: i32, y_java: i32, z: i32) -> f64 {
        self.eval(
            &crate::density_data::FINAL_DENSITY,
            x as f64,
            y_java as f64,
            z as f64,
        )
    }

    /// Surface height (index Y, 0 = Java −64) of a column: scan
    /// `final_density` from the top in 8-block steps to bracket the
    /// crossing, then walk up block by block inside the band.
    /// Returns 0 when even the bottom sample is air (never in
    /// practice: the density is solid deep underground).
    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        let mut y = 383i32;
        while y > 0 {
            if self.final_density(x, y - 64, z) > 0.0 {
                // Band is (y-8, y]: walk up from the band bottom to
                // the first solid index (density>0 means solid there).
                let mut yy = (y - 7).max(0);
                while yy < y && self.final_density(x, yy - 64, z) <= 0.0 {
                    yy += 1;
                }
                return yy;
            }
            y -= 8;
        }
        0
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
