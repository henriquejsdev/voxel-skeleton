//! wgpu renderer for the binary (declared as `mod render;` in `main.rs`,
//! it is not part of the library).
//!
//! One WGSL shader with two vertex entry points: `vs_main` applies the
//! world `view_proj` uniform, `vs_hud` passes clip-space positions through.
//! Two fragment entry points share the `VertexOutput` varyings:
//! `fs_main` (world/crack/lines) treats `uv.x < 0` as the sentinel for
//! flat-colour geometry (selection box lines): white × shade (no light or
//! fog applied). Otherwise it samples the atlas, applies the per-vertex
//! light curve (sky × day factor vs block light, see the shader) and
//! mixes in linear distance fog last. `fs_hud` keeps the legacy HUD
//! behaviour exactly (atlas × shade × `params.x`, sentinel white × shade)
//! and ignores vertex light and fog — it only passes the varyings through.

use std::borrow::Cow;
use std::collections::HashMap;
use std::num::NonZeroU64;

use wgpu::util::DeviceExt;

use voxel_skeleton::block::{Block, Face};
use voxel_skeleton::entity::EntityKind;
use voxel_skeleton::inventory::Item;
use voxel_skeleton::mesher::{ItemQuad, MeshData, Vertex};
use voxel_skeleton::raycast::RayHit;
use voxel_skeleton::texture::{
    atlas_uv, AtlasImage, TexImage, DESTROY_STAGES, DESTROY_TILE_PX,
};

/// HUD state rebuilt every frame by the game loop: which hotbar slot is
/// selected and the atlas tile shown in each slot (`None` for an empty
/// inventory slot, so no icon quad is drawn there; derived from the
/// inventory in `main` via `Block::tile(Face::North)`).
pub struct HudData {
    pub selected: usize,
    pub tiles: [Option<u16>; 9],
}

/// One dropped item entity to draw this frame (built by `main` from its
/// runtime list): the item, its physics centre, its age (bob + spin are
/// pure functions of age, below), and the sampled world light at its
/// cell (`[sky, block]` normalised 0..=1, like entity previews).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDraw {
    pub item: Item,
    pub pos: [f32; 3],
    pub age: f32,
    pub light: [f32; 2],
}

/// Mini-cube edge length for block items (blocks), centred on the
/// bobbed position.
const ITEM_CUBE_SIZE: f32 = 0.25;
/// Half edge of the flat sprite quad for non-block items. Jar: the
/// generated item plane is one block wide and the GROUND display scales
/// it 0.5 (`assets/minecraft/models/item/generated.json`), so the quad
/// spans half a block (half = 0.25).
const ITEM_SPRITE_HALF: f32 = 0.25;
/// Y-spin speed for item entities (radians/second). Jar
/// `ItemEntity.getSpin(age,off) = ageTicks/20 + off` (`czl.f`) is
/// 1 rad/s (age here is seconds). The per-item random phase offset is
/// not modelled (all drops spin in phase).
const ITEM_SPIN_SPEED: f32 = 1.0;
/// Bob: `sin(age * ITEM_BOB_FREQ) * ITEM_BOB_AMPLITUDE` vertical offset.
/// Jar `ItemEntityRenderer`: `sin(ageTicks/10 + phase)*0.1 + 0.1` —
/// 2 rad/s at amplitude 0.1 (the +0.1 mean lift is absorbed by the
/// physics rest offset, so this stays zero-mean).
const ITEM_BOB_FREQ: f32 = 2.0;
const ITEM_BOB_AMPLITUDE: f32 = 0.1;
/// Minimum resting centre height above the supporting block's top face
/// so the bob trough never clips the item into the block below:
/// largest half-size ([`ITEM_SPRITE_HALF`] 0.25 > cube half 0.125)
/// + bob amplitude (0.1) + 0.01 epsilon = 0.36. `main`'s physics rest
/// offset is this constant (single source of truth).
pub(crate) const ITEM_MIN_REST_OFFSET: f32 = ITEM_SPRITE_HALF + ITEM_BOB_AMPLITUDE + 0.01;

pub(crate) fn item_spin_angle(age: f32) -> f32 {
    age * ITEM_SPIN_SPEED
}

pub(crate) fn item_bob_offset(age: f32) -> f32 {
    (age * ITEM_BOB_FREQ).sin() * ITEM_BOB_AMPLITUDE
}

/// Builds world-space vertices for every item draw, split by pipeline:
/// block items become their real block model (beta.5.6: the per-block
/// `ItemQuad` cache from `mesher::block_item_quads` — slabs stay slabs,
/// stairs stay stairs; missing/empty entries fall back to the spinning
/// unit mini-cube sampling the atlas face tiles), drawn with the opaque
/// world pass on the atlas bind group; flat items become a vertical quad
/// spinning around Y sampling `Item::icon_tile()` (the same tile path
/// the HUD uses), drawn double-sided (all pipelines here cull nothing)
/// with the transparent pass so atlas alpha shows through. `Water`
/// block items fall back to the flat sprite (a water cube reads wrong
/// and water items cannot normally exist in an inventory). Glass items
/// keep their shape but join the transparent list (alpha tiles).
/// Rendering
/// position = physics centre + bob offset; spin is a pure Y rotation.
pub fn build_item_entity_vertices(
    items: &[ItemDraw],
    block_quads: &HashMap<Block, Vec<ItemQuad>>,
) -> (Vec<Vertex>, Vec<Vertex>) {
    // Unit-cube face corners (same table/order as mesher::FACES) with
    // per-face shade, so mini cubes shade like full blocks.
    const CUBE_FACES: [(Face, f32, [[f32; 3]; 4]); 6] = [
        (Face::Top, 1.0, [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
        (Face::Bottom, 0.55, [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]),
        (Face::North, 0.65, [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
        (Face::South, 0.65, [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]]),
        (Face::East, 0.8, [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]),
        (Face::West, 0.8, [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]]),
    ];
    let mut cubes: Vec<Vertex> = Vec::new();
    let mut sprites: Vec<Vertex> = Vec::new();
    for draw in items {
        if draw.item == Item::Block(Block::Air) {
            continue;
        }
        let centre = [
            draw.pos[0],
            draw.pos[1] + item_bob_offset(draw.age),
            draw.pos[2],
        ];
        let angle = item_spin_angle(draw.age);
        let (sin_a, cos_a) = angle.sin_cos();
        // Y rotation: local X -> [cos, 0, -sin], local Z -> [sin, 0, cos].
        let rot = |local: [f32; 3]| -> [f32; 3] {
            [
                centre[0] + (local[0] * cos_a + local[2] * sin_a),
                centre[1] + local[1],
                centre[2] + (-local[0] * sin_a + local[2] * cos_a),
            ]
        };
        match draw.item {
            Item::Block(block) if block != Block::Water => {
                // Real block model when the cache has one (beta.5.6);
                // quads are block-centred metres, scaled to the drop
                // size below. Empty/missing -> unit-cube fallback.
                if let Some(quads) = block_quads.get(&block).filter(|q| !q.is_empty()) {
                    for q in quads {
                        let mut quad = [Vertex::default(); 4];
                        for i in 0..4 {
                            let local = [
                                q.corners[i][0] * ITEM_CUBE_SIZE,
                                q.corners[i][1] * ITEM_CUBE_SIZE,
                                q.corners[i][2] * ITEM_CUBE_SIZE,
                            ];
                            quad[i] = Vertex {
                                pos: rot(local),
                                uv: q.uvs[i],
                                shade: q.shade,
                                light: draw.light,
                            };
                        }
                        let tris = [quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]];
                        if block == Block::Glass {
                            sprites.extend_from_slice(&tris);
                        } else {
                            cubes.extend_from_slice(&tris);
                        }
                    }
                    continue;
                }
                for &(face, shade, corners) in &CUBE_FACES {
                    let (u0, v0, u1, v1) = atlas_uv(block.tile(face));
                    let uvs = [[u0, v0], [u0, v1], [u1, v1], [u1, v0]];
                    let mut quad = [Vertex::default(); 4];
                    for i in 0..4 {
                        let local = [
                            (corners[i][0] - 0.5) * ITEM_CUBE_SIZE,
                            (corners[i][1] - 0.5) * ITEM_CUBE_SIZE,
                            (corners[i][2] - 0.5) * ITEM_CUBE_SIZE,
                        ];
                        quad[i] = Vertex {
                            pos: rot(local),
                            uv: uvs[i],
                            shade,
                            light: draw.light,
                        };
                    }
                    let tris = [quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]];
                    if block == Block::Glass {
                        // Glass tiles carry alpha: keep the cube shape but
                        // draw it blended, never as an opaque-solid cube.
                        sprites.extend_from_slice(&tris);
                    } else {
                        cubes.extend_from_slice(&tris);
                    }
                }
            }
            _ => {
                let (u0, v0, u1, v1) = atlas_uv(draw.item.icon_tile());
                let h = ITEM_SPRITE_HALF;
                // Local quad in the XY plane (right = local X, up = Y),
                // spun by `rot` around the item centre.
                let locals = [
                    [-h, -h, 0.0],
                    [h, -h, 0.0],
                    [h, h, 0.0],
                    [-h, h, 0.0],
                ];
                let uvs = [[u0, v1], [u1, v1], [u1, v0], [u0, v0]];
                let mut quad = [Vertex::default(); 4];
                for i in 0..4 {
                    quad[i] = Vertex {
                        pos: rot(locals[i]),
                        uv: uvs[i],
                        shade: 1.0,
                        light: draw.light,
                    };
                }
                sprites.extend_from_slice(&[quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
            }
        }
    }
    (cubes, sprites)
}

/// Default chunk draw radius (Chebyshev distance from the player's chunk);
/// see `set_draw_radius`.
const DEFAULT_DRAW_RADIUS: i32 = 5;

/// GPU uniform block size in floats/bytes: view_proj (16) + params (4) +
/// fog_color (4) + fog_range (4) + cam_pos (4) = 32 floats = 128 bytes.
/// The CPU packing in `draw` and the WGSL `Uniforms` struct must agree.
const UNIFORM_FLOATS: usize = 32;
const UNIFORM_BYTES: u64 = (UNIFORM_FLOATS * 4) as u64;

/// Mining-crack overlay strip: one 16x16 tile per destroy stage, side by
/// side (same layout as the vanilla destroy_stage textures it is built
/// from, see `texture::AuxTextures::crack`).
const CRACK_W: u32 = DESTROY_STAGES * DESTROY_TILE_PX;
const CRACK_H: u32 = DESTROY_TILE_PX;
const CRACK_TILE: u32 = DESTROY_TILE_PX;
const CRACK_STAGES: u8 = DESTROY_STAGES as u8;
/// Vertices in the expanded crack cube (6 faces x 2 triangles x 3).
const CRACK_VERTEX_COUNT: u32 = 36;

/// Ticks in one full day, matching `TICKS_PER_DAY` in `main.rs` (the sun
/// rises at tick 0, noon is 6000, the moon peaks at 18000).
const TICKS_PER_DAY: u32 = 24_000;
/// Distance of the sun/moon billboards from the camera, in world units.
const CELESTIAL_DISTANCE: f32 = 100.0;
/// Half edge of the sun billboard, world units.
const SUN_HALF_SIZE: f32 = 8.0;
/// Half edge of the moon billboard, world units.
const MOON_HALF_SIZE: f32 = 6.5;
/// Height of the cloud layer above the camera eye, world units.
const CLOUD_HEIGHT: f32 = 96.0;
/// World units covered by one texel of the cloud texture (vanilla cloud
/// cells are 12x12).
const CLOUD_TEXEL_WORLD: f32 = 12.0;
/// Half extent of the drawn cloud plane and its grid resolution.
const CLOUD_EXTENT: f32 = 160.0;
const CLOUD_GRID: u32 = 8;

const SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    params: vec4<f32>,
    fog_color: vec4<f32>,
    // x = fog near distance, y = fog far distance, z/w unused.
    fog_range: vec4<f32>,
    // xyz = camera eye position in world space, w unused.
    cam_pos: vec4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var atlas_tex: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) shade: f32,
    @location(3) light: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    @location(2) light: vec2<f32>,
    @location(3) world_pos: vec3<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_pos = uniforms.view_proj * vec4<f32>(input.pos, 1.0);
    out.uv = input.uv;
    out.shade = input.shade;
    out.light = input.light;
    out.world_pos = input.pos;
    return out;
}

