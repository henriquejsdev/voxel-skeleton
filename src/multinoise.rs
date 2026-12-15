//! Multi-noise biome selection for the 1.21.11 overworld preset
//! (beta.4): a direct port of the jar's preset builder (`dye`,
//! OverworldBiomeBuilder) producing the full parameter list, plus
//! the `dxx` fitness selection (sum of squared distances outside
//! the axis ranges, axes encoded as `(long)(float * 10000)`).
//!
//! The preset is *code* in the jar, not data: the datapack file
//! `multi_noise_biome_source_parameter_list/overworld.json` only
//! references preset `minecraft:overworld`, whose ranges the
//! builder assembles from temperature/humidity bands, erosion
//! bands, continentalness bands and biome tables. Ported here
//! piece by piece (see `docs/worldgen-1.21.11-params.md`).
//!
//! Selection contract: among all parameter points, the biome with
//! the lowest fitness wins; ties keep the first entry. Fitness
//! per axis is the squared distance outside the range (0 inside),
//! offset included (0.0 for every overworld entry).

/// One encoded axis range (`dxx.b`): min/max as `(long)(v * 10000)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub min: i64,
    pub max: i64,
}

fn enc(v: f32) -> i64 {
    // Java `(long)(f * 10000.0f)` — truncation toward zero.
    (v * 10000.0) as i64
}

impl Range {
    pub const fn new(min: i64, max: i64) -> Self {
        Self { min, max }
    }
    fn pt(v: f32) -> Self {
        Self::new(enc(v), enc(v))
    }
    fn span(a: f32, b: f32) -> Self {
        Self::new(enc(a), enc(b))
    }
    fn join(a: Range, b: Range) -> Self {
        Self::new(a.min, b.max)
    }
    /// Distance from an encoded value to this range (0 inside).
    fn dist(self, v: i64) -> i64 {
        if v > self.max {
            v - self.max
        } else {
            (self.min - v).max(0)
        }
    }
}

/// One preset entry (`dxx.d` + biome key).
#[derive(Clone, Copy, Debug)]
pub struct ParamPoint {
    pub temperature: Range,
    pub humidity: Range,
    pub continentalness: Range,
    pub erosion: Range,
    pub depth: Range,
    pub weirdness: Range,
    pub offset: i64,
    pub biome: &'static str,
}

fn fitness(p: &ParamPoint, v: &[i64; 6]) -> i64 {
    let sq = |d: i64| d * d;
    sq(p.temperature.dist(v[0]))
        + sq(p.humidity.dist(v[1]))
        + sq(p.continentalness.dist(v[2]))
        + sq(p.erosion.dist(v[3]))
        + sq(p.depth.dist(v[4]))
        + sq(p.weirdness.dist(v[5]))
        + p.offset * p.offset
}

/// Encodes sampled climate values the way `dxx.f.a(x,y,z)` does:
/// doubles cast to f32, then `(long)(f * 10000)`.
pub fn encode_axes(temp: f64, hum: f64, cont: f64, ero: f64, depth: f64, weird: f64) -> [i64; 6] {
    [
        enc(temp as f32),
        enc(hum as f32),
        enc(cont as f32),
        enc(ero as f32),
        enc(depth as f32),
        enc(weird as f32),
    ]
}

/// The full overworld preset, built once (builder port below).
pub fn preset() -> &'static [ParamPoint] {
    use std::sync::OnceLock;
    static PRESET: OnceLock<Vec<ParamPoint>> = OnceLock::new();
    PRESET.get_or_init(build_preset)
}

fn build_preset() -> Vec<ParamPoint> {
    let b = Builder::new();
    let mut out = Vec::new();
    b.ocean(&mut out);
    b.bands(&mut out);
    b.caves(&mut out);
    out
}

/// Selects the biome for encoded axis values (temp, hum, cont,
/// ero, depth, weird). First entry wins ties.
pub fn select(v: &[i64; 6]) -> &'static str {
    best_with_base(preset(), v, None)
}

