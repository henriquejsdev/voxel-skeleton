//! Mineshaft structures (beta.6.8): jar `MineshaftStructure` (fht)
//! + `MineshaftPiece` (fhs) transcription. Placement is the
//! `mineshafts` structure set (random_spread spacing 1, salt 0,
//! frequency 0.004 legacy_type_3); generation RNG is the decoration
//! seed for step UNDERGROUND_STRUCTURES (3). Pieces: root room
//! (fhs$d), corridors (fhs$a), junctions (fhs$b), cave shafts
//! (fhs$e), screened against density-air shells like the jar.
//! Mesa Y-adjustment, loot tables and spawner placement are
//! approximated/skipped (documented in the manifest).

use crate::block::Block;
use crate::javarandom::JavaRandom;
use crate::world::{Chunk, World, CHUNK_X, CHUNK_Y, CHUNK_Z};

const MIN_Y: i32 = -64;
const MAX_Y: i32 = 319;

/// LegacyRandomSource-flavored wrapper over our exact JavaRandom
/// (jar `eur`/`bgr` surface used by evp: g/i/j/a(bound)/setSeed).
struct LegacyRng(JavaRandom);

impl LegacyRng {
    fn new() -> Self {
        Self(JavaRandom::new(0))
    }
    fn set_seed(&mut self, seed: i64) {
        self.0.set_seed(seed);
    }
    fn next_long(&mut self) -> i64 {
        self.0.next_long()
    }
    fn next_double(&mut self) -> f64 {
        self.0.next_double()
    }
    fn next_float(&mut self) -> f32 {
        self.0.next_float()
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        self.0.next_int_bound(bound)
    }
    fn next_boolean(&mut self) -> bool {
        self.0.next_boolean()
    }
}

