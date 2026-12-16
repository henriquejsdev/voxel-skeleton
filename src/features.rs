//! Placed-feature decoration (beta.6.3b): the jar's `OreFeature`
//! (eys, sphere-union veins), `LakeFeature` (eym, ellipsoid lava
//! lakes) and `SpringFeature` (ezi) driven by the overworld
//! `placed_feature`/`configured_feature` JSONs from the 1.21.11 jar,
//! transcribed as tables below. Placement modifiers follow the
//! vanilla order per feature (`count`/`rarity_filter` ->
//! `in_square` -> `height_range`/`heightmap` -> `biome`), except that
//! the rarity roll runs before the position draw (RNG stream order
//! differs; distributions match). Writes are clipped to this chunk:
//! vanilla writes into loaded neighbors, we cannot (noted limit).
//!
//! Height anchors resolve to Java Y (world index = Java Y + 64):
//! absolute n = n, above_bottom n = -64 + n, below_top n = 319 - n.

use crate::block::Block;
use crate::world::{hash64, Chunk, SplitMixRng, CHUNK_X, CHUNK_Y, CHUNK_Z};

const MIN_Y: i32 = -64;
const MAX_Y: i32 = 319;

fn in_chunk(lx: i32, ly_java: i32, lz: i32) -> bool {
    (0..CHUNK_X as i32).contains(&lx)
        && (0..CHUNK_Z as i32).contains(&lz)
        && (MIN_Y..=MAX_Y).contains(&ly_java)
}

fn get(chunk: &Chunk, lx: i32, ly_java: i32, lz: i32) -> Option<Block> {
    if in_chunk(lx, ly_java, lz) {
        Some(chunk.get(lx as usize, (ly_java - MIN_Y) as usize, lz as usize))
    } else {
        None
    }
}

fn set(chunk: &mut Chunk, lx: i32, ly_java: i32, lz: i32, block: Block) {
    if in_chunk(lx, ly_java, lz) {
        chunk.set(lx as usize, (ly_java - MIN_Y) as usize, lz as usize, block);
    }
}

fn is_air(b: Block) -> bool {
    b == Block::Air
}

fn is_solid(b: Block) -> bool {
    !matches!(b, Block::Air | Block::Water | Block::Lava)
}

/// Uniform inclusive int (jar `bgj.b(rng, min, max)`).
fn sample_inclusive(rng: &mut SplitMixRng, min: i32, max: i32) -> i32 {
    if min >= max {
        return min;
    }
    min + rng.next_int_bound((max - min + 1) as u32) as i32
}

/// Vanilla height providers (fdw registry) over Java Y bounds.
#[derive(Clone, Copy)]
enum Height {
    Uniform(i32, i32),
    Trapezoid(i32, i32, i32), // min, max, plateau
    BiasedBottom(i32, i32, i32), // min, max, inner
    VeryBiasedBottom(i32, i32, i32),
}

impl Height {
    fn sample(&self, rng: &mut SplitMixRng) -> i32 {
        match *self {
            Height::Uniform(min, max) => {
                if min > max {
                    min
                } else {
                    sample_inclusive(rng, min, max)
                }
            }
            Height::Trapezoid(min, max, plateau) => {
                if min > max {
                    return min;
                }
                let range = max - min;
                if plateau >= range {
                    return sample_inclusive(rng, min, max);
                }
                let half = (range - plateau) / 2;
                let six = range - half;
                min + sample_inclusive(rng, 0, six) + sample_inclusive(rng, 0, half)
            }
            Height::BiasedBottom(min, max, inner) => {
                if max - min - inner + 1 <= 0 {
                    return min;
                }
                let a = rng.next_int_bound((max - min - inner + 1) as u32) as i32;
                a + inner + min
            }
            Height::VeryBiasedBottom(min, max, inner) => {
                if max - min - inner + 1 <= 0 {
                    return min;
                }
                let a = sample_inclusive(rng, min + inner, max);
                let b = sample_inclusive(rng, min, a - 1);
                sample_inclusive(rng, min, b - 1 + inner)
            }
        }
    }
}

/// `count` / `count_on_heightmap`-style uniform count / `rarity_filter`.
#[derive(Clone, Copy)]
enum Attempt {
    Count(u32),
    CountRange(u32, u32),
    Rarity(u32),
}

impl Attempt {
    fn tries(&self, rng: &mut SplitMixRng) -> u32 {
        match *self {
            Attempt::Count(n) => n,
            Attempt::CountRange(a, b) => {
                a + rng.next_int_bound(b - a + 1)
            }
            Attempt::Rarity(chance) => {
                if rng.next_int_bound(chance) == 0 {
                    1
                } else {
                    0
                }
            }
        }
    }
}

/// Which biomes a placed feature belongs to (jar biome feature lists).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gate {
    All,
    NoDeepDark,
    EmeraldBiomes,
    Badlands,
    LushCaves,
    DripstoneCaves,
    NotDripstone,
}

const EMERALD_BIOMES: &[&str] = &[
    "cherry_grove",
    "frozen_peaks",
    "grove",
    "jagged_peaks",
    "meadow",
    "snowy_slopes",
    "stony_peaks",
    "windswept_forest",
    "windswept_gravelly_hills",
    "windswept_hills",
];

impl Gate {
    fn allows(&self, biome: &str) -> bool {
        match self {
            Gate::All => biome != "the_void",
            Gate::NoDeepDark => biome != "deep_dark" && biome != "the_void",
            Gate::EmeraldBiomes => EMERALD_BIOMES.contains(&biome),
            Gate::Badlands => matches!(biome, "badlands" | "eroded_badlands" | "wooded_badlands"),
            Gate::LushCaves => biome == "lush_caves",
            Gate::DripstoneCaves => biome == "dripstone_caves",
            Gate::NotDripstone => biome != "dripstone_caves",
        }
    }
}

/// Ore target host sets (jar block tags `stone_ore_replaceables`,
/// `deepslate_ore_replaceables`, `base_stone_overworld`).
#[derive(Clone, Copy, PartialEq)]
enum Host {
    StoneOres,
    DeepslateOres,
    BaseStone,
}

fn host_matches(b: Block, host: Host) -> bool {
    match host {
        Host::StoneOres => matches!(b, Block::Stone | Block::Granite | Block::Diorite | Block::Andesite),
        Host::DeepslateOres => matches!(b, Block::Deepslate | Block::Tuff),
        Host::BaseStone => matches!(
            b,
            Block::Stone | Block::Granite | Block::Diorite | Block::Andesite | Block::Tuff | Block::Deepslate
        ),
    }
}

struct OreDef {
    attempt: Attempt,
    height: Height,
    size: u32,
    discard: f32,
    targets: &'static [(Host, Block)],
    gate: Gate,
}

const fn pair(stone: Block, deep: Block) -> [(Host, Block); 2] {
    [(Host::StoneOres, stone), (Host::DeepslateOres, deep)]
}

