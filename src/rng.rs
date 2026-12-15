//! Exact 1.21.11 RNG primitives, transcribed from the jar classes
//! via CFR decompilation (2026-12-15):
//! - `evq` `Xoroshiro128PlusPlus`: state (b, c), output
//!   `rotl(s0+s1, 17) + s0`, transition with rotations 49/21/28 and
//!   the zero-state guard constants.
//! - `evf`/`evf$a` `Seed128bit`: legacy conversion
//!   `c(seed) = b(seed).a()` with `b(seed) = (seed ^ 0x6A09E667F3BCC909,
//!   lo + -7046029254386353131)` and `.a()` applying the SplitMix64
//!   finalizer (`evf.a(long)`) to both halves; named forks hash the
//!   name with MD5 (`Hashing.md5()`, big-endian u64 pair).
//! - `evr` `XoroshiroRandomSource`: `nextInt` = low 32 bits of the
//!   next long, Lemire bounded ints, float/double from the top
//!   24/53 bits, `fork()` = two drawn longs, positional factory
//!   `evr$a` (name fork = MD5 pair xor factory pair).

/// 128-bit seed (seedLo, seedHi) — `evf$a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seed128bit {
    pub lo: u64,
    pub hi: u64,
}

/// SplitMix64 finalizer — `evf.a(long)`.
pub fn mix64(x0: u64) -> u64 {
    let mut x = x0;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl Seed128bit {
    /// `evf.c(long)`: legacy world seed → 128-bit.
    pub fn from_legacy_seed(seed: i64) -> Self {
        let lo = (seed as u64) ^ 0x6A09_E667_F3BC_C909;
        let hi = lo.wrapping_add((-7046029254386353131i64) as u64);
        Self {
            lo: mix64(lo),
            hi: mix64(hi),
        }
    }

    /// `evf.a(String)`: MD5 of the UTF-8 name, big-endian u64 pair.
    pub fn from_name_md5(name: &str) -> Self {
        let digest = md5(name.as_bytes());
        let lo = u64::from_be_bytes(digest[0..8].try_into().unwrap());
        let hi = u64::from_be_bytes(digest[8..16].try_into().unwrap());
        Self { lo, hi }
    }

    /// Record xor combine (`evf$a.a(u64,u64)`).
    pub fn xor(&self, lo: u64, hi: u64) -> Self {
        Self {
            lo: self.lo ^ lo,
            hi: self.hi ^ hi,
        }
    }
}

/// `evq` — Xoroshiro128++ with the jar's exact transition.
#[derive(Clone, Debug)]
pub struct Xoroshiro128PlusPlus {
    s0: u64,
    s1: u64,
}

impl Xoroshiro128PlusPlus {
    pub fn new(seed: Seed128bit) -> Self {
        let (mut s0, mut s1) = (seed.lo, seed.hi);
        if s0 | s1 == 0 {
            s0 = (-7046029254386353131i64) as u64;
            s1 = 7640891576956012809u64;
        }
        Self { s0, s1 }
    }

    pub fn from_legacy_seed(seed: i64) -> Self {
        Self::new(Seed128bit::from_legacy_seed(seed))
    }

    /// `evq.a()` — nextLong.
    pub fn next_long(&mut self) -> u64 {
        let s0 = self.s0;
        let s1 = self.s1;
        let result = s0.wrapping_add(s1).rotate_left(17).wrapping_add(s0);
        let t = s1 ^ s0;
        self.s0 = s0.rotate_left(49) ^ t ^ (t << 21);
        self.s1 = t.rotate_left(28);
        result
    }

    /// `evr.f()` nextInt — low 32 bits of the next long.
    pub fn next_int(&mut self) -> i32 {
        self.next_long() as u32 as i32
    }

    /// `evr.a(bound)` — Lemire multiplicative bounded int.
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let bound_u = bound as u32 as u64;
        let mut r = self.next_int() as u32 as u64;
        let mut m = r * bound_u;
        let mut l = m & 0xFFFF_FFFF;
        if l < bound_u {
            let threshold = (0u32.wrapping_sub(bound as u32) as u64) % bound_u;
            while l < threshold {
                r = self.next_int() as u32 as u64;
                m = r * bound_u;
                l = m & 0xFFFF_FFFF;
            }
        }
        (m >> 32) as i32
    }

    /// `evr.i()` nextFloat — top 24 bits × 2^-24 (as f32).
    pub fn next_float(&mut self) -> f32 {
        ((self.next_long() >> 40) as u32) as f32 * 5.960_464_5e-8f32
    }

    /// `evr.j()` nextDouble — top 53 bits × (f32)(1.110223e-16).
    pub fn next_double(&mut self) -> f64 {
        ((self.next_long() >> 11) as f64) * (1.1102230246251565e-16f32 as f64)
    }

    pub fn next_boolean(&mut self) -> bool {
        self.next_long() & 1 != 0
    }

    /// `evr.b(count)` consumeCount — draw and discard longs.
    pub fn consume_count(&mut self, count: i32) {
        for _ in 0..count {
            self.next_long();
        }
    }

    /// `evr.d()` fork — a new source seeded by two drawn longs.
    pub fn fork(&mut self) -> Self {
        Self::new(Seed128bit {
            lo: self.next_long(),
            hi: self.next_long(),
        })
    }

    /// `evr.e()` — the positional factory seeded by two drawn longs.
    pub fn positional_factory(&mut self) -> PositionalFactory {
        PositionalFactory {
            lo: self.next_long(),
            hi: self.next_long(),
        }
    }
}