/// Decoration-seed formula (jar `evp.a(seed, x, z, salt)`).
fn deco_seed(seed: i64, x: i32, z: i32, salt: i32) -> i64 {
    (x as i64)
        .wrapping_mul(341_873_128_712)
        .wrapping_add((z as i64).wrapping_mul(132_897_987_541))
        .wrapping_add(seed)
        .wrapping_add(salt as i64)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dir {
    North,
    South,
    West,
    East,
}

fn dir_vec(d: Dir) -> (i32, i32, i32) {
    match d {
        Dir::North => (0, 0, -1),
        Dir::South => (0, 0, 1),
        Dir::West => (-1, 0, 0),
        Dir::East => (1, 0, 0),
    }
}

fn random_horizontal(rng: &mut LegacyRng) -> Dir {
    match rng.next_int(4) {
        0 => Dir::North,
        1 => Dir::South,
        2 => Dir::West,
        _ => Dir::East,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MType {
    Normal,
    Mesa,
}

impl MType {
    fn planks(self) -> Block {
        match self {
            MType::Normal => Block::Planks,
            MType::Mesa => Block::DarkOakPlanks,
        }
    }
    fn fence(self) -> Block {
        match self {
            MType::Normal => Block::OakFence,
            MType::Mesa => Block::DarkOakFence,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct BBox {
    minx: i32,
    miny: i32,
    minz: i32,
    maxx: i32,
    maxy: i32,
    maxz: i32,
}

impl BBox {
    fn new(x1: i32, y1: i32, z1: i32, x2: i32, y2: i32, z2: i32) -> Self {
        Self {
            minx: x1.min(x2),
            miny: y1.min(y2),
            minz: z1.min(z2),
            maxx: x1.max(x2),
            maxy: y1.max(y2),
            maxz: z1.max(z2),
        }
    }
    fn translated(self, x: i32, y: i32, z: i32) -> Self {
        Self::new(
            self.minx + x,
            self.miny + y,
            self.minz + z,
            self.maxx + x,
            self.maxy + y,
            self.maxz + z,
        )
    }
    fn x_size(&self) -> i32 {
        self.maxx - self.minx + 1
    }
    fn y_size(&self) -> i32 {
        self.maxy - self.miny + 1
    }
    fn z_size(&self) -> i32 {
        self.maxz - self.minz + 1
    }
    fn intersects(&self, o: &BBox) -> bool {
        self.maxx >= o.minx
            && self.minx <= o.maxx
            && self.maxz >= o.minz
            && self.minz <= o.maxz
            && self.maxy >= o.miny
            && self.miny <= o.maxy
    }
}

#[derive(Clone, Debug)]
enum PieceKind {
    Room { entrances: Vec<BBox> },
    Corridor { has_rails: bool, spider: bool, segments: i32 },
    Junction { entry: Dir, tall: bool },
    CaveShaft,
}

#[derive(Clone, Debug)]
struct Piece {
    kind: PieceKind,
    bbox: BBox,
    orient: Option<Dir>,
    depth: i32,
    mtype: MType,
}

impl Piece {
    /// Local (x,y,z) -> world Java coords (jar `ffs.b` transform).
    fn to_world(&self, lx: i32, ly: i32, lz: i32) -> (i32, i32, i32) {
        let bb = &self.bbox;
        match self.orient {
            None => (bb.minx + lx, bb.miny + ly, bb.minz + lz),
            Some(Dir::North) => (bb.minx + lx, bb.miny + ly, bb.maxz - lz),
            Some(Dir::South) => (bb.minx + lx, bb.miny + ly, bb.minz + lz),
            Some(Dir::West) => (bb.minx + lz, bb.miny + ly, bb.minz + lx),
            Some(Dir::East) => (bb.maxx - lz, bb.miny + ly, bb.minz + lx),
        }
    }
}

/// Placement: random_spread spacing 1 + legacy_type_3 frequency,
/// then the weighted structure pick + biome gates (jar structure
/// set `mineshafts`). Returns generation RNG seeded for pieces.
fn mineshaft_start(
    world: &World,
    world_seed: i64,
    scx: i32,
    scz: i32,
) -> Option<(MType, LegacyRng)> {
    // legacy_type_3 frequency roll (jar fgl.b).
    let mut fr = LegacyRng::new();
    fr.set_seed(world_seed);
    let a = fr.next_long();
    let b = fr.next_long();
    fr.set_seed((scx as i64).wrapping_mul(a) ^ (scz as i64).wrapping_mul(b) ^ world_seed);
    if fr.next_double() >= 0.004 {
        return None;
    }
    // Generation stream (decoration seed, step UNDERGROUND_STRUCTURES=3).
    let mut g = LegacyRng::new();
    g.set_seed(deco_seed(world_seed, scx, scz, 3));
    let pick = g.next_int(2); // weights 1+1 in JSON order
    let mtype = if pick == 0 { MType::Normal } else { MType::Mesa };
    // Biome gate at the start corner, Y=50 (3D biome approximation).
    let biome = world.jar_biome_at(scx * 16, 50, scz * 16);
    let ok = match mtype {
        MType::Normal => !matches!(
            biome,
            "badlands"
                | "eroded_badlands"
                | "wooded_badlands"
                | "deep_dark"
                | "pale_garden"
                | "the_void"
                | "the_end"
                | "crimson_forest"
                | "nether_wastes"
                | "soul_sand_valley"
                | "basalt_deltas"
                | "warped_forest"
        ),
        MType::Mesa => matches!(biome, "badlands" | "eroded_badlands" | "wooded_badlands"),
    };
    if ok {
        Some((mtype, g))
    } else {
        None
    }
}

fn corridor_find(
    rng: &mut LegacyRng,
    pieces: &[Piece],
    x: i32,
    y: i32,
    z: i32,
    dir: Dir,
) -> Option<BBox> {
    let mut att = rng.next_int(3) + 2;
    while att > 0 {
        let len = att * 5;
        let bb = match dir {
            Dir::North => BBox::new(x, y, z - (len - 1), x + 2, y + 2, z),
            Dir::South => BBox::new(x, y, z, x + 2, y + 2, z + len - 1),
            Dir::West => BBox::new(x - (len - 1), y, z, x, y + 2, z + 2),
            Dir::East => BBox::new(x, y, z, x + len - 1, y + 2, z + 2),
        };
        if pieces.iter().any(|p| p.bbox.intersects(&bb)) {
            att -= 1;
            continue;
        }
        return Some(bb);
    }
    None
}

fn junction_find(
    rng: &mut LegacyRng,
    pieces: &[Piece],
    x: i32,
    y: i32,
    z: i32,
    dir: Dir,
) -> Option<BBox> {
    let h = if rng.next_int(4) == 0 { 6 } else { 2 };
    let bb = match dir {
        Dir::North => BBox::new(x - 1, y, z - 4, x + 3, y + h, z),
        Dir::South => BBox::new(x - 1, y, z, x + 3, y + h, z + 4),
        Dir::West => BBox::new(x - 4, y, z - 1, x, y + h, z + 3),
        Dir::East => BBox::new(x, y, z - 1, x + 4, y + h, z + 3),
    };
    if pieces.iter().any(|p| p.bbox.intersects(&bb)) {
        None
    } else {
        Some(bb)
    }
}

fn caveshaft_find(
    pieces: &[Piece],
    x: i32,
    y: i32,
    z: i32,
    dir: Dir,
) -> Option<BBox> {
    let bb = match dir {
        Dir::North => BBox::new(x, y - 5, z - 8, x + 2, y + 2, z),
        Dir::South => BBox::new(x, y - 5, z, x + 2, y + 2, z + 8),
        Dir::West => BBox::new(x - 8, y - 5, z, x, y + 2, z + 2),
        Dir::East => BBox::new(x, y - 5, z, x + 8, y + 2, z + 2),
    };
    if pieces.iter().any(|p| p.bbox.intersects(&bb)) {
        None
    } else {
        Some(bb)
    }
}

/// Jar `fhs.a(parent, pieces, rng, x, y, z, dir, wrap_depth)`:
/// depth/range gates, type roll, add + recurse children.
fn try_add(
    pieces: &mut Vec<Piece>,
    rng: &mut LegacyRng,
    parent_idx: usize,
    x: i32,
    y: i32,
    z: i32,
    dir: Dir,
    wrap_depth: i32,
) -> Option<usize> {
    if wrap_depth > 8 {
        return None;
    }
    let (pmx, pmz) = (pieces[parent_idx].bbox.minx, pieces[parent_idx].bbox.minz);
    if (x - pmx).abs() > 80 || (z - pmz).abs() > 80 {
        return None;
    }
    let depth = wrap_depth + 1;
    let mtype = pieces[parent_idx].mtype;
    let roll = rng.next_int(100);
    let idx = if roll >= 80 {
        let bb = junction_find(rng, pieces, x, y, z, dir)?;
        pieces.push(Piece {
            kind: PieceKind::Junction { entry: dir, tall: bb.y_size() > 3 },
            bbox: bb,
            orient: None,
            depth,
            mtype,
        });
        pieces.len() - 1
    } else if roll >= 70 {
        let bb = caveshaft_find(pieces, x, y, z, dir)?;
        pieces.push(Piece {
            kind: PieceKind::CaveShaft,
            bbox: bb,
            orient: Some(dir),
            depth,
            mtype,
        });
        pieces.len() - 1
    } else {
        let bb = corridor_find(rng, pieces, x, y, z, dir)?;
        let has_rails = rng.next_int(3) == 0;
        let spider = !has_rails && rng.next_int(23) == 0;
        let segments = match dir {
            Dir::North | Dir::South => bb.z_size() / 5,
            Dir::West | Dir::East => bb.x_size() / 5,
        };
        pieces.push(Piece {
            kind: PieceKind::Corridor { has_rails, spider, segments },
            bbox: bb,
            orient: Some(dir),
            depth,
            mtype,
        });
        pieces.len() - 1
    };
    generate_children(pieces, rng, idx);
    Some(idx)
}

fn generate_children(pieces: &mut Vec<Piece>, rng: &mut LegacyRng, idx: usize) {
    let piece = pieces[idx].clone();
    let bb = piece.bbox;
    let depth = piece.depth;
    let mtype = piece.mtype;
    let _ = mtype;
    match &piece.kind {
        PieceKind::Room { .. } => {
            let hs = bb.y_size() - 3 - 1;
            let hs = if hs <= 0 { 1 } else { hs };
            // North wall (iz.c), South (iz.d), West (iz.e), East (iz.f).
            let mut s = 0;
            while s < bb.x_size() {
                let size = bb.x_size();
                s += rng.next_int(size);
                if s + 3 > size {
                    break;
                }
                let y = bb.miny + rng.next_int(hs) + 1;
                if let Some(ci) = try_add(pieces, rng, idx, bb.minx + s, y, bb.minz - 1, Dir::North, depth) {
                    let cb = pieces[ci].bbox;
                    if let PieceKind::Room { entrances } = &mut pieces[idx].kind {
                        entrances.push(BBox::new(cb.minx, cb.miny, bb.minz, cb.maxx, cb.maxy, bb.minz + 1));
                    }
                }
                s += 4;
            }
            let mut s = 0;
            while s < bb.x_size() {
                let size = bb.x_size();
                s += rng.next_int(size);
                if s + 3 > size {
                    break;
                }
                let y = bb.miny + rng.next_int(hs) + 1;
                if let Some(ci) = try_add(pieces, rng, idx, bb.minx + s, y, bb.maxz + 1, Dir::South, depth) {
                    let cb = pieces[ci].bbox;
                    if let PieceKind::Room { entrances } = &mut pieces[idx].kind {
                        entrances.push(BBox::new(cb.minx, cb.miny, bb.maxz - 1, cb.maxx, cb.maxy, bb.maxz));
                    }
                }
                s += 4;
            }
            let mut s = 0;
            while s < bb.z_size() {
                let size = bb.z_size();
                s += rng.next_int(size);
                if s + 3 > size {
                    break;
                }
                let y = bb.miny + rng.next_int(hs) + 1;
                if let Some(ci) = try_add(pieces, rng, idx, bb.minx - 1, y, bb.minz + s, Dir::West, depth) {
                    let cb = pieces[ci].bbox;
                    if let PieceKind::Room { entrances } = &mut pieces[idx].kind {
                        entrances.push(BBox::new(bb.minx, cb.miny, cb.minz, bb.minx + 1, cb.maxy, cb.maxz));
                    }
                }
                s += 4;
            }
            let mut s = 0;
            while s < bb.z_size() {
                let size = bb.z_size();
                s += rng.next_int(size);
                if s + 3 > size {
                    break;
                }
                let y = bb.miny + rng.next_int(hs) + 1;
                if let Some(ci) = try_add(pieces, rng, idx, bb.maxx + 1, y, bb.minz + s, Dir::East, depth) {
                    let cb = pieces[ci].bbox;
                    if let PieceKind::Room { entrances } = &mut pieces[idx].kind {
                        entrances.push(BBox::new(bb.maxx - 1, cb.miny, cb.minz, bb.maxx, cb.maxy, cb.maxz));
                    }
                }
                s += 4;
            }
        }
        PieceKind::Corridor { .. } => {
            let roll = rng.next_int(4);
            if let Some(orient) = piece.orient {
                let y = |rng: &mut LegacyRng| bb.miny - 1 + rng.next_int(3);
                match orient {
                    Dir::North => {
                        if roll <= 1 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx, yy, bb.minz - 1, Dir::North, depth);
                        } else if roll == 2 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx - 1, yy, bb.minz, Dir::West, depth);
                        } else {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.maxx + 1, yy, bb.minz, Dir::East, depth);
                        }
                    }
                    Dir::South => {
                        if roll <= 1 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx, yy, bb.maxz + 1, Dir::South, depth);
                        } else if roll == 2 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.maxx + 1, yy, bb.maxz - 3, Dir::East, depth);
                        } else {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx - 1, yy, bb.maxz - 3, Dir::West, depth);
                        }
                    }
                    Dir::East => {
                        if roll <= 1 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.maxx + 1, yy, bb.minz, Dir::East, depth);
                        } else if roll == 2 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx, yy, bb.minz - 1, Dir::North, depth);
                        } else {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx, yy, bb.maxz + 1, Dir::South, depth);
                        }
                    }
                    Dir::West => {
                        if roll <= 1 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.minx - 1, yy, bb.minz, Dir::West, depth);
                        } else if roll == 2 {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.maxx - 3, yy, bb.minz - 1, Dir::North, depth);
                        } else {
                            let yy = y(rng);
                            try_add(pieces, rng, idx, bb.maxx - 3, yy, bb.maxz + 1, Dir::South, depth);
                        }
                    }
                }
            }
            if depth < 8 {
                if matches!(piece.orient, Some(Dir::North) | Some(Dir::South)) {
                    let mut z = bb.minz + 3;
                    while z + 3 <= bb.maxz {
                        let r = rng.next_int(5);
                        if r == 0 {
                            try_add(pieces, rng, idx, bb.minx - 1, bb.miny, z, Dir::West, depth + 1);
                        } else if r == 1 {
                            try_add(pieces, rng, idx, bb.maxx + 1, bb.miny, z, Dir::East, depth + 1);
                        }
                        z += 5;
                    }
                } else if piece.orient.is_some() {
                    let mut x = bb.minx + 3;
                    while x + 3 <= bb.maxx {
                        let r = rng.next_int(5);
                        if r == 0 {
                            try_add(pieces, rng, idx, x, bb.miny, bb.minz - 1, Dir::North, depth + 1);
                        } else if r == 1 {
                            try_add(pieces, rng, idx, x, bb.miny, bb.maxz + 1, Dir::South, depth + 1);
                        }
                        x += 5;
                    }
                }
            }
        }
        PieceKind::Junction { entry, tall } => {
            let branches: [(i32, i32, i32, Dir); 3] = match entry {
                Dir::North => [
                    (bb.minx + 1, bb.miny, bb.minz - 1, Dir::North),
                    (bb.minx - 1, bb.miny, bb.minz + 1, Dir::West),
                    (bb.maxx + 1, bb.miny, bb.minz + 1, Dir::East),
                ],
                Dir::South => [
                    (bb.minx + 1, bb.miny, bb.maxz + 1, Dir::South),
                    (bb.minx - 1, bb.miny, bb.minz + 1, Dir::West),
                    (bb.maxx + 1, bb.miny, bb.minz + 1, Dir::East),
                ],
                Dir::East => [
                    (bb.minx + 1, bb.miny, bb.minz - 1, Dir::North),
                    (bb.minx + 1, bb.miny, bb.maxz + 1, Dir::South),
                    (bb.minx - 1, bb.miny, bb.minz + 1, Dir::West),
                ],
                Dir::West => [
                    (bb.minx + 1, bb.miny, bb.minz - 1, Dir::North),
                    (bb.minx + 1, bb.miny, bb.maxz + 1, Dir::South),
                    (bb.maxx + 1, bb.miny, bb.minz + 1, Dir::East),
                ],
            };
            for (x, y, z, d) in branches {
                try_add(pieces, rng, idx, x, y, z, d, depth);
            }
            if *tall {
                if rng.next_boolean() {
                    try_add(pieces, rng, idx, bb.minx + 1, bb.miny + 4, bb.minz - 1, Dir::North, depth);
                }
                if rng.next_boolean() {
                    try_add(pieces, rng, idx, bb.minx - 1, bb.miny + 4, bb.minz + 1, Dir::West, depth);
                }
                if rng.next_boolean() {
                    try_add(pieces, rng, idx, bb.maxx + 1, bb.miny + 4, bb.minz + 1, Dir::East, depth);
                }
                if rng.next_boolean() {
                    try_add(pieces, rng, idx, bb.minx + 1, bb.miny + 4, bb.maxz + 1, Dir::South, depth);
                }
            }
        }
        PieceKind::CaveShaft => {
            if let Some(orient) = piece.orient {
                match orient {
                    Dir::North => {
                        try_add(pieces, rng, idx, bb.minx, bb.miny, bb.minz - 1, Dir::North, depth);
                    }
                    Dir::South => {
                        try_add(pieces, rng, idx, bb.minx, bb.miny, bb.maxz + 1, Dir::South, depth);
                    }
                    Dir::East => {
                        try_add(pieces, rng, idx, bb.minx - 1, bb.miny, bb.minz, Dir::East, depth);
                    }
                    Dir::West => {
                        try_add(pieces, rng, idx, bb.maxx + 1, bb.miny, bb.minz, Dir::West, depth);
                    }
                }
            }
        }
    }
}

