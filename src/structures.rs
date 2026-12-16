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
    fn next_f32(&mut self) -> f32 {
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



// --- Villages (beta.6.10): jar JigsawStructure (fhp/fgs) ---------------
// Placement: structure set `villages` random_spread spacing 34,
// separation 8, salt 10387312 (frequency 1.0). Generation: start
// piece from the type's town_centers pool, then frontier expansion
// by jigsaw name/target matching (jar `edz.a`), rotated pieces,
// terrain-fit Y per piece + beard-thin flattening. Approximations
// vs the jar: rigid/terrain Y unified to per-piece surface fit,
// processors ignored (identity), expansion-hack bbox growth and
// the voxel-shape overlap test replaced by shrunk-bbox checks,
// entities skipped.

use crate::village_data::{VillageTemplate, VILLAGE_NAMES, VILLAGE_POOLS, VILLAGE_TEMPLATES};
use std::collections::{HashMap, VecDeque};
use std::sync::OnceLock;

fn pool_index_by_name() -> &'static HashMap<&'static str, usize> {
    static MAP: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    MAP.get_or_init(|| {
        VILLAGE_POOLS
            .iter()
            .enumerate()
            .map(|(i, (name, _, _))| (*name, i))
            .collect()
    })
}

fn pool_idx(name: &str) -> Option<usize> {
    pool_index_by_name().get(name).copied()
}

fn weighted_pick(pool: usize, rng: &mut LegacyRng) -> i32 {
    let (_, _, els) = &VILLAGE_POOLS[pool];
    let total: i32 = els.iter().map(|e| e.weight as i32).sum();
    if total <= 0 {
        return -1;
    }
    let mut r = rng.next_int(total);
    for e in *els {
        if r < e.weight as i32 {
            return e.template;
        }
        r -= e.weight as i32;
    }
    -1
}

fn shuffled_candidates(pool: usize, rng: &mut LegacyRng) -> Vec<i32> {
    let (_, _, els) = &VILLAGE_POOLS[pool];
    let mut expanded: Vec<i32> = Vec::new();
    for e in *els {
        for _ in 0..e.weight {
            expanded.push(e.template);
        }
    }
    for i in (1..expanded.len()).rev() {
        let j = rng.next_int((i + 1) as i32) as usize;
        expanded.swap(i, j);
    }
    expanded
}

fn rot_pos(rot: u8, x: i32, y: i32, z: i32, sx: i32, sz: i32) -> (i32, i32, i32) {
    match rot {
        0 => (x, y, z),
        1 => (sz - 1 - z, y, x),
        2 => (sx - 1 - x, y, sz - 1 - z),
        _ => (z, y, sx - 1 - x),
    }
}

fn rot_size(rot: u8, sx: i32, sz: i32) -> (i32, i32) {
    match rot {
        1 | 3 => (sz, sx),
        _ => (sx, sz),
    }
}

/// Facing ids 0=N 1=S 2=W 3=E; one CW step cycles N->E->S->W->N.
fn rot_facing(rot: u8, facing: u8) -> u8 {
    const ORDER: [u8; 4] = [0, 3, 1, 2]; // N,E,S,W by facing id
    let pos = ORDER.iter().position(|&f| f == facing).unwrap_or(0);
    ORDER[(pos + rot as usize) % 4]
}

fn opposite_facing(f: u8) -> u8 {
    match f {
        0 => 1,
        1 => 0,
        2 => 3,
        _ => 2,
    }
}

/// Rotate directional variants (stairs/chests/doors name suffixes)
/// by quarter-turns via Debug-name suffix swap.
fn rotate_block_variant(block: Block, rot: u8) -> Block {
    if rot == 0 {
        return block;
    }
    use std::sync::OnceLock;
    static BY_NAME: OnceLock<HashMap<&'static str, Block>> = OnceLock::new();
    // Debug names are per-variant strings built once from ids; the
    // map is rebuilt from a leaked set of names.
    let by_name = BY_NAME.get_or_init(|| {
        let mut m: HashMap<&'static str, Block> = HashMap::new();
        for id in 0..=255u16 {
            let b = Block::from_id(id);
            if b == Block::Air && id > 241 {
                continue;
            }
            let name: &'static str = Box::leak(format!("{b:?}").into_boxed_str());
            m.insert(name, b);
        }
        m
    });
    let dbg = format!("{block:?}");
    for suf in ["North", "South", "East", "West"] {
        if let Some(stem) = dbg.strip_suffix(suf) {
            let f = match suf {
                "North" => 0u8,
                "South" => 1,
                "West" => 2,
                _ => 3,
            };
            let nf = rot_facing(rot, f);
            let nsuf = ["North", "South", "West", "East"][nf as usize];
            let rotated_name = format!("{stem}{nsuf}");
            if let Some(&b) = by_name.get(rotated_name.as_str()) {
                return b;
            }
            return block;
        }
    }
    block
}

struct PlacedPiece {
    tmpl: usize,
    origin: (i32, i32, i32),
    rot: u8,
    depth: i32,
}

impl PlacedPiece {
    fn bbox(&self) -> BBox {
        let t = &VILLAGE_TEMPLATES[self.tmpl];
        let (rsx, rsz) = rot_size(self.rot, t.size[0] as i32, t.size[2] as i32);
        BBox::new(
            self.origin.0,
            self.origin.1,
            self.origin.2,
            self.origin.0 + rsx - 1,
            self.origin.1 + t.size[1] as i32 - 1,
            self.origin.2 + rsz - 1,
        )
    }
    fn jig_world(&self, jig: &crate::village_data::VillageJigsaw) -> (i32, i32, i32, u8) {
        let t = &VILLAGE_TEMPLATES[self.tmpl];
        let (rx, ry, rz) = rot_pos(
            self.rot,
            jig.pos[0] as i32,
            jig.pos[1] as i32,
            jig.pos[2] as i32,
            t.size[0] as i32,
            t.size[2] as i32,
        );
        (
            self.origin.0 + rx,
            self.origin.1 + ry,
            self.origin.2 + rz,
            rot_facing(self.rot, jig.facing),
        )
    }
}

const VILLAGE_TYPES: [&str; 5] = ["plains", "desert", "savanna", "snowy", "taiga"];

fn village_biome_ok(vtype: &str, biome: &str) -> bool {
    match vtype {
        "plains" => matches!(biome, "plains" | "meadow"),
        "desert" => biome == "desert",
        "savanna" => biome == "savanna",
        "snowy" => biome == "snowy_plains",
        "taiga" => biome == "taiga",
        _ => false,
    }
}

fn village_start(
    world: &World,
    world_seed: i64,
    cx: i32,
    cz: i32,
) -> Option<(usize, LegacyRng)> {
    // RandomSpread placement (spacing 34, separation 8, salt from set).
    let cellx = cx.div_euclid(34);
    let cellz = cz.div_euclid(34);
    let mut r = LegacyRng::new();
    r.set_seed(deco_seed(world_seed, cellx, cellz, 10387312));
    let offx = r.next_int(26);
    let offz = r.next_int(26);
    if (cellx * 34 + offx, cellz * 34 + offz) != (cx, cz) {
        return None;
    }
    // Generation stream (step SURFACE_STRUCTURES = 4).
    let mut g = LegacyRng::new();
    g.set_seed(deco_seed(world_seed, cx, cz, 4));
    let pick = g.next_int(5) as usize;
    let vtype = VILLAGE_TYPES[pick];
    let sx = cx * 16 + 8;
    let sz = cz * 16 + 8;
    let surf = world.height_at(sx, sz) - 64;
    let biome = world.jar_biome_at(sx, surf, sz);
    if !village_biome_ok(vtype, biome) {
        return None;
    }
    Some((pick, g))
}

fn surface_java(world: &World, x: i32, z: i32) -> i32 {
    world.height_at(x, z) - 64
}

fn generate_village(
    world: &World,
    world_seed: i64,
    scx: i32,
    scz: i32,
    vtype: usize,
    rng: &mut LegacyRng,
) -> Vec<PlacedPiece> {
    let _ = world_seed;
    let type_name = VILLAGE_TYPES[vtype];
    let start_pool_name = format!("minecraft:village/{type_name}/town_centers");
    let Some(start_pool) = pool_idx(&start_pool_name) else {
        return Vec::new();
    };
    let start_tmpl = weighted_pick(start_pool, rng);
    if start_tmpl < 0 {
        return Vec::new();
    }
    let rot0 = rng.next_int(4) as u8;
    let t0 = &VILLAGE_TEMPLATES[start_tmpl as usize];
    let (rsx, rsz) = rot_size(rot0, t0.size[0] as i32, t0.size[2] as i32);
    let ox = scx * 16;
    let oz = scz * 16;
    let center_x = ox + rsx / 2;
    let center_z = oz + rsz / 2;
    let oy = surface_java(world, center_x, center_z);
    let mut pieces: Vec<PlacedPiece> = vec![PlacedPiece {
        tmpl: start_tmpl as usize,
        origin: (ox, oy, oz),
        rot: rot0,
        depth: 0,
    }];
    let max_depth = 6;
    let mut frontier: VecDeque<(usize, usize)> = VecDeque::new();
    for ji in 0..VILLAGE_TEMPLATES[start_tmpl as usize].jigsaws.len() {
        frontier.push_back((0, ji));
    }
    while let Some((pidx, jidx)) = frontier.pop_front() {
        let parent = &pieces[pidx];
        let parent_tmpl = &VILLAGE_TEMPLATES[parent.tmpl];
        if jidx >= parent_tmpl.jigsaws.len() {
            continue;
        }
        let pjig = &parent_tmpl.jigsaws[jidx];
        let (px, py, pz, pfacing) = parent.jig_world(pjig);
        let attach = {
            let (dx, dy, dz) = dir_vec(match pfacing {
                0 => Dir::North,
                1 => Dir::South,
                2 => Dir::West,
                _ => Dir::East,
            });
            (px + dx, py + dy, pz + dz)
        };
        let pool_name = VILLAGE_NAMES[pjig.pool as usize];
        let Some(pool_id) = pool_idx(pool_name) else { continue };
        let (_, fallback_id, _) = VILLAGE_POOLS[pool_id];
        let child_depth = parent.depth + 1;
        let mut candidates = shuffled_candidates(pool_id, rng);
        if child_depth > max_depth {
            candidates = shuffled_candidates(fallback_id.max(0) as usize, rng);
        } else if fallback_id >= 0 {
            candidates.extend(shuffled_candidates(fallback_id as usize, rng));
        }
        let mut placed_this = false;
        'cand: for cand in candidates {
            if cand < 0 {
                break;
            }
            let ctmpl = &VILLAGE_TEMPLATES[cand as usize];
            let mut rots = [0u8, 1, 2, 3];
            for i in (1..rots.len()).rev() {
                let j = rng.next_int((i + 1) as i32) as usize;
                rots.swap(i, j);
            }
            for rot in rots {
                for cjig in ctmpl.jigsaws {
                    if cjig.target != pjig.name {
                        continue;
                    }
                    let cf = rot_facing(rot, cjig.facing);
                    if opposite_facing(cf) != pfacing {
                        continue;
                    }
                    let (rx, ry, rz) = rot_pos(
                        rot,
                        cjig.pos[0] as i32,
                        cjig.pos[1] as i32,
                        cjig.pos[2] as i32,
                        ctmpl.size[0] as i32,
                        ctmpl.size[2] as i32,
                    );
                    let origin_x = attach.0 - rx;
                    let origin_z = attach.2 - rz;
                    let (crsx, crsz) = rot_size(rot, ctmpl.size[0] as i32, ctmpl.size[2] as i32);
                    let cxm = origin_x + crsx / 2;
                    let czm = origin_z + crsz / 2;
                    // Max distance from center (80 from start origin).
                    if (cxm - (scx * 16 + 8)).abs() > 80 || (czm - (scz * 16 + 8)).abs() > 80 {
                        continue;
                    }
                    let oy2 = surface_java(world, cxm, czm);
                    let origin_y = oy2 - ry - (0);
                    // Rigid pieces keep jigsaw Y alignment; terrain
                    // pieces fit surface at their center. Village
                    // pools are mostly rigid: use jigsaw alignment
                    // when the candidate has no street-like flat
                    // profile is unknowable here, so prefer rigid
                    // alignment (jar default for buildings).
                    let origin = (origin_x, origin_y, origin_z);
                    let cand_piece = PlacedPiece {
                        tmpl: cand as usize,
                        origin,
                        rot,
                        depth: child_depth,
                    };
                    let cb = cand_piece.bbox();
                    let shrunk = BBox::new(
                        cb.minx + 1,
                        cb.miny,
                        cb.minz + 1,
                        cb.maxx - 1,
                        cb.maxy,
                        cb.maxz - 1,
                    );
                    if pieces.iter().any(|q| q.bbox().intersects(&shrunk)) {
                        continue;
                    }
                    let new_idx = pieces.len();
                    pieces.push(cand_piece);
                    if child_depth <= max_depth {
                        for ji in 0..ctmpl.jigsaws.len() {
                            frontier.push_back((new_idx, ji));
                        }
                    }
                    placed_this = true;
                    break 'cand;
                }
            }
        }
        let _ = placed_this;
    }
    pieces
}