impl crate::noise::NoiseRandom for Xoroshiro128PlusPlus {
    fn next_double(&mut self) -> f64 {
        Xoroshiro128PlusPlus::next_double(self)
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        self.next_int_bound(bound)
    }
    fn consume_count(&mut self, count: i32) {
        Xoroshiro128PlusPlus::consume_count(self, count)
    }
    fn positional_factory(&mut self) -> PositionalFactory {
        Xoroshiro128PlusPlus::positional_factory(self)
    }
}

/// `evr$a` positional factory: forks sources by name, by long, or by
/// coordinates from a fixed 128-bit seed pair.
#[derive(Clone, Copy, Debug)]
pub struct PositionalFactory {
    pub lo: u64,
    pub hi: u64,
}

impl PositionalFactory {
    /// `evr$a.a(String)`: MD5(name) pair xor factory pair.
    pub fn fork_named(&self, name: &str) -> Xoroshiro128PlusPlus {
        let named = Seed128bit::from_name_md5(name);
        Xoroshiro128PlusPlus::new(named.xor(self.lo, self.hi))
    }

    /// `evr$a.a(long)`: xor the long into both halves.
    pub fn fork_long(&self, seed: i64) -> Xoroshiro128PlusPlus {
        Xoroshiro128PlusPlus::new(Seed128bit {
            lo: (seed as u64) ^ self.lo,
            hi: (seed as u64) ^ self.hi,
        })
    }

    /// `evr$a.a(int,int,int)`: lo ^ `bgj.b(x,y,z)` where the position
    /// hash is `(x*3129871) ^ (z*116129781) ^ y`, then `h*h*42317861 +
    /// h*11`, arithmetic `>> 16` (beta.6.1 aquifer extraction).
    pub fn fork_position(&self, x: i32, y: i32, z: i32) -> Xoroshiro128PlusPlus {
        let mut h = (x as i64).wrapping_mul(3129871)
            ^ (z as i64).wrapping_mul(116129781)
            ^ y as i64;
        h = h.wrapping_mul(h).wrapping_mul(42317861).wrapping_add(h.wrapping_mul(11));
        let m = h >> 16;
        Xoroshiro128PlusPlus::new(Seed128bit {
            lo: (m as u64) ^ self.lo,
            hi: self.hi,
        })
    }
}

/// MD5 (RFC 1321) — enough for the `Hashing.md5()` name forks.
pub fn md5(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = f
                .wrapping_add(a)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(tmp.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn md5_known_vectors() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&md5(b"The quick brown fox jumps over the lazy dog")),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[test]
    fn seed128_from_legacy_matches_evf_formula() {
        // evf.c(seed) = mix(seed ^ PHI) || mix(that + GAMMA), with
        // PHI = 0x6A09E667F3BCC909 and GAMMA = -7046029254386353131.
        let s = Seed128bit::from_legacy_seed(1337);
        let lo0 = 1337u64 ^ 0x6A09_E667_F3BC_C909;
        let hi0 = lo0.wrapping_add((-7046029254386353131i64) as u64);
        assert_eq!(s.lo, mix64(lo0));
        assert_eq!(s.hi, mix64(hi0));
    }

    #[test]
    fn xoroshiro_is_deterministic_and_ranges_hold() {
        let mut a = Xoroshiro128PlusPlus::from_legacy_seed(42);
        let mut b = Xoroshiro128PlusPlus::from_legacy_seed(42);
        let mut c = Xoroshiro128PlusPlus::from_legacy_seed(43);
        let sa: Vec<u64> = (0..16).map(|_| a.next_long()).collect();
        let sb: Vec<u64> = (0..16).map(|_| b.next_long()).collect();
        let sc: Vec<u64> = (0..16).map(|_| c.next_long()).collect();
        assert_eq!(sa, sb);
        assert_ne!(sa, sc);
        for _ in 0..1000 {
            assert!((0..100).contains(&a.next_int_bound(100)));
            assert!((0..255).contains(&a.next_int_bound(255)));
            let d = a.next_double();
            assert!((0.0..1.0).contains(&d), "double {d}");
            let f = a.next_float();
            assert!((0.0..1.0).contains(&f), "float {f}");
        }
    }

    #[test]
    fn fork_and_named_fork_are_deterministic() {
        let mut a = Xoroshiro128PlusPlus::from_legacy_seed(7);
        let factory = a.positional_factory();
        let mut x1 = factory.fork_named("octave_0");
        let mut x2 = factory.fork_named("octave_0");
        assert_eq!(x1.next_long(), x2.next_long());
        let mut y = factory.fork_named("octave_1");
        assert_ne!(y.next_long(), x1.next_long());
        let _ = a.fork();
    }
}