@vertex
fn vs_hud(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_pos = vec4<f32>(input.pos, 1.0);
    out.uv = input.uv;
    out.shade = input.shade;
    out.light = input.light;
    // Dummy clip-space position: fs_hud ignores fog and vertex light.
    out.world_pos = input.pos;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    if (input.uv.x < 0.0) {
        // Sentinel flat-colour geometry (selection lines): unchanged,
        // no vertex light, no fog.
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // Daylight reconciliation (no double-darkening): params.x is the
    // FINAL day multiplier main already computed (daylight_at's
    // 0.18..1.0 sine x Video brightness 0.5..2.0 x pause dim, clamped
    // 0.0..2.0 by set_daylight). Before per-vertex light existed it was
    // applied loose as `* params.x` here; now it is used ONLY as the
    // day_factor inside lvl, and the loose multiply is gone, so the
    // night dimming is applied exactly once (through the curve below).
    // The block-light term is deliberately NOT day-scaled: artificial
    // light stays lit at night.
    let lvl = max(input.light.x * uniforms.params.x, input.light.y);
    // Brightness curve: monotonic, 0.04 + 0.96 * lvl^1.5.
    // lvl=0 -> 0.04 (near-black, silhouettes still readable, never pure
    // black), lvl=1 -> 1.0 exactly (parity with the pre-light noon
    // multiply), lvl>1 (brightness option past noon) brightens past 1.0
    // as before. The 1.5 exponent widens the separation between
    // successive sky-light steps so the cave/under-roof gradient reads.
    let brightness = 0.04 + 0.96 * pow(lvl, 1.5);
    // Shade/brightness scale RGB only: multiplying the texel alpha too
    // made water/glass fade with the light level (audit: alpha through
    // shade*brightness) — vanilla keeps the texture alpha intact.
    let tex = textureSample(atlas_tex, atlas_sampler, input.uv);
    var color = vec4<f32>(tex.rgb * input.shade * brightness, tex.a);
    // Linear distance fog, applied last.
    let dist = distance(input.world_pos, uniforms.cam_pos.xyz);
    let f = smoothstep(uniforms.fog_range.x, uniforms.fog_range.y, dist);
    color = vec4<f32>(mix(color.rgb, uniforms.fog_color.rgb, f), color.a);
    return color;
}

// Entity cutout variant of fs_main: identical lighting/fog, but texels
// with alpha < 0.5 are discarded instead of blended/shaded. Real player
// skins carry fully transparent overlay shells (hat/jacket/sleeves/
// pants over the base layer — e.g. the jar steve.png overlay footprints
// are alpha-0 black), which the opaque fs_main would draw as black
// shells hiding the base skin. Discarding reproduces vanilla cutout.
@fragment
fn fs_main_cutout(input: VertexOutput) -> @location(0) vec4<f32> {
    if (input.uv.x < 0.0) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0) * input.shade;
    }
    // Explicit level 0: entity textures are single-level Nearest.
    // NOTE (v0.35.2): the third-person player model no longer uses
    // this pipeline — it draws through fs_main (base opaque +
    // overlay transparent) after front-view invisibility was traced
    // to this entry on ANGLE/D3D11; mobs/preview/hand stay here.
    let tex = textureSampleLevel(atlas_tex, atlas_sampler, input.uv, 0.0);
    if (tex.a < 0.5) {
        discard;
    }
    let lvl = max(input.light.x * uniforms.params.x, max(input.light.y, 0.0));
    let brightness = 0.04 + 0.96 * pow(lvl, 1.5);
    var color = vec4<f32>(tex.rgb * input.shade * brightness, tex.a);
    if (input.light.y < 0.0) {
        let k = clamp(-input.light.y, 0.0, 1.0);
        let red = vec3<f32>(1.0, 0.0, 0.0) * input.shade * brightness;
        color = vec4<f32>(mix(color.rgb, red, k), color.a);
    }
    let dist = distance(input.world_pos, uniforms.cam_pos.xyz);
    let f = smoothstep(uniforms.fog_range.x, uniforms.fog_range.y, dist);
    color = vec4<f32>(mix(color.rgb, uniforms.fog_color.rgb, f), color.a);
    return color;
}

// Sky variant of fs_main for the sun/moon/cloud billboards: samples
// whatever texture the bound group carries and applies only the vertex
// shade (no light curve, no fog) so the sun stays bright at night, the
// moon reads at midnight and the cloud layer is not fogged out at height.
@fragment
fn fs_sky(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(atlas_tex, atlas_sampler, input.uv) * input.shade;
}

@fragment
fn fs_hud(input: VertexOutput) -> @location(0) vec4<f32> {
    // HUD ignores vertex light and fog (varyings only pass through):
    // legacy behaviour byte-for-byte — sentinel white x shade, atlas
    // x shade x params.x daylight.
    if (input.uv.x < 0.0) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0) * input.shade;
    }
    return textureSample(atlas_tex, atlas_sampler, input.uv) * input.shade * uniforms.params.x;
}
"#;

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 20,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x2,
            },
        ],
    }
}

struct ChunkMesh {
    opaque: Option<wgpu::Buffer>,
    opaque_count: u32,
    /// Allocated byte capacity of `opaque` (grow-only reuse across
    /// remeshes: a fitting buffer is rewritten in place).
    opaque_cap: u64,
    opaque_idx: Option<wgpu::Buffer>,
    opaque_idx_count: u32,
    opaque_idx_cap: u64,
    cutout: Option<wgpu::Buffer>,
    cutout_count: u32,
    cutout_cap: u64,
    cutout_idx: Option<wgpu::Buffer>,
    cutout_idx_count: u32,
    cutout_idx_cap: u64,
    transparent: Option<wgpu::Buffer>,
    transparent_count: u32,
    transparent_cap: u64,
    transparent_idx: Option<wgpu::Buffer>,
    transparent_idx_count: u32,
    transparent_idx_cap: u64,
    /// Tight geometry bounds (min/max vertex pos over all layers) for
    /// the frame frustum test — far tighter than the full-height chunk
    /// AABB. Full-height fallback for empty meshes (never drawn).
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
}

/// Upscale blit: fullscreen triangle sampling the offscreen target.
const BLIT_SHADER: &str = r#"
struct BlitOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_blit(@builtin(vertex_index) i: u32) -> BlitOut {
    var out: BlitOut;
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    out.pos = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, 1.0 - y);
    return out;
}

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;

@fragment
fn fs_blit(in: BlitOut) -> @location(0) vec4<f32> {
    return textureSample(src, src_sampler, in.uv);
}
"#;

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline_opaque: wgpu::RenderPipeline,
    /// Entity cutout pipeline (`fs_main_cutout`, blend None, depth-write
    /// Less): same layout as the world pipelines, alpha-discarding so
    /// transparent skin overlay texels never draw as black shells.
    pipeline_entity_cutout: wgpu::RenderPipeline,
    /// Chunk cutout layer pipelines (`fs_main_cutout`, blend None,
    /// depth-write Less): chests/torches/doors/fences/dust. The culled
    /// twin follows the same Fabulous flag as the opaque pair.
    pipeline_cutout: wgpu::RenderPipeline,
    pipeline_cutout_cull: wgpu::RenderPipeline,
    pipeline_transparent: wgpu::RenderPipeline,
    /// Backface-culled twins for chunk draws (mesher faces are CCW
    /// outward, `front_face: Ccw`): Fast/Beautiful. Fabulous swaps
    /// back to the unculled pipelines above.
    pipeline_opaque_cull: wgpu::RenderPipeline,
    pipeline_transparent_cull: wgpu::RenderPipeline,
    /// Fabulous! profile: chunk draws use the unculled pipelines.
    fabulous: bool,
    /// Clouds layer enabled (Fast profile turns it off).
    clouds_enabled: bool,
    /// Reused visible-chunk scratch for distance-sorted draws.
    draw_scratch: Vec<(i32, i32)>,
    /// Triangles submitted by the last `draw` (perf telemetry).
    drawn_tris: u32,
    drawn_opaque_tris: u32,
    drawn_cutout_tris: u32,
    drawn_transp_tris: u32,
    drawn_chunks: u32,
    pipeline_crack: wgpu::RenderPipeline,
    pipeline_lines: wgpu::RenderPipeline,
    pipeline_hud: wgpu::RenderPipeline,
    /// Sky billboards + cloud layer (`fs_sky`): alpha blended,
    /// depth-tested, never depth-writing.
    pipeline_sky: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    bind_group_layout: wgpu::BindGroupLayout,
    atlas_sampler: wgpu::Sampler,
    crack_bind_group: wgpu::BindGroup,
    /// NEAREST + REPEAT sampler for the sky billboards (cloud UVs tile
    /// across the plane).
    sky_sampler: wgpu::Sampler,
    sun_texture: wgpu::Texture,
    sun_bind_group: wgpu::BindGroup,
    moon_texture: wgpu::Texture,
    moon_bind_group: wgpu::BindGroup,
    clouds_texture: wgpu::Texture,
    clouds_bind_group: wgpu::BindGroup,
    /// Cloud texture size in pixels (cloud UVs are world position /
    /// `width * CLOUD_TEXEL_WORLD`).
    clouds_size: (u32, u32),
    /// World time in ticks driving the sun/moon orbit (`set_time_of_day`,
    /// default noon). `main` owns the clock; wiring is one call there.
    time_of_day: u32,
    /// Entity textures by (kind, sheep-wool-layer): uploaded at runtime from
    /// the pack map (or a procedural fallback). Keyed by layer as well as
    /// kind because the sheep samples two textures (base + wool, research
    /// §6) while the other species have one.
    entity_textures: HashMap<(EntityKind, bool), wgpu::Texture>,
    /// Per-(kind, layer) bind groups on the world layout (uniform + texture
    /// + sampler), so entities draw with the world opaque pipeline.
    entity_bind_groups: HashMap<(EntityKind, bool), wgpu::BindGroup>,
    /// Static entity draws for this frame (F6 preview and every mob): kind,
    /// base-layer vertices and the optional sheep wool-layer vertices.
    entity_preview: Vec<(EntityKind, Vec<Vertex>, Option<Vec<Vertex>>)>,
    /// Third-person player model vertices for this frame (base layer of
    /// `EntityKind::PlayerWide`); `None` in first person.
    player_model: Option<Vec<Vertex>>,
    /// Dropped item entity vertices for this frame: mini atlas cubes
    /// (opaque pass) and flat spinning sprites (transparent pass). Empty
    /// while none are in the world / on backdrop screens.
    item_cube_vertices: Vec<Vertex>,
    item_sprite_vertices: Vec<Vertex>,
    /// First-person hand for this frame: the arm quad (entity cutout
    /// pipeline with the player texture), the held block mini-cube (atlas
    /// opaque) and the held flat-item quad (atlas transparent). Empty in
    /// third person / menus / when nothing is built.
    hand_arm_vertices: Vec<Vertex>,
    hand_cube_vertices: Vec<Vertex>,
    hand_sprite_vertices: Vec<Vertex>,
    uniform_buffer: wgpu::Buffer,
    /// Second uniform buffer for the first-person hand pass only: same
    /// layout/fields, but its view-proj is built at the jar's fixed hand
    /// FOV of 70° (`GameRenderer.getFov(camera, pt, false)`), so the
    /// hand/arm/item keep their size at any world FOV setting.
    hand_uniform_buffer: wgpu::Buffer,
    hand_bind_group: wgpu::BindGroup,
    hand_entity_bind_groups: HashMap<(EntityKind, bool), wgpu::BindGroup>,
    hand_view_proj: Option<[[f32; 4]; 4]>,
    crack_buffer: wgpu::Buffer,
    depth_view: Option<wgpu::TextureView>,
    /// Surface format (the offscreen target uses the same one).
    surface_format: wgpu::TextureFormat,
    /// Offscreen color target when the internal render scale is below 1
    /// (software rasterizer): the world and hand passes draw here and a
    /// final blit upscales into the surface view.
    target: Option<wgpu::TextureView>,
    target_size: (u32, u32),
    render_scale: f32,
    blit_layout: wgpu::BindGroupLayout,
    blit_pipeline: wgpu::RenderPipeline,
    blit_sampler: wgpu::Sampler,
    blit_bind_group: Option<wgpu::BindGroup>,
    chunks: HashMap<(i32, i32), ChunkMesh>,
    daylight: f32,
    sky_color: [f32; 4],
    fog_color: [f32; 4],
    fog_near: f32,
    fog_far: f32,
    camera_pos: [f32; 3],
    draw_radius: i32,
    crack_state: Option<([i32; 3], u8)>,
    /// Grow-only transient vertex arena (see transient_slice_impl).
    transient_buf: Option<wgpu::Buffer>,
    transient_cursor: u64,
}

/// Creates the atlas GPU texture from `atlas` (data is top-row-first and
/// wgpu's v=0 is the first row, matching `atlas_uv` — no flip-Y) and
/// returns its view. Used at startup and by `reload_atlas`.
fn make_atlas_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    atlas: &AtlasImage,
) -> wgpu::TextureView {
    let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("atlas"),
        size: wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &atlas_texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &atlas.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(atlas.width * 4),
            rows_per_image: Some(atlas.height),
        },
        wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
    );
    atlas_texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Creates an RGBA8 texture from `image` and uploads it (same format as the
/// atlas, `Rgba8UnormSrgb`; sampling mode is the caller's sampler choice).
fn make_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &'static str,
    image: &TexImage,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &image.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.width * 4),
            rows_per_image: Some(image.height),
        },
        wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        },
    );
    texture
}

