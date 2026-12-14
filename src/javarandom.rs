//! Exact `java.util.Random` (48-bit LCG) — the RNG every Java worldgen
//! system draws from. Foundation for the 1.0 seed-identical worldgen
//! (plan P0 in `.superpowers/sdd/2026-12-13-v1.0-worldgen-plan/`).
//! Sequences are bit-compatible with the JDK implementation.

const MULT: u64 = 0x5DEE_CE66D;
const ADD: u64 = 0xB;
const MASK: u64 = (1 << 48) - 1;

#[derive(Clone, Debug)]
pub struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        let mut r = Self { seed: 0 };
        r.set_seed(seed);
        r
    }

    pub fn set_seed(&mut self, seed: i64) {
        self.seed = ((seed as u64) ^ MULT) & MASK;
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULT).wrapping_add(ADD) & MASK;
        (self.seed >> (48 - bits)) as i32
    }

    /// `Random.nextInt()` — full signed 32-bit range.
    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `Random.nextInt(bound)` — Java's power-of-two fast path and
    /// rejection loop (with i32 wrapping semantics) verbatim.
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        if bound & -bound == bound {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }

    /// `Random.nextLong()`.
    pub fn next_long(&mut self) -> i64 {
        ((self.next(32) as i64) << 32) + self.next(32) as i64
    }

    /// `Random.nextFloat()` in [0, 1).
    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1u32 << 24) as f32
    }

    /// `Random.nextDouble()` in [0, 1).
    pub fn next_double(&mut self) -> f64 {
        (((self.next(26) as i64) << 27) + self.next(27) as i64) as f64
            / (1i64 << 53) as f64
    }

    /// `Random.nextBoolean()`.
    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_seed42_first_int() {
        // Documented JDK vector: new Random(42).nextInt() == -1170105035.
        let mut r = JavaRandom::new(42);
        assert_eq!(r.next_int(), -1170105035);
    }

    #[test]
    fn sequences_are_reproducible_and_seed_dependent() {
        let mut a = JavaRandom::new(12345);
        let mut b = JavaRandom::new(12345);
        let mut c = JavaRandom::new(54321);
        let sa: Vec<i32> = (0..16).map(|_| a.next_int()).collect();
        let sb: Vec<i32> = (0..16).map(|_| b.next_int()).collect();
        let sc: Vec<i32> = (0..16).map(|_| c.next_int()).collect();
        assert_eq!(sa, sb);
        assert_ne!(sa, sc);
    }

    #[test]
    fn bounds_and_ranges_hold() {
        let mut r = JavaRandom::new(7);
        for _ in 0..1000 {
            assert!((0..100).contains(&r.next_int_bound(100)));
            assert!((0..16).contains(&r.next_int_bound(16)));
            let d = r.next_double();
            assert!((0.0..1.0).contains(&d));
            let f = r.next_float();
            assert!((0.0..1.0).contains(&f));
        }
        // Reseeding restarts the sequence.
        r.set_seed(42);
        assert_eq!(r.next_int(), -1170105035);
    }
}
