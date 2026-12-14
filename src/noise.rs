/// Deterministic 2D value noise: lattice hash + smoothstep interpolation.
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