fn best_with_base(
    list: &[ParamPoint],
    v: &[i64; 6],
    base: Option<&[i64]>,
) -> &'static str {
    let mut best = i64::MAX;
    let mut biome = "plains";
    for (i, p) in list.iter().enumerate() {
        let f = match base {
            Some(base) => base[i] + p.depth.dist(v[4]).pow(2),
            None => fitness(p, v),
        };
        if f < best {
            best = f;
            biome = p.biome;
        }
    }
    biome
}

/// Per-column fitness bases (all axes except depth): chunk
/// generation reuses one column's climate for every y, so the
/// depth-dependent selection per cell stays exact while only the
/// depth term is recomputed.
pub struct ColumnFitness {
    base: Vec<i64>,
}

impl ColumnFitness {
    pub fn new(temp: f64, hum: f64, cont: f64, ero: f64, weird: f64) -> Self {
        let v = encode_axes(temp, hum, cont, ero, 0.0, weird);
        let base = preset()
            .iter()
            .map(|p| {
                let sq = |d: i64| d * d;
                sq(p.temperature.dist(v[0]))
                    + sq(p.humidity.dist(v[1]))
                    + sq(p.continentalness.dist(v[2]))
                    + sq(p.erosion.dist(v[3]))
                    + sq(p.weirdness.dist(v[5]))
                    + p.offset * p.offset
            })
            .collect();
        Self { base }
    }

    /// Biome at a Java depth-density value for this column.
    pub fn biome_at_depth(&self, depth: f64) -> &'static str {
        let v = encode_axes(0.0, 0.0, 0.0, 0.0, depth, 0.0);
        best_with_base(preset(), &v, Some(&self.base))
    }
}

// ===== Preset builder port (jar class `dye`) =====

type R = Range;

struct Builder {
    o: R,
    p: [R; 5],
    q: R5,
    r: [R; 7],
    s: R,
    t: R,
    u: R,
    v: R,
    w: R,
    x: R,
    yy: R,
    z: R,
    a_big: R,
    b_big: R,
}

type R5 = [R; 5];

const fn rng(a: f32, b: f32) -> R {
    // const-evaluable mirror of enc() for the table literals:
    // (v * 10000.0) as i64 truncates toward zero, same as Java.
    R::new((a * 10000.0) as i64, (b * 10000.0) as i64)
}

impl Builder {
    fn new() -> Self {
        let p = [
            rng(-1.0, -0.45),
            rng(-0.45, -0.15),
            rng(-0.15, 0.2),
            rng(0.2, 0.55),
            rng(0.55, 1.0),
        ];
        let q = [
            rng(-1.0, -0.35),
            rng(-0.35, -0.1),
            rng(-0.1, 0.1),
            rng(0.1, 0.3),
            rng(0.3, 1.0),
        ];
        let r = [
            rng(-1.0, -0.78),
            rng(-0.78, -0.375),
            rng(-0.375, -0.2225),
            rng(-0.2225, 0.05),
            rng(0.05, 0.45),
            rng(0.45, 0.55),
            rng(0.55, 1.0),
        ];
        Self {
            o: rng(-1.0, 1.0),
            p,
            q,
            r,
            s: p[0],
            t: R::join(p[1], p[4]),
            u: rng(-1.2, -1.05),
            v: rng(-1.05, -0.455),
            w: rng(-0.455, -0.19),
            x: rng(-0.19, -0.11),
            yy: rng(-0.11, 0.55),
            z: rng(-0.11, 0.03),
            a_big: rng(0.03, 0.3),
            b_big: rng(0.3, 1.0),
        }
    }

    // -- biome tables (jar field names C..H) --