// Overworld placed ore features in jar biome-list order (base set of
// the 54 overworld biomes, plus the gated extras). Java Y bounds.
static ORE_DEFS: &[OreDef] = &[
    OreDef { attempt: Attempt::Count(7), height: Height::Uniform(0, 160), size: 33, discard: 0.0, targets: &[(Host::BaseStone, Block::Dirt)], gate: Gate::All },
    OreDef { attempt: Attempt::Count(14), height: Height::Uniform(-64, 319), size: 33, discard: 0.0, targets: &[(Host::BaseStone, Block::Gravel)], gate: Gate::All },
    OreDef { attempt: Attempt::Rarity(6), height: Height::Uniform(64, 128), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Granite)], gate: Gate::All },
    OreDef { attempt: Attempt::Count(2), height: Height::Uniform(0, 60), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Granite)], gate: Gate::All },
    OreDef { attempt: Attempt::Rarity(6), height: Height::Uniform(64, 128), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Diorite)], gate: Gate::All },
    OreDef { attempt: Attempt::Count(2), height: Height::Uniform(0, 60), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Diorite)], gate: Gate::All },
    OreDef { attempt: Attempt::Rarity(6), height: Height::Uniform(64, 128), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Andesite)], gate: Gate::All },
    OreDef { attempt: Attempt::Count(2), height: Height::Uniform(0, 60), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Andesite)], gate: Gate::All },
    OreDef { attempt: Attempt::Count(2), height: Height::Uniform(-64, 0), size: 64, discard: 0.0, targets: &[(Host::BaseStone, Block::Tuff)], gate: Gate::All },
    OreDef { attempt: Attempt::Count(30), height: Height::Uniform(136, 319), size: 17, discard: 0.0, targets: &pair(Block::CoalOre, Block::DeepslateCoalOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(20), height: Height::Trapezoid(0, 192, 0), size: 17, discard: 0.5, targets: &pair(Block::CoalOre, Block::DeepslateCoalOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(90), height: Height::Trapezoid(80, 384, 0), size: 9, discard: 0.0, targets: &pair(Block::IronOre, Block::DeepslateIronOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(10), height: Height::Trapezoid(-24, 56, 0), size: 9, discard: 0.0, targets: &pair(Block::IronOre, Block::DeepslateIronOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(10), height: Height::Uniform(-64, 72), size: 4, discard: 0.0, targets: &pair(Block::IronOre, Block::DeepslateIronOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(4), height: Height::Trapezoid(-64, 32, 0), size: 9, discard: 0.5, targets: &pair(Block::GoldOre, Block::DeepslateGoldOre), gate: Gate::All },
    OreDef { attempt: Attempt::CountRange(0, 1), height: Height::Uniform(-64, -48), size: 9, discard: 0.5, targets: &pair(Block::GoldOre, Block::DeepslateGoldOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(50), height: Height::Uniform(32, 256), size: 9, discard: 0.0, targets: &pair(Block::GoldOre, Block::DeepslateGoldOre), gate: Gate::Badlands },
    OreDef { attempt: Attempt::Count(4), height: Height::Uniform(-64, 15), size: 8, discard: 0.0, targets: &pair(Block::RedstoneOre, Block::DeepslateRedstoneOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(8), height: Height::Trapezoid(-96, -32, 0), size: 8, discard: 0.0, targets: &pair(Block::RedstoneOre, Block::DeepslateRedstoneOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(7), height: Height::Trapezoid(-144, 16, 0), size: 4, discard: 0.5, targets: &pair(Block::DiamondOre, Block::DeepslateDiamondOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(2), height: Height::Uniform(-64, -4), size: 8, discard: 0.5, targets: &pair(Block::DiamondOre, Block::DeepslateDiamondOre), gate: Gate::All },
    OreDef { attempt: Attempt::Rarity(9), height: Height::Trapezoid(-144, 16, 0), size: 12, discard: 0.7, targets: &pair(Block::DiamondOre, Block::DeepslateDiamondOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(4), height: Height::Trapezoid(-144, 16, 0), size: 8, discard: 1.0, targets: &pair(Block::DiamondOre, Block::DeepslateDiamondOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(2), height: Height::Trapezoid(-32, 32, 0), size: 7, discard: 0.0, targets: &pair(Block::LapisOre, Block::DeepslateLapisOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(4), height: Height::Uniform(-64, 64), size: 7, discard: 1.0, targets: &pair(Block::LapisOre, Block::DeepslateLapisOre), gate: Gate::All },
    OreDef { attempt: Attempt::Count(16), height: Height::Trapezoid(-16, 112, 0), size: 10, discard: 0.0, targets: &pair(Block::CopperOre, Block::DeepslateCopperOre), gate: Gate::NotDripstone },
    OreDef { attempt: Attempt::Count(16), height: Height::Trapezoid(-16, 112, 0), size: 20, discard: 0.0, targets: &pair(Block::CopperOre, Block::DeepslateCopperOre), gate: Gate::DripstoneCaves },
    OreDef { attempt: Attempt::Count(100), height: Height::Trapezoid(-16, 480, 0), size: 3, discard: 0.0, targets: &pair(Block::EmeraldOre, Block::DeepslateEmeraldOre), gate: Gate::EmeraldBiomes },
    OreDef { attempt: Attempt::Count(14), height: Height::Uniform(-64, 63), size: 9, discard: 0.0, targets: &pair(Block::InfestedStone, Block::InfestedDeepslate), gate: Gate::EmeraldBiomes },
    OreDef { attempt: Attempt::Count(46), height: Height::Uniform(-64, 256), size: 33, discard: 0.0, targets: &[(Host::BaseStone, Block::Clay)], gate: Gate::LushCaves },
];

/// Air-exposure discard roll (jar `eys.a(rng, chance)`): discard 0
/// always keeps, 1 keeps only unexposed cells, else keeps when the
/// roll passes or the cell is unexposed.
fn discard_allows(rng: &mut SplitMixRng, discard: f32, exposed: bool) -> bool {
    if discard <= 0.0 {
        true
    } else if discard >= 1.0 {
        !exposed
    } else {
        rng.next_f32() >= discard || !exposed
    }
}

fn exposed_to_air(chunk: &Chunk, lx: i32, ly: i32, lz: i32) -> bool {
    // Out-of-chunk neighbors read as solid: border veins keep cells
    // vanilla would maybe discard (noted limit).
    for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
        if let Some(b) = get(chunk, lx + dx, ly + dy, lz + dz) {
            if is_air(b) {
                return true;
            }
        }
    }
    false
}

/// Jar `OreFeature.place` (eys): sphere-union vein around the origin
/// line. Returns placed count. `surface_java(lx, lz)` is the in-chunk
/// WORLD_SURFACE_WG height (Java Y of the top solid cell).
fn place_ore(
    chunk: &mut Chunk,
    rng: &mut SplitMixRng,
    ox: i32,
    oy: i32,
    oz: i32,
    base_x: i32,
    base_z: i32,
    def: &OreDef,
    surface_java: &dyn Fn(i32, i32) -> i32,
) -> usize {
    let size = def.size as i32;
    let angle = rng.next_f32() as f64 * std::f64::consts::PI;
    let radius = size as f64 / 8.0;
    let extra = (((size as f32 / 16.0) * 2.0 + 1.0) / 2.0).ceil() as i32;
    let (sina, cosa) = angle.sin_cos();
    let x1 = ox as f64 + sina * radius;
    let x2 = ox as f64 - sina * radius;
    let z1 = oz as f64 + cosa * radius;
    let z2 = oz as f64 - cosa * radius;
    let y1 = oy as f64 + (rng.next_int_bound(3) as i32 - 2) as f64;
    let y2 = oy as f64 + (rng.next_int_bound(3) as i32 - 2) as f64;
    let min_x = ox - radius.floor() as i32 - extra;
    let min_y = oy - 2 - extra;
    let min_z = oz - radius.floor() as i32 - extra;
    let span_xz = 2 * (radius.floor() as i32 + extra);
    let span_y = 2 * (2 + extra);

    // Guard: some column in the box must reach min_y (jar heightmap
    // check); out-of-chunk columns clamp to the origin column.
    let mut reachable = false;
    for wx in min_x..=min_x + span_xz {
        for wz in min_z..=min_z + span_xz {
            let (clx, clz) = ((wx - base_x).clamp(0, 15), (wz - base_z).clamp(0, 15));
            if surface_java(clx, clz) >= min_y {
                reachable = true;
                break;
            }
        }
        if reachable {
            break;
        }
    }
    if !reachable {
        return 0;
    }

    // Sphere centers along the origin line + overlap suppression.
    let n = size.max(0) as usize;
    let mut centers: Vec<[f64; 4]> = Vec::with_capacity(n); // x, y, z, r
    for i in 0..n {
        let t = i as f64 / n as f64;
        let cx = x1 + t * (x2 - x1);
        let cy = y1 + t * (y2 - y1);
        let cz = z1 + t * (z2 - z1);
        let rr = rng.next_f64() * size as f64 / 16.0;
        let r = ((std::f64::consts::PI * t).sin() + 1.0) * rr;
        let r = (r + 1.0) / 2.0;
        centers.push([cx, cy, cz, r]);
    }
    for i in 0..n {
        for j in (i + 1)..n {
            if centers[i][3] <= 0.0 || centers[j][3] <= 0.0 {
                continue;
            }
            let dr = centers[i][3] - centers[j][3];
            let dx = centers[i][0] - centers[j][0];
            let dy = centers[i][1] - centers[j][1];
            let dz = centers[i][2] - centers[j][2];
            if dr * dr > dx * dx + dy * dy + dz * dz {
                if dr > 0.0 {
                    centers[j][3] = -1.0;
                } else {
                    centers[i][3] = -1.0;
                }
            }
        }
    }

    let span_x = span_xz.max(0) as usize;
    let span_yu = span_y.max(0) as usize;
    let mut visited = vec![false; span_x * span_yu * span_x];
    let mut placed = 0usize;
    for c in &centers {
        let r = c[3];
        if r < 0.0 {
            continue;
        }
        let bx0 = ((c[0] - r).floor() as i32).max(min_x);
        let by0 = ((c[1] - r).floor() as i32).max(min_y);
        let bz0 = ((c[2] - r).floor() as i32).max(min_z);
        let bx1 = ((c[0] + r).floor() as i32).max(bx0);
        let by1 = ((c[1] + r).floor() as i32).max(by0);
        let bz1 = ((c[2] + r).floor() as i32).max(bz0);
        for wx in bx0..=bx1 {
            let dx = (wx as f64 + 0.5 - c[0]) / r;
            if dx * dx >= 1.0 {
                continue;
            }
            for wy in by0..=by1 {
                let dy = (wy as f64 + 0.5 - c[1]) / r;
                if dx * dx + dy * dy >= 1.0 {
                    continue;
                }
                for wz in bz0..=bz1 {
                    let dz = (wz as f64 + 0.5 - c[2]) / r;
                    if dx * dx + dy * dy + dz * dz >= 1.0 {
                        continue;
                    }
                    let vi = (wx - min_x) as usize
                        + (wy - min_y) as usize * span_x
                        + (wz - min_z) as usize * span_x * span_yu;
                    if visited[vi] {
                        continue;
                    }
                    visited[vi] = true;
                    let (lx, lz) = (wx - base_x, wz - base_z);
                    let Some(cur) = get(chunk, lx, wy, lz) else {
                        continue;
                    };
                    for &(host, ore) in def.targets {
                        if !host_matches(cur, host) {
                            continue;
                        }
                        if discard_allows(rng, def.discard, exposed_to_air(chunk, lx, wy, lz)) {
                            set(chunk, lx, wy, lz, ore);
                            placed += 1;
                        }
                        break;
                    }
                }
            }
        }
    }
    placed
}

/// Jar `LakeFeature.place` (eym) for the lava lake: ellipsoid blob in
/// a 16x8x16 box, lower half fluid, upper half cleared, stone barrier
/// rim. Origin is the blob-box bottom-left column at `oy - 4`.
/// Out-of-chunk cells are skipped (writes and validation).
fn place_lake(
    chunk: &mut Chunk,
    rng: &mut SplitMixRng,
    ox: i32,
    oy: i32,
    oz: i32,
    base_x: i32,
    base_z: i32,
    fluid: Block,
) -> bool {
    if oy <= MIN_Y + 4 {
        return false;
    }
    let base_y = oy - 4;
    let mut blob = [false; 16 * 16 * 8];
    let idx = |x: usize, z: usize, y: usize| (x * 16 + z) * 8 + y;
    let blobs = rng.next_int_bound(4) as usize + 4;
    for _ in 0..blobs {
        let dx = rng.next_f64() * 6.0 + 3.0;
        let dy = rng.next_f64() * 4.0 + 2.0;
        let dz = rng.next_f64() * 6.0 + 3.0;
        let cx = rng.next_f64() * (16.0 - dx - 2.0) + 1.0 + dx / 2.0;
        let cy = rng.next_f64() * (8.0 - dy - 4.0) + 2.0 + dy / 2.0;
        let cz = rng.next_f64() * (16.0 - dz - 2.0) + 1.0 + dz / 2.0;
        for x in 1..15usize {
            for z in 1..15usize {
                for y in 1..7usize {
                    let nx = (x as f64 - cx) / (dx / 2.0);
                    let ny = (y as f64 - cy) / (dy / 2.0);
                    let nz = (z as f64 - cz) / (dz / 2.0);
                    if nx * nx + ny * ny + nz * nz < 1.0 {
                        blob[idx(x, z, y)] = true;
                    }
                }
            }
        }
    }
    let rim = |x: usize, z: usize, y: usize, blob: &[bool; 2048]| -> bool {
        if blob[idx(x, z, y)] {
            return false;
        }
        (x < 15 && blob[idx(x + 1, z, y)])
            || (x > 0 && blob[idx(x - 1, z, y)])
            || (z < 15 && blob[idx(x, z + 1, y)])
            || (z > 0 && blob[idx(x, z - 1, y)])
            || (y < 7 && blob[idx(x, z, y + 1)])
            || (y > 0 && blob[idx(x, z, y - 1)])
    };
    // Validation over rim cells.
    for x in 0..16usize {
        for z in 0..16usize {
            for y in 0..8usize {
                if !rim(x, z, y, &blob) {
                    continue;
                }
                let Some(cur) = get(chunk, ox - base_x + x as i32, base_y + y as i32, oz - base_z + z as i32) else {
                    continue;
                };
                // Jar rim validation: solid rim at/above the fluid
                // level seals the lake -> abort; below the level the
                // rim must be solid or the fluid itself (air leaks).
                if y >= 4 && is_solid(cur) {
                    return false;
                }
                if y >= 4 || is_solid(cur) || cur == fluid {
                    continue;
                }
                return false;
            }
        }
    }
    // Blob placement: lower half fluid, upper half air (never bedrock).
    for x in 0..16usize {
        for z in 0..16usize {
            for y in 0..8usize {
                if !blob[idx(x, z, y)] {
                    continue;
                }
                let (lx, wy, lz) = (ox - base_x + x as i32, base_y + y as i32, oz - base_z + z as i32);
                let Some(cur) = get(chunk, lx, wy, lz) else { continue };
                if cur == Block::Bedrock {
                    continue;
                }
                set(chunk, lx, wy, lz, if y >= 4 { Block::Air } else { fluid });
            }
        }
    }
    // Stone barrier crust: solid rim cells become barrier stone
    // (50% skip above the fluid level; fluid cells untouched).
    for x in 0..16usize {
        for z in 0..16usize {
            for y in 0..8usize {
                if !rim(x, z, y, &blob) {
                    continue;
                }
                if y >= 4 && rng.next_int_bound(2) == 0 {
                    continue;
                }
                let (lx, wy, lz) = (ox - base_x + x as i32, base_y + y as i32, oz - base_z + z as i32);
                let Some(cur) = get(chunk, lx, wy, lz) else { continue };
                if is_solid(cur) && cur != fluid {
                    set(chunk, lx, wy, lz, Block::Stone);
                }
            }
        }
    }
    true
}

/// Jar `SpringFeature.place` (ezi): valid block below (+ below-below
/// when required), origin air-or-valid, exactly `rock_count` valid
/// and `hole_count` air among above+N/S/E/W neighbors.
#[allow(clippy::too_many_arguments)]
fn place_spring(
    chunk: &mut Chunk,
    ox: i32,
    oy: i32,
    oz: i32,
    fluid: Block,
    valid: &[Block],
    requires_below: bool,
    rock_count: i32,
    hole_count: i32,
) -> bool {
    let Some(below) = get(chunk, ox, oy - 1, oz) else { return false };
    if !valid.contains(&below) {
        return false;
    }
    if requires_below {
        let Some(below2) = get(chunk, ox, oy - 2, oz) else { return false };
        if !valid.contains(&below2) {
            return false;
        }
    }
    let Some(cur) = get(chunk, ox, oy, oz) else { return false };
    if !is_air(cur) && !valid.contains(&cur) {
        return false;
    }
    let mut rocks = 0;
    let mut holes = 0;
    for (dx, dy, dz) in [(0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)] {
        let Some(b) = get(chunk, ox + dx, oy + dy, oz + dz) else { continue };
        if valid.contains(&b) {
            rocks += 1;
        }
        if is_air(b) {
            holes += 1;
        }
    }
    if rocks == rock_count && holes == hole_count {
        set(chunk, ox, oy, oz, fluid);
        true
    } else {
        false
    }
}

const SPRING_WATER_VALID: &[Block] = &[
    Block::Stone, Block::Granite, Block::Diorite, Block::Andesite, Block::Deepslate, Block::Tuff,
    Block::Calcite, Block::Dirt, Block::SnowBlock, Block::PowderSnow, Block::PackedIce,
];
const SPRING_LAVA_VALID: &[Block] = &[
    Block::Stone, Block::Granite, Block::Diorite, Block::Andesite, Block::Deepslate, Block::Tuff,
    Block::Calcite, Block::Dirt,
];
const SPRING_LAVA_FROZEN_VALID: &[Block] = &[Block::SnowBlock, Block::PowderSnow, Block::PackedIce];


// --- Cave micro-features (beta.6.9, jar eyp/exq/eyn/eyt) -------------

fn air_like(b: Block) -> bool {
    matches!(
        b,
        Block::Air
            | Block::Water
            | Block::Lava
            | Block::Fire
            | Block::Cobweb
            | Block::GlowLichen
            | Block::PointedDripstone
            | Block::Rail
    )
}

fn clamped_map_f(v: f64, min: f64, max: f64, out_min: f64, out_max: f64) -> f64 {
    let t = ((v - min) / (max - min).max(f64::EPSILON)).clamp(0.0, 1.0);
    out_min + t * (out_max - out_min)
}

fn clamp_normal_f(rng: &mut SplitMixRng, mean: f64, dev: f64, min: f64, max: f64) -> f64 {
    let g = (rng.next_f64() + rng.next_f64() + rng.next_f64() - 1.5) * 2.0;
    (mean + g * dev).clamp(min, max)
}

fn uniform_int(rng: &mut SplitMixRng, min: i32, max: i32) -> i32 {
    sample_inclusive(rng, min, max)
}

fn uniform_f(rng: &mut SplitMixRng, min: f64, max_exclusive: f64) -> f64 {
    min + rng.next_f64() * (max_exclusive - min)
}

const LICHEN_HOSTS: &[Block] = &[
    Block::Stone,
    Block::Andesite,
    Block::Diorite,
    Block::Granite,
    Block::DripstoneBlock,
    Block::Calcite,
    Block::Tuff,
    Block::Deepslate,
];

fn lichen_attachable(chunk: &Chunk, x: i32, y: i32, z: i32) -> bool {
    let Some(b) = get(chunk, x, y, z) else { return false };
    if !air_like(b) {
        return false;
    }
    // Wall (horizontal neighbor) or ceiling (block above); never floor.
    for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)] {
        if let Some(nb) = get(chunk, x + dx, y + dy, z + dz) {
            if LICHEN_HOSTS.contains(&nb) {
                return true;
            }
        }
    }
    false
}

/// Jar multiface growth approximated as a spreading walk (jar walks
/// straight lines; BFS patches read the same underground).
fn place_lichen(chunk: &mut Chunk, rng: &mut SplitMixRng, ox: i32, oy: i32, oz: i32) {
    let mut seen: std::collections::HashSet<(i32, i32, i32)> = std::collections::HashSet::new();
    let mut stack: Vec<(i32, i32, i32, i32)> = Vec::new();
    stack.push((ox, oy, oz, 0));
    seen.insert((ox, oy, oz));
    while let Some((x, y, z, d)) = stack.pop() {
        if lichen_attachable(chunk, x, y, z) {
            set(chunk, x, y, z, Block::GlowLichen);
        }
        if d >= 20 {
            continue;
        }
        let mut dirs = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
        for i in (1..dirs.len()).rev() {
            let j = rng.next_int_bound((i + 1) as u32) as usize;
            dirs.swap(i, j);
        }
        for (dx, dy, dz) in dirs {
            if rng.next_f32() >= 0.5 {
                continue;
            }
            let np = (x + dx, y + dy, z + dz);
            if seen.insert(np) {
                stack.push((np.0, np.1, np.2, d + 1));
            }
        }
    }
}

fn cave_floor_ceil(
    chunk: &Chunk,
    x: i32,
    y: i32,
    z: i32,
    range: i32,
) -> (Option<i32>, Option<i32>) {
    // Returns (floor_top_air_y, ceiling_bottom_air_y): first air-like
    // cell above the floor solid / below the ceiling solid.
    let air_at = |yy: i32| -> bool {
        match get(chunk, x, yy, z) {
            Some(b) => air_like(b),
            None => false,
        }
    };
    if !air_at(y) {
        return (None, None);
    }
    let mut floor = None;
    let mut yy = y;
    while yy > y - range {
        if !air_at(yy - 1) {
            floor = Some(yy);
            break;
        }
        yy -= 1;
    }
    let mut ceil = None;
    let mut yy = y;
    while yy < y + range {
        if !air_at(yy + 1) {
            ceil = Some(yy);
            break;
        }
        yy += 1;
    }
    (floor, ceil)
}

fn dripstone_height(
    rng: &mut SplitMixRng,
    dx: i32,
    dz: i32,
    bias: f64,
    max_h: i32,
) -> i32 {
    if rng.next_f32() as f64 > bias {
        return 0;
    }
    let dist = (dx.abs() + dz.abs()) as f64;
    let mean = clamped_map_f(dist, 0.0, 8.0, max_h as f64 / 2.0, 0.0);
    clamp_normal_f(rng, mean, 3.0, 0.0, max_h as f64) as i32
}

fn place_dripstone_block_layer(
    chunk: &mut Chunk,
    x: i32,
    mut y: i32,
    z: i32,
    thickness: i32,
    up: bool,
) {
    for _ in 0..thickness {
        match get(chunk, x, y, z) {
            Some(b) if air_like(b) => set(chunk, x, y, z, Block::DripstoneBlock),
            _ => return,
        }
        y += if up { 1 } else { -1 };
    }
}

fn place_pointed_column(
    chunk: &mut Chunk,
    x: i32,
    mut y: i32,
    z: i32,
    dir_y: i32,
    height: i32,
) {
    for _ in 0..height {
        match get(chunk, x, y, z) {
            Some(b) if air_like(b) => set(chunk, x, y, z, Block::PointedDripstone),
            _ => return,
        }
        y += dir_y;
    }
}

#[allow(clippy::too_many_arguments)]
fn place_cluster_column(
    chunk: &mut Chunk,
    rng: &mut SplitMixRng,
    ox: i32,
    oy: i32,
    oz: i32,
    dx: i32,
    dz: i32,
    wetness: f64,
    bias: f64,
    max_h: i32,
    cache: &mut std::collections::HashMap<(i32, i32, i32), (Option<i32>, Option<i32>)>,
) {
    let key = (ox, oy, oz);
    let (floor_top, ceil_bot) = *cache
        .entry(key)
        .or_insert_with(|| cave_floor_ceil(chunk, ox, oy, oz, 12));
    if floor_top.is_none() && ceil_bot.is_none() {
        return;
    }
    let wet = rng.next_f32() as f64 >= wetness;
    let mut ceil_bot = ceil_bot;
    if wet {
        if let Some(cy) = ceil_bot {
            // Valid stalactite start (approx): ceiling cell solid,
            // cell below not lava.
            let below = get(chunk, ox, cy - 1, oz).unwrap_or(Block::Air);
            if below != Block::Lava {
                set(chunk, ox, cy, oz, Block::DripstoneBlock);
                ceil_bot = Some(cy - 1);
            }
        }
    }
    let mut stalagmite_h = 0;
    let mut stalagmite_base = 0;
    if let Some(fy) = floor_top {
        if rng.next_double() < bias && get(chunk, ox, fy - 1, oz) != Some(Block::Lava) {
            let thickness = uniform_int(rng, 2, 4);
            place_dripstone_block_layer(chunk, ox, fy, oz, thickness, true);
            stalagmite_base = fy + thickness;
            let max_h2 = match ceil_bot {
                Some(cy) => max_h.min((fy - 1) - cy),
                None => max_h,
            };
            stalagmite_h = dripstone_height(rng, dx, dz, bias, max_h2.max(0));
        }
    }
    let mut stalactite_h = 0;
    let mut stalactite_base = 0;
    if let Some(cy) = ceil_bot {
        if rng.next_double() < bias && get(chunk, ox, cy + 1, oz) != Some(Block::Lava) {
            let thickness = uniform_int(rng, 2, 4);
            place_dripstone_block_layer(chunk, ox, cy, oz, thickness, false);
            stalactite_base = cy - thickness;
            let max_h2 = match floor_top {
                Some(fy) => max_h.min(fy - (cy + 1)),
                None => max_h,
            };
            stalactite_h = dripstone_height(rng, dx, dz, bias, max_h2.max(0));
        }
    }
    if let (Some(fy), Some(cy)) = (floor_top, ceil_bot) {
        if fy - stalagmite_h <= cy + stalactite_h {
            let lo = (fy - stalagmite_h).max(cy + 1);
            let hi = (cy + stalactite_h).min(fy - 1);
            if lo <= hi {
                let split = lo + rng.next_int_bound((hi - lo + 1) as u32) as i32;
                stalagmite_h = fy - split;
                stalactite_h = split - cy;
            }
        }
    }
    let _wet_column = rng.next_boolean();
    if stalagmite_h > 0 {
        place_pointed_column(chunk, ox, stalagmite_base, oz, 1, stalagmite_h);
    }
    if stalactite_h > 0 {
        place_pointed_column(chunk, ox, stalactite_base, oz, -1, stalactite_h);
    }
}

fn place_dripstone_cluster(chunk: &mut Chunk, rng: &mut SplitMixRng, ox: i32, oy: i32, oz: i32) {
    match get(chunk, ox, oy, oz) {
        Some(b) if air_like(b) => {}
        _ => return,
    }
    let max_h = uniform_int(rng, 3, 6);
    let wetness = clamp_normal_f(rng, 0.1, 0.3, 0.1, 0.9);
    let radius_x = uniform_int(rng, 2, 8);
    let radius_z = uniform_int(rng, 2, 8);
    let mut cache: std::collections::HashMap<(i32, i32, i32), (Option<i32>, Option<i32>)> =
        std::collections::HashMap::new();
    for dx in -radius_x..=radius_x {
        for dz in -radius_z..=radius_z {
            let edge = (radius_x - dx.abs()).min(radius_z - dz.abs());
            let bias = clamped_map_f(edge as f64, 0.0, 3.0, 0.1, 1.0);
            place_cluster_column(
                chunk, rng, ox + dx, oy, oz + dz, dx, dz, wetness, bias, max_h, &mut cache,
            );
        }
    }
}

fn large_column_len(dist: f64, radius: f64, bluntness: f64) -> i32 {
    if radius <= 0.0 {
        return 0;
    }
    let d = dist.max(0.3);
    let x = d / radius * 0.384;
    let v = 0.75 * x.powf(4.0 / 3.0) - x.powf(2.0 / 3.0) - (1.0 / 3.0) * x.ln();
    let len = (v * bluntness).max(0.0) / 0.384 * radius;
    len as i32
}

fn circle_air_ok(chunk: &Chunk, cx: i32, cy: i32, cz: i32, radius: i32) -> bool {
    if radius <= 0 {
        return true;
    }
    let step = 6.0 / radius as f64;
    let mut a = 0.0f64;
    while a < std::f64::consts::TAU {
        let px = cx + (a.sin() * radius as f64) as i32;
        let pz = cz + (a.cos() * radius as f64) as i32;
        match get(chunk, px, cy, pz) {
            Some(b) if air_like(b) => {}
            _ => return false,
        }
        a += step;
    }
    true
}

fn place_large_column(
    chunk: &mut Chunk,
    rng: &mut SplitMixRng,
    ox: i32,
    oy: i32,
    oz: i32,
    radius: i32,
    bluntness: f64,
    stalactite: bool,
    wind: Option<(f64, f64, i32)>, // (wx, wz, origin_y)
) {
    let dir_y = if stalactite { -1 } else { 1 };
    for dx in -radius..=radius {
        for dz in -radius..=radius {
            let dist = ((dx * dx + dz * dz) as f64).sqrt();
            if dist > radius as f64 {
                continue;
            }
            let mut len = large_column_len(dist, radius as f64, bluntness);
            if len <= 0 {
                continue;
            }
            if rng.next_f32() < 0.2 {
                len = (len as f64 * (0.8 + rng.next_f64() * 0.2)) as i32;
            }
            let mut placed_any = false;
            for i in 0..len {
                let yy = oy + dir_y * i;
                let (wox, woz) = match wind {
                    Some((wx, wz, oy0)) => {
                        let s = (oy0 - yy) as f64;
                        ((wx * s).floor() as i32, (wz * s).floor() as i32)
                    }
                    None => (0, 0),
                };
                let (px, pz) = (ox + dx + wox, oz + dz + woz);
                match get(chunk, px, yy, pz) {
                    Some(b) if air_like(b) => {
                        let block = if i == len - 1 {
                            Block::PointedDripstone
                        } else {
                            Block::DripstoneBlock
                        };
                        set(chunk, px, yy, pz, block);
                        placed_any = true;
                    }
                    Some(b) if placed_any && is_solid(b) => break,
                    _ => {}
                }
            }
        }
    }
}

fn place_large_dripstone(chunk: &mut Chunk, rng: &mut SplitMixRng, ox: i32, oy: i32, oz: i32) {
    match get(chunk, ox, oy, oz) {
        Some(b) if air_like(b) => {}
        _ => return,
    }
    let (floor_top, ceil_bot) = cave_floor_ceil(chunk, ox, oy, oz, 30);
    let (Some(fy), Some(cy)) = (floor_top, ceil_bot) else { return };
    let cave_height = cy - fy + 1;
    if cave_height < 4 {
        return;
    }
    let max_radius = (((cave_height as f32) * 0.33) as i32).clamp(3, 19);
    let radius = uniform_int(rng, 3, max_radius);
    let blunt_stalactite = uniform_f(rng, 0.3, 0.9);
    let blunt_stalagmite = uniform_f(rng, 0.4, 1.0);
    let wind_on = radius >= 4 && blunt_stalactite >= 0.6 && blunt_stalagmite >= 0.6;
    let wind = if wind_on {
        let speed = uniform_f(rng, 0.0, 0.3);
        let ang = rng.next_f64() * std::f64::consts::PI;
        Some((ang.sin() * speed, ang.cos() * speed, cy))
    } else {
        None
    };
    // Validation-lite: shrink radius until the origin circle is clear.
    let (mut ox, mut oy, mut oz, mut r) = (ox, cy, oz, radius);
    let mut tries = 0;
    while r > 1 && tries < 6 && !circle_air_ok(chunk, ox, oy, oz, r) {
        oy -= 1;
        r /= 2;
        tries += 1;
    }
    place_large_column(chunk, rng, ox, oy, oz, r, blunt_stalactite, true, wind);
    let (mut ox2, mut oy2, mut oz2, mut r2) = (ox, fy, oz, radius);
    let mut tries = 0;
    while r2 > 1 && tries < 6 && !circle_air_ok(chunk, ox2, oy2, oz2, r2) {
        oy2 += 1;
        r2 /= 2;
        tries += 1;
    }
    place_large_column(chunk, rng, ox2, oy2, oz2, r2, blunt_stalagmite, false, wind);
}

fn place_pointed_single(chunk: &mut Chunk, rng: &mut SplitMixRng, ox: i32, oy: i32, oz: i32) {
    match get(chunk, ox, oy, oz) {
        Some(b) if air_like(b) => {}
        _ => return,
    }
    let solid_at = |yy: i32| -> bool {
        match get(chunk, ox, yy, oz) {
            Some(b) => !air_like(b),
            None => false,
        }
    };
    let above = solid_at(oy + 1);
    let below = solid_at(oy - 1);
    let dir_y = match (above, below) {
        (true, true) => {
            if rng.next_boolean() {
                -1
            } else {
                1
            }
        }
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => return,
    };
    let mut height = 1;
    if rng.next_f32() < 0.2 {
        if let Some(b) = get(chunk, ox, oy + dir_y, oz) {
            if air_like(b) {
                height = 2;
            }
        }
    }
    place_pointed_column(chunk, ox, oy, oz, dir_y, height);
}


// --- Amethyst geode (beta.6.11, jar `eyd` GeodeFeature) -----------------
// Layer field is the sum of inverse-square-root distances to seed
// points plus a positional-noise term, thresholded into filling /
// inner / middle / outer shells; a crack branch can tunnel air
// through the shell. Buds sprout on inner-layer cells facing the
// cavity. Stream note: the jar's feature RNG is a JavaRandom; ours
// is the chunk SplitMix stream (distributions match).

fn geode_can_replace(b: Block) -> bool {
    // features_cannot_replace tag (approx: our modeled members).
    !matches!(
        b,
        Block::Bedrock
            | Block::ChestNorth
            | Block::ChestSouth
            | Block::ChestWest
            | Block::ChestEast
            | Block::TrappedChestNorth
            | Block::TrappedChestSouth
            | Block::TrappedChestWest
            | Block::TrappedChestEast
    )
}

fn geode_invalid(b: Block) -> bool {
    matches!(
        b,
        Block::Bedrock | Block::Water | Block::Lava | Block::Ice | Block::PackedIce
    )
}

fn inv_sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 100.0;
    }
    1.0 / x.sqrt()
}

fn place_geode(
    chunk: &mut Chunk,
    rng: &mut SplitMixRng,
    world_seed: u64,
    ox: i32,
    oy: i32,
    oz: i32,
) {
    // Distribution points (outer-wall offsets sampled per point,
    // point-offset bonus per point; jar `eyd` loop).
    let points_n = uniform_int(rng, 3, 4);
    let mut jrng = crate::javarandom::JavaRandom::new(world_seed as i64);
    let noise = crate::noise::NormalNoise::new(&mut jrng, -4, vec![1.0]);
    let p12 = points_n as f64 / 6.0;
    let t_fill = 1.0f64.sqrt().recip() * (1.0 / 1.7f64.sqrt());
    let t_inner = 1.0 / (2.2 + p12).sqrt();
    let t_middle = 1.0 / (3.2 + p12).sqrt();
    let t_outer = 1.0 / (4.2 + p12).sqrt();
    let crack_on = rng.next_f32() < 0.95;
    let crack_thresh = 1.0 / (2.0 + rng.next_f64() / 2.0 + if points_n > 3 { p12 } else { 0.0 }).sqrt();
    let mut pts: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut invalid = 0;
    for _ in 0..points_n {
        let dx = uniform_int(rng, 4, 6);
        let dy = uniform_int(rng, 4, 6);
        let dz = uniform_int(rng, 4, 6);
        let bonus = uniform_int(rng, 1, 2);
        let (px, py, pz) = (ox + dx, oy + dy, oz + dz);
        match get(chunk, px, py, pz) {
            Some(b) if b == Block::Air || geode_invalid(b) => {
                invalid += 1;
                if invalid > 1 {
                    return;
                }
            }
            None => {
                invalid += 1;
                if invalid > 1 {
                    return;
                }
            }
            _ => {}
        }
        pts.push((px, py, pz, bonus));
    }
    // Crack seed points (jar roll over 4 layouts).
    let mut crack_pts: Vec<(i32, i32, i32)> = Vec::new();
    if crack_on {
        let d30 = points_n * 2 + 1;
        let roll = rng.next_int_bound(4) as i32;
        let offs: [(i32, i32, i32); 3] = match roll {
            0 => [(d30, 7, 0), (d30, 5, 0), (d30, 1, 0)],
            1 => [(0, 7, d30), (0, 5, d30), (0, 1, d30)],
            2 => [(d30, 7, d30), (d30, 5, d30), (d30, 1, d30)],
            _ => [(0, 7, 0), (0, 5, 0), (0, 1, 0)],
        };
        for (dx, dy, dz) in offs {
            crack_pts.push((ox + dx, oy + dy, oz + dz));
        }
    }
    let mut placements: Vec<(i32, i32, i32)> = Vec::new();
    for cx in (ox - 16)..=(ox + 16) {
        for cy in (oy - 16)..=(oy + 16) {
            for cz in (oz - 16)..=(oz + 16) {
                let Some(cur) = get(chunk, cx, cy, cz) else { continue };
                if !geode_can_replace(cur) {
                    continue;
                }
                let nv = noise.get(cx as f64, cy as f64, cz as f64) * 0.05;
                let mut dist = 0.0f64;
                for &(px, py, pz, bonus) in &pts {
                    let d2 = ((cx - px) * (cx - px) + (cy - py) * (cy - py) + (cz - pz) * (cz - pz)) as f64;
                    dist += inv_sqrt(d2 + bonus as f64) + nv;
                }
                if dist < t_outer {
                    continue;
                }
                if crack_on && dist < t_fill {
                    let mut cd = 0.0f64;
                    for &(px, py, pz) in &crack_pts {
                        let d2 = ((cx - px) * (cx - px) + (cy - py) * (cy - py) + (cz - pz) * (cz - pz)) as f64;
                        cd += inv_sqrt(d2 + 2.0) + nv;
                    }
                    if cd >= crack_thresh {
                        set(chunk, cx, cy, cz, Block::Air);
                        continue;
                    }
                }
                if dist >= t_fill {
                    set(chunk, cx, cy, cz, Block::Air);
                } else if dist >= t_inner {
                    let alternate = rng.next_f32() < 0.083;
                    if alternate {
                        set(chunk, cx, cy, cz, Block::BuddingAmethyst);
                    } else {
                        set(chunk, cx, cy, cz, Block::AmethystBlock);
                    }
                    if alternate && rng.next_f32() < 0.35 {
                        placements.push((cx, cy, cz));
                    }
                } else if dist >= t_middle {
                    set(chunk, cx, cy, cz, Block::Calcite);
                } else {
                    set(chunk, cx, cy, cz, Block::SmoothBasalt);
                }
            }
        }
    }
    // Inner placements: buds/clusters sprouting into the cavity.
    let bud_kinds = [
        Block::SmallAmethystBud,
        Block::MediumAmethystBud,
        Block::LargeAmethystBud,
        Block::AmethystCluster,
    ];
    for (x, y, z) in placements {
        let bud = bud_kinds[rng.next_int_bound(4) as usize];
        for (dx, dy, dz) in [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)] {
            let (tx, ty, tz) = (x + dx, y + dy, z + dz);
            match get(chunk, tx, ty, tz) {
                Some(b) if air_like(b) => {
                    set(chunk, tx, ty, tz, bud);
                    break;
                }
                _ => {}
            }
        }
    }
}

/// Decorate one freshly generated chunk (called after the surface
/// pass, before trees, like the jar's feature steps): lava lakes,
/// ore veins, then springs. Deterministic per (seed, chunk, feature)
/// through the same hash64 domain the old ore pass used.
pub fn decorate(
    chunk: &mut Chunk,
    world_seed: u64,
    cx: i32,
    cz: i32,
    col_h: &[i32; CHUNK_X * CHUNK_Z],
    biome_at: &dyn Fn(usize, i32, usize) -> &'static str,
) {
    let base_x = cx.wrapping_mul(CHUNK_X as i32);
    let base_z = cz.wrapping_mul(CHUNK_Z as i32);
    let surface_java = |lx: i32, lz: i32| -> i32 {
        col_h[(lx.clamp(0, 15) as usize) * CHUNK_Z + lz.clamp(0, 15) as usize] - 64
    };
    let mut feat = 0u64;
    let mut next_rng = |feat: &mut u64| {
        *feat += 1;
        SplitMixRng::new(hash64(world_seed ^ 0x4F52, cx, cz, *feat))
    };

    // --- Lava lakes (lake_lava_underground rarity 9, then surface
    // rarity 200; deep_dark excluded by the biome gate). ----------
    {
        let mut rng = next_rng(&mut feat);
        if rng.next_int_bound(9) == 0 {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, 0, MAX_Y);
            let biome = biome_at(lx as usize, y, lz as usize);
            if Gate::NoDeepDark.allows(biome) {
                // Environment scan down (<=32 steps) to the first
                // non-air block, then the surface-relative threshold
                // (>=5 below the ocean floor).
                let floor = surface_java(lx, lz);
                let mut found = None;
                for step in 0..32 {
                    let yy = y - step;
                    if yy - 5 < MIN_Y {
                        break;
                    }
                    if let Some(b) = get(chunk, lx, yy, lz) {
                        if !is_air(b) {
                            found = Some(yy);
                            break;
                        }
                    }
                }
                if let Some(fy) = found {
                    if fy - floor <= -5 {
                        place_lake(chunk, &mut rng, base_x + lx, fy, base_z + lz, base_x, base_z, Block::Lava);
                    }
                }
            }
        }
    }
    {
        let mut rng = next_rng(&mut feat);
        if rng.next_int_bound(200) == 0 {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = surface_java(lx, lz);
            let biome = biome_at(lx as usize, y, lz as usize);
            if Gate::NoDeepDark.allows(biome) {
                place_lake(chunk, &mut rng, base_x + lx, y, base_z + lz, base_x, base_z, Block::Lava);
            }
        }
    }

    // --- Ore veins -------------------------------------------------
    for def in ORE_DEFS {
        let mut rng = next_rng(&mut feat);
        let tries = def.attempt.tries(&mut rng);
        for _ in 0..tries {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = def.height.sample(&mut rng);
            let biome = biome_at(lx as usize, y.clamp(MIN_Y, MAX_Y), lz as usize);
            if !def.gate.allows(biome) {
                continue;
            }
            place_ore(
                chunk,
                &mut rng,
                base_x + lx,
                y,
                base_z + lz,
                base_x,
                base_z,
                def,
                &surface_java,
            );
        }
    }

    // --- Springs ---------------------------------------------------
    // Water spring: count 25, uniform above_bottom+0..192.
    {
        let mut rng = next_rng(&mut feat);
        for _ in 0..25 {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, MIN_Y, 192);
            let biome = biome_at(lx as usize, y, lz as usize);
            if !Gate::NoDeepDark.allows(biome) {
                continue;
            }
            place_spring(chunk, lx, y, lz, Block::Water, SPRING_WATER_VALID, true, 4, 1);
        }
    }
    // Lava spring: count 20, very_biased_to_bottom inner 8.
    {
        let mut rng = next_rng(&mut feat);
        for _ in 0..20 {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = Height::VeryBiasedBottom(MIN_Y, MAX_Y - 8, 8).sample(&mut rng);
            let biome = biome_at(lx as usize, y, lz as usize);
            if !Gate::NoDeepDark.allows(biome) {
                continue;
            }
            place_spring(chunk, lx, y, lz, Block::Lava, SPRING_LAVA_VALID, true, 4, 1);
        }
    }
    // Frozen lava spring (frozen peaks / grove / snowy slopes):
    // valid blocks are the snow pack only.
    {
        let mut rng = next_rng(&mut feat);
        for _ in 0..20 {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = Height::VeryBiasedBottom(MIN_Y, MAX_Y - 8, 8).sample(&mut rng);
            let biome = biome_at(lx as usize, y, lz as usize);
            if !matches!(biome, "frozen_peaks" | "grove" | "jagged_peaks" | "snowy_slopes") {
                continue;
            }
            place_spring(chunk, lx, y, lz, Block::Lava, SPRING_LAVA_FROZEN_VALID, true, 4, 1);
        }
    }

    // --- Cave micro-features (beta.6.9) ------------------------------
    // Glow lichen: uniform count 104..157, underground (origin at
    // least 13 below the ocean floor), all base biomes.
    {
        let mut rng = next_rng(&mut feat);
        let tries = uniform_int(&mut rng, 104, 157);
        for _ in 0..tries {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, MIN_Y, 256);
            let floor_java = col_h[lx as usize * CHUNK_Z + lz as usize] - 64;
            if y > floor_java - 13 {
                continue;
            }
            place_lichen(chunk, &mut rng, lx, y, lz);
        }
    }
    // Dripstone cluster / large dripstone / pointed dripstone:
    // dripstone_caves only.
    {
        let mut rng = next_rng(&mut feat);
        let tries = uniform_int(&mut rng, 48, 96);
        for _ in 0..tries {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, MIN_Y, 256);
            if biome_at(lx as usize, y, lz as usize) != "dripstone_caves" {
                continue;
            }
            place_dripstone_cluster(chunk, &mut rng, lx, y, lz);
        }
    }
    {
        let mut rng = next_rng(&mut feat);
        let tries = uniform_int(&mut rng, 10, 48);
        for _ in 0..tries {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, MIN_Y, 256);
            if biome_at(lx as usize, y, lz as usize) != "dripstone_caves" {
                continue;
            }
            place_large_dripstone(chunk, &mut rng, lx, y, lz);
        }
    }
    {
        let mut rng = next_rng(&mut feat);
        let tries = uniform_int(&mut rng, 192, 256) * uniform_int(&mut rng, 1, 5);
        for _ in 0..tries {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, MIN_Y, 256);
            if biome_at(lx as usize, y, lz as usize) != "dripstone_caves" {
                continue;
            }
            place_pointed_single(chunk, &mut rng, lx, y, lz);
        }
    }
    // Amethyst geode: rarity 24, height uniform[-58..30], all base
    // biomes (jar placed_feature `amethyst_geode`).
    {
        let mut rng = next_rng(&mut feat);
        if rng.next_int_bound(24) == 0 {
            let lx = rng.next_int_bound(CHUNK_X as u32) as i32;
            let lz = rng.next_int_bound(CHUNK_Z as u32) as i32;
            let y = sample_inclusive(&mut rng, -58, 30);
            place_geode(chunk, &mut rng, world_seed, lx, y, lz);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_providers_stay_in_bounds() {
        let mut rng = SplitMixRng::new(42);
        for _ in 0..2000 {
            let u = Height::Uniform(-64, 16).sample(&mut rng);
            assert!((-64..=16).contains(&u), "uniform {u}");
            let t = Height::Trapezoid(-16, 112, 0).sample(&mut rng);
            assert!((-16..=112).contains(&t), "trapezoid {t}");
            let tp = Height::Trapezoid(0, 100, 40).sample(&mut rng);
            assert!((0..=100).contains(&tp), "trapezoid plateau {tp}");
            let vb = Height::VeryBiasedBottom(-64, 311, 8).sample(&mut rng);
            assert!((-64..=311).contains(&vb), "very biased {vb}");
            let bb = Height::BiasedBottom(0, 50, 5).sample(&mut rng);
            assert!((0..=50).contains(&bb), "biased {bb}");
        }
    }

    #[test]
    fn trapezoid_peaks_midrange() {
        // Triangle distribution: samples cluster mid-range.
        let mut rng = SplitMixRng::new(1234);
        let (mut lo, mut mid, mut hi) = (0, 0, 0);
        for _ in 0..6000 {
            let v = Height::Trapezoid(0, 100, 0).sample(&mut rng);
            if v < 25 {
                lo += 1;
            } else if v > 75 {
                hi += 1;
            } else {
                mid += 1;
            }
        }
        assert!(mid > lo + hi, "trapezoid should peak mid: lo={lo} mid={mid} hi={hi}");
    }

    #[test]
    fn ore_defs_cover_jar_counts() {
        // Iron upper is the widest ore scatter in the overworld.
        let iron_upper = ORE_DEFS.iter().find(|d| d.size == 9 && matches!(d.height, Height::Trapezoid(80, 384, 0))).expect("iron upper def");
        assert!(matches!(iron_upper.attempt, Attempt::Count(90)));
        let emerald = ORE_DEFS.iter().find(|d| matches!(d.height, Height::Trapezoid(-16, 480, 0))).expect("emerald def");
        assert!(matches!(emerald.attempt, Attempt::Count(100)));
        assert_eq!(emerald.gate, Gate::EmeraldBiomes);
    }

    #[test]
    fn lake_places_in_cave_pocket() {
        let mut chunk = Chunk::new();
        // Solid rock with a wide air pocket above the fluid level
        // (Java 56 == index 120): below-level rim is rock, above-level
        // rim is open cave air — the jar validation passes.
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..120 {
                    chunk.set(x, y, z, Block::Stone);
                }
            }
        }
        let mut rng = SplitMixRng::new(99);
        assert!(place_lake(&mut chunk, &mut rng, 8, 56, 8, 0, 0, Block::Lava));
        // Some lava must exist in the lower blob band.
        let lava = (112..120).any(|y| (0..16).any(|x| (0..16).any(|z| chunk.get(x, y, z) == Block::Lava)));
        assert!(lava, "lake must place lava cells");
    }

    #[test]
    fn geode_carves_layers_in_solid_rock() {
        let mut chunk = Chunk::new();
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..384 {
                    chunk.set(x, y, z, Block::Stone);
                }
            }
        }
        let mut rng = SplitMixRng::new(2024);
        place_geode(&mut chunk, &mut rng, 1337, 8, 0, 8);
        let (mut air, mut calcite, mut basalt, mut amethyst) = (0, 0, 0, 0);
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..384 {
                    match chunk.get(x, y, z) {
                        Block::Air => air += 1,
                        Block::Calcite => calcite += 1,
                        Block::SmoothBasalt => basalt += 1,
                        Block::AmethystBlock | Block::BuddingAmethyst => amethyst += 1,
                        _ => {}
                    }
                }
            }
        }
        eprintln!("geode air={air} calcite={calcite} basalt={basalt} amethyst={amethyst}");
        assert!(air > 10, "geode cavity must carve air, got {air}");
        assert!(calcite > 0, "calcite middle layer must exist");
        assert!(basalt > 0, "smooth basalt outer layer must exist");
    }

    #[test]
    fn lichen_spreads_on_cave_walls() {
        let mut chunk = Chunk::new();
        // Stone everything, air pocket in the middle (index space).
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..160 {
                    chunk.set(x, y, z, Block::Stone);
                }
            }
        }
        for x in 5..11 {
            for z in 5..11 {
                for y in 104..112 {
                    chunk.set(x, y, z, Block::Air);
                }
            }
        }
        let mut rng = SplitMixRng::new(4242);
        place_lichen(&mut chunk, &mut rng, 7, 44, 7);
        let mut found = 0;
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..160 {
                    if chunk.get(x, y, z) == Block::GlowLichen {
                        found += 1;
                    }
                }
            }
        }
        assert!(found >= 1, "lichen must place on pocket walls, got {found}");
    }

    #[test]
    fn dripstone_cluster_and_pointed_grow() {
        let mut chunk = Chunk::new();
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..160 {
                    chunk.set(x, y, z, Block::Stone);
                }
            }
        }
        // Tall air shaft: floor top at Java 36 (index 100), ceiling
        // bottom at Java 51 (index 115).
        for x in 2..14 {
            for z in 2..14 {
                for y in 100..115 {
                    chunk.set(x, y, z, Block::Air);
                }
            }
        }
        let mut rng = SplitMixRng::new(777);
        place_dripstone_cluster(&mut chunk, &mut rng, 8, 43, 8);
        place_pointed_single(&mut chunk, &mut rng, 3, 49, 3);
        let (mut drip, mut pointed) = (0, 0);
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..160 {
                    match chunk.get(x, y, z) {
                        Block::DripstoneBlock => drip += 1,
                        Block::PointedDripstone => pointed += 1,
                        _ => {}
                    }
                }
            }
        }
        eprintln!("cluster drip={drip} pointed={pointed}");
        assert!(drip >= 1, "cluster must place dripstone blocks");
        assert!(pointed >= 1, "pointed column must grow");
    }

    #[test]
    fn spring_places_in_pocket() {
        let mut chunk = Chunk::new();
        // Solid rock pocket: floor two deep, walls around, one air
        // neighbor above (the hole), origin air.
        for x in 6..=10 {
            for z in 6..=10 {
                for y in 96..=102 {
                    chunk.set(x, y, z, Block::Stone);
                }
            }
        }
        chunk.set(8, 100, 8, Block::Air); // origin (index y 100 = Java 36)
        chunk.set(8, 101, 8, Block::Air); // hole above
        // closed walls: sides stay stone, so rocks=4 (N/S/E/W stone),
        // holes=1 (air above). Wait: above counted among neighbors.
        assert!(place_spring(&mut chunk, 8, 36, 8, Block::Water, SPRING_WATER_VALID, true, 4, 1));
        assert_eq!(chunk.get(8, 100, 8), Block::Water);
    }
}