fn beard_flatten(
    chunk: &mut Chunk,
    base_x: i32,
    base_z: i32,
    piece: &PlacedPiece,
) {
    let bb = piece.bbox();
    for wx in bb.minx..=bb.maxx {
        for wz in bb.minz..=bb.maxz {
            let (lx, lz) = (wx - base_x, wz - base_z);
            if !(0..CHUNK_X as i32).contains(&lx) || !(0..CHUNK_Z as i32).contains(&lz) {
                continue;
            }
            let (lxu, lzu) = (lx as usize, lz as usize);
            let base_iy = piece.origin.1 - MIN_Y;
            // Current top solid in this column.
            let mut top: Option<i32> = None;
            for iy in (0..CHUNK_Y as i32).rev() {
                let b = chunk.get(lxu, iy as usize, lzu);
                if b != Block::Air && b != Block::Water && b != Block::Lava {
                    top = Some(iy);
                    break;
                }
            }
            let Some(top) = top else { continue };
            if top > base_iy {
                for iy in base_iy..=top {
                    if (0..CHUNK_Y as i32).contains(&iy) {
                        chunk.set(lxu, iy as usize, lzu, Block::Air);
                    }
                }
            } else if top < base_iy - 1 {
                for iy in (top + 1)..base_iy {
                    if (0..CHUNK_Y as i32).contains(&iy) {
                        let b = if iy == base_iy - 1 {
                            Block::Grass
                        } else if iy >= base_iy - 4 {
                            Block::Dirt
                        } else {
                            Block::Stone
                        };
                        chunk.set(lxu, iy as usize, lzu, b);
                    }
                }
            }
        }
    }
}

