//! `Xoroshiro128PlusPlus` + 128-bit seed derivation — the RNG behind
//! modern Minecraft worldgen noise seeding (plan P0 in
//! `.superpowers/sdd/2026-12-13-v1.0-worldgen-plan/worldgen-plan.md`).
//!
//! The generator step is the published Xoroshiro128++ algorithm
//! (Vigna, public-domain design): output `rotl(s0+s1, 23) + s0`,
//! transition `t = s1^s0; s0 = rotl(s0,24)^t^(t<<16); s1 = rotl(t,37)`.
//! `nextInt`/`nextFloat`/`nextDouble` follow the `RandomSource`
//! shapes extracted in the plan (24-bit float draw, 53-bit double,
//! mask+rejection bounded ints) — exact opcode-level confirmation
//! against the 26.x jar classes remains a TODO-extract (the assets
//! dump carries no class files), so treat stream equality with the
//! jar as *pending verification*, not proven.

use crate::javarandom::JavaRandom;

/// A 128-bit world seed (two longs), the form every modern noise
/// sampler is seeded from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seed128bit {
    pub lo: u64,
    pub hi: u64,
}

impl Seed128bit {
    /// Legacy (single-long) world seed → 128-bit: two `nextLong`
    /// draws from a `java.util.Random` seeded with the world seed
    /// (the conversion shape identified in the plan; verify against
    /// `RandomSupport$Seed128bit` bytecode when class extraction
    /// lands).
    pub fn from_legacy_seed(seed: i64) -> Self {
        let mut rng = JavaRandom::new(seed);
        Self {
            lo: rng.next_long() as u64,
            hi: rng.next_long() as u64,
        }
    }
}

/// Xoroshiro128++ (`Xoroshiro128PlusPlus`): 128 bits of state.
#[derive(Clone, Debug)]
pub struct Xoroshiro128PlusPlus {
    s0: u64,
    s1: u64,
}

impl Xoroshiro128PlusPlus {
    pub fn new(seed: Seed128bit) -> Self {
        Self {
            s0: seed.lo,
            s1: seed.hi,
        }
    }

    pub fn from_legacy_seed(seed: i64) -> Self {
        Self::new(Seed128bit::from_legacy_seed(seed))
    }

    /// `nextLong()`: scrambled output, then the state transition.
    pub fn next_long(&mut self) -> u64 {
        let result = self.s0.wrapping_add(self.s1).rotate_left(23).wrapping_add(self.s0);
        let t = self.s1 ^ self.s0;
        self.s0 = self.s0.rotate_left(24) ^ t ^ (t << 16);
        self.s1 = t.rotate_left(37);
        result
    }

    /// `nextInt()` — top 32 bits of the next long.
    pub fn next_int(&mut self) -> i32 {
        (self.next_long() >> 32) as i32
    }

    /// `nextInt(bound)` — mask + rejection over the unsigned range.
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let bound_u = bound as u32;
        let mask = bound_u.wrapping_sub(1);
        loop {
            let v = (self.next_int() as u32) & mask;
            if v < bound_u {
                return v as i32;
            }
        }
    }

    /// `nextFloat()` — 24-bit draw scaled by 2^-24.
    pub fn next_float(&mut self) -> f32 {
        ((self.next_long() >> 40) as u32) as f32 * 5.960_464_5e-8
    }

    /// `nextDouble()` — 53-bit draw scaled by 2^-53.
    pub fn next_double(&mut self) -> f64 {
        ((self.next_long() >> 11) as f64) * 1.1102230246251565e-16
    }
}

impl crate::noise::NoiseRandom for Xoroshiro128PlusPlus {
    fn next_double(&mut self) -> f64 {
        Xoroshiro128PlusPlus::next_double(self)
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        self.next_int_bound(bound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed128_conversion_draws_two_legacy_longs() {
        let seed = Seed128bit::from_legacy_seed(1337);
        let mut legacy = JavaRandom::new(1337);
        assert_eq!(seed.lo, legacy.next_long() as u64);
        assert_eq!(seed.hi, legacy.next_long() as u64);
        assert_ne!(seed.lo, 0, "converted seeds must not be degenerate");
    }

    #[test]
    fn xoroshiro_is_deterministic_and_seed_dependent() {
        let mut a = Xoroshiro128PlusPlus::from_legacy_seed(42);
        let mut b = Xoroshiro128PlusPlus::from_legacy_seed(42);
        let mut c = Xoroshiro128PlusPlus::from_legacy_seed(43);
        let sa: Vec<u64> = (0..16).map(|_| a.next_long()).collect();
        let sb: Vec<u64> = (0..16).map(|_| b.next_long()).collect();
        let sc: Vec<u64> = (0..16).map(|_| c.next_long()).collect();
        assert_eq!(sa, sb);
        assert_ne!(sa, sc);
        // No immediate repeats / zero lock-up over a long run.
        let mut d = Xoroshiro128PlusPlus::from_legacy_seed(1337);
        let mut prev = d.next_long();
        for _ in 0..10000 {
            let cur = d.next_long();
            assert_ne!(cur, prev);
            prev = cur;
        }
    }

    #[test]
    fn xoroshiro_ranges_hold() {
        let mut r = Xoroshiro128PlusPlus::from_legacy_seed(7);
        for _ in 0..1000 {
            assert!((0..100).contains(&r.next_int_bound(100)));
            assert!((0..16).contains(&r.next_int_bound(16)));
            let d = r.next_double();
            assert!((0.0..1.0).contains(&d), "double {d}");
            let f = r.next_float();
            assert!((0.0..1.0).contains(&f), "float {f}");
        }
    }
}
