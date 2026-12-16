//! NoiseBasedAquifer block override (beta.6.1) — jar `euc$c`
//! transcribed from the 1.21.11 client jar via CFR. Applied as a
//! post-density mapper (jar `euu` constructor): cells whose final
//! density is non-positive may be overridden with water/lava from
//! the nearest aquifer centers; solid cells are never touched.
//! Stream note: the four aquifer noise fields are appended after
//! `blended` in `DensityFields` (jar binding order unverified), so
//! aquifer noise permutations may differ from the jar for a given
//! seed; the positional-random center stream (MD5 "aquifer" fork
//! of the world seed) is jar-exact.
use crate::block::Block;
use crate::density::{DensityFields, DensityNode};
use crate::density_data;
use crate::rng::{PositionalFactory, Seed128bit, Xoroshiro128PlusPlus};
use std::collections::HashMap;
use std::sync::Mutex;

pub const SEA_LEVEL_JAVA: i32 = 63;
const MIN_Y_JAVA: i32 = -64;

/// Jar `euc$b` FluidStatus record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FluidStatus {
    level: i32,
    lava: bool,
}

impl FluidStatus {
    fn block_at(self, y: i32) -> Block {
        if y < self.level {
            if self.lava {
                Block::Lava
            } else {
                Block::Water
            }
        } else {
            Block::Air
        }
    }
}

const BASE: FluidStatus = FluidStatus {
    level: SEA_LEVEL_JAVA,
    lava: false,
};