fn render_piece(chunk: &mut Chunk, base_x: i32, base_z: i32, piece: &PlacedPiece) {
    let t = &VILLAGE_TEMPLATES[piece.tmpl];
    let mut placed: Vec<(usize, usize, usize)> = Vec::new();
    for &packed in t.blocks {
        let bid = ((packed >> 22) & 0x1ff) as u16;
        let y = ((packed >> 14) & 0xff) as i32;
        let z = ((packed >> 7) & 0x7f) as i32;
        let x = (packed & 0x7f) as i32;
        let (rx, ry, rz) = rot_pos(piece.rot, x, y, z, t.size[0] as i32, t.size[2] as i32);
        let (wx, wy, wz) = (piece.origin.0 + rx, piece.origin.1 + ry, piece.origin.2 + rz);
        let (lx, lz) = (wx - base_x, wz - base_z);
        let iy = wy - MIN_Y;
        if (0..CHUNK_X as i32).contains(&lx)
            && (0..CHUNK_Z as i32).contains(&lz)
            && (0..CHUNK_Y as i32).contains(&iy)
        {
            let block = rotate_block_variant(Block::from_id(bid), piece.rot);
            if block != Block::Bedrock {
                chunk.set(lx as usize, iy as usize, lz as usize, block);
                placed.push((lx as usize, iy as usize, lz as usize));
            }
        }
    }
    // Jigsaw cells become their final_state block.
    for jig in t.jigsaws {
        let (rx, ry, rz) = rot_pos(
            piece.rot,
            jig.pos[0] as i32,
            jig.pos[1] as i32,
            jig.pos[2] as i32,
            t.size[0] as i32,
            t.size[2] as i32,
        );
        let (wx, wy, wz) = (piece.origin.0 + rx, piece.origin.1 + ry, piece.origin.2 + rz);
        let (lx, lz) = (wx - base_x, wz - base_z);
        let iy = wy - MIN_Y;
        if (0..CHUNK_X as i32).contains(&lx)
            && (0..CHUNK_Z as i32).contains(&lz)
            && (0..CHUNK_Y as i32).contains(&iy)
        {
            let block = rotate_block_variant(Block::from_id(jig.final_state), piece.rot);
            chunk.set(lx as usize, iy as usize, lz as usize, block);
        }
    }
    let _ = placed;
}

/// Decorate one chunk with village starts within reach (surface
/// structures; called after mineshafts in generate_chunk).
pub fn decorate_villages(chunk: &mut Chunk, world: &World, cx: i32, cz: i32) {
    if world.is_external() {
        return;
    }
    let world_seed = world.seed_i64();
    let base_x = cx * 16;
    let base_z = cz * 16;
    for scz in (cz - 6)..=(cz + 6) {
        for scx in (cx - 6)..=(cx + 6) {
            let Some((vtype, mut rng)) = village_start(world, world_seed, scx, scz) else {
                continue;
            };
            let pieces = generate_village(world, world_seed, scx, scz, vtype, &mut rng);
            let hit: Vec<&PlacedPiece> = pieces
                .iter()
                .filter(|p| {
                    p.bbox().intersects(&BBox::new(
                        base_x,
                        MIN_Y,
                        base_z,
                        base_x + 15,
                        MAX_Y,
                        base_z + 15,
                    ))
                })
                .collect();
            if hit.is_empty() {
                continue;
            }
            for p in &hit {
                beard_flatten(chunk, base_x, base_z, p);
            }
            for p in &hit {
                render_piece(chunk, base_x, base_z, p);
            }
        }
    }
}



// --- Single-template / code-piece structures (beta.6.13) ---------------
// Desert pyramid (fhj), swamp hut (fii), igloo (fhn templates),
// shipwreck (fie templates), buried treasure (fhh$a). Jungle temple
// deferred to the next slice.