/// Generates the full piece tree for one start chunk.
fn generate_tree(
    world_seed: i64,
    scx: i32,
    scz: i32,
    mtype: MType,
    rng: &mut LegacyRng,
) -> Vec<Piece> {
    let sx = scx * 16 + 2;
    let sz = scz * 16 + 2;
    let _ = world_seed;
    let bbox = BBox::new(
        sx,
        50,
        sz,
        sx + 7 + rng.next_int(6),
        54 + rng.next_int(6),
        sz + 7 + rng.next_int(6),
    );
    let mut pieces = vec![Piece {
        kind: PieceKind::Room { entrances: Vec::new() },
        bbox,
        orient: None,
        depth: 0,
        mtype,
    }];
    generate_children(&mut pieces, rng, 0);
    pieces
}

// ---- placement into a chunk -----------------------------------------

struct Placer<'a> {
    chunk: &'a mut Chunk,
    base_x: i32,
    base_z: i32,
    world: &'a World,
    mtype: MType,
}

impl<'a> Placer<'a> {
    fn get(&self, x: i32, y: i32, z: i32) -> Block {
        let (lx, lz) = (x - self.base_x, z - self.base_z);
        let iy = y - MIN_Y;
        if (0..CHUNK_X as i32).contains(&lx)
            && (0..CHUNK_Z as i32).contains(&lz)
            && (0..CHUNK_Y as i32).contains(&iy)
        {
            self.chunk.get(lx as usize, iy as usize, lz as usize)
        } else {
            Block::Air
        }
    }
    fn protected(&self, b: Block) -> bool {
        b == Block::Bedrock || b == self.mtype.planks() || b == self.mtype.fence()
    }
    fn place(&mut self, x: i32, y: i32, z: i32, block: Block) {
        let (lx, lz) = (x - self.base_x, z - self.base_z);
        let iy = y - MIN_Y;
        if !(0..CHUNK_X as i32).contains(&lx)
            || !(0..CHUNK_Z as i32).contains(&lz)
            || !(0..CHUNK_Y as i32).contains(&iy)
        {
            return;
        }
        let cur = self.chunk.get(lx as usize, iy as usize, lz as usize);
        if self.protected(cur) {
            return;
        }
        self.chunk.set(lx as usize, iy as usize, lz as usize, block);
    }
    fn is_air(&self, x: i32, y: i32, z: i32) -> bool {
        self.get(x, y, z) == Block::Air
    }
    fn solid_face_count(&self, x: i32, y: i32, z: i32) -> i32 {
        let mut n = 0;
        for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let b = self.get(x + dx, y + dy, z + dz);
            if b != Block::Air && b != Block::Water && b != Block::Lava {
                n += 1;
            }
        }
        n
    }
    fn below_solid(&self, x: i32, y: i32, z: i32) -> bool {
        // Vanilla `b(...)`: cell is below the surface heightmap.
        // Approximation: the block under the cell is a solid here.
        let b = self.get(x, y - 1, z);
        b != Block::Air && b != Block::Water && b != Block::Lava
    }
    fn fill_local(
        &mut self,
        piece: &Piece,
        x1: i32, y1: i32, z1: i32,
        x2: i32, y2: i32, z2: i32,
        shell: Block,
        inner: Block,
        ignore_air: bool,
    ) {
        for lx in x1..=x2 {
            for ly in y1..=y2 {
                for lz in z1..=z2 {
                    let (wx, wy, wz) = piece.to_world(lx, ly, lz);
                    let border = lx == x1 || lx == x2 || ly == y1 || ly == y2 || lz == z1 || lz == z2;
                    let state = if border { shell } else { inner };
                    if ignore_air && self.is_air(wx, wy, wz) {
                        continue;
                    }
                    self.place(wx, wy, wz, state);
                }
            }
        }
    }
    fn fill_world(
        &mut self,
        x1: i32, y1: i32, z1: i32,
        x2: i32, y2: i32, z2: i32,
        shell: Block,
        inner: Block,
        ignore_air: bool,
    ) {
        for x in x1..=x2 {
            for y in y1..=y2 {
                for z in z1..=z2 {
                    let border = x == x1 || x == x2 || y == y1 || y == y2 || z == z1 || z == z2;
                    let state = if border { shell } else { inner };
                    if ignore_air && self.is_air(x, y, z) {
                        continue;
                    }
                    self.place(x, y, z, state);
                }
            }
        }
    }
    fn screened(&self, bb: &BBox) -> bool {
        // Jar `a(dwp, bb)`: any air on the expanded shell (density
        // air outside this chunk) skips the piece entirely.
        let air = |x: i32, y: i32, z: i32, this: &Self| -> bool {
            if y < MIN_Y || y > MAX_Y {
                true
            } else {
                let (lx, lz) = (x - this.base_x, z - this.base_z);
                if (0..CHUNK_X as i32).contains(&lx)
                    && (0..CHUNK_Z as i32).contains(&lz)
                {
                    this.get(x, y, z) == Block::Air
                } else {
                    this.world.is_air_density(x, y, z)
                }
            }
        };
        let (x0, x1, y0, y1, z0, z1) = (
            bb.minx - 1,
            bb.maxx + 1,
            bb.miny - 1,
            bb.maxy + 1,
            bb.minz - 1,
            bb.maxz + 1,
        );
        for x in x0..=x1 {
            for z in z0..=z1 {
                if air(x, y0, z, self) || air(x, y1, z, self) {
                    return true;
                }
            }
        }
        for x in x0..=x1 {
            for y in y0..=y1 {
                if air(x, y, z0, self) || air(x, y, z1, self) {
                    return true;
                }
            }
        }
        for z in z0..=z1 {
            for y in y0..=y1 {
                if air(x0, y, z, self) || air(x1, y, z, self) {
                    return true;
                }
            }
        }
        false
    }
}