/// Neighbor sample offsets (`euc$c.O`, in 16-block units).
const OFFSETS: [(i32, i32); 13] = [
    (0, 0),
    (-2, -1),
    (-1, -1),
    (0, -1),
    (1, -1),
    (-3, 0),
    (-2, 0),
    (-1, 0),
    (1, 0),
    (-2, 1),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// `bgj.a(v, inMin, inMax, outMin, outMax)` clampedMap.
fn clamped_map(v: f64, in_min: f64, in_max: f64, out_min: f64, out_max: f64) -> f64 {
    let t = ((v - in_min) / (in_max - in_min)).clamp(0.0, 1.0);
    out_min + t * (out_max - out_min)
}

/// `bgj.b(v, inMin, inMax, outMin, outMax)` mappedValue (unclamped t).
fn mapped(v: f64, in_min: f64, in_max: f64, out_min: f64, out_max: f64) -> f64 {
    let t = (v - in_min) / (in_max - in_min);
    out_min + t * (out_max - out_min)
}

fn fade_of(d_small: i32, d_big: i32) -> f64 {
    1.0 - (d_big - d_small) as f64 / 25.0
}

/// fade threshold `m = a(10, 12)` = 1 - 2/25.
const FADE_M: f64 = 0.92;

pub struct AquiferSampler {
    factory: PositionalFactory,
    ore_factory: PositionalFactory,
    centers: Mutex<HashMap<(i32, i32, i32), (i32, i32, i32)>>,
    statuses: Mutex<HashMap<(i32, i32, i32), FluidStatus>>,
}

impl AquiferSampler {
    /// Root factory chain (jar `eve`): seed128 from the legacy seed,
    /// draw the positional factory pair, fork by MD5("aquifer"),
    /// draw the aquifer factory pair again.
    pub fn new(world_seed: i64) -> Self {
        let seed128 = Seed128bit::from_legacy_seed(world_seed);
        let mut root = Xoroshiro128PlusPlus::new(seed128);
        let root_factory = root.positional_factory();
        let mut named = root_factory.fork_named("minecraft:aquifer");
        let factory = named.positional_factory();
        let ore_factory = root_factory.fork_named("minecraft:ore").positional_factory();
        Self {
            factory,
            ore_factory,
            centers: Mutex::new(HashMap::new()),
            statuses: Mutex::new(HashMap::new()),
        }
    }

    /// Per-chunk top bound `I` (jar ctor): from the max preliminary
    /// surface height over the rect (+8 margin, +20, cell-12 grid).
    pub fn top_bound(&self, fields: &DensityFields, x0: i32, z0: i32, x1: i32, z1: i32) -> i32 {
        let mut m = i32::MIN;
        let mut x = x0;
        while x <= x1 {
            let mut z = z0;
            while z <= z1 {
                m = m.max(fields.preliminary_height(x, z));
                z += 8;
            }
            x += 8;
        }
        let v13 = (m + 8 + 12).div_euclid(12) + 1;
        v13 * 12 + 10
    }

    fn center_of(&self, cx: i32, cy: i32, cz: i32) -> (i32, i32, i32) {
        let key = (cx, cy, cz);
        if let Some(c) = self.centers.lock().unwrap().get(&key) {
            return *c;
        }
        let mut rng = self.factory.fork_position(cx, cy, cz);
        let c = (
            cx * 16 + rng.next_int_bound(10),
            cy * 12 + rng.next_int_bound(9),
            cz * 16 + rng.next_int_bound(10),
        );
        self.centers.lock().unwrap().insert(key, c);
        c
    }

    fn status_of(&self, fields: &DensityFields, center: (i32, i32, i32)) -> FluidStatus {
        if let Some(s) = self.statuses.lock().unwrap().get(&center) {
            return *s;
        }
        let s = self.compute_status(fields, center);
        self.statuses.lock().unwrap().insert(center, s);
        s
    }

    fn compute_status(&self, f: &DensityFields, center: (i32, i32, i32)) -> FluidStatus {
        let (cx, cy, cz) = center;
        let mut min_surf = i32::MAX;
        let mut has_above = false;
        for &(ox, oz) in &OFFSETS {
            let nx = cx + ox * 16;
            let nz = cz + oz * 16;
            let surf = f.preliminary_height(nx, nz);
            let top = surf + 8;
            let is_center = ox == 0 && oz == 0;
            if is_center && cy - 12 > top {
                return BASE;
            }
            let above = cy + 12 > top;
            // Neighbor status is the settings base (63, water):
            // block_at(top) is air iff top >= 63.
            if (above || is_center) && top < SEA_LEVEL_JAVA {
                if is_center {
                    has_above = true;
                }
                if above {
                    return BASE;
                }
            }
            min_surf = min_surf.min(surf);
        }
        let level = self.fluid_level(f, cx, cy, cz, min_surf, has_above);
        let lava = self.lava_check(f, cx, cy, cz, level);
        FluidStatus { level, lava }
    }

    fn fluid_level(
        &self,
        f: &DensityFields,
        x: i32,
        y: i32,
        z: i32,
        min_surf: i32,
        has_above: bool,
    ) -> i32 {
        // `dye.a(erosion, depth, pos)`: bytecode-confirmed to take the
        // dry branch (both compare values = -1.0 -> level = MIN_Y).
        let ocean = f.eval(&DensityNode::Ref("erosion"), x as f64, y as f64, z as f64) < -0.225
            && f.eval(&DensityNode::Ref("depth"), x as f64, y as f64, z as f64) > 0.9;
        if ocean {
            return MIN_Y_JAVA;
        }
        let dist = (min_surf + 8 - y) as f64;
        let depth_factor = if has_above {
            clamped_map(dist, 0.0, 64.0, 1.0, 0.0)
        } else {
            0.0
        };
        let frost = f.eval(&density_data::AQUIFER_FLOODEDNESS, x as f64, y as f64, z as f64);
        let c12 = frost.clamp(-1.0, 1.0);
        let t13 = mapped(depth_factor, 1.0, 0.0, -0.3, 0.8);
        let t14 = mapped(depth_factor, 1.0, 0.0, -0.8, 0.4);
        let f15 = c12 - t14;
        let f16 = c12 - t13;
        if f16 > 0.0 {
            SEA_LEVEL_JAVA
        } else if f15 > 0.0 {
            self.spread_level(f, x, y, z, min_surf)
        } else {
            MIN_Y_JAVA
        }
    }

    fn spread_level(&self, f: &DensityFields, x: i32, y: i32, z: i32, min_surf: i32) -> i32 {
        let cellx = x.div_euclid(16);
        let celly = y.div_euclid(40);
        let cellz = z.div_euclid(16);
        let centre = celly * 40 + 20;
        let sv = f.eval(
            &density_data::AQUIFER_SPREAD,
            cellx as f64,
            celly as f64,
            cellz as f64,
        ) * 10.0;
        let off = ((sv / 3.0).floor() * 3.0) as i32;
        min_surf.min(centre + off)
    }

    fn lava_check(&self, f: &DensityFields, x: i32, y: i32, z: i32, level: i32) -> bool {
        if level <= -10 && level != MIN_Y_JAVA {
            let lv = f.eval(
                &density_data::AQUIFER_LAVA,
                x.div_euclid(64) as f64,
                y.div_euclid(40) as f64,
                z.div_euclid(64) as f64,
            );
            if lv.abs() > 0.3 {
                return true;
            }
        }
        false
    }

    /// Barrier-blend term (`euc$c.a(pos, barrierCache, sA, sB)`):
    /// 2·(barrier + slope), or 2.0 across a lava/water boundary.
    fn blend(
        &self,
        f: &DensityFields,
        x: i32,
        y: i32,
        z: i32,
        barrier_cache: &mut Option<f64>,
        sa: FluidStatus,
        sb: FluidStatus,
    ) -> f64 {
        let (ba, bb) = (sa.block_at(y), sb.block_at(y));
        if (ba == Block::Lava && bb == Block::Water) || (ba == Block::Water && bb == Block::Lava) {
            return 2.0;
        }
        let dl = (sa.level - sb.level).abs();
        if dl == 0 {
            return 0.0;
        }
        let mid = 0.5 * (sa.level + sb.level) as f64;
        let rel = y as f64 + 0.5 - mid;
        let half = dl as f64 / 2.0;
        let t = half - rel.abs();
        let slope = if rel > 0.0 {
            if t > 0.0 {
                t / 1.5
            } else {
                t / 2.5
            }
        } else if 3.0 + t > 0.0 {
            (3.0 + t) / 3.0
        } else {
            (3.0 + t) / 10.0
        };
        let term = if (-2.0..=2.0).contains(&slope) {
            *barrier_cache.get_or_insert_with(|| {
                f.eval(&density_data::AQUIFER_BARRIER, x as f64, y as f64, z as f64)
            })
        } else {
            0.0
        };
        2.0 * (term + slope)
    }

    /// Jar `euc$c.a(pos, density)`: the aquifer override for one cell
    /// (Java Y), or `None` to keep the density-decided block.
    pub fn aquifer_block(
        &self,
        f: &DensityFields,
        x: i32,
        y: i32,
        z: i32,
        density: f64,
        top_i: i32,
    ) -> Option<Block> {
        if density > 0.0 {
            return None;
        }
        if y > top_i {
            let b = BASE.block_at(y);
            return if b == Block::Air { None } else { Some(b) };
        }
        let cellx = (x - 5) >> 4;
        let celly = (y + 1).div_euclid(12);
        let cellz = (z - 5) >> 4;
        // Four nearest aquifer centers (jar insertion ladder).
        let mut dists = [i32::MAX; 4];
        let mut cells = [(0, 0, 0); 4];
        for dx in 0..=1 {
            for dy in -1..=1 {
                for dz in 0..=1 {
                    let cell = (cellx + dx, celly + dy, cellz + dz);
                    let c = self.center_of(cell.0, cell.1, cell.2);
                    let d = (c.0 - x) * (c.0 - x) + (c.1 - y) * (c.1 - y) + (c.2 - z) * (c.2 - z);
                    // Ladder: shift smaller distances down (jar order).
                    if dists[3] < d {
                        continue;
                    }
                    if dists[0] >= d {
                        dists = [d, dists[0], dists[1], dists[2]];
                        cells = [cell, cells[0], cells[1], cells[2]];
                    } else if dists[1] >= d {
                        dists = [dists[0], d, dists[1], dists[2]];
                        cells = [cells[0], cell, cells[1], cells[2]];
                    } else if dists[2] >= d {
                        dists = [dists[0], dists[1], d, dists[2]];
                        cells = [cells[0], cells[1], cell, cells[2]];
                    } else {
                        dists[3] = d;
                        cells[3] = cell;
                    }
                }
            }
        }
        let center = |cell: (i32, i32, i32)| self.center_of(cell.0, cell.1, cell.2);
        let s1 = self.status_of(f, center(cells[0]));
        let fade = fade_of(dists[0], dists[1]);
        let block = s1.block_at(y);
        if fade <= 0.0 {
            return if block == Block::Air { None } else { Some(block) };
        }
        // (Jar's water-over-lava check queries the settings base at
        // y-1, which is never lava — dead branch, omitted.)
        let mut barrier_cache: Option<f64> = None;
        let s2 = self.status_of(f, center(cells[1]));
        if density + fade * self.blend(f, x, y, z, &mut barrier_cache, s1, s2) > 0.0 {
            return None;
        }
        let s3 = self.status_of(f, center(cells[2]));
        let fade2 = fade_of(dists[0], dists[2]);
        if fade2 > 0.0
            && density + fade * fade2 * self.blend(f, x, y, z, &mut barrier_cache, s1, s3) > 0.0
        {
            return None;
        }
        let fade3 = fade_of(dists[1], dists[2]);
        if fade3 > 0.0
            && density + fade * fade3 * self.blend(f, x, y, z, &mut barrier_cache, s2, s3) > 0.0
        {
            return None;
        }
        if block == Block::Air {
            None
        } else {
            Some(block)
        }
    }

    /// Ore-vein override (beta.6.3, jar `eva.a`): toggle sign picks
    /// the copper/granite vein (y 0..50) or the iron/tuff vein
    /// (y -60..-8); ridged shape + gap + positional roll decide.
    pub fn ore_vein_block(&self, f: &DensityFields, x: i32, y: i32, z: i32) -> Option<Block> {
        let toggle = f.eval(&density_data::VEIN_TOGGLE, x as f64, y as f64, z as f64);
        let (common, rare, filler, ymin, ymax) = if toggle > 0.0 {
            (Block::CopperOre, Block::RawCopperBlock, Block::Granite, 0, 50)
        } else {
            (Block::DeepslateIronOre, Block::RawIronBlock, Block::Tuff, -60, -8)
        };
        let d_top = ymax - y;
        let d_bot = y - ymin;
        if d_bot < 0 || d_top < 0 {
            return None;
        }
        let fade = clamped_map(d_top.min(d_bot) as f64, 0.0, 20.0, -0.2, 0.0);
        if toggle.abs() + fade < 0.4 {
            return None;
        }
        let mut rng = self.ore_factory.fork_position(x, y, z);
        if rng.next_float() > 0.7 {
            return None;
        }
        if f.eval(&density_data::VEIN_RIDGED, x as f64, y as f64, z as f64) >= 0.0 {
            return None;
        }
        let thr = clamped_map(toggle.abs(), 0.4, 0.6, 0.1, 0.3);
        let r2 = rng.next_float() as f64;
        if r2 < thr && f.eval(&density_data::VEIN_GAP, x as f64, y as f64, z as f64) > -0.3 {
            return Some(if (rng.next_float() as f64) < 0.02 { rare } else { common });
        }
        Some(filler)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_is_deterministic_and_centers_in_cell() {
        let s = AquiferSampler::new(1337);
        let c1 = s.center_of(3, -2, 5);
        let c2 = s.center_of(3, -2, 5);
        assert_eq!(c1, c2);
        assert!((3 * 16..3 * 16 + 10).contains(&c1.0), "x in cell: {c1:?}");
        assert!((-2 * 12..-2 * 12 + 9).contains(&c1.1), "y in cell: {c1:?}");
        assert!((5 * 16..5 * 16 + 10).contains(&c1.2), "z in cell: {c1:?}");
    }

    #[test]
    fn ore_veins_appear_in_both_bands() {
        let fields = DensityFields::from_legacy_seed(1337);
        let s = AquiferSampler::new(1337);
        let (mut copper, mut granite, mut iron, mut tuff) = (0, 0, 0, 0);
        // Upper band (copper/granite veins).
        for x in (-96..96).step_by(3) {
            for z in (-96..96).step_by(3) {
                for y in (-7..51).step_by(3) {
                    match s.ore_vein_block(&fields, x, y, z) {
                        Some(Block::CopperOre) => copper += 1,
                        Some(Block::Granite) => granite += 1,
                        _ => {}
                    }
                }
            }
        }
        // Lower band is rare (toggle/ridged gates coincide sparsely):
        // scan a wider, finer volume.
        for x in (-160..160).step_by(2) {
            for z in (-160..160).step_by(2) {
                for y in (-60..-7).step_by(2) {
                    match s.ore_vein_block(&fields, x, y, z) {
                        Some(Block::DeepslateIronOre) => iron += 1,
                        Some(Block::Tuff) => tuff += 1,
                        _ => {}
                    }
                }
            }
        }
        assert!(copper > 0, "upper copper veins must appear");
        assert!(granite > 0, "upper granite filler must appear");
        assert!(iron > 0, "lower deepslate iron veins must appear");
        assert!(tuff > 0, "lower tuff filler must appear");
    }

    #[test]
    fn deep_air_cells_get_fluid_somewhere() {
        // Marine cave air deep below sea level near the spawn chunk:
        // aquifer overrides must occur (water or lava) for seed 1337.
        let fields = DensityFields::from_legacy_seed(1337);
        let s = AquiferSampler::new(1337);
        let top = s.top_bound(&fields, 0, 0, 63, 63);
        let mut fluid = 0;
        let mut lava = 0;
        for x in 0..64 {
            for z in 0..64 {
                for y in -50..20 {
                    let d = fields.final_density(x, y, z);
                    if d <= 0.0 {
                        if let Some(b) = s.aquifer_block(&fields, x, y, z, d, top) {
                            fluid += 1;
                            if b == Block::Lava {
                                lava += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(fluid > 0, "aquifer placed no fluid in the test volume");
        let _ = lava;
    }
}