fn spread_potential(seed: i64, cx: i32, cz: i32, spacing: i32, separation: i32, salt: i32) -> bool {
    let cellx = cx.div_euclid(spacing);
    let cellz = cz.div_euclid(spacing);
    let mut r = LegacyRng::new();
    r.set_seed(deco_seed(seed, cellx, cellz, salt));
    let bound = spacing - separation;
    let offx = r.next_int(bound);
    let offz = r.next_int(bound);
    (cellx * spacing + offx, cellz * spacing + offz) == (cx, cz)
}

fn surface_at(world: &World, x: i32, z: i32) -> i32 {
    world.height_at(x, z) - 64
}

fn template_index(name: &str) -> Option<usize> {
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    // Template names are not stored in village_data; rebuild from
    // the generator's ordering is impossible there, so callers pass
    // indices resolved through TEMPLATE_NAMES below.
    let _ = MAP;
    let _ = name;
    None
}

fn template_by_name(name: &str) -> Option<usize> {
    crate::village_data::template_index(name)
}

// Local-frame placer for ffm-style code pieces (desert pyramid,
// swamp hut): fills/places in piece-local coords with rotation.
struct TemplePlacer<'a> {
    chunk: &'a mut Chunk,
    base_x: i32,
    base_z: i32,
    origin: (i32, i32, i32),
    rot: u8,
    size: (i32, i32),
}

impl<'a> TemplePlacer<'a> {
    fn to_world(&self, lx: i32, ly: i32, lz: i32) -> (i32, i32, i32) {
        let (rx, ry, rz) = rot_pos(self.rot, lx, ly, lz, self.size.0, self.size.1);
        (self.origin.0 + rx, self.origin.1 + ry, self.origin.2 + rz)
    }
    fn get_l(&self, lx: i32, ly: i32, lz: i32) -> Block {
        let (wx, wy, wz) = self.to_world(lx, ly, lz);
        let (gx, gz) = (wx - self.base_x, wz - self.base_z);
        let iy = wy - MIN_Y;
        if (0..CHUNK_X as i32).contains(&gx)
            && (0..CHUNK_Z as i32).contains(&gz)
            && (0..CHUNK_Y as i32).contains(&iy)
        {
            self.chunk.get(gx as usize, iy as usize, gz as usize)
        } else {
            Block::Air
        }
    }
    fn set_l(&mut self, lx: i32, ly: i32, lz: i32, block: Block) {
        let (wx, wy, wz) = self.to_world(lx, ly, lz);
        let (gx, gz) = (wx - self.base_x, wz - self.base_z);
        let iy = wy - MIN_Y;
        if (0..CHUNK_X as i32).contains(&gx)
            && (0..CHUNK_Z as i32).contains(&gz)
            && (0..CHUNK_Y as i32).contains(&iy)
        {
            let cur = self.chunk.get(gx as usize, iy as usize, gz as usize);
            if cur != Block::Bedrock {
                let b = rotate_block_variant(block, self.rot);
                self.chunk.set(gx as usize, iy as usize, gz as usize, b);
            }
        }
    }
    /// Jar `fillWithOutline`-style: border cells get `shell`, rest `inner`.
    fn fill(
        &mut self,
        x1: i32, y1: i32, z1: i32,
        x2: i32, y2: i32, z2: i32,
        shell: Block,
        inner: Block,
    ) {
        for x in x1..=x2 {
            for y in y1..=y2 {
                for z in z1..=z2 {
                    let border = x == x1 || x == x2 || y == y1 || y == y2 || z == z1 || z == z2;
                    self.set_l(x, y, z, if border { shell } else { inner });
                }
            }
        }
    }
    /// Jar `b(...)` downward pillar: from (x,y,z) scan down to the
    /// first solid, then fill up to y with `block`.
    fn pillar_down(&mut self, x: i32, y: i32, z: i32, block: Block) {
        let mut yy = y;
        while yy > MIN_Y + 1 {
            let b = self.get_l(x, yy - 1, z);
            if !matches!(b, Block::Air | Block::Water | Block::Lava) {
                break;
            }
            yy -= 1;
        }
        let mut cy = yy;
        while cy <= y {
            self.set_l(x, cy, z, block);
            cy += 1;
        }
    }
}