fn postprocess_room(p: &mut Placer, piece: &Piece, entrances: &[BBox]) {
    if p.screened(&piece.bbox) {
        return;
    }
    let bb = piece.bbox;
    let air = Block::Air;
    p.fill_world(
        bb.minx, bb.miny + 1, bb.minz,
        bb.maxx, (bb.miny + 3).min(bb.maxy), bb.maxz,
        air, air, false,
    );
    for e in entrances {
        p.fill_world(e.minx, e.maxy - 2, e.minz, e.maxx, e.maxy, e.maxz, air, air, false);
    }
    p.fill_world(bb.minx, bb.miny + 4, bb.minz, bb.maxx, bb.maxy, bb.maxz, air, air, false);
}

fn postprocess_corridor(p: &mut Placer, piece: &Piece, rng: &mut LegacyRng, spider: bool, has_rails: bool, segments: i32) {
    if p.screened(&piece.bbox) {
        return;
    }
    let air = Block::Air;
    let len_z = match piece.orient {
        Some(Dir::North) | Some(Dir::South) => piece.bbox.z_size(),
        _ => piece.bbox.x_size(),
    };
    let last = len_z - 1;
    // Carve interior + ragged ceiling.
    p.fill_local(piece, 0, 0, 0, 2, 1, last, air, air, false);
    for lx in 0..=2 {
        for lz in 0..=last {
            if rng.next_float() <= 0.8 {
                let (wx, wy, wz) = piece.to_world(lx, 2, lz);
                p.place(wx, wy, wz, air);
            }
        }
    }
    if spider {
        for lx in 0..=2 {
            for ly in 0..=1 {
                for lz in 0..=last {
                    let border = lx == 0 || lx == 2 || ly == 0 || ly == 1 || lz == 0 || lz == last;
                    if !border {
                        continue;
                    }
                    let (wx, wy, wz) = piece.to_world(lx, ly, lz);
                    if p.below_solid(wx, wy, wz) && rng.next_float() <= 0.6 {
                        p.place(wx, wy, wz, Block::Cobweb);
                    }
                }
            }
        }
    }
    let planks = piece.mtype.planks();
    let fence = piece.mtype.fence();
    for seg in 0..segments {
        let zs = 2 + seg * 5;
        // Supports at both sides of the segment joint.
        for sx in [0i32, 2] {
            let (wx, wy, wz) = piece.to_world(sx, 0, zs);
            if p.solid_face_count(wx, wy, wz) >= 5 {
                for ly in -1..=1 {
                    let (fx, fy, fz) = piece.to_world(sx, ly, zs);
                    p.place(fx, fy, fz, fence);
                }
                if rng.next_int(4) == 0 {
                    for bx in [0i32, 2] {
                        let (px, py, pz) = piece.to_world(bx, 2, zs);
                        p.place(px, py, pz, planks);
                    }
                } else {
                    for bx in 0..=2 {
                        let (px, py, pz) = piece.to_world(bx, 2, zs);
                        p.place(px, py, pz, planks);
                    }
                }
            }
            let _ = wz;
        }
        // Cobweb corners (10% near, 5% far).
        for (cx, cy, cz, chance) in [
            (0, 2, zs - 1, 0.1f32),
            (2, 2, zs - 1, 0.1),
            (0, 2, zs + 1, 0.1),
            (2, 2, zs + 1, 0.1),
            (0, 2, zs - 2, 0.05),
            (2, 2, zs - 2, 0.05),
            (0, 2, zs + 2, 0.05),
            (2, 2, zs + 2, 0.05),
        ] {
            let (wx, wy, wz) = piece.to_world(cx, cy, cz);
            if p.below_solid(wx, wy, wz) && rng.next_float() < chance && p.solid_face_count(wx, wy, wz) >= 2 {
                p.place(wx, wy, wz, Block::Cobweb);
            }
        }
        // Occasional loot chest (empty in v1; loot tables deferred).
        for (cx, cz) in [(2, zs - 1), (0, zs + 1)] {
            if rng.next_int(100) == 0 {
                let (wx, wy, wz) = piece.to_world(cx, 0, cz);
                if p.is_air(wx, wy, wz) && !p.is_air(wx, wy + 1, wz) {
                    p.place(wx, wy, wz, Block::ChestSouth);
                }
            }
        }
    }
    // Plank floor at local y=-1.
    for lx in 0..=2 {
        for lz in 0..=last {
            let (wx, wy, wz) = piece.to_world(lx, -1, lz);
            p.place(wx, wy, wz, planks);
        }
    }
    if has_rails {
        for lz in 0..=last {
            let (wx, wy, wz) = piece.to_world(1, 0, lz);
            let (bx, by, bz) = piece.to_world(1, -1, lz);
            let below = p.get(bx, by, bz);
            if p.is_air(wx, wy, wz)
                && below != Block::Air
                && below != Block::Water
                && below != Block::Lava
            {
                p.place(wx, wy, wz, Block::Rail);
            }
        }
    }
}

