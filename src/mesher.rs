use crate::block::{Block, Face, RenderLayer};
use crate::model::{fallback_elements, ModelElement};
use crate::texture::{ATLAS_H, ATLAS_TILES, ATLAS_W, TILE_PATHS, TILE_PX};
use crate::world::{ChunkSlices, World, CHUNK_X, CHUNK_Y, CHUNK_Z};
use std::collections::HashMap;

/// One vertex of the (non-indexed) chunk meshes consumed by the renderer:
/// position in world coordinates (metres = blocks), atlas UV, face shading,
/// and per-vertex light `[sky, block]` (each level 0..=15 normalised to
/// 0..=1 by `/15`, sampled at the emitting block's cell).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub shade: f32,
    pub light: [f32; 2],
}

unsafe impl bytemuck::Pod for Vertex {}
unsafe impl bytemuck::Zeroable for Vertex {}

/// Indexed chunk mesh: 4 corner vertices per emitted quad plus a
/// `u32` index vec (6 indices per quad) — the vertex shader runs on
/// 4 verts per quad instead of 6 soup duplicates. Geometry, order
/// and winding are identical to the old soup (triangles 0-1-2/0-2-3,
/// or the AO-flipped diagonal 0-1-3/1-2-3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub opaque: Vec<Vertex>,
    pub opaque_idx: Vec<u32>,
    pub cutout: Vec<Vertex>,
    pub cutout_idx: Vec<u32>,
    pub transparent: Vec<Vertex>,
    pub transparent_idx: Vec<u32>,
}

struct FaceDef {
    face: Face,
    shade: f32,
    /// Unit-cube corners in counter-clockwise order seen from outside the
    /// face, starting at the top-left corner as seen from outside (upright
    /// textures on lateral faces, north-up on the top face). Triangulated
    /// as (0, 1, 2) and (0, 2, 3), so both triangles face outward.
    corners: [[f32; 3]; 4],
}