fn desert_pyramid(
    chunk: &mut Chunk,
    world: &World,
    rng: &mut LegacyRng,
    world_seed: i64,
    scx: i32,
    scz: i32,
    base_x: i32,
    base_z: i32,
) {
    let rot = rng.next_int(4) as u8;
    let (ox, oz) = (scx * 16, scz * 16);
    let center_x = ox + 10;
    let center_z = oz + 10;
    let oy = surface_at(world, center_x, center_z);
    let mut p = TemplePlacer {
        chunk,
        base_x,
        base_z,
        origin: (ox, oy, oz),
        rot,
        size: (21, 21),
    };
    let ss = Block::Sandstone;
    let air = Block::Air;
    let cut = Block::CutSandstone;
    let chis = Block::ChiseledSandstone;
    let ot = Block::OrangeTerracotta;
    let bt = Block::Terracotta;
    let slab = Block::SandstoneSlab;
    // fhj postProcess transcription (local frame, a=21 wide, c=21 deep).
    p.fill(0, -4, 0, 20, 0, 20, ss, ss);
    for i in 1..=9 {
        p.fill(i, i, i, 20 - i, i, 20 - i, ss, ss);
        p.fill(i + 1, i, i + 1, 19 - i, i, 19 - i, air, air);
    }
    for x in 0..21 {
        for z in 0..21 {
            p.pillar_down(x, -5, z, ss);
        }
    }
    let stair_n = Block::SandstoneStairsNorth;
    let stair_s = Block::SandstoneStairsSouth;
    let stair_e = Block::SandstoneStairsEast;
    let stair_w = Block::SandstoneStairsWest;
    p.fill(0, 0, 0, 4, 9, 4, ss, air);
    p.fill(1, 10, 1, 3, 10, 3, ss, ss);
    p.set_l(2, 10, 0, stair_n);
    p.set_l(2, 10, 4, stair_s);
    p.set_l(0, 10, 2, stair_e);
    p.set_l(4, 10, 2, stair_w);
    p.fill(16, 0, 0, 20, 9, 4, ss, air);
    p.fill(17, 10, 1, 19, 10, 3, ss, ss);
    p.set_l(18, 10, 0, stair_n);
    p.set_l(18, 10, 4, stair_s);
    p.set_l(16, 10, 2, stair_e);
    p.set_l(20, 10, 2, stair_w);
    p.fill(8, 0, 0, 12, 4, 4, ss, air);
    p.fill(9, 1, 0, 11, 3, 4, air, air);
    for (x, y) in [(9, 1), (9, 2), (9, 3), (10, 3), (11, 3), (11, 2), (11, 1)] {
        p.set_l(x, y, 1, cut);
    }
    p.fill(4, 1, 1, 8, 3, 3, ss, air);
    p.fill(4, 1, 2, 8, 2, 2, air, air);
    p.fill(12, 1, 1, 16, 3, 3, ss, air);
    p.fill(12, 1, 2, 16, 2, 2, air, air);
    for (x, z) in [(8, 8), (12, 8), (8, 12), (12, 12)] {
        p.fill(x, 1, z, x, 3, z, cut, cut);
    }
    p.fill(5, 4, 5, 15, 4, 15, ss, ss);
    p.fill(9, 4, 9, 11, 4, 11, air, air);
    p.fill(1, 1, 5, 4, 4, 11, ss, air);
    p.fill(16, 1, 5, 19, 4, 11, ss, air);
    p.fill(6, 7, 9, 6, 7, 11, ss, ss);
    p.fill(14, 7, 9, 14, 7, 11, ss, ss);
    p.fill(5, 5, 9, 5, 7, 11, cut, cut);
    p.fill(15, 5, 9, 15, 7, 11, cut, cut);
    for (x, y) in [(5, 5), (5, 6), (6, 6), (15, 5), (15, 6), (14, 6)] {
        p.set_l(x, y, 10, air);
    }
    p.fill(2, 4, 4, 2, 6, 4, air, air);
    p.fill(18, 4, 4, 18, 6, 4, air, air);
    p.set_l(2, 4, 5, stair_n);
    p.set_l(2, 3, 4, stair_n);
    p.set_l(18, 4, 5, stair_n);
    p.set_l(18, 3, 4, stair_n);
    p.fill(1, 1, 3, 2, 2, 3, ss, ss);
    p.fill(18, 1, 3, 19, 2, 3, ss, ss);
    p.set_l(1, 1, 2, ss);
    p.set_l(19, 1, 2, ss);
    p.set_l(1, 2, 2, Block::SandstoneSlabTop);
    p.set_l(19, 2, 2, Block::SandstoneSlabTop);
    p.set_l(2, 1, 2, stair_w);
    p.set_l(18, 1, 2, stair_e);
    p.fill(4, 3, 5, 4, 3, 17, ss, ss);
    p.fill(16, 3, 5, 16, 3, 17, ss, ss);
    p.fill(3, 1, 5, 4, 2, 16, air, air);
    p.fill(16, 1, 5, 17, 2, 16, air, air);
    for z in (5..=17).step_by(2) {
        p.set_l(4, 1, z, cut);
        p.set_l(4, 2, z, chis);
        p.set_l(16, 1, z, cut);
        p.set_l(16, 2, z, chis);
    }
    for (x, z) in [(10, 7), (10, 8), (9, 9), (11, 9), (8, 10), (12, 10), (7, 10), (13, 10), (9, 11), (11, 11), (10, 12), (10, 13)] {
        p.set_l(x, 0, z, ot);
    }
    p.set_l(10, 0, 10, bt);
    for x in [0i32, 20] {
        p.set_l(x, 2, 1, cut);
        p.set_l(x, 2, 2, ot);
        p.set_l(x, 2, 3, cut);
        p.set_l(x, 3, 1, cut);
        p.set_l(x, 3, 2, ot);
        p.set_l(x, 3, 3, cut);
        p.set_l(x, 4, 1, ot);
        p.set_l(x, 4, 2, chis);
        p.set_l(x, 4, 3, ot);
        p.set_l(x, 5, 1, cut);
        p.set_l(x, 5, 2, ot);
        p.set_l(x, 5, 3, cut);
        p.set_l(x, 6, 1, ot);
        p.set_l(x, 6, 2, chis);
        p.set_l(x, 6, 3, ot);
        p.set_l(x, 7, 1, cut);
        p.set_l(x, 7, 2, ot);
        p.set_l(x, 7, 3, cut);
        p.set_l(x, 8, 1, cut);
        p.set_l(x, 8, 2, cut);
        p.set_l(x, 8, 3, cut);
    }
    for x in [2i32, 18] {
        for y in 2..=8 {
            p.set_l(x - 1, y, 0, cut);
            p.set_l(x, y, 0, if y % 2 == 0 { ot } else { chis });
            p.set_l(x + 1, y, 0, cut);
        }
    }
    p.fill(8, 4, 0, 12, 6, 0, cut, cut);
    p.set_l(8, 6, 0, air);
    p.set_l(12, 6, 0, air);
    p.set_l(9, 5, 0, ot);
    p.set_l(10, 5, 0, chis);
    p.set_l(11, 5, 0, ot);
    // Hidden chamber + trap cells (fhj lines 204-231).
    p.fill(8, -14, 8, 12, -11, 12, cut, cut);
    p.fill(8, -10, 8, 12, -10, 12, chis, chis);
    p.fill(8, -9, 8, 12, -9, 12, cut, cut);
    p.fill(8, -8, 8, 12, -1, 12, ss, ss);
    p.fill(9, -11, 9, 11, -1, 11, air, air);
    p.set_l(10, -11, 10, Block::Tnt);
    p.fill(9, -13, 9, 11, -13, 11, Block::Tnt, air);
    p.set_l(10, -11, 10, Block::StonePressurePlate);
    let mut traps: Vec<(i32, i32, i32)> = Vec::new();
    for &(x, y, z) in &[
        (8, -11, 10), (8, -10, 10), (12, -11, 10), (12, -10, 10),
        (10, -11, 8), (10, -10, 8), (10, -11, 12), (10, -10, 12),
    ] {
        p.set_l(x, y, z, air);
    }
    for (x, y, z) in [(7, -10, 10), (7, -11, 10), (13, -10, 10), (13, -11, 10), (10, -10, 7), (10, -11, 7), (10, -10, 13), (10, -11, 13)] {
        p.set_l(x, y, z, if y == -10 { chis } else { cut });
    }
    // a()/b() decorative helpers around (16,-4,13) local anchor:
    // stair cascade + sand pattern + chamber pillars (trap boxes).
    for (x, y, z, b) in [
        (13, -1, 17, stair_e), (14, -2, 17, stair_e), (15, -3, 17, stair_e),
        (12, 0, 17, Block::Sand), (13, 0, 17, Block::Sand), (14, 0, 17, Block::Sand),
        (15, 0, 17, Block::Sand), (16, 0, 17, Block::Sand),
        (14, 1, 17, Block::Sand), (15, 1, 17, ss), (16, 1, 17, Block::Sand),
        (15, 2, 17, Block::Sand), (16, 2, 17, ss),
        (15, 3, 17, Block::Sand), (16, 3, 17, ss),
        (16, 4, 17, Block::Sand),
    ] {
        p.set_l(x - 3, y, z - 4, b);
    }
    // Trap recording boxes (fhj line284-285): (14,-3,11)-(18,-1,15) and layer y=0.
    for x in 14..=18 {
        for y in -3..=-1 {
            for z in 11..=15 {
                traps.push((x, y, z));
            }
        }
    }
    for x in 14..=18 {
        for z in 11..=15 {
            traps.push((x, 0, z));
        }
    }
    // Chest spot: random cell in the hidden chamber floor box.
    let mut crng = LegacyRng::new();
    crng.set_seed(deco_seed(world_seed, scx, scz, 77));
    let chest_x = 8 + crng.next_int(5);
    let chest_z = 8 + crng.next_int(5);
    p.set_l(chest_x, -11, chest_z, Block::ChestSouth);
    // Trap conversion (fhk postProcess): shuffle, first 5..8 become
    // loot spots (chest stand-in), the rest sand.
    let mut trng = LegacyRng::new();
    trng.set_seed(deco_seed(world_seed, scx, scz, 78));
    for i in (1..traps.len()).rev() {
        let j = trng.next_int((i + 1) as i32) as usize;
        traps.swap(i, j);
    }
    let mut loot_left = 5 + trng.next_int(4);
    for (x, y, z) in traps {
        if loot_left > 0 {
            loot_left -= 1;
            p.set_l(x, y, z, Block::ChestSouth);
        } else {
            p.set_l(x, y, z, Block::Sand);
        }
    }
    let _ = (slab, world_seed);
}