fn postprocess_junction(p: &mut Placer, piece: &Piece, tall: bool) {
    if p.screened(&piece.bbox) {
        return;
    }
    let bb = piece.bbox;
    let air = Block::Air;
    if tall {
        p.fill_world(bb.minx + 1, bb.miny, bb.minz, bb.maxx - 1, bb.miny + 2, bb.maxz, air, air, false);
        p.fill_world(bb.minx, bb.miny, bb.minz + 1, bb.maxx, bb.miny + 2, bb.maxz - 1, air, air, false);
        p.fill_world(bb.minx + 1, bb.maxy - 2, bb.minz, bb.maxx - 1, bb.maxy, bb.maxz, air, air, false);
        p.fill_world(bb.minx, bb.maxy - 2, bb.minz + 1, bb.maxx, bb.maxy, bb.maxz - 1, air, air, false);
        p.fill_world(bb.minx + 1, bb.miny + 3, bb.minz + 1, bb.maxx - 1, bb.miny + 3, bb.maxz - 1, air, air, false);
    } else {
        p.fill_world(bb.minx + 1, bb.miny, bb.minz, bb.maxx - 1, bb.maxy, bb.maxz, air, air, false);
        p.fill_world(bb.minx, bb.miny, bb.minz + 1, bb.maxx, bb.maxy, bb.maxz - 1, air, air, false);
    }
    let planks = piece.mtype.planks();
    for (cx, cz) in [
        (bb.minx + 1, bb.minz + 1),
        (bb.minx + 1, bb.maxz - 1),
        (bb.maxx - 1, bb.minz + 1),
        (bb.maxx - 1, bb.maxz - 1),
    ] {
        if !p.is_air(cx, bb.maxy + 1, cz) {
            p.fill_world(cx, bb.miny, cz, cx, bb.maxy, cz, planks, planks, false);
        }
    }
    for x in bb.minx..=bb.maxx {
        for z in bb.minz..=bb.maxz {
            p.place(x, bb.miny - 1, z, planks);
        }
    }
}

