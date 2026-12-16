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