fn swamp_hut(
    chunk: &mut Chunk,
    world: &World,
    rng: &mut LegacyRng,
    base_x: i32,
    base_z: i32,
) {
    let rot = rng.next_int(4) as u8;
    let ox = base_x;
    let oz = base_z;
    let center_x = ox + 3;
    let center_z = oz + 4;
    let oy = surface_at(world, center_x, center_z);
    let mut p = TemplePlacer {
        chunk,
        base_x,
        base_z,
        origin: (ox, oy, oz),
        rot,
        size: (7, 9),
    };
    let planks = Block::SprucePlanks;
    let log = Block::Log;
    let fence = Block::OakFence;
    p.fill(1, 1, 1, 5, 1, 7, planks, planks);
    p.fill(1, 4, 2, 5, 4, 7, planks, planks);
    p.fill(2, 1, 0, 4, 1, 0, planks, planks);
    p.fill(2, 2, 2, 3, 3, 2, planks, planks);
    p.fill(1, 2, 3, 1, 3, 6, planks, planks);
    p.fill(5, 2, 3, 5, 3, 6, planks, planks);
    p.fill(2, 2, 7, 4, 3, 7, planks, planks);
    for (x, z) in [(1, 2), (5, 2), (1, 7), (5, 7)] {
        p.fill(x, 0, z, x, 3, z, log, log);
    }
    p.set_l(2, 3, 2, fence);
    p.set_l(3, 3, 7, fence);
    p.set_l(1, 3, 4, Block::Air);
    p.set_l(5, 3, 4, Block::Air);
    p.set_l(5, 3, 5, Block::Air);
    p.set_l(1, 3, 5, Block::Dirt);
    p.set_l(3, 2, 6, Block::CraftingTable);
    p.set_l(4, 2, 6, Block::Stone);
    p.set_l(1, 2, 1, fence);
    p.set_l(5, 2, 1, fence);
    let sn = Block::OakStairsNorth;
    let ss_ = Block::OakStairsSouth;
    let se = Block::OakStairsEast;
    let sw = Block::OakStairsWest;
    p.fill(0, 4, 1, 6, 4, 1, sn, sn);
    p.fill(0, 4, 2, 0, 4, 7, se, se);
    p.fill(6, 4, 2, 6, 4, 7, sw, sw);
    p.fill(0, 4, 8, 6, 4, 8, ss_, ss_);
    p.set_l(0, 4, 1, Block::OakStairsWest);
    p.set_l(6, 4, 1, Block::OakStairsEast);
    p.set_l(0, 4, 8, Block::OakStairsSouth);
    p.set_l(6, 4, 8, Block::OakStairsSouth);
    for z in [2i32, 7] {
        for x in [1i32, 5] {
            p.pillar_down(x, -1, z, log);
        }
    }
}

fn buried_treasure(
    chunk: &mut Chunk,
    world: &World,
    base_x: i32,
    base_z: i32,
    sx: i32,
    sz: i32,
) {
    let getw = |chunk: &Chunk, x: i32, y: i32, z: i32| -> Block {
        let (lx, lz) = (x - base_x, z - base_z);
        let iy = y - MIN_Y;
        if (0..CHUNK_X as i32).contains(&lx)
            && (0..CHUNK_Z as i32).contains(&lz)
            && (0..CHUNK_Y as i32).contains(&iy)
        {
            chunk.get(lx as usize, iy as usize, lz as usize)
        } else {
            Block::Air
        }
    };
    let soil = |b: Block| {
        matches!(
            b,
            Block::Sandstone | Block::Stone | Block::Andesite | Block::Granite | Block::Diorite
        )
    };
    let mut y = surface_at(world, sx, sz);
    while y > MIN_Y {
        let above = getw(chunk, sx, y + 1, sz);
        if soil(above) {
            let center = getw(chunk, sx, y, sz);
            let cb = if center == Block::Air || center == Block::Water || center == Block::Lava {
                Block::Sand
            } else {
                center
            };
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let (nx, ny, nz) = (sx + dx, y + dy, sz + dz);
                let nb = getw(chunk, nx, ny, nz);
                let nabove = getw(chunk, nx, ny + 1, nz);
                let target = if (nabove == Block::Air || nabove == Block::Water || nabove == Block::Lava)
                    && dy != 1
                {
                    above
                } else {
                    cb
                };
                let (lx, lz) = (nx - base_x, nz - base_z);
                let iy = ny - MIN_Y;
                if (0..CHUNK_X as i32).contains(&lx)
                    && (0..CHUNK_Z as i32).contains(&lz)
                    && (0..CHUNK_Y as i32).contains(&iy)
                    && (nb == Block::Air || nb == Block::Water || nb == Block::Lava)
                {
                    chunk.set(lx as usize, iy as usize, lz as usize, target);
                }
            }
            let (lx, lz) = (sx - base_x, sz - base_z);
            let iy = y - MIN_Y;
            if (0..CHUNK_Y as i32).contains(&iy) {
                chunk.set(lx as usize, iy as usize, lz as usize, Block::ChestSouth);
            }
            return;
        }
        y -= 1;
    }
}