fn postprocess_caveshaft(p: &mut Placer, piece: &Piece) {
    if p.screened(&piece.bbox) {
        return;
    }
    let air = Block::Air;
    p.fill_local(piece, 0, 5, 0, 2, 7, 1, air, air, false);
    p.fill_local(piece, 0, 0, 7, 2, 2, 8, air, air, false);
    for i in 0..5 {
        let y1 = 5 - i - if i < 4 { 1 } else { 0 };
        p.fill_local(piece, 0, y1, 2 + i, 2, 7 - i, 2 + i, air, air, false);
    }
}

/// Decorate one chunk with any mineshaft starts whose pieces reach
/// it (starts searched in the ±6 chunk neighborhood, Java coords).
pub fn decorate(chunk: &mut Chunk, world: &World, cx: i32, cz: i32) {
    if world.is_external() {
        return;
    }
    let world_seed = world.seed_i64();
    let base_x = cx * 16;
    let base_z = cz * 16;
    for scz in (cz - 6)..=(cz + 6) {
        for scx in (cx - 6)..=(cx + 6) {
            let Some((mtype, mut rng)) = mineshaft_start(world, world_seed, scx, scz) else {
                continue;
            };
            let pieces = generate_tree(world_seed, scx, scz, mtype, &mut rng);
            let mut placer = Placer {
                chunk: &mut *chunk,
                base_x,
                base_z,
                world,
                mtype,
            };
            for piece in &pieces {
                if !piece.bbox.intersects(&BBox::new(
                    base_x,
                    MIN_Y,
                    base_z,
                    base_x + 15,
                    MAX_Y,
                    base_z + 15,
                )) {
                    continue;
                }
                // Per-piece placement RNG (deterministic stream).
                let mut prng = LegacyRng::new();
                prng.set_seed(deco_seed(world_seed, scx, scz, 3 + piece.depth * 131 + pieces.iter().position(|q| std::ptr::eq(q, piece)).unwrap_or(0) as i32));
                match &piece.kind {
                    PieceKind::Room { entrances } => postprocess_room(&mut placer, piece, entrances),
                    PieceKind::Corridor { has_rails, spider, segments } => {
                        postprocess_corridor(&mut placer, piece, &mut prng, *spider, *has_rails, *segments)
                    }
                    PieceKind::Junction { tall, .. } => postprocess_junction(&mut placer, piece, *tall),
                    PieceKind::CaveShaft => postprocess_caveshaft(&mut placer, piece),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn mineshaft_starts_exist_in_region() {
        let w = World::new(1337);
        let mut starts = 0;
        for cz in -16..16 {
            for cx in -16..16 {
                if mineshaft_start(&w, 1337, cx, cz).is_some() {
                    starts += 1;
                }
            }
        }
        eprintln!("mineshaft starts in 32x32 chunks @1337: {starts}");
        assert!(starts >= 1, "expected at least one mineshaft start");
    }

    #[test]
    fn mineshaft_carves_room_and_corridor_cells() {
        let mut w = World::new(1337);
        // Find a start chunk and generate it: root room must leave air
        // pockets + plank floor where solid was.
        let mut found = None;
        'scan: for cz in -16..16 {
            for cx in -16..16 {
                if let Some((mt, mut rng)) = mineshaft_start(&w, 1337, cx, cz) {
                    found = Some((cx, cz, generate_tree(1337, cx, cz, mt, &mut rng)));
                    break 'scan;
                }
            }
        }
        let (_, _, pieces) = found.expect("a mineshaft start in scan area");
        assert!(pieces.len() > 1, "tree must branch beyond the root room: {}", pieces.len());
        w.ensure_chunk(pieces[0].bbox.minx.div_euclid(16), pieces[0].bbox.minz.div_euclid(16));
        // Generation went through ensure_chunk (which now decorates);
        // at minimum the root room area must contain air at y=50..53
        // inside its bbox on the start chunk column.
        let bb = pieces[0].bbox;
        let mut air = 0;
        for x in bb.minx..=bb.maxx {
            for z in bb.minz..=bb.maxz {
                for y in (bb.miny + 1)..=(bb.miny + 3) {
                    if w.get_block(x, y + 64, z) == Block::Air {
                        air += 1;
                    }
                }
            }
        }
        eprintln!("root room air cells: {air}, pieces: {}", pieces.len());
        assert!(air > 20, "root room must be carved, got {air} air cells");
    }
}