/// One bind group on the world layout: uniform buffer + texture view +
/// sampler (the atlas, the crack strip and each sky billboard share it).
fn make_bind_group(
    device: &wgpu::Device,
    label: &'static str,
    layout: &wgpu::BindGroupLayout,
    uniform_buffer: &wgpu::Buffer,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn make_vertex_buffer(
    device: &wgpu::Device,
    label: &str,
    vertices: &[Vertex],
) -> Option<wgpu::Buffer> {
    if vertices.is_empty() {
        return None;
    }
    Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(vertices),
        usage: wgpu::BufferUsages::VERTEX,
    }))
}

/// Per-frame transient vertex arena (v0.35.9 perf): one grow-only
/// buffer rewritten via `write_buffer` replaces the per-draw
/// `create_buffer_init` churn (dozens of staging uploads per frame
/// on ANGLE/D3D11). The cursor resets at the top of `draw`; slices
/// from earlier draws this frame stay valid because the old buffer
/// object lives on inside each `BufferSlice` even after a grow.
fn transient_slice_impl<'a>(
    buf: &'a mut Option<wgpu::Buffer>,
    cursor: &mut u64,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    vertices: &[Vertex],
) -> Option<wgpu::BufferSlice<'a>> {
    let bytes = (vertices.len() * std::mem::size_of::<Vertex>()) as u64;
    if bytes == 0 {
        return None;
    }
    let offset = *cursor;
    let end = offset + bytes;
    let fits = matches!(buf, Some(b) if b.size() >= end);
    if !fits {
        let cap = end.max(64 * 1024).next_power_of_two();
        *buf = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("transient-verts"),
            size: cap,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        *cursor = 0;
        return transient_slice_impl(buf, cursor, device, queue, vertices);
    }
    let buffer = buf.as_ref()?;
    queue.write_buffer(buffer, offset, bytemuck::cast_slice(vertices));
    *cursor = end;
    Some(buffer.slice(offset..end))
}

/// Clamps a daylight value for the shader uniform: `NaN` falls back to
/// 1.0, everything else is clamped to 0.0..=2.0. The 2.0 ceiling (not 1.0)
/// lets the Video brightness multiplier (0.5–2.0, applied by `main` as
/// `daylight * brightness`) actually brighten past noon's 1.0.
pub(crate) fn clamp_daylight(daylight: f32) -> f32 {
    if daylight.is_nan() {
        1.0
    } else {
        daylight.clamp(0.0, 2.0)
    }
}

/// Effective daylight after the brightness multiplier, as passed to
/// [`Renderer::set_daylight`] by `main`: `clamp(daylight * brightness)`.
pub(crate) fn effective_daylight(daylight: f32, brightness: f32) -> f32 {
    clamp_daylight(daylight * brightness)
}

/// Sun and moon unit directions for a world time: the sun rises on +X at
/// tick 0 (`daylight_at` phase 0 in `main.rs`), peaks at noon (6000) and
/// sets on -X at dusk (12000); the moon is the antipode, so it peaks at
/// midnight (18000). The orbit is tilted slightly toward +Z so the bodies
/// never pass exactly through the zenith.
pub fn celestial_dirs(time_of_day: u32) -> ([f32; 3], [f32; 3]) {
    let phase =
        (time_of_day % TICKS_PER_DAY) as f32 / TICKS_PER_DAY as f32 * std::f32::consts::TAU;
    let (sin, cos) = phase.sin_cos();
    const TILT: f32 = 0.25;
    let x = cos * (1.0 - TILT * TILT).sqrt();
    let z = cos * TILT;
    let len = (x * x + sin * sin + z * z).sqrt();
    let sun = [x / len, sin / len, z / len];
    (sun, [-sun[0], -sun[1], -sun[2]])
}

/// Camera right/up axes in world space, extracted from a row-major
/// view-projection matrix: rows 0 and 1 of `proj * view` are the camera X/Y
/// axes scaled by the projection's positive x/y terms. Degenerate rows fall
/// back to +X/+Y.
pub fn camera_basis(view_proj: &[[f32; 4]; 4]) -> ([f32; 3], [f32; 3]) {
    let axis = |row: &[f32; 4], fallback: [f32; 3]| -> [f32; 3] {
        let v = [row[0], row[1], row[2]];
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if len > 1e-6 {
            [v[0] / len, v[1] / len, v[2] / len]
        } else {
            fallback
        }
    };
    (
        axis(&view_proj[0], [1.0, 0.0, 0.0]),
        axis(&view_proj[1], [0.0, 1.0, 0.0]),
    )
}

/// Gribb–Hartmann frustum planes `[a, b, c, d]` (inside: `a·x+b·y+c·z+d ≥ 0`)
/// from a row-major view-projection matrix with wgpu clip depth 0..=w:
/// left = r3+r0, right = r3−r0, bottom = r3+r1, top = r3−r1, near = r2,
/// far = r3−r2.
pub fn frustum_planes(vp: &[[f32; 4]; 4]) -> [[f32; 4]; 6] {
    let comb = |i: usize, j: usize, si: f32, sj: f32| -> [f32; 4] {
        [
            si * vp[i][0] + sj * vp[j][0],
            si * vp[i][1] + sj * vp[j][1],
            si * vp[i][2] + sj * vp[j][2],
            si * vp[i][3] + sj * vp[j][3],
        ]
    };
    [
        comb(3, 0, 1.0, 1.0),
        comb(3, 0, 1.0, -1.0),
        comb(3, 1, 1.0, 1.0),
        comb(3, 1, 1.0, -1.0),
        vp[2],
        comb(3, 2, 1.0, -1.0),
    ]
}

/// Whether chunk (cx, cz)'s AABB (16 wide, full world height, 16 deep)
/// intersects the frustum (p-vertex test per plane).
pub fn chunk_in_frustum(planes: &[[f32; 4]; 6], cx: i32, cz: i32) -> bool {
    let min = [cx as f32 * 16.0, 0.0, cz as f32 * 16.0];
    let max = [min[0] + 16.0, voxel_skeleton::world::CHUNK_Y as f32, min[2] + 16.0];
    aabb_in_frustum(planes, min, max)
}

/// P-vertex AABB/frustum test for arbitrary bounds (chunk meshes pass
/// their tight geometry bounds instead of the full-height box).
pub fn aabb_in_frustum(planes: &[[f32; 4]; 6], min: [f32; 3], max: [f32; 3]) -> bool {
    for p in planes {
        let px = if p[0] >= 0.0 { max[0] } else { min[0] };
        let py = if p[1] >= 0.0 { max[1] } else { min[1] };
        let pz = if p[2] >= 0.0 { max[2] } else { min[2] };
        if p[0] * px + p[1] * py + p[2] * pz + p[3] < 0.0 {
            return false;
        }
    }
    true
}

/// One camera-facing billboard quad (two triangles, six vertices) centred
/// at `center`, spanning `2 * half` along `right`/`up`. `uv` spans the whole
/// texture with v = 0 at the top. `shade` scales colour and alpha.
pub fn billboard_quad(
    center: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    half: f32,
    shade: f32,
) -> [Vertex; 6] {
    let corner = |sx: f32, sy: f32, uv: [f32; 2]| Vertex {
        pos: [
            center[0] + (right[0] * sx + up[0] * sy) * half,
            center[1] + (right[1] * sx + up[1] * sy) * half,
            center[2] + (right[2] * sx + up[2] * sy) * half,
        ],
        uv,
        shade,
        light: [1.0, 1.0],
    };
    let tl = corner(-1.0, 1.0, [0.0, 0.0]);
    let tr = corner(1.0, 1.0, [1.0, 0.0]);
    let br = corner(1.0, -1.0, [1.0, 1.0]);
    let bl = corner(-1.0, -1.0, [0.0, 1.0]);
    [tl, bl, br, tl, br, tr]
}