const SHIPWRECK_BEACHED: [&str; 11] = [
    "minecraft:shipwreck/with_mast",
    "minecraft:shipwreck/sideways_full",
    "minecraft:shipwreck/sideways_fronthalf",
    "minecraft:shipwreck/sideways_backhalf",
    "minecraft:shipwreck/rightsideup_full",
    "minecraft:shipwreck/rightsideup_fronthalf",
    "minecraft:shipwreck/rightsideup_backhalf",
    "minecraft:shipwreck/with_mast_degraded",
    "minecraft:shipwreck/rightsideup_full_degraded",
    "minecraft:shipwreck/rightsideup_fronthalf_degraded",
    "minecraft:shipwreck/rightsideup_backhalf_degraded",
];
const SHIPWRECK_OCEAN: [&str; 20] = [
    "minecraft:shipwreck/with_mast",
    "minecraft:shipwreck/upsidedown_full",
    "minecraft:shipwreck/upsidedown_fronthalf",
    "minecraft:shipwreck/upsidedown_backhalf",
    "minecraft:shipwreck/sideways_full",
    "minecraft:shipwreck/sideways_fronthalf",
    "minecraft:shipwreck/sideways_backhalf",
    "minecraft:shipwreck/rightsideup_full",
    "minecraft:shipwreck/rightsideup_fronthalf",
    "minecraft:shipwreck/rightsideup_backhalf",
    "minecraft:shipwreck/with_mast_degraded",
    "minecraft:shipwreck/upsidedown_full_degraded",
    "minecraft:shipwreck/upsidedown_fronthalf_degraded",
    "minecraft:shipwreck/upsidedown_backhalf_degraded",
    "minecraft:shipwreck/sideways_full_degraded",
    "minecraft:shipwreck/sideways_fronthalf_degraded",
    "minecraft:shipwreck/sideways_backhalf_degraded",
    "minecraft:shipwreck/rightsideup_full_degraded",
    "minecraft:shipwreck/rightsideup_fronthalf_degraded",
    "minecraft:shipwreck/rightsideup_backhalf_degraded",
];

fn render_template_piece(
    chunk: &mut Chunk,
    world: &World,
    base_x: i32,
    base_z: i32,
    tmpl_idx: usize,
    origin: (i32, i32, i32),
    rot: u8,
    beard: bool,
) {
    let piece = PlacedPiece {
        tmpl: tmpl_idx,
        origin,
        rot,
        depth: 0,
    };
    if beard {
        beard_flatten(chunk, base_x, base_z, &piece);
    }
    render_piece(chunk, base_x, base_z, &piece);
    let _ = world;
}