    fn table_c(&self, row: usize, col: usize) -> &'static str {
        const C: [[&str; 5]; 2] = [
            [
                "deep_frozen_ocean",
                "deep_cold_ocean",
                "deep_ocean",
                "deep_lukewarm_ocean",
                "warm_ocean",
            ],
            [
                "frozen_ocean",
                "cold_ocean",
                "ocean",
                "lukewarm_ocean",
                "warm_ocean",
            ],
        ];
        C[row][col]
    }

    fn table_d(&self, i: usize, j: usize) -> &'static str {
        const D: [[&str; 5]; 5] = [
            ["snowy_plains", "snowy_plains", "snowy_plains", "snowy_taiga", "taiga"],
            ["plains", "plains", "forest", "taiga", "old_growth_spruce_taiga"],
            ["flower_forest", "plains", "forest", "birch_forest", "dark_forest"],
            ["savanna", "savanna", "forest", "jungle", "jungle"],
            ["desert", "desert", "desert", "desert", "desert"],
        ];
        D[i][j]
    }

    fn table_e(&self, i: usize, j: usize) -> Option<&'static str> {
        const E: [[Option<&str>; 5]; 5] = [
            [Some("ice_spikes"), None, Some("snowy_taiga"), None, None],
            [None, None, None, None, Some("old_growth_pine_taiga")],
            [Some("sunflower_plains"), None, None, Some("old_growth_birch_forest"), None],
            [None, None, Some("plains"), Some("sparse_jungle"), Some("bamboo_jungle")],
            [None, None, None, None, None],
        ];
        E[i][j]
    }

    fn table_f(&self, i: usize, j: usize) -> &'static str {
        const F: [[&str; 5]; 5] = [
            ["snowy_plains", "snowy_plains", "snowy_plains", "snowy_taiga", "snowy_taiga"],
            ["meadow", "meadow", "forest", "taiga", "old_growth_spruce_taiga"],
            ["meadow", "meadow", "meadow", "meadow", "pale_garden"],
            [
                "savanna_plateau",
                "savanna_plateau",
                "forest",
                "forest",
                "jungle",
            ],
            ["badlands", "badlands", "badlands", "wooded_badlands", "wooded_badlands"],
        ];
        F[i][j]
    }

    fn table_g(&self, i: usize, j: usize) -> Option<&'static str> {
        const G: [[Option<&str>; 5]; 5] = [
            [Some("ice_spikes"), None, None, None, None],
            [Some("cherry_grove"), None, Some("meadow"), Some("meadow"), Some("old_growth_pine_taiga")],
            [Some("cherry_grove"), Some("cherry_grove"), Some("forest"), Some("birch_forest"), None],
            [None, None, None, None, None],
            [Some("eroded_badlands"), Some("eroded_badlands"), None, None, None],
        ];
        G[i][j]
    }

    fn table_h(&self, i: usize, j: usize) -> Option<&'static str> {
        const H: [[Option<&str>; 5]; 5] = [
            [
                Some("windswept_gravelly_hills"),
                Some("windswept_gravelly_hills"),
                Some("windswept_hills"),
                Some("windswept_forest"),
                Some("windswept_forest"),
            ],
            [
                Some("windswept_gravelly_hills"),
                Some("windswept_gravelly_hills"),
                Some("windswept_hills"),
                Some("windswept_forest"),
                Some("windswept_forest"),
            ],
            [
                Some("windswept_hills"),
                Some("windswept_hills"),
                Some("windswept_hills"),
                Some("windswept_forest"),
                Some("windswept_forest"),
            ],
            [None, None, None, None, None],
            [None, None, None, None, None],
        ];
        H[i][j]
    }

    // -- pick helpers (jar method names in comments) --

    /// `a(i, j, contBand)`: weirdness>=0 overrides from E over D.
    fn pick_a(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        if cont_max < 0 {
            return self.table_d(i, j);
        }
        self.table_e(i, j).unwrap_or_else(|| self.table_d(i, j))
    }

    /// `a(i)` single-index beach/desert picker.
    fn pick_beach_idx(&self, i: usize) -> &'static str {
        if i == 0 {
            "snowy_beach"
        } else if i == 4 {
            "desert"
        } else {
            "beach"
        }
    }

    /// `a(i, contBand)`: badlands picker by temperature index.
    fn pick_badlands_idx(&self, i: usize, cont_max: i64) -> &'static str {
        if i < 2 {
            if cont_max < 0 {
                "badlands"
            } else {
                "eroded_badlands"
            }
        } else if i < 3 {
            "badlands"
        } else {
            "wooded_badlands"
        }
    }

    /// `b(i, j, cont)`: row 4 delegates to the badlands picker.
    fn pick_b(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        if i == 4 {
            self.pick_badlands_idx(j, cont_max)
        } else {
            self.pick_a(i, j, cont_max)
        }
    }

    /// `c(i, j, cont)`: row 0 delegates to g().
    fn pick_c(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        if i == 0 {
            self.pick_g(i, j, cont_max)
        } else {
            self.pick_b(i, j, cont_max)
        }
    }

    /// `a(i, j, cont, fallback)`: windswept_savanna override.
    fn pick_a2(&self, i: usize, j: usize, cont_max: i64, fallback: &'static str) -> &'static str {
        if i > 1 && j < 4 && cont_max >= 0 {
            "windswept_savanna"
        } else {
            fallback
        }
    }

    /// `d(i, j, cont)`: beach picker wrapped by a2.
    fn pick_d(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        let tmp = if cont_max >= 0 {
            self.pick_a(i, j, cont_max)
        } else {
            self.pick_beach_idx(i)
        };
        self.pick_a2(i, j, cont_max, tmp)
    }

    /// `e(i, j, cont)`: F table with G overrides at weirdness>=0.
    fn pick_e(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        if cont_max >= 0 {
            if let Some(b) = self.table_g(i, j) {
                return b;
            }
        }
        self.table_f(i, j)
    }

    /// `f(i, j, cont)`: peaks by temperature row, badlands at row 4.
    fn pick_f(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        if i <= 2 {
            if cont_max < 0 {
                "jagged_peaks"
            } else {
                "frozen_peaks"
            }
        } else if i == 3 {
            "stony_peaks"
        } else {
            self.pick_badlands_idx(j, cont_max)
        }
    }

    /// `g(i, j, cont)`: snowy slopes / grove / e() by row and column.
    fn pick_g(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        if i >= 3 {
            return self.pick_e(i, j, cont_max);
        }
        if j <= 1 {
            "snowy_slopes"
        } else {
            "grove"
        }
    }

    /// `h(i, j, cont)`: windswept table H over a().
    fn pick_h(&self, i: usize, j: usize, cont_max: i64) -> &'static str {
        self.table_h(i, j)
            .unwrap_or_else(|| self.pick_a(i, j, cont_max))
    }

    // -- emit helpers --

    /// `a(consumer, t, h, c, e, w, off, biome)`: depth points 0 and 1.
    fn emit_surface(
        &self,
        out: &mut Vec<ParamPoint>,
        t: R,
        h: R,
        c: R,
        e: R,
        w: R,
        biome: &'static str,
    ) {
        for depth in [R::pt(0.0), R::pt(1.0)] {
            out.push(ParamPoint {
                temperature: t,
                humidity: h,
                continentalness: c,
                erosion: e,
                depth,
                weirdness: w,
                offset: 0,
                biome,
            });
        }
    }

    /// `b(...)`: single entry, depth [0.2, 0.9] (caves).
    fn emit_cave_band(
        &self,
        out: &mut Vec<ParamPoint>,
        t: R,
        h: R,
        c: R,
        e: R,
        w: R,
        biome: &'static str,
    ) {
        out.push(ParamPoint {
            temperature: t,
            humidity: h,
            continentalness: c,
            erosion: e,
            depth: R::span(0.2, 0.9),
            weirdness: w,
            offset: 0,
            biome,
        });
    }

    /// `c(...)`: single entry, depth point 1.1 (deep dark).
    fn emit_deep(
        &self,
        out: &mut Vec<ParamPoint>,
        t: R,
        h: R,
        c: R,
        e: R,
        w: R,
        biome: &'static str,
    ) {
        out.push(ParamPoint {
            temperature: t,
            humidity: h,
            continentalness: c,
            erosion: e,
            depth: R::pt(1.1),
            weirdness: w,
            offset: 0,
            biome,
        });
    }

    // -- build phases --

    /// `c(consumer)`: mushroom fields + ocean bands.
    fn ocean(&self, out: &mut Vec<ParamPoint>) {
        self.emit_surface(out, self.o, self.o, self.u, self.o, self.o, "mushroom_fields");
        for i in 0..5 {
            self.emit_surface(out, self.p[i], self.o, self.v, self.o, self.o, self.table_c(0, i));
            self.emit_surface(out, self.p[i], self.o, self.w, self.o, self.o, self.table_c(1, i));
        }
    }

    /// `d(consumer)`: the 13 continentalness bands.
    fn bands(&self, out: &mut Vec<ParamPoint>) {
        let bands: [(R, u8); 13] = [
            (rng(-1.0, -0.93333334), b'c'),
            (rng(-0.93333334, -0.7666667), b'b'),
            (rng(-0.7666667, -0.56666666), b'a'),
            (rng(-0.56666666, -0.4), b'b'),
            (rng(-0.4, -0.26666668), b'c'),
            (rng(-0.26666668, -0.05), b'd'),
            (rng(-0.05, 0.05), b'e'),
            (rng(0.05, 0.26666668), b'd'),
            (rng(0.26666668, 0.4), b'c'),
            (rng(0.4, 0.56666666), b'b'),
            (rng(0.56666666, 0.7666667), b'a'),
            (rng(0.7666667, 0.93333334), b'b'),
            (rng(0.93333334, 1.0), b'c'),
        ];
        for (band, kind) in bands {
            match kind {
                b'a' => self.build_a(out, band),
                b'b' => self.build_b(out, band),
                b'c' => self.build_c(out, band),
                b'd' => self.build_d(out, band),
                _ => self.build_e(out, band),
            }
        }
    }

    /// Shared shore/swamp prologue of build_c/build_d.
    fn shore_swamp(&self, out: &mut Vec<ParamPoint>, cont: R) {
        let cm = cont.max;
        self.emit_surface(
            out,
            self.o,
            self.o,
            self.x,
            R::join(self.r[0], self.r[2]),
            cont,
            "stony_shore",
        );
        let _ = cm;
        self.emit_surface(
            out,
            R::join(self.p[1], self.p[2]),
            self.o,
            R::join(self.z, self.b_big),
            self.r[6],
            cont,
            "swamp",
        );
        self.emit_surface(
            out,
            R::join(self.p[3], self.p[4]),
            self.o,
            R::join(self.z, self.b_big),
            self.r[6],
            cont,
            "mangrove_swamp",
        );
    }

    fn build_a(&self, out: &mut Vec<ParamPoint>, cont: R) {
        let cm = cont.max;
        for i in 0..5 {
            for j in 0..5 {
                let (t, h) = (self.p[i], self.q[j]);
                let p6 = self.pick_a(i, j, cm);
                let p7 = self.pick_b(i, j, cm);
                let p8 = self.pick_c(i, j, cm);
                let p9 = self.pick_e(i, j, cm);
                let p10 = self.pick_h(i, j, cm);
                let p11 = self.pick_a2(i, j, cm, p10);
                let p12 = self.pick_f(i, j, cm);
                let xb = R::join(self.x, self.b_big);
                let xz = R::join(self.x, self.z);
                let ab = R::join(self.a_big, self.b_big);
                let r23 = R::join(self.r[2], self.r[3]);
                self.emit_surface(out, t, h, xb, self.r[0], cont, p12);
                self.emit_surface(out, t, h, xz, self.r[1], cont, p8);
                self.emit_surface(out, t, h, ab, self.r[1], cont, p12);
                self.emit_surface(out, t, h, xz, r23, cont, p6);
                self.emit_surface(out, t, h, ab, self.r[2], cont, p9);
                self.emit_surface(out, t, h, self.a_big, self.r[3], cont, p7);
                self.emit_surface(out, t, h, self.b_big, self.r[3], cont, p9);
                self.emit_surface(out, t, h, xb, self.r[4], cont, p6);
                self.emit_surface(out, t, h, xz, self.r[5], cont, p11);
                self.emit_surface(out, t, h, ab, self.r[5], cont, p10);
                self.emit_surface(out, t, h, xb, self.r[6], cont, p6);
            }
        }
    }

    fn build_b(&self, out: &mut Vec<ParamPoint>, cont: R) {
        let cm = cont.max;
        for i in 0..5 {
            for j in 0..5 {
                let (t, h) = (self.p[i], self.q[j]);
                let p6 = self.pick_a(i, j, cm);
                let p7 = self.pick_b(i, j, cm);
                let p8 = self.pick_c(i, j, cm);
                let p9 = self.pick_e(i, j, cm);
                let p10 = self.pick_h(i, j, cm);
                let p11 = self.pick_a2(i, j, cm, p6);
                let p12 = self.pick_g(i, j, cm);
                let p13 = self.pick_f(i, j, cm);
                let xb = R::join(self.x, self.b_big);
                let xz = R::join(self.x, self.z);
                let ab = R::join(self.a_big, self.b_big);
                let r01 = R::join(self.r[0], self.r[1]);
                let r23 = R::join(self.r[2], self.r[3]);
                self.emit_surface(out, t, h, self.x, r01, cont, p6);
                self.emit_surface(out, t, h, self.z, self.r[0], cont, p12);
                self.emit_surface(out, t, h, ab, self.r[0], cont, p13);
                self.emit_surface(out, t, h, self.z, self.r[1], cont, p8);
                self.emit_surface(out, t, h, ab, self.r[1], cont, p12);
                self.emit_surface(out, t, h, xz, r23, cont, p6);
                self.emit_surface(out, t, h, ab, self.r[2], cont, p9);
                self.emit_surface(out, t, h, self.a_big, self.r[3], cont, p7);
                self.emit_surface(out, t, h, self.b_big, self.r[3], cont, p9);
                self.emit_surface(out, t, h, xb, self.r[4], cont, p6);
                self.emit_surface(out, t, h, xz, self.r[5], cont, p11);
                self.emit_surface(out, t, h, ab, self.r[5], cont, p10);
                self.emit_surface(out, t, h, xb, self.r[6], cont, p6);
            }
        }
    }

    fn build_c(&self, out: &mut Vec<ParamPoint>, cont: R) {
        let cm = cont.max;
        self.shore_swamp(out, cont);
        for i in 0..5 {
            for j in 0..5 {
                let (t, h) = (self.p[i], self.q[j]);
                let p6 = self.pick_a(i, j, cm);
                let p7 = self.pick_b(i, j, cm);
                let p8 = self.pick_c(i, j, cm);
                let p9 = self.pick_h(i, j, cm);
                let p10 = self.pick_e(i, j, cm);
                let p11 = self.pick_beach_idx(i);
                let p12 = self.pick_a2(i, j, cm, p6);
                let p13 = self.pick_d(i, j, cm);
                let p14 = self.pick_g(i, j, cm);
                let zb = R::join(self.z, self.b_big);
                let za = R::join(self.z, self.a_big);
                let ab = R::join(self.a_big, self.b_big);
                let xz = R::join(self.x, self.z);
                self.emit_surface(out, t, h, zb, self.r[0], cont, p14);
                self.emit_surface(out, t, h, za, self.r[1], cont, p8);
                self.emit_surface(
                    out,
                    t,
                    h,
                    self.b_big,
                    self.r[1],
                    cont,
                    if i == 0 { p14 } else { p10 },
                );
                self.emit_surface(out, t, h, self.z, self.r[2], cont, p6);
                self.emit_surface(out, t, h, self.a_big, self.r[2], cont, p7);
                self.emit_surface(out, t, h, self.b_big, self.r[2], cont, p10);
                self.emit_surface(out, t, h, xz, self.r[3], cont, p6);
                self.emit_surface(out, t, h, ab, self.r[3], cont, p7);
                if cm < 0 {
                    self.emit_surface(out, t, h, self.x, self.r[4], cont, p11);
                    self.emit_surface(out, t, h, zb, self.r[4], cont, p6);
                } else {
                    self.emit_surface(out, t, h, R::join(self.x, self.b_big), self.r[4], cont, p6);
                }
                self.emit_surface(out, t, h, self.x, self.r[5], cont, p13);
                self.emit_surface(out, t, h, self.z, self.r[5], cont, p12);
                self.emit_surface(out, t, h, ab, self.r[5], cont, p9);
                if cm < 0 {
                    self.emit_surface(out, t, h, self.x, self.r[6], cont, p11);
                } else {
                    self.emit_surface(out, t, h, self.x, self.r[6], cont, p6);
                }
                if i == 0 {
                    self.emit_surface(out, t, h, zb, self.r[6], cont, p6);
                }
            }
        }
    }

    fn build_d(&self, out: &mut Vec<ParamPoint>, cont: R) {
        let cm = cont.max;
        self.shore_swamp(out, cont);
        for i in 0..5 {
            for j in 0..5 {
                let (t, h) = (self.p[i], self.q[j]);
                let p6 = self.pick_a(i, j, cm);
                let p7 = self.pick_b(i, j, cm);
                let p8 = self.pick_c(i, j, cm);
                let p9 = self.pick_beach_idx(i);
                let p10 = self.pick_a2(i, j, cm, p6);
                let p11 = self.pick_d(i, j, cm);
                let zb = R::join(self.z, self.b_big);
                let ab = R::join(self.a_big, self.b_big);
                let r01 = R::join(self.r[0], self.r[1]);
                let r23 = R::join(self.r[2], self.r[3]);
                let r34 = R::join(self.r[3], self.r[4]);
                self.emit_surface(out, t, h, self.z, r01, cont, p7);
                self.emit_surface(out, t, h, ab, r01, cont, p8);
                self.emit_surface(out, t, h, self.z, r23, cont, p6);
                self.emit_surface(out, t, h, ab, r23, cont, p7);
                self.emit_surface(out, t, h, self.x, r34, cont, p9);
                self.emit_surface(out, t, h, zb, self.r[4], cont, p6);
                self.emit_surface(out, t, h, self.x, self.r[5], cont, p11);
                self.emit_surface(out, t, h, self.z, self.r[5], cont, p10);
                self.emit_surface(out, t, h, ab, self.r[5], cont, p6);
                self.emit_surface(out, t, h, self.x, self.r[6], cont, p9);
                if i == 0 {
                    self.emit_surface(out, t, h, zb, self.r[6], cont, p6);
                }
            }
        }
    }

    fn build_e(&self, out: &mut Vec<ParamPoint>, cont: R) {
        let cm = cont.max;
        let (s, t) = (self.s, self.t);
        let r01 = R::join(self.r[0], self.r[1]);
        let r25 = R::join(self.r[2], self.r[5]);
        let xb = R::join(self.x, self.b_big);
        let yb = R::join(self.yy, self.b_big);
        let river_or_shore = if cm < 0 { "stony_shore" } else { "frozen_river" };
        let river_or_shore2 = if cm < 0 { "stony_shore" } else { "river" };
        self.emit_surface(out, s, self.o, self.x, r01, cont, river_or_shore);
        self.emit_surface(out, t, self.o, self.x, r01, cont, river_or_shore2);
        self.emit_surface(out, s, self.o, self.z, r01, cont, "frozen_river");
        self.emit_surface(out, t, self.o, self.z, r01, cont, "river");
        self.emit_surface(out, s, self.o, xb, r25, cont, "frozen_river");
        self.emit_surface(out, t, self.o, xb, r25, cont, "river");
        self.emit_surface(out, s, self.o, self.x, self.r[6], cont, "frozen_river");
        self.emit_surface(out, t, self.o, self.x, self.r[6], cont, "river");
        self.emit_surface(out, R::join(self.p[1], self.p[2]), self.o, yb, self.r[6], cont, "swamp");
        self.emit_surface(out, R::join(self.p[3], self.p[4]), self.o, yb, self.r[6], cont, "mangrove_swamp");
        self.emit_surface(out, s, self.o, yb, self.r[6], cont, "frozen_river");
        for i in 0..5 {
            for j in 0..5 {
                let p6 = self.pick_b(i, j, cm);
                self.emit_surface(
                    out,
                    self.p[i],
                    self.q[j],
                    self.a_big,
                    r01,
                    cont,
                    p6,
                );
            }
        }
    }

    /// `e(consumer)`: underground cave biomes.
    fn caves(&self, out: &mut Vec<ParamPoint>) {
        self.emit_cave_band(out, self.o, self.o, rng(0.8, 1.0), self.o, self.o, "dripstone_caves");
        self.emit_cave_band(out, self.o, rng(0.7, 1.0), self.o, self.o, self.o, "lush_caves");
        self.emit_deep(
            out,
            self.o,
            self.o,
            self.o,
            R::join(self.r[0], self.r[1]),
            self.o,
            "deep_dark",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(t: f64, h: f64, c: f64, e: f64, d: f64, w: f64) -> &'static str {
        select(&encode_axes(t, h, c, e, d, w))
    }

    #[test]
    fn preset_size_is_sane() {
        // Ocean phase + 13 bands of 5x5 picks + rivers + 3 cave
        // entries: thousands of points, built once.
        let n = preset().len();
        assert!(n > 1000, "preset entries: {n}");
        assert!(preset().iter().any(|p| p.biome == "deep_dark"));
        assert!(preset().iter().any(|p| p.biome == "lush_caves"));
        assert!(preset().iter().any(|p| p.biome == "dripstone_caves"));
        assert!(preset().iter().any(|p| p.biome == "mushroom_fields"));
    }

    #[test]
    fn mushroom_fields_at_far_negative_continent() {
        // u band [-1.2,-1.05], any temp/hum/ero, surface depth.
        assert_eq!(pick(0.0, 0.0, -1.1, 0.0, 0.0, 0.0), "mushroom_fields");
    }

    #[test]
    fn deep_ocean_bands_by_temperature() {
        // v band [-1.05,-0.455]: coldest temp -> deep_frozen_ocean,
        // warmest -> warm_ocean side of the C table.
        assert_eq!(pick(-0.8, 0.0, -0.7, 0.0, 0.0, 0.0), "deep_frozen_ocean");
        assert_eq!(pick(0.8, 0.0, -0.7, 0.0, 0.0, 0.0), "warm_ocean");
        // w band [-0.455,-0.19] mid temps -> ocean / lukewarm.
        assert_eq!(pick(-0.1, 0.0, -0.3, 0.0, 0.0, 0.0), "ocean");
    }

    #[test]
    fn inland_defaults_mid_band() {
        // Mid inland continent, mid temp/hum, mid erosion, weird<0:
        // D-table forest/plains region.
        let b = pick(0.0, 0.0, 0.15, 0.0, 0.0, -0.5);
        assert!(
            ["forest", "plains", "flower_forest", "birch_forest"].contains(&b),
            "unexpected inland biome {b}"
        );
    }

    #[test]
    fn deep_dark_wins_deep_with_low_erosion() {
        // depth point 1.1, erosion in r[0..1] = [-1,-0.375].
        assert_eq!(pick(0.0, 0.0, 0.0, -0.9, 1.1, 0.0), "deep_dark");
        assert_eq!(pick(0.5, -0.5, 0.8, -0.6, 1.15, 0.3), "deep_dark");
    }

    #[test]
    fn lush_caves_win_mid_depth_humid() {
        // humidity [0.7,1], depth [0.2,0.9].
        assert_eq!(pick(0.0, 0.85, 0.0, 0.0, 0.5, 0.0), "lush_caves");
    }

    #[test]
    fn dripstone_wins_far_inland_mid_depth() {
        // continent [0.8,1], depth [0.2,0.9], not deep-dark erosion.
        assert_eq!(pick(0.0, 0.0, 0.9, 0.0, 0.5, 0.0), "dripstone_caves");
    }

    #[test]
    fn column_fitness_matches_direct_select() {
        let cf = ColumnFitness::new(0.2, -0.3, 0.1, -0.5, 0.4);
        for depth in [-0.5, 0.0, 0.5, 1.0, 1.1, 1.4] {
            assert_eq!(
                cf.biome_at_depth(depth),
                pick(0.2, -0.3, 0.1, -0.5, depth, 0.4),
                "depth {depth}"
            );
        }
    }

    #[test]
    fn selection_is_deterministic() {
        let a = pick(0.31, -0.77, 0.42, 0.13, 0.0, -0.21);
        let b = pick(0.31, -0.77, 0.42, 0.13, 0.0, -0.21);
        assert_eq!(a, b);
        assert!(!a.is_empty());
    }
}