/// Flat cloud layer above the camera: a fixed `CLOUD_GRID` x `CLOUD_GRID`
/// grid spanning `2 * CLOUD_EXTENT` world units at `camera[1] +
/// CLOUD_HEIGHT`, UVs in cloud-texture space (the sampler repeats), and a
/// per-vertex shade that fades to 0 at the plane's edge (no hard border)
/// and scales by `day_shade` (clouds dim at night). Fixed size every
/// frame: `CLOUD_GRID^2 * 6` vertices.
pub fn cloud_plane_vertices(
    camera: [f32; 3],
    texture_world: f32,
    day_shade: f32,
) -> Vec<Vertex> {
    let mut vertices = Vec::with_capacity((CLOUD_GRID * CLOUD_GRID * 6) as usize);
    let step = 2.0 * CLOUD_EXTENT / CLOUD_GRID as f32;
    let y = camera[1] + CLOUD_HEIGHT;
    let origin_x = camera[0] - CLOUD_EXTENT;
    let origin_z = camera[2] - CLOUD_EXTENT;
    let vertex = |ix: u32, iz: u32| -> Vertex {
        let x = origin_x + ix as f32 * step;
        let z = origin_z + iz as f32 * step;
        let dx = (x - camera[0]) / CLOUD_EXTENT;
        let dz = (z - camera[2]) / CLOUD_EXTENT;
        let fade = (1.0 - (dx * dx + dz * dz).sqrt()).clamp(0.0, 1.0);
        Vertex {
            pos: [x, y, z],
            uv: [x / texture_world, z / texture_world],
            shade: fade * day_shade,
            light: [1.0, 1.0],
        }
    };
    for iz in 0..CLOUD_GRID {
        for ix in 0..CLOUD_GRID {
            let a = vertex(ix, iz);
            let b = vertex(ix + 1, iz);
            let c = vertex(ix + 1, iz + 1);
            let d = vertex(ix, iz + 1);
            vertices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    vertices
}

/// Billboard quad for a celestial body (`dir` unit direction from the
/// camera), or `None` when it is well below the horizon (nothing to see).
pub fn celestial_quad(
    dir: [f32; 3],
    half: f32,
    camera: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
) -> Option<[Vertex; 6]> {
    if dir[1] < -0.2 {
        return None;
    }
    let centre = [
        camera[0] + dir[0] * CELESTIAL_DISTANCE,
        camera[1] + dir[1] * CELESTIAL_DISTANCE,
        camera[2] + dir[2] * CELESTIAL_DISTANCE,
    ];
    Some(billboard_quad(centre, right, up, half, 1.0))
}

/// UVs `(u0, v0, u1, v1)` for one crack stage, inset by half a texel to
/// avoid bleeding (same convention as `atlas_uv`).
fn crack_stage_uv(stage: u8) -> (f32, f32, f32, f32) {
    let s = stage.min(CRACK_STAGES - 1) as f32;
    let tile_px = CRACK_TILE as f32;
    let u0 = (s * tile_px + 0.5) / CRACK_W as f32;
    let u1 = ((s + 1.0) * tile_px - 0.5) / CRACK_W as f32;
    let v0 = 0.5 / CRACK_H as f32;
    let v1 = (CRACK_H as f32 - 0.5) / CRACK_H as f32;
    (u0, v0, u1, v1)
}

/// The 36 triangles-soup vertices of the crack overlay cube: the block cube
/// expanded by 0.002 on every axis, 6 faces, shade 1. Corner order matches
/// the mesher's outward faces (cull is off for the crack pipeline anyway).
fn build_crack_vertices(block: [i32; 3], stage: u8) -> Vec<Vertex> {
    const FACES: [[[f32; 3]; 4]; 6] = [
        [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]], // top
        [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]], // bottom
        [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]], // north
        [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]], // south
        [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]], // east
        [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]], // west
    ];
    let expand = 0.002f32;
    let lo = [
        block[0] as f32 - expand,
        block[1] as f32 - expand,
        block[2] as f32 - expand,
    ];
    let hi = [
        block[0] as f32 + 1.0 + expand,
        block[1] as f32 + 1.0 + expand,
        block[2] as f32 + 1.0 + expand,
    ];
    let (u0, v0, u1, v1) = crack_stage_uv(stage);
    let uv_corners = [[u0, v0], [u0, v1], [u1, v1], [u1, v0]];
    let mut vertices = Vec::with_capacity(CRACK_VERTEX_COUNT as usize);
    for face in &FACES {
        let mut quad = [Vertex::default(); 4];
        for i in 0..4 {
            quad[i] = Vertex {
                pos: [
                    if face[i][0] == 0.0 { lo[0] } else { hi[0] },
                    if face[i][1] == 0.0 { lo[1] } else { hi[1] },
                    if face[i][2] == 0.0 { lo[2] } else { hi[2] },
                ],
                uv: uv_corners[i],
                shade: 1.0,
                // Crack overlay ignores sampled world light (full light).
                light: [1.0, 1.0],
            };
        }
        vertices.extend_from_slice(&[quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
    }
    vertices
}

impl Renderer {
    pub fn new(
        surface: &wgpu::Surface,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        atlas: &AtlasImage,
    ) -> Self {
        let _ = surface; // Pipelines/bind groups need only device, queue, format.

        let atlas_view = make_atlas_view(device, queue, atlas);

        // Crack overlay texture: 160x16 strip (10 stages of 16x16) composed
        // by `texture::compose_atlas` from the pack's destroy_stage art (or
        // the procedural fallback).
        debug_assert_eq!(
            (atlas.aux.crack.width, atlas.aux.crack.height),
            (CRACK_W, CRACK_H)
        );
        let crack_rgba = &atlas.aux.crack.rgba;
        let crack_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crack"),
            size: wgpu::Extent3d {
                width: CRACK_W,
                height: CRACK_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &crack_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            crack_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(CRACK_W * 4),
                rows_per_image: Some(CRACK_H),
            },
            wgpu::Extent3d {
                width: CRACK_W,
                height: CRACK_H,
                depth_or_array_layers: 1,
            },
        );
        let crack_view = crack_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("view-proj-uniform"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let hand_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hand-view-proj-uniform"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world-bind-group-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    // Fragment included: `params.x` (daylight) is read there.
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(UNIFORM_BYTES),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("world-bind-group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // Hand-pass bind group: atlas texture, hand uniform buffer.
        let hand_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hand-bind-group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: hand_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // Second bind group on the same layout: crack texture instead of the
        // atlas, same uniform buffer and sampler.
        let crack_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crack-bind-group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&crack_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // Sky billboards and cloud layer: sun/moon/cloud art from the atlas
        // bundle (pack when the pack ships it, procedural otherwise). The
        // REPEAT sampler lets the cloud texture tile across the plane;
        // sun/moon UVs stay inside one tile so repeat is harmless there.
        let sky_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky-sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });
        let sun_texture = make_rgba_texture(device, queue, "sun", &atlas.aux.sun);
        let sun_view = sun_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sun_bind_group = make_bind_group(
            device,
            "sun-bind-group",
            &bind_group_layout,
            &uniform_buffer,
            &sun_view,
            &sky_sampler,
        );
        let moon_texture = make_rgba_texture(device, queue, "moon", &atlas.aux.moon);
        let moon_view = moon_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let moon_bind_group = make_bind_group(
            device,
            "moon-bind-group",
            &bind_group_layout,
            &uniform_buffer,
            &moon_view,
            &sky_sampler,
        );
        let clouds_texture = make_rgba_texture(device, queue, "clouds", &atlas.aux.clouds);
        let clouds_size = (atlas.aux.clouds.width, atlas.aux.clouds.height);
        let clouds_view = clouds_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let clouds_bind_group = make_bind_group(
            device,
            "clouds-bind-group",
            &bind_group_layout,
            &uniform_buffer,
            &clouds_view,
            &sky_sampler,
        );

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("world-pipeline-layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("voxel-shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(SHADER)),
        });

        let vertex_buffers = [vertex_layout()];
        let blend_alpha = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        });

        let make_pipeline = |label: &'static str,
                             entry_point: &'static str,
                             fragment_entry_point: &'static str,
                             topology: wgpu::PrimitiveTopology,
                             blend: Option<wgpu::BlendState>,
                             depth_stencil: Option<wgpu::DepthStencilState>,
                             cull_mode: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &vertex_buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    // Chunk pipelines pass Some(Back): mesher faces are
                    // CCW outward (`FACES`), so backfaces are always hidden
                    // interior faces. Entity/item-sprite pipelines keep
                    // None (entity box top/bottom winding is not uniform).
                    cull_mode,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment_entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };

        let depth_state = |depth_write_enabled: bool, depth_compare: wgpu::CompareFunction| {
            Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled,
                depth_compare,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };

        let pipeline_opaque = make_pipeline(
            "pipeline-opaque",
            "vs_main",
            "fs_main",
            wgpu::PrimitiveTopology::TriangleList,
            None,
            depth_state(true, wgpu::CompareFunction::Less),
            None,
        );
        let pipeline_opaque_cull = make_pipeline(
            "pipeline-opaque-cull",
            "vs_main",
            "fs_main",
            wgpu::PrimitiveTopology::TriangleList,
            None,
            depth_state(true, wgpu::CompareFunction::Less),
            Some(wgpu::Face::Back),
        );
        // Entity cutout: fs_main_cutout (alpha < 0.5 discarded), opaque
        // blend/depth-write like pipeline_opaque — chunks keep the plain
        // opaque pipeline; only entity preview + player model use this.
        let pipeline_entity_cutout = make_pipeline(
            "pipeline-entity-cutout",
            "vs_main",
            "fs_main_cutout",
            wgpu::PrimitiveTopology::TriangleList,
            None,
            depth_state(true, wgpu::CompareFunction::Less),
            None,
        );
        // Chunk cutout layer: same fs_main_cutout entry, depth-writing
        // like the opaque pair (this is what makes chests/torches/doors
        // occlude their own far faces instead of reading see-through).
        // Culled twin mirrors the opaque pair's Fabulous! behaviour.
        let pipeline_cutout = make_pipeline(
            "pipeline-cutout",
            "vs_main",
            "fs_main_cutout",
            wgpu::PrimitiveTopology::TriangleList,
            None,
            depth_state(true, wgpu::CompareFunction::Less),
            None,
        );
        let pipeline_cutout_cull = make_pipeline(
            "pipeline-cutout-cull",
            "vs_main",
            "fs_main_cutout",
            wgpu::PrimitiveTopology::TriangleList,
            None,
            depth_state(true, wgpu::CompareFunction::Less),
            Some(wgpu::Face::Back),
        );
        let pipeline_transparent = make_pipeline(
            "pipeline-transparent",
            "vs_main",
            "fs_main",
            wgpu::PrimitiveTopology::TriangleList,
            blend_alpha,
            depth_state(false, wgpu::CompareFunction::Less),
            None,
        );
        let pipeline_transparent_cull = make_pipeline(
            "pipeline-transparent-cull",
            "vs_main",
            "fs_main",
            wgpu::PrimitiveTopology::TriangleList,
            blend_alpha,
            depth_state(false, wgpu::CompareFunction::Less),
            Some(wgpu::Face::Back),
        );
        // Crack overlay: same transparent blend, no depth write, LessEqual
        // (it sits 0.002 proud of the block faces), cull none (make_pipeline).
        let pipeline_crack = make_pipeline(
            "pipeline-crack",
            "vs_main",
            "fs_main",
            wgpu::PrimitiveTopology::TriangleList,
            blend_alpha,
            depth_state(false, wgpu::CompareFunction::LessEqual),
            None,
        );
        let pipeline_lines = make_pipeline(
            "pipeline-lines",
            "vs_main",
            "fs_main",
            wgpu::PrimitiveTopology::LineList,
            None,
            depth_state(false, wgpu::CompareFunction::Less),
            None,
        );
        // HUD: no depth attachment at all (depth_stencil None); fs_hud
        // ignores vertex light/fog so the HUD renders exactly as before.
        let pipeline_hud = make_pipeline(
            "pipeline-hud",
            "vs_hud",
            "fs_hud",
            wgpu::PrimitiveTopology::TriangleList,
            None,
            None,
            None,
        );

        // Sky billboards / cloud layer: fs_sky (texture x shade only),
        // alpha blended, depth-tested against terrain, never depth-writing.
        let pipeline_sky = make_pipeline(
            "pipeline-sky",
            "vs_main",
            "fs_sky",
            wgpu::PrimitiveTopology::TriangleList,
            blend_alpha,
            depth_state(false, wgpu::CompareFunction::Less),
            None,
        );

        // Persistent crack vertex buffer (>= 36 vertices); rewritten by
        // `set_crack` only when its value changes.
        let crack_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crack-vertices"),
            size: CRACK_VERTEX_COUNT as u64 * std::mem::size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Blit pipeline: upscales the offscreen target into the surface
        // when the internal render scale is below 1.
        let blit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blit-shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(BLIT_SHADER)),
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit-pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("blit-pipeline-layout"),
                bind_group_layouts: &[&blit_layout],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_blit"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_blit"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("blit-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipeline_opaque,
            pipeline_entity_cutout,
            pipeline_cutout,
            pipeline_cutout_cull,
            pipeline_transparent,
            pipeline_opaque_cull,
            pipeline_transparent_cull,
            fabulous: false,
            clouds_enabled: true,
            draw_scratch: Vec::new(),
            drawn_tris: 0,
            drawn_opaque_tris: 0,
            drawn_cutout_tris: 0,
            drawn_transp_tris: 0,
            drawn_chunks: 0,
            pipeline_crack,
            pipeline_lines,
            pipeline_hud,
            pipeline_sky,
            bind_group,
            bind_group_layout: bind_group_layout.clone(),
            atlas_sampler: sampler.clone(),
            crack_bind_group,
            sky_sampler,
            sun_texture,
            sun_bind_group,
            moon_texture,
            moon_bind_group,
            clouds_texture,
            clouds_bind_group,
            clouds_size,
            time_of_day: 6000,
            entity_textures: HashMap::new(),
            entity_bind_groups: HashMap::new(),
            entity_preview: Vec::new(),
            player_model: None,
            item_cube_vertices: Vec::new(),
            item_sprite_vertices: Vec::new(),
            hand_arm_vertices: Vec::new(),
            hand_cube_vertices: Vec::new(),
            hand_sprite_vertices: Vec::new(),
            uniform_buffer,
            hand_uniform_buffer,
            hand_bind_group,
            hand_entity_bind_groups: HashMap::new(),
            hand_view_proj: None,
            crack_buffer,
            depth_view: None,
            surface_format: format,
            target: None,
            target_size: (0, 0),
            render_scale: 1.0,
            blit_layout,
            blit_pipeline,
            blit_sampler,
            blit_bind_group: None,
            chunks: HashMap::new(),
            daylight: 1.0,
            sky_color: [0.45, 0.65, 0.95, 1.0],
            fog_color: [0.45, 0.65, 0.95, 1.0],
            fog_near: DEFAULT_DRAW_RADIUS as f32 * 16.0 * 0.55,
            fog_far: DEFAULT_DRAW_RADIUS as f32 * 16.0 * 0.95,
            camera_pos: [0.0, 0.0, 0.0],
            draw_radius: DEFAULT_DRAW_RADIUS,
            crack_state: None,
            transient_buf: None,
            transient_cursor: 0,
        }
    }

    /// Ignores 0×0; otherwise recreates the depth texture/view.
    /// Internal render scale (1.0 = native). Applied on the next
    /// [`Self::resize`]: below 1 the world renders into a smaller offscreen
    /// target and a blit upscales it, which cuts fragment work on the CPU
    /// rasterizer.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.render_scale = scale.clamp(0.25, 1.0);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let scale = self.render_scale.clamp(0.25, 1.0);
        let (width, height) = (
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
        );
        self.target_size = (width, height);
        if scale < 1.0 {
            let target = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("render-target"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.surface_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            self.blit_bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("blit-bind-group"),
                layout: &self.blit_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.blit_sampler),
                    },
                ],
            }));
            self.target = Some(view);
        } else {
            self.target = None;
            self.blit_bind_group = None;
        }
        let depth_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth24Plus,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.depth_view = Some(depth_texture.create_view(&wgpu::TextureViewDescriptor::default()));
    }

    /// Recreates the atlas texture from `atlas` and every bind group that
    /// references it (the world bind group, the crack strip and the sky
    /// billboards), reusing the existing bind group layout, samplers and
    /// uniform buffer.
    pub fn reload_atlas(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &AtlasImage,
    ) {
        let atlas_view = make_atlas_view(device, queue, atlas);
        self.bind_group = make_bind_group(
            device,
            "world-bind-group",
            &self.bind_group_layout,
            &self.uniform_buffer,
            &atlas_view,
            &self.atlas_sampler,
        );

        // Companion art follows the atlas: the crack strip and the sky
        // billboards are rebuilt from the same pack map (their sizes can
        // change with the pack).
        debug_assert_eq!(
            (atlas.aux.crack.width, atlas.aux.crack.height),
            (CRACK_W, CRACK_H)
        );
        let crack_texture = make_rgba_texture(device, queue, "crack", &atlas.aux.crack);
        let crack_view = crack_texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.crack_bind_group = make_bind_group(
            device,
            "crack-bind-group",
            &self.bind_group_layout,
            &self.uniform_buffer,
            &crack_view,
            &self.atlas_sampler,
        );

        self.sun_texture = make_rgba_texture(device, queue, "sun", &atlas.aux.sun);
        let sun_view = self
            .sun_texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.sun_bind_group = make_bind_group(
            device,
            "sun-bind-group",
            &self.bind_group_layout,
            &self.uniform_buffer,
            &sun_view,
            &self.sky_sampler,
        );

        self.moon_texture = make_rgba_texture(device, queue, "moon", &atlas.aux.moon);
        let moon_view = self
            .moon_texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.moon_bind_group = make_bind_group(
            device,
            "moon-bind-group",
            &self.bind_group_layout,
            &self.uniform_buffer,
            &moon_view,
            &self.sky_sampler,
        );

        self.clouds_texture = make_rgba_texture(device, queue, "clouds", &atlas.aux.clouds);
        self.clouds_size = (atlas.aux.clouds.width, atlas.aux.clouds.height);
        let clouds_view = self
            .clouds_texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.clouds_bind_group = make_bind_group(
            device,
            "clouds-bind-group",
            &self.bind_group_layout,
            &self.uniform_buffer,
            &clouds_view,
            &self.sky_sampler,
        );
    }

    /// Uploads (or replaces) the base-layer texture for `kind` from a pack
    /// image, returning its pixel size. NEAREST via the shared atlas
    /// sampler; no resize — entity UVs are normalized by the jar
    /// `texture_size` and a uniformly scaled real image keeps those
    /// normalized coordinates correct (see
    /// `entity::build_entity_mesh_with_size`). Equivalent to
    /// `set_entity_texture_layer(kind, false, image)`.
    pub fn set_entity_texture(
        &mut self,
        kind: EntityKind,
        image: &image::DynamicImage,
    ) -> (u32, u32) {
        self.set_entity_texture_layer(kind, false, image)
    }

    /// Uploads (or replaces) one entity texture layer: `wool_layer = true`
    /// is the sheep wool texture (its own cache entry and bind group on the
    /// world layout: same uniform buffer and NEAREST sampler, only the
    /// texture view differs). Returns the image's pixel size so the caller
    /// can feed it to the entity mesh builder.
    pub fn set_entity_texture_layer(
        &mut self,
        kind: EntityKind,
        wool_layer: bool,
        image: &image::DynamicImage,
    ) -> (u32, u32) {
        let rgba = image.to_rgba8();
        let (width, height) = (rgba.width(), rgba.height());
        if width == 0 || height == 0 {
            return (0, 0);
        }
        let label: &'static str = match (kind, wool_layer) {
            (EntityKind::Pig, _) => "entity-pig",
            (EntityKind::Cow, _) => "entity-cow",
            (EntityKind::Sheep, true) => "entity-sheep-wool",
            (EntityKind::Sheep, false) => "entity-sheep",
            (EntityKind::Chicken, _) => "entity-chicken",
            (EntityKind::PlayerWide, _) => "entity-player",
            (EntityKind::Zombie, _) => "entity-zombie",
            (EntityKind::Skeleton, _) => "entity-skeleton",
            (EntityKind::Creeper, _) => "entity-creeper",
            (EntityKind::Spider, _) => "entity-spider",
            (EntityKind::Husk, _) => "entity-husk",
            (EntityKind::Wolf, _) => "entity-wolf",
            (EntityKind::Villager, _) => "entity-villager",
            (EntityKind::IronGolem, _) => "entity-iron-golem",
            (EntityKind::Fox, _) => "entity-fox",
            (EntityKind::Rabbit, _) => "entity-rabbit",
            (EntityKind::Bat, _) => "entity-bat",
            (EntityKind::Bee, _) => "entity-bee",
            (EntityKind::Squid, _) => "entity-squid",
            (EntityKind::PolarBear, _) => "entity-polar-bear",
            (EntityKind::Goat, _) => "entity-goat",
            (EntityKind::Parrot, _) => "entity-parrot",
            (EntityKind::Turtle, _) => "entity-turtle",
            (EntityKind::Dolphin, _) => "entity-dolphin",
            (EntityKind::Drowned, _) => "entity-drowned",
            (EntityKind::Stray, _) => "entity-stray",
            (EntityKind::Bogged, _) => "entity-bogged",
            (EntityKind::WitherSkeleton, _) => "entity-wither-skeleton",
            (EntityKind::CaveSpider, _) => "entity-cave-spider",
            (EntityKind::Enderman, _) => "entity-enderman",
            (EntityKind::Witch, _) => "entity-witch",
            (EntityKind::Pillager, _) => "entity-pillager",
            (EntityKind::Vindicator, _) => "entity-vindicator",
            (EntityKind::Evoker, _) => "entity-evoker",
            (EntityKind::Slime, _) => "entity-slime",
            (EntityKind::MagmaCube, _) => "entity-magma-cube",
            (EntityKind::Phantom, _) => "entity-phantom",
            (EntityKind::Warden, _) => "entity-warden",
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.atlas_sampler),
                },
            ],
        });
        self.entity_textures.insert((kind, wool_layer), texture);
        self.entity_bind_groups.insert((kind, wool_layer), bind_group);
        // Hand-pass twin on the hand uniform buffer (fixed 70° VP).
        let hand_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.hand_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.atlas_sampler),
                },
            ],
        });
        self.hand_entity_bind_groups
            .insert((kind, wool_layer), hand_bind_group);
        (width, height)
    }

    /// Sets the static entity draws for this frame, drawn after the
    /// chunks: one `(kind, base-layer vertices, wool-layer vertices)` per
    /// entity, where the wool layer is only present for the sheep. Layers
    /// without an uploaded texture are skipped at draw time.
    pub fn set_entity_preview(&mut self, preview: Vec<(EntityKind, Vec<Vertex>, Option<Vec<Vertex>>)>) {
        self.entity_preview = preview;
    }

    /// Clears the static entity draws (world switch / F6 off).
    pub fn clear_entity_preview(&mut self) {
        self.entity_preview.clear();
    }

    /// Sets (or clears, with `None`) the third-person player model drawn
    /// with the `PlayerWide` entity texture after the F6 preview. Layers
    /// without an uploaded texture are skipped at draw time.
    pub fn set_player_model(&mut self, vertices: Option<Vec<Vertex>>) {
        self.player_model = vertices;
    }

    /// Sets this frame's dropped-item vertices: `(cubes, sprites)` from
    /// [`build_item_entity_vertices`]. Cubes draw with the opaque world
    /// pipeline on the atlas bind group; sprites draw double-sided with
    /// the transparent pipeline on the same atlas bind group.
    pub fn set_item_entities(&mut self, cubes: Vec<Vertex>, sprites: Vec<Vertex>) {
        self.item_cube_vertices = cubes;
        self.item_sprite_vertices = sprites;
    }

    /// Sets this frame's first-person hand: `(arm, cube, sprite)` from the
    /// main-side hand builder. The arm draws with the entity cutout
    /// pipeline on the player texture, the held block cube with the opaque
    /// world pipeline and the flat item with the transparent one (both on
    /// the atlas bind group). Empty vectors draw nothing.
    pub fn set_hand_vertices(&mut self, arm: Vec<Vertex>, cube: Vec<Vertex>, sprite: Vec<Vertex>) {
        self.hand_arm_vertices = arm;
        self.hand_cube_vertices = cube;
        self.hand_sprite_vertices = sprite;
    }

    /// Sets this frame's hand-pass view-proj (built by main at the jar's
    /// fixed hand FOV of 70°). The hand uniform buffer mirrors the world
    /// uniforms with this matrix swapped in.
    pub fn set_hand_view_proj(&mut self, vp: [[f32; 4]; 4]) {
        self.hand_view_proj = Some(vp);
    }

    /// Registers (or replaces) a chunk mesh. An empty mesh is registered
    /// with count 0 and no GPU buffer — never a zero-sized buffer.
    pub fn set_chunk_mesh(&mut self, cx: i32, cz: i32, mesh: &MeshData) {
        // Grow-only buffer reuse across remeshes: a salvaged buffer
        // that fits is rewritten in place (no driver alloc per light
        // drain remesh); empty layers keep their buffer for the next
        // remesh and just draw 0 vertices.
        fn upload(
            device: &wgpu::Device,
            queue: &wgpu::Queue,
            old: &mut Option<wgpu::Buffer>,
            cap: &mut u64,
            label: &'static str,
            data: &[u8],
            usage: wgpu::BufferUsages,
            elem_size: u64,
        ) -> u32 {
            if data.is_empty() {
                return 0;
            }
            let bytes = data.len() as u64;
            let fits = matches!(old, Some(b) if *cap >= bytes && b.size() >= bytes);
            if !fits {
                let size = bytes.max(4096).next_power_of_two();
                *old = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                }));
                *cap = size;
            }
            queue.write_buffer(old.as_ref().expect("buffer just ensured"), 0, data);
            (bytes / elem_size) as u32
        }
        let (
            mut opaque,
            mut opaque_cap,
            mut cutout,
            mut cutout_cap,
            mut transparent,
            mut transparent_cap,
            mut opaque_idx,
            mut opaque_idx_cap,
            mut cutout_idx,
            mut cutout_idx_cap,
            mut transparent_idx,
            mut transparent_idx_cap,
        ) = match self.chunks.remove(&(cx, cz)) {
            Some(o) => (
                o.opaque,
                o.opaque_cap,
                o.cutout,
                o.cutout_cap,
                o.transparent,
                o.transparent_cap,
                o.opaque_idx,
                o.opaque_idx_cap,
                o.cutout_idx,
                o.cutout_idx_cap,
                o.transparent_idx,
                o.transparent_idx_cap,
            ),
            None => (None, 0, None, 0, None, 0, None, 0, None, 0, None, 0),
        };
        let vsize = std::mem::size_of::<Vertex>() as u64;
        let opaque_count = upload(&self.device, &self.queue, &mut opaque, &mut opaque_cap, "chunk-opaque", bytemuck::cast_slice(&mesh.opaque), wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, vsize);
        let opaque_idx_count = upload(&self.device, &self.queue, &mut opaque_idx, &mut opaque_idx_cap, "chunk-opaque-idx", bytemuck::cast_slice(&mesh.opaque_idx), wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, 4);
        let cutout_count = upload(&self.device, &self.queue, &mut cutout, &mut cutout_cap, "chunk-cutout", bytemuck::cast_slice(&mesh.cutout), wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, vsize);
        let cutout_idx_count = upload(&self.device, &self.queue, &mut cutout_idx, &mut cutout_idx_cap, "chunk-cutout-idx", bytemuck::cast_slice(&mesh.cutout_idx), wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, 4);
        let transparent_count = upload(&self.device, &self.queue, &mut transparent, &mut transparent_cap, "chunk-transparent", bytemuck::cast_slice(&mesh.transparent), wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, vsize);
        let transparent_idx_count = upload(&self.device, &self.queue, &mut transparent_idx, &mut transparent_idx_cap, "chunk-transparent-idx", bytemuck::cast_slice(&mesh.transparent_idx), wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, 4);
        let mut bounds_min = [cx as f32 * 16.0, 0.0, cz as f32 * 16.0];
        let mut bounds_max = [
            bounds_min[0] + 16.0,
            voxel_skeleton::world::CHUNK_Y as f32,
            bounds_min[2] + 16.0,
        ];
        let mut have = false;
        for v in mesh
            .opaque
            .iter()
            .chain(mesh.cutout.iter())
            .chain(mesh.transparent.iter())
        {
            if have {
                for a in 0..3 {
                    bounds_min[a] = bounds_min[a].min(v.pos[a]);
                    bounds_max[a] = bounds_max[a].max(v.pos[a]);
                }
            } else {
                bounds_min = v.pos;
                bounds_max = v.pos;
                have = true;
            }
        }
        self.chunks.insert(
            (cx, cz),
            ChunkMesh {
                opaque_count,
                opaque,
                opaque_cap,
                cutout_count,
                cutout,
                cutout_cap,
                transparent_count,
                transparent,
                transparent_cap,
                opaque_idx,
                opaque_idx_count,
                opaque_idx_cap,
                cutout_idx,
                cutout_idx_count,
                cutout_idx_cap,
                transparent_idx,
                transparent_idx_count,
                transparent_idx_cap,
                bounds_min,
                bounds_max,
            },
        );
    }

    pub fn remove_chunk(&mut self, cx: i32, cz: i32) {
        self.chunks.remove(&(cx, cz));
    }

    pub fn has_mesh(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
    }

    pub fn chunk_keys(&self) -> Vec<(i32, i32)> {
        self.chunks.keys().copied().collect()
    }

    /// Graphics-profile switches from the Video options: Fabulous!
    /// draws chunks unculled (proper translucency at a fill cost);
    /// Fast disables the cloud layer entirely.
    /// Chunk triangles submitted by the last `draw` call.
    pub fn drawn_tris(&self) -> u32 {
        self.drawn_tris
    }

    pub fn drawn_split(&self) -> (u32, u32, u32, u32) {
        (
            self.drawn_opaque_tris,
            self.drawn_cutout_tris,
            self.drawn_transp_tris,
            self.drawn_chunks,
        )
    }

    pub fn set_graphics_profile(&mut self, fabulous: bool, clouds_enabled: bool) {
        self.fabulous = fabulous;
        self.clouds_enabled = clouds_enabled;
    }

    /// Final day multiplier (uniform `params.x`): `fs_main` uses it ONLY
    /// as the day factor inside `lvl = max(sky * params.x, block)` (no
    /// second loose multiply — see the shader comment); `fs_hud` still
    /// applies it loose to HUD icons exactly as before. Clamped to
    /// 0.0-2.0 (see [`clamp_daylight`]), default 1.0. Sentinel (lines)
    /// geometry is unaffected by either path.
    pub fn set_daylight(&mut self, daylight: f32) {
        self.daylight = clamp_daylight(daylight);
    }

    /// Sky (clear) colour of the world pass; default `[0.45, 0.65, 0.95, 1.0]`.
    pub fn set_sky_color(&mut self, color: [f32; 4]) {
        self.sky_color = color;
    }

    /// World time in ticks for the sun/moon orbit (wraps at
    /// `TICKS_PER_DAY`); default noon (6000). `main` owns the clock, so
    /// until it calls this the sun simply sits at noon. Wiring is one line
    /// in `main.rs` next to `renderer.set_sky_color(sky);`:
    /// `renderer.set_time_of_day(self.time_of_day);`
    pub fn set_time_of_day(&mut self, time_of_day: u32) {
        self.time_of_day = time_of_day % TICKS_PER_DAY;
    }

    /// Camera eye position in world space, used by `fs_main`'s distance
    /// fog (`cam_pos` uniform). The caller owns deriving it from the same
    /// eye that built `view_proj` (player eye or title panorama eye);
    /// `draw` receives only the matrix, whose inverse is not available
    /// here cheaply. Default `[0, 0, 0]`.
    pub fn set_camera_pos(&mut self, pos: [f32; 3]) {
        self.camera_pos = pos;
    }

    /// Distance-fog colour and near/far range (world units) for
    /// `fs_main`; `main` sets it every frame (dry-air range scaled by
    /// render distance, dense short range underwater). `far` is forced
    /// past `near` so WGSL `smoothstep(edge0, edge1, x)` stays defined.
    pub fn set_fog(&mut self, color: [f32; 4], near: f32, far: f32) {
        self.fog_color = color;
        self.fog_near = near.max(0.0);
        self.fog_far = far.max(self.fog_near + 0.001);
    }

    /// Chunk draw radius (Chebyshev distance from the player's chunk);
    /// clamped to the option range 2-16 (menu::MIN/MAX_RENDER_DISTANCE),
    /// default 5. The options value must govern end-to-end: main passes
    /// the already-clamped `render_distance` here, so this guard only
    /// mirrors the same bounds (v0.10 T9).
    pub fn set_draw_radius(&mut self, radius: i32) {
        self.draw_radius = radius.clamp(2, 16);
    }

    /// Sets (or clears, with `None`) the crack overlay on one block: the
    /// stage is clamped to 0-9. The persistent crack vertex buffer is only
    /// regenerated when the value actually changes.
    pub fn set_crack(&mut self, crack: Option<([i32; 3], u8)>) {
        let normalized = crack.map(|(block, stage)| (block, stage.min(CRACK_STAGES - 1)));
        if normalized == self.crack_state {
            return;
        }
        self.crack_state = normalized;
        if let Some((block, stage)) = normalized {
            let vertices = build_crack_vertices(block, stage);
            self.queue
                .write_buffer(&self.crack_buffer, 0, bytemuck::cast_slice(&vertices));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        view_proj: [[f32; 4]; 4],
        player_chunk: (i32, i32),
        highlight: Option<RayHit>,
        hud: &HudData,
        show_hud: bool,
        show_crosshair: bool,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let Some(depth_view) = self.depth_view.as_ref() else {
            // `resize` has not been called with a non-zero size yet.
            return;
        };
        // Software render scale: the world and hand passes draw into the
        // offscreen target (same NDC convention), then a blit upscales it
        // into the surface view.
        let color_view = self.target.as_ref().unwrap_or(view);
        self.transient_cursor = 0;
        self.drawn_tris = 0;
        self.drawn_opaque_tris = 0;
        self.drawn_cutout_tris = 0;
        self.drawn_transp_tris = 0;
        self.drawn_chunks = 0;

        // `view_proj` is row-major ([row][col]); WGSL `mat4x4` uploads are
        // column-major, so transpose while flattening. Layout after the
        // matrix: params (16..20, x = daylight day factor, y/z/w unused),
        // fog_color (20..24), fog_range (24..28: near, far, unused,
        // unused), cam_pos (28..32: eye xyz, w unused). Mirrors the WGSL
        // `Uniforms` struct field-for-field.
        let mut flat = [0.0f32; UNIFORM_FLOATS];
        for row in 0..4 {
            for col in 0..4 {
                flat[col * 4 + row] = view_proj[row][col];
            }
        }
        flat[16] = self.daylight;
        flat[20..24].copy_from_slice(&self.fog_color);
        flat[24] = self.fog_near;
        flat[25] = self.fog_far;
        flat[28..31].copy_from_slice(&self.camera_pos);
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&flat));
        // Hand pass: same uniforms, hand VP (fixed 70°) when main set one.
        let mut hand_flat = flat;
        if let Some(hvp) = &self.hand_view_proj {
            for row in 0..4 {
                for col in 0..4 {
                    hand_flat[col * 4 + row] = hvp[row][col];
                }
            }
        }
        queue.write_buffer(
            &self.hand_uniform_buffer,
            0,
            bytemuck::cast_slice(&hand_flat),
        );

        // Sky geometry for this frame: sun/moon camera-facing billboards
        // (orbiting with the world time) and the flat cloud layer.
        let camera = self.camera_pos;
        let (cam_right, cam_up) = camera_basis(&view_proj);
        let (sun_dir, moon_dir) = celestial_dirs(self.time_of_day);
        let sun_vertices = celestial_quad(sun_dir, SUN_HALF_SIZE, camera, cam_right, cam_up);
        let moon_vertices = celestial_quad(moon_dir, MOON_HALF_SIZE, camera, cam_right, cam_up);
        let cloud_vertices = if self.clouds_enabled {
            cloud_plane_vertices(
                camera,
                self.clouds_size.0 as f32 * CLOUD_TEXEL_WORLD,
                0.35 + 0.65 * self.daylight.clamp(0.0, 1.0),
            )
        } else {
            Vec::new()
        };

        // Records into the caller's encoder (single submit per
        // frame together with the egui pass — v0.35.9 perf).

        // Pass 1: world + selection box, with the sky clear.
        let sky_color = self.sky_color;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: sky_color[0] as f64,
                            g: sky_color[1] as f64,
                            b: sky_color[2] as f64,
                            a: sky_color[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);

            let draw_radius = self.draw_radius;
            let in_range = |cx: i32, cz: i32| {
                (cx - player_chunk.0).abs() <= draw_radius
                    && (cz - player_chunk.1).abs() <= draw_radius
            };
            // Frustum culling (v0.31): Gribb–Hartmann planes from the
            // row-major view-proj (wgpu clip z in 0..=w), tested against
            // each chunk's AABB (16 × world-height × 16). Behind-camera
            // and off-screen chunks skip their draw calls entirely.
            let frustum = frustum_planes(&view_proj);

            // Opaque chunks first, then entities/player, then transparents:
            // the entity block sits between the opaque loop end and the
            // transparent loop so foreground water/glass (drawn without
            // depth write, depth-test Less) correctly blends over and
            // occludes entities behind it.
            // Sun and moon: drawn before the terrain so everything solid
            // drawn after simply covers them (fs_sky: no fog, no light
            // curve, alpha blended, depth test only).
            pass.set_pipeline(&self.pipeline_sky);
            for (vertices, bind_group) in [
                (&sun_vertices, self.sun_bind_group.clone()),
                (&moon_vertices, self.moon_bind_group.clone()),
            ] {
                let Some(vertices) = vertices else { continue };
                pass.set_bind_group(0, &bind_group, &[]);
                if let Some(slice) = transient_slice_impl(
                    &mut self.transient_buf,
                    &mut self.transient_cursor,
                    device,
                    queue,
                    vertices,
                ) {
                    pass.set_vertex_buffer(0, slice);
                    pass.draw(0..vertices.len() as u32, 0..1);
                }
            }
            pass.set_bind_group(0, &self.bind_group, &[]);

            // Visible opaque chunks near-first (depth rejects cheap
            // early, less overdraw on integrated GPUs).
            self.draw_scratch.clear();
            for (&(cx, cz), chunk) in self.chunks.iter() {
                if !in_range(cx, cz) || chunk.opaque_count == 0 {
                    continue;
                }
                if aabb_in_frustum(&frustum, chunk.bounds_min, chunk.bounds_max) {
                    self.draw_scratch.push((cx, cz));
                }
            }
            self.draw_scratch.sort_by_key(|&(cx, cz)| {
                let dx = cx as i64 - player_chunk.0 as i64;
                let dz = cz as i64 - player_chunk.1 as i64;
                dx * dx + dz * dz
            });
            pass.set_pipeline(if self.fabulous {
                &self.pipeline_opaque
            } else {
                &self.pipeline_opaque_cull
            });
            for &(cx, cz) in &self.draw_scratch {
                let chunk = &self.chunks[&(cx, cz)];
                let tris = chunk.opaque_idx_count / 3;
                if let (Some(buffer), Some(ibuf)) = (&chunk.opaque, &chunk.opaque_idx) {
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..chunk.opaque_idx_count, 0, 0..1);
                }
                self.drawn_tris += tris;
                self.drawn_opaque_tris += tris;
                self.drawn_chunks += 1;
            }

            // Cutout chunks next (Java order: solid, then cutout, then
            // translucent): depth-writing alpha-test, near-first like
            // the opaque pass. This is the pass that stops chests,
            // torches, doors and fences reading as see-through.
            self.draw_scratch.clear();
            for (&(cx, cz), chunk) in self.chunks.iter() {
                if !in_range(cx, cz) || chunk.cutout_count == 0 {
                    continue;
                }
                if aabb_in_frustum(&frustum, chunk.bounds_min, chunk.bounds_max) {
                    self.draw_scratch.push((cx, cz));
                }
            }
            self.draw_scratch.sort_by_key(|&(cx, cz)| {
                let dx = cx as i64 - player_chunk.0 as i64;
                let dz = cz as i64 - player_chunk.1 as i64;
                dx * dx + dz * dz
            });
            pass.set_pipeline(if self.fabulous {
                &self.pipeline_cutout
            } else {
                &self.pipeline_cutout_cull
            });
            for &(cx, cz) in &self.draw_scratch {
                let chunk = &self.chunks[&(cx, cz)];
                let tris = chunk.cutout_idx_count / 3;
                if let (Some(buffer), Some(ibuf)) = (&chunk.cutout, &chunk.cutout_idx) {
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..chunk.cutout_idx_count, 0, 0..1);
                }
                self.drawn_tris += tris;
                self.drawn_cutout_tris += tris;
            }

            // Entity preview + third-person player model: static meshes
            // after the opaque chunks (before transparents), drawn with the
            // entity cutout pipeline (fs_main_cutout: alpha < 0.5 discarded
            // so transparent skin overlay texels don't draw as black
            // shells; normal depth test/write, no blend) and the per-kind
            // bind group on the same layout — only the texture view differs
            // from the chunk bind group. Chunk draws above keep the plain
            // opaque pipeline untouched. The sheep wool layer (when
            // present) draws second with its own bind group.
            if !self.entity_preview.is_empty() {
                pass.set_pipeline(&self.pipeline_entity_cutout);
                let previews = std::mem::take(&mut self.entity_preview);
                for (kind, base, wool) in &previews {
                    let kind = *kind;
                    let mut draw_layer = |slice_src: &[Vertex], bg: Option<wgpu::BindGroup>| {
                        if slice_src.is_empty() {
                            return;
                        }
                        if let Some(bg) = bg {
                            if let Some(slice) = transient_slice_impl(
                                &mut self.transient_buf,
                                &mut self.transient_cursor,
                                device,
                                queue,
                                slice_src,
                            ) {
                                pass.set_bind_group(0, &bg, &[]);
                                pass.set_vertex_buffer(0, slice);
                                pass.draw(0..slice_src.len() as u32, 0..1);
                            }
                        }
                    };
                    let base_bg = self.entity_bind_groups.get(&(kind, false)).cloned();
                    draw_layer(base, base_bg);
                    if let Some(wool_vertices) = wool {
                        let wool_bg = self.entity_bind_groups.get(&(kind, true)).cloned();
                        draw_layer(wool_vertices, wool_bg);
                    }
                }
                self.entity_preview = previews;
                pass.set_bind_group(0, &self.bind_group, &[]);
            }
            if let Some(vertices) = self.player_model.as_ref() {
                if !vertices.is_empty() {
                    if let Some(bg) = self
                        .entity_bind_groups
                        .get(&(EntityKind::PlayerWide, false))
                    {
                        // v0.35.2 F5 fix: draw the player through fs_main
                        // (opaque base parts + transparent overlay parts)
                        // instead of the cutout entry, whose sampled
                        // builds vanished in front view on ANGLE/D3D11
                        // (magenta-no-sample builds rasterized; every
                        // sampled build returned alpha ~0 there). Parts
                        // arrive as base/overlay pairs of 36 verts; on
                        // the transparent pipeline alpha-0 overlay texels
                        // are blend no-ops (the cutout's job, without
                        // discard), alpha-1 texels overdraw the base.
                        let (mut base, mut over) = (Vec::new(), Vec::new());
                        for (i, part) in vertices.chunks(36).enumerate() {
                            if i % 2 == 0 {
                                base.extend_from_slice(part);
                            } else {
                                over.extend_from_slice(part);
                            }
                        }
                        for (verts, transparent) in [(&base, false), (&over, true)] {
                            if verts.is_empty() {
                                continue;
                            }
                            if let Some(slice) = transient_slice_impl(
                                &mut self.transient_buf,
                                &mut self.transient_cursor,
                                device,
                                queue,
                                verts,
                            ) {
                                pass.set_pipeline(if transparent {
                                    &self.pipeline_transparent
                                } else {
                                    &self.pipeline_opaque
                                });
                                pass.set_bind_group(0, bg, &[]);
                                pass.set_vertex_buffer(0, slice);
                                pass.draw(0..verts.len() as u32, 0..1);
                            }
                        }
                    }
                }
                pass.set_bind_group(0, &self.bind_group, &[]);
            }

            // Dropped item entities (atlas-space geometry, built per
            // frame by `build_item_entity_vertices`): block mini-cubes on
            // the opaque pipeline, then flat spinning sprites on the
            // transparent pipeline (double-sided: cull is None), both on
            // the atlas bind group. Sprites draw before the transparent
            // chunks so water/glass blends over them like over entities.
            if !self.item_cube_vertices.is_empty() {
                let verts = std::mem::take(&mut self.item_cube_vertices);
                if let Some(slice) = transient_slice_impl(
                    &mut self.transient_buf,
                    &mut self.transient_cursor,
                    device,
                    queue,
                    &verts,
                ) {
                    pass.set_pipeline(&self.pipeline_opaque);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_vertex_buffer(0, slice);
                    pass.draw(0..verts.len() as u32, 0..1);
                }
                self.item_cube_vertices = verts;
            }
            if !self.item_sprite_vertices.is_empty() {
                let verts = std::mem::take(&mut self.item_sprite_vertices);
                if let Some(slice) = transient_slice_impl(
                    &mut self.transient_buf,
                    &mut self.transient_cursor,
                    device,
                    queue,
                    &verts,
                ) {
                    pass.set_pipeline(&self.pipeline_transparent);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_vertex_buffer(0, slice);
                    pass.draw(0..verts.len() as u32, 0..1);
                }
                self.item_sprite_vertices = verts;
            }
            // Transparent chunks below rely on the world bind group.
            pass.set_bind_group(0, &self.bind_group, &[]);

            self.draw_scratch.clear();
            for (&(cx, cz), chunk) in self.chunks.iter() {
                if !in_range(cx, cz) || chunk.transparent_count == 0 {
                    continue;
                }
                if aabb_in_frustum(&frustum, chunk.bounds_min, chunk.bounds_max) {
                    self.draw_scratch.push((cx, cz));
                }
            }
            // Far-first: blended transparents composite back-to-front.
            self.draw_scratch.sort_by_key(|&(cx, cz)| {
                let dx = cx as i64 - player_chunk.0 as i64;
                let dz = cz as i64 - player_chunk.1 as i64;
                -(dx * dx + dz * dz)
            });
            pass.set_pipeline(if self.fabulous {
                &self.pipeline_transparent
            } else {
                &self.pipeline_transparent_cull
            });
            for &(cx, cz) in &self.draw_scratch {
                let chunk = &self.chunks[&(cx, cz)];
                let tris = chunk.transparent_idx_count / 3;
                if let (Some(buffer), Some(ibuf)) = (&chunk.transparent, &chunk.transparent_idx) {
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..chunk.transparent_idx_count, 0, 0..1);
                }
                self.drawn_tris += tris;
                self.drawn_transp_tris += tris;
                self.drawn_chunks += 1;
            }

            // Cloud layer: flat blended plane above the camera, fixed grid,
            // faded out at the edge (fs_sky ignores fog and light).
            pass.set_pipeline(&self.pipeline_sky);
            pass.set_bind_group(0, &self.clouds_bind_group, &[]);
            if let Some(slice) = transient_slice_impl(
                &mut self.transient_buf,
                &mut self.transient_cursor,
                device,
                queue,
                &cloud_vertices,
            ) {
                pass.set_vertex_buffer(0, slice);
                pass.draw(0..cloud_vertices.len() as u32, 0..1);
            }
            pass.set_bind_group(0, &self.bind_group, &[]);

            // Crack overlay on the block being mined (expanded cube in the
            // persistent buffer, written by `set_crack`): after transparents,
            // before the selection lines.
            if self.crack_state.is_some() {
                pass.set_pipeline(&self.pipeline_crack);
                pass.set_bind_group(0, &self.crack_bind_group, &[]);
                pass.set_vertex_buffer(0, self.crack_buffer.slice(..));
                pass.draw(0..CRACK_VERTEX_COUNT, 0..1);
                pass.set_bind_group(0, &self.bind_group, &[]);
            }

            // Selection outline: the targeted block's shape boxes
            // (Java outlines the shape — dust outlines only its flat
            // patch), expanded by 0.002, sentinel uv (black), shade 1.
            if let Some(hit) = highlight {
                let expand = 0.002f32;
                let edges: [(usize, usize); 12] = [
                    (0, 1),
                    (2, 3),
                    (4, 5),
                    (6, 7),
                    (0, 2),
                    (1, 3),
                    (4, 6),
                    (5, 7),
                    (0, 4),
                    (1, 5),
                    (2, 6),
                    (3, 7),
                ];
                let mut vertices = Vec::new();
                for (blo, bhi) in hit.block_type.selection_boxes() {
                    let lo = [
                        hit.block[0] as f32 + blo[0] - expand,
                        hit.block[1] as f32 + blo[1] - expand,
                        hit.block[2] as f32 + blo[2] - expand,
                    ];
                    let hi = [
                        hit.block[0] as f32 + bhi[0] + expand,
                        hit.block[1] as f32 + bhi[1] + expand,
                        hit.block[2] as f32 + bhi[2] + expand,
                    ];
                    let mut corners = [[0.0f32; 3]; 8];
                    for i in 0..8 {
                        corners[i] = [
                            if i & 1 == 0 { lo[0] } else { hi[0] },
                            if i & 2 == 0 { lo[1] } else { hi[1] },
                            if i & 4 == 0 { lo[2] } else { hi[2] },
                        ];
                    }
                    for &(a, b) in &edges {
                        for &corner in &[corners[a], corners[b]] {
                            vertices.push(Vertex {
                                pos: corner,
                                uv: [-1.0, -1.0],
                                shade: 1.0,
                                light: [1.0, 1.0],
                            });
                        }
                    }
                }
                if !vertices.is_empty() {
                    if let Some(slice) = transient_slice_impl(
                        &mut self.transient_buf,
                        &mut self.transient_cursor,
                        device,
                        queue,
                        &vertices,
                    ) {
                        pass.set_pipeline(&self.pipeline_lines);
                        pass.set_vertex_buffer(0, slice);
                        pass.draw(0..vertices.len() as u32, 0..1);
                    }
                }
            }
        }

        // Hand pass: the first-person arm + held item, after the whole
        // world (Java `ItemInHandRenderer` runs after `LevelRenderer`
        // and clears `GL_DEPTH_BUFFER_BIT`). The depth attachment is
        // cleared here so the hand always draws on top — no world
        // geometry (a block face against the camera, the water surface)
        // can clip it, and the hand's own fixed-70° projection never
        // competes in the world's depth buffer. Depth writes stay ON
        // inside the pass, so arm/item self-occlusion still works.
        let hand_empty = self.hand_arm_vertices.is_empty()
            && self.hand_cube_vertices.is_empty()
            && self.hand_sprite_vertices.is_empty();
        if !hand_empty {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hand-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if !self.hand_arm_vertices.is_empty() {
                if let Some(bg) = self
                    .hand_entity_bind_groups
                    .get(&(EntityKind::PlayerWide, false))
                    .or_else(|| self.entity_bind_groups.get(&(EntityKind::PlayerWide, false)))
                {
                    let verts = std::mem::take(&mut self.hand_arm_vertices);
                    if let Some(slice) = transient_slice_impl(
                        &mut self.transient_buf,
                        &mut self.transient_cursor,
                        device,
                        queue,
                        &verts,
                    ) {
                        pass.set_pipeline(&self.pipeline_entity_cutout);
                        pass.set_bind_group(0, bg, &[]);
                        pass.set_vertex_buffer(0, slice);
                        pass.draw(0..verts.len() as u32, 0..1);
                    }
                    self.hand_arm_vertices = verts;
                }
            }
            if !self.hand_cube_vertices.is_empty() {
                let verts = std::mem::take(&mut self.hand_cube_vertices);
                if let Some(slice) = transient_slice_impl(
                    &mut self.transient_buf,
                    &mut self.transient_cursor,
                    device,
                    queue,
                    &verts,
                ) {
                    pass.set_pipeline(&self.pipeline_opaque);
                    pass.set_bind_group(0, &self.hand_bind_group, &[]);
                    pass.set_vertex_buffer(0, slice);
                    pass.draw(0..verts.len() as u32, 0..1);
                }
                self.hand_cube_vertices = verts;
            }
            if !self.hand_sprite_vertices.is_empty() {
                let verts = std::mem::take(&mut self.hand_sprite_vertices);
                if let Some(slice) = transient_slice_impl(
                    &mut self.transient_buf,
                    &mut self.transient_cursor,
                    device,
                    queue,
                    &verts,
                ) {
                    pass.set_pipeline(&self.pipeline_transparent);
                    pass.set_bind_group(0, &self.hand_bind_group, &[]);
                    pass.set_vertex_buffer(0, slice);
                    pass.draw(0..verts.len() as u32, 0..1);
                }
                self.hand_sprite_vertices = verts;
            }
        }

        // Pass 2: HUD only (colour, Load) — crosshair + hotbar in clip space.
        // Gated off while any menu screen is open so the 3D HUD never draws
        // behind egui screens; the egui pass (menu / hearts HUD) is separate.
        let hud_vertices = if show_hud {
            build_hud_vertices(hud, show_crosshair)
        } else {
            Vec::new()
        };
        if !hud_vertices.is_empty() {
            if let Some(slice) = transient_slice_impl(
                &mut self.transient_buf,
                &mut self.transient_cursor,
                device,
                queue,
                &hud_vertices,
            ) {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("hud-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.pipeline_hud);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, slice);
                pass.draw(0..hud_vertices.len() as u32, 0..1);
            }
        }

        // Upscale the offscreen target into the surface view.
        if self.target.is_some() {
            if let Some(bind_group) = &self.blit_bind_group {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("blit-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.blit_pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        // Submitting is the caller's job (egui records next).
    }
}

/// Pushes one quad (two triangles) in clip space. `(u0, v0, u1, v1)` are the
/// texture corners: v0 is the atlas top, so the quad's top edge (`y1`)
/// receives v0 and its bottom edge (`y0`) receives v1.
fn push_quad(
    vertices: &mut Vec<Vertex>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    uv: (f32, f32, f32, f32),
    shade: f32,
) {
    let (u0, v0, u1, v1) = uv;
    // HUD vertices carry full light; fs_hud ignores it (and fog), so the
    // HUD renders exactly as before the per-vertex light pipeline landed.
    let quad = [
        Vertex { pos: [x0, y0, 0.0], uv: [u0, v1], shade, light: [1.0, 1.0] },
        Vertex { pos: [x1, y0, 0.0], uv: [u1, v1], shade, light: [1.0, 1.0] },
        Vertex { pos: [x1, y1, 0.0], uv: [u1, v0], shade, light: [1.0, 1.0] },
        Vertex { pos: [x0, y1, 0.0], uv: [u0, v0], shade, light: [1.0, 1.0] },
    ];
    vertices.extend_from_slice(&[quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
}

fn build_hud_vertices(hud: &HudData, show_crosshair: bool) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    let sentinel = (-1.0, -1.0, -1.0, -1.0);

    // Crosshair: two centred sentinel quads, shade 1 (only when requested;
    // the hotbar below follows `show_hud` at the `draw` call site).
    if show_crosshair {
        push_quad(&mut vertices, -0.02, -0.0025, 0.02, 0.0025, sentinel, 1.0);
        push_quad(&mut vertices, -0.0025, -0.02, 0.0025, 0.02, sentinel, 1.0);
    }

    // Hotbar: 9 slots along the bottom of clip space. Background is a
    // sentinel quad (shade 0.4, or 0.9 on the selected slot); the icon is an
    // inset quad sampling the slot's atlas tile.
    let slot_w = 0.1f32;
    let x_start = -slot_w * 9.0 / 2.0;
    let (y_bg0, y_bg1) = (-1.0f32, -0.82f32);
    let inset = 0.016f32;
    for i in 0..9 {
        let x0 = x_start + i as f32 * slot_w;
        let x1 = x0 + slot_w;
        let bg_shade = if i == hud.selected { 0.9 } else { 0.4 };
        push_quad(&mut vertices, x0, y_bg0, x1, y_bg1, sentinel, bg_shade);
        if let Some(tile) = hud.tiles[i] {
            push_quad(
                &mut vertices,
                x0 + inset,
                y_bg0 + inset,
                x1 - inset,
                y_bg1 - inset,
                atlas_uv(tile),
                1.0,
            );
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_daylight_allows_brightness_above_one_and_guards_nan() {
        // Values past 1.0 must survive (the old 0.0..=1.0 clamp silently
        // capped the brightness option at noon).
        assert_eq!(clamp_daylight(1.5), 1.5);
        assert_eq!(clamp_daylight(2.0), 2.0);
        assert_eq!(effective_daylight(1.0, 1.5), 1.5);
        assert!(effective_daylight(1.0, 1.5) > 1.0);
        assert_eq!(effective_daylight(1.0, 2.0), 2.0);
        // Ceiling, floor and NaN guard.
        assert_eq!(clamp_daylight(3.0), 2.0);
        assert_eq!(clamp_daylight(-0.5), 0.0);
        assert_eq!(clamp_daylight(f32::NAN), 1.0);
        assert_eq!(effective_daylight(f32::NAN, 2.0), 1.0);
    }

    #[test]
    fn item_vertices_flat_sprite_uses_icon_tile_bob_and_spin() {
        use voxel_skeleton::inventory::Item;
        let draw = ItemDraw {
            item: Item::Apple,
            pos: [8.5, 11.25, 8.5],
            age: 0.0,
            light: [1.0, 1.0],
        };
        let (cubes, sprites) = build_item_entity_vertices(std::slice::from_ref(&draw), &HashMap::new());
        assert!(cubes.is_empty(), "flat apple must not build a cube");
        assert_eq!(sprites.len(), 6, "one quad = 6 vertices");
        let (u0, v0, u1, v1) = atlas_uv(Item::Apple.icon_tile());
        for v in &sprites {
            assert!(v.uv[0] == u0 || v.uv[0] == u1, "uv u {:?}", v.uv);
            assert!(v.uv[1] == v0 || v.uv[1] == v1, "uv v {:?}", v.uv);
            assert_eq!(v.light, [1.0, 1.0]);
        }
        assert!(sprites.iter().all(|v| (v.pos[2] - 8.5).abs() < 1e-6));
        let x_range = sprites.iter().map(|v| v.pos[0]).fold(f32::MIN, f32::max)
            - sprites.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min);
        let y_range = sprites.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max)
            - sprites.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        assert!(x_range > 0.2 && y_range > 0.2, "quad {x_range} x {y_range}");
        let age_q = std::f32::consts::FRAC_PI_2 / ITEM_SPIN_SPEED;
        assert!((item_spin_angle(age_q) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        let rotated = ItemDraw { age: age_q, ..draw };
        let (_, sprites2) = build_item_entity_vertices(std::slice::from_ref(&rotated), &HashMap::new());
        let x_range2 = sprites2.iter().map(|v| v.pos[0]).fold(f32::MIN, f32::max)
            - sprites2.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min);
        let z_range2 = sprites2.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max)
            - sprites2.iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min);
        assert!(x_range2 < 0.01 && z_range2 > 0.2, "rotated quad {x_range2} x {z_range2}");
        let age_b = std::f32::consts::FRAC_PI_2 / ITEM_BOB_FREQ;
        assert!((item_bob_offset(age_b) - ITEM_BOB_AMPLITUDE).abs() < 1e-4);
        assert_eq!(item_bob_offset(0.0), 0.0);
    }

    #[test]
    fn item_vertices_block_is_mini_atlas_cube_with_face_tiles() {
        use voxel_skeleton::block::{Block, Face};
        use voxel_skeleton::inventory::Item;
        let draw = ItemDraw {
            item: Item::Block(Block::Grass),
            pos: [8.5, 11.25, 8.5],
            age: 0.0,
            light: [0.5, 0.0],
        };
        let (cubes, sprites) = build_item_entity_vertices(std::slice::from_ref(&draw), &HashMap::new());
        assert!(sprites.is_empty(), "block item must not build a sprite");
        assert_eq!(cubes.len(), 36, "6 faces x 2 triangles x 3 vertices");
        let tiles: Vec<u16> = cubes
            .iter()
            .map(|v| {
                [Block::Grass.tile(Face::Top), Block::Grass.tile(Face::North), Block::Grass.tile(Face::Bottom)]
                    .iter()
                    .copied()
                    .find(|&t| {
                        let (u0, v0, u1, v1) = atlas_uv(t);
                        v.uv[0] >= u0 && v.uv[0] <= u1 && v.uv[1] >= v0 && v.uv[1] <= v1
                    })
                    .expect("vertex uv must belong to a grass face tile")
            })
            .collect();
        for t in [0u16, 1, 2] {
            assert!(tiles.contains(&t), "grass cube missing face tile {t}");
        }
        for axis in 0..3 {
            let range = cubes.iter().map(|v| v.pos[axis]).fold(f32::MIN, f32::max)
                - cubes.iter().map(|v| v.pos[axis]).fold(f32::MAX, f32::min);
            assert!((range - ITEM_CUBE_SIZE).abs() < 1e-4, "axis {axis} range {range}");
            assert!(cubes.iter().all(|v| v.light == [0.5, 0.0]));
        }
    }

    #[test]
    fn item_vertices_glass_cube_goes_to_transparent_list() {
        use voxel_skeleton::block::Block;
        use voxel_skeleton::inventory::Item;
        let draw = ItemDraw {
            item: Item::Block(Block::Glass),
            pos: [8.5, 11.25, 8.5],
            age: 0.0,
            light: [1.0, 1.0],
        };
        let (cubes, sprites) = build_item_entity_vertices(std::slice::from_ref(&draw), &HashMap::new());
        assert!(cubes.is_empty(), "glass must not draw opaque-solid");
        assert_eq!(sprites.len(), 36, "glass keeps cube shape on transparent pass");
    }

    #[test]
    fn item_rest_offset_clears_bob_trough_for_both_shapes() {
        // Resting centre must stay at least half-size + bob amplitude
        // above the supporting face, so the bob trough never clips the
        // sprite quad or the mini cube into the block below.
        assert!(
            ITEM_MIN_REST_OFFSET >= ITEM_SPRITE_HALF + ITEM_BOB_AMPLITUDE,
            "sprite trough clips: offset {} < {}",
            ITEM_MIN_REST_OFFSET,
            ITEM_SPRITE_HALF + ITEM_BOB_AMPLITUDE
        );
        assert!(
            ITEM_MIN_REST_OFFSET >= ITEM_CUBE_SIZE / 2.0 + ITEM_BOB_AMPLITUDE,
            "cube trough clips: offset {} < {}",
            ITEM_MIN_REST_OFFSET,
            ITEM_CUBE_SIZE / 2.0 + ITEM_BOB_AMPLITUDE
        );
        // Jar-aligned constants: sprite half 0.25 (ground display 0.5)
        // + bob amplitude 0.1 + 0.01 epsilon.
        assert!((ITEM_MIN_REST_OFFSET - 0.36).abs() < 1e-6);
    }

    #[test]
    fn crack_stage_uv_insets_each_stage_inside_the_160x16_strip() {
        // The crack pipeline expects stage N in columns N*16..(N+1)*16 of a
        // 160x16 strip, inset by half a texel on every edge.
        let (u0, v0, u1, v1) = crack_stage_uv(0);
        assert!((u0 - 0.5 / CRACK_W as f32).abs() < 1e-6, "u0={u0}");
        assert!((u1 - 15.5 / CRACK_W as f32).abs() < 1e-6, "u1={u1}");
        assert!((v0 - 0.5 / CRACK_H as f32).abs() < 1e-6);
        assert!((v1 - (CRACK_H as f32 - 0.5) / CRACK_H as f32).abs() < 1e-6);
        let (u0_last, _, u1_last, _) = crack_stage_uv(9);
        assert!((u0_last - 144.5 / CRACK_W as f32).abs() < 1e-6);
        assert!((u1_last - 159.5 / CRACK_W as f32).abs() < 1e-6);
        assert_eq!(crack_stage_uv(200), crack_stage_uv(9), "stages clamp");
    }

    #[test]
    fn celestial_dirs_rise_noon_set_and_moon_is_the_antipode() {
        let (sunrise, moonrise) = celestial_dirs(0);
        assert!(sunrise[0] > 0.5, "sun rises on +X: {sunrise:?}");
        assert!(sunrise[1].abs() < 1e-6, "sun on the horizon at tick 0");
        assert!((moonrise[0] + sunrise[0]).abs() < 1e-6, "moon opposes sun");
        let (noon, _) = celestial_dirs(6000);
        assert!(noon[1] > 0.95, "noon sun overhead: {noon:?}");
        let (sunset, _) = celestial_dirs(12000);
        assert!(sunset[0] < -0.5, "sun sets on -X: {sunset:?}");
        let (midnight_sun, midnight_moon) = celestial_dirs(18000);
        assert!(midnight_sun[1] < -0.95, "sun below at midnight");
        assert!(midnight_moon[1] > 0.95, "moon overhead at midnight");
        // Unit length and day wrapping.
        for t in [0, 1234, 6000, 11999, 18000, 23999] {
            let (sun, _) = celestial_dirs(t);
            let len = (sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-6, "t={t} len={len}");
        }
        assert_eq!(celestial_dirs(24_000 + 3000), celestial_dirs(3000));
    }

    #[test]
    fn camera_basis_normalizes_projection_scaled_rows() {
        // Rows 0/1 of proj * view are the camera axes scaled by the
        // projection's positive x/y terms.
        let vp = [
            [2.0, 0.0, 0.0, 3.0],
            [0.0, 1.5, 0.0, -4.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        assert_eq!(
            camera_basis(&vp),
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
        );
        // A yawed camera looking down -X has right = +Z.
        let yawed = [
            [0.0, 0.0, 2.0, 0.0],
            [0.0, 2.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        assert_eq!(
            camera_basis(&yawed),
            ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0])
        );
        // Degenerate rows fall back to +X/+Y.
        assert_eq!(
            camera_basis(&[[0.0; 4]; 4]),
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
        );
    }

    #[test]
    fn billboard_quad_spans_half_extents_with_full_uv() {
        let quad = billboard_quad(
            [5.0, 6.0, 7.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            2.0,
            0.5,
        );
        assert_eq!(quad.len(), 6);
        for v in &quad {
            assert!((v.pos[0] - 5.0).abs() == 2.0, "x = centre +/- half: {:?}", v.pos);
            assert!((v.pos[1] - 6.0).abs() == 2.0, "y = centre +/- half: {:?}", v.pos);
            assert_eq!(v.pos[2], 7.0);
            assert!(v.uv[0] == 0.0 || v.uv[0] == 1.0);
            assert!(v.uv[1] == 0.0 || v.uv[1] == 1.0);
            assert_eq!(v.shade, 0.5);
            assert_eq!(v.light, [1.0, 1.0]);
        }
    }

    #[test]
    fn celestial_quad_skips_bodies_below_the_horizon() {
        let right = [1.0, 0.0, 0.0];
        let up = [0.0, 1.0, 0.0];
        assert!(celestial_quad([0.0, -0.5, 0.0], 8.0, [0.0; 3], right, up).is_none());
        let quad = celestial_quad([0.0, 1.0, 0.0], 8.0, [0.0; 3], right, up)
            .expect("zenith body draws");
        for v in &quad {
            let dy = (v.pos[1] - CELESTIAL_DISTANCE).abs();
            assert!((dy - 8.0).abs() < 1e-4, "y offset = half: {}", v.pos[1]);
        }
    }

    #[test]
    fn cloud_plane_is_fixed_size_above_camera_and_fades_at_edge() {
        let camera = [10.0, 20.0, -5.0];
        let vertices = cloud_plane_vertices(camera, 64.0 * CLOUD_TEXEL_WORLD, 1.0);
        assert_eq!(vertices.len(), (CLOUD_GRID * CLOUD_GRID * 6) as usize);
        // Fixed size regardless of texture scale.
        assert_eq!(
            cloud_plane_vertices(camera, 256.0 * CLOUD_TEXEL_WORLD, 1.0).len(),
            vertices.len()
        );
        for v in &vertices {
            assert!(
                (v.pos[1] - (camera[1] + CLOUD_HEIGHT)).abs() < 1e-4,
                "flat layer at camera + height"
            );
            assert!(v.shade >= 0.0 && v.shade <= 1.0);
        }
        let min_shade = vertices.iter().map(|v| v.shade).fold(1.0f32, f32::min);
        let max_shade = vertices.iter().map(|v| v.shade).fold(0.0f32, f32::max);
        assert!(min_shade < 0.01, "edges fade out: {min_shade}");
        assert!(max_shade > 0.8, "centre stays solid: {max_shade}");
        // UVs are world position / texture world size (repeat sampler).
        let tex_world = 64.0 * CLOUD_TEXEL_WORLD;
        assert!(vertices
            .iter()
            .all(|v| (v.uv[0] - v.pos[0] / tex_world).abs() < 1e-5));
    }
}