const FACES: [FaceDef; 6] = [
    FaceDef {
        face: Face::Top,
        shade: 1.0,
        corners: [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
    },
    FaceDef {
        face: Face::Bottom,
        shade: 0.55,
        corners: [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
    },
    FaceDef {
        face: Face::North,
        shade: 0.65,
        corners: [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    },
    FaceDef {
        face: Face::South,
        shade: 0.65,
        corners: [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
    },
    FaceDef {
        face: Face::East,
        shade: 0.8,
        corners: [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
    },
    FaceDef {
        face: Face::West,
        shade: 0.8,
        corners: [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
    },
];

/// Read-only 3x3-chunk snapshot for one mesh build: every query the
/// mesher makes (own cells, face neighbours, AO cells, light) stays
/// inside the target chunk plus one cell of border, so nine borrowed
/// slices replace a hash probe per cell. Semantics match `World`
/// exactly (unloaded chunk / out-of-height reads are air / 0, sky
/// light above the world is 15); cells fetched from outside the 3x3
/// never occur in meshing and read as unloaded.
struct MeshSnapshot<'a> {
    center: (i32, i32),
    chunks: [[Option<ChunkSlices<'a>>; 3]; 3],
}

impl<'a> MeshSnapshot<'a> {
    fn new(world: &'a World, cx: i32, cz: i32) -> Self {
        let mut chunks: [[Option<ChunkSlices<'a>>; 3]; 3] =
            [[None, None, None], [None, None, None], [None, None, None]];
        for dx in -1..=1 {
            for dz in -1..=1 {
                chunks[(dx + 1) as usize][(dz + 1) as usize] =
                    world.chunk_slices(cx + dx, cz + dz);
            }
        }
        Self {
            center: (cx, cz),
            chunks,
        }
    }

    fn cell_chunk(&self, x: i32, z: i32) -> Option<&ChunkSlices<'a>> {
        let dx = x.div_euclid(CHUNK_X as i32) - self.center.0 + 1;
        let dz = z.div_euclid(CHUNK_Z as i32) - self.center.1 + 1;
        if (0..3).contains(&dx) && (0..3).contains(&dz) {
            self.chunks[dx as usize][dz as usize].as_ref()
        } else {
            None
        }
    }

    fn idx(x: i32, y: i32, z: i32) -> usize {
        (y as usize * CHUNK_Z + z.rem_euclid(CHUNK_Z as i32) as usize) * CHUNK_X
            + x.rem_euclid(CHUNK_X as i32) as usize
    }

    fn get_block(&self, x: i32, y: i32, z: i32) -> Block {
        if !(0..CHUNK_Y as i32).contains(&y) {
            return Block::Air;
        }
        match self.cell_chunk(x, z) {
            Some(c) => Block::from_id(c.data[Self::idx(x, y, z)]),
            None => Block::Air,
        }
    }

    fn light_at(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            return 0;
        }
        if y >= CHUNK_Y as i32 {
            return 15;
        }
        match self.cell_chunk(x, z) {
            Some(c) => c.sky_light[Self::idx(x, y, z)],
            None => 0,
        }
    }

    fn block_light_at(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..CHUNK_Y as i32).contains(&y) {
            return 0;
        }
        match self.cell_chunk(x, z) {
            Some(c) => c.block_light[Self::idx(x, y, z)],
            None => 0,
        }
    }
}

/// Per-vertex ambient-occlusion multiplier for one corner of a face.
///
/// The three candidate occluders are the cells in the layer across the
/// face (`block_pos + normal`), offset from the corner's base cell along
/// each tangent axis and along both tangents (the diagonal):
/// side A, side B, and diagonal AB. Only opaque blocks occlude (air,
/// glass and water never do).
///
/// Vanilla both-sides rule: when both side cells (A and B) are opaque,
/// the corner is level 0 -> 0.45 regardless of the diagonal cell.
/// Otherwise the multiplier follows the occluder count: 3 -> 0.45,
/// 2 -> 0.65, 1 -> 0.8, 0 -> 1.0. The corner's tangent signs come from its unit-cube
/// coordinates (1.0 -> +1, 0.0 -> -1 on that axis), so the same lookup
/// serves full cubes and partial model elements alike; neighbours come
/// only from the world, so elements of the same block never shade each
/// other.
fn ao_multiplier(snap: &MeshSnapshot, block_pos: [i32; 3], normal: [i32; 3], corner: [f32; 3]) -> f32 {
    let axis = normal
        .iter()
        .position(|&c| c != 0)
        .expect("face normal is a unit axis");
    let tangents: [usize; 2] = match axis {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let base = [
        block_pos[0] + normal[0],
        block_pos[1] + normal[1],
        block_pos[2] + normal[2],
    ];
    let sign = |t: usize| if corner[t] >= 0.5 { 1 } else { -1 };
    let (sa, sb) = (sign(tangents[0]), sign(tangents[1]));
    let cell = |da: i32, db: i32| -> [i32; 3] {
        let mut c = base;
        c[tangents[0]] += da;
        c[tangents[1]] += db;
        c
    };
    let opaque_at = |c: [i32; 3]| snap.get_block(c[0], c[1], c[2]).is_opaque();
    let side_a = opaque_at(cell(sa, 0));
    let side_b = opaque_at(cell(0, sb));
    // Vanilla both-sides rule: two solid sides fully occlude the corner
    // (level 0) even when the diagonal cell is empty.
    if side_a && side_b {
        return 0.45;
    }
    let occluders = side_a as usize + side_b as usize + opaque_at(cell(sa, sb)) as usize;
    match occluders {
        3 => 0.45,
        2 => 0.65,
        1 => 0.8,
        _ => 1.0,
    }
}

/// Builds the opaque/transparent triangle meshes for chunk (`cx`, `cz`).
///
/// Delegates to [`build_chunk_mesh_with_models`] with an empty model map,
/// i.e. every block is emitted through its `model::fallback_elements`
/// shape. The full-cube fallback reproduces the legacy six-face output
/// (same counts and UVs) for simple blocks.
pub fn build_chunk_mesh(world: &World, cx: i32, cz: i32) -> MeshData {
    let empty: HashMap<Block, crate::model::ResolvedModel> = HashMap::new();
    build_chunk_mesh_with_models(world, cx, cz, &empty)
}

/// Maps a model face index (Down, Up, North, South, West, East) to its
/// `FACES` entry and legacy [`Face`]: Down->Bottom, Up->Top, others 1:1.
const MODEL_DIR_FACES: [(usize, Face); 6] = [
    (1, Face::Bottom),
    (0, Face::Top),
    (2, Face::North),
    (3, Face::South),
    (5, Face::West),
    (4, Face::East),
];

/// Atlas sub-rectangle `(u0, v0, u1, v1)` for `face_uv` (`[x1, y1, x2, y2]`
/// in 0..16 model units, each clamped to that range) inside `tile`'s cell
/// of the 16x3 atlas grid. The half-texel inset matches
/// `crate::texture::atlas_uv` at the extremes (uv 0 and 16), so a full-cube
/// `[0, 0, 16, 16]` face keeps exactly the legacy UVs.
fn tile_sub_uv(tile: u16, face_uv: [f32; 4]) -> (f32, f32, f32, f32) {
    let tile = tile.min((ATLAS_TILES - 1) as u16);
    let col = (tile % 16) as f32;
    let row = (tile / 16) as f32;
    let tile_px = TILE_PX as f32;
    let clamp16 = |v: f32| v.clamp(0.0, tile_px);
    // Span between the half-texel inset edges is TILE_PX - 1 texels.
    let span = tile_px - 1.0;
    let u0 = (col * tile_px + 0.5 + clamp16(face_uv[0]) * span / tile_px) / ATLAS_W as f32;
    let u1 = (col * tile_px + 0.5 + clamp16(face_uv[2]) * span / tile_px) / ATLAS_W as f32;
    let v0 = (row * tile_px + 0.5 + clamp16(face_uv[1]) * span / tile_px) / ATLAS_H as f32;
    let v1 = (row * tile_px + 0.5 + clamp16(face_uv[3]) * span / tile_px) / ATLAS_H as f32;
    (u0, v0, u1, v1)
}

/// UVs paired with `FACES` corners for the sub-rectangle `rect`:
/// `(u0, v0), (u0, v1), (u1, v1), (u1, v0)` before rotation (lateral
/// corners 0 and 3 sit at the top and receive v0, so with atlas v=0 at the
/// image top the top strip of a side texture stays on top). `rotation`
/// (0/90/180/270) permutes the normalized corner coordinates in the face
/// plane: 90 degrees maps `(s, t)` to `(1 - t, s)`, where s runs along u
/// and t along v (v increasing downwards in texture space).
fn rotated_uv_corners(rect: (f32, f32, f32, f32), rotation: u16) -> [[f32; 2]; 4] {
    let (u0, v0, u1, v1) = rect;
    let base = [[0.0f32, 0.0f32], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let mut corners = [[0.0f32; 2]; 4];
    for (i, [s, t]) in base.iter().enumerate() {
        let (s, t) = match rotation % 360 {
            90 => (1.0 - t, *s),
            180 => (1.0 - s, 1.0 - t),
            270 => (*t, 1.0 - s),
            _ => (*s, *t),
        };
        corners[i] = [u0 + s * (u1 - u0), v0 + t * (v1 - v0)];
    }
    corners
}

/// Reverse tile lookup for one mesh build: texture path -> tile index.
/// Both the `TILE_PATHS` entry (with `.png`) and its bare form (the shape
/// `crate::model::ModelFace::texture` carries for pack-resolved faces,
/// e.g. `"block/dirt"`) map to the same tile.
fn tile_lookup() -> &'static HashMap<&'static str, u16> {
    static LOOKUP: std::sync::OnceLock<HashMap<&'static str, u16>> = std::sync::OnceLock::new();
    LOOKUP.get_or_init(|| {
        let mut map = HashMap::with_capacity(TILE_PATHS.len() * 2);
        for (i, path) in TILE_PATHS.iter().enumerate() {
            if let Some(path) = path {
                map.insert(*path, i as u16);
                if let Some(bare) = path.strip_suffix(".png") {
                    map.entry(bare).or_insert(i as u16);
                }
            }
        }
        map
    })
}

/// Tile for an element face: the reverse `TILE_PATHS` lookup of
/// `texture`, falling back to the block's own tile for that direction
/// when the texture is empty or unknown.
fn resolve_tile(
    block: Block,
    dir_face: Face,
    texture: &str,
    tile_by_path: &HashMap<&str, u16>,
) -> u16 {
    if texture.is_empty() {
        return block.tile(dir_face);
    }
    let key = texture.strip_prefix("minecraft:").unwrap_or(texture);
    tile_by_path
        .get(key)
        .copied()
        .unwrap_or_else(|| block.tile(dir_face))
}

/// One atlas-textured quad of a block model as it appears OUTSIDE the
/// world: held in hand, dropped as an item entity, or shown in a slot.
/// Positions are block-centred metres (`-0.5..=0.5` on every axis, the
/// space Java's item renderer uses after its `translate(-0.5, -0.5,
/// -0.5)`), UVs are already resolved into the atlas, and `shade` is the
/// face-direction shade. Item rendering ignores `cullface` (there are no
/// world neighbours to cull against), so every face the model defines is
/// emitted, exactly like Java's `ItemRenderer`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemQuad {
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub shade: f32,
}

/// Builds the item-model quads for `block` from `elements` (resolved pack
/// model or `model::fallback_elements`). Degenerate elements are skipped;
/// an element with no faces contributes nothing, so callers fall back to
/// the flat sprite only when the whole list is empty.
pub fn block_item_quads(block: Block, elements: &[ModelElement]) -> Vec<ItemQuad> {
    let tile_by_path = tile_lookup();
    let mut quads = Vec::new();
    for element in elements {
        if element.from[0] >= element.to[0]
            || element.from[1] >= element.to[1]
            || element.from[2] >= element.to[2]
        {
            continue;
        }
        // Model units (16/block, origin at the block corner) -> centred
        // block space.
        let origin = [
            element.from[0] / 16.0 - 0.5,
            element.from[1] / 16.0 - 0.5,
            element.from[2] / 16.0 - 0.5,
        ];
        let size = [
            (element.to[0] - element.from[0]) / 16.0,
            (element.to[1] - element.from[1]) / 16.0,
            (element.to[2] - element.from[2]) / 16.0,
        ];
        for (dir_idx, model_face) in element.faces.iter().enumerate() {
            let Some(model_face) = model_face else {
                continue;
            };
            if model_face.texture.is_empty() && !model_face.uv.iter().any(|v| *v != 0.0) {
                // An unresolved texture still samples the block's own tile
                // (resolve_tile fallback), so only skip a face that has
                // neither a texture nor a UV rectangle.
                continue;
            }
            let (def_idx, dir_face) = MODEL_DIR_FACES[dir_idx];
            let def = &FACES[def_idx];
            let tile = resolve_tile(block, dir_face, &model_face.texture, tile_by_path);
            let rect = tile_sub_uv(tile, model_face.uv);
            let uvs = rotated_uv_corners(rect, model_face.rotation);
            let mut corners = [[0.0f32; 3]; 4];
            for i in 0..4 {
                corners[i] = [
                    origin[0] + def.corners[i][0] * size[0],
                    origin[1] + def.corners[i][1] * size[1],
                    origin[2] + def.corners[i][2] * size[2],
                ];
            }
            quads.push(ItemQuad {
                corners,
                uvs,
                shade: def.shade,
            });
        }
    }
    quads
}

/// Per-block item quads for the hardcoded fallback shapes, cached once
/// (a held/dropped block rebuilds its quads every frame — this keeps the
/// allocation at zero).
pub fn fallback_item_quads(block: Block) -> &'static [ItemQuad] {
    static CACHE: std::sync::OnceLock<Vec<Vec<ItemQuad>>> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        // Every block id, not the old 0..=1023 ceiling: generated blocks
        // (Block::Other) go up to BLOCK_COUNT - 1 and used to panic here.
        (0..crate::block::BLOCK_COUNT)
            .map(|id| block_item_quads(Block::from_id(id), &fallback_elements(Block::from_id(id))))
            .collect()
    });
    &cache[block.id() as usize]
}

/// Emits every present face of every element of one block. Element origin
/// is `block_pos + from/16`, size `(to - from)/16`, in world coordinates;
/// a degenerate element (`from >= to` on any axis) is skipped. Faces
/// between elements of the same block follow the same culling rule as
/// block faces (no special internal-face treatment). Shading is the face
/// direction shade times a per-vertex ambient-occlusion multiplier for
/// opaque blocks (see [`ao_multiplier`]); non-opaque blocks keep the plain
/// face shade. The opaque/transparent split is by the block's opacity.
#[allow(clippy::too_many_arguments)]
fn emit_elements(
    mesh: &mut MeshData,
    snap: &MeshSnapshot,
    wx: i32,
    wy: i32,
    wz: i32,
    block: Block,
    elements: &[ModelElement],
    tile_by_path: &HashMap<&str, u16>,
    ao_enabled: bool,
    precomp_uv: Option<&[[Option<[[f32; 2]; 4]>; 6]]>,
) {
    // Per-vertex light sampled once at the owning block's cell for every
    // element and face of the block (opaque and transparent alike).
    // Simplification (documented): model elements sample the block cell,
    // not their own sub-cell position, so all elements of a block share
    // one `[sky, block]` pair.
    let light = [
        snap.light_at(wx, wy, wz) as f32 / 15.0,
        snap.block_light_at(wx, wy, wz) as f32 / 15.0,
    ];
    for (elem_idx, element) in elements.iter().enumerate() {
        if element.from[0] >= element.to[0]
            || element.from[1] >= element.to[1]
            || element.from[2] >= element.to[2]
        {
            continue;
        }
        // Fence/wall connections: arm elements (centred outside the
        // middle band) emit only toward a fence-like or opaque neighbour.
        if block.is_fence_like() {
            let cx = (element.from[0] + element.to[0]) * 0.5;
            let cz = (element.from[2] + element.to[2]) * 0.5;
            let dir: Option<[i32; 3]> = if cx < 6.0 {
                Some([-1, 0, 0])
            } else if cx > 10.0 {
                Some([1, 0, 0])
            } else if cz < 6.0 {
                Some([0, 0, -1])
            } else if cz > 10.0 {
                Some([0, 0, 1])
            } else {
                None
            };
            if let Some(d) = dir {
                let n = snap.get_block(wx + d[0], wy + d[1], wz + d[2]);
                if !(n.is_fence_like() || n.is_opaque()) {
                    continue;
                }
            }
        }
        let origin = [
            wx as f32 + element.from[0] / 16.0,
            wy as f32 + element.from[1] / 16.0,
            wz as f32 + element.from[2] / 16.0,
        ];
        let size = [
            (element.to[0] - element.from[0]) / 16.0,
            (element.to[1] - element.from[1]) / 16.0,
            (element.to[2] - element.from[2]) / 16.0,
        ];

        for (dir_idx, model_face) in element.faces.iter().enumerate() {
            let Some(model_face) = model_face else {
                continue;
            };
            let (def_idx, dir_face) = MODEL_DIR_FACES[dir_idx];
            let def = &FACES[def_idx];

            let emit = match model_face.cullface {
                Some(cull) => {
                    // Cullface rule, plus the legacy same-kind clause: the
                    // full-cube fallback (water/glass included) carries
                    // cullfaces, and without the clause two adjacent water
                    // (or glass) blocks would emit their shared faces again,
                    // breaking the legacy counts the fallback must preserve.
                    let n = cull.normal();
                    let neighbour = snap.get_block(wx + n[0], wy + n[1], wz + n[2]);
                    !neighbour.is_opaque() && neighbour != block
                }
                None => {
                    let n = def.face.normal();
                    let neighbour = snap.get_block(wx + n[0], wy + n[1], wz + n[2]);
                    !neighbour.is_opaque() && neighbour != block
                }
            };
            if !emit {
                continue;
            }

            let uv_corners = match precomp_uv
                .and_then(|p| p.get(elem_idx))
                .and_then(|f| f[dir_idx])
            {
                Some(uv) => uv,
                None => {
                    let tile = resolve_tile(block, dir_face, &model_face.texture, tile_by_path);
                    let rect = tile_sub_uv(tile, model_face.uv);
                    rotated_uv_corners(rect, model_face.rotation)
                }
            };
            // Per-vertex AO (opaque blocks only): each corner darkens by the
            // occluders in the face plane across the face. Transparent
            // meshes keep AO = 1.0 everywhere.
            let mut ao = [1.0f32; 4];
            if block.is_opaque() && ao_enabled {
                let normal = def.face.normal();
                for i in 0..4 {
                    ao[i] = ao_multiplier(snap, [wx, wy, wz], normal, def.corners[i]);
                }
            }
            let mut quad = [Vertex::default(); 4];
            for i in 0..4 {
                quad[i] = Vertex {
                    pos: [
                        origin[0] + def.corners[i][0] * size[0],
                        origin[1] + def.corners[i][1] * size[1],
                        origin[2] + def.corners[i][2] * size[2],
                    ],
                    uv: uv_corners[i],
                    shade: def.shade * ao[i],
                    light,
                };
            }

            let (target, indices) = match block.render_layer() {
                RenderLayer::Solid => (&mut mesh.opaque, &mut mesh.opaque_idx),
                RenderLayer::Cutout => (&mut mesh.cutout, &mut mesh.cutout_idx),
                RenderLayer::Translucent => {
                    (&mut mesh.transparent, &mut mesh.transparent_idx)
                }
            };
            let base = target.len() as u32;
            target.extend_from_slice(&quad);
            // Diagonal flip: keep the legacy 0-2 diagonal when its pair is
            // at least as bright as the 1-3 pair (`ao0+ao2 >= ao1+ao3`;
            // the brief's strict `>` governs the unequal case, and a tie
            // keeps the legacy diagonal so an isolated block's output is
            // byte-identical). Otherwise triangulate across 1-3 instead.
            if ao[0] + ao[2] >= ao[1] + ao[3] {
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                indices.extend_from_slice(&[base, base + 1, base + 3, base + 1, base + 2, base + 3]);
            }
        }
    }
}

/// Builds the opaque/transparent triangle meshes for chunk (`cx`, `cz`)
/// using per-block resolved models where present.
///
/// The world is read only through `World::get_block`, so the same mesher
/// can run against a world backed by a remote server. Blocks without a
/// model in `models` (or with a model whose element list is empty, e.g.
/// water) emit their `model::fallback_elements` shape instead. A face
/// with `cullface = d` is emitted iff the neighbour in direction `d` is
/// not opaque and is not the same block; without a cullface the legacy
/// rule applies against the neighbour in the face's own direction:
/// emitted iff `!neighbour.is_opaque() && neighbour != block` (the
/// second clause culls faces between two blocks of the same transparent
/// kind, e.g. water-water or glass-glass, and is kept on the cullface
/// path too because the full-cube fallback carries cullfaces).
/// Positions are world coordinates.
pub fn build_chunk_mesh_with_models<M: crate::model::ModelSource + ?Sized>(
    world: &World,
    cx: i32,
    cz: i32,
    models: &M,
) -> MeshData {
    build_chunk_mesh_with_models_ao(world, cx, cz, models, true)
}

/// Like [`build_chunk_mesh_with_models`] with the ambient-occlusion
/// pass switchable (Fast graphics profile: `ao_enabled = false` keeps
/// the plain face shade, exactly the pre-AO output).
pub fn build_chunk_mesh_with_models_ao<M: crate::model::ModelSource + ?Sized>(
    world: &World,
    cx: i32,
    cz: i32,
    models: &M,
    ao_enabled: bool,
) -> MeshData {
    use crate::block::BLOCK_COUNT;
    let mut mesh = MeshData::default();
    let tile_by_path = tile_lookup();
    // Fallback element sets per block id, built once (they were rebuilt
    // per cell for every unmodelled block).
    static FALLBACKS: std::sync::OnceLock<Vec<Vec<ModelElement>>> = std::sync::OnceLock::new();
    let fallbacks = FALLBACKS.get_or_init(|| {
        (0..BLOCK_COUNT as u16)
            .map(|i| fallback_elements(Block::from_id(i)))
            .collect::<Vec<_>>()
    });
    // Per-id all-faces-cull flags + per-face UV corners for the
    // fallback shapes, resolved once (they were rebuilt / re-hashed
    // per chunk build before).
    static ALL_CULLED: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    let all_culled: &Vec<bool> = ALL_CULLED.get_or_init(|| {
        fallbacks
            .iter()
            .map(|els| {
                !els.is_empty()
                    && els.iter().all(|e| {
                        e.faces
                            .iter()
                            .all(|f| f.as_ref().map_or(true, |f| f.cullface.is_some()))
                    })
            })
            .collect()
    });
    static FALLBACK_UVS: std::sync::OnceLock<Vec<Vec<[Option<[[f32; 2]; 4]>; 6]>>> =
        std::sync::OnceLock::new();
    let fallback_uvs: &Vec<Vec<[Option<[[f32; 2]; 4]>; 6]>> =
        FALLBACK_UVS.get_or_init(|| {
            (0..BLOCK_COUNT as u16)
                .map(|i| {
                    let block = Block::from_id(i);
                    fallbacks[i as usize]
                        .iter()
                        .map(|el| {
                            let mut faces: [Option<[[f32; 2]; 4]>; 6] = [None; 6];
                            for (dir_idx, mf) in el.faces.iter().enumerate() {
                                if let Some(mf) = mf {
                                    let (_, dir_face) = MODEL_DIR_FACES[dir_idx];
                                    let tile =
                                        resolve_tile(block, dir_face, &mf.texture, tile_by_path);
                                    let rect = tile_sub_uv(tile, mf.uv);
                                    faces[dir_idx] =
                                        Some(rotated_uv_corners(rect, mf.rotation));
                                }
                            }
                            faces
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        });
    let snap = MeshSnapshot::new(world, cx, cz);
    // v0.35.9 perf: per-id model presence (array lookup replaces a
    // SipHash probe per block) + all-faces-cull flags for the
    // fully-occluded early-out below (identical output).
    let mut has_model = vec![false; BLOCK_COUNT as usize];
    models.fill_has_model(&mut has_model);
    let base_x = cx * CHUNK_X as i32;
    let base_z = cz * CHUNK_Z as i32;

    // Own-chunk cells come straight from the data slice (layout
    // (y*16+z)*16+x); neighbour reads inside emit_elements still go
    // through World::get_block. Identical output, ~98k hash lookups
    // saved per chunk at height 384.
    let own_slices = world.chunk_slices(cx, cz);
    let own_data = own_slices.as_ref().map(|s| s.data);
    let own_states = own_slices.as_ref().map(|s| s.states);
    // Sign cells in this chunk with their Y rotation: the jar sign
    // blockstate has no properties, the rotation lives in the sign map.
    let mut sign_cells: Vec<([i32; 3], f32)> = Vec::new();
    let cell_idx = |x: i32, y: i32, z: i32| -> usize {
        (y as usize * CHUNK_Z + z as usize) * CHUNK_X + x as usize
    };
    for lx in 0..CHUNK_X as i32 {
        for lz in 0..CHUNK_Z as i32 {
            // Stop at the column top: air above emits no faces, and at
            // height 384 most layers are air (identical mesh, far less
            // work — get_block also stops hash-probing empty space).
            let top = match own_data {
                Some(data) => {
                    let mut t = -1;
                    for y in (0..CHUNK_Y).rev() {
                        if data[(y * CHUNK_Z + lz as usize) * CHUNK_X + lx as usize]
                            != Block::Air.id()
                        {
                            t = y as i32;
                            break;
                        }
                    }
                    t
                }
                None => world.column_top(base_x + lx, base_z + lz),
            };
            for ly in 0..=top {
                let (wx, wy, wz) = (base_x + lx, ly, base_z + lz);
                let i = cell_idx(lx, ly, lz);
                let (block, state) = match own_data {
                    Some(data) => (
                        Block::from_id(data[i]),
                        own_states.map(|s| s[i]).unwrap_or(0),
                    ),
                    None => world.get_block_state(wx, wy, wz),
                };
                if block == Block::Air {
                    continue;
                }
                if matches!(
                    crate::blockstate::family(block),
                    crate::blockstate::Family::Sign | crate::blockstate::Family::WallSign
                ) {
                    if let Some(sign) = world.sign_at(wx, wy, wz) {
                        if sign.rotation != 0 {
                            sign_cells.push(([wx, wy, wz], -(sign.rotation as f32) * 22.5));
                        }
                    }
                }
                // v0.35.9 perf: blocks whose fallback faces all cull
                // against neighbours emit nothing when every
                // neighbour is opaque (interior stone/dirt/leaves) —
                // skip light sampling and the element loop entirely.
                // Pack-model blocks and water keep the full path.
                if block != Block::Water && block != Block::Lava {
                    let id = block.id() as usize;
                    if !has_model[id] && all_culled[id] {
                        let opaque =
                            |x: i32, y: i32, z: i32| snap.get_block(x, y, z).is_opaque();
                        if opaque(wx - 1, wy, wz)
                            && opaque(wx + 1, wy, wz)
                            && opaque(wx, wy - 1, wz)
                            && opaque(wx, wy + 1, wz)
                            && opaque(wx, wy, wz - 1)
                            && opaque(wx, wy, wz + 1)
                        {
                            continue;
                        }
                    }
                }

                // Water surface lowered to 14/16 when exposed (vanilla
                // liquid shape); only the model-less fallback needs it.
                let water_shape = if block == Block::Lava {
                    let has_model =
                        matches!(models.base_model(block), Some(m) if !m.elements.is_empty());
                    if has_model {
                        None
                    } else {
                        Some(crate::model::lava_fallback_elements(
                            snap.get_block(wx, wy + 1, wz) == Block::Air,
                        ))
                    }
                } else if block == Block::Water {
                    let has_model =
                        matches!(models.base_model(block), Some(m) if !m.elements.is_empty());
                    if has_model {
                        None
                    } else {
                        Some(crate::model::water_fallback_elements(
                            snap.get_block(wx, wy + 1, wz) == Block::Air,
                        ))
                    }
                } else {
                    None
                };
                if let Some(elements) = &water_shape {
                    emit_elements(&mut mesh, &snap, wx, wy, wz, block, elements, tile_by_path, ao_enabled, None);
                    continue;
                }
                // State-driven models (generated state tables): multipart
                // blocks emit the parts selected by the state's bitmask;
                // variant blocks use the model indexed by the state byte
                // (state 0 is the base model). State-blind model maps skip
                // both and behave exactly as before.
                if let Some(parts) = models.state_parts(block, state) {
                    for part in parts {
                        if !part.elements.is_empty() {
                            emit_elements(
                                &mut mesh,
                                &snap,
                                wx,
                                wy,
                                wz,
                                block,
                                &part.elements,
                                tile_by_path,
                                ao_enabled,
                                None,
                            );
                        }
                    }
                    continue;
                }
                let resolved = if state != 0 {
                    models.state_model(block, state).or_else(|| {
                        if has_model[block.id() as usize] {
                            models.base_model(block)
                        } else {
                            None
                        }
                    })
                } else if has_model[block.id() as usize] {
                    models.base_model(block)
                } else {
                    None
                };
                match resolved {
                    Some(model) if !model.elements.is_empty() => {
                        emit_elements(
                            &mut mesh,
                            &snap,
                            wx,
                            wy,
                            wz,
                            block,
                            &model.elements,
                            tile_by_path,
                            ao_enabled,
                            None,
                        );
                    }
                    _ => {
                        // State-dependent fallback (generated beds): build
                        // the shape from the state byte; every other block
                        // keeps the precomputed per-id fallback + UVs.
                        if state != 0 && crate::blockstate::stateful_fallback(block) {
                            let els = crate::model::fallback_elements_state(block, state);
                            emit_elements(
                                &mut mesh,
                                &snap,
                                wx,
                                wy,
                                wz,
                                block,
                                &els,
                                tile_by_path,
                                ao_enabled,
                                None,
                            );
                        } else {
                            emit_elements(
                                &mut mesh,
                                &snap,
                                wx,
                                wy,
                                wz,
                                block,
                                &fallbacks[block.id() as usize],
                                tile_by_path,
                                ao_enabled,
                                Some(&fallback_uvs[block.id() as usize]),
                            );
                        }
                    }
                }
            }
        }
    }

    // Rotate the vertices of every sign cell around its block center
    // (SignRenderer: -rotation * 22.5 degrees around Y).
    if !sign_cells.is_empty() {
        let by_cell: HashMap<(i32, i32, i32), f32> = sign_cells.into_iter().map(|([x, y, z], yaw)| ((x, y, z), yaw)).collect();
        for verts in [&mut mesh.opaque, &mut mesh.cutout, &mut mesh.transparent] {
            for v in verts.iter_mut() {
                let cell = (
                    v.pos[0].floor() as i32,
                    v.pos[1].floor() as i32,
                    v.pos[2].floor() as i32,
                );
                if let Some(yaw) = by_cell.get(&cell) {
                    rotate_vertex_y(v, cell.0 as f32 + 0.5, cell.2 as f32 + 0.5, *yaw);
                }
            }
        }
    }

    mesh
}

/// Rotates one vertex position around the vertical axis at (`cx`, `cz`).
fn rotate_vertex_y(v: &mut Vertex, cx: f32, cz: f32, yaw_deg: f32) {
    if yaw_deg == 0.0 {
        return;
    }
    let (s, c) = yaw_deg.to_radians().sin_cos();
    let dx = v.pos[0] - cx;
    let dz = v.pos[2] - cz;
    v.pos[0] = cx + dx * c - dz * s;
    v.pos[2] = cz + dx * s + dz * c;
}

/// Chunks whose meshes may change when the block at world (`x`, `z`) is
/// edited: the block's own chunk, plus the neighbour chunk across an edge
/// when the block sits on that chunk border (local 0 or 15 on an axis).
pub fn dirty_chunks_for_edit(x: i32, z: i32) -> Vec<(i32, i32)> {
    let cx = x.div_euclid(CHUNK_X as i32);
    let cz = z.div_euclid(CHUNK_Z as i32);
    let lx = x.rem_euclid(CHUNK_X as i32);
    let lz = z.rem_euclid(CHUNK_Z as i32);

    let mut dirty = vec![(cx, cz)];
    if lx == 0 {
        dirty.push((cx - 1, cz));
    }
    if lx == CHUNK_X as i32 - 1 {
        dirty.push((cx + 1, cz));
    }
    if lz == 0 {
        dirty.push((cx, cz - 1));
    }
    if lz == CHUNK_Z as i32 - 1 {
        dirty.push((cx, cz + 1));
    }
    dirty
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{Block, Face};
    use crate::model::{ModelDir, ModelElement, ModelFace, ResolvedModel};

    #[test]
    fn sign_rotation_rotates_around_block_center() {
        let mut v = Vertex {
            pos: [1.0, 2.0, 0.5],
            ..Vertex::default()
        };
        rotate_vertex_y(&mut v, 0.5, 0.5, 90.0);
        // (dx, dz) = (0.5, 0.0) rotates to (0.0, 0.5).
        assert!((v.pos[0] - 0.5).abs() < 1e-5, "{:?}", v.pos);
        assert!((v.pos[2] - 1.0).abs() < 1e-5, "{:?}", v.pos);
        assert_eq!(v.pos[1], 2.0, "Y is untouched");
        let mut v = Vertex {
            pos: [1.0, 0.0, 0.0],
            ..Vertex::default()
        };
        rotate_vertex_y(&mut v, 0.5, 0.5, 180.0);
        assert!((v.pos[0] - 0.0).abs() < 1e-5, "{:?}", v.pos);
        assert!((v.pos[2] - 1.0).abs() < 1e-5, "{:?}", v.pos);
    }

    #[test]
    fn fallback_item_quads_cover_every_block_id() {
        // Used to panic with "the len is 1024 but the index is 1028" for
        // generated blocks above the old ceiling.
        let last = Block::from_id(crate::block::BLOCK_COUNT - 1);
        let _ = fallback_item_quads(last);
        let _ = fallback_item_quads(Block::Stone);
    }
    use crate::texture::atlas_uv;
    use std::collections::HashMap;
    use crate::world::{World, CHUNK_X, CHUNK_Y, CHUNK_Z, DEFAULT_SEED};

    fn clear_chunk(world: &mut World, cx: i32, cz: i32) {
        for lx in 0..CHUNK_X as i32 {
            for lz in 0..CHUNK_Z as i32 {
                for y in 0..CHUNK_Y as i32 {
                    let wx = cx * CHUNK_X as i32 + lx;
                    let wz = cz * CHUNK_Z as i32 + lz;
                    assert!(
                        world.set_block(wx, y, wz, Block::Air),
                        "chunk ({cx}, {cz}) must be ensured before clearing"
                    );
                }
            }
        }
    }

    fn empty_world(chunks: &[(i32, i32)]) -> World {
        let mut world = World::new(DEFAULT_SEED);
        for &(cx, cz) in chunks {
            world.ensure_chunk(cx, cz);
        }
        for &(cx, cz) in chunks {
            clear_chunk(&mut world, cx, cz);
        }
        world
    }

    fn place(world: &mut World, x: i32, y: i32, z: i32, block: Block) {
        assert!(world.set_block(x, y, z, block), "place at ({x}, {y}, {z})");
    }

    #[test]
    fn single_stone_block_in_air_emits_six_opaque_faces() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.opaque.len(), 24);
        assert!(mesh.transparent.is_empty());
    }

    #[test]
    fn two_adjacent_stone_blocks_cull_internal_faces() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        place(&mut world, 9, 32, 8, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);

        // 12 faces minus the 2 internal faces = 10 faces * 6 vertices.
        assert_eq!(mesh.opaque.len(), 40);
        assert!(mesh.transparent.is_empty());
    }

    #[test]
    fn block_surrounded_by_opaque_blocks_emits_no_face_for_centre_block() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        for (x, y, z) in [
            (7, 32, 8),
            (9, 32, 8),
            (8, 31, 8),
            (8, 33, 8),
            (8, 32, 7),
            (8, 32, 9),
        ] {
            place(&mut world, x, y, z, Block::Stone);
        }

        let mesh = build_chunk_mesh(&world, 0, 0);

        // No emitted face lies on the centre block (all of its faces culled).
        // Neighbour faces share corner/edge vertices with the centre cube,
        // so this counts whole 6-vertex faces, not individual vertices.
        let centre_faces = mesh
            .opaque
            .chunks(4)
            .filter(|face| {
                face.iter().all(|v| {
                    (8.0..=9.0).contains(&v.pos[0])
                        && (32.0..=33.0).contains(&v.pos[1])
                        && (8.0..=9.0).contains(&v.pos[2])
                })
            })
            .count();
        assert_eq!(centre_faces, 0);
        // The six neighbours are only edge/corner-adjacent to each other and
        // face-adjacent to the centre, so each emits 5 faces: 6 * 5 * 6.
        assert_eq!(mesh.opaque.len(), 120);
        assert!(mesh.transparent.is_empty());
    }

    #[test]
    fn single_glass_block_goes_to_transparent_mesh() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Glass);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.transparent.len(), 24);
        assert!(mesh.opaque.is_empty());
        assert!(mesh.cutout.is_empty());
    }

    #[test]
    fn chest_and_torch_go_to_cutout_mesh_not_transparent() {
        // Java 1:1 layers: a chest's far faces must depth-occlude its
        // near faces (cutout, depth-writing), never blend see-through.
        for block in [Block::ChestSouth, Block::RedstoneTorch, Block::OakDoorLower] {
            assert_eq!(block.render_layer(), crate::block::RenderLayer::Cutout);
            let mut world = empty_world(&[(0, 0)]);
            place(&mut world, 8, 32, 8, block);
            let mesh = build_chunk_mesh(&world, 0, 0);
            assert!(!mesh.cutout.is_empty(), "{block:?} must emit cutout geometry");
            assert!(mesh.transparent.is_empty(), "{block:?} must not blend");
            assert!(mesh.opaque.is_empty(), "{block:?} must not be solid-layer");
            assert_eq!(mesh.cutout.len() % 4, 0);
            assert_eq!(mesh.cutout_idx.len(), mesh.cutout.len() / 4 * 6);
        }
        // The translucent trio stays blended.
        for block in [Block::Water, Block::Glass, Block::Ice] {
            assert_eq!(
                block.render_layer(),
                crate::block::RenderLayer::Translucent,
                "{block:?}"
            );
        }
        assert_eq!(Block::Stone.render_layer(), crate::block::RenderLayer::Solid);
    }

    #[test]
    fn item_quads_keep_real_block_shapes() {
        // Held/dropped blocks must render their real model, not a cube:
        // a slab is half-height, redstone dust is a flat patch, a chest
        // is a tall inset body+lid.
        let slab = fallback_item_quads(Block::OakSlab);
        assert!(!slab.is_empty(), "slab item model must emit quads");
        for q in slab {
            for c in q.corners {
                assert!(c[1] >= -0.5 - 1e-6 && c[1] <= 0.0 + 1e-6, "slab corner y={c:?}");
                assert!(c[0].abs() <= 0.5 + 1e-6 && c[2].abs() <= 0.5 + 1e-6);
            }
        }
        let dust = fallback_item_quads(Block::RedstoneDust);
        assert!(!dust.is_empty(), "dust item model must emit quads");
        let ys: Vec<f32> = dust.iter().flat_map(|q| q.corners.map(|c| c[1])).collect();
        let (lo, hi) = ys.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
            (lo.min(*y), hi.max(*y))
        });
        assert!(
            hi - lo <= 1.0 / 16.0 + 1e-6 && hi <= -0.375,
            "dust must be a floor patch, got y span {lo}..{hi}"
        );
        let chest = fallback_item_quads(Block::ChestSouth);
        assert!(!chest.is_empty(), "chest item model must emit quads");
        let ys: Vec<f32> = chest.iter().flat_map(|q| q.corners.map(|c| c[1])).collect();
        let (lo, hi) = ys.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
            (lo.min(*y), hi.max(*y))
        });
        assert!(hi - lo > 0.5, "chest must be taller than a slab: {lo}..{hi}");
        assert!(lo >= -0.5 - 1e-6 && hi <= 0.5 + 1e-6);
    }

    #[test]
    fn two_adjacent_water_blocks_cull_shared_face() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Water);
        place(&mut world, 9, 32, 8, Block::Water);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.transparent.len(), 40);
        assert!(mesh.opaque.is_empty());
    }

    #[test]
    fn empty_chunk_emits_no_vertices() {
        let world = empty_world(&[(0, 0)]);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert!(mesh.opaque.is_empty());
        assert!(mesh.transparent.is_empty());
    }

    #[test]
    fn dirty_chunks_for_edit_includes_border_neighbours() {
        let west_border = dirty_chunks_for_edit(16, 0);
        assert!(west_border.contains(&(0, 0)), "{west_border:?}");
        assert!(west_border.contains(&(1, 0)), "{west_border:?}");

        assert_eq!(dirty_chunks_for_edit(24, 8), vec![(1, 0)]);

        // East edge and a negative-coordinate corner.
        let east_edge = dirty_chunks_for_edit(31, 8);
        assert!(east_edge.contains(&(1, 0)), "{east_edge:?}");
        assert!(east_edge.contains(&(2, 0)), "{east_edge:?}");

        let negative_corner = dirty_chunks_for_edit(-1, -1);
        assert!(negative_corner.contains(&(-1, -1)), "{negative_corner:?}");
        assert!(negative_corner.contains(&(0, -1)), "{negative_corner:?}");
        assert!(negative_corner.contains(&(-1, 0)), "{negative_corner:?}");
    }

    #[test]
    fn all_uvs_in_unit_range_and_no_vertex_outside_requested_chunk() {
        let mut world = empty_world(&[(0, 0), (-1, -1)]);
        place(&mut world, 0, 32, 0, Block::Grass);
        place(&mut world, 15, 32, 15, Block::Stone);
        place(&mut world, 15, 32, 0, Block::Glass);
        place(&mut world, 0, 32, 15, Block::Water);

        let mesh = build_chunk_mesh(&world, 0, 0);
        assert!(!mesh.opaque.is_empty());
        assert!(!mesh.transparent.is_empty());
        for v in mesh.opaque.iter().chain(mesh.transparent.iter()) {
            assert!((0.0..=1.0).contains(&v.uv[0]), "u={}", v.uv[0]);
            assert!((0.0..=1.0).contains(&v.uv[1]), "v={}", v.uv[1]);
            assert!((0.0..=16.0).contains(&v.pos[0]), "x={}", v.pos[0]);
            assert!((0.0..=64.0).contains(&v.pos[1]), "y={}", v.pos[1]);
            assert!((0.0..=16.0).contains(&v.pos[2]), "z={}", v.pos[2]);
        }

        place(&mut world, -16, 32, -16, Block::Stone);
        place(&mut world, -1, 32, -1, Block::Stone);
        let mesh = build_chunk_mesh(&world, -1, -1);
        assert!(!mesh.opaque.is_empty());
        for v in mesh.opaque.iter().chain(mesh.transparent.iter()) {
            assert!((0.0..=1.0).contains(&v.uv[0]), "u={}", v.uv[0]);
            assert!((0.0..=1.0).contains(&v.uv[1]), "v={}", v.uv[1]);
            assert!((-16.0..=0.0).contains(&v.pos[0]), "x={}", v.pos[0]);
            assert!((0.0..=64.0).contains(&v.pos[1]), "y={}", v.pos[1]);
            assert!((-16.0..=0.0).contains(&v.pos[2]), "z={}", v.pos[2]);
        }
    }

    #[test]
    fn shading_matches_face_direction() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);

        let count = |shade: f32| mesh.opaque.iter().filter(|v| v.shade == shade).count();
        assert_eq!(count(1.0), 4, "top");
        assert_eq!(count(0.55), 4, "bottom");
        assert_eq!(count(0.8), 8, "east/west");
        assert_eq!(count(0.65), 8, "north/south");
        assert_eq!(mesh.opaque.len(), 24);
    }

    #[test]
    fn lateral_faces_have_upright_uvs_v0_at_top() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Grass);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let (_u0, v0, _u1, v1) = atlas_uv(Block::Grass.tile(Face::East));

        let mut side_vertices = 0;
        for v in &mesh.opaque {
            if v.shade == 0.8 || v.shade == 0.65 {
                side_vertices += 1;
                if v.pos[1] == 33.0 {
                    assert!((v.uv[1] - v0).abs() < 1e-6, "top side v={}", v.uv[1]);
                } else if v.pos[1] == 32.0 {
                    assert!((v.uv[1] - v1).abs() < 1e-6, "bottom side v={}", v.uv[1]);
                } else {
                    panic!("side vertex at unexpected y={}", v.pos[1]);
                }
            }
        }
        assert_eq!(side_vertices, 16);
    }

    #[test]
    fn grass_tiles_are_selected_per_face() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Grass);

        let mesh = build_chunk_mesh(&world, 0, 0);

        let assert_in_tile = |vertices: &[Vertex], tile: u16, what: &str| {
            assert!(!vertices.is_empty(), "{what} must have vertices");
            let (u0, v0, u1, v1) = atlas_uv(tile);
            for v in vertices {
                assert!(
                    v.uv[0] >= u0 - 1e-6 && v.uv[0] <= u1 + 1e-6,
                    "{what} u={} outside tile {tile} [{u0}, {u1}]",
                    v.uv[0]
                );
                assert!(
                    v.uv[1] >= v0 - 1e-6 && v.uv[1] <= v1 + 1e-6,
                    "{what} v={} outside tile {tile} [{v0}, {v1}]",
                    v.uv[1]
                );
            }
        };

        let top: Vec<Vertex> = mesh
            .opaque
            .iter()
            .filter(|v| v.shade == 1.0)
            .copied()
            .collect();
        let bottom: Vec<Vertex> = mesh
            .opaque
            .iter()
            .filter(|v| v.shade == 0.55)
            .copied()
            .collect();
        let sides: Vec<Vertex> = mesh
            .opaque
            .iter()
            .filter(|v| v.shade == 0.8 || v.shade == 0.65)
            .copied()
            .collect();

        assert_in_tile(&top, Block::Grass.tile(Face::Top), "grass top");
        assert_in_tile(&bottom, Block::Grass.tile(Face::Bottom), "grass bottom");
        assert_in_tile(&sides, Block::Grass.tile(Face::East), "grass side");
    }

    #[test]
    fn triangles_wind_outward_from_block_centre() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.opaque.len(), 24);
        assert_eq!(mesh.opaque.len() % 4, 0);
        let centre = [8.5f32, 32.5, 8.5];
        for face in mesh.opaque.chunks(4) {
            let mut face_centre = [0.0f32; 3];
            for v in face {
                for i in 0..3 {
                    face_centre[i] += v.pos[i] / 4.0;
                }
            }
            let a = face[0].pos;
            let b = face[1].pos;
            let c = face[2].pos;
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let outward = [
                face_centre[0] - centre[0],
                face_centre[1] - centre[1],
                face_centre[2] - centre[2],
            ];
            let dot = cross[0] * outward[0] + cross[1] * outward[1] + cross[2] * outward[2];
            assert!(dot > 0.49, "cross {cross:?} vs outward {outward:?}");
        }
    }

    #[test]
    fn chunk_border_neighbour_culls_face_across_chunks() {
        let mut world = empty_world(&[(0, 0), (1, 0)]);
        place(&mut world, 15, 32, 8, Block::Stone);
        place(&mut world, 16, 32, 8, Block::Stone);

        let mesh0 = build_chunk_mesh(&world, 0, 0);
        let mesh1 = build_chunk_mesh(&world, 1, 0);

        // Each chunk sees one in-chunk block whose shared face is culled by
        // the (opaque) neighbour in the adjacent chunk: 5 faces * 6.
        assert_eq!(mesh0.opaque.len(), 20);
        assert_eq!(mesh1.opaque.len(), 20);
        assert!(mesh0.transparent.is_empty());
        assert!(mesh1.transparent.is_empty());
    }

    fn mface(
        uv: [f32; 4],
        texture: &str,
        cullface: Option<ModelDir>,
        rotation: u16,
    ) -> ModelFace {
        ModelFace {
            uv,
            texture: texture.to_string(),
            tintindex: None,
            cullface,
            rotation,
        }
    }

    fn full_face(texture: &str) -> Option<ModelFace> {
        Some(mface([0.0, 0.0, 16.0, 16.0], texture, None, 0))
    }

    fn element(
        from: [f32; 3],
        to: [f32; 3],
        faces: [Option<ModelFace>; 6],
    ) -> ModelElement {
        ModelElement { from, to, faces }
    }

    fn model_map(block: Block, elements: Vec<ModelElement>) -> HashMap<Block, ResolvedModel> {
        let mut map = HashMap::new();
        map.insert(block, ResolvedModel { elements });
        map
    }

    #[test]
    fn half_height_element_emits_only_lower_half_faces() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        // One element, half the block height (to.y = 8 of 16), no down face:
        // only the top of the half-element and the four sides are present.
        let el = element(
            [0.0, 0.0, 0.0],
            [16.0, 8.0, 16.0],
            [
                None,
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                full_face("block/stone.png"),
            ],
        );
        let models = model_map(Block::Stone, vec![el]);

        let mesh = build_chunk_mesh_with_models(&world, 0, 0, &models);

        // 4 lateral faces + top of the half element = 5 faces * 6 vertices.
        assert_eq!(mesh.opaque.len(), 20);
        assert!(mesh.transparent.is_empty());
        let (tu0, tv0, tu1, tv1) = atlas_uv(Block::Stone.tile(Face::East));
        let mut saw_top = false;
        for v in &mesh.opaque {
            assert!(
                (32.0..=32.5).contains(&v.pos[1]),
                "vertex y={} outside the lower half",
                v.pos[1]
            );
            if v.pos[1] == 32.5 {
                saw_top = true;
            }
            assert!(
                v.uv[0] >= tu0 - 1e-6 && v.uv[0] <= tu1 + 1e-6,
                "u={} outside stone tile",
                v.uv[0]
            );
            assert!(
                v.uv[1] >= tv0 - 1e-6 && v.uv[1] <= tv1 + 1e-6,
                "v={} outside stone tile",
                v.uv[1]
            );
        }
        assert!(saw_top, "the half element's top face must be present");
    }

    #[test]
    fn cullface_east_hides_face_behind_opaque_neighbour() {
        let mut world = empty_world(&[(0, 0), (1, 0)]);
        place(&mut world, 15, 32, 8, Block::Stone);

        let el = element(
            [0.0, 0.0, 0.0],
            [16.0, 16.0, 16.0],
            [
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                full_face("block/stone.png"),
                Some(mface(
                    [0.0, 0.0, 16.0, 16.0],
                    "block/stone.png",
                    Some(ModelDir::East),
                    0,
                )),
            ],
        );
        let models = model_map(Block::Stone, vec![el]);

        let count_east_plane_faces = |mesh: &MeshData| {
            mesh.opaque
                .chunks(4)
                .filter(|face| face.iter().all(|v| v.pos[0] == 16.0))
                .count()
        };

        // Air to the east (in the neighbouring chunk, not meshed here): shown.
        let mesh = build_chunk_mesh_with_models(&world, 0, 0, &models);
        assert_eq!(mesh.opaque.len(), 24);
        assert_eq!(count_east_plane_faces(&mesh), 1, "east face must appear");

        // Opaque neighbour to the east: cullface hides the east face.
        place(&mut world, 16, 32, 8, Block::Dirt);
        let mesh = build_chunk_mesh_with_models(&world, 0, 0, &models);
        assert_eq!(count_east_plane_faces(&mesh), 0, "east face must be culled");
        assert_eq!(mesh.opaque.len(), 20);
    }

    #[test]
    fn cactus_fallback_three_boxes_emit_fractional_vertices() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Cactus);

        let mesh = build_chunk_mesh(&world, 0, 0);

        // Vanilla el0 fallback: full-box core emits only its Down/Up caps
        // (2 faces) and the two arm slabs emit their 2 side faces each
        // (4 faces) — 6 faces * 6 vertices = 36, geometrically distinct
        // from a plain cube via the fractional arm coordinates below.
        assert_eq!(
            mesh.opaque.len(),
            24,
            "cactus fallback (caps + arm sides) must emit exactly 36 vertices, got {}",
            mesh.opaque.len()
        );
        assert!(mesh.transparent.is_empty());
        let has_x = |x: f32| mesh.opaque.iter().any(|v| (v.pos[0] - x).abs() < 1e-6);
        assert!(has_x(8.0 + 1.0 / 16.0), "arm vertex at x = 8 + 1/16 missing");
        assert!(has_x(8.0 + 15.0 / 16.0), "arm vertex at x = 8 + 15/16 missing");
    }

    #[test]
    fn fence_arms_emit_only_toward_fence_or_opaque_neighbours() {
        let face = || Some(mface([0.0, 0.0, 16.0, 16.0], "block/oak_planks.png", None, 0));
        let models = model_map(
            Block::OakFence,
            vec![
                element([6.0, 0.0, 6.0], [10.0, 16.0, 10.0], [face(), face(), face(), face(), face(), face()]),
                element([10.0, 12.0, 6.0], [16.0, 14.0, 10.0], [face(), face(), face(), face(), face(), face()]),
                element([0.0, 12.0, 6.0], [6.0, 14.0, 10.0], [face(), face(), face(), face(), face(), face()]),
            ],
        );
        // Isolated fence: post only (6 faces x 6 verts; fences are
        // cutout-layer blocks, so faces land in the cutout vec).
        let total = |m: &MeshData| m.opaque.len() + m.cutout.len() + m.transparent.len();
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::OakFence);
        let single = build_chunk_mesh_with_models(&world, 0, 0, &models);
        assert_eq!(total(&single), 24, "isolated fence is post-only");
        // Neighbour fence east: both connecting arms emit.
        place(&mut world, 9, 32, 8, Block::OakFence);
        let pair = build_chunk_mesh_with_models(&world, 0, 0, &models);
        assert!(
            total(&pair) > 48,
            "connected arms must add vertices: {}",
            total(&pair)
        );
        // Opaque neighbour also connects.
        let mut world2 = empty_world(&[(0, 0)]);
        place(&mut world2, 8, 32, 8, Block::OakFence);
        place(&mut world2, 9, 32, 8, Block::Stone);
        let beside = build_chunk_mesh_with_models(&world2, 0, 0, &models);
        assert!(
            total(&beside) > 24 + 24,
            "east arm toward opaque stone must emit: {}",
            total(&beside)
        );
    }

    #[test]
    fn uv_rotation_90_permutates_face_corners() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        let east_only = |rotation: u16| {
            model_map(
                Block::Stone,
                vec![element(
                    [0.0, 0.0, 0.0],
                    [16.0, 16.0, 16.0],
                    [
                        None,
                        None,
                        None,
                        None,
                        None,
                        Some(mface([0.0, 0.0, 16.0, 16.0], "block/stone.png", None, rotation)),
                    ],
                )],
            )
        };

        let (u0, v0, u1, _v1) = atlas_uv(Block::Stone.tile(Face::East));

        let base = build_chunk_mesh_with_models(&world, 0, 0, &east_only(0));
        assert_eq!(base.opaque.len(), 4);
        assert_eq!(base.opaque[0].pos, [9.0, 33.0, 9.0]);
        assert!(
            (base.opaque[0].uv[0] - u0).abs() < 1e-6 && (base.opaque[0].uv[1] - v0).abs() < 1e-6,
            "unrotated corner 0 uv = {:?}, expected ({u0}, {v0})",
            base.opaque[0].uv
        );

        let rotated = build_chunk_mesh_with_models(&world, 0, 0, &east_only(90));
        assert_eq!(rotated.opaque.len(), 4);
        // Same positions, permuted UVs: 90 degrees maps normalized (s, t) to
        // (1 - t, s), so corner 0 (s,t) = (0,0) takes uv (u1, v0) and
        // corner 1 (0,1) takes (u0, v0).
        assert_eq!(rotated.opaque[0].pos, base.opaque[0].pos);
        assert!(
            (rotated.opaque[0].uv[0] - u1).abs() < 1e-6 && (rotated.opaque[0].uv[1] - v0).abs() < 1e-6,
            "rotated corner 0 uv = {:?}, expected ({u1}, {v0})",
            rotated.opaque[0].uv
        );
        assert_eq!(rotated.opaque[1].pos, base.opaque[1].pos);
        assert!(
            (rotated.opaque[1].uv[0] - u0).abs() < 1e-6 && (rotated.opaque[1].uv[1] - v0).abs() < 1e-6,
            "rotated corner 1 uv = {:?}, expected ({u0}, {v0})",
            rotated.opaque[1].uv
        );
    }

    #[test]
    fn uv_subrect_maps_into_tile() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        let models = model_map(
            Block::Stone,
            vec![element(
                [0.0, 0.0, 0.0],
                [16.0, 16.0, 16.0],
                [
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(mface([4.0, 4.0, 8.0, 12.0], "block/stone.png", None, 0)),
                ],
            )],
        );

        let mesh = build_chunk_mesh_with_models(&world, 0, 0, &models);
        assert_eq!(mesh.opaque.len(), 4);

        let (u0, v0, u1, v1) = atlas_uv(Block::Stone.tile(Face::East));
        // Corner 0 takes sub-rect (x1, y1) = (4, 4): a quarter into the tile.
        assert_eq!(mesh.opaque[0].pos, [9.0, 33.0, 9.0]);
        assert!((mesh.opaque[0].uv[0] - (u0 + 0.25 * (u1 - u0))).abs() < 1e-6);
        assert!((mesh.opaque[0].uv[1] - (v0 + 0.25 * (v1 - v0))).abs() < 1e-6);
        // Corner 2 takes sub-rect (x2, y2) = (8, 12): half across, 3/4 down.
        assert_eq!(mesh.opaque[2].pos, [9.0, 32.0, 8.0]);
        assert!((mesh.opaque[2].uv[0] - (u0 + 0.5 * (u1 - u0))).abs() < 1e-6);
        assert!((mesh.opaque[2].uv[1] - (v0 + 0.75 * (v1 - v0))).abs() < 1e-6);
    }

    #[test]
    fn degenerate_element_is_skipped() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        // from.x == to.x: degenerate on x, must emit nothing.
        let models = model_map(
            Block::Stone,
            vec![element(
                [8.0, 0.0, 0.0],
                [8.0, 16.0, 16.0],
                [
                    full_face("block/stone.png"),
                    full_face("block/stone.png"),
                    full_face("block/stone.png"),
                    full_face("block/stone.png"),
                    full_face("block/stone.png"),
                    full_face("block/stone.png"),
                ],
            )],
        );

        let mesh = build_chunk_mesh_with_models(&world, 0, 0, &models);
        assert!(mesh.opaque.is_empty(), "degenerate element must emit no vertices");
        assert!(mesh.transparent.is_empty());
    }

    // ---- Per-vertex ambient occlusion (Task 2) ----
    //
    // Documented AO table: both side cells solid -> 0.45 regardless of
    // the diagonal (vanilla rule); otherwise by occluder count in the
    // face plane: 3 -> 0.45, 2 -> 0.65, 1 -> 0.8, 0 -> 1.0.
    // Top-face corners of a block at (8, 32, 8):
    //   c0 (8,33,8) NW, c1 (8,33,9) SW, c2 (9,33,9) SE, c3 (9,33,8) NE.

    fn top_face_of<'a>(verts: &'a [Vertex], x: f32, z: f32) -> &'a [Vertex] {
        verts
            .chunks(4)
            .find(|face| {
                face.iter().all(|v| {
                    v.pos[1] == 33.0
                        && (x..=x + 1.0).contains(&v.pos[0])
                        && (z..=z + 1.0).contains(&v.pos[2])
                })
            })
            .expect("top face not found")
    }

    /// East face (x = 9 plane) of the block at (8, 32, 8).
    fn east_face_of<'a>(verts: &'a [Vertex]) -> &'a [Vertex] {
        verts
            .chunks(4)
            .find(|face| {
                face.iter().all(|v| {
                    v.pos[0] == 9.0
                        && (32.0..=33.0).contains(&v.pos[1])
                        && (8.0..=9.0).contains(&v.pos[2])
                })
            })
            .expect("east face not found")
    }

    fn shade_at(face: &[Vertex], pos: [f32; 3]) -> f32 {
        face.iter()
            .find(|v| v.pos == pos)
            .unwrap_or_else(|| panic!("no vertex at {pos:?}"))
            .shade
    }

    fn tri_positions(tri: &[Vertex]) -> Vec<[f32; 3]> {
        let mut ps: Vec<[f32; 3]> = tri.iter().map(|v| v.pos).collect();
        ps.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ps
    }

    fn sorted(mut ps: Vec<[f32; 3]>) -> Vec<[f32; 3]> {
        ps.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ps
    }

    #[test]
    fn ao_isolated_block_keeps_legacy_face_shades() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.opaque.len(), 24, "isolated block vertex count unchanged");
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);
        for pos in [[8.0, 33.0, 8.0], [8.0, 33.0, 9.0], [9.0, 33.0, 9.0], [9.0, 33.0, 8.0]] {
            assert_eq!(shade_at(top, pos), 1.0, "isolated top corner {pos:?}");
        }
    }

    #[test]
    fn ao_corner_darkens_only_touching_vertex() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        // Two side occluders of the SE top corner c2 (9,33,9): the cells
        // east (9,33,8) and south (8,33,9) in the layer above the block;
        // the diagonal cell (9,33,9) stays empty. Both sides solid ->
        // vanilla both-sides rule: c2 is level 0 -> x0.45 (the count
        // table alone would give x0.65 for 2 occluders). c1 sees the
        // south cell only and c3 the east cell only -> x0.8; c0 -> x1.0.
        place(&mut world, 9, 33, 8, Block::Stone);
        place(&mut world, 8, 33, 9, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);

        assert_eq!(top.len(), 4, "top face vertex count unchanged");
        assert_eq!(shade_at(top, [8.0, 33.0, 8.0]), 1.0, "NW c0");
        assert_eq!(shade_at(top, [8.0, 33.0, 9.0]), 0.8, "SW c1 (1 occluder)");
        assert_eq!(shade_at(top, [9.0, 33.0, 9.0]), 0.45, "SE c2 (both sides solid, diagonal empty)");
        assert_eq!(shade_at(top, [9.0, 33.0, 8.0]), 0.8, "NE c3 (1 occluder)");
        // ao(c0)+ao(c2) = 1.45 < ao(c1)+ao(c3) = 1.6: diagonal flips to c1-c3.
        let quad = mesh
            .opaque_idx
            .chunks(6)
            .find(|idx| {
                idx.iter().all(|&i| {
                    let p = mesh.opaque[i as usize].pos;
                    p[1] == 33.0 && (8.0..=9.0).contains(&p[0]) && (8.0..=9.0).contains(&p[2])
                })
            })
            .expect("top quad indices not found");
        let tri = |ix: &[u32]| sorted(ix.iter().map(|&i| mesh.opaque[i as usize].pos).collect());
        assert_eq!(
            tri(&quad[0..3]),
            sorted(vec![[8.0, 33.0, 8.0], [8.0, 33.0, 9.0], [9.0, 33.0, 8.0]])
        );
        assert_eq!(
            tri(&quad[3..6]),
            sorted(vec![[8.0, 33.0, 9.0], [9.0, 33.0, 9.0], [9.0, 33.0, 8.0]])
        );
    }

    #[test]
    fn ao_tunnel_corner_reaches_minimum() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        // All 3 occluders of SE corner c2: east, south, and the diagonal.
        place(&mut world, 9, 33, 8, Block::Stone);
        place(&mut world, 8, 33, 9, Block::Stone);
        place(&mut world, 9, 33, 9, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);

        assert_eq!(shade_at(top, [9.0, 33.0, 9.0]), 0.45, "SE c2 (3 occluders) x0.45");
        assert_eq!(shade_at(top, [8.0, 33.0, 9.0]), 0.8, "SW c1 (1 occluder)");
        assert_eq!(shade_at(top, [9.0, 33.0, 8.0]), 0.8, "NE c3 (1 occluder)");
        assert_eq!(shade_at(top, [8.0, 33.0, 8.0]), 1.0, "NW c0 (0 occluders)");
    }

    #[test]
    fn ao_flips_diagonal_when_alternate_pair_is_brighter() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        // NW corner c0 fully occluded (both sides + diagonal -> x0.45).
        // The west occluder (7,33,8) is also SW c1's west side, and the
        // north occluder (8,33,7) is also NE c3's north side: one solid
        // side each -> x0.8. SE c2 sees nothing -> x1.0.
        // ao(c0)+ao(c2) = 1.45 < ao(c1)+ao(c3) = 1.6: flip to c1-c3.
        place(&mut world, 7, 33, 8, Block::Stone);
        place(&mut world, 8, 33, 7, Block::Stone);
        place(&mut world, 7, 33, 7, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);

        assert_eq!(shade_at(top, [8.0, 33.0, 8.0]), 0.45, "NW c0");
        assert_eq!(shade_at(top, [8.0, 33.0, 9.0]), 0.8, "SW c1 (west occluder shared with c0)");
        assert_eq!(shade_at(top, [9.0, 33.0, 9.0]), 1.0, "SE c2");
        assert_eq!(shade_at(top, [9.0, 33.0, 8.0]), 0.8, "NE c3 (north occluder shared with c0)");
        // Flipped diagonal: index triangles are {c0,c1,c3} and
        // {c1,c2,c3} (vertices stay quad corners; the flip lives in
        // the index buffer now).
        let quad = mesh
            .opaque_idx
            .chunks(6)
            .find(|idx| {
                idx.iter().all(|&i| {
                    let p = mesh.opaque[i as usize].pos;
                    p[1] == 33.0 && (8.0..=9.0).contains(&p[0]) && (8.0..=9.0).contains(&p[2])
                })
            })
            .expect("top quad indices not found");
        let tri = |ix: &[u32]| sorted(ix.iter().map(|&i| mesh.opaque[i as usize].pos).collect());
        assert_eq!(
            tri(&quad[0..3]),
            sorted(vec![[8.0, 33.0, 8.0], [8.0, 33.0, 9.0], [9.0, 33.0, 8.0]])
        );
        assert_eq!(
            tri(&quad[3..6]),
            sorted(vec![[8.0, 33.0, 9.0], [9.0, 33.0, 9.0], [9.0, 33.0, 8.0]])
        );
    }

    #[test]
    fn ao_both_sides_rule_on_east_face() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        // East face (x=9 plane, face shade 0.8), top-south corner c0
        // (9,33,9): side cells in the layer east of the block are
        // up (9,33,8) and south (9,32,9); the diagonal cell (9,33,9)
        // stays empty. Both sides solid -> level 0, so
        // shade = 0.8 * 0.45 = 0.36 (count rule alone: 0.8 * 0.65 = 0.52).
        place(&mut world, 9, 33, 8, Block::Stone);
        place(&mut world, 9, 32, 9, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let east = east_face_of(&mesh.opaque);

        assert_eq!(east.len(), 4, "east face vertex count unchanged");
        let near = |actual: f32, expected: f32| (actual - expected).abs() < 1e-6;
        // c1 (9,32,9) bottom-south: south side only -> 0.8*0.8 = 0.64.
        // c2 (9,32,8) bottom-north: no occluders -> 0.8.
        // c3 (9,33,8) top-north: up side only -> 0.8*0.8 = 0.64.
        assert!(near(shade_at(east, [9.0, 33.0, 9.0]), 0.36), "c0 top-south both sides x0.45");
        assert!(near(shade_at(east, [9.0, 32.0, 9.0]), 0.64), "c1 bottom-south 1 occluder");
        assert!(near(shade_at(east, [9.0, 32.0, 8.0]), 0.8), "c2 bottom-north 0 occluders");
        assert!(near(shade_at(east, [9.0, 33.0, 8.0]), 0.64), "c3 top-north 1 occluder");
        // ao(c0)+ao(c2) = 1.45 < ao(c1)+ao(c3) = 1.6: diagonal flips to c1-c3.
        let quad = mesh
            .opaque_idx
            .chunks(6)
            .find(|idx| {
                idx.iter().all(|&i| {
                    let p = mesh.opaque[i as usize].pos;
                    p[0] == 9.0 && (32.0..=33.0).contains(&p[1]) && (8.0..=9.0).contains(&p[2])
                })
            })
            .expect("east quad indices not found");
        let tri = |ix: &[u32]| sorted(ix.iter().map(|&i| mesh.opaque[i as usize].pos).collect());
        assert_eq!(
            tri(&quad[0..3]),
            sorted(vec![[9.0, 33.0, 9.0], [9.0, 32.0, 9.0], [9.0, 33.0, 8.0]])
        );
        assert_eq!(
            tri(&quad[3..6]),
            sorted(vec![[9.0, 32.0, 9.0], [9.0, 32.0, 8.0], [9.0, 33.0, 8.0]])
        );
    }

    #[test]
    fn ao_not_applied_to_transparent_block() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Glass);
        // Same tunnel occluders as the opaque case: glass stays AO-free.
        place(&mut world, 9, 33, 8, Block::Stone);
        place(&mut world, 8, 33, 9, Block::Stone);
        place(&mut world, 9, 33, 9, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let top = top_face_of(&mesh.transparent, 8.0, 8.0);

        assert_eq!(top.len(), 4);
        for v in top {
            assert_eq!(v.shade, 1.0, "glass top vertex at {:?} must keep shade 1.0", v.pos);
        }
    }

    #[test]
    fn ao_occluders_must_be_opaque() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        // Glass in all 3 occluder cells of SE corner: no darkening.
        place(&mut world, 9, 33, 8, Block::Glass);
        place(&mut world, 8, 33, 9, Block::Glass);
        place(&mut world, 9, 33, 9, Block::Glass);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);

        assert_eq!(shade_at(top, [9.0, 33.0, 9.0]), 1.0, "glass must not occlude AO");
        assert_eq!(shade_at(top, [8.0, 33.0, 8.0]), 1.0);
    }

    #[test]
    fn ao_applies_to_model_element_faces_of_opaque_block() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        place(&mut world, 9, 33, 8, Block::Stone);
        place(&mut world, 8, 33, 9, Block::Stone);
        place(&mut world, 9, 33, 9, Block::Stone);

        // Top-only model element for stone (occluders use the same model).
        let el = element(
            [0.0, 0.0, 0.0],
            [16.0, 16.0, 16.0],
            [
                None,
                full_face("block/stone.png"),
                None,
                None,
                None,
                None,
            ],
        );
        let models = model_map(Block::Stone, vec![el]);

        let mesh = build_chunk_mesh_with_models(&world, 0, 0, &models);
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);

        assert_eq!(shade_at(top, [9.0, 33.0, 9.0]), 0.45, "element SE corner x0.45");
        assert_eq!(shade_at(top, [8.0, 33.0, 8.0]), 1.0, "element NW corner");
    }

    // ---- Per-vertex light sampling (Task 4) ----
    //
    // `Vertex.light` = [sky, block] sampled at the emitting block's cell
    // (`world.light_at` / `block_light_at`, level/15), on every face of
    // opaque and transparent blocks and of model elements alike.

    #[test]
    fn ao_one_side_plus_diagonal_fallthrough_is_065() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        // SE top corner c2 (9,33,9): east side cell (9,33,8) and the
        // diagonal cell (9,33,9) solid, south side cell (8,33,9) empty.
        // Two occluders without the both-sides rule -> count fallthrough
        // level 2 -> x0.65 (top face shade is 1.0).
        place(&mut world, 9, 33, 8, Block::Stone);
        place(&mut world, 9, 33, 9, Block::Stone);

        let mesh = build_chunk_mesh(&world, 0, 0);
        let top = top_face_of(&mesh.opaque, 8.0, 8.0);

        assert_eq!(shade_at(top, [9.0, 33.0, 9.0]), 0.65, "SE c2 (side + diagonal) x0.65");
        assert_eq!(shade_at(top, [8.0, 33.0, 8.0]), 1.0, "NW c0 (0 occluders)");
        assert_eq!(shade_at(top, [8.0, 33.0, 9.0]), 1.0, "SW c1 (0 occluders)");
        assert_eq!(shade_at(top, [9.0, 33.0, 8.0]), 0.8, "NE c3 (east occluder shared with c2)");
    }

    #[test]
    fn vertex_light_open_sky_is_full_and_block_light_zero() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Stone);
        world.apply_light_dirty();

        // Sanity: the world contract this test samples from.
        assert_eq!(world.light_at(8, 32, 8), 15, "open-sky cell must be sky-lit 15");
        assert_eq!(world.block_light_at(8, 32, 8), 0);

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.opaque.len(), 24);
        for v in &mesh.opaque {
            assert_eq!(v.light[0], 1.0, "open-sky vertex at {:?} must sample sky 15/15", v.pos);
            assert_eq!(v.light[1], 0.0, "no block light yet at {:?}", v.pos);
        }
    }

    #[test]
    fn vertex_light_under_opaque_roof_is_dimmed() {
        let mut world = empty_world(&[(0, 0)]);
        // Target block under a 9x9 opaque ceiling at y=34 (air gap at 33).
        place(&mut world, 8, 32, 8, Block::Stone);
        for x in 4..=12 {
            for z in 4..=12 {
                place(&mut world, x, 34, z, Block::Stone);
            }
        }
        world.apply_light_dirty();

        assert!(
            world.light_at(8, 32, 8) < 15,
            "roofed cell must lose sky light, got {}",
            world.light_at(8, 32, 8)
        );

        let mesh = build_chunk_mesh(&world, 0, 0);
        let in_target = |v: &Vertex| {
            (8.0..=9.0).contains(&v.pos[0])
                && (32.0..=33.0).contains(&v.pos[1])
                && (8.0..=9.0).contains(&v.pos[2])
        };
        let target_verts: Vec<&Vertex> = mesh.opaque.iter().filter(|v| in_target(v)).collect();
        assert_eq!(target_verts.len(), 24, "all six faces of the roofed block");
        for v in target_verts {
            assert!(v.light[0] < 1.0, "roofed vertex at {:?} must be dimmed, got {}", v.pos, v.light[0]);
            assert!(v.light[0] >= 0.0);
            assert_eq!(v.light[1], 0.0, "no block light yet at {:?}", v.pos);
        }
    }

    #[test]
    fn vertex_light_samples_cell_for_transparent_faces() {
        let mut world = empty_world(&[(0, 0)]);
        place(&mut world, 8, 32, 8, Block::Glass);
        world.apply_light_dirty();

        let mesh = build_chunk_mesh(&world, 0, 0);

        assert_eq!(mesh.transparent.len(), 24);
        for v in &mesh.transparent {
            assert_eq!(v.light[0], 1.0, "open-sky glass vertex at {:?}", v.pos);
            assert_eq!(v.light[1], 0.0, "no block light yet at {:?}", v.pos);
        }
    }
}
