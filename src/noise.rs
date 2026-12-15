//! Deterministic 2D value noise: lattice hash + smoothstep interpolation.
pub struct Noise2 {
    seed: u64,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Noise2 {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    fn lattice_value(&self, ix: i32, iz: i32) -> f32 {
        // `as u32` preserves the two's-complement bits of negative coords.
        let mut h = self.seed
            ^ (ix as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (iz as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        // SplitMix64 finalizer.
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        ((h >> 11) as f32) * (1.0 / ((1u64 << 53) as f32))
    }

    pub fn noise2(&self, x: f32, z: f32) -> f32 {
        let x0 = x.floor();
        let z0 = z.floor();
        let ix = x0 as i32;
        let iz = z0 as i32;
        let ux = smoothstep(x - x0);
        let uz = smoothstep(z - z0);

        let v00 = self.lattice_value(ix, iz);
        let v10 = self.lattice_value(ix + 1, iz);
        let v01 = self.lattice_value(ix, iz + 1);
        let v11 = self.lattice_value(ix + 1, iz + 1);

        let interpolated = lerp(lerp(v00, v10, ux), lerp(v01, v11, ux), uz);
        (interpolated * 2.0 - 1.0).clamp(-1.0, 1.0)
    }

    pub fn fbm(&self, x: f32, z: f32, octaves: u32) -> f32 {
        if octaves == 0 {
            return 0.0;
        }
        let mut sum = 0.0f32;
        let mut amplitude = 1.0f32;
        let mut frequency = 1.0f32;
        let mut norm = 0.0f32;
        for _ in 0..octaves {
            sum += amplitude * self.noise2(x * frequency, z * frequency);
            norm += amplitude;
            amplitude *= 0.5;
            frequency *= 2.0;
        }
        (sum / norm).clamp(-1.0, 1.0)
    }
}

// ===== Minecraft 1.21.11 synth.ImprovedNoise / synth.PerlinNoise =====

/// Random source required by the noise extraction: `nextDouble()` and a
/// Java-`Random.nextInt(bound)`-compatible `next_int(bound)`.
pub trait NoiseRandom {
    fn next_double(&mut self) -> f64;
    fn next_int(&mut self, bound: i32) -> i32;
    /// `bgr.b(count)`: draw and discard `count` longs (the jar's
    /// skip-one-octave shortcut inside legacy `PerlinNoise`).
    fn consume_count(&mut self, count: i32);
    /// `bgr.e()`: draw the 128-bit positional-factory seed pair.
    fn positional_factory(&mut self) -> crate::rng::PositionalFactory;
}

impl NoiseRandom for crate::javarandom::JavaRandom {
    fn next_double(&mut self) -> f64 {
        // Inherent method wins over the trait method with the same name.
        self.next_double()
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        self.next_int_bound(bound)
    }
    fn consume_count(&mut self, count: i32) {
        for _ in 0..count {
            self.next_long();
        }
    }
    fn positional_factory(&mut self) -> crate::rng::PositionalFactory {
        crate::rng::PositionalFactory {
            lo: self.next_long() as u64,
            hi: self.next_long() as u64,
        }
    }
}

/// SimplexNoise.GRADIENT (indices 12-15 repeat 0, 9, 1, 11) —
/// transcribed from the fkh clinit iconst/iastore sequence.
const GRADIENT: [[i32; 3]; 16] = [
    [1, 1, 0], [-1, 1, 0], [1, -1, 0], [-1, -1, 0],
    [1, 0, 1], [-1, 0, 1], [1, 0, -1], [-1, 0, -1],
    [0, 1, 1], [0, -1, 1], [0, 1, -1], [0, -1, -1],
    [1, 1, 0], [0, -1, 1], [-1, 1, 0], [0, -1, -1],
];

/// float32-widened 1e-7 (bits 3e7ad7f2a0000000) — the jar's ldc constant.
const SHIFT_UP_EPSILON: f64 = 1.0000000116860974e-7;

/// `Mth.floor(double)` (bgj.c(D)I): truncate, saturate, adjust down.
fn mth_floor(v: f64) -> i32 {
    let i = v as i32;
    if v < i as f64 {
        i - 1
    } else {
        i
    }
}

/// `Mth.smoothstep(t)` quintic, association-exact:
/// ((t*t)*t) * (t*(t*6.0 - 15.0) + 10.0).
fn mth_smoothstep(t: f64) -> f64 {
    ((t * t) * t) * (t * (t * 6.0 - 15.0) + 10.0)
}

fn mth_lerp(d: f64, a: f64, b: f64) -> f64 {
    a + d * (b - a)
}

fn grad_dot(hash: i32, x: f64, y: f64, z: f64) -> f64 {
    let g = GRADIENT[(hash & 15) as usize];
    (g[0] as f64 * x + g[1] as f64 * y) + g[2] as f64 * z
}

pub struct ImprovedNoise {
    xo: f64,
    yo: f64,
    zo: f64,
    p: [u8; 256],
}

impl ImprovedNoise {
    pub fn new<R: NoiseRandom>(rng: &mut R) -> Self {
        let xo = rng.next_double() * 256.0;
        let yo = rng.next_double() * 256.0;
        let zo = rng.next_double() * 256.0;
        let mut p = [0u8; 256];
        for (i, slot) in p.iter_mut().enumerate() {
            *slot = i as u8;
        }
        for i in 0..256i32 {
            let j = rng.next_int(256 - i);
            let b = p[i as usize];
            p[i as usize] = p[(i + j) as usize];
            p[(i + j) as usize] = b;
        }
        Self { xo, yo, zo, p }
    }

    fn perm(&self, idx: i32) -> i32 {
        self.p[(idx & 255) as usize] as i32
    }

    /// `yf` is the gradient-space Y (after the smear shift);
    /// `yf_smooth` is the original fractional Y the jar uses for
    /// the Y smoothstep weight (`fkc.a(..., yf-yshift, ..., yf)`).
    /// Smoothing with the shifted value instead lets the quintic
    /// explode outside [0,1] — the beta.5 Farlands root cause.
    fn sample_and_lerp(
        &self,
        x: i32,
        y: i32,
        z: i32,
        xf: f64,
        yf: f64,
        zf: f64,
        yf_smooth: f64,
    ) -> f64 {
        let px = self.perm(x);
        let px1 = self.perm(x.wrapping_add(1));
        let pxy = self.perm(px.wrapping_add(y));
        let pxy1 = self.perm(px.wrapping_add(y).wrapping_add(1));
        let px1y = self.perm(px1.wrapping_add(y));
        let px1y1 = self.perm(px1.wrapping_add(y).wrapping_add(1));
        let c000 = grad_dot(self.perm(pxy.wrapping_add(z)), xf, yf, zf);
        let c100 = grad_dot(self.perm(px1y.wrapping_add(z)), xf - 1.0, yf, zf);
        let c010 = grad_dot(self.perm(pxy1.wrapping_add(z)), xf, yf - 1.0, zf);
        let c110 = grad_dot(self.perm(px1y1.wrapping_add(z)), xf - 1.0, yf - 1.0, zf);
        let c001 = grad_dot(
            self.perm(pxy.wrapping_add(z).wrapping_add(1)),
            xf,
            yf,
            zf - 1.0,
        );
        let c101 = grad_dot(
            self.perm(px1y.wrapping_add(z).wrapping_add(1)),
            xf - 1.0,
            yf,
            zf - 1.0,
        );
        let c011 = grad_dot(
            self.perm(pxy1.wrapping_add(z).wrapping_add(1)),
            xf,
            yf - 1.0,
            zf - 1.0,
        );
        let c111 = grad_dot(
            self.perm(px1y1.wrapping_add(z).wrapping_add(1)),
            xf - 1.0,
            yf - 1.0,
            zf - 1.0,
        );
        let u = mth_smoothstep(xf);
        let v = mth_smoothstep(yf_smooth);
        let w = mth_smoothstep(zf);
        // `bgj.a(u, v, w, corners...)` (CFR-verified): Z outer,
        // then Y, inner X edges weighted by u. (The previous
        // nesting swapped u/v — discontinuous at cell borders.)
        mth_lerp(
            w,
            mth_lerp(v, mth_lerp(u, c000, c100), mth_lerp(u, c010, c110)),
            mth_lerp(v, mth_lerp(u, c001, c101), mth_lerp(u, c011, c111)),
        )
    }

    pub(crate) fn noise_scaled(&self, x: f64, y: f64, z: f64, a: f64, b: f64) -> f64 {
        let x1 = x + self.xo;
        let y1 = y + self.yo;
        let z1 = z + self.zo;
        let ix = mth_floor(x1);
        let iy = mth_floor(y1);
        let iz = mth_floor(z1);
        let xf = x1 - ix as f64;
        let yf = y1 - iy as f64;
        let zf = z1 - iz as f64;
        let y_shift = if a == 0.0 {
            0.0
        } else {
            // Bytecode-verified (`fkc.a(DDDDD)D`): t is `b` when
            // `0 <= b < yf`, else `yf`; shift = floor((t % a) + eps) * a
            // (drem, NOT division — CFR mis-decompiled this; with
            // t < 1 the shift is ~always 0, which is why jar
            // blended noise has no smear-slab steps).
            let t = if b < 0.0 || !(b < yf) { yf } else { b };
            (mth_floor(t % a + SHIFT_UP_EPSILON) as f64) * a
        };
        self.sample_and_lerp(ix, iy, iz, xf, yf - y_shift, zf, yf)
    }

    pub fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        self.noise_scaled(x, y, z, 0.0, 0.0)
    }
}

// ===== synth.PerlinNoise (octave aggregate) =====

pub(crate) fn wrap(v: f64) -> f64 {
    // lfloor: long-form floor of (v / 2^25 + 0.5); result = v - f * 2^25.
    let q = v / 33554432.0 + 0.5;
    let i = q as i64;
    let f = if q < i as f64 { i - 1 } else { i };
    v - f as f64 * 33554432.0
}

/// The jar's skip-one-octave shortcut (`fkf.a(bgr)` → `consumeCount(262)`):
/// draw and discard 262 longs from the source stream.
fn consume_count<R: NoiseRandom>(rng: &mut R, count: i32) {
    rng.consume_count(count);
}

pub struct PerlinNoise {
    noise_levels: Vec<Option<ImprovedNoise>>,
    #[allow(dead_code)]
    first_octave: i32,
    amplitudes: Vec<f64>,
    lowest_freq_value_factor: f64,
    lowest_freq_input_factor: f64,
    max_value: f64,
}

impl PerlinNoise {
    pub fn new_legacy<R: NoiseRandom>(
        rng: &mut R,
        first_octave: i32,
        amplitudes: Vec<f64>,
    ) -> Self {
        let k = amplitudes.len() as i32;
        let neg_first = -first_octave;
        let mut levels: Vec<Option<ImprovedNoise>> = (0..k).map(|_| None).collect();
        let temp = ImprovedNoise::new(rng);
        if neg_first >= 0 && neg_first < k && amplitudes[neg_first as usize] != 0.0 {
            levels[neg_first as usize] = Some(temp);
        }
        let mut i = neg_first - 1;
        while i >= 0 {
            if i < k && amplitudes[i as usize] != 0.0 {
                levels[i as usize] = Some(ImprovedNoise::new(rng));
            } else {
                consume_count(rng, 262);
            }
            i -= 1;
        }
        let count = levels.iter().filter(|l| l.is_some()).count();
        let nonzero = amplitudes.iter().filter(|a| **a != 0.0).count();
        assert_eq!(
            count, nonzero,
            "Failed to create correct number of noise levels for given non-zero amplitudes"
        );
        if neg_first < k - 1 {
            panic!("Positive octaves are temporarily disabled");
        }
        let lowest_freq_input_factor = 2f64.powi(first_octave);
        let lowest_freq_value_factor = 2f64.powi(k - 1) / (2f64.powi(k) - 1.0);
        let mut s = Self {
            noise_levels: levels,
            first_octave,
            amplitudes,
            lowest_freq_value_factor,
            lowest_freq_input_factor,
            max_value: 0.0,
        };
        s.max_value = s.edge_value(2.0);
        s
    }

    /// Positional-fork construction (`fkf.b(...)`, the path
    /// `fke.NormalNoise` and modern worldgen use): one positional
    /// factory drawn from the stream (2 longs), then each non-zero
    /// octave forked by name `octave_<firstOctave+idx>`.
    pub fn new_positional<R: NoiseRandom>(
        rng: &mut R,
        first_octave: i32,
        amplitudes: Vec<f64>,
    ) -> Self {
        let k = amplitudes.len() as i32;
        let factory = rng.positional_factory();
        let mut levels: Vec<Option<ImprovedNoise>> = (0..k).map(|_| None).collect();
        for (idx, amp) in amplitudes.iter().enumerate() {
            if *amp != 0.0 {
                let name = format!("octave_{}", first_octave + idx as i32);
                let mut forked = factory.fork_named(&name);
                levels[idx] = Some(ImprovedNoise::new(&mut forked));
            }
        }
        let lowest_freq_input_factor = 2f64.powi(first_octave);
        let lowest_freq_value_factor = 2f64.powi(k - 1) / (2f64.powi(k) - 1.0);
        let mut s = Self {
            noise_levels: levels,
            first_octave,
            amplitudes,
            lowest_freq_value_factor,
            lowest_freq_input_factor,
            max_value: 0.0,
        };
        s.max_value = s.edge_value(2.0);
        s
    }

    /// `fkf.a(int)`: octave by reversed index (`len-1-idx`), used by
    /// `BlendedNoise.compute`'s manual octave loops.
    pub fn octave_from_top(&self, idx: usize) -> Option<&ImprovedNoise> {
        let len = self.noise_levels.len();
        if idx >= len {
            return None;
        }
        self.noise_levels[len - 1 - idx].as_ref()
    }

    pub fn get_value(
        &self,
        x: f64,
        y: f64,
        z: f64,
        a: f64,
        b: f64,
        use_origin: bool,
    ) -> f64 {
        // TODO-3: origin-mode arg2 is unresolved; non-origin path is the
        // stack-verified formula.
        let _ = use_origin;
        let mut result = 0.0;
        let mut input = self.lowest_freq_input_factor;
        let mut value = self.lowest_freq_value_factor;
        for (i, lvl) in self.noise_levels.iter().enumerate() {
            if let Some(n) = lvl {
                let g = n.noise_scaled(
                    wrap(x * input),
                    wrap(y * input),
                    wrap(z * input),
                    a * input,
                    b * input,
                );
                result += self.amplitudes[i] * g * value;
            }
            input *= 2.0;
            value /= 2.0;
        }
        result
    }

    pub fn get(&self, x: f64, y: f64, z: f64) -> f64 {
        self.get_value(x, y, z, 0.0, 0.0, false)
    }

    fn edge_value(&self, arg: f64) -> f64 {
        // `fkf.c(double)`: sum over present octaves of amp*arg*f.
        let mut result = 0.0;
        let mut f = self.lowest_freq_value_factor;
        for (i, lvl) in self.noise_levels.iter().enumerate() {
            if lvl.is_some() {
                result += self.amplitudes[i] * arg * f;
            }
            f /= 2.0;
        }
        result
    }
}

/// `fke` `NormalNoise` (1.21.11 jar, CFR-exact): two positional
/// `PerlinNoise` fields; sampling is
/// `(first(x,y,z) + second(x*1.0181268882175227, y*S, z*S)) * c`
/// where `S = 1.0181268882175227` and
/// `c = (1/6) / (0.1 * (1 + 1/(span+1)))` with `span` the index span
/// of the non-zero amplitudes.
pub struct NormalNoise {
    first: PerlinNoise,
    second: PerlinNoise,
    scale: f64,
    #[allow(dead_code)]
    max_value: f64,
}

impl NormalNoise {
    pub fn new<R: NoiseRandom>(
        rng: &mut R,
        first_octave: i32,
        amplitudes: Vec<f64>,
    ) -> Self {
        let first = PerlinNoise::new_positional(rng, first_octave, amplitudes.clone());
        let second = PerlinNoise::new_positional(rng, first_octave, amplitudes.clone());
        let mut lo = i32::MAX;
        let mut hi = i32::MIN;
        for (i, a) in amplitudes.iter().enumerate() {
            if *a != 0.0 {
                lo = lo.min(i as i32);
                hi = hi.max(i as i32);
            }
        }
        let scale = if hi >= lo {
            let span = (hi - lo) as f64;
            0.16666666666666666 / (0.1 * (1.0 + 1.0 / (span + 1.0)))
        } else {
            0.0
        };
        let max_value = (first.max_value + second.max_value) * scale;
        Self {
            first,
            second,
            scale,
            max_value,
        }
    }

    pub fn get(&self, x: f64, y: f64, z: f64) -> f64 {
        const S: f64 = 1.0181268882175227;
        (self.first.get(x, y, z) + self.second.get(x * S, y * S, z * S)) * self.scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise2_is_deterministic_and_in_range() {
        let a = Noise2::new(42);
        let b = Noise2::new(42);
        for i in -16..=16 {
            for j in -16..=16 {
                let x = i as f32 * 0.37;
                let z = j as f32 * 0.53;
                let va = a.noise2(x, z);
                let vb = b.noise2(x, z);
                assert_eq!(va, vb, "noise2 must be deterministic at ({x}, {z})");
                assert!(
                    (-1.0..=1.0).contains(&va),
                    "noise2 out of [-1, 1] at ({x}, {z}): {va}"
                );
            }
        }
    }

    #[test]
    fn fbm_is_deterministic_and_in_range() {
        let a = Noise2::new(1337);
        let b = Noise2::new(1337);
        for i in -16..=16 {
            for j in -16..=16 {
                let x = i as f32 * 0.41;
                let z = j as f32 * 0.29;
                let va = a.fbm(x, z, 4);
                let vb = b.fbm(x, z, 4);
                assert_eq!(va, vb, "fbm must be deterministic at ({x}, {z})");
                assert!(
                    (-1.0..=1.0).contains(&va),
                    "fbm out of [-1, 1] at ({x}, {z}): {va}"
                );
            }
        }
        // Degenerate octave counts must not panic / produce NaN.
        assert_eq!(a.fbm(1.25, -3.5, 0), 0.0);
        let v1 = a.fbm(1.25, -3.5, 1);
        assert!((-1.0..=1.0).contains(&v1));
    }
}

#[cfg(test)]
mod improved_noise_vectors {
    use super::*;
    use crate::javarandom::JavaRandom;

    fn check_seed(seed: i64, perm: &[u8; 16], n1: f64, n2: f64, n3: f64) {
        let mut rng = JavaRandom::new(seed);
        let n = ImprovedNoise::new(&mut rng);
        for i in 0..16 {
            assert_eq!(n.p[i], perm[i], "perm mismatch seed {seed} idx {i}");
        }
        assert_eq!(
            n.noise(0.5, 1.5, 2.5).to_bits(),
            n1.to_bits(),
            "noise(0.5,1.5,2.5) mismatch for seed {seed}"
        );
        assert_eq!(
            n.noise(10.25, -3.5, 7.75).to_bits(),
            n2.to_bits(),
            "noise(10.25,-3.5,7.75) mismatch for seed {seed}"
        );
        assert_eq!(
            n.noise(0.0, 0.0, 0.0).to_bits(),
            n3.to_bits(),
            "noise(0,0,0) mismatch for seed {seed}"
        );
    }

    // Float vectors updated in beta.5 after the `bgj.a` pairing
    // fix (inner X edges weighted by u — CFR-verified in
    // `bgj.a`/`fkc`); the previous constants came from the
    // swapped-pairing implementation.
    #[test]
    fn seed0_vectors() {
        check_seed(
            0,
            &[140, 157, 53, 179, 117, 253, 229, 104, 247, 35, 20, 221, 25, 51, 211, 18],
            0.059502355826617004,
            0.32812560110799266,
            -0.09566354243549174,
        );
    }

    #[test]
    fn seed42_vectors() {
        check_seed(
            42,
            &[70, 234, 61, 86, 42, 181, 32, 253, 252, 26, 22, 191, 175, 210, 90, 141],
            -0.7000605815376042,
            0.0812783963942611,
            0.07034195718122457,
        );
    }

    #[test]
    fn perlin_noise_full_amplitudes_deterministic() {
        let mut rng = JavaRandom::new(7);
        let amps = vec![1.0f64; 4];
        let pn = PerlinNoise::new_legacy(&mut rng, -3, amps);
        let a = pn.get(0.5, 1.5, 2.5);
        let b = pn.get(0.5, 1.5, 2.5);
        assert_eq!(a, b);
    }

    #[test]
    fn perlin_zero_amplitude_skip_consumes_262_longs() {
        // firstOctave -2, amplitudes [1, 0, 1]: constructor creates
        // temp (kept only if index -firstOctave=2 has non-zero amp —
        // it does), then i=1 (zero -> consumeCount(262)), i=0
        // (create). The reference stream must land identically.
        let mut rng = JavaRandom::new(7);
        let _pn = PerlinNoise::new_legacy(&mut rng, -2, vec![1.0, 0.0, 1.0]);
        let after = rng.next_double();
        let mut reference = JavaRandom::new(7);
        let _temp = ImprovedNoise::new(&mut reference);
        NoiseRandom::consume_count(&mut reference, 262);
        let _kept = ImprovedNoise::new(&mut reference);
        assert_eq!(after.to_bits(), reference.next_double().to_bits());
    }
}