/// Decorate one chunk with single-template/code structures
/// (beta.6.13): desert pyramids, swamp huts, igloos, shipwrecks,
/// buried treasures.
pub fn decorate_temples(chunk: &mut Chunk, world: &World, cx: i32, cz: i32) {
    if world.is_external() {
        return;
    }
    let seed = world.seed_i64();
    let base_x = cx * 16;
    let base_z = cz * 16;
    let surf_at = |x: i32, z: i32| surface_at(world, x, z);
    let biome_at = |x: i32, z: i32| {
        let y = surf_at(x, z);
        world.jar_biome_at(x, y, z)
    };

    // Desert pyramids (32/8 salt 14357617, desert only).
    if spread_potential(seed, cx, cz, 32, 8, 14357617) {
        if biome_at(base_x + 10, base_z + 10) == "desert" {
            let mut rng = LegacyRng::new();
            rng.set_seed(deco_seed(seed, cx, cz, 4));
            desert_pyramid(chunk, world, &mut rng, seed, cx, cz, base_x, base_z);
        }
    }
    // Swamp huts (32/8 salt 14357620, swamp only).
    if spread_potential(seed, cx, cz, 32, 8, 14357620) {
        if biome_at(base_x + 3, base_z + 4) == "swamp" {
            let mut rng = LegacyRng::new();
            rng.set_seed(deco_seed(seed, cx, cz, 4));
            swamp_hut(chunk, world, &mut rng, base_x, base_z);
        }
    }
    // Igloos (32/8 salt 14357618, snowy biomes): top template on the
    // surface (+ basement stack 50%: middles*3 + bottom below).
    if spread_potential(seed, cx, cz, 32, 8, 14357618) {
        let biome = biome_at(base_x + 4, base_z + 4);
        if matches!(biome, "snowy_taiga" | "snowy_plains" | "snowy_slopes") {
            let mut rng = LegacyRng::new();
            rng.set_seed(deco_seed(seed, cx, cz, 4));
            let rot = rng.next_int(4) as u8;
            if let Some(top) = template_by_name("minecraft:igloo/top") {
                let t = &VILLAGE_TEMPLATES[top];
                let (rsx, rsz) = rot_size(rot, t.size[0] as i32, t.size[2] as i32);
                let oy = surface_at(world, base_x + rsx / 2, base_z + rsz / 2);
                render_template_piece(chunk, world, base_x, base_z, top, (base_x, oy, base_z), rot, true);
                if rng.next_double() < 0.5 {
                    let n = rng.next_int(8) + 4;
                    if let (Some(mid), Some(bot)) = (
                        template_by_name("minecraft:igloo/middle"),
                        template_by_name("minecraft:igloo/bottom"),
                    ) {
                        let mh = VILLAGE_TEMPLATES[mid].size[1] as i32;
                        for i in 0..(n - 1) {
                            render_template_piece(
                                chunk, world, base_x, base_z, mid,
                                (base_x, oy - (i + 1) * mh, base_z), rot, false,
                            );
                        }
                        render_template_piece(
                            chunk, world, base_x, base_z, bot,
                            (base_x, oy - n * mh, base_z), rot, false,
                        );
                    }
                }
            }
        }
    }
    // Shipwrecks (24/4 salt 165745295): ocean vs beached by biome.
    if spread_potential(seed, cx, cz, 24, 4, 165745295) {
        let biome = biome_at(base_x + 8, base_z + 8);
        let beached = matches!(biome, "beach" | "snowy_beach" | "stony_shore");
        let ocean = matches!(
            biome,
            "ocean"
                | "deep_ocean"
                | "cold_ocean"
                | "deep_cold_ocean"
                | "frozen_ocean"
                | "deep_frozen_ocean"
                | "lukewarm_ocean"
                | "deep_lukewarm_ocean"
                | "warm_ocean"
        );
        if beached || ocean {
            let mut rng = LegacyRng::new();
            rng.set_seed(deco_seed(seed, cx, cz, 4));
            let list: &[&str] = if beached { &SHIPWRECK_BEACHED } else { &SHIPWRECK_OCEAN };
            let pick = list[rng.next_int(list.len() as i32) as usize];
            if let Some(ti) = template_by_name(pick) {
                let rot = rng.next_int(4) as u8;
                let t = &VILLAGE_TEMPLATES[ti];
                let (rsx, rsz) = rot_size(rot, t.size[0] as i32, t.size[2] as i32);
                let corners = [
                    surface_at(world, base_x, base_z),
                    surface_at(world, base_x + rsx - 1, base_z),
                    surface_at(world, base_x, base_z + rsz - 1),
                    surface_at(world, base_x + rsx - 1, base_z + rsz - 1),
                ];
                let oy = if beached {
                    *corners.iter().min().unwrap()
                } else {
                    corners.iter().sum::<i32>() / 4
                } - 1;
                render_template_piece(chunk, world, base_x, base_z, ti, (base_x, oy, base_z), rot, beached);
            }
        }
    }
    // Buried treasure (spacing 1, legacy_type_2 freq 0.01,
    // beaches only): scan-down chest burial at chunk+9,+9.
    {
        let mut r = LegacyRng::new();
        r.set_seed(deco_seed(seed, cx, cz, 10387320));
        if r.next_f32() < 0.01 {
            let sx = base_x + 9;
            let sz = base_z + 9;
            let biome = biome_at(sx, sz);
            if matches!(biome, "beach" | "snowy_beach" | "stony_shore") {
                buried_treasure(chunk, world, base_x, base_z, sx, sz);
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
    fn village_starts_exist_and_generate() {
        let w = World::new(1337);
        let mut found = None;
        let (mut n_starts, mut n_multi, mut n_potential) = (0, 0, 0);
        'scan: for cz in -96i32..96 {
            for cx in -96i32..96 {
                // placement-only probe (same math as village_start)
                {
                    let cellx = cx.div_euclid(34);
                    let cellz = cz.div_euclid(34);
                    let mut r = LegacyRng::new();
                    r.set_seed(deco_seed(1337, cellx, cellz, 10387312));
                    let offx = r.next_int(26);
                    let offz = r.next_int(26);
                    if (cellx * 34 + offx, cellz * 34 + offz) == (cx, cz) {
                        n_potential += 1;
                    }
                }
                if let Some((vt, mut rng)) = village_start(&w, 1337, cx, cz) {
                    n_starts += 1;
                    let pieces = generate_village(&w, 1337, cx, cz, vt, &mut rng);
                    eprintln!("start ({cx},{cz}) type={vt} pieces={}", pieces.len());
                    if pieces.len() > 1 {
                        n_multi += 1;
                        found = Some((cx, cz, pieces.len()));
                        break 'scan;
                    }
                }
            }
        }
        eprintln!("village potentials={n_potential} starts={n_starts} multi={n_multi}");
        let (cx, cz, n) = found.expect("a village with >1 piece in scan area @1337");
        eprintln!("village at chunk ({cx},{cz}) with {n} pieces");
        assert!(n > 1);
        // The start chunk must contain non-terrain village blocks
        // (planks/cobblestone from a town center) after generation.
        let mut w2 = World::new(1337);
        w2.ensure_chunk(cx, cz);
        let mut village_blocks = 0;
        for x in (cx * 16)..(cx * 16 + 16) {
            for z in (cz * 16)..(cz * 16 + 16) {
                for y in 0..200 {
                    match w2.get_block(x, y, z) {
                        Block::Planks
                        | Block::Cobblestone
                        | Block::Log
                        | Block::OakFence
                        | Block::RedstoneTorch
                        | Block::Glowstone => village_blocks += 1,
                        _ => {}
                    }
                }
            }
        }
        eprintln!("village-ish blocks in start chunk: {village_blocks}");
        assert!(village_blocks > 0, "start chunk must contain village blocks");
    }

    #[test]
    fn desert_pyramid_generates_at_placement() {
        let w = World::new(1337);
        let mut found = None;
        'scan: for cz in -128..128 {
            for cx in -128..128 {
                if spread_potential(1337, cx, cz, 32, 8, 14357617) {
                    let sx = cx * 16 + 10;
                    let sz = cz * 16 + 10;
                    let y = surface_at(&w, sx, sz);
                    if w.jar_biome_at(sx, y, sz) == "desert" {
                        found = Some((cx, cz));
                        break 'scan;
                    }
                }
            }
        }
        let (cx, cz) = found.expect("a desert pyramid placement in scan area");
        let mut w2 = World::new(1337);
        w2.ensure_chunk(cx, cz);
        w2.ensure_chunk(cx + 1, cz);
        w2.ensure_chunk(cx, cz + 1);
        w2.ensure_chunk(cx + 1, cz + 1);
        let mut sandstone = 0;
        for x in (cx * 16)..(cx * 16 + 32) {
            for z in (cz * 16)..(cz * 16 + 32) {
                for y in 0..384 {
                    if matches!(
                        w2.get_block(x, y, z),
                        Block::Sandstone | Block::CutSandstone | Block::ChiseledSandstone
                    ) {
                        sandstone += 1;
                    }
                }
            }
        }
        eprintln!("pyramid sandstone blocks near ({cx},{cz}): {sandstone}");
        assert!(sandstone > 200, "pyramid must build sandstone mass, got {sandstone}");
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
