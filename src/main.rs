mod menu;
mod net;
mod render;

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use menu::{
    biome_label, cardinal_from_yaw, cardinal_label, container_sprites_from_pack,
    difficulty_label, find_skin_file,
    game_mode_label, gui_buttons_from_pack, hud_sprites_from_pack, level_from_total_xp,
    load_skin_file,
    skin_file_is_slim, skin_from_pack, skin_texture_from_image, DebugInfo, GameMenu, MenuAction,
    ChatKind, MenuUiState, PackInfo, Screen,
    SKIN_TEXTURE_KEYS,
    SlotButton,
};
use render::{build_item_entity_vertices, HudData, ItemDraw, Renderer};
use image::{DynamicImage, ImageBuffer, Rgba};
use voxel_skeleton::block::{Block, Face, HOTBAR};
use voxel_skeleton::crafting::{consume_recipe, match_recipe};
use voxel_skeleton::entity::{
    build_entity_layer_mesh, build_player_mesh_posed_offsets, pose_at,
    AnimState, EntityKind,
};
use voxel_skeleton::inventory::{
    break_drops, fuel_seconds, smelt_result, smelt_xp, Inventory, Item, ItemStack,
};
use voxel_skeleton::mesher::{
    build_chunk_mesh_with_models_ao, dirty_chunks_for_edit, MeshData,
};
use voxel_skeleton::model::{
    resolve_block_model, resolve_block_model_variant, resolve_model_ref, BlockModelSet,
    ResolvedModel,
};
use voxel_skeleton::player::{block_cell_intersects_player, InputState, Player};
use voxel_skeleton::raycast::raycast;
use voxel_skeleton::save::{
    chunk_file_names, ensure_world_dir, list_worlds, load_chunk_into, load_meta, save_dirty_chunks,
    save_meta, valid_world_name, worlds_root, GameMode, SavedChest, SavedFurnace, SavedPlayer,
    SavedSign,
    SavedStack,
    WorldMeta,
    SAVE_FORMAT_VERSION,
};
use voxel_skeleton::survival::{fall_damage_for, Difficulty, Survival};
use voxel_skeleton::resourcepack::{
    discover_resourcepacks, load_pack_lang, load_pack_models, order_and_filter_packs,
    read_pack_description,
};
use voxel_skeleton::texture::load_startup_atlas_and_packs_filtered;
use voxel_skeleton::world::{
    Biome, ChestState, FurnaceState, SignState, World, CHUNK_Y, DEFAULT_SEED,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowAttributes, WindowId};

// Render distance (options, default 5) drives both radii: load radius is
// render+1 and mesh-scan/draw radius is render (renderer.set_draw_radius).
// Loading one ring beyond the draw radius lets border chunks mesh their
// neighbors; meshing the load-edge ring would leave border faces (visible
// seams on water/glass) forever.
const REACH: f32 = 6.0;
/// Base mouse sensitivity (options slider factor 1.0); the live value is
/// `MOUSE_SENSITIVITY * App::options.sensitivity`, loaded from options.json.
/// Legacy constant kept only for the options-file migration below; live
/// mouse motion uses [`mouse_sens_rad`] (vanilla formula, jar-audited).
const MOUSE_SENSITIVITY: f32 = 0.0025;

/// Vanilla mouse sensitivity (jar audit: `gfk` turnPlayer Ã— `cgk` Entity.turn):
/// sens = clamp(multiplier Ã— 0.5, 0, 1); degrees per pixel =
/// (sensÂ·0.6+0.2)Â³ Â· 8 Â· 0.15. Multiplier 1.0 â†’ 0.002618 rad/px.
fn mouse_sens_rad(multiplier: f32) -> f32 {
    let sens = (multiplier * 0.5).clamp(0.0, 1.0);
    let deg = (sens * 0.6 + 0.2).powi(3) * 8.0 * 0.15;
    deg * std::f32::consts::PI / 180.0
}
const EPHEMERAL_SEED: u64 = 1337;
/// Title-screen panorama world seed (fixed, like Minecraft's panorama
/// world): the backdrop always renders this exact world.
const PANORAMA_SEED: u64 = EPHEMERAL_SEED;
/// Vanilla `LoadingOverlay.FADE_OUT_TIME` (jar): the loading overlay
/// fades out over 1000 ms once loading is done (`fadeOutAnim =
/// (now - fadeOutStart) / 1000.0`), revealing the title panorama.
const BOOT_FADE_OUT_MS: u64 = 1000;
const MESH_BATCH_PER_FRAME: usize = 8;
const PITCH_LIMIT: f32 = std::f32::consts::FRAC_PI_2; // jar Â±90Â° (beta.5.4)
const NEAR: f32 = 0.1;
const FAR: f32 = 1000.0;
const MAX_DT: f32 = 0.05;
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(5);
const TICKS_PER_DAY: u32 = 24_000;
const NEW_WORLD_TIME_OF_DAY: u32 = 1000;
const DOUBLE_TAP_SPRINT_WINDOW: Duration = Duration::from_millis(350);

/// Pure double-tap decision, evaluated at a fresh W press: active when
/// W is held and the previous W press was at most
/// `DOUBLE_TAP_SPRINT_WINDOW` ago. The caller latches the result in
/// `w_double_tap_sprint` (cleared on W release/reset), so sprinting
/// persists while W stays held instead of expiring 350 ms after the
/// second press.
fn sprint_double_tap(last_press: Option<Instant>, now: Instant, w_held: bool) -> bool {
    w_held
        && matches!(
            last_press,
            Some(last) if last <= now && now.duration_since(last) <= DOUBLE_TAP_SPRINT_WINDOW
        )
}
/// Pure rolling-FPS rate for one completed window: frames counted
/// over the window's actual elapsed seconds (the 0.5 s window in
/// `render_frame`); zero/negative/non-finite windows read 0.
fn fps_average(frames: u32, window_secs: f32) -> f32 {
    if frames == 0 || !window_secs.is_finite() || window_secs <= 0.0 {
        0.0
    } else {
        frames as f32 / window_secs
    }
}

/// F6 entity-preview cycle: off -> passives -> hostiles -> off.
/// Pure for testing.
fn next_entity_preview(current: Option<EntityKind>) -> Option<EntityKind> {
    const CYCLE: [EntityKind; 24] = [
        EntityKind::Pig,
        EntityKind::Cow,
        EntityKind::Sheep,
        EntityKind::Chicken,
        EntityKind::Zombie,
        EntityKind::Skeleton,
        EntityKind::Creeper,
        EntityKind::Spider,
        EntityKind::Husk,
        EntityKind::Drowned,
        EntityKind::Stray,
        EntityKind::Bogged,
        EntityKind::WitherSkeleton,
        EntityKind::CaveSpider,
        EntityKind::Enderman,
        EntityKind::Witch,
        EntityKind::Pillager,
        EntityKind::Vindicator,
        EntityKind::Evoker,
        EntityKind::Slime,
        EntityKind::MagmaCube,
        EntityKind::Phantom,
        EntityKind::Warden,
        EntityKind::PlayerWide,
    ];
    match current {
        None => Some(CYCLE[0]),
        Some(EntityKind::PlayerWide) => None,
        Some(k) => {
            let idx = CYCLE.iter().position(|&c| c == k)?;
            if idx + 1 >= CYCLE.len() - 1 {
                None
            } else {
                Some(CYCLE[idx + 1])
            }
        }
    }
}

/// Feet point for the static F6 preview: 3 blocks ahead of the player along
/// the horizontal look direction (player yaw 0 = +Z), on the local ground â€”
/// the surface height of that column via `World::height_at` (the same column
/// height spawn uses), so feet rest at `height + 1`.
/// Feet point on the actual loaded chunk top (summon/egg spawns):
/// scans the generated chunk column instead of trusting the
/// density height scan, so mobs never spawn inside cave mouths
/// or below ungenerated surface. Falls back to height_at+1.
fn ground_feet(world: &World, x: f32, z: f32) -> [f32; 3] {
    match mob_ground_top(world, x, z, voxel_skeleton::world::CHUNK_Y as i32 - 1) {
        Some(top) => [x, top, z],
        None => [
            x,
            (world.height_at(x.floor() as i32, z.floor() as i32) + 1) as f32,
            z,
        ],
    }
}

fn entity_preview_feet(world: &World, player: &Player, dist: f32) -> [f32; 3] {
    let (sin_yaw, cos_yaw) = player.yaw.sin_cos();
    let ahead_x = player.pos[0] + sin_yaw * dist;
    let ahead_z = player.pos[2] + cos_yaw * dist;
    let bx = ahead_x.floor() as i32;
    let bz = ahead_z.floor() as i32;
    [ahead_x, (world.height_at(bx, bz) + 1) as f32, ahead_z]
}

/// F5 camera perspective cycle: first person -> third person behind ->
/// third person front (selfie) -> first person. Pure so the cycle order
/// is testable without a window. Ephemeral session state (like vanilla):
/// never written to the save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Perspective {
    #[default]
    FirstPerson,
    ThirdPersonBack,
    ThirdPersonFront,
}

impl Perspective {
    fn next(self) -> Self {
        match self {
            Perspective::FirstPerson => Perspective::ThirdPersonBack,
            Perspective::ThirdPersonBack => Perspective::ThirdPersonFront,
            Perspective::ThirdPersonFront => Perspective::FirstPerson,
        }
    }

    fn is_third_person(self) -> bool {
        !matches!(self, Perspective::FirstPerson)
    }
}

/// Target third-person camera distance from the player's eye (blocks).
const THIRD_PERSON_DISTANCE: f32 = 4.0;

/// Exact Amanatidesâ€“Woo voxel traversal (same walk as the block
/// raycast): `Some(t)` = distance along the UNIT direction to the
/// first solid block face (`Block::is_solid`, so glass/leaves shorten
/// but water/air do not), `Some(0.0)` when the origin itself is solid,
/// `None` when nothing is hit within `max_dist`. Pure/testable.
fn dda_hit_t(world: &World, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<f32> {
    let dir = normalize(dir);
    if dir == [0.0, 0.0, 0.0] {
        return None;
    }
    let solid = |c: [i32; 3]| world.get_block(c[0], c[1], c[2]).is_solid();
    let mut voxel = [
        origin[0].floor() as i32,
        origin[1].floor() as i32,
        origin[2].floor() as i32,
    ];
    if solid(voxel) {
        return Some(0.0);
    }
    let step_axis = |d: f32| if d > 0.0 { 1 } else if d < 0.0 { -1 } else { 0 };
    let step = [step_axis(dir[0]), step_axis(dir[1]), step_axis(dir[2])];
    let delta = [
        dir[0].abs().recip(),
        dir[1].abs().recip(),
        dir[2].abs().recip(),
    ];
    let mut t_max = [f32::INFINITY; 3];
    for axis in 0..3 {
        if step[axis] != 0 {
            let frac = if step[axis] > 0 {
                (voxel[axis] + 1) as f32 - origin[axis]
            } else {
                origin[axis] - voxel[axis] as f32
            };
            t_max[axis] = frac * delta[axis];
        }
    }
    loop {
        let axis = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
            0
        } else if t_max[1] <= t_max[2] {
            1
        } else {
            2
        };
        let t = t_max[axis];
        if !t.is_finite() || t > max_dist {
            return None;
        }
        voxel[axis] += step[axis];
        t_max[axis] += delta[axis];
        if solid(voxel) {
            return Some(t);
        }
    }
}

/// Shortened camera distance along `dir` from `origin` (single center
/// ray, stopping a hair before the first solid face so the near plane
/// does not slice into the wall). Point sampling at fixed steps (the
/// pre-DDA implementation) tunneled through wall corners diagonally.
/// A clear path returns `max_dist`. Pure/testable. (The live camera
/// paths use [`jar_max_zoom`]; this entry stays for the DDA tests.)
#[allow(dead_code)]
fn camera_distance(world: &World, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> f32 {
    if !max_dist.is_finite() || max_dist <= 0.0 || dir.iter().any(|d| !d.is_finite()) {
        return 0.0;
    }
    match dda_hit_t(world, origin, dir, max_dist) {
        Some(t) => (t - 0.05).clamp(0.0, max_dist),
        None => max_dist,
    }
}

/// Jar `Camera.getMaxZoom` (26.x source): cast 8 rays from the eye
/// offset by (Â±0.1, Â±0.1, Â±0.1) along `dir` (the direction from the
/// eye toward the third-person camera), take the smallest distance
/// from the eye CENTER to any hit point, clamped to `max_dist`. The
/// offset rays keep the camera out of geometry that only clips a
/// corner of the view volume, which a single center ray misses.
fn jar_max_zoom(world: &World, eye: [f32; 3], dir: [f32; 3], max_dist: f32) -> f32 {
    if !max_dist.is_finite() || max_dist <= 0.0 || dir.iter().any(|d| !d.is_finite()) {
        return 0.0;
    }
    let dir = normalize(dir);
    if dir == [0.0, 0.0, 0.0] {
        return 0.0;
    }
    let mut best = max_dist;
    for i in 0..8u32 {
        let off = [
            if i & 1 == 0 { -0.1 } else { 0.1 },
            if i & 2 == 0 { -0.1 } else { 0.1 },
            if i & 4 == 0 { -0.1 } else { 0.1 },
        ];
        let origin = [eye[0] + off[0], eye[1] + off[1], eye[2] + off[2]];
        if let Some(t) = dda_hit_t(world, origin, dir, max_dist) {
            let hit = [
                origin[0] + dir[0] * t,
                origin[1] + dir[1] * t,
                origin[2] + dir[2] * t,
            ];
            let d = ((hit[0] - eye[0]).powi(2)
                + (hit[1] - eye[1]).powi(2)
                + (hit[2] - eye[2]).powi(2))
                .sqrt();
            if d < best {
                best = d;
            }
        }
    }
    best
}

/// View direction from yaw/pitch in this engine's convention (yaw 0 =
/// +Z, pitch positive up) â€” identical to `Player::look_dir`, kept
/// local so the camera setup below reads like the jar's
/// `setRotation(yRot, xRot)` formulations.
fn look_dir_yaw_pitch(yaw: f32, pitch: f32) -> [f32; 3] {
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    [sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch]
}

/// Camera `(position, view_forward)` for a perspective, structured
/// after the jar `Camera.alignWithEntity` (26.x) for first person and
/// back third person: the eye starts at the entity eye position with
/// rotation (yaw, pitch); when detached (third person) the camera
/// moves back along `-forwards` by the zoom-clipped distance
/// ([`jar_max_zoom`], the jar's 8-ray clip).
///
/// Front (selfie) mode is the operator's requested variant
/// (v0.35.1): the offset is HORIZONTAL at eye height â€” the yaw-only
/// forward direction, so the camera stays at head height in front of
/// the player instead of diving along the pitch into the ground
/// when looking down (the old mirrored-full-pitch offset ended up
/// underground on slopes) â€” and the view is aimed from there at the
/// player's chest, so the model is framed front-and-centre at any
/// pitch. No bob in any third-person mode.
fn perspective_camera(
    world: &World,
    player: &Player,
    perspective: Perspective,
    pt: f32,
) -> ([f32; 3], [f32; 3]) {
    // Render-interpolated pose (beta.5.4): prevâ†’cur lerp by tick
    // fraction + smoothed eye height, like the jar camera.
    let mut eye = player.render_pos(pt);
    eye[1] += player.render_eye_height(pt);
    let yaw = player.render_yaw(pt);
    let pitch = player.render_pitch(pt);
    match perspective {
        Perspective::FirstPerson => (eye, look_dir_yaw_pitch(yaw, pitch)),
        Perspective::ThirdPersonBack => {
            let view = look_dir_yaw_pitch(yaw, pitch);
            let back = [-view[0], -view[1], -view[2]];
            let dist = jar_max_zoom(world, eye, back, THIRD_PERSON_DISTANCE);
            (
                [
                    eye[0] + back[0] * dist,
                    eye[1] + back[1] * dist,
                    eye[2] + back[2] * dist,
                ],
                view,
            )
        }
        Perspective::ThirdPersonFront => {
            // Horizontal forward (yaw only): the camera sits in front
            // of the player AT EYE HEIGHT, never diving along pitch.
            let (sin_yaw, cos_yaw) = yaw.sin_cos();
            let horiz = [sin_yaw, 0.0, cos_yaw];
            let dist = jar_max_zoom(world, eye, horiz, THIRD_PERSON_DISTANCE);
            let pos = [
                eye[0] + horiz[0] * dist,
                eye[1],
                eye[2] + horiz[2] * dist,
            ];
            // Aim at the player's chest so the model frames centre
            // at any pitch (view direction = target - pos, normalized).
            let rp = player.render_pos(pt);
            let target = [rp[0], rp[1] + 1.2, rp[2]];
            let view = normalize([
                target[0] - pos[0],
                target[1] - pos[1],
                target[2] - pos[2],
            ]);
            (pos, view)
        }
    }
}

/// Fills one rectangle of a skin image buffer (end-exclusive, clipped to
/// the buffer) â€” the coarse-region painter for the fallback skin below.
fn fill_skin_rect(
    buf: &mut ImageBuffer<Rgba<u8>, Vec<u8>>,
    u0: u32,
    v0: u32,
    u1: u32,
    v1: u32,
    color: [u8; 4],
) {
    for y in v0..v1.min(buf.height()) {
        for x in u0..u1.min(buf.width()) {
            buf.put_pixel(x, y, Rgba(color));
        }
    }
}

/// Procedural Steve-tinted 64x64 fallback skin (research Â§5 wide layout),
/// uploaded to the entity cache when neither the packs nor a loose
/// `skin.png` provide a skin image: skin-tone base, brown hair on the
/// head top/back/sides + hat layer, teal shirt torso/sleeves, blue pants
/// legs. Every sampled footprint rect is filled (the opaque pipeline
/// ignores texture alpha, so no transparent texels may leak through).
fn procedural_player_skin_image() -> DynamicImage {
    const SKIN: [u8; 4] = [197, 167, 140, 255];
    const HAIR: [u8; 4] = [74, 50, 29, 255];
    const SHIRT: [u8; 4] = [0, 170, 170, 255];
    const SHIRT_DARK: [u8; 4] = [0, 145, 145, 255];
    const PANTS: [u8; 4] = [55, 60, 150, 255];
    const PANTS_DARK: [u8; 4] = [45, 50, 125, 255];
    const EYE: [u8; 4] = [40, 30, 20, 255];
    let mut buf = ImageBuffer::from_pixel(64, 64, Rgba(SKIN));
    // Head footprint (0,0)-(32,16): hair top/back + upper sides, eyes on
    // the front segment (8,8)-(16,16) at y=12 (research Â§5 evidence).
    fill_skin_rect(&mut buf, 16, 0, 24, 8, HAIR); // top
    fill_skin_rect(&mut buf, 24, 8, 32, 16, HAIR); // back
    fill_skin_rect(&mut buf, 0, 8, 8, 12, HAIR); // left upper
    fill_skin_rect(&mut buf, 16, 8, 24, 12, HAIR); // right upper
    fill_skin_rect(&mut buf, 9, 12, 11, 14, EYE);
    fill_skin_rect(&mut buf, 13, 12, 15, 14, EYE);
    // Hat footprint (32,0)-(64,16): hair-brown shell.
    fill_skin_rect(&mut buf, 32, 0, 64, 16, HAIR);
    // Body teal, jacket region slightly darker.
    fill_skin_rect(&mut buf, 16, 16, 40, 32, SHIRT);
    fill_skin_rect(&mut buf, 16, 32, 40, 48, SHIRT_DARK);
    // Arms: skin base (already), sleeve footprints teal.
    fill_skin_rect(&mut buf, 40, 32, 56, 48, SHIRT);
    fill_skin_rect(&mut buf, 48, 48, 64, 64, SHIRT_DARK);
    // Legs blue; pants overlays darker; shoe rows at each leg bottom.
    fill_skin_rect(&mut buf, 0, 16, 16, 32, PANTS);
    fill_skin_rect(&mut buf, 16, 48, 32, 64, PANTS);
    fill_skin_rect(&mut buf, 0, 32, 16, 48, PANTS_DARK);
    fill_skin_rect(&mut buf, 0, 48, 16, 64, PANTS_DARK);
    DynamicImage::ImageRgba8(buf)
}

/// Whether a winning pack skin key denotes the slim player model
/// (research Â§5): keys under the `slim/` folder are slim regardless of
/// the named skin, and alex-named keys are slim in any spelling (vanilla
/// defaults: Steve = wide model, Alex = slim model â€” so a pack whose
/// only winning skin is alex resolves slim). Wide steve (nested or
/// flattened) stays wide. Only the *winning* key counts: priority order
/// is unchanged, this just records which key won.
fn skin_key_is_slim(key: &str) -> bool {
    key.contains("/slim/") || key.rsplit('/').next() == Some("alex.png")
}

/// Resolves the player skin as `(image, slim)` with the same priority
/// the menu doll uses for its egui handle: pack keys in
/// `SKIN_TEXTURE_KEYS` order (the actual list, `resourcepack.rs`:
/// wide steve -> flattened steve -> wide alex -> flattened alex ->
/// slim steve -> slim alex; zero-size entries are skipped), then a
/// loose `skin.png` file (`find_skin_file` discovery). `slim` is the
/// winning key's variant ([`skin_key_is_slim`]) for a pack win, or the
/// `skin-model.txt` flag next to the found file
/// ([`menu::skin_file_is_slim`]; missing/garbled = wide). `None` (no
/// pack skin and no loose file) feeds [`procedural_player_skin_image`]
/// with `slim = false` at the caller.
fn resolve_player_skin_image(
    pack_textures: &HashMap<String, DynamicImage>,
) -> Option<(DynamicImage, bool)> {
    let found = find_skin_file();
    resolve_player_skin_image_from(pack_textures, found.as_deref())
}

/// [`resolve_player_skin_image`] with the loose-file candidate injected
/// (the testable core; `None` = no loose file, pack-only resolution).
fn resolve_player_skin_image_from(
    pack_textures: &HashMap<String, DynamicImage>,
    skin_file: Option<&Path>,
) -> Option<(DynamicImage, bool)> {
    for key in SKIN_TEXTURE_KEYS {
        if let Some(image) = pack_textures.get(key) {
            if image.width() > 0 && image.height() > 0 {
                return Some((image.clone(), skin_key_is_slim(key)));
            }
        }
    }
    skin_file.and_then(|path| {
        load_skin_file(path).map(|image| (image, skin_file_is_slim(path)))
    })
}

/// Bakes the emissive eyes layer over the base sheet for the species
/// whose jar renderer draws one (enderman, phantom â€” beta.5.6): the
/// base textures carry only tiny white eye glints, the purple/cyan
/// glow lives in `*_eyes.png`. Standard-over composite where the
/// layer has alpha; returns the input unchanged for other kinds,
/// missing layers, or size mismatches.
fn composite_eyes_layer(
    kind: EntityKind,
    base: &DynamicImage,
    pack_textures: &HashMap<String, DynamicImage>,
) -> DynamicImage {
    let keys: &[&str] = match kind {
        EntityKind::Enderman => &["entity/enderman/enderman_eyes.png"],
        EntityKind::Phantom => &["entity/phantom_eyes.png", "entity/phantom/phantom_eyes.png"],
        _ => return base.clone(),
    };
    let Some(eyes) = keys.iter().find_map(|k| pack_textures.get(*k)) else {
        return base.clone();
    };
    let mut out = base.to_rgba8();
    let eyes = eyes.to_rgba8();
    if out.dimensions() != eyes.dimensions() {
        return base.clone();
    }
    for (dst, src) in out.pixels_mut().zip(eyes.pixels()) {
        let a = src[3] as f32 / 255.0;
        if a > 0.0 {
            for c in 0..3 {
                dst[c] = (src[c] as f32 * a + dst[c] as f32 * (1.0 - a)).round() as u8;
            }
            dst[3] = dst[3].max(src[3]);
        }
    }
    DynamicImage::ImageRgba8(out)
}

/// Uploads every entity texture layer from the pack map (or a procedural
/// solid-tint fallback per species when the pack lacks the key) and returns
/// the real pixel size per `(kind, wool_layer)` for UV scaling in the
/// entity mesh builder, plus the resolved player-skin slim flag. Called
/// at boot and on resource-pack reload. The player skin additionally
/// resolves through [`resolve_player_skin_image`] (pack skin keys ->
/// `skin.png` file -> procedural Steve tint) and uploads under
/// `EntityKind::PlayerWide` â€” the one texture-cache key for both player
/// variants (slim changes only the CPU-built F5 geometry, see
/// `entity::build_player_mesh`); the procedural fallback resolves wide.
fn upload_entity_textures(
    renderer: &mut Renderer,
    pack_textures: &HashMap<String, DynamicImage>,
) -> (HashMap<(EntityKind, bool), (u32, u32)>, bool) {
    let mut sizes = HashMap::new();
    // Beta.5.3: ALL modelled kinds â€” hostiles were never uploaded
    // (invisible mobs); jar key first, 26.x alias as fallback.
    for kind in EntityKind::ALL_KINDS {
        // Key 0 is the base skin; key 1 (sheep only) is the wool layer.
        for (index, key) in kind.pack_texture_keys().iter().enumerate() {
            let wool_layer = index == 1;
            let found = pack_textures.get(*key).or_else(|| {
                kind.pack_texture_aliases()
                    .iter()
                    .find_map(|alias| pack_textures.get(*alias))
            });
            let size = match found {
                Some(image) => {
                    let image = &composite_eyes_layer(kind, image, pack_textures);
                    if wool_layer {
                        renderer.set_entity_texture_layer(kind, true, image)
                    } else {
                        renderer.set_entity_texture(kind, image)
                    }
                }
                None => {
                    let (w, h) = kind.texture_size();
                    let image = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(
                        u32::from(w),
                        u32::from(h),
                        Rgba(kind.fallback_tint(wool_layer)),
                    ));
                    renderer.set_entity_texture_layer(kind, wool_layer, &image)
                }
            };
            sizes.insert((kind, wool_layer), size);
        }
    }
    // Player skin (third-person model): pack skin keys -> loose
    // `skin.png` -> procedural Steve tint, uploaded under PlayerWide.
    // The procedural fallback keeps the pre-existing wide behavior.
    let (player_image, player_slim) = match resolve_player_skin_image(pack_textures) {
        Some((image, slim)) => (image, slim),
        None => (procedural_player_skin_image(), false),
    };
    let player_size = renderer.set_entity_texture(EntityKind::PlayerWide, &player_image);
    sizes.insert((EntityKind::PlayerWide, false), player_size);
    (sizes, player_slim)
}

/// F3 clock label (`HH:MM`) for a tick of the day (0..24000). Tick 0 is
/// sunrise in this game (`daylight_at` phase 0 rises through 0 at t=0),
/// so tick 0 = 06:00, 6000 = noon, 12000 = sunset, 18000 = midnight.
fn debug_time_label(time_of_day: u32) -> String {
    let t = time_of_day % TICKS_PER_DAY;
    let hours = ((t / 1000) + 6) % 24;
    let minutes = ((t % 1000) as f32 * 60.0 / 1000.0) as u32;
    format!("{hours:02}:{minutes:02}")
}

/// Seconds of held RMB it takes to finish eating one apple (survival).
const EAT_SECONDS: f32 = 1.6;

/// Minimal hand-written `block_on` (waker + `thread::park`) so no new crate
/// is needed for the adapter/device futures.
struct ThreadWaker(std::thread::Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut fut: Pin<Box<F>> = Box::pin(future);
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

/// Deterministic spawn search: expanding Chebyshev rings (radius 0..=16,
/// tie-break by dz then dx, both ascending) around column (8, 8). Picks the
/// first column whose surface block at `height_at(x, z)` is Grass and whose
/// entire 3x3 footprint (dx, dz in [-1, 0, 1]) is Air at `height + 1 ..=
/// height + 4`, so the player never spawns inside (or immediately facing) a
/// trunk or canopy. Falls back to the original literal formula when no clean
/// column is found.
fn spawn_position(world: &World) -> [f32; 3] {
    let sea = voxel_skeleton::world::SEA_LEVEL;
    // Phase 1 (beta.5.3): dry grass land with a clear 3x3 footprint,
    // searching wider rings â€” the old radius-16 grass-only search
    // fell back to open ocean on island seeds (spawn underwater,
    // drown before the first input).
    for radius in 0..=64_i32 {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dz.abs()) != radius {
                    continue;
                }
                let (x, z) = (8 + dx, 8 + dz);
                let h = world.height_at(x, z);
                if h <= sea {
                    continue;
                }
                if world.get_block(x, h, z) != Block::Grass
                    && world.get_block(x, h, z) != Block::SnowyGrass
                {
                    continue;
                }
                let clear = (-1..=1_i32).all(|ddx| {
                    (-1..=1_i32).all(|ddz| {
                        (h + 1..=h + 4)
                            .all(|y| world.get_block(x + ddx, y, z + ddz) == Block::Air)
                    })
                });
                if clear {
                    return [x as f32 + 0.5, (h + 1) as f32, z as f32 + 0.5];
                }
            }
        }
    }
    // Phase 2: any dry column â€” spawn at the first 2-high non-solid
    // gap above its surface instead of in the ocean.
    for radius in 0..=64_i32 {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dz.abs()) != radius {
                    continue;
                }
                let (x, z) = (8 + dx, 8 + dz);
                let h = world.height_at(x, z);
                if h <= sea {
                    continue;
                }
                for dy in 1..=6 {
                    if !world.get_block(x, h + dy, z).is_solid()
                        && !world.get_block(x, h + dy + 1, z).is_solid()
                    {
                        return [x as f32 + 0.5, (h + dy) as f32, z as f32 + 0.5];
                    }
                }
            }
        }
    }
    [8.5, world.height_at(8, 8) as f32 + 2.0, 8.5]
}

/// Defense-in-depth against falling through the world (e.g. a hole in the
/// bedrock layer): if the player ends up below y = -10, respawn at the spawn
/// position grounded and not flying. Bedrock itself is unbreakable (see
/// `update_breaking`), so this should be unreachable in normal play.
fn respawn_if_fallen(player: &mut Player, world: &World) {
    if player.pos[1] < -10.0 {
        // Whole-player respawn via Player::new (never just `pos`): the
        // private fall peak must reset to the spawn Y too.
        *player = Player::new(spawn_position(world));
    }
}

/// Pure day/night brightness for a time of day (0..24000): noon (6000) is
/// 1.0, midnight (18000) is 0.18, with a smooth sine curve between them
/// (sun elevation `sin(phase)`, phase 0 at t=0 sunrise).
fn daylight_at(time_of_day: u32) -> f32 {
    let t = time_of_day % TICKS_PER_DAY;
    let phase = t as f32 / TICKS_PER_DAY as f32 * std::f32::consts::TAU;
    let elevation = phase.sin();
    0.18 + 0.82 * (0.5 * (elevation + 1.0))
}

/// Autosave toast visibility window after a successful save.
const AUTOSAVE_TOAST_WINDOW: Duration = Duration::from_secs(2);

/// Whether the "Salvandoâ€¦" toast should show: only a successful save
/// stamps `last_successful_save`, and only for
/// [`AUTOSAVE_TOAST_WINDOW`] afterwards. `None` (never saved, or cleared
/// on world load/switch) and future timestamps never show it. This is
/// deliberately separate from the autosave clock (`last_autosave`), which
/// also advances on loading completion / failure retry-arm and must not
/// by itself trigger the toast.
fn toast_visible(last_successful_save: Option<Instant>, now: Instant) -> bool {
    match last_successful_save {
        Some(saved) if now >= saved => now.duration_since(saved) < AUTOSAVE_TOAST_WINDOW,
        _ => false,
    }
}

/// Sky colour for a daylight factor: lerp night `[0.02, 0.03, 0.08, 1]` to
/// day `[0.45, 0.65, 0.95, 1]` by the same factor daylight_at derives.
fn sky_color_at(daylight: f32) -> [f32; 4] {
    let f = ((daylight - 0.18) / 0.82).clamp(0.0, 1.0);
    let night = [0.02, 0.03, 0.08, 1.0];
    let day = [0.45, 0.65, 0.95, 1.0];
    std::array::from_fn(|i| night[i] + (day[i] - night[i]) * f)
}

/// Underwater fog: dense blue-green murk (documented constant). Visibility
/// collapses within ~14 blocks, unlike the dry-air horizon fog.
const UNDERWATER_FOG_COLOR: [f32; 4] = [0.05, 0.25, 0.35, 1.0];
const UNDERWATER_FOG_NEAR: f32 = 1.0;
const UNDERWATER_FOG_FAR: f32 = 14.0;

/// Per-frame fog `(color, near, far)` fed to the renderer. Dry air: the
/// colour is the same horizon/sky colour the frame already computed for
/// the clear colour (pause-dimmed included), and the range scales with
/// the render distance so the far edge sits just inside the draw radius
/// (near = dist*16*0.55, far = dist*16*0.95). Underwater (camera eye cell
/// is `Block::Water`): the dense constant above instead.
fn frame_fog(underwater: bool, sky: [f32; 4], render_distance: i32) -> ([f32; 4], f32, f32) {
    if underwater {
        (UNDERWATER_FOG_COLOR, UNDERWATER_FOG_NEAR, UNDERWATER_FOG_FAR)
    } else {
        let reach = render_distance as f32 * 16.0;
        (sky, reach * 0.55, reach * 0.95)
    }
}

/// Converts saved stacks (canonical names) into an `Inventory` via
/// `Item::from_canonical_name`; unknown names become empty slots (with a
/// log line) and `Item::Block(Block::Air)` stacks are filtered to empty
/// slots too, so a hand-edited `minecraft:air` save never materializes a
/// ghost stack. Counts/durability go through `Inventory::from_saved`
/// (zero counts dropped, counts clamped to 64, tool durabilities clamped).
fn stack_to_saved(stack: Option<ItemStack>) -> Option<SavedStack> {
    stack.map(|s| SavedStack {
        block: s.item.canonical_name().to_string(),
        count: s.count,
        durability: s.durability,
    })
}

fn saved_to_stack(saved: Option<SavedStack>) -> Option<ItemStack> {
    saved.and_then(|s| {
        Item::from_canonical_name(&s.block).map(|item| {
            let mut st = ItemStack::new(item, s.count);
            if s.durability.is_some() {
                st.durability = s.durability;
            }
            st
        })
    })
}

fn inventory_from_saved(stacks: &[Option<SavedStack>]) -> Inventory {
    let converted: Vec<Option<(Item, u8, Option<u16>)>> = stacks
        .iter()
        .map(|stack| match stack {
            None => None,
            Some(saved) => match Item::from_canonical_name(&saved.block) {
                Some(Item::Block(Block::Air)) => None,
                Some(item) => Some((item, saved.count, saved.durability)),
                None => {
                    eprintln!(
                        "unknown saved item name {:?}; slot left empty",
                        saved.block
                    );
                    None
                }
            },
        })
        .collect();
    Inventory::from_saved(&converted)
}

/// Hotbar HUD tiles derived from inventory slots 0..9: `item.icon_tile()`
/// of the stack in each slot, or `None` for an empty slot.
fn hud_tiles(inventory: &Inventory) -> [Option<u16>; 9] {
    std::array::from_fn(|i| inventory.slots[i].map(|stack| stack.item.icon_tile()))
}

/// Effective survival break time in seconds for `block` while holding
/// `held` (`None` = empty hand): `ceil(hardness * divisor / speed)` ticks
/// at 20 ticks/s, where divisor is 30 when the held item is the correct
/// tool for the block OR the block needs no specific tool (every block
/// except Stone/Cobblestone), and 100 otherwise. Speed =
/// `tool_speed_for` of the held item (1 for non-tools / empty hand).
/// `None` for blocks with no hand break time (Air/Water/Bedrock).
fn effective_break_seconds(block: Block, held: Option<Item>) -> Option<f32> {
    effective_break_seconds_env(block, held, false, true)
}

/// Jar-audited mining (v0.27): divisor 100 unless the block needs no
/// specific tool or the held item is harvest-correct (tier gate lives
/// in `Item::is_correct_tool_for`); submerged mining Ã—0.2 speed and
/// airborne mining Ã·5 (`ddm` getDestroySpeed).
fn effective_break_seconds_env(
    block: Block,
    held: Option<Item>,
    submerged: bool,
    on_ground: bool,
) -> Option<f32> {
    block.break_seconds_hand()?;
    // requiresCorrectForDrops set for our block palette (jar `dzs`).
    let needs_tool = matches!(
        block,
        Block::Stone
            | Block::Cobblestone
            | Block::CoalOre
            | Block::IronOre
            | Block::CopperOre
            | Block::GoldOre
            | Block::RedstoneOre
            | Block::LapisOre
            | Block::DiamondOre
            | Block::EmeraldOre
            | Block::Sandstone
            | Block::StoneBricks
            | Block::Obsidian
            | Block::Furnace
            | Block::SnowyGrass
            | Block::Terracotta
            | Block::QuartzBlock
            | Block::PurpurBlock
            | Block::EndStone
            | Block::Deepslate
            | Block::Netherrack
            | Block::CobbleStairsNorth
            | Block::CobbleStairsSouth
            | Block::CobbleStairsWest
            | Block::CobbleStairsEast
            | Block::CobbleSlab
            | Block::CobbleSlabTop
            | Block::CobblestoneWall
    );
    let correct = held.is_some_and(|item| item.is_correct_tool_for(block));
    let divisor = if correct || !needs_tool { 30.0 } else { 100.0 };
    let mut speed = held.map_or(1, |item| item.tool_speed_for(block)).max(1) as f32;
    if submerged {
        speed *= 0.2;
    }
    if !on_ground {
        speed /= 5.0;
    }
    let ticks = (block.hardness() * divisor / speed).ceil();
    Some(ticks / 20.0)
}

/// One xorshift64* step: advances `state` and returns the mixed output.
/// A zero state is reseeded so the roll sequence never sticks at zero.
fn next_rng(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9e37_79b9_7f4a_7c15;
    }
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// XP granted for breaking an ore: only with the correct pickaxe (the
/// same oracle as `break_drops`, empty without it). Jar audit (v0.27):
/// iron/copper/gold ores drop NO xp on break (smelt-only in vanilla);
/// coal/redstone/lapis/diamond/emerald keep the documented fixed
/// table (exact UniformInt ranges still UNVERIFIED â€” lambdas not yet
/// extracted, so no invented ranges).
fn ore_break_xp(block: Block, held: Option<Item>) -> u32 {
    let xp = match block {
        Block::CoalOre => 1,
        Block::RedstoneOre => 2,
        Block::LapisOre => 2,
        Block::DiamondOre => 4,
        Block::EmeraldOre => 4,
        _ => 0,
    };
    if xp == 0 || break_drops(block, held).is_empty() {
        0
    } else {
        xp
    }
}

/// Deterministic 0.5% leaves-apple roll (5 in 1000) over `rng_state`.
fn roll_leaves_apple(rng_state: &mut u64) -> bool {
    next_rng(rng_state) % 1000 < 5
}

/// Eating one apple from the selected slot: refuses (false, nothing
/// consumed) when hunger is full, the selected slot is not an apple, or
/// the slot is empty. On success consumes exactly one apple via
/// `decrement_selected`, then `food = min(20, food + 4)` and
/// `saturation = min(food, saturation + 2.4)`.
fn try_eat(inventory: &mut Inventory, survival: &mut Survival) -> bool {
    if survival.food >= 20 {
        return false;
    }
    let Some(stack) = inventory.selected_stack() else {
        return false;
    };
    let Some((hunger, saturation)) = stack.item.food_value() else {
        return false;
    };
    if inventory.decrement_selected() != Some(stack.item) {
        return false;
    }
    survival.food = (survival.food + hunger).min(20);
    survival.saturation = (survival.saturation + saturation).min(survival.food as f32);
    true
}

/// --- Item entities (v0.11 T4): dropped items with gravity/landing,
/// pickup into the inventory, and the Q drop. Runtime-only state (never
/// saved, cleared on world switch); mobs (T3) spawn their drops through
/// [`App::spawn_dropped_item`] / [`App::spawn_dropped_stack`].

/// Pickup radius (blocks, centre-to-centre from the player's body centre
/// at feet + 0.9): an entity this close and at least
/// [`ITEM_PICKUP_MIN_AGE`] old stacks into the inventory.
const ITEM_PICKUP_RADIUS: f32 = 1.2;
/// Seconds a fresh drop is immune to pickup (so Q cannot instantly
/// re-collect the item it just tossed).
const ITEM_PICKUP_MIN_AGE: f32 = 0.5;
/// Entities despawn at this age (5 minutes, per plan).
const ITEM_DESPAWN_AGE: f32 = 300.0;
/// Below this Y an entity is void-despawned instead of falling forever.
const ITEM_VOID_Y: f32 = -10.0;
/// Gravity for item entities (same constant family as the player: 28).
const ITEM_GRAVITY: f32 = 28.0;
const ITEM_TERMINAL_VELOCITY: f32 = -40.0;
/// Resting centre height above the supporting block's top face, derived
/// in `render.rs` as max half-size (sprite 0.13) + bob amplitude (0.08)
/// + 0.01 epsilon = 0.22, so the render bob trough never clips a
/// resting item into the block below (`ITEM_MIN_REST_OFFSET` there is
/// the single source for the shape/bob constants this derives from).
const ITEM_REST_OFFSET: f32 = render::ITEM_MIN_REST_OFFSET;
/// Q toss: impulse along the look direction (blocks/s) plus a small
/// upward component so the drop arcs clear of the player's feet.
const ITEM_DROP_FORWARD_SPEED: f32 = 2.5;
const ITEM_DROP_UP_SPEED: f32 = 1.5;

/// One dropped item in the world. `pos` is the entity centre (rendering
/// adds the bob offset on top; physics rests at ground top +
/// [`ITEM_REST_OFFSET`]). `stack.count` is 1..=64 (tools always 1, with
/// their durability preserved).
#[derive(Clone, Debug, PartialEq)]
struct ItemEntity {
    stack: ItemStack,
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    on_ground: bool,
    /// LAN sync id (v0.32; 0 = local-only, e.g. test fixtures).
    id: u64,
}

/// Pushes an entity onto `items`, normalizing the stack first (tools
/// count 1 with durability filled when absent, other counts clamped to
/// 1..=64 with no durability). `Block(Air)` never spawns. Returns
/// whether an entity was pushed. This is the vec-level core behind the
/// App spawn APIs the mob task calls for drops.
fn push_item_entity(
    items: &mut Vec<ItemEntity>,
    mut stack: ItemStack,
    pos: [f32; 3],
    vel: [f32; 3],
) -> bool {
    if stack.item == Item::Block(Block::Air) {
        return false;
    }
    if stack.item.is_tool() {
        stack.count = 1;
        if stack.durability.is_none() {
            stack.durability = stack.item.max_durability();
        }
    } else {
        stack.count = stack.count.clamp(1, stack.item.max_stack());
        stack.durability = None;
    }
    items.push(ItemEntity {
        stack,
        pos,
        vel,
        age: 0.0,
        on_ground: false,
        id: 0,
    });
    true
}

/// Top face (world Y) of the highest solid block in the column at `pos`,
/// scanning down from the higher of the previous and new centre cells.
/// The swept start matters at terminal velocity: one step can travel
/// `MAX_DT Ã— 40 = 2.0` blocks, so scanning only from the new centre
/// cell would skip a 1-block-thick platform entirely (the previous
/// centre cell is still above its top). `None` when the swept column
/// has no solid block (open shaft / void).
fn item_ground_top(world: &World, pos: [f32; 3], prev_y: f32) -> Option<f32> {
    let bx = pos[0].floor() as i32;
    let bz = pos[2].floor() as i32;
    let start = (pos[1].floor() as i32)
        .max(prev_y.floor() as i32)
        .min(CHUNK_Y as i32 - 1);
    for y in (0..=start).rev() {
        if world.get_block(bx, y, bz).is_solid() {
            return Some(y as f32 + 1.0);
        }
    }
    None
}

/// Advances one entity by `dt` (clamped to the frame `MAX_DT`): gravity
/// when airborne, per-axis horizontal motion cancelled when the
/// destination centre cell is solid (no step-up, no wall clipping at
/// centre height), then landing/support from the swept column scan
/// (previousâ†’new centre cells â€” see [`item_ground_top`]). Grounded
/// entities lose horizontal speed exponentially.
fn step_item_entity(world: &World, e: &mut ItemEntity, dt: f32) {
    let dt = dt.clamp(0.0, MAX_DT);
    e.age += dt;
    // Unloaded column: hold position (age still advances toward the
    // despawn) instead of void-falling through missing terrain.
    let (ecx, ecz) = player_chunk(e.pos);
    if !world.loaded(ecx, ecz) {
        return;
    }
    if !e.on_ground {
        e.vel[1] = (e.vel[1] - ITEM_GRAVITY * dt).max(ITEM_TERMINAL_VELOCITY);
    }
    for axis in [0usize, 2usize] {
        if e.vel[axis] == 0.0 {
            continue;
        }
        let mut dest = e.pos;
        dest[axis] += e.vel[axis] * dt;
        let cell = [
            dest[0].floor() as i32,
            dest[1].floor() as i32,
            dest[2].floor() as i32,
        ];
        if world.get_block(cell[0], cell[1], cell[2]).is_solid() {
            e.vel[axis] = 0.0;
        } else {
            e.pos[axis] = dest[axis];
        }
    }
    let prev_y = e.pos[1];
    if !e.on_ground {
        e.pos[1] += e.vel[1] * dt;
    }
    match item_ground_top(world, e.pos, prev_y) {
        Some(top) => {
            let rest_y = top + ITEM_REST_OFFSET;
            if e.pos[1] <= rest_y {
                e.pos[1] = rest_y;
                e.vel[1] = 0.0;
                e.on_ground = true;
            } else if e.on_ground {
                // Support is no longer under the centre at this height
                // (block removed / stepped past an edge): start falling.
                e.on_ground = false;
            }
        }
        None => e.on_ground = false,
    }
    if e.on_ground {
        let damp = (-6.0 * dt).exp();
        e.vel[0] *= damp;
        e.vel[2] *= damp;
    }
}

/// Steps every entity, despawns at [`ITEM_DESPAWN_AGE`], then picks up
/// entities aged at least [`ITEM_PICKUP_MIN_AGE`] whose centre is within
/// [`ITEM_PICKUP_RADIUS`] of the player body centre (`player_pos` feet +
/// 0.9). Pickup reuses [`return_stack_to_inventory`] exactly: stackables
/// top up existing stacks to 64 then open empty slots (any leftover
/// stays on the ground with its reduced count), tools land whole with
/// their durability in the first empty slot.
fn update_item_entities(
    world: &World,
    items: &mut Vec<ItemEntity>,
    inventory: &mut Inventory,
    player_pos: [f32; 3],
    dt: f32,
) {
    let dt = dt.clamp(0.0, MAX_DT);
    for e in items.iter_mut() {
        step_item_entity(world, e, dt);
    }
    items.retain(|e| e.age < ITEM_DESPAWN_AGE && e.pos[1] >= ITEM_VOID_Y);
    merge_item_entities(items);
    let player_centre = [player_pos[0], player_pos[1] + 0.9, player_pos[2]];
    let radius_sq = ITEM_PICKUP_RADIUS * ITEM_PICKUP_RADIUS;
    let mut i = 0;
    while i < items.len() {
        let e = &items[i];
        let dx = e.pos[0] - player_centre[0];
        let dy = e.pos[1] - player_centre[1];
        let dz = e.pos[2] - player_centre[2];
        if e.age >= ITEM_PICKUP_MIN_AGE && dx * dx + dy * dy + dz * dz <= radius_sq {
            match return_stack_to_inventory(inventory, e.stack) {
                None => {
                    items.remove(i);
                    continue;
                }
                Some(leftover) => items[i].stack = leftover,
            }
        }
        i += 1;
    }
}

/// Small random pop velocity for a broken block's drops: a little sideways
/// scatter plus a slight upward toss (vanilla items pop out of the block).
fn drop_toss(rng: &mut u64) -> [f32; 3] {
    let r = mob_rand(rng);
    [
        ((r & 0xFF) as f32 / 255.0 - 0.5) * 0.2,
        0.2,
        (((r >> 8) & 0xFF) as f32 / 255.0 - 0.5) * 0.2,
    ]
}

/// Merges touching dropped stacks of the same stackable item (vanilla items
/// merge on contact), up to 64 per entity. Tools and durability-carrying
/// stacks never merge (each has its own wear).
fn merge_item_entities(items: &mut Vec<ItemEntity>) {
    let mut i = 0;
    while i < items.len() {
        let mut j = i + 1;
        while j < items.len() {
            let (item_i, dur_i, count_i, pos_i) = (
                items[i].stack.item,
                items[i].stack.durability,
                items[i].stack.count,
                items[i].pos,
            );
            let (item_j, dur_j, count_j, pos_j) = (
                items[j].stack.item,
                items[j].stack.durability,
                items[j].stack.count,
                items[j].pos,
            );
            let same = item_i == item_j
                && !item_i.is_tool()
                && dur_i.is_none()
                && dur_j.is_none();
            let close = (pos_i[0] - pos_j[0]).abs() < 0.5
                && (pos_i[1] - pos_j[1]).abs() < 0.5
                && (pos_i[2] - pos_j[2]).abs() < 0.5;
            if same && close && count_i < 64 {
                let moved = (64 - count_i).min(count_j);
                items[i].stack.count += moved;
                items[j].stack.count -= moved;
                if items[j].stack.count == 0 {
                    items.remove(j);
                    continue;
                }
            }
            j += 1;
        }
        i += 1;
    }
}

/// Throws one whole stack into the world in front of the player: the
/// shared spawn math of every drop path (Q, outside-click, container
/// close overflow). `pos` is half a block past the eye along the look
/// direction, with [`ITEM_DROP_FORWARD_SPEED`] plus the small upward
/// toss. Durability survives via [`push_item_entity`].
fn throw_stack(stack: ItemStack, player: &Player, items: &mut Vec<ItemEntity>) -> bool {
    let look = player.look_dir();
    let eye = player.eye_pos();
    let pos = [
        eye[0] + look[0] * 0.5,
        eye[1] + look[1] * 0.5,
        eye[2] + look[2] * 0.5,
    ];
    let vel = [
        look[0] * ITEM_DROP_FORWARD_SPEED,
        look[1] * ITEM_DROP_FORWARD_SPEED + ITEM_DROP_UP_SPEED,
        look[2] * ITEM_DROP_FORWARD_SPEED,
    ];
    push_item_entity(items, stack, pos, vel)
}

/// Q drop: takes one unit from the selected hotbar slot (a tool leaves
/// whole with its durability via `take_selected`; anything else goes
/// through `decrement_selected`) and spawns it half a block ahead of the
/// eye with [`ITEM_DROP_FORWARD_SPEED`] along the look direction plus a
/// small upward toss. Both survival and creative drop this way (the
/// stack always loses the unit â€” documented simplification for 0.11).
/// Returns false (spawning nothing) on an empty/Air selected slot.
fn drop_selected_item(
    inventory: &mut Inventory,
    player: &Player,
    items: &mut Vec<ItemEntity>,
) -> bool {
    let Some(stack) = inventory.selected_stack() else {
        return false;
    };
    if stack.item == Item::Block(Block::Air) || stack.count == 0 {
        return false;
    }
    let dropped = if stack.item.is_tool() {
        match inventory.take_selected() {
            Some(stack) => stack,
            None => return false,
        }
    } else {
        match inventory.decrement_selected() {
            Some(item) => ItemStack::new(item, 1),
            None => return false,
        }
    };
    throw_stack(dropped, player, items)
}

// ---- v0.11 T8: minimal particles ----

/// Tiny billboard particle. Art is placeholder: no particle textures exist
/// in the pack map yet, so each kind samples an existing atlas tile
/// (documented per kind) and fades by shrinking shade.
#[derive(Clone, Copy, Debug)]
struct Particle {
    kind: ParticleKind,
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    /// Atlas tile override (block debris / crumbs); `None` = kind default.
    tile: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParticleKind {
    /// Red hearts when a mob is fed (redstone tile stands in for art).
    Heart,
    /// Grey poof when a mob dies/despawns (stone tile).
    Poof,
    /// Block debris / crumbs: always carries an explicit tile.
    BlockDebris,
    /// Rising flame wisp (lit candles, torches).
    Flame,
    /// Slow-rising smoke (lit furnace).
    Smoke,
    /// Underwater bubble drifting up from the player's head.
    Bubble,
    /// Water-entry splash droplets.
    Splash,
}

const PARTICLE_GRAVITY: f32 = 9.0;
/// Atlas tile sampled per kind until real particle textures exist.
fn particle_tile(kind: ParticleKind) -> u16 {
    match kind {
        ParticleKind::Heart => 40, // redstone item icon (red)
        ParticleKind::Poof => 3,   // stone (grey)
        ParticleKind::BlockDebris => 3, // explicit tile always set
        ParticleKind::Flame => 59, // glowstone (warm orange)
        ParticleKind::Smoke => 3,  // stone grey
        ParticleKind::Bubble => 10, // water still (pale blue)
        ParticleKind::Splash => 10, // water still
    }
}

fn spawn_particle(particles: &mut Vec<Particle>, kind: ParticleKind, pos: [f32; 3], seed: u64) {
    // Deterministic scatter from the mob position + a counter-ish seed.
    let r = |n: u64, m: f32| -> f32 {
        ((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(n as u32) >> 33) as f32
            / (u32::MAX >> 1) as f32)
            * m
            - m * 0.5
    };
    particles.push(Particle {
        kind,
        pos,
        vel: [r(0, 1.2), 1.6 + r(1, 0.6), r(2, 1.2)],
        age: 0.0,
        life: 0.7,
        tile: None,
    });
}

/// Particle with explicit velocity/life/tile (block debris, crumbs, dust).
fn spawn_particle_ex(
    particles: &mut Vec<Particle>,
    kind: ParticleKind,
    pos: [f32; 3],
    vel: [f32; 3],
    life: f32,
    tile: Option<u16>,
) {
    particles.push(Particle {
        kind,
        pos,
        vel,
        age: 0.0,
        life,
        tile,
    });
}

/// Vanilla block-break burst: debris in the broken block's own face
/// textures, scattering outward from the block centre.
fn spawn_block_break_particles(
    particles: &mut Vec<Particle>,
    block: Block,
    centre: [f32; 3],
    seed: u64,
) {
    let faces = [
        Face::Top,
        Face::Bottom,
        Face::North,
        Face::South,
        Face::East,
        Face::West,
    ];
    for i in 0..24u64 {
        let mut st = seed.wrapping_add(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let v = mob_rand(&mut st);
        let vel = [
            (((v & 0xFF) as f32 / 255.0) - 0.5) * 4.0,
            (((v >> 8) & 0xFF) as f32 / 255.0) * 3.0 + 0.5,
            ((((v >> 16) & 0xFF) as f32 / 255.0) - 0.5) * 4.0,
        ];
        let pos = [
            centre[0] + (((v >> 24) & 0xFF) as f32 / 255.0 - 0.5) * 0.6,
            centre[1] + (((v >> 5) & 0xFF) as f32 / 255.0 - 0.5) * 0.6,
            centre[2] + (((v >> 13) & 0xFF) as f32 / 255.0 - 0.5) * 0.6,
        ];
        spawn_particle_ex(
            particles,
            ParticleKind::BlockDebris,
            pos,
            vel,
            0.7,
            Some(block.tile(faces[(i % 6) as usize])),
            );
    }
}

fn update_particles(particles: &mut Vec<Particle>, dt: f32) {
    for p in particles.iter_mut() {
        p.age += dt;
        // Per-kind motion (vanilla families): debris/poof fall, splash
        // falls slower, flames and smoke rise, bubbles rise to a cap.
        match p.kind {
            ParticleKind::Flame => {
                p.vel[1] += 2.5 * dt;
                let drag = (1.0 - 1.5 * dt).max(0.0);
                p.vel[0] *= drag;
                p.vel[2] *= drag;
            }
            ParticleKind::Smoke => {
                p.vel[1] = (p.vel[1] + 0.6 * dt).min(0.9);
                let drag = (1.0 - 0.8 * dt).max(0.0);
                p.vel[0] *= drag;
                p.vel[2] *= drag;
            }
            ParticleKind::Bubble => {
                p.vel[1] += (1.6 - p.vel[1]) * dt * 5.0;
            }
            ParticleKind::Splash => {
                p.vel[1] -= PARTICLE_GRAVITY * 0.6 * dt;
            }
            ParticleKind::Heart | ParticleKind::Poof | ParticleKind::BlockDebris => {
                p.vel[1] -= PARTICLE_GRAVITY * dt;
            }
        }
        for a in 0..3 {
            p.pos[a] += p.vel[a] * dt;
        }
    }
    particles.retain(|p| p.age < p.life);
}

/// Appends camera-facing quads for every live particle to the transparent
///
/// atlas vertex list (same pipeline as flat item sprites).
fn append_particle_vertices(
    particles: &[Particle],
    right: [f32; 3],
    up: [f32; 3],
    out: &mut Vec<voxel_skeleton::mesher::Vertex>,
) {
    for p in particles {
        let fade = (1.0 - p.age / p.life).clamp(0.0, 1.0);
        // Smoke grows as it ages (vanilla smoke), flames stay small.
        let size = match p.kind {
            ParticleKind::Smoke => 0.09 * (0.6 + 1.6 * (p.age / p.life).clamp(0.0, 1.0)),
            ParticleKind::Flame => 0.07 * (0.4 + 0.6 * fade),
            ParticleKind::Bubble => 0.06,
            _ => 0.09 * (0.5 + 0.5 * fade),
        };
        let (u0, v0, u1, v1) =
            voxel_skeleton::texture::atlas_uv(p.tile.unwrap_or_else(|| particle_tile(p.kind)));
        let corner = |sx: f32, sy: f32| -> [f32; 3] {
            [
                p.pos[0] + right[0] * sx * size + up[0] * sy * size,
                p.pos[1] + right[1] * sx * size + up[1] * sy * size,
                p.pos[2] + right[2] * sx * size + up[2] * sy * size,
            ]
        };
        let v = |pos: [f32; 3], uv: [f32; 2]| voxel_skeleton::mesher::Vertex {
            pos,
            uv,
            shade: fade,
            light: [1.0, 1.0],
        };
        let tl = v(corner(-1.0, 1.0), [u0, v0]);
        let tr = v(corner(1.0, 1.0), [u1, v0]);
        let br = v(corner(1.0, -1.0), [u1, v1]);
        let bl = v(corner(-1.0, -1.0), [u0, v1]);
        out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
    }
}

// ---- v0.11 T3: passive mobs ----

/// Runtime passive mob. Never saved: mobs die with the world (the slice's
/// documented runtime-only rule), and the save format does not change.
#[derive(Clone, Debug)]
struct Mob {
    /// LAN sync id (host-assigned; 0 = local-only/test fixture).
    id: u64,
    kind: EntityKind,
    /// Feet position in world blocks.
    pos: [f32; 3],
    /// Physics velocity in blocks/tick (vanilla `deltaMovement` units:
    /// horizontal post-friction, vertical post-gravity).
    vel: [f32; 3],
    /// Body yaw in degrees (player convention: 0 faces +Z/south).
    yaw: f32,
    target_yaw: f32,
    state: MobState,
    state_timer: f32,
    health: f32,
    hurt_timer: f32,
    /// Counts down while dying (lying pose); the mob is removed at 0.
    death_timer: f32,
    age: f32,
    /// Walk-animation position/speed (research Â§1 `WalkAnimationState`).
    anim_pos: f32,
    anim_speed: f32,
    flap: f32,
    flap_speed: f32,
    /// Chicken `flapping` integrator (jar `Chicken.cA`): reset to 1
    /// while airborne, decays Ã—0.9/tick; drives the flap phase rate.
    flapping: f32,
    /// Sheep graze countdown 0..=40 (research Â§4).
    graze_tick: f32,
    on_ground: bool,
    /// Leftover fraction of a physics tick carried between frames (the
    /// 20 Hz fixed-tick accumulator, same model as the player).
    tick_accumulator: f32,
    /// Hostile melee cooldown in seconds (0 = ready to hit).
    attack_cooldown: f32,
    /// Vanilla invulnerability window (seconds; 1.0 = 20 ticks) with
    /// excess-only damage while >0.5 remains â€” mirrors Survival.
    invuln_time: f32,
    last_hurt: f32,
    /// Attack-swing countdown in seconds (0.3s = 6 ticks, jar DEFAULT
    /// WHACK duration); drives AnimState.swing for zombie/skeleton dips.
    swing_timer: f32,
    /// Slime/magma-cube size (4/2/1; 1 for every other species).
    /// Drives hitbox dims and the split on death.
    size: u8,
    /// Generic per-species effect accumulator (witch regeneration).
    effect_timer: f32,
    /// Debug hold (VOXEL_SUMMON captures): physics tick is a no-op so
    /// the mob hovers in place for screenshots. Always false in play.
    hold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MobState {
    Idle,
    Wander,
    Graze,
    Flee,
    Follow,
    Chase,
    Fuse,
}

const MOB_CAP: usize = 12;
const MOB_SPAWN_RING_MIN: f32 = 20.0;
const MOB_SPAWN_RING_MAX: f32 = 40.0;
const MOB_DESPAWN_DIST: f32 = 64.0;
/// Vanilla `maxHurtTime` = 10 ticks = 0.5 s (1.21.11 jar research).
const MOB_HURT_TIME: f32 = 0.5;
/// Player status effects (v1.0.0-alpha.3): poison (floor at 1 hp,
/// 1 dmg per 0.5s), wither (1 dmg/s, lethal) and slowness
/// (Ã—0.85^level movement). Timers are seconds remaining; application
/// refreshes to the longer duration (slowness keeps the higher level).
#[derive(Clone, Copy, Debug, Default)]
struct PlayerEffects {
    poison: f32,
    wither: f32,
    slowness: f32,
    slowness_level: u8,
    poison_acc: f32,
    wither_acc: f32,
}

impl PlayerEffects {
    fn apply_poison(&mut self, secs: f32) {
        self.poison = self.poison.max(secs);
    }
    fn apply_wither(&mut self, secs: f32) {
        self.wither = self.wither.max(secs);
    }
    fn apply_slowness(&mut self, secs: f32, level: u8) {
        if secs >= self.slowness {
            self.slowness = secs;
            self.slowness_level = level;
        } else if level > self.slowness_level {
            self.slowness_level = level;
        }
    }
    /// Movement multiplier for the player physics tick.
    fn speed_factor(&self) -> f32 {
        if self.slowness > 0.0 {
            0.85f32.powi(self.slowness_level as i32)
        } else {
            1.0
        }
    }
    /// Advances timers and returns damage to deal this frame
    /// (poison never drops the player below 1 hp, given `health`).
    fn tick(&mut self, dt: f32, health: f32) -> f32 {
        let mut dmg = 0.0f32;
        let mut hp = health;
        if self.poison > 0.0 {
            self.poison -= dt;
            self.poison_acc += dt;
            while self.poison_acc >= 0.5 && self.poison > -0.5 {
                self.poison_acc -= 0.5;
                if hp > 1.0 {
                    dmg += 1.0;
                    hp -= 1.0;
                }
            }
            if self.poison <= 0.0 {
                self.poison = 0.0;
                self.poison_acc = 0.0;
            }
        }
        if self.wither > 0.0 {
            self.wither -= dt;
            self.wither_acc += dt;
            while self.wither_acc >= 1.0 && self.wither > -1.0 {
                self.wither_acc -= 1.0;
                dmg += 1.0;
                hp -= 1.0;
            }
            if self.wither <= 0.0 {
                self.wither = 0.0;
                self.wither_acc = 0.0;
            }
        }
        if self.slowness > 0.0 {
            self.slowness = (self.slowness - dt).max(0.0);
            if self.slowness <= 0.0 {
                self.slowness_level = 0;
            }
        }
        dmg
    }
}

/// Vanilla melee knockback strength (blocks/tick), decoded from the
/// 1.21.11 jar: `hurtServer` passes `0.4f` (plus attacker
/// attack-knockback, 0 here; resistance 0 for passive mobs), and
/// `LivingEntity.knockback` applies it horizontally Ã—0.5 (the `ldc 2.0`
/// divide) with the vertical result capped at 0.4 when grounded
/// (`Math.min(0.4, â€¦)`). Effective first hit: +0.2 horizontal, vyâ†’0.4.
const MOB_KNOCKBACK: f32 = 0.4;
const MOB_KNOCKBACK_UP: f32 = 0.4;
/// Marker written in the block-light channel of hurt entities: the cutout
/// fragment shader mixes toward the vanilla damage red by `-light.y`
/// (a real level is 0..=1, negative here). The value is
/// `-(hurt_timer / MOB_HURT_TIME)`, so the flash decays over 0.5 s like
/// the Java overlay instead of snapping off.
/// Death tip-over/removal window in seconds. Jar: `LivingEntity`
/// DEATH_DURATION is 20 ticks (removal at deathTime>=20) and the
/// renderer tip reaches 90Â° at deathTimeâ‰ˆ13.5 ticks (see the tilt site).
const MOB_DEATH_TIME: f32 = 1.0;
const MOB_REACH: f32 = 3.5;
/// Vanilla runs 20 ticks per second; the walk-animation state advances
/// per tick, so frame dt is scaled by this for `anim_pos`.
const MOB_TICK_HZ: f32 = 20.0;

// --- Fixed-tick mob physics (Minecraft Java constants, blocks & ticks) ---
/// One physics tick; mobs run on the player's 20 Hz clock.
const MOB_TICK: f32 = 1.0 / MOB_TICK_HZ;
/// Spiral-of-death guard: one frame never runs more than this many ticks
/// (same cap as the player accumulator).
const MOB_MAX_TICKS_PER_UPDATE: u32 = 5;
const MOB_MAX_FRAME_DT: f32 = MOB_TICK * MOB_MAX_TICKS_PER_UPDATE as f32;
/// Float slack so an accumulated remainder like 0.049999997 still fires.
const MOB_TICK_EPSILON: f32 = 1e-6;
/// Vanilla gravity 0.08 blocks/tick^2, then vertical drag 0.98; drag alone
/// caps the fall at 3.92 blocks/tick (no hard terminal clamp).
const MOB_GRAVITY_PER_TICK: f32 = 0.08;
const MOB_VERTICAL_DRAG: f32 = 0.98;
/// Vanilla jump impulse: apex 1.2522 blocks, enough to clear one block.
const MOB_JUMP_VELOCITY: f32 = 0.42;
/// Ground friction = slipperiness 0.6 * air 0.91; air friction is 0.91.
const MOB_GROUND_FRICTION: f32 = 0.6 * 0.91;
const MOB_AIR_FRICTION: f32 = 0.91;
/// Steady-state horizontal speed per state in blocks/tick (vanilla-ish
/// passive walk ~0.2; follow and flee scale up).
const MOB_WALK_PER_TICK: f32 = 0.2;
const MOB_FOLLOW_PER_TICK: f32 = 0.24;
const MOB_FLEE_PER_TICK: f32 = 0.3;
/// AABB inset so a face clamped exactly onto a cell boundary does not
/// re-collide on the next axis pass (`mob_cell_blocked` uses the same 1 mm).
const MOB_COLLIDE_EPS: f32 = 1e-3;

/// Advances a `WalkAnimationState`-style `(position, speed)` pair by one
/// frame from the entity's horizontal displacement `moved` (blocks):
/// `target = min(blocks_per_tick * 4, 1)`, speed approaches it with the
/// 0.4-per-tick blend, position integrates speed at 20 ticks/s
/// (research Â§1). Shared by the mobs and the third-person player.
fn step_walk_anim(anim_pos: &mut f32, anim_speed: &mut f32, moved: f32, dt: f32) {
    let dt = dt.clamp(0.0, MAX_DT);
    let lerp = 1.0 - 0.6f32.powf(dt * MOB_TICK_HZ); // 0.4/tick approach
    let target = (moved / dt.max(1e-6) / MOB_TICK_HZ * 4.0).min(1.0);
    *anim_speed += (target - *anim_speed) * lerp;
    *anim_pos += *anim_speed * dt * MOB_TICK_HZ;
}
/// Render distance cap on the CPU software rasterizer (WARP): the CPU
/// pays for every mesh upload and draw, and fewer loaded chunks is also
/// the biggest RAM saving on an 8 GB machine.
const SOFTWARE_RENDER_DISTANCE: i32 = 4;

/// Internal render scale on the software rasterizer: half resolution is
/// a quarter of the fragment work (the blit upscales it).
const SOFTWARE_RENDER_SCALE: f32 = 0.5;

/// True when the adapter that actually built the renderer is the CPU
/// software rasterizer (set once at renderer creation).
static SOFTWARE_ADAPTER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn software_adapter() -> bool {
    SOFTWARE_ADAPTER.load(std::sync::atomic::Ordering::Relaxed)
}

/// Render distance after the software-adapter cap.
fn effective_render_distance(requested: i32) -> i32 {
    if software_adapter() {
        requested.min(SOFTWARE_RENDER_DISTANCE)
    } else {
        requested
    }
}

/// Graphics profile after the software-adapter cap: the CPU rasterizer
/// stays on the fast path (no fabulous transparency, no clouds).
fn effective_graphics(fabulous: bool, clouds: bool) -> (bool, bool) {
    if software_adapter() {
        (false, false)
    } else {
        (fabulous, clouds)
    }
}

/// Spawn attempt cadence in seconds.
const MOB_SPAWN_PERIOD: f32 = 2.0;
/// Sky-light floor for passive spawns (vanilla hostile-free surface).
const MOB_SPAWN_MIN_LIGHT: u8 = 7;

/// Feet-to-top collision height per species (vanilla hitbox heights,
/// rounded to the modelled proportions).
fn mob_height(kind: EntityKind) -> f32 {
    match kind {
        EntityKind::Pig => 0.9,
        EntityKind::Cow => 1.4,
        EntityKind::Sheep => 1.3,
        EntityKind::Chicken => 0.7,
        EntityKind::PlayerWide => 1.8,
        EntityKind::Wolf => 0.85,
        EntityKind::Villager => 1.95,
        EntityKind::IronGolem => 2.7,
        EntityKind::Fox => 0.7,
        EntityKind::Rabbit => 0.5,
        EntityKind::Bat => 0.9,
        EntityKind::Bee => 0.6,
        EntityKind::Squid => 0.8,
        EntityKind::PolarBear => 1.4,
        EntityKind::Goat => 1.3,
        EntityKind::Parrot => 0.9,
        EntityKind::Turtle => 0.4,
        EntityKind::Dolphin => 0.6,
        EntityKind::Zombie => 1.95,
        EntityKind::Skeleton => 1.99,
        EntityKind::Creeper => 1.7,
        EntityKind::Spider => 0.9,
        EntityKind::Husk | EntityKind::Drowned => 1.95,
        EntityKind::Stray | EntityKind::Bogged => 1.99,
        EntityKind::WitherSkeleton => 2.4,
        EntityKind::CaveSpider => 0.7,
        EntityKind::Enderman => 2.9,
        EntityKind::Witch | EntityKind::Pillager | EntityKind::Vindicator | EntityKind::Evoker => {
            1.95
        }
        EntityKind::Slime | EntityKind::MagmaCube => 2.04,
        EntityKind::Phantom => 0.5,
        EntityKind::Warden => 2.9,
    }
}

/// Light-sample cell for a rendered entity: the cell containing its BODY
/// CENTRE, `pos + height/2` floored, not its feet cell. Feet rest on a
/// block top, so `floor(pos.y)` can land in the solid block under the
/// entity (dark) whenever physics settles the feet a hair below the
/// surface â€” the F4b "mobs render dark" bug. The centre is always in the
/// air the entity occupies. `height` is feet-to-top (see `mob_height`);
/// the X/Z column stays the entity's own.
fn entity_light_cell(pos: [f32; 3], height: f32) -> [i32; 3] {
    [
        pos[0].floor() as i32,
        (pos[1] + height * 0.5).floor() as i32,
        pos[2].floor() as i32,
    ]
}

fn mob_half_width(kind: EntityKind) -> f32 {
    match kind {
        EntityKind::Chicken => 0.2,
        EntityKind::Spider => 0.7,
        EntityKind::CaveSpider => 0.35,
        EntityKind::Slime | EntityKind::MagmaCube => 1.0,
        EntityKind::Phantom => 0.9,
        EntityKind::Enderman => 0.35,
        _ => 0.45,
    }
}

/// Spawn size for slime-family mobs (vanilla surface spawns are size 4);
/// 1 for everything else.
fn mob_default_size(kind: EntityKind) -> u8 {
    match kind {
        EntityKind::Slime | EntityKind::MagmaCube => 4,
        _ => 1,
    }
}

/// Size-aware (height, half_width): slime/magma cube hitboxes scale
/// with `size` (0.51 blocks per size step, vanilla proportions).
fn mob_dims(kind: EntityKind, size: u8) -> (f32, f32) {
    match kind {
        EntityKind::Slime | EntityKind::MagmaCube => {
            let s = size.max(1) as f32;
            (0.51 * s, 0.255 * s)
        }
        _ => (mob_height(kind), mob_half_width(kind)),
    }
}

fn mob_max_health(kind: EntityKind) -> f32 {
    match kind {
        EntityKind::Pig | EntityKind::Cow => 10.0,
        EntityKind::Sheep => 8.0,
        EntityKind::Chicken => 4.0,
        EntityKind::PlayerWide => 20.0,
        EntityKind::Zombie | EntityKind::Skeleton | EntityKind::Creeper => 20.0,
        EntityKind::Spider => 16.0,
        EntityKind::Husk | EntityKind::Drowned | EntityKind::Stray | EntityKind::Bogged
        | EntityKind::WitherSkeleton => 20.0,
        EntityKind::CaveSpider => 12.0,
        EntityKind::Enderman => 40.0,
        EntityKind::Witch => 26.0,
        EntityKind::Pillager | EntityKind::Vindicator | EntityKind::Evoker => 24.0,
        EntityKind::Slime | EntityKind::MagmaCube => 16.0,
        EntityKind::Phantom => 10.0,
        EntityKind::Warden => 500.0,
        EntityKind::Wolf => 8.0,
        EntityKind::Villager => 20.0,
        EntityKind::IronGolem => 100.0,
        EntityKind::Fox => 10.0,
        EntityKind::Rabbit => 3.0,
        EntityKind::Bat => 6.0,
        EntityKind::Bee => 10.0,
        EntityKind::Squid => 10.0,
        EntityKind::PolarBear => 30.0,
        EntityKind::Goat => 10.0,
        EntityKind::Parrot => 6.0,
        EntityKind::Turtle => 30.0,
        EntityKind::Dolphin => 10.0,
    }
}

/// Species that spawn in a biome (simplified vanilla spawn table: only the
/// modelled passives; snowy plains/desert/ocean spawn rabbit/polar bear in
/// vanilla, not modelled here, so they stay empty and documented).
fn mob_spawn_kinds(biome: Biome) -> &'static [EntityKind] {
    match biome {
        Biome::Plains | Biome::Forest | Biome::Taiga => &[
            EntityKind::Pig,
            EntityKind::Cow,
            EntityKind::Sheep,
            EntityKind::Chicken,
        ],
        Biome::Jungle => &[EntityKind::Chicken],
        Biome::SnowyPlains | Biome::Desert | Biome::Ocean => &[],
    }
}

/// xorshift64* step (same family as the leaves roll rng).
fn mob_rand(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Uniform f32 in `0..1`.
fn mob_rand_f32(state: &mut u64) -> f32 {
    (mob_rand(state) >> 40) as f32 / (1u64 << 24) as f32
}

/// XP for killing a mob: chicken 1+nextInt(3) (jar: Animal reward),
/// pig/cow/sheep 1..=3 from the roll; hostiles 5.
fn mob_xp(kind: EntityKind, roll: u64) -> u32 {
    if kind.is_hostile() {
        return 5;
    }
    match kind {
        EntityKind::Chicken => 1 + (roll % 3) as u32,
        _ => 1 + (roll % 3) as u32,
    }
}

/// Drops on death (`(item, count)` stacks spawned as one entity each);
/// zero counts are filtered. Vanilla ranges, simplified rolls.
fn mob_drops(kind: EntityKind, roll: u64) -> Vec<(Item, u8)> {
    let at = |shift: u32, n: u64| ((roll >> shift) % n) as u8;
    let nz = |v: Vec<(Item, u8)>| v.into_iter().filter(|(_, c)| *c > 0).collect();
    match kind {
        EntityKind::Pig => vec![(Item::RawPorkchop, 1 + at(0, 3))],
        EntityKind::Cow => nz(vec![
            (Item::RawBeef, 1 + at(0, 3)),
            (Item::Leather, at(8, 3)),
        ]),
        EntityKind::Sheep => vec![
            (Item::RawMutton, 1 + at(0, 2)),
            (Item::Block(Block::WhiteWool), 1),
        ],
        EntityKind::Chicken => vec![
            (Item::RawChicken, 1),
            (Item::Feather, 1 + at(0, 2)),
        ],
        EntityKind::Zombie => nz(vec![(Item::RottenFlesh, at(0, 3))]),
        EntityKind::Skeleton => nz(vec![
            (Item::Bone, at(0, 3)),
            (Item::Arrow, at(8, 3)),
        ]),
        EntityKind::Creeper => nz(vec![(Item::Gunpowder, at(0, 3))]),
        EntityKind::Spider => nz(vec![(Item::StringItem, at(0, 3))]),
        EntityKind::Husk => nz(vec![(Item::RottenFlesh, at(0, 3))]),
        EntityKind::Drowned => nz(vec![
            (Item::RottenFlesh, at(0, 3)),
            (Item::CopperIngot, at(8, 2)),
        ]),
        EntityKind::Stray | EntityKind::Bogged => nz(vec![
            (Item::Bone, at(0, 3)),
            (Item::Arrow, at(8, 3)),
        ]),
        EntityKind::WitherSkeleton => nz(vec![
            (Item::Bone, at(0, 3)),
            (Item::Coal, at(8, 2)),
        ]),
        EntityKind::CaveSpider => nz(vec![
            (Item::StringItem, at(0, 3)),
            (Item::SpiderEye, if at(8, 3) == 0 { 1 } else { 0 }),
        ]),
        EntityKind::Enderman => nz(vec![(Item::EnderPearl, at(0, 2))]),
        EntityKind::Witch => nz(vec![
            (Item::Gunpowder, at(0, 2)),
            (Item::SpiderEye, if at(8, 3) == 0 { 1 } else { 0 }),
            (Item::Stick, at(16, 3)),
        ]),
        EntityKind::Pillager => nz(vec![
            (Item::Arrow, at(0, 3)),
            (Item::Emerald, if at(8, 3) == 0 { 1 } else { 0 }),
        ]),
        EntityKind::Vindicator => nz(vec![
            (Item::IronAxe, 1),
            (Item::Emerald, if at(0, 3) == 0 { 1 } else { 0 }),
        ]),
        EntityKind::Evoker => nz(vec![(Item::Emerald, at(0, 2))]),
        EntityKind::Slime => nz(vec![(Item::SlimeBall, at(0, 3))]),
        EntityKind::MagmaCube => Vec::new(), // magma cream lands with the Nether
        EntityKind::Phantom => nz(vec![(Item::PhantomMembrane, at(0, 2))]),
        EntityKind::Warden => Vec::new(), // sculk catalyst lands with deep dark
        EntityKind::Villager => Vec::new(),
        EntityKind::IronGolem => nz(vec![(Item::IronIngot, 3 + at(0, 3))]),
        EntityKind::PlayerWide
        | EntityKind::Wolf
        | EntityKind::Fox
        | EntityKind::Rabbit
        | EntityKind::Bat
        | EntityKind::Bee
        | EntityKind::Squid
        | EntityKind::PolarBear
        | EntityKind::Goat => Vec::new(),
        EntityKind::Parrot => nz(vec![(Item::Feather, 1 + at(0, 2))]),
        EntityKind::Turtle | EntityKind::Dolphin => Vec::new(),
    }
}

/// Top solid block's upper Y (the feet level) under `(x, z)`, scanning down
/// from `max_y`; `None` when no solid block is loaded in that column.
fn mob_ground_top(world: &World, x: f32, z: f32, max_y: i32) -> Option<f32> {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let top = max_y.min(CHUNK_Y as i32 - 1);
    for y in (0..=top).rev() {
        if world.get_block(bx, y, bz).is_solid() {
            return Some((y + 1) as f32);
        }
    }
    None
}

/// True when the mob's AABB (feet `pos`, species height/width) overlaps a
/// solid cell at that position.
fn mob_cell_blocked(world: &World, kind: EntityKind, size: u8, pos: [f32; 3]) -> bool {
    let (h, hw) = mob_dims(kind, size);
    let y0 = pos[1].floor() as i32;
    let y1 = (pos[1] + h - 0.001).floor() as i32;
    let xs = [pos[0] - hw + 0.001, pos[0] + hw - 0.001];
    let zs = [pos[2] - hw + 0.001, pos[2] + hw - 0.001];
    for y in y0..=y1 {
        for &sx in &xs {
            for &sz in &zs {
                if world
                    .get_block(sx.floor() as i32, y, sz.floor() as i32)
                    .is_solid()
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Solid cells strictly overlapped by a mob AABB (`pos` is the feet
/// centre, species width/height) - the collision twin of
/// [`mob_cell_blocked`], inset so a clamped face counts as touching.
fn mob_solid_colliders(world: &World, kind: EntityKind, size: u8, pos: [f32; 3]) -> Vec<[i32; 3]> {
    let (h, hw) = mob_dims(kind, size);
    let min = [
        pos[0] - hw + MOB_COLLIDE_EPS,
        pos[1],
        pos[2] - hw + MOB_COLLIDE_EPS,
    ];
    let max = [
        pos[0] + hw - MOB_COLLIDE_EPS,
        pos[1] + h - MOB_COLLIDE_EPS,
        pos[2] + hw - MOB_COLLIDE_EPS,
    ];
    let lo = [
        min[0].floor() as i32,
        min[1].floor() as i32,
        min[2].floor() as i32,
    ];
    let hi = [
        max[0].floor() as i32,
        max[1].floor() as i32,
        max[2].floor() as i32,
    ];
    let mut cells = Vec::new();
    for cx in lo[0]..=hi[0] {
        for cy in lo[1]..=hi[1] {
            for cz in lo[2]..=hi[2] {
                let cell_min = [cx as f32, cy as f32, cz as f32];
                let cell_max = [cell_min[0] + 1.0, cell_min[1] + 1.0, cell_min[2] + 1.0];
                let overlaps = min[0] < cell_max[0]
                    && max[0] > cell_min[0]
                    && min[1] < cell_max[1]
                    && max[1] > cell_min[1]
                    && min[2] < cell_max[2]
                    && max[2] > cell_min[2];
                if overlaps && world.get_block(cx, cy, cz).is_solid() {
                    cells.push([cx, cy, cz]);
                }
            }
        }
    }
    cells
}

/// Move the mob one axis by `vel[axis]` (blocks this tick), snap out of any
/// solid cell the AABB entered and cancel that axis' velocity only. Returns
/// true when a solid cell clamped the movement (the jump trigger).
fn mob_move_axis(world: &World, mob: &mut Mob, axis: usize) -> bool {
    mob.pos[axis] += mob.vel[axis];
    if mob.vel[axis] == 0.0 {
        return false;
    }
    let colliders = mob_solid_colliders(world, mob.kind, mob.size, mob.pos);
    if colliders.is_empty() {
        return false;
    }
    let (h, hw) = mob_dims(mob.kind, mob.size);
    if mob.vel[axis] > 0.0 {
        let boundary = colliders
            .iter()
            .map(|c| c[axis] as f32)
            .fold(f32::INFINITY, f32::min);
        mob.pos[axis] = if axis == 1 { boundary - h } else { boundary - hw };
    } else {
        let boundary = colliders
            .iter()
            .map(|c| c[axis] as f32 + 1.0)
            .fold(f32::NEG_INFINITY, f32::max);
        mob.pos[axis] = if axis == 1 { boundary } else { boundary + hw };
        if axis == 1 {
            mob.on_ground = true;
        }
    }
    mob.vel[axis] = 0.0;
    true
}

/// One 1/20 s physics tick with the vanilla constants: horizontal
/// acceleration from the AI state, axis-separated AABB moves, a jump when
/// grounded and blocked, then gravity/drag after the move (the ordering
/// that keeps the 0.42 jump apex at 1.2522 blocks - same as the player).
fn mob_tick(world: &World, mob: &mut Mob) {
    if mob.hold {
        mob.vel = [0.0, 0.0, 0.0];
        mob.on_ground = true;
        return;
    }
    let speed = match mob.state {
        MobState::Wander => MOB_WALK_PER_TICK,
        MobState::Follow => MOB_FOLLOW_PER_TICK,
        MobState::Flee => MOB_FLEE_PER_TICK,
        // Vanilla ground speeds: zombie ~2.3 m/s, skeleton ~2.5 m/s,
        // spider ~3 m/s; creepers freeze while the fuse burns.
        MobState::Chase => match mob.kind {
            EntityKind::Skeleton | EntityKind::Stray | EntityKind::Bogged => 0.125,
            EntityKind::Spider => 0.15,
            EntityKind::Enderman => 0.15,
            EntityKind::Vindicator => 0.13,
            EntityKind::Warden => 0.12,
            EntityKind::Witch | EntityKind::Evoker => 0.1,
            EntityKind::Slime | EntityKind::MagmaCube => 0.1,
            _ => 0.115,
        },
        MobState::Fuse => 0.0,
        MobState::Idle | MobState::Graze => 0.0,
    };
    let has_input = speed > 0.0;
    let (sin_yaw, cos_yaw) = mob.yaw.to_radians().sin_cos();
    if has_input {
        // a / (1 - friction) is the steady-state displacement, so the mob
        // settles exactly on the state speed.
        let friction = if mob.on_ground {
            MOB_GROUND_FRICTION
        } else {
            MOB_AIR_FRICTION
        };
        let accel = speed * (1.0 - friction);
        mob.vel[0] += sin_yaw * accel;
        mob.vel[2] += cos_yaw * accel;
    }

    // X and Z separately: a wall cancels only the blocked axis.
    let blocked_x = mob_move_axis(world, mob, 0);
    let blocked_z = mob_move_axis(world, mob, 2);

    // Jump: grounded, moving, and a wall stopped this tick's move. 0.42 is
    // the vanilla impulse; gravity carries the arc over the one-block
    // ledge - no auto step-up, no teleport.
    if mob.on_ground
        && has_input
        && (blocked_x
            || blocked_z
            || matches!(mob.kind, EntityKind::Slime | EntityKind::MagmaCube))
    {
        mob.vel[1] = MOB_JUMP_VELOCITY;
    }

    mob.on_ground = false;
    mob_move_axis(world, mob, 1);
    // Vanilla order: move first, then gravity and drag. Chickens brake
    // their fall (jar `Chicken.aiStep`: Ã—(1, 0.6, 1) while falling).
    if mob.kind == EntityKind::Chicken && !mob.on_ground && mob.vel[1] < 0.0 {
        mob.vel[1] *= 0.6;
    }
    mob.vel[1] = (mob.vel[1] - MOB_GRAVITY_PER_TICK) * MOB_VERTICAL_DRAG;
    let friction = if mob.on_ground {
        MOB_GROUND_FRICTION
    } else {
        MOB_AIR_FRICTION
    };
    mob.vel[0] *= friction;
    mob.vel[2] *= friction;
}

/// Fixed-tick physics driver: `dt` feeds a 20 Hz accumulator (the player's
/// model), whole ticks run back to back at most [`MOB_MAX_TICKS_PER_UPDATE`]
/// per call, and the leftover fraction is carried to the next one.
fn step_mob(world: &World, mob: &mut Mob, dt: f32) {
    mob.tick_accumulator += dt.clamp(0.0, MOB_MAX_FRAME_DT);
    let mut ticks = 0;
    while mob.tick_accumulator >= MOB_TICK - MOB_TICK_EPSILON
        && ticks < MOB_MAX_TICKS_PER_UPDATE
    {
        mob.tick_accumulator -= MOB_TICK;
        mob_tick(world, mob);
        ticks += 1;
    }
    mob.tick_accumulator = mob.tick_accumulator.max(0.0);
}

/// Wrap an angle in degrees to `0..360`.
fn wrap_yaw(deg: f32) -> f32 {
    ((deg % 360.0) + 360.0) % 360.0
}

/// Smallest signed delta from `from` to `to` in degrees (`-180..180`).
fn yaw_delta(from: f32, to: f32) -> f32 {
    let d = wrap_yaw(to - from);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

/// One flying/stuck arrow (blocks/tick velocities, vanilla units).
#[derive(Clone, Copy, Debug)]
struct Arrow {
    pos: [f32; 3],
    vel: [f32; 3],
    from_player: bool,
    stuck: bool,
    age: f32,
    /// Vanilla base damage: hit damage = ceil(|vel| Ã— this) (player
    /// arrows 2.0; skeleton arrows from the mob formula at fire time).
    base_damage: f32,
    /// Status effect applied on a player hit: 0 none, 1 slowness
    /// (stray), 2 poison (bogged). LAN ArrowSpawn carries no effect
    /// yet (clients decode hostile arrows as plain).
    effect: u8,
}

/// What one mob tick produced for the caller to apply: player hits
/// `(attacker_pos, damage, kind)` (kind drives status effects) and
/// creeper explosions `(centre, kind)`.
#[derive(Default)]
struct MobEvents {
    hits: Vec<([f32; 3], f32, EntityKind)>,
    explosions: Vec<([f32; 3], EntityKind)>,
    /// Hostile arrows loosed this tick (LAN ArrowSpawn broadcast).
    arrow_spawns: Vec<Arrow>,
}

/// Vanilla attack speed (attacks/second) per held item (jar audit:
/// base 4.0; swords âˆ’2.4 â†’ 1.6; pickaxes 1.2; axes wood/stone 0.8,
/// iron 0.9). Damage values live in `Item::attack_damage`.
fn attack_speed(item: Option<Item>) -> f32 {
    match item {
        Some(
            Item::WoodenSword
            | Item::StoneSword
            | Item::IronSword,
        ) => 1.6,
        Some(Item::WoodenPickaxe | Item::StonePickaxe | Item::IronPickaxe) => 1.2,
        Some(Item::WoodenAxe | Item::StoneAxe) => 0.8,
        Some(Item::IronAxe) => 0.9,
        _ => 4.0,
    }
}

/// EntityKind from its Debug name (LAN MobSpawn sync).
/// Java mirror mob ids live above this base (`base + java entity id`).
const JAVA_MOB_ID_BASE: u64 = 1_000_000;

/// Vanilla item registry id -> our `Item` (by canonical name).
fn java_item_to_item(id: u32) -> Option<Item> {
    let name = voxel_skeleton::javaproto_data::item_name(id)?;
    Item::from_canonical_name(&format!("minecraft:{name}"))
}

/// Java player-inventory window slot (container 0) -> our slot space
/// (0..36 inventory, 36 offhand).
fn java_inv_target(jslot: usize) -> Option<usize> {
    match jslot {
        36..=44 => Some(jslot - 36),   // hotbar
        9..=35 => Some(jslot),         // main inventory
        45 => Some(36),                // offhand
        _ => None,
    }
}

/// Vanilla entity type name ("zombie") -> our `EntityKind`.
fn java_mob_kind(type_name: &str) -> Option<EntityKind> {
    let camel: String = type_name
        .split('_')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect();
    mob_kind_from_name(&camel)
}

/// Our block -> vanilla item registry id (for creative slot writes).
fn vanilla_item_id_for_block(b: Block) -> Option<u32> {
    let canon = b.canonical_name();
    let short = canon.strip_prefix("minecraft:").unwrap_or(canon);
    voxel_skeleton::javaproto_data::ITEM_NAMES
        .iter()
        .position(|&n| n == short)
        .map(|i| i as u32)
}

fn mob_kind_from_name(name: &str) -> Option<EntityKind> {
    Some(match name {
        "Pig" => EntityKind::Pig,
        "Cow" => EntityKind::Cow,
        "Sheep" => EntityKind::Sheep,
        "Chicken" => EntityKind::Chicken,
        "Zombie" => EntityKind::Zombie,
        "Skeleton" => EntityKind::Skeleton,
        "Creeper" => EntityKind::Creeper,
        "Spider" => EntityKind::Spider,
        "Husk" => EntityKind::Husk,
        "Drowned" => EntityKind::Drowned,
        "Stray" => EntityKind::Stray,
        "Bogged" => EntityKind::Bogged,
        "WitherSkeleton" => EntityKind::WitherSkeleton,
        "CaveSpider" => EntityKind::CaveSpider,
        "Enderman" => EntityKind::Enderman,
        "Witch" => EntityKind::Witch,
        "Pillager" => EntityKind::Pillager,
        "Vindicator" => EntityKind::Vindicator,
        "Evoker" => EntityKind::Evoker,
        "Slime" => EntityKind::Slime,
        "MagmaCube" => EntityKind::MagmaCube,
        "Phantom" => EntityKind::Phantom,
        "Warden" => EntityKind::Warden,
        _ => return None,
    })
}

/// `/summon` lookup: case-insensitive Debug names, optional
/// `minecraft:` prefix and underscores ignored (`wither_skeleton`,
/// `cave_spider`â€¦).
fn mob_kind_from_command(name: &str) -> Option<EntityKind> {
    let lowered = name.trim().to_lowercase();
    let stripped = lowered.strip_prefix("minecraft:").unwrap_or(&lowered);
    let key: String = stripped
        .chars()
        .filter(|c| *c != '_')
        .collect();
    EntityKind::HOSTILE
        .iter()
        .chain(EntityKind::ALL.iter())
        .find(|k| format!("{:?}", k).to_lowercase() == key)
        .map(|k| *k)
        .or_else(|| mob_kind_from_name(name.trim()))
}

/// Crit burst: fast grey debris star at the victim (vanilla crit
/// particles; stone-tile stand-ins until real crit sprites exist).
fn spawn_crit_burst(particles: &mut Vec<Particle>, at: [f32; 3], seed: &mut u64) {
    for _ in 0..10 {
        let v = next_rng(seed);
        let a = ((v >> 8) & 0xFF) as f32 / 255.0 * std::f32::consts::TAU;
        let sp = 1.5 + ((v & 0xFF) as f32 / 255.0) * 2.0;
        spawn_particle_ex(
            particles,
            ParticleKind::BlockDebris,
            at,
            [a.cos() * sp, 1.0 + ((v >> 16) & 0xFF) as f32 / 127.5, a.sin() * sp],
            0.5,
            Some(3),
        );
    }
}

/// Vanilla hurt window for mobs (jar audit, mirrors Survival): a hit
/// inside the window only deals the excess over the last hit; outside
/// it always lands and restarts the 1.0s window. Returns damage dealt.
fn mob_hurt(m: &mut Mob, amount: f32) -> f32 {
    if m.invuln_time > 0.5 {
        if amount <= m.last_hurt {
            return 0.0;
        }
        let excess = amount - m.last_hurt;
        m.last_hurt = amount;
        m.invuln_time = 1.0;
        excess
    } else {
        m.last_hurt = amount;
        m.invuln_time = 1.0;
        amount
    }
}

/// Arrow physics (3 substeps per frame call): gravity 0.05/tick^2,
/// drag 0.99/tick^1. Player arrows damage mobs (6); hostile arrows
/// damage the player (reported via `player_hits`). Returns indices of
/// mobs killed by arrows this call (rewards are the caller's job).
fn step_arrows(
    world: &World,
    arrows: &mut Vec<Arrow>,
    mobs: &mut Vec<Mob>,
    player_pos: [f32; 3],
    player_hits: &mut Vec<([f32; 3], f32, u8)>,
    mob_hits: &mut Vec<(u64, f32, [f32; 2])>,
) -> Vec<usize> {
    let mut deaths = Vec::new();
    for a in arrows.iter_mut() {
        a.age += 1.0 / 60.0;
        if a.stuck {
            continue;
        }
        for _ in 0..3 {
            let step = 1.0 / 3.0;
            a.pos[0] += a.vel[0] * step;
            a.pos[1] += a.vel[1] * step;
            a.pos[2] += a.vel[2] * step;
            a.vel[1] -= 0.05 * step;
            let drag = 0.99f32.powf(step);
            a.vel[0] *= drag;
            a.vel[1] *= drag;
            a.vel[2] *= drag;
            let (bx, by, bz) = (
                a.pos[0].floor() as i32,
                a.pos[1].floor() as i32,
                a.pos[2].floor() as i32,
            );
            if world.get_block(bx, by, bz).is_solid() {
                a.stuck = true;
                break;
            }
            if a.from_player {
                for (i, m) in mobs.iter_mut().enumerate() {
                    if m.death_timer > 0.0 {
                        continue;
                    }
                    let (mh, mhw) = mob_dims(m.kind, m.size);
                    let hw = mhw + 0.1;
                    if a.pos[0] > m.pos[0] - hw
                        && a.pos[0] < m.pos[0] + hw
                        && a.pos[1] > m.pos[1]
                        && a.pos[1] < m.pos[1] + mh
                        && a.pos[2] > m.pos[2] - hw
                        && a.pos[2] < m.pos[2] + hw
                    {
                        // Jar audit: damage = ceil(speedAtHit Ã— baseDamage).
                        let spd = (a.vel[0] * a.vel[0] + a.vel[1] * a.vel[1] + a.vel[2] * a.vel[2]).sqrt();
                        let dmg = (spd * a.base_damage).ceil().max(0.0);
                        let applied = mob_hurt(m, dmg);
                        m.health -= applied;
                        if m.id != 0 && applied > 0.0 {
                            let vl = (a.vel[0] * a.vel[0] + a.vel[2] * a.vel[2]).sqrt().max(1e-3);
                            mob_hits.push((m.id, dmg, [a.vel[0] / vl, a.vel[2] / vl]));
                        }
                        m.hurt_timer = MOB_HURT_TIME;
                        if m.kind.is_hostile() {
                            m.state = MobState::Chase;
                        } else {
                            m.state = MobState::Flee;
                            m.state_timer = 3.0;
                        }
                        m.vel[0] += a.vel[0] * 0.1;
                        m.vel[2] += a.vel[2] * 0.1;
                        a.stuck = true;
                        if m.health <= 0.0 {
                            m.death_timer = MOB_DEATH_TIME;
                            deaths.push(i);
                        }
                        break;
                    }
                }
            } else {
                let hw = 0.4;
                if a.pos[0] > player_pos[0] - hw
                    && a.pos[0] < player_pos[0] + hw
                    && a.pos[1] > player_pos[1]
                    && a.pos[1] < player_pos[1] + 1.8
                    && a.pos[2] > player_pos[2] - hw
                    && a.pos[2] < player_pos[2] + hw
                {
                    let spd = (a.vel[0] * a.vel[0] + a.vel[1] * a.vel[1] + a.vel[2] * a.vel[2]).sqrt();
                    player_hits.push((
                        a.pos,
                        (spd * a.base_damage).ceil().max(0.0),
                        a.effect,
                    ));
                    a.stuck = true;
                }
            }
            if a.stuck {
                break;
            }
        }
    }
    arrows.retain(|a| !(a.stuck && a.age > 60.0) && a.age < 120.0 && a.pos[1] >= -10.0);
    deaths
}

/// Per-frame mob simulation: state machine (idle/wander/graze/flee/follow),
/// physics via [`step_mob`], walk-animation accumulation (research Â§1) and
/// despawn. `holding_apple` tempts animals within 8 blocks (apple stands in
/// for vanilla wheat until the item exists); `player_pos`/`player_yaw`
/// drive following and look-at-head. Dying mobs just count their death
/// timer down here (the renderer tips them over).
fn update_mobs(
    world: &World,
    mobs: &mut Vec<Mob>,
    player_pos: [f32; 3],
    player_targetable: bool,
    holding_apple: bool,
    dt: f32,
    rng: &mut u64,
    arrows: &mut Vec<Arrow>,
    night: bool,
) -> MobEvents {
    let mut hits: Vec<([f32; 3], f32, EntityKind)> = Vec::new();
    let mut explosions: Vec<([f32; 3], EntityKind)> = Vec::new();
    let mut arrow_spawns: Vec<Arrow> = Vec::new();
    let dt = dt.clamp(0.0, MAX_DT);
    let lerp = 1.0 - 0.6f32.powf(dt * MOB_TICK_HZ); // 0.4/tick approach
    for m in mobs.iter_mut() {
        m.age += dt;
        if m.death_timer > 0.0 {
            m.death_timer -= dt;
            continue;
        }
        if m.hurt_timer > 0.0 {
            m.hurt_timer -= dt;
        }
        if m.invuln_time > 0.0 {
            m.invuln_time = (m.invuln_time - dt).max(0.0);
        }
        if m.swing_timer > 0.0 {
            m.swing_timer = (m.swing_timer - dt).max(0.0);
        }
        if m.hold {
            // Debug hold (VOXEL_SUMMON captures): age only â€” no AI,
            // flight steering, burning or attacks.
            continue;
        }
        let dx = player_pos[0] - m.pos[0];
        let dz = player_pos[2] - m.pos[2];
        let dist = (dx * dx + dz * dz).sqrt();

        // Vanilla target rules: a creative/spectator player is not a
        // valid target, so an existing chase/fuse drops back to idle.
        if !player_targetable && matches!(m.state, MobState::Chase | MobState::Fuse) {
            m.state = MobState::Idle;
            m.state_timer = 0.0;
        }

        // Hostile AI: chase within 16 blocks. Skeletons shoot from range
        // (and back off when crowded), creepers fuse at close quarters,
        // the rest melee on a 1 s cooldown. Spiders stay neutral unless
        // it is night or their cell is dark (vanilla rule).
        let spider_active = m.kind != EntityKind::Spider
            || night
            || world.light_at(
                m.pos[0].floor() as i32,
                m.pos[1].floor() as i32,
                m.pos[2].floor() as i32,
            ) <= 7;
        if m.kind.is_hostile() && spider_active && player_targetable && m.death_timer <= 0.0 {
            // Ranged family (v1.0.0-alpha.1): (keep-away band min, max
            //Aggro range, shot cooldown s, shot speed, muzzle height).
            // Witch throws potions and the evoker casts spells in the
            // jar; both ride the arrow projectile until those systems
            // land (roadmap).
            let ranged: Option<(f32, f32, f32, f32, f32)> = match m.kind {
                EntityKind::Skeleton | EntityKind::Stray | EntityKind::Bogged => {
                    Some((2.0, 16.0, 2.0, 1.6, 1.6))
                }
                EntityKind::Pillager => Some((4.0, 16.0, 2.2, 1.6, 1.5)),
                EntityKind::Witch => Some((6.0, 14.0, 2.5, 1.2, 1.4)),
                EntityKind::Evoker => Some((8.0, 18.0, 3.0, 2.2, 1.5)),
                _ => None,
            };
            if m.kind == EntityKind::Phantom {
                // Dive cycle timing lives here; flight itself is in
                // the movement branch below (`fly_kind`).
                m.attack_cooldown -= dt;
                if dist < 24.0 && m.attack_cooldown <= 0.0 && m.state != MobState::Chase {
                    m.state = MobState::Chase;
                    m.state_timer = 1.4;
                }
                if dist > 1.0 {
                    m.target_yaw = dx.atan2(dz).to_degrees();
                }
            } else if let Some((band_min, band_max, cooldown, shot_speed, shot_h)) = ranged {
                if dist < band_max {
                    if dist < band_min {
                        m.target_yaw = (dx.atan2(dz).to_degrees() + 180.0).rem_euclid(360.0);
                    } else if dist > band_min * 0.7 {
                        m.target_yaw = dx.atan2(dz).to_degrees();
                    }
                    m.state = MobState::Chase;
                    m.attack_cooldown -= dt;
                    if dist >= band_min && m.attack_cooldown <= 0.0 {
                        let from = [m.pos[0], m.pos[1] + shot_h, m.pos[2]];
                        let to = [player_pos[0], player_pos[1] + 1.0, player_pos[2]];
                        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
                        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
                        // Jar audit (skeletons): base damage =
                        // powerÂ·2 + randÂ·ordinalÂ·0.11 + 0.57425 (Normal
                        // ordinal 2; shot power ~1.0 at combat range).
                        // Other ranged kinds use flat approximations.
                        let roll = (next_rng(rng) >> 40) as f32 / (1u64 << 24) as f32;
                        let base_damage = match m.kind {
                            EntityKind::Witch => 1.8,
                            EntityKind::Evoker => 3.0,
                            EntityKind::Pillager => 2.0 + roll * 0.6,
                            _ => 2.0 + roll * 2.0 * 0.11 + 0.57425,
                        };
                        let arrow = Arrow {
                            pos: from,
                            vel: [
                                d[0] / len * shot_speed,
                                d[1] / len * shot_speed,
                                d[2] / len * shot_speed,
                            ],
                            from_player: false,
                            stuck: false,
                            age: 0.0,
                            base_damage,
                            effect: match m.kind {
                                EntityKind::Stray => 1,
                                EntityKind::Bogged => 2,
                                _ => 0,
                            },
                        };
                        arrow_spawns.push(arrow);
                        arrows.push(arrow);
                        m.attack_cooldown = cooldown;
                        m.swing_timer = 0.3;
                    }
                } else if m.state == MobState::Chase {
                    m.state = MobState::Idle;
                    m.state_timer = 0.0;
                }
            } else if m.kind == EntityKind::Creeper && dist < 16.0 {
                if dist < 3.0 {
                    if m.state != MobState::Fuse {
                        m.state = MobState::Fuse;
                        m.state_timer = 1.5;
                    }
                } else if m.state == MobState::Fuse {
                    m.state = MobState::Idle;
                    m.state_timer = 0.0;
                } else {
                    m.state = MobState::Chase;
                    m.target_yaw = dx.atan2(dz).to_degrees();
                }
            } else if dist < 16.0 {
                if m.state != MobState::Chase {
                    m.state = MobState::Chase;
                }
                if dist > 1.0 {
                    m.target_yaw = dx.atan2(dz).to_degrees();
                }
                // Enderman blink: occasionally repositions near the
                // player (stare-to-aggro arrives with the look check;
                // teleport-on-damage lands with effects work).
                if m.kind == EntityKind::Enderman && mob_rand_f32(rng) < dt * 0.35 {
                    let ang = mob_rand_f32(rng) * std::f32::consts::TAU;
                    let rr = 3.0 + mob_rand_f32(rng) * 3.0;
                    let tx = player_pos[0] + ang.cos() * rr;
                    let tz = player_pos[2] + ang.sin() * rr;
                    if let Some(top) = mob_ground_top(world, tx, tz, CHUNK_Y as i32 - 1) {
                        let (bx, by, bz) = (tx.floor() as i32, top as i32, tz.floor() as i32);
                        if world.get_block(bx, by, bz) == Block::Air
                            && !world.get_block(bx, by + 1, bz).is_solid()
                        {
                            m.pos = [tx, top, tz];
                        }
                    }
                }
                m.attack_cooldown -= dt;
                if dist <= 1.4 && m.attack_cooldown <= 0.0 {
                    hits.push((
                        m.pos,
                        match m.kind {
                            EntityKind::Zombie
                            | EntityKind::Husk
                            | EntityKind::Drowned => 3.0,
                            EntityKind::Vindicator => 5.0,
                            EntityKind::WitherSkeleton | EntityKind::Enderman => 7.0,
                            EntityKind::Slime => 4.0,
                            EntityKind::MagmaCube => 6.0,
                            EntityKind::Warden => 12.0,
                            _ => 2.0,
                        },
                        m.kind,
                    ));
                    m.attack_cooldown = 1.0;
                    m.swing_timer = 0.3;
                }
            } else if m.state == MobState::Chase {
                m.state = MobState::Idle;
                m.state_timer = 0.0;
            }
        }

        // Daylight burning (v1.0.0-alpha.1): undead + phantom take
        // 1 hp/s standing in open sky light. Husk/stray/bogged/wither
        // skeleton are immune in the jar (verify list on the polish
        // pass); drowned only burns out of water.
        if matches!(
            m.kind,
            EntityKind::Zombie
                | EntityKind::Skeleton
                | EntityKind::Drowned
                | EntityKind::Phantom
        ) && !night
        {
            let (bx, by, bz) = (
                m.pos[0].floor() as i32,
                m.pos[1].floor() as i32,
                m.pos[2].floor() as i32,
            );
            let in_water = world.get_block(bx, by, bz) == Block::Water;
            if !in_water && world.light_at(bx, by, bz) >= 12 {
                m.health -= dt;
                if m.hurt_timer < 0.3 {
                    m.hurt_timer = 0.3;
                }
                if m.health <= 0.0 && m.death_timer <= 0.0 {
                    m.death_timer = MOB_DEATH_TIME;
                }
            }
        }

        // Witch regeneration (v1.0.0-alpha.3): witches heal 1 hp per
        // 2s while hurt (jar: potion of healing/regen self-buffs).
        if m.kind == EntityKind::Witch && m.health > 0.0 && m.health < mob_max_health(m.kind) {
            m.effect_timer += dt;
            if m.effect_timer >= 2.0 {
                m.effect_timer = 0.0;
                m.health = (m.health + 1.0).min(mob_max_health(m.kind));
            }
        }

        // Tempting item overrides idle/wander/graze (not fleeing).
        if holding_apple && !m.kind.is_hostile() && dist < 8.0 && m.state != MobState::Flee {
            if m.state != MobState::Follow {
                m.state = MobState::Follow;
                m.state_timer = 1.0;
            }
            if dist > 2.0 {
                m.target_yaw = dx.atan2(dz).to_degrees();
            }
        } else if m.state == MobState::Follow {
            m.state = MobState::Idle;
            m.state_timer = 0.0;
        }

        m.state_timer -= dt;
        if m.state_timer <= 0.0 {
            match m.state {
                MobState::Fuse => {
                    explosions.push((m.pos, m.kind));
                    m.health = 0.0;
                    m.death_timer = MOB_DEATH_TIME;
                }
                MobState::Chase => {
                    if m.kind == EntityKind::Phantom {
                        // Dive over: climb back to the orbit and rest
                        // the next swoop for a few seconds.
                        m.state = MobState::Idle;
                        m.attack_cooldown = 6.0;
                        m.state_timer = 1.0;
                    } else {
                        m.state_timer = 0.5;
                    }
                }
                MobState::Flee => {
                    m.state = MobState::Idle;
                    m.state_timer = 2.0;
                }
                _ => {
                    let roll = mob_rand_f32(rng);
                    if roll < 0.5 {
                        m.state = MobState::Wander;
                        m.state_timer = 2.0 + mob_rand_f32(rng) * 3.0;
                        m.target_yaw = mob_rand_f32(rng) * 360.0;
                    } else if roll < 0.8 && matches!(m.kind, EntityKind::Sheep | EntityKind::Chicken)
                    {
                        m.state = MobState::Graze;
                        m.state_timer = 2.0 + mob_rand_f32(rng) * 3.0;
                        if m.kind == EntityKind::Sheep {
                            m.graze_tick = 40.0;
                        }
                    } else {
                        m.state = MobState::Idle;
                        m.state_timer = 1.5 + mob_rand_f32(rng) * 3.0;
                    }
                }
            }
        }

        // Turn smoothly toward the target yaw while moving.
        if matches!(
            m.state,
            MobState::Wander | MobState::Follow | MobState::Flee | MobState::Chase
        ) {
            m.yaw = wrap_yaw(m.yaw + yaw_delta(m.yaw, m.target_yaw) * lerp * 4.0);
        }
        if m.graze_tick > 0.0 {
            m.graze_tick = (m.graze_tick - dt * MOB_TICK_HZ).max(0.0);
        }

        let before = m.pos;
        // Flying kinds (phantom always; drowned while submerged) move
        // by direct steering instead of the ground physics tick.
        let feet_block = world.get_block(
            m.pos[0].floor() as i32,
            m.pos[1].floor() as i32,
            m.pos[2].floor() as i32,
        );
        let fly_kind = m.kind == EntityKind::Phantom
            || (m.kind == EntityKind::Drowned && feet_block == Block::Water);
        if fly_kind {
            let diving = m.kind == EntityKind::Phantom && m.state == MobState::Chase;
            let target = if diving || m.kind == EntityKind::Drowned {
                [player_pos[0], player_pos[1] + 1.0, player_pos[2]]
            } else {
                // Orbit circle above the player (phantom cruise).
                let a = m.age * 0.7;
                [
                    player_pos[0] + a.sin() * 6.0,
                    player_pos[1] + 9.0 + (m.age * 1.3).sin() * 1.5,
                    player_pos[2] + a.cos() * 6.0,
                ]
            };
            let speed = if diving {
                13.0
            } else if m.kind == EntityKind::Phantom {
                6.5
            } else {
                4.5
            };
            let d = [
                target[0] - m.pos[0],
                target[1] - m.pos[1],
                target[2] - m.pos[2],
            ];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
            let step = (speed * dt).min(len);
            m.pos[0] += d[0] / len * step;
            m.pos[1] += d[1] / len * step;
            m.pos[2] += d[2] / len * step;
            m.vel = [d[0] / len * speed / 20.0, d[1] / len * speed / 20.0, d[2] / len * speed / 20.0];
            m.on_ground = false;
            if dist > 1.0 {
                m.target_yaw = dx.atan2(dz).to_degrees();
            }
            // Dive/swim contact hits (cooldown shared with the AI;
            // phantom ticks it in the AI branch above).
            if m.kind == EntityKind::Drowned {
                m.attack_cooldown -= dt;
            }
            let melee = if m.kind == EntityKind::Phantom {
                Some(6.0)
            } else {
                Some(3.0)
            };
            if let Some(dmg) = melee {
                let dd = [
                    player_pos[0] - m.pos[0],
                    player_pos[1] + 1.0 - m.pos[1],
                    player_pos[2] - m.pos[2],
                ];
                let dd_len = (dd[0] * dd[0] + dd[1] * dd[1] + dd[2] * dd[2]).sqrt();
                if dd_len < 1.8 && m.attack_cooldown <= 0.0 {
                    hits.push((m.pos, dmg, m.kind));
                    m.attack_cooldown = 1.0;
                    m.swing_timer = 0.3;
                }
            }
        } else {
            step_mob(world, m, dt);
        }
        let moved = ((m.pos[0] - before[0]).powi(2) + (m.pos[2] - before[2]).powi(2)).sqrt();

        // Walk animation (Â§1): target = min(dist_per_tick * 4, 1);
        // position += speed per tick (same blend as the player).
        step_walk_anim(&mut m.anim_pos, &mut m.anim_speed, moved, dt);

        // Chicken wing flap (jar `Chicken.aiStep`, per tick): flapSpeed
        // moves Â±(4 or -1)*0.3 clamped 0..=1 (snaps to 1 airborne);
        // `flapping` resets to 1 airborne then decays Ã—0.9/tick and
        // drives the phase: flap += flapping*2 per tick.
        if m.kind == EntityKind::Chicken {
            let ticks = dt * MOB_TICK_HZ;
            let delta = if m.on_ground { -1.0 } else { 4.0 } * 0.3 * ticks;
            m.flap_speed = (m.flap_speed + delta).clamp(0.0, 1.0);
            if !m.on_ground && m.flapping < 1.0 {
                m.flapping = 1.0;
            }
            m.flapping *= 0.9f32.powf(ticks);
            m.flap += m.flapping * 2.0 * ticks;
        }
    }
    let limit_sq = MOB_DESPAWN_DIST * MOB_DESPAWN_DIST;
    mobs.retain(|m| {
        // Still dying keeps the mob for the tip-over, else alive mobs
        // inside the despawn radius stay and everything else goes
        // (distance despawn and the finished death timer).
        if m.death_timer > 0.0 {
            return true;
        }
        if m.health <= 0.0 {
            return false;
        }
        let dx = m.pos[0] - player_pos[0];
        let dz = m.pos[2] - player_pos[2];
        dx * dx + dz * dz <= limit_sq
    });
    MobEvents {
        hits,
        explosions,
        arrow_spawns,
    }
}

/// Spawn attempt: keep up to [`MOB_CAP`] mobs alive in a ring around the
/// player, on loaded open-sky surface cells of a biome that spawns the
/// species (light â‰¥ 7, air at the feet, solid below).
fn try_spawn_mob(
    world: &World,
    mobs: &[Mob],
    player_pos: [f32; 3],
    rng: &mut u64,
) -> Option<Mob> {
    if mobs.len() >= MOB_CAP {
        return None;
    }
    let angle = mob_rand_f32(rng) * std::f32::consts::TAU;
    let r = MOB_SPAWN_RING_MIN + mob_rand_f32(rng) * (MOB_SPAWN_RING_MAX - MOB_SPAWN_RING_MIN);
    let x = player_pos[0] + angle.cos() * r;
    let z = player_pos[2] + angle.sin() * r;
    let biome = world.biome_at(x.floor() as i32, z.floor() as i32);
    let kinds = mob_spawn_kinds(biome);
    if kinds.is_empty() {
        return None;
    }
    let kind = kinds[(mob_rand_f32(rng) * kinds.len() as f32) as usize % kinds.len()];
    let top = mob_ground_top(world, x, z, CHUNK_Y as i32 - 1)?;
    if !mob_spawn_cell_ok(world, kind, x, top, z) {
        return None;
    }
    Some(Mob {
        id: 0,
        kind,
        pos: [x, top, z],
        vel: [0.0; 3],
        yaw: mob_rand_f32(rng) * 360.0,
        target_yaw: 0.0,
        state: MobState::Idle,
        state_timer: 1.0,
        health: mob_max_health(kind),
        hurt_timer: 0.0,
        death_timer: 0.0,
        age: 0.0,
        anim_pos: 0.0,
        anim_speed: 0.0,
        flap: 0.0,
        flap_speed: 0.0,
        flapping: 0.0,
        graze_tick: 0.0,
        on_ground: false,
        tick_accumulator: 0.0,
        attack_cooldown: 0.0,
            invuln_time: 0.0,
            last_hurt: 0.0,
            swing_timer: 0.0,
        size: mob_default_size(kind),
        effect_timer: 0.0,
        hold: false,
    })
}

/// Weighted surface hostile pool per biome (duplicates = weights,
/// v1.0.0-alpha.1 simplified vanilla spawn tables; dimension-bound
/// kinds â€” ghast, blaze, piglins, guardians, shulkers, vex, ravager â€”
/// join with their dimensions/structures, see docs/roadmap-1.0.md).
fn hostile_surface_pool(biome: Biome) -> &'static [EntityKind] {
    use EntityKind::*;
    match biome {
        Biome::Plains => &[
            Zombie, Zombie, Zombie, Skeleton, Skeleton, Skeleton, Creeper, Creeper, Spider,
            Spider, Enderman, Phantom, Slime, Witch, Pillager,
        ],
        Biome::Forest => &[
            Zombie, Zombie, Skeleton, Skeleton, Creeper, Creeper, Spider, Spider, Enderman,
            Witch, Vindicator, Evoker, Phantom,
        ],
        Biome::Taiga => &[
            Zombie, Zombie, Skeleton, Skeleton, Creeper, Spider, Spider, Enderman, Witch,
            Phantom,
        ],
        Biome::Desert => &[Husk, Husk, Husk, Zombie, Skeleton, Creeper, Spider],
        Biome::SnowyPlains => &[Stray, Stray, Stray, Zombie, Skeleton, Spider, Phantom],
        Biome::Jungle => &[Bogged, Bogged, Skeleton, Creeper, Spider, CaveSpider, Witch, Evoker],
        Biome::Ocean => &[Drowned, Drowned, Drowned, Drowned, Zombie],
    }
}

/// Underground hostile pool (caves/deep dark pockets, any hour):
/// cave spiders and wither skeletons live here, the warden is the
/// rare deep-dark apex.
fn hostile_underground_pool() -> &'static [EntityKind] {
    use EntityKind::*;
    &[
        Zombie, Zombie, Skeleton, Spider, Spider, CaveSpider, CaveSpider, Enderman, Slime,
        WitherSkeleton, Warden,
    ]
}

/// Builds a fresh mob (summon/underground spawns share this).
fn make_mob(kind: EntityKind, pos: [f32; 3], yaw: f32) -> Mob {
    Mob {
        id: 0,
        kind,
        pos,
        vel: [0.0; 3],
        yaw,
        target_yaw: 0.0,
        state: MobState::Idle,
        state_timer: 1.0,
        health: mob_max_health(kind),
        hurt_timer: 0.0,
        death_timer: 0.0,
        age: 0.0,
        anim_pos: 0.0,
        anim_speed: 0.0,
        flap: 0.0,
        flap_speed: 0.0,
        flapping: 0.0,
        graze_tick: 0.0,
        on_ground: false,
        tick_accumulator: 0.0,
        attack_cooldown: 0.0,
        invuln_time: 0.0,
        last_hurt: 0.0,
        swing_timer: 0.0,
        size: mob_default_size(kind),
        effect_timer: 0.0,
        hold: false,
    }
}

/// Hostile spawn attempt (night only, caller gates on time): ring
/// 18-32 blocks, dark cell (sky light <= 7), air at feet + headroom.
/// Zombies and skeletons only, capped at 6 alive.
fn try_spawn_hostile(
    world: &World,
    mobs: &[Mob],
    player_pos: [f32; 3],
    rng: &mut u64,
) -> Option<Mob> {
    if mobs.iter().filter(|m| m.kind.is_hostile()).count() >= 6 {
        return None;
    }
    let angle = mob_rand_f32(rng) * std::f32::consts::TAU;
    let r = 18.0 + mob_rand_f32(rng) * 14.0;
    let x = player_pos[0] + angle.cos() * r;
    let z = player_pos[2] + angle.sin() * r;
    let biome = world.biome_at(x.floor() as i32, z.floor() as i32);
    let pool = hostile_surface_pool(biome);
    let kind = pool[(mob_rand_f32(rng) * pool.len() as f32) as usize % pool.len()];
    let top = mob_ground_top(world, x, z, CHUNK_Y as i32 - 1)?;
    let (bx, by, bz) = (x.floor() as i32, top as i32, z.floor() as i32);
    if kind == EntityKind::Drowned {
        // Drowned spawn submerged regardless of sky light.
        if world.get_block(bx, by, bz) != Block::Water {
            return None;
        }
    } else if world.light_at(bx, by, bz) > 7 {
        return None;
    }
    if world.get_block(bx, by, bz) != Block::Air {
        return None;
    }
    if world.get_block(bx, by + 1, bz).is_solid() {
        return None;
    }
    Some(Mob {
        id: 0,
        kind,
        pos: [x, top, z],
        vel: [0.0; 3],
        yaw: mob_rand_f32(rng) * 360.0,
        target_yaw: 0.0,
        state: MobState::Idle,
        state_timer: 1.0,
        health: mob_max_health(kind),
        hurt_timer: 0.0,
        death_timer: 0.0,
        age: 0.0,
        anim_pos: 0.0,
        anim_speed: 0.0,
        flap: 0.0,
        flap_speed: 0.0,
        flapping: 0.0,
        graze_tick: 0.0,
        on_ground: false,
        tick_accumulator: 0.0,
        attack_cooldown: 0.0,
            invuln_time: 0.0,
            last_hurt: 0.0,
            swing_timer: 0.0,
        size: mob_default_size(kind),
        effect_timer: 0.0,
        hold: false,
    })
}

/// Underground hostile spawn attempt (any hour): ring 12-28 blocks,
/// dark cave pocket (solid floor, air for the feet cell, sky light
/// <= 7). Kind from [`hostile_underground_pool`].
fn try_spawn_underground(
    world: &World,
    mobs: &[Mob],
    player_pos: [f32; 3],
    rng: &mut u64,
) -> Option<Mob> {
    if mobs.iter().filter(|m| m.kind.is_hostile()).count() >= 6 {
        return None;
    }
    let angle = mob_rand_f32(rng) * std::f32::consts::TAU;
    let r = 12.0 + mob_rand_f32(rng) * 16.0;
    let x = player_pos[0] + angle.cos() * r;
    let z = player_pos[2] + angle.sin() * r;
    let pool = hostile_underground_pool();
    let kind = pool[(mob_rand_f32(rng) * pool.len() as f32) as usize % pool.len()];
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let mut top: Option<f32> = None;
    for y in (4..=80i32).rev() {
        if world.get_block(bx, y, bz).is_solid()
            && world.get_block(bx, y + 1, bz) == Block::Air
            && !world.get_block(bx, y + 2, bz).is_solid()
            && world.light_at(bx, y + 1, bz) <= 7
        {
            top = Some((y + 1) as f32);
            break;
        }
    }
    let top = top?;
    Some(make_mob(
        kind,
        [x, top, z],
        mob_rand_f32(rng) * 360.0,
    ))
}

/// Whether a mob of `kind` may spawn with feet at `(x, top, z)`: open-sky
/// light â‰¥ [`MOB_SPAWN_MIN_LIGHT`] on the feet cell, air there, and head
/// clearance for species taller than one block.
fn mob_spawn_cell_ok(world: &World, kind: EntityKind, x: f32, top: f32, z: f32) -> bool {
    let (bx, by, bz) = (x.floor() as i32, top as i32, z.floor() as i32);
    if world.light_at(bx, by, bz) < MOB_SPAWN_MIN_LIGHT {
        return false;
    }
    if world.get_block(bx, by, bz) != Block::Air {
        return false;
    }
    if mob_dims(kind, mob_default_size(kind)).0 > 1.0
        && world.get_block(bx, by + 1, bz).is_solid()
    {
        return false;
    }
    true
}

/// Slab-test ray vs axis-aligned box: the entry distance `t >= 0` when the
/// ray `origin + t * dir` hits `[min, max]`, `None` otherwise. `dir` is
/// assumed normalized (player look). The origin-inside case returns 0.
fn ray_aabb(
    origin: [f32; 3],
    dir: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
) -> Option<f32> {
    let mut t_min = 0.0f32;
    let mut t_max = f32::INFINITY;
    for axis in 0..3 {
        let d = dir[axis];
        if d.abs() < 1e-8 {
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t0 = (min[axis] - origin[axis]) * inv;
            let mut t1 = (max[axis] - origin[axis]) * inv;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some(t_min)
}

// ---- v0.11 T5 / v0.12.1 P2: first-person hands ----

/// Arm swing duration in seconds (vanilla default attack animation is
/// 6 ticks at 20 tps).
const HAND_SWING_TIME: f32 = 6.0 / 20.0;
/// Item anchor in camera space (blocks): right 0.56, down 0.46, 0.72
/// ahead. The jar's `applyItemArmTransform` anchor is (0.56, -0.52,
/// -0.72); y sits a touch higher here so the now-unscaled jar display
/// sizes (0.40 block / 0.68 flat, v0.35.1 â€” the old 0.42 calibration
/// on top of them made held items read as tiny flat PNGs) keep the
/// item's top edge in frame at the default FOV. The ARM uses its own
/// jar-literal anchor (0.64, -0.6, -0.72) inside [`hand_arm_matrix`].
const HAND_ANCHOR: [f32; 3] = [0.56, -0.52, -0.72]; // jar anchor y (beta.5.4)

/// Row-major 4x4 (same convention as [`mat_mul`] / the view-projection):
/// points are columns, `m * p`.
type Mat4 = [[f32; 4]; 4];

fn mat_identity() -> Mat4 {
    let mut m = [[0.0f32; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

fn mat_translate(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = mat_identity();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

fn mat_scale(s: f32) -> Mat4 {
    let mut m = mat_identity();
    m[0][0] = s;
    m[1][1] = s;
    m[2][2] = s;
    m
}

/// Right-handed rotation about X (camera space: y up, z toward the eye).
fn mat_rot_x(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0, 0.0], [0.0, c, -s, 0.0], [0.0, s, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

fn mat_rot_y(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s, 0.0], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

fn mat_rot_z(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0, 0.0], [s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// Product of matrices, first element applied first: `chain([A, B]) * p =
/// A * (B * p)`.
fn mat_chain(mats: &[Mat4]) -> Mat4 {
    mats.iter().fold(mat_identity(), |acc, m| mat_mul(acc, *m))
}

/// Transform a point (w = 1).
fn mat_apply(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let v = [p[0], p[1], p[2], 1.0];
    let mut out = [0.0f32; 3];
    for (r, slot) in out.iter_mut().enumerate() {
        *slot = (0..4).map(|c| m[r][c] * v[c]).sum();
    }
    out
}

fn v_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn v_norm(a: [f32; 3]) -> [f32; 3] {
    let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    [a[0] / len, a[1] / len, a[2] / len]
}

/// First-person arm matrix for one hand (`side` +1 = right/main, -1 =
/// left/offhand) at attack progress `t` (0 rest, 1 end). Maps the player
/// model part space of the arm/sleeve boxes (px, Y down, pivot at the
/// shoulder) into camera space with the jar's literal chain (research Â§8.1
/// `renderPlayerArm`, [jar-constants]):
///
/// ```text
/// translate(0.64 - 0.3Â·sin(âˆštÂ·Ï€), 0.4Â·sin(âˆštÂ·2Ï€) - 0.6, -0.72 - 0.4Â·sin(tÂ·Ï€))
/// rotateY(45Â°); rotateY(70Â°Â·sin(âˆštÂ·Ï€)); rotateZ(-20Â°Â·sin(tÂ²Â·Ï€))
/// [mesh space 1/16 scale]
/// translate(-1.0, 3.6, 3.5); rotateZ(120Â°); rotateX(200Â°); rotateY(-135Â°)
/// translate(5.6, 0, 0)
/// ```
///
/// The final block is what folds the arm into the lower-right of the view:
/// without it the arm points down out of the frustum.
fn hand_arm_matrix(side: f32, t: f32) -> Mat4 {
    let t = t.clamp(0.0, 1.0);
    let sq = t.sqrt();
    let pi = std::f32::consts::PI;
    let deg = f32::to_radians;
    mat_chain(&[
        mat_translate(
            side * (0.64 - 0.3 * (sq * pi).sin()),
            0.4 * (sq * std::f32::consts::TAU).sin() - 0.6,
            -0.72 - 0.4 * (t * pi).sin(),
        ),
        mat_rot_y(side * deg(45.0)),
        mat_rot_y(side * deg(70.0) * (sq * pi).sin()),
        mat_rot_z(side * deg(-20.0) * (t * t * pi).sin()),
        mat_scale(1.0 / 16.0),
        mat_translate(-side * 1.0, 3.6, 3.5),
        mat_rot_z(side * deg(120.0)),
        mat_rot_x(deg(200.0)),
        mat_rot_y(side * deg(-135.0)),
        mat_translate(side * 5.6, 0.0, 0.0),
    ])
}

/// First-person held-item matrix: the Â§8.1 item anchor plus the Â§6.3
/// `applyItemArmAttackTransform` swing *delta* on top of the Â§8.1 base
/// `rotateY(45Â°)` pose the display transform is applied inside; at
/// rest this is the anchor plus the base yaw, ready for the display.
/// Jar `applyItemArmAttackTransform` (`hof.a(fzm,chb,float)`) ends with
/// `rotateY(side*-45Â°)` cancelling the preswing yaw after the swing
/// rotations â€” at rest (`t=0`) the pair nets to identity, matching
/// vanilla (no preswing yaw outside a swing).
fn hand_item_matrix(side: f32, t: f32) -> Mat4 {
    let t = t.clamp(0.0, 1.0);
    let sq = t.sqrt();
    let pi = std::f32::consts::PI;
    let deg = f32::to_radians;
    mat_chain(&[
        mat_translate(
            side * (HAND_ANCHOR[0] - 0.4 * (sq * pi).sin()),
            HAND_ANCHOR[1] + 0.2 * (sq * std::f32::consts::TAU).sin(),
            HAND_ANCHOR[2] - 0.2 * (t * pi).sin(),
        ),
        mat_rot_y(side * deg(45.0)),
        mat_rot_y(side * deg(-20.0) * (t * t * pi).sin()),
        mat_rot_z(side * deg(-20.0) * (sq * pi).sin()),
        mat_rot_x(deg(-80.0) * (sq * pi).sin()),
        mat_rot_y(side * deg(-45.0)),
    ])
}

/// Eating transform (jar `ItemInHandRenderer.applyEatTransform`):
/// `remaining` is the fraction of the use duration left (1 at the
/// first bite, 0 at completion), `elapsed_ticks` the ticks spent
/// eating. The jiggle amplitude `1-remaining^27` pulls the item to
/// the mouth; an extra `|sin(elapsed/4Â·Ï€)|*0.1` bob rides on Y while
/// remaining < 0.8. Applied before the anchor translate.
fn hand_eat_matrix(side: f32, remaining: f32, elapsed_ticks: f32) -> Mat4 {
    let deg = f32::to_radians;
    let remaining = remaining.clamp(0.0, 1.0);
    let jiggle = 1.0f32 - remaining.powf(27.0);
    let extra = if remaining < 0.8 {
        (elapsed_ticks / 4.0 * std::f32::consts::PI).sin().abs() * 0.1
    } else {
        0.0
    };
    mat_chain(&[
        mat_translate(0.0, extra, 0.0),
        mat_translate(side * jiggle * 0.6, jiggle * -0.5, 0.0),
        mat_rot_y(side * deg(90.0) * jiggle),
        mat_rot_x(deg(10.0) * jiggle),
        mat_rot_z(side * deg(30.0) * jiggle),
    ])
}

/// Bow-draw transform (jar `renderArmWithItem` BOW use case): fixed
/// draw pose plus charge pull (`charge` is the vanilla power curve
/// `(xÂ²+2x)/3` clamped, `x` = charge ticks/20) and shake.
fn hand_bow_matrix(side: f32, charge_seconds: f32) -> Mat4 {
    let deg = f32::to_radians;
    let ticks = charge_seconds.max(0.0) * 20.0;
    let x = ticks / 20.0;
    let charge = ((x * x + 2.0 * x) / 3.0).min(1.0);
    let shake_y = if charge > 0.1 {
        ((ticks - 0.1) * 1.3).sin() * (charge - 0.1) * 0.004
    } else {
        0.0
    };
    mat_chain(&[
        mat_translate(side * -0.2785682, 0.18344387, 0.15731531),
        mat_rot_x(deg(-13.935)),
        mat_rot_y(side * deg(35.3)),
        mat_rot_z(side * deg(-9.785)),
        mat_translate(0.0, shake_y, 0.0),
        mat_translate(0.0, 0.0, charge * 0.04),
        // Z-only stretch (jar scale(1, 1, 1+0.2Â·charge)).
        {
            let mut m = mat_identity();
            m[2][2] = 1.0 + charge * 0.2;
            m
        },
        mat_rot_y(side * deg(-45.0)),
    ])
}

/// Block display transform, first person (Â§8.2 block table): rotation
/// `[0, 45, 0]` right / `[0, 225, 0]` left, no translation, scale
/// 0.40 (jar `block/block.json` firstperson entries, verified in the
/// 26.x jar assets).
fn hand_block_display(side: f32) -> Mat4 {
    let yaw: f32 = if side > 0.0 { 45.0 } else { 225.0 };
    mat_chain(&[
        mat_rot_y(yaw.to_radians()),
        mat_scale(0.40),
    ])
}

/// Flat-item display transform, first person (Â§8.2): generated items
/// `[0, -90, 25]Â°` / translate `[1.13, 3.2, 1.13]` px / scale
/// 0.68 (jar `item/generated.json` + `item/handheld.json`
/// firstperson entries, verified in the 26.x jar assets; the left
/// hand falls back to the right entry for generated items, handheld
/// tools mirror the left-hand row `[0, 90, -25]Â°`).
fn hand_flat_display(side: f32, is_tool: bool) -> Mat4 {
    let yaw: f32 = if side > 0.0 || !is_tool { -90.0 } else { 90.0 };
    let roll: f32 = if side > 0.0 || !is_tool { 25.0 } else { -25.0 };
    mat_chain(&[
        mat_translate(1.13 / 16.0, 3.2 / 16.0, 1.13 / 16.0),
        mat_rot_y(yaw.to_radians()),
        mat_rot_z(roll.to_radians()),
        mat_scale(0.68),
    ])
}

/// Camera basis at the eye as a matrix: camera space (x right, y up,
/// z toward the eye) â†’ world space.
fn camera_to_world(eye: [f32; 3], right: [f32; 3], up: [f32; 3], back: [f32; 3]) -> Mat4 {
    [
        [right[0], up[0], back[0], eye[0]],
        [right[1], up[1], back[1], eye[1]],
        [right[2], up[2], back[2], eye[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Events from the LAN reader thread (single peer).
enum NetEvent {
    AcceptedWithWriter(std::sync::Arc<std::sync::Mutex<std::net::TcpStream>>),
    Hello(Box<net::NetMsg>),
    Pos {
        pos: [f32; 3],
        yaw: f32,
        pitch: f32,
        walk_pos: f32,
        walk_speed: f32,
        swing: f32,
        sneaking: bool,
        swim: f32,
        held_item: String,
        aiming_bow: bool,
    },
    Hit {
        damage: f32,
        dir: [f32; 2],
        crit: bool,
    },
    MobSpawn {
        id: u64,
        kind: String,
        pos: [f32; 3],
        yaw: f32,
    },
    MobPose {
        id: u64,
        pos: [f32; 3],
        yaw: f32,
        walk_pos: f32,
        walk_speed: f32,
        swing: f32,
    },
    MobDespawn { id: u64 },
    MobHit {
        id: u64,
        damage: f32,
        dir: [f32; 2],
        crit: bool,
    },
    ArrowSpawn {
        pos: [f32; 3],
        vel: [f32; 3],
        base_damage: f32,
    },
    DropItem {
        id: u64,
        item: String,
        count: u8,
        pos: [f32; 3],
        vel: [f32; 3],
    },
    PickupItem { id: u64 },
    Breaking { x: i32, y: i32, z: i32, stage: i32 },
    Block { x: i32, y: i32, z: i32, block: u16 },
    Chat { from_player: bool, text: String },
    Gone,
    ConnectFailed(String),
}

/// Remote peer pose + animation state for the stand-in model (v0.31:
/// walk phase integrates locally from the broadcast walk speed and
/// corrects toward the sender's phase each packet).
struct RemotePose {
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    walk_pos: f32,
    walk_speed: f32,
    swing: f32,
    sneaking: bool,
    crouch: f32,
    swim: f32,
    age: f32,
    /// Interpolation (v0.32): render pos/yaw ease prevâ†’target over the
    /// 100 ms packet interval instead of stepping packet-to-packet.
    prev_pos: [f32; 3],
    render_pos: [f32; 3],
    prev_yaw: f32,
    render_yaw: f32,
    interp_t: f32,
    held: Option<Item>,
    aiming_bow: bool,
}

/// Reader thread: frames from `stream` become NetEvents until EOF/error.
fn spawn_reader(stream: std::net::TcpStream, tx: std::sync::mpsc::Sender<NetEvent>) {
    use std::io::Read as _;
    std::thread::spawn(move || {
        let mut reader = stream;
        let mut frames = net::FrameReader::new();
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => {
                    let _ = tx.send(NetEvent::Gone);
                    break;
                }
                // LAN socket read timeouts (net::LAN_READ_TIMEOUT) must not
                // look like a disconnect: keep reading.
                Err(e) if net::is_timeout_retryable(&e) => continue,
                Err(_) => {
                    let _ = tx.send(NetEvent::Gone);
                    break;
                }
                Ok(n) => {
                    for msg in frames.push(&buf[..n]) {
                        let ev = match msg {
                            net::NetMsg::Hello { .. } => NetEvent::Hello(Box::new(msg)),
                            net::NetMsg::Pos {
                                pos,
                                yaw,
                                pitch,
                                walk_pos,
                                walk_speed,
                                swing,
                                sneaking,
                                swim,
                                held_item,
                                aiming_bow,
                            } => NetEvent::Pos {
                                pos,
                                yaw,
                                pitch,
                                walk_pos,
                                walk_speed,
                                swing,
                                sneaking,
                                swim,
                                held_item,
                                aiming_bow,
                            },
                            net::NetMsg::Hit {
                                damage,
                                dir,
                                crit,
                            } => NetEvent::Hit {
                                damage,
                                dir,
                                crit,
                            },
                            net::NetMsg::DropItem {
                                id,
                                item,
                                count,
                                pos,
                                vel,
                            } => NetEvent::DropItem {
                                id,
                                item,
                                count,
                                pos,
                                vel,
                            },
                            net::NetMsg::PickupItem { id } => NetEvent::PickupItem { id },
                            net::NetMsg::Breaking { x, y, z, stage } => {
                                NetEvent::Breaking { x, y, z, stage }
                            }
                            net::NetMsg::MobSpawn { id, kind, pos, yaw } => {
                                NetEvent::MobSpawn { id, kind, pos, yaw }
                            }
                            net::NetMsg::MobPose {
                                id,
                                pos,
                                yaw,
                                walk_pos,
                                walk_speed,
                                swing,
                            } => NetEvent::MobPose {
                                id,
                                pos,
                                yaw,
                                walk_pos,
                                walk_speed,
                                swing,
                            },
                            net::NetMsg::MobDespawn { id } => NetEvent::MobDespawn { id },
                            net::NetMsg::MobHit {
                                id,
                                damage,
                                dir,
                                crit,
                            } => NetEvent::MobHit {
                                id,
                                damage,
                                dir,
                                crit,
                            },
                            net::NetMsg::ArrowSpawn {
                                pos,
                                vel,
                                base_damage,
                            } => NetEvent::ArrowSpawn {
                                pos,
                                vel,
                                base_damage,
                            },
                            net::NetMsg::Block { x, y, z, block } => {
                                NetEvent::Block { x, y, z, block }
                            }
                            net::NetMsg::Chat { from_player, text } => {
                                NetEvent::Chat { from_player, text }
                            }
                            net::NetMsg::Bye => NetEvent::Gone,
                        };
                        if tx.send(ev).is_err() {
                            return;
                        }
                    }
                }
            }
        }
    });
}

/// Client address normalization: bare host gets the LAN port appended.
fn normalize_lan_addr(s: &str) -> String {
    let s = s.trim();
    if s.contains(':')
        && s.rsplit(':')
            .next()
            .is_some_and(|p| p.parse::<u16>().is_ok())
    {
        s.to_string()
    } else {
        format!("{s}:{}", net::LAN_PORT)
    }
}

/// v0.25 power read: a cell is powered when any of its 6 neighbours is
/// an active source (lever on, redstone torch, pressed button). This is
/// the whole wiring model this slice â€” no dust/run propagation yet.
fn cell_powered(world: &World, x: i32, y: i32, z: i32) -> bool {
    for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
        let (nx, ny, nz) = (x + dx, y + dy, z + dz);
        let b = world.get_block(nx, ny, nz);
        if b.is_power_source_on() {
            return true;
        }
        // v0.26: powered dust (level from the world map) also drives
        // the cell it touches.
        if b == Block::RedstoneDust && world.dust_level(nx, ny, nz) > 0 {
            return true;
        }
        // v0.29 diode: an ON repeater powers only the cell it faces.
        if b.is_repeater_on() && b.repeater_facing() == Some([-dx, -dy, -dz]) {
            return true;
        }
        // v0.35.2 diode: an ON comparator powers only the cell it faces.
        if b.is_comparator_on() && b.comparator_facing() == Some([-dx, -dy, -dz]) {
            return true;
        }
    }
    false
}

/// Door/trapdoor cells adjacent to (x,y,z) whose open state should
/// flip to match the power at their own cell (both door halves move
/// together). Pure: the caller applies the edits.
fn powered_updates(
    world: &World,
    x: i32,
    y: i32,
    z: i32,
) -> Vec<((i32, i32, i32), Block)> {
    let mut out: Vec<((i32, i32, i32), Block)> = Vec::new();
    fn push_if_needed(
        out: &mut Vec<((i32, i32, i32), Block)>,
        world: &World,
        cx: i32,
        cy: i32,
        cz: i32,
        want_open: bool,
    ) {
        let b = world.get_block(cx, cy, cz);
        let Some(toggled) = b.toggled_open() else {
            return;
        };
        if b.is_open_variant() != want_open && !out.iter().any(|&(p, _)| p == (cx, cy, cz)) {
            out.push(((cx, cy, cz), toggled));
        }
    }
    for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
        let (nx, ny, nz) = (x + dx, y + dy, z + dz);
        let b = world.get_block(nx, ny, nz);
        let want_open = cell_powered(world, nx, ny, nz);
        push_if_needed(&mut out, world, nx, ny, nz, want_open);
        // The other door half follows THIS half's power (it is usually
        // diagonal to the source, so its own neighbourhood reads dry).
        if let Some(pair) = b.door_pair() {
            let py = if b.is_door_lower() { ny + 1 } else { ny - 1 };
            if world.get_block(nx, py, nz) == pair {
                push_if_needed(&mut out, world, nx, py, nz, want_open);
            }
        }
        // v0.35.2 lamp: lit exactly while its own cell is powered.
        if b.is_lamp() {
            let want = Block::lamp_variant(cell_powered(world, nx, ny, nz));
            if want != b && !out.iter().any(|&(p, _)| p == (nx, ny, nz)) {
                out.push(((nx, ny, nz), want));
            }
        }
    }
    out
}

/// `/tp` arguments: three absolute floats or `~`/`~n` relative to `pos`.
fn parse_tp_args(args: &[&str], pos: [f32; 3]) -> Option<[f32; 3]> {
    if args.len() != 3 {
        return None;
    }
    let mut out = pos;
    for (i, a) in args.iter().enumerate() {
        if *a == "~" {
            continue;
        }
        // Rust parses "inf"/"NaN" happily; vanilla rejects non-finite
        // coordinates (a NaN seed would poison the saved meta to null).
        let v: f32 = if let Some(rest) = a.strip_prefix('~') {
            rest.parse::<f32>().ok()?
        } else {
            a.parse::<f32>().ok()?
        };
        if !v.is_finite() {
            return None;
        }
        if a.starts_with('~') {
            out[i] += v;
        } else {
            out[i] = v;
        }
        if !out[i].is_finite() {
            return None;
        }
    }
    Some(out)
}

/// `/give` item lookup: accepts `minecraft:stone` or bare `stone`.
fn resolve_give_item(name: &str) -> Option<Item> {
    let n = name.trim();
    if let Some(it) = Item::from_canonical_name(n) {
        return Some(it);
    }
    Item::from_canonical_name(&format!("minecraft:{n}"))
}

/// One vanilla `LivingEntity.tickHeadTurn` step (degrees, Â§2.2):
/// `body += wrap(head-body) * 0.3`, then drag the body so the remaining
/// relative yaw never exceeds the Â±50Â° head limit.
fn tick_head_turn(body_deg: f32, head_deg: f32) -> f32 {
    let wrap = |d: f32| (d + 180.0).rem_euclid(360.0) - 180.0;
    let mut body = body_deg + wrap(head_deg - body_deg) * 0.3;
    let rel = wrap(head_deg - body);
    let max_head = voxel_skeleton::entity::HEAD_YAW_LIMIT.to_degrees();
    if rel.abs() > max_head {
        body += rel - rel.signum() * max_head;
    }
    body
}

/// Relative head yaw for the third-person player model (Â§2.2): the head may
/// deviate from the body by at most Â±50Â° (blocking Â±15Â° is not modelled).
/// The body follows the look yaw in this game, so the normal input pair is
/// equal and the result is 0; the wrap + clamp only matter if the body ever
/// lags behind the look.
fn relative_head_yaw(body_yaw_rad: f32, look_yaw_rad: f32) -> f32 {
    let two_pi = std::f32::consts::TAU;
    let d = (look_yaw_rad - body_yaw_rad + std::f32::consts::PI).rem_euclid(two_pi)
        - std::f32::consts::PI;
    d.clamp(
        -voxel_skeleton::entity::HEAD_YAW_LIMIT,
        voxel_skeleton::entity::HEAD_YAW_LIMIT,
    )
}

/// Body-yaw matrix in engine space: the same XZ rotation
/// `entity::yaw_rotate` applies (+Z toward +X as yaw increases).
fn engine_yaw_matrix(yaw_deg: f32) -> Mat4 {
    let (sin_yaw, cos_yaw) = yaw_deg.to_radians().sin_cos();
    [
        [cos_yaw, 0.0, sin_yaw, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin_yaw, 0.0, cos_yaw, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// World matrix for one part of the third-person player model: maps part
/// space (model px, Y down, part pivot at the origin) into world space with
/// exactly the transform `entity::build_player_mesh_posed` uses (pose
/// rotation Xâ†’Yâ†’Z about the pivot, modelâ†’engine `(x, 24âˆ’y, âˆ’z)/16`, body
/// yaw, then the feet position), plus a part-space `offset` (the crouch
/// translations).
/// Held item a mob displays in its right hand (beta.5.6): jar species
/// gear â€” skeleton-family bows, wither-skeleton stone sword,
/// vindicator iron axe, pillager bow (crossbow stand-in; no crossbow
/// item exists yet), zombie-family iron swords.
fn mob_held_item(kind: EntityKind) -> Option<Item> {
    match kind {
        EntityKind::Skeleton
        | EntityKind::Stray
        | EntityKind::Bogged
        | EntityKind::Pillager => Some(Item::Bow),
        EntityKind::WitherSkeleton => Some(Item::StoneSword),
        EntityKind::Vindicator => Some(Item::IronAxe),
        EntityKind::Zombie | EntityKind::Husk | EntityKind::Drowned => Some(Item::IronSword),
        _ => None,
    }
}

/// Right-arm part index in `model_for(kind)` (held-item anchor).
fn mob_right_arm_part(kind: EntityKind) -> Option<usize> {
    match kind {
        EntityKind::Zombie
        | EntityKind::Husk
        | EntityKind::Drowned
        | EntityKind::Skeleton
        | EntityKind::Stray
        | EntityKind::Bogged
        | EntityKind::WitherSkeleton => Some(2),
        EntityKind::Vindicator => Some(3),
        EntityKind::Pillager => Some(4),
        _ => None,
    }
}

fn player_part_matrix(
    pos: [f32; 3],
    yaw_deg: f32,
    pivot: [f32; 3],
    pose: [f32; 3],
    offset: [f32; 3],
) -> Mat4 {
    let model_to_engine = [
        [1.0 / 16.0, 0.0, 0.0, 0.0],
        [0.0, -1.0 / 16.0, 0.0, 1.5],
        [0.0, 0.0, -1.0 / 16.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let rot = mat_chain(&[
        mat_rot_z(pose[2]),
        mat_rot_y(pose[1]),
        mat_rot_x(pose[0]),
    ]);
    mat_chain(&[
        mat_translate(pos[0], pos[1], pos[2]),
        engine_yaw_matrix(yaw_deg),
        model_to_engine,
        mat_translate(pivot[0], pivot[1], pivot[2]),
        rot,
        mat_translate(offset[0], offset[1], offset[2]),
    ])
}

/// Six faces of a centred unit cube: face, shade and unit corners (0..1),
/// the same atlas face order the world mesher uses.
const ITEM_CUBE_FACES: [(Face, f32, [[f32; 3]; 4]); 6] = [
    (Face::Top, 1.0, [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
    (Face::Bottom, 0.55, [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]),
    (Face::North, 0.65, [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
    (Face::South, 0.65, [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]]),
    (Face::East, 0.8, [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]),
    (Face::West, 0.8, [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]]),
];

/// Appends one block item as a centred unit cube through `m`: opaque
/// blocks go to `cube`, glass to `sprite` (the transparent pass).
fn push_block_item(
    m: &Mat4,
    block: Block,
    quads: &[voxel_skeleton::mesher::ItemQuad],
    light: [f32; 2],
    cube: &mut Vec<voxel_skeleton::mesher::Vertex>,
    sprite: &mut Vec<voxel_skeleton::mesher::Vertex>,
) {
    use voxel_skeleton::mesher::Vertex;
    // Held/dropped blocks render their real model (slab stays a slab,
    // trapdoor a trapdoor, redstone dust a dust patch) through the same
    // atlas UVs the world mesher uses. Only a block with no model at all
    // keeps the legacy cube so nothing can ever vanish from the hand.
    if quads.is_empty() {
        for &(face, shade, cs) in &ITEM_CUBE_FACES {
            let (a, b, c, d) = voxel_skeleton::texture::atlas_uv(block.tile(face));
            let uvs = [[a, b], [a, d], [c, d], [c, b]];
            let mut quad = [Vertex::default(); 4];
            for i in 0..4 {
                let p = [cs[i][0] - 0.5, cs[i][1] - 0.5, cs[i][2] - 0.5];
                quad[i] = Vertex {
                    pos: mat_apply(m, p),
                    uv: uvs[i],
                    shade,
                    light,
                };
            }
            let tris = [quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]];
            if block == Block::Glass {
                sprite.extend_from_slice(&tris);
            } else {
                cube.extend_from_slice(&tris);
            }
        }
        return;
    }
    for quad in quads {
        let mut out = [Vertex::default(); 4];
        for i in 0..4 {
            out[i] = Vertex {
                pos: mat_apply(m, quad.corners[i]),
                uv: quad.uvs[i],
                shade: quad.shade,
                light,
            };
        }
        let tris = [out[0], out[1], out[2], out[0], out[2], out[3]];
        if block == Block::Glass {
            sprite.extend_from_slice(&tris);
        } else {
            cube.extend_from_slice(&tris);
        }
    }
}

/// Item-model quads for every block: the resolved pack model when it
/// carries elements, otherwise the hardcoded fallback shape. Built once
/// per pack set so per-frame hand/drop/third-person draws are lookups.
fn build_item_quads(
    models: &HashMap<Block, ResolvedModel>,
) -> HashMap<Block, Vec<voxel_skeleton::mesher::ItemQuad>> {
    let mut out = HashMap::new();
    for id in 0..voxel_skeleton::block::BLOCK_COUNT {
        let block = Block::from_id(id);
        let quads = match models.get(&block) {
            Some(model) if !model.elements.is_empty() => {
                voxel_skeleton::mesher::block_item_quads(block, &model.elements)
            }
            _ => voxel_skeleton::mesher::fallback_item_quads(block).to_vec(),
        };
        out.insert(block, quads);
    }
    out
}

/// CPU copy of a composed atlas for silhouette extrusion (see
/// `App::atlas_image`); the aux companion art rides along unused.
fn clone_atlas(atlas: &voxel_skeleton::texture::AtlasImage) -> voxel_skeleton::texture::AtlasImage {
    voxel_skeleton::texture::AtlasImage {
        width: atlas.width,
        height: atlas.height,
        rgba: atlas.rgba.clone(),
        aux: atlas.aux.clone(),
    }
}

/// Appends one flat item icon through `m` to `sprite` (the transparent
/// pass). With the composed atlas available this emits the vanilla
/// `builtin/generated` cuboids: the sprite's opaque texels greedy-
/// meshed into maximal rectangles, each a 1-texel-thick box with the
/// sprite rect front/back and edge texels around the rim (jar
/// `ItemModelGenerator` mechanism; beta.5.6 rework â€” per-texel
/// extrusion smeared the texture, a single slab showed only two
/// floating planes). Without an atlas (or for a fully transparent
/// tile) it falls back to the single quad.
fn push_flat_item(
    m: &Mat4,
    item: Item,
    light: [f32; 2],
    sprite: &mut Vec<voxel_skeleton::mesher::Vertex>,
    atlas: Option<&voxel_skeleton::texture::AtlasImage>,
) {
    use voxel_skeleton::mesher::Vertex;
    let tile = u32::from(item.icon_tile());
    let (u0, v0, u1, v1) = voxel_skeleton::texture::atlas_uv(item.icon_tile());
    let legacy = |sprite: &mut Vec<Vertex>| {
        let v = |sx: f32, sy: f32, uv: [f32; 2]| Vertex {
            pos: mat_apply(m, [sx * 0.5, sy * 0.5, 0.0]),
            uv,
            shade: 1.0,
            light,
        };
        let tl = v(-1.0, 1.0, [u0, v0]);
        let tr = v(1.0, 1.0, [u1, v0]);
        let br = v(1.0, -1.0, [u1, v1]);
        let bl = v(-1.0, -1.0, [u0, v1]);
        sprite.extend_from_slice(&[tl, tr, br, tl, br, bl]);
    };
    let Some(atlas) = atlas else {
        legacy(sprite);
        return;
    };
    // Alpha silhouette of this tile (16x16 texels).
    let col0 = (tile % 16) * 16;
    let row0 = (tile / 16) * 16;
    let mut solid = [[false; 16]; 16];
    let mut any = false;
    for ty in 0..16u32 {
        for tx in 0..16u32 {
            let x = col0 + tx;
            let y = row0 + ty;
            let idx = ((y * atlas.width + x) * 4 + 3) as usize;
            let s = atlas.rgba.get(idx).map(|a| *a >= 16).unwrap_or(false);
            solid[ty as usize][tx as usize] = s;
            any |= s;
        }
    }
    if !any {
        legacy(sprite);
        return;
    }
    let half_d = 1.0f32 / 32.0; // slab thickness: one texel (1/16)
    let mut quad = |corners: [[f32; 3]; 4], uvs: [[f32; 2]; 4], shade: f32| {
        let vs: Vec<Vertex> = corners
            .iter()
            .zip(uvs.iter())
            .map(|(p, uv)| Vertex {
                pos: mat_apply(m, *p),
                uv: *uv,
                shade,
                light,
            })
            .collect();
        sprite.extend_from_slice(&[vs[0], vs[1], vs[2], vs[0], vs[2], vs[3]]);
    };
    // Vanilla `builtin/generated` cuboids (beta.5.6 rework): the jar's
    // ItemModelGenerator greedy-meshes the sprite's opaque texels into
    // maximal rectangles, each a 1-texel-thick cuboid â€” the chunky 3D
    // look of held tools. (Earlier per-texel extrusion smeared the
    // sprite and showed its hollow interior; a single full-sprite slab
    // showed only front/back planes with transparent rims.)
    let mut covered = [[false; 16]; 16];
    for ty in 0..16usize {
        for tx in 0..16usize {
            if !solid[ty][tx] || covered[ty][tx] {
                continue;
            }
            let mut w = 1usize;
            while tx + w < 16 && solid[ty][tx + w] && !covered[ty][tx + w] {
                w += 1;
            }
            let mut h = 1usize;
            'grow: while ty + h < 16 {
                for x in tx..tx + w {
                    if !solid[ty + h][x] || covered[ty + h][x] {
                        break 'grow;
                    }
                }
                h += 1;
            }
            for yy in ty..ty + h {
                for xx in tx..tx + w {
                    covered[yy][xx] = true;
                }
            }
            let x0 = -0.5 + tx as f32 / 16.0;
            let x1 = x0 + w as f32 / 16.0;
            let y1 = 0.5 - ty as f32 / 16.0;
            let y0 = y1 - h as f32 / 16.0;
            let tu0 = u0 + tx as f32 / 16.0 * (u1 - u0);
            let tu1 = u0 + (tx + w) as f32 / 16.0 * (u1 - u0);
            let tv0 = v0 + ty as f32 / 16.0 * (v1 - v0);
            let tv1 = v0 + (ty + h) as f32 / 16.0 * (v1 - v0);
            quad(
                [[x0, y1, half_d], [x1, y1, half_d], [x1, y0, half_d], [x0, y0, half_d]],
                [[tu0, tv0], [tu1, tv0], [tu1, tv1], [tu0, tv1]],
                1.0,
            ); // front (+Z)
            quad(
                [[x1, y1, -half_d], [x0, y1, -half_d], [x0, y0, -half_d], [x1, y0, -half_d]],
                [[tu1, tv0], [tu0, tv0], [tu0, tv1], [tu1, tv1]],
                0.8,
            ); // back (âˆ’Z, mirrored)
            // Rim walls sampling the cuboid's edge texels.
            let eu = 0.5 / 16.0;
            let lu = tu0 + eu * (u1 - u0);
            let ru = tu1 - eu * (u1 - u0);
            let tv = tv0 + eu * (v1 - v0);
            let bv = tv1 - eu * (v1 - v0);
            quad(
                [[x0, y0, -half_d], [x0, y1, -half_d], [x0, y1, half_d], [x0, y0, half_d]],
                [[lu, tv1], [lu, tv0], [lu, tv0], [lu, tv1]],
                0.7,
            ); // left
            quad(
                [[x1, y1, -half_d], [x1, y0, -half_d], [x1, y0, half_d], [x1, y1, half_d]],
                [[ru, tv0], [ru, tv1], [ru, tv1], [ru, tv0]],
                0.7,
            ); // right
            quad(
                [[x0, y1, -half_d], [x1, y1, -half_d], [x1, y1, half_d], [x0, y1, half_d]],
                [[tu0, tv], [tu1, tv], [tu1, tv], [tu0, tv]],
                0.85,
            ); // top
            quad(
                [[x1, y0, -half_d], [x0, y0, -half_d], [x0, y0, half_d], [x1, y0, half_d]],
                [[tu1, bv], [tu0, bv], [tu0, bv], [tu1, bv]],
                0.6,
            ); // bottom
        }
    }
}

/// Rotates world-space vertices about `pivot` around the Z axis by
/// `angle` radians (the death tip-over).
fn tilt_vertices_z(vertices: &mut [voxel_skeleton::mesher::Vertex], pivot: [f32; 3], angle: f32) {
    let (sin, cos) = angle.sin_cos();
    for v in vertices {
        let x = v.pos[0] - pivot[0];
        let y = v.pos[1] - pivot[1];
        v.pos[0] = pivot[0] + x * cos - y * sin;
        v.pos[1] = pivot[1] + x * sin + y * cos;
    }
}

/// Scales vertices about `centre` (creeper fuse swell, renderer-side
/// in vanilla; the exact swell curve is clone-side by fuse progress).
/// Scales vertices per-axis about `centre` (creeper swell scales
/// XZ/Y differently, jar `CreeperRenderer.scale`).
fn scale_vertices_about_axes(
    vertices: &mut [voxel_skeleton::mesher::Vertex],
    centre: [f32; 3],
    k: [f32; 3],
) {
    for v in vertices.iter_mut() {
        for a in 0..3 {
            v.pos[a] = centre[a] + (v.pos[a] - centre[a]) * k[a];
        }
    }
}

/// Left-click on a slot/craft cell with a cursor stack, vanilla
/// Vanilla shift-click quick-move (v0.35.3): move as much of
/// `source` as fits into `dest` â€” merge into same-item stacks first
/// (in order), then the first empty slot. Tools (durability-
/// carrying) move whole into the first empty slot. Returns true
/// when anything moved.
fn quick_move_stack(
    source: &mut Option<ItemStack>,
    dest: &mut [Option<ItemStack>],
) -> bool {
    let Some(mut moving) = source.take() else {
        return false;
    };
    if moving.item.is_tool() || moving.durability.is_some() {
        let placed = match dest.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => {
                *slot = Some(moving);
                true
            }
            None => false,
        };
        if !placed {
            *source = Some(moving);
        }
        return placed;
    }
    let mut moved_any = false;
    for slot in dest.iter_mut() {
        if moving.count == 0 {
            break;
        }
        if let Some(stack) = slot {
            if stack.item == moving.item
                && stack.durability.is_none()
                && stack.count < moving.item.max_stack()
            {
                let add = (moving.item.max_stack() - stack.count).min(moving.count);
                stack.count += add;
                moving.count -= add;
                moved_any = true;
            }
        }
    }
    if moving.count > 0 {
        if let Some(slot) = dest.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(moving);
            return true;
        }
    }
    if moving.count > 0 {
        *source = Some(moving);
    }
    moved_any
}

/// `AbstractContainerMenu` PICKUP semantics: empty cursor picks up the
/// whole target stack; a held stack merges into a same-item stackable
/// target up to 64 (it does not swap); anything else (different item,
/// tool, or a durability-carrying stack) swaps, which on an empty target
/// is a plain move.
fn cursor_left_click(cursor: &mut Option<ItemStack>, target: &mut Option<ItemStack>) {
    match *cursor {
        None => {
            *cursor = target.take();
        }
        Some(held) => {
            let mergeable = target.is_some_and(|stack| {
                held.item == stack.item
                    && !held.item.is_tool()
                    && held.durability.is_none()
                    && stack.durability.is_none()
                    && stack.count < voxel_skeleton::inventory::MAX_STACK
            });
            if mergeable {
                let stack = target.as_mut().expect("checked above");
                let moved = (voxel_skeleton::inventory::MAX_STACK - stack.count).min(held.count);
                stack.count += moved;
                if let Some(slot) = cursor.as_mut() {
                    slot.count -= moved;
                    if slot.count == 0 {
                        *cursor = None;
                    }
                }
            } else {
                let held = cursor.take();
                *cursor = *target;
                *target = held;
            }
        }
    }
}

/// Right-click on a slot/craft cell with a cursor stack, vanilla
/// `AbstractContainerMenu` PICKUP (button 1) semantics: with an empty
/// cursor, pick up CEIL(n/2) of the target stack (5 -> 3 held / 2 left,
/// 4 -> 2 held; a single unit moves whole with its durability); with a
/// held stack, place exactly ONE unit into an empty or same-item
/// non-tool target below 64. Tools never merge and right-click never
/// swaps (left-click still moves tools whole).
fn cursor_right_click(cursor: &mut Option<ItemStack>, target: &mut Option<ItemStack>) {
    let Some(held) = *cursor else {
        let Some(stack) = *target else {
            return;
        };
        if stack.count <= 1 {
            *cursor = target.take();
        } else {
            let mut picked = stack;
            picked.count = (stack.count + 1) / 2;
            if let Some(slot) = target.as_mut() {
                slot.count -= picked.count;
            }
            *cursor = Some(picked);
        }
        return;
    };
    match *target {
        None => {
            if held.count <= 1 {
                *target = cursor.take();
            } else {
                let mut placed = held;
                placed.count = 1;
                if let Some(slot) = cursor.as_mut() {
                    slot.count -= 1;
                }
                *target = Some(placed);
            }
        }
        Some(stack) => {
            if held.item == stack.item
                && !held.item.is_tool()
                && held.durability.is_none()
                && stack.durability.is_none()
                && stack.count < voxel_skeleton::inventory::MAX_STACK
            {
                if let Some(slot) = target.as_mut() {
                    slot.count += 1;
                }
                if let Some(slot) = cursor.as_mut() {
                    slot.count -= 1;
                    if slot.count == 0 {
                        *cursor = None;
                    }
                }
            }
        }
    }
}

/// Pure inventory-slot click (vanilla `AbstractContainerMenu` PICKUP
/// semantics for every slot, hotbar included): left-click picks up /
/// merges / swaps through [`cursor_left_click`], right-click through
/// [`cursor_right_click`]. There is no click-to-select-hotbar in
/// vanilla either â€” the held slot changes with the number keys and
/// the scroll wheel (the v0.35.1 fix: LMB on a hotbar stack used to
/// only "select" it, so the item could never be picked up by LMB).
fn inventory_slot_click(
    _slot: usize,
    button: SlotButton,
    cursor: &mut Option<ItemStack>,
    target: &mut Option<ItemStack>,
) {
    match button {
        SlotButton::Left => cursor_left_click(cursor, target),
        SlotButton::Right => cursor_right_click(cursor, target),
        // QuickMove is intercepted by callers (it needs the whole
        // inventory/container), never reaches the pickup path.
        SlotButton::QuickMove => {}
    }
}

/// Vanilla "click outside to drop": a press that missed the container
/// panel throws the carried stack (`AbstractContainerMenu` slot -999)
/// instead of being a no-op.
fn outside_press_throws(over_panel: bool, cursor_held: bool) -> bool {
    cursor_held && !over_panel
}

/// True when a press at `pos` landed on the open container panel. The
/// panel is the egui menu window, i.e. any non-background layer; the
/// dimmed backdrop is the background layer. `None` (no layer at all)
/// counts as outside.
fn press_over_panel(layer: Option<egui::LayerId>) -> bool {
    layer.is_some_and(|layer| layer != egui::LayerId::background())
}

/// Outside-click throw: the whole carried stack leaves the cursor for
/// the world (durability preserved). False on an empty cursor.
fn throw_cursor_stack(
    cursor: &mut Option<ItemStack>,
    player: &Player,
    items: &mut Vec<ItemEntity>,
) -> bool {
    match cursor.take() {
        Some(stack) => throw_stack(stack, player, items),
        None => false,
    }
}

/// Vanilla hotbar key (1-9) while a cursor stack is held: swap the held
/// stack with that hotbar slot (the carried stack lands in the slot and
/// the slot's stack comes to the cursor).
fn swap_cursor_with_hotbar(
    cursor: &mut Option<ItemStack>,
    inventory: &mut Inventory,
    hotkey: usize,
) {
    if hotkey >= voxel_skeleton::inventory::HOTBAR_SLOTS {
        return;
    }
    std::mem::swap(cursor, &mut inventory.slots[hotkey]);
}

/// Hotbar index for a digit key: 1-9 -> 0-8, anything else `None`.
fn digit_hotkey(code: KeyCode) -> Option<usize> {
    Some(match code {
        KeyCode::Digit1 => 0,
        KeyCode::Digit2 => 1,
        KeyCode::Digit3 => 2,
        KeyCode::Digit4 => 3,
        KeyCode::Digit5 => 4,
        KeyCode::Digit6 => 5,
        KeyCode::Digit7 => 6,
        KeyCode::Digit8 => 7,
        KeyCode::Digit9 => 8,
        _ => return None,
    })
}

/// Q on a held cursor stack (vanilla Q over the carried stack): toss one
/// unit into the world in front of the player; a single unit (or a tool)
/// leaves whole with its durability. Returns false on an empty cursor.
fn drop_cursor_item(
    cursor: &mut Option<ItemStack>,
    player: &Player,
    items: &mut Vec<ItemEntity>,
) -> bool {
    let Some(held) = *cursor else {
        return false;
    };
    if held.count == 0 || held.item == Item::Block(Block::Air) {
        return false;
    }
    let dropped = if held.count <= 1 || held.item.is_tool() {
        match cursor.take() {
            Some(stack) => stack,
            None => return false,
        }
    } else {
        let mut one = held;
        one.count = 1;
        if let Some(slot) = cursor.as_mut() {
            slot.count -= 1;
        }
        one
    };
    throw_stack(dropped, player, items)
}

/// Returns an exact stack (cursor or craft-grid leftover) to the
/// inventory: stackable items merge via `add_item`; tools and
/// durability-carrying stacks keep their exact durability in the first
/// empty slot. Returns the leftover stack still homeless (`None` when
/// everything fit) â€” callers keep it in the cursor/grid cell so it never
/// vanishes.
fn return_stack_to_inventory(inventory: &mut Inventory, stack: ItemStack) -> Option<ItemStack> {
    if !stack.item.is_tool() && stack.durability.is_none() {
        let leftover = inventory.add_item(stack.item, u32::from(stack.count));
        if leftover == 0 {
            None
        } else {
            Some(ItemStack {
                item: stack.item,
                count: leftover as u8,
                durability: None,
            })
        }
    } else if let Some(slot) = inventory.slots.iter_mut().find(|slot| slot.is_none()) {
        *slot = Some(stack);
        None
    } else {
        Some(stack)
    }
}

/// Vanilla `AbstractContainerMenu::removed` when a container closes: the
/// carried stack goes back into the inventory (`placeItemBackInInventory`)
/// and whatever no longer fits is thrown into the world instead of
/// staying on the now-hidden cursor (no silent loss). Returns whether
/// anything had to be thrown.
fn return_cursor_or_throw(
    inventory: &mut Inventory,
    cursor: &mut Option<ItemStack>,
    player: &Player,
    items: &mut Vec<ItemEntity>,
) -> bool {
    let Some(stack) = cursor.take() else {
        return false;
    };
    match return_stack_to_inventory(inventory, stack) {
        None => false,
        Some(leftover) => throw_stack(leftover, player, items),
    }
}

/// World name from `VOXEL_WORLD` when set (and valid), else `default`.
fn resolve_world_name() -> String {
    match std::env::var("VOXEL_WORLD") {
        Ok(name) if !name.is_empty() => {
            if valid_world_name(&name) {
                name
            } else {
                eprintln!("invalid VOXEL_WORLD {name:?}; falling back to 'default'");
                "default".to_string()
            }
        }
        _ => "default".to_string(),
    }
}

/// `VOXEL_WORLD` present, non-empty and valid (the same validity boot
/// resolution applies in [`resolve_world_name`]): boot straight into the
/// game. An invalid value falls back to `default` AND shows the title,
/// exactly like an unset one.
fn voxel_world_env_present() -> bool {
    matches!(std::env::var("VOXEL_WORLD"), Ok(name) if !name.is_empty() && valid_world_name(&name))
}

/// Canonical difficulty string -> [`Difficulty`] (unknown -> Normal).
fn difficulty_from_canonical(value: &str) -> Difficulty {
    match value.trim().to_ascii_lowercase().as_str() {
        "peaceful" => Difficulty::Peaceful,
        "easy" => Difficulty::Easy,
        "hard" => Difficulty::Hard,
        _ => Difficulty::Normal,
    }
}

fn difficulty_to_canonical(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Peaceful => "peaceful",
        Difficulty::Easy => "easy",
        Difficulty::Normal => "normal",
        Difficulty::Hard => "hard",
    }
}

fn canonical_difficulty(value: &str) -> String {
    difficulty_to_canonical(difficulty_from_canonical(value)).to_string()
}

fn game_mode_from_canonical(value: &str) -> GameMode {
    match value.trim().to_ascii_lowercase().as_str() {
        "creative" => GameMode::Creative,
        _ => GameMode::Survival,
    }
}

/// Random seed for a new world whose seed text was left empty: wall-clock
/// nanoseconds mixed with the pid (no rand crate needed).
fn random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9);
    let pid = std::process::id() as u64;
    nanos ^ pid.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Folder slug for a display name (lowercase, non `[a-z0-9_-]` runs become
/// `-`, edges trimmed). Empty when the name has no slug characters at all.
fn slug_base(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if ch == '_' || ch == '-' {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches(|c| c == '-' || c == '_').to_string()
}

fn truncate_slug(slug: &str, max: usize) -> String {
    slug.chars()
        .take(max)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string()
}

/// Unique folder slug for a new world under `root`: slugified display name
/// truncated to 32 chars, with `-2`, `-3`, ... appended on collision.
fn unique_world_slug(name: &str, root: &Path) -> String {
    let base = slug_base(name);
    let base = if base.is_empty() {
        "mundo".to_string()
    } else {
        base
    };
    let candidate = truncate_slug(&base, 32);
    if !candidate.is_empty() && !root.join(&candidate).exists() {
        return candidate;
    }
    for n in 2.. {
        let suffix = format!("-{n}");
        let keep = 32usize.saturating_sub(suffix.len());
        let mut candidate = truncate_slug(&base, keep.max(1));
        if candidate.is_empty() {
            candidate = "mundo".to_string();
        }
        candidate.push_str(&suffix);
        if !root.join(&candidate).exists() {
            return candidate;
        }
    }
    unreachable!()
}

/// Desired surface present mode for the vsync option: Fifo for vsync,
/// Immediate when supported (and not vsync), otherwise Fifo as fallback.
fn desired_present_mode(vsync: bool, supported: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    if vsync {
        wgpu::PresentMode::Fifo
    } else if supported.contains(&wgpu::PresentMode::Immediate) {
        wgpu::PresentMode::Immediate
    } else {
        wgpu::PresentMode::Fifo
    }
}

/// `worlds_root().parent()/options.json` (parent of a relative `saves`
/// root is empty, yielding `./options.json`).
fn options_path_for_root(root: &Path) -> PathBuf {
    match root.parent() {
        Some(parent) => parent.join("options.json"),
        None => PathBuf::from("options.json"),
    }
}

/// Parses persisted options text into the menu's [`menu::GameOptions`]
/// (serde defaults fill missing fields) and clamps it. The clamped()
/// conversion migrates legacy sensitivity values (< 0.1 rad/px) to the
/// 0.5-2.5 multiplier form.
fn parse_options_text(text: &str) -> Option<menu::GameOptions> {
    serde_json::from_str::<menu::GameOptions>(text)
        .ok()
        .map(|options| options.clamped())
}

/// Tolerant load: any read/parse failure yields defaults; parsed values
/// are clamped into their option ranges (with the legacy sensitivity
/// migration applied by `clamped`).
fn load_options(path: &Path) -> menu::GameOptions {
    let Ok(text) = std::fs::read_to_string(path) else {
        return menu::GameOptions::default();
    };
    parse_options_text(&text).unwrap_or_default()
}

fn save_options_file(path: &Path, options: &menu::GameOptions) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                eprintln!("failed to create options dir {}: {e}", parent.display());
            }
        }
    }
    match serde_json::to_string_pretty(options) {
        Ok(text) => {
            if let Err(e) = std::fs::write(path, text) {
                eprintln!("failed to write options {}: {e}", path.display());
            }
        }
        Err(e) => eprintln!("failed to serialize options: {e}"),
    }
}

/// Builds the `PackInfo` list shown on the Resource Packs page from the
/// discovered packs (all of them, disabled included), in display order:
/// `order` first, then discovery order. `name` is the path `file_name`
/// (lossy), `description` comes from `read_pack_description`, and `enabled`
/// is whether the name is absent from `disabled`.
fn build_pack_infos(disabled: &[String], order: &[String]) -> Vec<PackInfo> {
    order_and_filter_packs(discover_resourcepacks(), &[], order)
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let enabled = !disabled.iter().any(|d| d == &name);
            PackInfo {
                description: read_pack_description(&path),
                enabled,
                name,
            }
        })
        .collect()
}

/// The packs the atlas/texture load consumed, filtered and ordered by the
/// pack options â€” the same list `load_pack_models` must read so models
/// and textures come from the same pack set.
fn filtered_resource_packs(disabled: &[String], order: &[String]) -> Vec<PathBuf> {
    order_and_filter_packs(discover_resourcepacks(), disabled, order)
}

/// Resolves pack block models for every `Block` variant (ids 0..=24):
/// loads `(models, blockstates)` from `packs`, looks each block up by its
/// canonical name minus the `minecraft:` namespace, and keeps every
/// `Some` resolution (water resolves to empty elements â€” the mesher
/// falls back for those). Blocks without a resolvable model stay absent
/// and mesh through `model::fallback_elements`.
fn build_block_models(packs: &[PathBuf]) -> BlockModelSet {
    let (models, blockstates) = load_pack_models(packs);
    let mut set = BlockModelSet::default();
    for id in 0..voxel_skeleton::block::BLOCK_COUNT {
        let block = Block::from_id(id);
        let canonical = block.canonical_name();
        let key = canonical.strip_prefix("minecraft:").unwrap_or(canonical);
        let bs = blockstates.get(key).map(|s| s.as_str());
        if let Some(model) = resolve_block_model(bs, &models, block) {
            set.base.insert(block, model);
        }
        // v1.1.4: generated state tables -> per-state variant models or
        // multipart part lists (generated blocks carry their own table;
        // hand-written blocks keep the encoded-props pick above).
        let Some(table) = voxel_skeleton::blockstate::gen_table(block) else {
            continue;
        };
        let count = table.state_count;
        if !table.parts.is_empty() {
            for state in 0..count {
                let refs = voxel_skeleton::blockstate::state_part_refs(block, state as u8);
                let parts: Vec<ResolvedModel> = refs
                    .iter()
                    .filter_map(|r| resolve_model_ref(r.model, &models, r.x as u32, r.y as u32))
                    .filter(|m| !m.elements.is_empty())
                    .collect();
                set.parts.insert((block, state as u8), parts);
            }
        } else {
            for state in 1..count {
                let Some(variant_key) =
                    voxel_skeleton::blockstate::state_key(block, state as u8)
                else {
                    continue;
                };
                if let Some(model) =
                    resolve_block_model_variant(bs, &models, &variant_key)
                {
                    set.states.insert((block, state as u8), model);
                }
            }
        }
    }
    set
}

/// Opens the first existing `resourcepacks` directory (`<exe_dir>/resourcepacks`
/// before `./resourcepacks`) in Explorer. When neither exists, logs and
/// opens nothing. Never panics.
fn open_resource_packs_folder() {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(shared) = voxel_skeleton::resourcepack::shared_resourcepacks_dir() {
        candidates.push(shared);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("resourcepacks"));
        }
    }
    candidates.push(PathBuf::from("resourcepacks"));
    let Some(dir) = candidates.into_iter().find(|d| d.is_dir()) else {
        eprintln!("resourcepacks folder not found; nothing opened");
        return;
    };
    match std::process::Command::new("explorer").arg(&dir).spawn() {
        Ok(_) => eprintln!("opened resourcepacks folder {}", dir.display()),
        Err(e) => eprintln!("failed to open resourcepacks folder {}: {e}", dir.display()),
    }
}

/// Everything needed to enter a world directory, produced by
/// [`load_world_from`] (the shared T7 boot logic).
struct LoadedWorld {
    name: String,
    seed: u64,
    world: World,
    player: Player,
    survival: Survival,
    /// Total experience points (level derived, never stored).
    xp: u32,
    inventory: Inventory,
    offhand: Option<ItemStack>,
    spawn_pos: [f32; 3],
    time_of_day: u32,
    is_new_world: bool,
    game_mode: GameMode,
    difficulty: String,
    allow_cheats: bool,
}

/// Meta overrides for a brand-new world (from `NewWorldData`): applied
/// only when the directory has no valid meta of its own.
#[derive(Debug, Clone)]
struct NewWorldMeta {
    name: String,
    game_mode: GameMode,
    difficulty: String,
    allow_cheats: bool,
    flat: bool,
}

fn load_world_from(dir: &Path, seed_override: Option<u64>, load_radius: i32) -> LoadedWorld {
    load_world_from_inner(dir, seed_override, load_radius, None)
}

/// In-memory-only backdrop world for the title screen (no directory, never
/// persisted): seed [`EPHEMERAL_SEED`] with the spawn area generated.
fn ephemeral_loaded(load_radius: i32) -> LoadedWorld {
    let mut world = World::new(PANORAMA_SEED);
    // Beta.5.2: synchronous boot area capped â€” streaming fills the
    // render radius in the background (a full-radius synchronous
    // generate froze the first frame for minutes on slow CPUs).
    world.ensure_area(0, 0, load_radius.min(3));
    let spawn = spawn_position(&world);
    LoadedWorld {
        name: String::new(),
        seed: EPHEMERAL_SEED,
        world,
        player: Player::new(spawn),
        survival: Survival::new(),
        xp: 0,
        inventory: Inventory::new(),
        offhand: None,
        spawn_pos: spawn,
        time_of_day: NEW_WORLD_TIME_OF_DAY,
        is_new_world: false,
        game_mode: GameMode::Survival,
        difficulty: "normal".to_string(),
        allow_cheats: false,
    }
}

/// Corrupt-meta quarantine: when the meta load failed/invalid
/// (`meta_ok == false`) AND `dir` has chunk `.bin` files, rename
/// `chunks/` to `chunks-corrupt-backup` (appending `-2`, `-3`, ... if
/// taken) so the orphaned edits are not loaded against a freshly
/// generated seed/meta. Logs loudly on every path that quarantines
/// (and on failure); returns whether a quarantine happened.
fn quarantine_chunks_if_meta_invalid(dir: &Path, meta_ok: bool) -> bool {
    if meta_ok || chunk_file_names(dir).is_empty() {
        return false;
    }
    let chunks = dir.join("chunks");
    let mut backup = dir.join("chunks-corrupt-backup");
    let mut suffix = 2u32;
    while backup.exists() {
        backup = dir.join(format!("chunks-corrupt-backup-{suffix}"));
        suffix += 1;
    }
    match std::fs::rename(&chunks, &backup) {
        Ok(()) => {
            eprintln!(
                "WARNING: world meta in {} is missing/invalid; quarantined saved chunks {} -> {} \
                 (starting a new world in the same folder; edits preserved in the backup)",
                dir.display(),
                chunks.display(),
                backup.display()
            );
            true
        }
        Err(e) => {
            eprintln!(
                "WARNING: world meta in {} is missing/invalid and quarantining chunks {} -> {} \
                 FAILED: {e} (saved chunks will still be scanned)",
                dir.display(),
                chunks.display(),
                backup.display()
            );
            false
        }
    }
}

/// Loads (or generates) the world in `dir`: meta-version-gated, chunks
/// from disk over generated terrain, saved player restored (a saved-dead
/// player fully respawns at spawn, inventory kept), else a fresh spawn
/// with the starter planks (Survival only). `seed_override` and
/// `new_meta` only apply to a world with no valid meta.
fn load_world_from_inner(
    dir: &Path,
    seed_override: Option<u64>,
    load_radius: i32,
    new_meta: Option<NewWorldMeta>,
) -> LoadedWorld {
    let meta = load_meta(dir);
    // Quarantine orphaned chunk edits BEFORE scanning/loading chunks:
    // with no valid meta there is no trustworthy seed to pair them with.
    let _quarantined = quarantine_chunks_if_meta_invalid(dir, meta.is_some());
    let is_new_world = meta.is_none();
    let seed = meta
        .as_ref()
        .map(|m| m.seed)
        .unwrap_or_else(|| seed_override.unwrap_or(DEFAULT_SEED));
    let name = meta.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| {
        match &new_meta {
            Some(creation) if !creation.name.trim().is_empty() => creation.name.clone(),
            _ => dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "default".to_string()),
        }
    });
    let game_mode = meta.as_ref().map(|m| m.game_mode).unwrap_or_else(|| {
        new_meta
            .as_ref()
            .map(|creation| creation.game_mode)
            .unwrap_or(GameMode::Survival)
    });
    // Creative always persists difficulty "normal".
    let difficulty = if game_mode == GameMode::Creative {
        "normal".to_string()
    } else {
        meta.as_ref()
            .map(|m| canonical_difficulty(&m.difficulty))
            .unwrap_or_else(|| {
                new_meta
                    .as_ref()
                    .map(|creation| canonical_difficulty(&creation.difficulty))
                    .unwrap_or_else(|| "normal".to_string())
            })
    };
    let allow_cheats = meta.as_ref().map(|m| m.allow_cheats).unwrap_or_else(|| {
        new_meta
            .as_ref()
            .map(|creation| creation.allow_cheats)
            .unwrap_or(false)
    });
    let flat = meta.as_ref().map(|m| m.flat).unwrap_or_else(|| {
        new_meta
            .as_ref()
            .map(|creation| creation.flat)
            .unwrap_or(false)
    });
    let mut world = World::new(seed);
    world.set_flat(flat);
    if let Some(m) = &meta {
        for sf in &m.furnaces {
            world.set_furnace(
                sf.x,
                sf.y,
                sf.z,
                FurnaceState {
                    input: saved_to_stack(sf.input.clone()),
                    fuel: saved_to_stack(sf.fuel.clone()),
                    output: saved_to_stack(sf.output.clone()),
                    cook_time: sf.cook_time,
                    burn_time: sf.burn_time,
                    burn_max: sf.burn_max,
                },
            );
        }
        for sc in &m.chests {
            let mut state = ChestState::default();
            for (slot, saved) in state.slots.iter_mut().zip(sc.items.iter()) {
                *slot = saved_to_stack(saved.clone());
            }
            world.set_chest(sc.x, sc.y, sc.z, state);
        }
        for ss in &m.signs {
            let mut lines: [String; 4] = Default::default();
            for (slot, saved) in lines.iter_mut().zip(ss.lines.iter()) {
                *slot = saved.clone();
            }
            world.set_sign(
                ss.x,
                ss.y,
                ss.z,
                SignState {
                    lines,
                    rotation: ss.rotation,
                    color: ss.color,
                    glowing: ss.glowing,
                    waxed: ss.waxed,
                },
            );
        }
    }
    for (cx, cz) in chunk_file_names(dir) {
        load_chunk_into(&mut world, dir, cx, cz);
    }

    let (spawn_pos, player, survival, inventory, offhand, time_of_day, xp) = match meta {
        Some(meta) => {
            let (scx, scz) = player_chunk(meta.spawn);
            world.ensure_area(scx, scz, load_radius.min(3));
            let inv = inventory_from_saved(&meta.player.inventory);
            if meta.player.health <= 0.0 {
                eprintln!("saved player in '{}' was dead; full respawn at spawn", meta.name);
                let mut fresh = Survival::new();
                fresh.set_difficulty(difficulty_from_canonical(&difficulty));
                (
                    meta.spawn,
                    Player::new(meta.spawn),
                    fresh,
                    Inventory::new(),
                    None,
                    meta.time_of_day % TICKS_PER_DAY,
                    0,
                )
            } else {
                // Beta.5.3: terrain under a saved position can
                // differ now (regenerated worlds) â€” never restore
                // the player inside solid rock or fully submerged
                // (the "losing HP from absolutely nothing" report:
                // drowning at load on a now-ocean spawn).
                let saved_pos = meta.player.pos;
                let (fx, fy, fz) = (
                    saved_pos[0].floor() as i32,
                    saved_pos[1].floor() as i32,
                    saved_pos[2].floor() as i32,
                );
                let feet_b = world.get_block(fx, fy, fz);
                let head_b = world.get_block(fx, fy + 1, fz);
                let stuck = feet_b.is_solid()
                    || (feet_b == Block::Water && head_b == Block::Water);
                let start_pos = if stuck {
                    eprintln!("saved player position submerged/inside terrain; relocating to spawn");
                    spawn_position(&world)
                } else {
                    saved_pos
                };
                let mut p = Player::new(start_pos);
                p.yaw = meta.player.yaw;
                p.pitch = meta.player.pitch;
                let mut surv = Survival {
                    difficulty: Difficulty::Normal,
                    health: meta.player.health,
                    food: meta.player.food,
                    saturation: meta.player.saturation,
                    exhaustion: meta.player.exhaustion,
                    regen_timer: 0.0,
                    starve_timer: 0.0,
                    invulnerable_time: 0.0,
                    last_hurt: 0.0,
                };
                surv.set_difficulty(difficulty_from_canonical(&difficulty));
                (
                    meta.spawn,
                    p,
                    surv,
                    inv,
                    saved_to_stack(meta.player.offhand),
                    meta.time_of_day % TICKS_PER_DAY,
                    meta.player.xp,
                )
            }
        }
        None => {
            world.ensure_area(0, 0, load_radius.min(3));
            let spawn = spawn_position(&world);
            let mut inv = Inventory::new();
            // Starter planks only in Survival; Creative starts empty and
            // places from the HOTBAR palette instead.
            if game_mode == GameMode::Survival {
                let _ = inv.add_item(Item::Block(Block::Planks), 16);
                inv.selected = 0;
            }
            let mut fresh = Survival::new();
            fresh.set_difficulty(difficulty_from_canonical(&difficulty));
            (
                spawn,
                Player::new(spawn),
                fresh,
                inv,
                None,
                NEW_WORLD_TIME_OF_DAY,
                0,
            )
        }
    };

    LoadedWorld {
        name,
        seed,
        world,
        player,
        survival,
        xp,
        inventory,
        offhand,
        spawn_pos,
        time_of_day,
        is_new_world,
        game_mode,
        difficulty,
        allow_cheats,
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Whether `dir` lives strictly under `root` (canonicalized when possible,
/// lexical fallback) â€” the delete-world safety gate.
fn is_path_under_root(root: &Path, dir: &Path) -> bool {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    dir != root && dir.starts_with(&root)
}

fn player_chunk(pos: [f32; 3]) -> (i32, i32) {
    (
        (pos[0].floor() as i32).div_euclid(16),
        (pos[2].floor() as i32).div_euclid(16),
    )
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 0.0 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        v
    }
}

/// Row-major 4Ã—4 multiply: `out = a * b`.
fn mat_mul(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// Perspective view-projection matching the `Player` basis: forward is
/// `look_dir`, right = normalize(cross(forward, up)) â€” the same right
/// vector `player.rs` uses for movement â€” back = -forward, and the camera
/// up is cross(back, right). Right-handed look-at (view space looks down
/// -Z), perspective with vertical fov `fov_y_deg` (the configured base,
/// sprinting = base + 10 capped at 110, interpolated by the caller),
/// near 0.1, far 1000, wgpu clip
/// depth in [0, 1]. Returned row-major ([row][col]); `render.rs` transposes
/// for the column-major WGSL uniform.
fn view_proj(player: &Player, aspect: f32, fov_y_deg: f32, pt: f32) -> [[f32; 4]; 4] {
    let mut eye = player.render_pos(pt);
    eye[1] += player.render_eye_height(pt);
    look_at_view_proj(
        eye,
        look_dir_yaw_pitch(player.render_yaw(pt), player.render_pitch(pt)),
        aspect,
        fov_y_deg,
    )
}

/// Jar walk-bob pose (`GameRenderer.bobView`): view-space
/// translate + rotX + rotY from the player's bob state, applied
/// to BOTH the world and hand view-projections when the
/// viewBobbing option is on (all perspectives, beta.5.4).
fn bob_view_matrix(player: &Player, pt: f32, enabled: bool) -> [[f32; 4]; 4] {
    if !enabled {
        return [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
    }
    let (tx, ty, roll_deg, pitch_deg) = player.bob_pose(pt);
    // Jar order: translate, then Z roll (sin term, 3x), then X pitch
    // (|cos(a - 0.2)| term, 5x). Applying the roll around X or the
    // pitch around Y (as this did before v1.1.5) reads as a broken,
    // drifting camera while walking.
    let (sz, cz) = roll_deg.to_radians().sin_cos();
    let (sx, cx) = pitch_deg.to_radians().sin_cos();
    let rot_z = [
        [cz, -sz, 0.0, 0.0],
        [sz, cz, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let rot_x = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cx, -sx, 0.0],
        [0.0, sx, cx, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let trans = [
        [1.0, 0.0, 0.0, tx],
        [0.0, 1.0, 0.0, ty],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    mat_mul(trans, mat_mul(rot_z, rot_x))
}

/// Right-handed look-at view-projection from an explicit `eye` and
/// `forward` (the shared core of the player camera and the title
/// panorama camera; see [`view_proj`] for the basis convention).
fn look_at_view_proj(
    eye: [f32; 3],
    forward: [f32; 3],
    aspect: f32,
    fov_y_deg: f32,
) -> [[f32; 4]; 4] {
    let forward = normalize(forward);
    let right = normalize(cross(forward, [0.0, 1.0, 0.0]));
    let back = [-forward[0], -forward[1], -forward[2]];
    let up = cross(back, right);

    let view = [
        [right[0], right[1], right[2], -dot(right, eye)],
        [up[0], up[1], up[2], -dot(up, eye)],
        [back[0], back[1], back[2], -dot(back, eye)],
        [0.0, 0.0, 0.0, 1.0],
    ];

    let f = 1.0 / (fov_y_deg.to_radians() / 2.0).tan();
    let proj = [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, FAR / (NEAR - FAR), (NEAR * FAR) / (NEAR - FAR)],
        [0.0, 0.0, -1.0, 0.0],
    ];

    mat_mul(proj, view)
}

/// Title panorama eye: orbits the spawn point at radius 14, height
/// spawn.y + 6 (the yaw is the App-owned `panorama_yaw`, never the
/// player's facing).
fn panorama_eye(spawn_pos: [f32; 3], yaw: f32) -> [f32; 3] {
    [
        spawn_pos[0] + yaw.sin() * 14.0,
        spawn_pos[1] + 6.0,
        spawn_pos[2] + yaw.cos() * 14.0,
    ]
}

/// Title panorama view-projection: `panorama_eye` looking at
/// spawn + (0, 2, 0), Minecraft-title style.
fn panorama_view_proj(
    spawn_pos: [f32; 3],
    yaw: f32,
    aspect: f32,
    fov_y_deg: f32,
) -> [[f32; 4]; 4] {
    let eye = panorama_eye(spawn_pos, yaw);
    let target = [spawn_pos[0], spawn_pos[1] + 2.0, spawn_pos[2]];
    let forward = [
        target[0] - eye[0],
        target[1] - eye[1],
        target[2] - eye[2],
    ];
    look_at_view_proj(eye, forward, aspect, fov_y_deg)
}

/// Boot fade-out alpha (vanilla `LoadingOverlay`): 1.0 (fully opaque
/// rust splash) at fade start, linearly to 0.0 at [`BOOT_FADE_OUT_MS`].
fn boot_fade_out_alpha(elapsed_ms: u64) -> f32 {
    if elapsed_ms >= BOOT_FADE_OUT_MS {
        0.0
    } else {
        1.0 - elapsed_ms as f32 / BOOT_FADE_OUT_MS as f32
    }
}

/// Panorama gate (v0.35): the splash may only dismiss when the worker
/// has actually enumerated chunks (`required > 0` â€” the old
/// `meshed >= required` check passed trivially at 0/0 before the first
/// batch ran), every loaded chunk in range has a mesh, AND at least
/// one frame with the completed panorama has been presented behind
/// the splash.
fn panorama_meshing_complete(required: usize, meshed: usize, presented: bool) -> bool {
    required > 0 && meshed >= required && presented
}

struct App {
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    config: Option<wgpu::SurfaceConfiguration>,
    renderer: Option<Renderer>,
    world: World,
    player: Player,
    input: InputState,
    inventory: Inventory,
    /// Offhand (left-hand) stack. Session state owned here because
    /// `Inventory` has no offhand slot in this version; `F` swaps it with
    /// the selected hotbar stack and the inventory screen's offhand slot
    /// reaches it through the `slot >= INV_SLOTS` sentinel (the slot itself
    /// is owned by the inventory UI). Persisted in the save since
    /// v0.35.6 (SavedPlayer.offhand).
    offhand_stack: Option<ItemStack>,
    survival: Survival,
    /// Total experience points (level derived via `menu::level_from_total_xp`).
    xp: u32,
    /// Fractional furnace XP banked toward the next whole point.
    xp_fraction: f32,
    world_name: String,
    /// `None` while the ephemeral title backdrop is loaded: every save
    /// path is a no-op in that state, so nothing reaches disk.
    current_world_dir: Option<PathBuf>,
    game_mode: GameMode,
    difficulty: String,
    allow_cheats: bool,
    seed: u64,
    spawn_pos: [f32; 3],
    time_of_day: u32,
    time_accumulator: f32,
    fov_base: f32,
    fov_current: f32,
    /// Vanilla FOV modifier (jar audit: sprint Ã—1.15 target, fly Ã—1.1,
    /// per-tick halving approach, clamped 0.1..=1.5).
    fov_modifier: f32,
    captured: bool,
    last_frame: Instant,
    suspended: bool,
    last_surface_error: Option<String>,
    /// Autosave clock/throttle only: stamped at loading completion, on
    /// autosave failure (retry-arm) and on successful saves. Must never
    /// drive the toast by itself.
    last_autosave: Option<Instant>,
    /// Toast only: stamped ONLY after a successful `save_all`/meta write,
    /// cleared on world switch/load. See [`toast_visible`].
    last_successful_save: Option<Instant>,
    ctrl_left_held: bool,
    ctrl_right_held: bool,
    shift_left_held: bool,
    shift_right_held: bool,
    w_double_tap_sprint: bool,
    last_w_press: Option<Instant>,
    /// Last jump press, for the creative double-tap flight toggle.
    last_space_press: Option<Instant>,
    lmb_held: bool,
    rmb_held: bool,
    /// First-person arm swing countdown (seconds, from [`HAND_SWING_TIME`]
    /// on every left click and block placement). Drives the hand pose; the
    /// first-person hand is only built while it is positive or an item is
    /// held.
    swing_timer: f32,
    eat_progress: f32,
    /// Break-target key: block position + held item identity (`None` held
    /// = bare hand). Changing either restarts break progress.
    break_target: Option<([i32; 3], Option<Item>)>,
    break_progress: f32,
    /// Stack held on the mouse cursor while the inventory is open.
    cursor_stack: Option<ItemStack>,
    /// Crafting cells (2x2 uses 0..4, 3x3 uses 0..9).
    craft_grid: [Option<ItemStack>; 9],
    /// True while the inventory is open in crafting-table mode (3x3).
    crafting_open: bool,
    furnace_open_pos: Option<(i32, i32, i32)>,
    /// Chest block whose 27-slot screen is open (v0.35), if any.
    chest_open_pos: Option<(i32, i32, i32)>,
    /// xorshift64* state for the leaves apple roll (time^pid seeded).
    rng_state: u64,
    menu: Option<GameMenu>,
    egui_ctx: egui::Context,
    options: menu::GameOptions,
    options_path: PathBuf,
    /// Cached pack list for the Resource Packs page: built at boot and
    /// rebuilt only on `ResourcePacksChanged`, never re-read from disk
    /// per frame.
    pack_infos: Vec<PackInfo>,
    /// Block models resolved from the filtered packs at boot and rebuilt
    /// on `ResourcePacksChanged`; empty until the first renderer boot
    /// fills it (meshing then falls back to cube shapes).
    block_models: BlockModelSet,
    /// Item-space quads (held/dropped/third-person) for every block,
    /// derived from `block_models` when they carry elements and from
    /// `model::fallback_elements` otherwise. Rebuilt with `block_models`.
    item_quads: HashMap<Block, Vec<voxel_skeleton::mesher::ItemQuad>>,
    start_at_title: bool,
    quit_requested: bool,
    /// Title panorama orbit angle (radians); drifts only while the
    /// title screen is up and never touches `player.yaw`.
    panorama_yaw: f32,
    loading_center: Option<(i32, i32)>,
    // (bob_phase removed beta.5.4: walk bob lives in Player state,
    // jar-style walkDist/bob with render interpolation.)
    present_modes: Vec<wgpu::PresentMode>,
    /// F3 overlay bookkeeping: frames counted since `fps_window_start`
    /// (0.5 s windows over the existing `last_frame` clock, rolled into
    /// `fps_rolling`) plus the last ~120 raw frame durations (ms) behind
    /// the overlay minigraph. Updated every frame (a few integer ops);
    /// the `DebugInfo` snapshot is built only while F3 is open.
    fps_window_start: Instant,
    fps_window_frames: u32,
    fps_rolling: f32,
    frame_times_ms: VecDeque<f32>,
    /// Light-affected chunks queued for capped remesh (perf).
    pending_remesh: Vec<(i32, i32)>,
    /// Window held focus at least once (alt-tab pause gate).
    was_focused: bool,
    /// F6 static entity preview kind (`None` = off). Debug visual only:
    /// no AI/spawn/collision; cleared on world switch.
    entity_preview: Option<EntityKind>,
    /// Dropped item entities in the world (Q drops + mob drops via
    /// `spawn_dropped_item`). Runtime-only: never saved, cleared on
    /// world switch, despawned at `ITEM_DESPAWN_AGE`.
    item_entities: Vec<ItemEntity>,
    /// Passive mobs alive in the world. Runtime-only: never saved, cleared
    /// on world switch, despawned past `MOB_DESPAWN_DIST`.
    mobs: Vec<Mob>,
    /// Seconds until the next spawn attempt.
    mob_spawn_timer: f32,
    /// Active player status effects (poison/wither/slowness).
    player_effects: PlayerEffects,
    /// xorshift64* state for wander/spawn rolls (seeded from the clock).
    mob_rng: u64,
    /// Short-lived particles (hearts, poofs). Runtime-only, cleared on
    /// world switch.
    particles: Vec<Particle>,
    /// F5 camera perspective (session-ephemeral, never saved).
    perspective: Perspective,
    /// Walk-animation position/speed of the player's own movement, the
    /// same `WalkAnimationState` blend the mobs use (research Â§1): drives
    /// the third-person player pose (limb swing) in F5.
    player_anim_pos: f32,
    player_anim_speed: f32,
    /// Seconds the current world has been played, for
    /// `AnimState.age_ticks` (`age * 20`) on the player pose.
    player_age: f32,
    /// Previous frame's chat-open state (cursor regrab edges).
    chat_open_prev: bool,
    /// LAN v1 (Rust<->Rust): writer to the single peer + event channel.
    net_writer: Option<std::sync::Arc<std::sync::Mutex<std::net::TcpStream>>>,
    net_rx: Option<std::sync::mpsc::Receiver<NetEvent>>,
    /// Java-protocol client session (beta.6.6, env VOXEL_JAVA_SERVER).
    java_writer: Option<voxel_skeleton::java_client::JavaWriter>,
    java_rx: Option<std::sync::mpsc::Receiver<voxel_skeleton::java_client::JavaEvent>>,
    java_addr: Option<String>,
    java_found: Vec<(String, String)>,
    java_disc_rx: Option<std::sync::mpsc::Receiver<(String, String)>>,
    java_disc_started: bool,
    java_in_game: bool,
    /// Server gamemode byte from play login (0 survival, 1 creative,
    /// 2 adventure, 3 spectator); gates creative-slot writes.
    java_gamemode: u8,
    /// Cell currently being dug on the Java server (START sent).
    java_dig_cell: Option<(i32, i32, i32)>,
    /// Mirrored Java players by entity id (rendered like the LAN peer).
    java_players: std::collections::HashMap<i32, RemotePose>,
    java_seq: i32,
    /// Java mirror entities: mob ids are `JAVA_MOB_ID_BASE + java id`,
    /// item-entity spawn positions are tracked until their metadata
    /// (item stack) arrives.
    java_item_pos: std::collections::HashMap<i32, [f32; 3]>,
    /// Last creative slot written to the Java server.
    java_last_creative: Option<(i16, u32, i32)>,
    java_last_carried: i16,
    java_last_tick: Option<Instant>,
    is_lan_client: bool,
    lan_hosting: bool,
    /// TCP port the LAN listener actually bound (25565 unless taken).
    lan_port: u16,
    remote_player: Option<RemotePose>,
    net_pos_acc: f32,
    /// Client handshake deadline: a connect that never receives Hello
    /// (host paused forever, foreign service on the port) fails with a
    /// timeout status instead of hanging on "Conectando..." forever.
    net_connect_deadline: Option<Instant>,
    /// Pressed buttons awaiting release (v0.25): (cell, release-after
    /// instant, unpressed variant). Stone 1.0s, wooden 1.5s (vanilla).
    button_expiries: Vec<((i32, i32, i32), Instant, Block)>,
    /// Pressure plate currently held down by the player (v0.26).
    pressed_plate: Option<(i32, i32, i32)>,
    /// Last melee swing instant for the attack-strength ticker (v0.27).
    last_attack_at: Option<Instant>,
    /// Ambient particle emitter accumulator + water-entry edge (v0.28).
    particle_emit_acc: f32,
    was_in_water: bool,
    /// Live repeater registry (v0.29): positions + pending switches.
    repeater_cells: std::collections::HashSet<(i32, i32, i32)>,
    repeater_pending: std::collections::HashMap<(i32, i32, i32), (bool, Instant)>,
    /// Swim pose blend 0..1 (jar `updateSwimAmount`: Â±0.09/tick).
    swim_amount: f32,
    /// LAN discovery (v0.31): announcer alive flag + player count,
    /// scan results channel and found servers for the MP screen.
    lan_announce_alive: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    lan_announce_players: std::sync::Arc<std::sync::atomic::AtomicU32>,
    lan_found: Vec<(String, String)>,
    lan_scan_rx: Option<std::sync::mpsc::Receiver<Vec<net::LanServer>>>,
    lan_scan_started: Option<Instant>,
    /// LAN item/crack sync (v0.32): drop id counter, last crack stage
    /// sent to the peer, and the peer's current crack to render.
    next_item_id: u64,
    next_mob_id: u64,
    /// Player hurt-flash countdown (0.5s) + last-seen health (v0.33).
    player_hurt_timer: f32,
    player_prev_health: f32,
    break_sent: Option<([i32; 3], u8)>,
    remote_crack: Option<([i32; 3], u8)>,
    /// Staged boot (v0.31): 0=world, 1=atlas, 2=renderer+menu,
    /// 3=repeater scan, 4=panorama meshing (splash still on top),
    /// 5=fade-out (vanilla 1000 ms), 6=done. The rust-orange loading
    /// screen draws between stages so startup never looks frozen.
    boot_stage: u8,
    /// True after the first frame actually presented (beta.5.2:
    /// boot stages only run after the splash has painted once, so
    /// a slow stage 0 world load no longer leaves a white window).
    boot_painted: bool,
    boot_env_present: bool,
    boot_dir: Option<PathBuf>,
    boot_atlas: Option<(voxel_skeleton::texture::AtlasImage, HashMap<String, DynamicImage>)>,
    /// CPU copy of the composed atlas (v0.35.1): retained so held flat
    /// items can be extruded by their alpha silhouette (vanilla
    /// `builtin/generated` slab) without a GPU readback.
    atlas_image: Option<voxel_skeleton::texture::AtlasImage>,
    boot_started: Instant,
    boot_pano_frac: f32,
    /// True once a frame presenting the fully-meshed panorama has
    /// been submitted behind the splash (stage-4 gate, see
    /// [`panorama_meshing_complete`]).
    boot_pano_presented: bool,
    /// Fade-out start for stage 5 (title boot only; `None` = no fade).
    boot_fade_started: Option<Instant>,
    /// Live arrows (player + skeleton shots); runtime-only.
    arrows: Vec<Arrow>,
    bow_charging: bool,
    bow_charge: f32,
    /// Lagged body yaw (degrees, player-yaw convention) for the
    /// third-person model: chases the look yaw per Â§2.2. `None` until the
    /// first world tick (snaps to the look yaw then).
    body_yaw_deg: Option<f32>,
    body_tick_acc: f32,
    /// Real pixel size of each uploaded entity texture layer
    /// `(kind, wool_layer)`, filled at boot/reload for UV scaling.
    entity_texture_sizes: HashMap<(EntityKind, bool), (u32, u32)>,
    /// Slim-model flag of the currently resolved player skin (winning
    /// pack key or sibling `skin-model.txt`; wide for pack steve, a
    /// flag-less file and the procedural fallback). Filled from
    /// `upload_entity_textures` at boot/reload and drives both the F5
    /// third-person geometry and the inventory doll's slim arms. The
    /// skin texture itself stays cached under `(PlayerWide, false)`.
    player_skin_slim: bool,
}

impl App {
    fn new() -> Self {
        let root = worlds_root();
        let options_path = options_path_for_root(&root);
        let options = load_options(&options_path);
        let pack_infos = build_pack_infos(&options.disabled_packs, &options.pack_order);
        let load_radius = options.render_distance + 1;
        let env_present = voxel_world_env_present();
        // v0.31 staged boot: the world load itself runs in boot stage 0
        // (after the window + loading screen exist), not here.
        let boot_dir = if env_present {
            let name = resolve_world_name();
            Some(ensure_world_dir(&root, &name).unwrap_or_else(|e| {
                eprintln!("failed to create world dir for '{name}': {e}");
                root.join(&name)
            }))
        } else {
            None
        };
        let loading_center = None;

        let mut app = Self {
            window: None,
            surface: None,
            device: None,
            queue: None,
            config: None,
            renderer: None,
            // Placeholders until boot stage 0 assigns the loaded world.
            world: World::new(EPHEMERAL_SEED),
            player: Player::new([8.5, 80.0, 8.5]),
            input: InputState::default(),
            inventory: Inventory::new(),
            offhand_stack: None,
            survival: Survival::new(),
            xp: 0,
            xp_fraction: 0.0,
            world_name: String::new(),
            current_world_dir: None,
            game_mode: GameMode::Survival,
            difficulty: "normal".to_string(),
            allow_cheats: false,
            seed: EPHEMERAL_SEED,
            spawn_pos: [8.5, 80.0, 8.5],
            time_of_day: NEW_WORLD_TIME_OF_DAY,
            time_accumulator: 0.0,
            fov_base: options.fov as f32,
            fov_current: options.fov as f32,
            fov_modifier: 1.0,
            captured: false,
            last_frame: Instant::now(),
            suspended: false,
            last_surface_error: None,
            last_autosave: None,
            last_successful_save: None,
            ctrl_left_held: false,
            ctrl_right_held: false,
            shift_left_held: false,
            shift_right_held: false,
            w_double_tap_sprint: false,
            last_w_press: None,
            last_space_press: None,
            lmb_held: false,
            rmb_held: false,
            swing_timer: 0.0,
            eat_progress: 0.0,
            break_target: None,
            break_progress: 0.0,
            cursor_stack: None,
            craft_grid: [None; 9],
            crafting_open: false,
            furnace_open_pos: None,
            chest_open_pos: None,
            rng_state: random_seed(),
            menu: None,
            egui_ctx: egui::Context::default(),
            options,
            options_path,
            pack_infos,
            block_models: BlockModelSet::default(),
            item_quads: HashMap::new(),
            start_at_title: !env_present,
            quit_requested: false,
            panorama_yaw: 0.0,
            loading_center,
            // bob_phase removed (beta.5.4)
            present_modes: Vec::new(),
            fps_window_start: Instant::now(),
            fps_window_frames: 0,
            fps_rolling: 0.0,
            frame_times_ms: VecDeque::new(),
            pending_remesh: Vec::new(),
            was_focused: false,
            entity_preview: None,
            item_entities: Vec::new(),
            mobs: Vec::new(),
            particles: Vec::new(),
            mob_spawn_timer: 1.0,
            player_effects: PlayerEffects::default(),
            mob_rng: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9_7F4A_7C15)
                | 1,
            perspective: Perspective::default(),
            player_anim_pos: 0.0,
            player_anim_speed: 0.0,
            player_age: 0.0,
            chat_open_prev: false,
            net_writer: None,
            net_rx: None,
            java_writer: None,
            java_rx: None,
            java_addr: std::env::var("VOXEL_JAVA_SERVER")
                .ok()
                .filter(|v| !v.is_empty()),
            java_found: Vec::new(),
            java_disc_rx: None,
            java_disc_started: false,
            java_in_game: false,
            java_gamemode: 0,
            java_dig_cell: None,
            java_players: std::collections::HashMap::new(),
            java_seq: 0,
            java_item_pos: std::collections::HashMap::new(),
            java_last_creative: None,
            java_last_carried: -1,
            java_last_tick: None,
            is_lan_client: false,
            lan_hosting: false,
            lan_port: net::LAN_PORT,
            remote_player: None,
            net_pos_acc: 0.0,
            net_connect_deadline: None,
            button_expiries: Vec::new(),
            pressed_plate: None,
            last_attack_at: None,
            particle_emit_acc: 0.0,
            was_in_water: false,
            repeater_cells: std::collections::HashSet::new(),
            repeater_pending: std::collections::HashMap::new(),
            swim_amount: 0.0,
            lan_announce_alive: None,
            lan_announce_players: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(1)),
            lan_found: Vec::new(),
            lan_scan_rx: None,
            lan_scan_started: None,
            next_item_id: 1,
            next_mob_id: 1,
            player_hurt_timer: 0.0,
            player_prev_health: 20.0,
            break_sent: None,
            remote_crack: None,
            boot_stage: 0,
            boot_painted: false,
            boot_env_present: env_present,
            boot_dir,
            boot_atlas: None,
            atlas_image: None,
            boot_started: Instant::now(),
            boot_pano_frac: 0.0,
            boot_pano_presented: false,
            boot_fade_started: None,
            arrows: Vec::new(),
            bow_charging: false,
            bow_charge: 0.0,
            body_yaw_deg: None,
            body_tick_acc: 0.0,
            entity_texture_sizes: HashMap::new(),
            player_skin_slim: false,
        };
        // Boot stage 0 (in the event loop) assigns the world and writes
        // fresh-world meta; never let any initial state show the toast.
        app.last_successful_save = None;
        app
    }

    fn screen(&self) -> Option<Screen> {
        self.menu.as_ref().and_then(|menu| menu.screen())
    }

    fn set_screen(&mut self, screen: Option<Screen>) {
        if let Some(menu) = &mut self.menu {
            menu.set_screen(screen);
        }
    }

    /// Load radius = render distance + 1 (see the constants note above).
    fn load_radius(&self) -> i32 {
        effective_render_distance(self.options.render_distance) + 1
    }

    /// Mesh-scan radius = render distance (matches `renderer.set_draw_radius`).
    fn mesh_scan_radius(&self) -> i32 {
        effective_render_distance(self.options.render_distance)
    }

    /// Ambient occlusion after the software-adapter cap: the per-vertex AO
    /// sampling is one of the heaviest CPU costs in the mesher, so WARP
    /// meshes without it.
    fn ao_enabled(&self) -> bool {
        self.options.graphics_ao() && !software_adapter()
    }

    fn is_creative(&self) -> bool {
        self.game_mode == GameMode::Creative
    }

    fn fresh_survival(&self) -> Survival {
        let mut survival = Survival::new();
        survival.set_difficulty(difficulty_from_canonical(&self.difficulty));
        survival
    }

    /// Centralized input reset, reused on Esc/pause, death, focus loss,
    /// inventory open and world switches: clears held movement/sprint
    /// keys, LMB and the crack overlay so nothing sticks across screens.
    fn reset_input(&mut self) {
        self.input = InputState::default();
        self.ctrl_left_held = false;
        self.ctrl_right_held = false;
        self.shift_left_held = false;
        self.shift_right_held = false;
        self.w_double_tap_sprint = false;
        self.last_w_press = None;
        self.last_space_press = None;
        self.lmb_held = false;
        self.rmb_held = false;
        self.eat_progress = 0.0;
        self.player.sprinting = false;
        self.player.sneaking = false;
        self.reset_breaking();
    }

    fn open_pause(&mut self) {
        self.reset_input();
        self.release_cursor();
        self.set_screen(Some(Screen::Paused));
    }

    fn open_inventory(&mut self) {
        self.open_inventory_mode(false);
    }

    /// Opens the inventory in crafting-table mode (3x3 grid).
    fn open_furnace(&mut self, pos: (i32, i32, i32)) {
        self.reset_input();
        self.release_cursor();
        self.crafting_open = false;
        self.chest_open_pos = None;
        self.furnace_open_pos = Some(pos);
        self.set_screen(Some(Screen::Inventory));
    }

    /// Vanilla chest opening rule: a chest cannot be opened when the
    /// block above it occludes (full opaque cube or another chest) â€”
    /// `ChestBlock` checks `canOcclude` on the cell above and refuses
    /// the GUI. Returns whether the screen opened.
    fn can_open_chest(&self, pos: (i32, i32, i32)) -> bool {
        let above = self.world.get_block(pos.0, pos.1 + 1, pos.2);
        !(above.is_opaque() || above.is_chest())
    }

    fn open_chest(&mut self, pos: (i32, i32, i32)) {
        if self.world.get_block(pos.0, pos.1, pos.2).is_chest() && !self.can_open_chest(pos) {
            return;
        }
        self.reset_input();
        self.release_cursor();
        self.crafting_open = false;
        self.furnace_open_pos = None;
        self.chest_open_pos = Some(pos);
        // Materialize the (possibly fresh) chest state so the screen
        // always has its 27 slots to paint against.
        self.world.chest_mut(pos.0, pos.1, pos.2);
        self.set_screen(Some(Screen::Inventory));
    }

    fn open_crafting_table(&mut self) {
        self.open_inventory_mode(true);
    }

    fn open_inventory_mode(&mut self, crafting_table: bool) {
        self.reset_input();
        self.release_cursor();
        self.crafting_open = crafting_table;
        self.set_screen(Some(Screen::Inventory));
    }

    /// Returns the cursor stack and any craft-grid leftovers to the
    /// inventory. Whatever still does not fit stays exactly where it was
    /// (cursor cell / grid cell) and reappears on the next open â€” it
    /// never vanishes.
    fn return_cursor_and_grid(&mut self) {
        if let Some(stack) = self.cursor_stack.take() {
            self.cursor_stack = return_stack_to_inventory(&mut self.inventory, stack);
        }
        for cell in &mut self.craft_grid {
            if let Some(stack) = cell.take() {
                *cell = return_stack_to_inventory(&mut self.inventory, stack);
            }
        }
    }

    /// Closes the inventory screen (Esc/E): the carried stack goes back
    /// to the inventory and its overflow is thrown into the world
    /// (vanilla `placeItemBackInInventory`, never silently kept on the
    /// hidden cursor); grid leftovers return as before; the
    /// crafting-table flag clears and play resumes.
    fn close_inventory(&mut self) {
        return_cursor_or_throw(
            &mut self.inventory,
            &mut self.cursor_stack,
            &self.player,
            &mut self.item_entities,
        );
        for cell in &mut self.craft_grid {
            if let Some(stack) = cell.take() {
                *cell = return_stack_to_inventory(&mut self.inventory, stack);
            }
        }
        self.crafting_open = false;
        self.furnace_open_pos = None;
        self.chest_open_pos = None;
        self.reset_input();
        self.set_screen(None);
        self.grab_cursor();
    }

    /// Survival + RMB held + apple selected + food < 20: eating owns the
    /// frame (no placing, no breaking) until the button releases, the
    /// slot changes, or a screen opens.
    fn is_eating_candidate(&self) -> bool {
        !self.is_creative()
            && self.rmb_held
            && self.survival.food < 20
            && self
                .inventory
                .selected_stack()
                .map(|stack| stack.item.food_value().is_some())
                .unwrap_or(false)
    }

    /// Advances the held-RMB eating progress; at [`EAT_SECONDS`] the
    /// apple is eaten via [`try_eat`]. Any frame that is not an eating
    /// candidate zeroes the progress (release / slot change / screen).
    fn update_eating(&mut self, dt: f32) {
        if !self.is_eating_candidate() {
            self.eat_progress = 0.0;
            return;
        }
        self.eat_progress += dt;
        // Crumbs at the mouth while eating (vanilla item-use particles).
        if mob_rand(&mut self.rng_state) % 1000 < (dt * 12000.0) as u64 {
            let eye = self.player.eye_pos();
            let look = self.player.look_dir();
            let pos = [
                eye[0] + look[0] * 0.4,
                eye[1] - 0.15 + look[1] * 0.4,
                eye[2] + look[2] * 0.4,
            ];
            spawn_particle_ex(
                &mut self.particles,
                ParticleKind::BlockDebris,
                pos,
                [look[0] * 0.3, -0.4, look[2] * 0.3],
                0.5,
                Some(Item::Apple.icon_tile()),
            );
        }
        if self.eat_progress >= EAT_SECONDS {
            self.eat_progress = 0.0;
            try_eat(&mut self.inventory, &mut self.survival);
        }
    }

    /// Spawn API for dropped items (mob drops in T3, and any future
    /// world spawner): spawns `count` of `item` (clamped to 1..=64;
    /// tools always 1 at full durability) at `pos` â€” the entity centre
    /// (not feet) â€” with velocity `vel` (blocks/s). Returns false only
    /// for `Block(Air)`.
    // Consumed by the mob task (T3) drops; unused until that lands.
    #[allow(dead_code)]
    /// Assigns sync ids to entities appended since `before` and
    /// broadcasts them (drop sync for the peer).
    fn assign_and_broadcast_new_drops(&mut self, before: usize) {
        let mut msgs = Vec::new();
        for e in self.item_entities.iter_mut().skip(before) {
            if e.id == 0 {
                e.id = self.next_item_id;
                self.next_item_id += 1;
                msgs.push(net::NetMsg::DropItem {
                    id: e.id,
                    item: e.stack.item.canonical_name().to_string(),
                    count: e.stack.count,
                    pos: e.pos,
                    vel: e.vel,
                });
            }
        }
        if self.net_writer.is_some() {
            for m in msgs {
                self.net_send(m);
            }
        }
    }

    fn spawn_dropped_item(
        &mut self,
        item: Item,
        count: u8,
        pos: [f32; 3],
        vel: [f32; 3],
    ) -> bool {
        let before = self.item_entities.len();
        let pushed = push_item_entity(
            &mut self.item_entities,
            ItemStack::new(item, count),
            pos,
            vel,
        );
        if pushed {
            self.assign_and_broadcast_new_drops(before);
        }
        pushed
    }

    /// Stack-exact variant of [`App::spawn_dropped_item`]: preserves a
    /// tool's durability (the Q drop path). Counts still clamp to
    /// 1..=64 (tools 1). `pos` is the entity centre (not feet).
    #[allow(dead_code)]
    fn spawn_dropped_stack(&mut self, stack: ItemStack, pos: [f32; 3], vel: [f32; 3]) -> bool {
        let before = self.item_entities.len();
        let pushed = push_item_entity(&mut self.item_entities, stack, pos, vel);
        if pushed {
            self.assign_and_broadcast_new_drops(before);
        }
        pushed
    }

    /// Q: drops one unit of the selected hotbar stack into the world
    /// (survival and creative alike; see [`drop_selected_item`]).
    fn drop_selected_hotbar_item(&mut self) -> bool {
        let before = self.item_entities.len();
        let dropped = drop_selected_item(&mut self.inventory, &self.player, &mut self.item_entities);
        if dropped {
            self.assign_and_broadcast_new_drops(before);
        }
        dropped
    }

    /// Q with a held cursor stack (inventory screen): tosses one unit of
    /// the carried stack into the world (see [`drop_cursor_item`]).
    fn drop_cursor_hotbar_item(&mut self) -> bool {
        let before = self.item_entities.len();
        let dropped = drop_cursor_item(&mut self.cursor_stack, &self.player, &mut self.item_entities);
        if dropped {
            self.assign_and_broadcast_new_drops(before);
        }
        dropped
    }

    /// Outside-click with a held cursor stack: throws the whole stack
    /// into the world (see [`throw_cursor_stack`]).
    fn drop_cursor_stack(&mut self) -> bool {
        let before = self.item_entities.len();
        let dropped = throw_cursor_stack(&mut self.cursor_stack, &self.player, &mut self.item_entities);
        if dropped {
            self.assign_and_broadcast_new_drops(before);
        }
        dropped
    }

    /// Whether the pointer is over the open container panel (the egui
    /// menu window) rather than the dimmed backdrop.
    fn pointer_over_panel(&self) -> bool {
        let pos = self.egui_ctx.input(|i| i.pointer.interact_pos());
        press_over_panel(pos.and_then(|pos| self.egui_ctx.layer_id_at(pos)))
    }

    /// Per-frame item physics + pickup (play only; frozen with the rest
    /// of gameplay while a screen is open).
    fn tick_item_entities(&mut self, dt: f32) {
        let before: Vec<u64> = self
            .item_entities
            .iter()
            .map(|e| e.id)
            .filter(|&id| id != 0)
            .collect();
        update_item_entities(
            &self.world,
            &mut self.item_entities,
            &mut self.inventory,
            self.player.pos,
            dt,
        );
        // v0.32: anything that left the world (picked up / despawned)
        // tells the peer to remove its copy.
        if self.net_writer.is_some() {
            for id in before {
                if !self.item_entities.iter().any(|e| e.id == id) {
                    self.net_send(net::NetMsg::PickupItem { id });
                }
            }
        }
    }

    /// Per-frame mob simulation + spawn attempts (play only).
    /// Shared death rewards (melee, arrows, blasts): XP in survival,
    /// poof particles, and the drop table as item entities.
    /// Right-click with a spawn egg held: spawn the mob on the aimed
    /// block's face (or 3 blocks ahead when aiming at nothing) and
    /// consume one egg outside creative (vanilla use semantics,
    /// minus baby-on-mob which lands with the breeding slice).
    fn use_spawn_egg(&mut self, kind: EntityKind) {
        let pos = match self.aim_hit() {
            Some(hit) => {
                let c = [
                    hit.block[0] + hit.normal[0],
                    hit.block[1] + hit.normal[1],
                    hit.block[2] + hit.normal[2],
                ];
                [c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5]
            }
            None => {
                let (sin_yaw, cos_yaw) = self.player.yaw.sin_cos();
                let (ax, az) = (
                    self.player.pos[0] + sin_yaw * 3.0,
                    self.player.pos[2] + cos_yaw * 3.0,
                );
                self.world.ensure_chunk(
                    (ax.floor() as i32).div_euclid(16),
                    (az.floor() as i32).div_euclid(16),
                );
                ground_feet(&self.world, ax, az)
            }
        };
        let mut mob = make_mob(kind, pos, self.player.yaw.to_degrees());
        mob.id = self.next_mob_id;
        self.next_mob_id += 1;
        if self.lan_hosting && self.net_writer.is_some() {
            self.net_send(net::NetMsg::MobSpawn {
                id: mob.id,
                kind: format!("{:?}", mob.kind),
                pos: mob.pos,
                yaw: mob.yaw,
            });
        }
        self.mobs.push(mob);
        if !self.is_creative() {
            self.inventory.decrement_selected();
        }
    }

    /// Flint and steel (beta.5.4): click a face to ignite it â€”
    /// fire on the adjacent air cell, or detonate aimed TNT.
    /// Wear is charged like vanilla (1 per use, 64 uses total).
    fn use_flint_and_steel(&mut self) {
        let Some(hit) = self.aim_hit() else {
            return;
        };
        let target = self.world.get_block(hit.block[0], hit.block[1], hit.block[2]);
        if target == Block::Tnt {
            self.inventory.damage_selected_tool();
            self.explode([
                hit.block[0] as f32 + 0.5,
                hit.block[1] as f32 + 0.5,
                hit.block[2] as f32 + 0.5,
            ]);
            return;
        }
        let c = [
            hit.block[0] + hit.normal[0],
            hit.block[1] + hit.normal[1],
            hit.block[2] + hit.normal[2],
        ];
        if self.world.get_block(c[0], c[1], c[2]) == Block::Air {
            self.world.set_block(c[0], c[1], c[2], Block::Fire);
            self.inventory.damage_selected_tool();
        }
    }

    fn mob_death_rewards(&mut self, kind: EntityKind, size: u8, pos: [f32; 3]) {
        let roll = mob_rand(&mut self.mob_rng);
        if !self.is_creative() {
            self.xp = self.xp.saturating_add(mob_xp(kind, roll));
        }
        for k in 0..6 {
            spawn_particle(
                &mut self.particles,
                ParticleKind::Poof,
                pos,
                self.mob_rng.wrapping_add(k),
            );
        }
        // Slime split (vanilla): a size>1 slime bursts into four of
        // the next size down and drops nothing itself; size-1 slimes
        // drop their balls below.
        if matches!(kind, EntityKind::Slime | EntityKind::MagmaCube) && size > 1 {
            for (ox, oz) in [(0.3f32, 0.3f32), (-0.3, 0.3), (0.3, -0.3), (-0.3, -0.3)] {
                let mut child = make_mob(
                    kind,
                    [pos[0] + ox, pos[1], pos[2] + oz],
                    mob_rand_f32(&mut self.mob_rng) * 360.0,
                );
                child.size = size / 2;
                child.id = self.next_mob_id;
                self.next_mob_id += 1;
                if self.lan_hosting && self.net_writer.is_some() {
                    self.net_send(net::NetMsg::MobSpawn {
                        id: child.id,
                        kind: format!("{:?}", child.kind),
                        pos: child.pos,
                        yaw: child.yaw,
                    });
                }
                self.mobs.push(child);
            }
            return;
        }
        if !self.is_creative() {
            for (item, count) in mob_drops(kind, roll) {
                let vel = drop_toss(&mut self.rng_state);
                self.spawn_dropped_item(item, count, pos, vel);
            }
        }
    }

    /// Creeper blast: radius-3 terrain destruction (bedrock immune),
    /// distance-scaled damage + knockback to player and mobs, chunk
    /// remesh in parallel, LAN broadcast per changed block.
    fn explode(&mut self, centre: [f32; 3]) {
        let (cx0, cy0, cz0) = (
            centre[0].floor() as i32,
            centre[1].floor() as i32,
            centre[2].floor() as i32,
        );
        let mut chunks: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();
        let mut destroyed_tiles: Vec<Block> = Vec::new();
        for x in cx0 - 3..=cx0 + 3 {
            for y in cy0 - 3..=cy0 + 3 {
                for z in cz0 - 3..=cz0 + 3 {
                    let d2 = ((x - cx0) as f32).powi(2)
                        + ((y - cy0) as f32).powi(2)
                        + ((z - cz0) as f32).powi(2);
                    if d2 > 9.0 {
                        continue;
                    }
                    let b = self.world.get_block(x, y, z);
                    if b == Block::Air || b == Block::Bedrock {
                        continue;
                    }
                    if self.world.set_block(x, y, z, Block::Air) {
                        // Destroyed containers spill their contents
                        // (v0.35.8: like hand-breaking; nothing is
                        // silently deleted with the block).
                        let cpos = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
                        if b.is_chest_like_container() {
                            if let Some(state) = self.world.take_chest(x, y, z) {
                                for stack in state.slots.into_iter().flatten() {
                                    let vel = drop_toss(&mut self.rng_state);
                                    self.spawn_dropped_stack(stack, cpos, vel);
                                }
                            }
                        }
                        if b == Block::Furnace {
                            if let Some(state) = self.world.take_furnace(x, y, z) {
                                for stack in [state.input, state.fuel, state.output]
                                    .into_iter()
                                    .flatten()
                                {
                                    let vel = drop_toss(&mut self.rng_state);
                                    self.spawn_dropped_stack(stack, cpos, vel);
                                }
                            }
                        }
                        if destroyed_tiles.len() < 24 {
                            destroyed_tiles.push(b);
                        }
                        chunks.insert((
                            x.div_euclid(voxel_skeleton::world::CHUNK_X as i32),
                            z.div_euclid(voxel_skeleton::world::CHUNK_Z as i32),
                        ));
                        self.net_send(net::NetMsg::Block {
                            x,
                            y,
                            z,
                            block: Block::Air.id(),
                        });
                    }
                }
            }
        }
        let dist_to = |p: [f32; 3]| {
            ((p[0] - centre[0]).powi(2)
                + (p[1] - centre[1]).powi(2)
                + (p[2] - centre[2]).powi(2))
            .sqrt()
        };
        // Jar-audit explosion (creeper radius 3): impact =
        // (1 âˆ’ dist/2R)Â·exposure; damage = ((impactÂ²+impact)/2)Â·7Â·2R+1
        // (point-blank exposure 1 â†’ 43). Exposure approximated by a
        // centre-to-target segment sample (blocked â†’ 0.25).
        let radius = 3.0f32;
        let exposure_of = |target: [f32; 3]| -> f32 {
            let steps = 12;
            for s in 1..steps {
                let t = s as f32 / steps as f32;
                let p = [
                    centre[0] + (target[0] - centre[0]) * t,
                    centre[1] + (target[1] - centre[1]) * t,
                    centre[2] + (target[2] - centre[2]) * t,
                ];
                if self
                    .world
                    .get_block(p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32)
                    .is_opaque()
                {
                    return 0.25;
                }
            }
            1.0
        };
        let blast = |d: f32, exposure: f32| -> f32 {
            let impact = (1.0 - d / (2.0 * radius)).max(0.0) * exposure;
            ((impact * impact + impact) * 0.5) * 7.0 * (2.0 * radius) + 1.0
        };
        if !self.is_creative() {
            let pc = [
                self.player.pos[0],
                self.player.pos[1] + 0.9,
                self.player.pos[2],
            ];
            let d = dist_to(pc);
            if d < 2.0 * radius {
                let exposure = exposure_of(pc);
                self.survival.damage(blast(d, exposure));
                let kb = (1.0 - d / (2.0 * radius)).max(0.0) * exposure;
                let dn = d.max(1e-3);
                self.player.vel[0] += (pc[0] - centre[0]) / dn * kb;
                self.player.vel[1] += (pc[1] - centre[1]) / dn * kb;
                self.player.vel[2] += (pc[2] - centre[2]) / dn * kb;
            }
        }
        let mut dead: Vec<usize> = Vec::new();
        for (i, m) in self.mobs.iter_mut().enumerate() {
            if m.death_timer > 0.0 {
                continue;
            }
            let mc = [m.pos[0], m.pos[1] + 0.9, m.pos[2]];
            let d = dist_to(mc);
            if d < 2.0 * radius {
                let exposure = exposure_of(mc);
                let applied = mob_hurt(m, blast(d, exposure));
                m.health -= applied;
                m.hurt_timer = MOB_HURT_TIME;
                if applied > 0.0 {
                    let kb = (1.0 - d / (2.0 * radius)).max(0.0) * exposure;
                    let dn = d.max(1e-3);
                    m.vel[0] += (mc[0] - centre[0]) / dn * kb;
                    m.vel[1] += (mc[1] - centre[1]) / dn * kb;
                    m.vel[2] += (mc[2] - centre[2]) / dn * kb;
                }
                if m.health <= 0.0 {
                    m.death_timer = MOB_DEATH_TIME;
                    dead.push(i);
                }
            }
        }
        for i in dead {
            let (kind, size, pos) = {
                let m = &self.mobs[i];
                (m.kind, m.size, [m.pos[0], m.pos[1] + 0.4, m.pos[2]])
            };
            self.mob_death_rewards(kind, size, pos);
        }
        self.world.apply_light_dirty();
        let coords: Vec<(i32, i32)> = chunks.into_iter().collect();
        for ((cx, cz), mesh) in self.mesh_chunks_parallel(&coords) {
            if let Some(renderer) = &mut self.renderer {
                renderer.set_chunk_mesh(cx, cz, &mesh);
            }
        }
        for k in 0..24 {
            spawn_particle(
                &mut self.particles,
                ParticleKind::Poof,
                centre,
                self.rng_state.wrapping_add(k),
            );
        }
        // v0.28: debris in the destroyed blocks' own textures + smoke.
        for (k, blk) in destroyed_tiles.iter().enumerate() {
            spawn_block_break_particles(
                &mut self.particles,
                *blk,
                centre,
                self.rng_state.wrapping_add(0xDEB0 + k as u64),
            );
            spawn_particle_ex(
                &mut self.particles,
                ParticleKind::Smoke,
                centre,
                [0.0, 1.2, 0.0],
                1.6,
                None,
            );
        }
    }

    /// Releases a charged bow shot (survival consumes one arrow).
    fn fire_player_arrow(&mut self) {
        // Jar audit bow power: f = chargeTicks/20 (our bow_charge is
        // already that fraction at 1.0/s), power = min((fÂ²+2f)/3, 1);
        // a shot under 0.1 power fizzles WITHOUT consuming the arrow.
        let f = self.bow_charge.clamp(0.0, 1.0);
        let power = ((f * f + 2.0 * f) / 3.0).min(1.0);
        if power < 0.1 {
            return;
        }
        if !self.is_creative() {
            let mut consumed = false;
            for slot in self.inventory.slots.iter_mut() {
                if let Some(st) = slot {
                    if st.item == Item::Arrow && st.count >= 1 {
                        st.count -= 1;
                        if st.count == 0 {
                            *slot = None;
                        }
                        consumed = true;
                        break;
                    }
                }
            }
            if !consumed {
                return;
            }
        }
        let eye = self.player.eye_pos();
        let dir = self.player.look_dir();
        let speed = power * 3.0;
        self.arrows.push(Arrow {
            pos: [
                eye[0] + dir[0] * 0.5,
                eye[1] + dir[1] * 0.5,
                eye[2] + dir[2] * 0.5,
            ],
            vel: [dir[0] * speed, dir[1] * speed, dir[2] * speed],
            from_player: true,
            stuck: false,
            age: 0.0,
            base_damage: 2.0,
            effect: 0,
        });
        if !self.is_creative() {
            self.inventory.damage_selected_tool();
        }
    }

    /// Furnace simulation: burn fuel, smelt input into output (10 s per
    /// item, vanilla), light emission toggles mark the chunk light-dirty.
    fn tick_furnaces(&mut self, dt: f32) {
        let positions: Vec<(i32, i32, i32)> = self.world.furnaces().keys().copied().collect();
        for (x, y, z) in positions {
            if self.world.get_block(x, y, z) != Block::Furnace {
                self.world.take_furnace(x, y, z);
                continue;
            }
            let was_lit = self.world.furnace_lit(x, y, z);
            let mut contents_changed = false;
            {
                let f = self.world.furnace_mut(x, y, z);
                if f.burn_time > 0.0 {
                    f.burn_time = (f.burn_time - dt).max(0.0);
                }
                let result = f.input.and_then(|s| smelt_result(s.item));
                let can_smelt = result.is_some()
                    && f.output
                        .map(|o| o.item == result.unwrap() && o.count < 64)
                        .unwrap_or(true);
                if f.burn_time <= 0.0 && can_smelt {
                    if let Some(fuel) = f.fuel {
                        let secs = fuel_seconds(fuel.item);
                        if secs > 0.0 {
                            f.burn_time = secs;
                            f.burn_max = secs;
                            if fuel.count <= 1 {
                                f.fuel = None;
                            } else if let Some(s2) = f.fuel.as_mut() {
                                s2.count -= 1;
                            }
                        }
                    }
                }
                if f.burn_time > 0.0 && can_smelt {
                    f.cook_time += dt;
                    if f.cook_time >= 10.0 {
                        f.cook_time = 0.0;
                        let result = result.expect("can_smelt checked");
                        self.xp_fraction += smelt_xp(f.input.map(|s| s.item));
                        while self.xp_fraction >= 1.0 {
                            self.xp_fraction -= 1.0;
                            self.xp += 1;
                        }
                        if let Some(inp) = f.input.as_mut() {
                            inp.count -= 1;
                            if inp.count == 0 {
                                f.input = None;
                            }
                        }
                        if f.output.is_none() {
                            f.output = Some(ItemStack::new(result, 1));
                        } else if let Some(o) = f.output.as_mut() {
                            o.count += 1;
                        }
                        contents_changed = true;
                    }
                } else {
                    f.cook_time = 0.0;
                }
            }
            if was_lit != self.world.furnace_lit(x, y, z) {
                self.world.mark_light_dirty_at(x, y, z);
            }
            if contents_changed {
                self.refresh_powered_around(x, y, z);
            }
        }
    }

    fn tick_mobs(&mut self, dt: f32) {
        // v0.33 LAN client: mobs are host-synced mirrors â€” no local
        // simulation or spawning; only death-tip countdown, arrow
        // flight (spawns synced from the host), and hit reports back.
        if self.is_lan_client {
            for m in &mut self.mobs {
                if m.death_timer > 0.0 {
                    m.death_timer -= dt;
                }
                if m.swing_timer > 0.0 {
                    m.swing_timer = (m.swing_timer - dt).max(0.0);
                }
                if m.hurt_timer > 0.0 {
                    m.hurt_timer -= dt;
                }
                if m.invuln_time > 0.0 {
                    m.invuln_time = (m.invuln_time - dt).max(0.0);
                }
            }
            self.mobs.retain(|m| m.health > 0.0 || m.death_timer > 0.0);
            let mut arrow_player_hits: Vec<([f32; 3], f32, u8)> = Vec::new();
            let mut mob_hits: Vec<(u64, f32, [f32; 2])> = Vec::new();
            let _ = step_arrows(
                &self.world,
                &mut self.arrows,
                &mut self.mobs,
                self.player.pos,
                &mut arrow_player_hits,
                &mut mob_hits,
            );
            if !self.is_creative() {
                for (from, dmg, effect) in arrow_player_hits {
                    self.survival.damage(dmg);
                    match effect {
                        1 => self.player_effects.apply_slowness(8.0, 2),
                        2 => self.player_effects.apply_poison(11.0),
                        _ => {}
                    }
                    let dx = self.player.pos[0] - from[0];
                    let dz = self.player.pos[2] - from[2];
                    let len = (dx * dx + dz * dz).sqrt().max(1e-3);
                    self.player.vel[0] += dx / len * 0.2;
                    self.player.vel[2] += dz / len * 0.2;
                }
            }
            for (id, dmg, dir) in mob_hits {
                self.net_send(net::NetMsg::MobHit {
                    id,
                    damage: dmg,
                    dir,
                    crit: false,
                });
            }
            return;
        }
        let ids_before: Vec<u64> = self.mobs.iter().map(|m| m.id).collect();
        let holding_apple = matches!(
            self.inventory.selected_stack().map(|s| s.item),
            Some(Item::Apple)
        );
        let night = (13000..23000).contains(&self.time_of_day);
        let player_targetable = !self.is_creative();
        let events = update_mobs(
            &self.world,
            &mut self.mobs,
            self.player.pos,
            player_targetable,
            holding_apple,
            dt,
            &mut self.mob_rng,
            &mut self.arrows,
            night,
        );
        if !self.is_creative() {
            for (from, dmg, kind) in &events.hits {
                self.survival.damage(*dmg);
                // Contact status effects (v1.0.0-alpha.3).
                match kind {
                    EntityKind::CaveSpider => self.player_effects.apply_poison(8.0),
                    EntityKind::WitherSkeleton => self.player_effects.apply_wither(10.0),
                    _ => {}
                }
                // Vanilla LivingEntity.knockback(0.4): half of the
                // current velocity plus 0.4 away from the attacker, and
                // 0.4 up only on the ground (min(0.4, vy/2 + 0.4)).
                let dx = self.player.pos[0] - from[0];
                let dz = self.player.pos[2] - from[2];
                let len = (dx * dx + dz * dz).sqrt().max(1e-3);
                self.player.vel[0] = self.player.vel[0] / 2.0 + dx / len * MOB_KNOCKBACK;
                self.player.vel[2] = self.player.vel[2] / 2.0 + dz / len * MOB_KNOCKBACK;
                if self.player.on_ground {
                    self.player.vel[1] = (self.player.vel[1] / 2.0 + MOB_KNOCKBACK_UP).min(0.4);
                }
            }
        }
        for (pos, kind) in events.explosions {
            self.explode(pos);
            self.mob_death_rewards(kind, 1, [pos[0], pos[1] + 0.4, pos[2]]);
        }
        let mut arrow_player_hits: Vec<([f32; 3], f32, u8)> = Vec::new();
        let mut arrow_mob_hits: Vec<(u64, f32, [f32; 2])> = Vec::new();
        let arrow_deaths = step_arrows(
            &self.world,
            &mut self.arrows,
            &mut self.mobs,
            self.player.pos,
            &mut arrow_player_hits,
            &mut arrow_mob_hits,
        );
        let _ = arrow_mob_hits; // host applies locally already
        if self.lan_hosting && self.net_writer.is_some() {
            for a in &events.arrow_spawns {
                self.net_send(net::NetMsg::ArrowSpawn {
                    pos: a.pos,
                    vel: a.vel,
                    base_damage: a.base_damage,
                });
            }
        }
        if !self.is_creative() {
            for (from, dmg, effect) in arrow_player_hits {
                self.survival.damage(dmg);
                match effect {
                    1 => self.player_effects.apply_slowness(8.0, 2),
                    2 => self.player_effects.apply_poison(11.0),
                    _ => {}
                }
                let dx = self.player.pos[0] - from[0];
                let dz = self.player.pos[2] - from[2];
                let len = (dx * dx + dz * dz).sqrt().max(1e-3);
                self.player.vel[0] += dx / len * 0.2;
                self.player.vel[2] += dz / len * 0.2;
            }
        }
        for i in arrow_deaths {
            if let Some(m) = self.mobs.get(i) {
                let (kind, size, pos) = (m.kind, m.size, [m.pos[0], m.pos[1] + 0.4, m.pos[2]]);
                self.mob_death_rewards(kind, size, pos);
            }
        }
        self.mob_spawn_timer -= dt;
        if self.mob_spawn_timer <= 0.0 {
            self.mob_spawn_timer = MOB_SPAWN_PERIOD;
            // Debug hook (VOXEL_SUMMON=<kind>): summon one mob in
            // front of the player on the first spawn tick, for
            // screenshot verification of new species.
            static SUMMONED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            // Gate on the boot being done + player grounded: firing on
            // the first ticks (mid-load) drops the mob through
            // not-yet-generated terrain (beta.5.6 capture fix).
            if self.boot_stage >= 6
                && self.player.on_ground
                && !SUMMONED.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                if let Ok(name) = std::env::var("VOXEL_SUMMON") {
                    if let Some(kind) = mob_kind_from_command(&name) {
                        // Hover 3 blocks ahead at the player's feet
                        // level (hold = no physics): cliff-edge spawns
                        // otherwise drop out of frame before the shot.
                        let mut feet = entity_preview_feet(&self.world, &self.player, 3.0);
                        feet[1] = self.player.pos[1];
                        let mut mob = make_mob(kind, feet, self.player.yaw.to_degrees() + 180.0);
                        mob.hold = true;
                        self.mobs.push(mob);
                    }
                }
            }
            if let Some(mut mob) = try_spawn_mob(
                &self.world,
                &self.mobs,
                self.player.pos,
                &mut self.mob_rng,
            ) {
                mob.id = self.next_mob_id;
                self.next_mob_id += 1;
                if self.lan_hosting && self.net_writer.is_some() {
                    self.net_send(net::NetMsg::MobSpawn {
                        id: mob.id,
                        kind: format!("{:?}", mob.kind),
                        pos: mob.pos,
                        yaw: mob.yaw,
                    });
                }
                self.mobs.push(mob);
            }
            // Night: hostile spawn attempt on dark cells.
            if (13000..23000).contains(&self.time_of_day) {
                if let Some(mut mob) = try_spawn_hostile(
                    &self.world,
                    &self.mobs,
                    self.player.pos,
                    &mut self.mob_rng,
                ) {
                    mob.id = self.next_mob_id;
                    self.next_mob_id += 1;
                    if self.lan_hosting && self.net_writer.is_some() {
                        self.net_send(net::NetMsg::MobSpawn {
                            id: mob.id,
                            kind: format!("{:?}", mob.kind),
                            pos: mob.pos,
                            yaw: mob.yaw,
                        });
                    }
                    self.mobs.push(mob);
                }
            }
            // Underground hostile attempt (dark cave pockets, any hour).
            if let Some(mut mob) = try_spawn_underground(
                &self.world,
                &self.mobs,
                self.player.pos,
                &mut self.mob_rng,
            ) {
                mob.id = self.next_mob_id;
                self.next_mob_id += 1;
                if self.lan_hosting && self.net_writer.is_some() {
                    self.net_send(net::NetMsg::MobSpawn {
                        id: mob.id,
                        kind: format!("{:?}", mob.kind),
                        pos: mob.pos,
                        yaw: mob.yaw,
                    });
                }
                self.mobs.push(mob);
            }
        }
        // v0.33: mobs that vanished this tick (despawned/died out)
        // tell the client to remove its mirror.
        if self.lan_hosting && self.net_writer.is_some() {
            for id in ids_before {
                if id != 0 && !self.mobs.iter().any(|m| m.id == id) {
                    self.net_send(net::NetMsg::MobDespawn { id });
                }
            }
        }
    }

    /// Nearest living mob under the crosshair within [`MOB_REACH`] and not
    /// behind a block (the block raycast distance caps the mob ray).
    fn aim_mob(&self) -> Option<usize> {
        let eye = self.player.eye_pos();
        let dir = self.player.look_dir();
        let block_dist = self
            .aim_hit()
            .map(|hit| hit.dist)
            .unwrap_or(MOB_REACH)
            .min(MOB_REACH);
        let mut best: Option<(usize, f32)> = None;
        for (i, m) in self.mobs.iter().enumerate() {
            if m.death_timer > 0.0 {
                continue;
            }
            let (mh, hw) = mob_dims(m.kind, m.size);
            let min = [m.pos[0] - hw, m.pos[1], m.pos[2] - hw];
            let max = [m.pos[0] + hw, m.pos[1] + mh, m.pos[2] + hw];
            if let Some(t) = ray_aabb(eye, dir, min, max) {
                if t <= block_dist && best.map_or(true, |(_, bt)| t < bt) {
                    best = Some((i, t));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    /// Middle-click pick (vanilla): creative fills the selected hotbar
    /// slot with a full stack of the aimed block; survival selects the
    /// slot holding it (swapping out of the backpack if needed), else
    /// puts one in the first empty hotbar slot.
    fn pick_block(&mut self) {
        let Some(hit) = self.aim_hit() else { return };
        let block = self.world.get_block(hit.block[0], hit.block[1], hit.block[2]);
        if block == Block::Air || block == Block::Water {
            return;
        }
        // Chest facings are one item in vanilla (no facing on the stack).
        let block = block.chest_item().unwrap_or(block);
        let want = Item::Block(block);
        if self.game_mode == GameMode::Creative {
            let sel = self.inventory.selected;
            self.inventory.slots[sel] = Some(ItemStack::new(want, 64));
            return;
        }
        let selected = self.inventory.selected;
        if let Some(i) = self
            .inventory
            .slots
            .iter()
            .position(|s| s.map(|st| st.item) == Some(want))
        {
            if i < 9 {
                self.inventory.set_selected(i);
            } else {
                self.inventory.slots.swap(selected, i);
            }
            return;
        }
        // Survival pick only selects an existing stack (vanilla);
        // it never creates the item out of thin air.
    }

    /// Left-click attack: one hit on the aimed mob (hurt flash, knockback,
    /// flee). A killing hit starts the death timer (tip-over); the drop
    /// table is empty until the item atlas grows (see the 0.11 ledger).
    /// Remote-player AABB under the crosshair (PvP aim): returns the
    /// attackerâ†’victim horizontal delta + length when in reach.
    fn aim_remote_player(&self) -> Option<(f32, f32, f32)> {
        let rp = self.remote_player.as_ref()?;
        let eye = self.player.eye_pos();
        let dir = self.player.look_dir();
        let block_dist = self
            .aim_hit()
            .map(|hit| hit.dist)
            .unwrap_or(MOB_REACH)
            .min(MOB_REACH);
        // Aim at the INTERPOLATED pose (what the attacker sees), with
        // a small reach slack so packet-timing offsets don't whiff.
        let hw = 0.3;
        let base = rp.render_pos;
        let min = [base[0] - hw, base[1], base[2] - hw];
        let max = [base[0] + hw, base[1] + 1.8, base[2] + hw];
        let t = ray_aabb(eye, dir, min, max)?;
        if t > block_dist + 0.25 {
            return None;
        }
        let dx = base[0] - self.player.pos[0];
        let dz = base[2] - self.player.pos[2];
        let len = (dx * dx + dz * dz).sqrt().max(1e-3);
        Some((dx, dz, len))
    }

    fn attack_mob(&mut self) {
        // Read before the `mobs` borrow: a method call on `self` would
        // conflict with the held `&mut self.mobs[i]`.
        let creative = self.game_mode == GameMode::Creative;
        let held = self.inventory.selected_stack().map(|s| s.item);
        let base_damage = held.map(|it| it.attack_damage()).unwrap_or(1.0);
        // Jar audit attack-strength ticker: scale ramps 0â†’1 over
        // 20/attackSpeed ticks; damage Ã—(0.2+0.8Â·scaleÂ²), crit Ã—1.5
        // when fully charged and falling.
        let delay_ticks = 20.0 / attack_speed(held);
        let ticker_ticks = self
            .last_attack_at
            .map(|t| t.elapsed().as_secs_f32() * 20.0)
            .unwrap_or(f32::INFINITY);
        let scale = ((ticker_ticks + 0.5) / delay_ticks).clamp(0.0, 1.0);
        let falling = !self.player.on_ground && self.player.vel[1] < 0.0;
        let crit = scale > 0.9 && falling;
        let mut damage = base_damage * (0.2 + 0.8 * scale * scale);
        if crit {
            damage *= 1.5;
        }
        let sprint_hit = scale > 0.9 && self.player.sprinting;
        let strength = 0.4 + if sprint_hit { 0.5 } else { 0.0 };
        let Some(i) = self.aim_mob() else {
            // v0.31 PvP: no mob under the crosshair â€” hit the remote
            // player instead (victim applies damage on receipt).
            if let Some((rdx, rdz, rlen)) = self.aim_remote_player() {
                self.last_attack_at = Some(Instant::now());
                self.net_send(net::NetMsg::Hit {
                    damage,
                    dir: [rdx / rlen, rdz / rlen],
                    crit,
                });
                if !creative {
                    self.inventory.damage_selected_tool();
                    self.survival.add_exhaustion(0.1);
                }
                if sprint_hit {
                    self.player.vel[0] *= 0.6;
                    self.player.vel[2] *= 0.6;
                }
            }
            return;
        };
        self.last_attack_at = Some(Instant::now());
        let dx = self.mobs[i].pos[0] - self.player.pos[0];
        let dz = self.mobs[i].pos[2] - self.player.pos[2];
        let len = (dx * dx + dz * dz).sqrt().max(1e-3);
        let mob = &mut self.mobs[i];
        let applied = mob_hurt(mob, damage);
        mob.health -= applied;
        mob.hurt_timer = MOB_HURT_TIME;
        if mob.kind.is_hostile() {
            mob.state = MobState::Chase;
        } else {
            mob.state = MobState::Flee;
        }
        mob.state_timer = 3.0;
        mob.target_yaw = (mob.pos[0] - self.player.pos[0])
            .atan2(mob.pos[2] - self.player.pos[2])
            .to_degrees();
        // Vanilla knockback (`chl` knockback): horizontal halves then
        // pushes along the attack direction by strength; vertical
        // halves, plus min(0.4, vy/2+strength) when grounded.
        if applied > 0.0 {
            mob.vel[0] = mob.vel[0] * 0.5 + dx / len * strength;
            mob.vel[2] = mob.vel[2] * 0.5 + dz / len * strength;
            mob.vel[1] = if mob.on_ground {
                (mob.vel[1] * 0.5 + strength).min(0.4)
            } else {
                mob.vel[1] * 0.5
            };
        }
        let landed_hit = applied > 0.0;
        // Hitting wears the held tool (vanilla), never in creative.
        if !creative {
            self.inventory.damage_selected_tool();
        }
        drop(mob);
        if landed_hit && sprint_hit {
            // Sprint-hit pushes the attacker back (Ã—0.6 horizontal).
            self.player.vel[0] *= 0.6;
            self.player.vel[2] *= 0.6;
        }
        if landed_hit && !creative {
            self.survival.add_exhaustion(0.1);
        }
        if landed_hit && crit {
            let at = [
                self.mobs[i].pos[0],
                self.mobs[i].pos[1] + 0.9,
                self.mobs[i].pos[2],
            ];
            spawn_crit_burst(&mut self.particles, at, &mut self.rng_state);
        }
        // v0.33: client reports hits on synced mobs to the host.
        if landed_hit && self.is_lan_client && self.mobs[i].id != 0 {
            let mid = self.mobs[i].id;
            self.net_send(net::NetMsg::MobHit {
                id: mid,
                damage,
                dir: [dx / len, dz / len],
                crit,
            });
        }
        if self.mobs[i].health <= 0.0 {
            self.mobs[i].death_timer = MOB_DEATH_TIME;
            let pos = [
                self.mobs[i].pos[0],
                self.mobs[i].pos[1] + 0.4,
                self.mobs[i].pos[2],
            ];
            let (kind, size) = (self.mobs[i].kind, self.mobs[i].size);
            self.mob_death_rewards(kind, size, pos);
        }
    }

    /// RMB on a mob while holding an apple: heals it, makes it follow for
    /// a while and spawns hearts (apple stands in for vanilla wheat until
    /// that item exists). Returns true when the apple was consumed, so the
    /// caller skips block placement.
    fn feed_mob(&mut self) -> bool {
        let Some(i) = self.aim_mob() else {
            return false;
        };
        if !matches!(
            self.inventory.selected_stack().map(|s| s.item),
            Some(Item::Apple)
        ) {
            return false;
        }
        if self.inventory.decrement_selected().is_none() {
            return false;
        }
        let kind = self.mobs[i].kind;
        self.mobs[i].health = (self.mobs[i].health + 2.0).min(mob_max_health(kind));
        self.mobs[i].state = MobState::Follow;
        self.mobs[i].state_timer = 10.0;
        let pos = [
            self.mobs[i].pos[0],
            self.mobs[i].pos[1] + mob_dims(kind, self.mobs[i].size).0 * 0.8,
            self.mobs[i].pos[2],
        ];
        let seed = self.mob_rng;
        for k in 0..5 {
            spawn_particle(
                &mut self.particles,
                ParticleKind::Heart,
                pos,
                seed.wrapping_add(k),
            );
        }
        true
    }

    /// Item-space quads for `block` (held, dropped, third-person). Falls
    /// back to the cached fallback-shape quads when the map has no entry
    /// yet (renderer boot order), so the hand never draws nothing.
    fn item_quads_for(&self, block: Block) -> &[voxel_skeleton::mesher::ItemQuad] {
        match self.item_quads.get(&block) {
            Some(quads) => quads.as_slice(),
            None => voxel_skeleton::mesher::fallback_item_quads(block),
        }
    }

    /// Builds this frame's first-person hand vertices for both hands: the
    /// arm + sleeve boxes of the player skin (main hand always, offhand
    /// while it holds something), the held block model and the flat item
    /// quad, each at its hand end. Empty in third person or while a
    /// screen is open. The renderer draws these in their own depth-cleared
    /// pass after the world (Java `ItemInHandRenderer`), so the hand can
    /// never be clipped by world geometry.
    fn build_hand_vertices(
        &self,
    ) -> (
        Vec<voxel_skeleton::mesher::Vertex>,
        Vec<voxel_skeleton::mesher::Vertex>,
        Vec<voxel_skeleton::mesher::Vertex>,
    ) {
        use voxel_skeleton::mesher::Vertex;
        if self.screen().is_some() || self.perspective.is_third_person() {
            return (Vec::new(), Vec::new(), Vec::new());
        }
        let eye = self.player.eye_pos();
        let forward = self.player.look_dir();
        let right = v_norm(v_cross(forward, [0.0, 1.0, 0.0]));
        let up = v_cross(right, forward);
        let back = [-forward[0], -forward[1], -forward[2]];
        let t = 1.0 - (self.swing_timer / HAND_SWING_TIME).clamp(0.0, 1.0);
        // The hand lives at eye level: sample the light of the air the
        // player occupies, not the feet cell (which can be the ground).
        let cell = entity_light_cell(eye, 0.0);
        let light = [
            self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
            self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
        ];
        let mut arm = Vec::new();
        let mut cube = Vec::new();
        let mut sprite = Vec::new();
        // Camera-space anchor must use the same bobbed eye as the hand
        // view-proj (`camera_pos` in the frame builder): with the raw
        // eye the translation gap makes the hand bob against the screen,
        // the opposite of vanilla (anchored to the camera, fixed on
        // screen). Same eye in both matrices -> the bob cancels.
        let cam_eye = eye;
        let c2w = camera_to_world(cam_eye, right, up, back);
        // Main hand: right arm + sleeve (parts 4/5). Offhand: left arm +
        // sleeve (parts 6/7), drawn only while it holds an item (vanilla
        // renders the offhand arm only with an offhand item).
        let hands = [
            (1.0f32, 4usize, 5usize, self.inventory.selected_stack()),
            (-1.0, 6, 7, self.offhand_stack),
        ];
        for (side, arm_part, sleeve_part, stack) in hands {
            match stack {
                // Holding an item: vanilla draws the item only - the bare
                // arm quad is never drawn behind it.
                Some(stack) => {
                    // Jar use-item poses replace the swing chain: bow
                    // draw gets its own matrix, eating wraps the anchor
                    // matrix with the mouth jiggle (no swing while using).
                    let item_m = if side > 0.0
                        && stack.item == Item::Bow
                        && self.bow_charging
                    {
                        hand_bow_matrix(side, self.bow_charge)
                    } else if side > 0.0 && self.is_eating_candidate() {
                        let remaining = 1.0 - self.eat_progress / EAT_SECONDS;
                        mat_mul(
                            hand_eat_matrix(side, remaining, self.eat_progress * 20.0),
                            hand_item_matrix(side, 0.0),
                        )
                    } else {
                        hand_item_matrix(side, t)
                    };
                    match stack.item {
                        Item::Block(block) if block != Block::Air && block != Block::Water => {
                            let m = mat_mul(c2w, mat_mul(item_m, hand_block_display(side)));
                            let quads = self.item_quads_for(block);
                            push_block_item(&m, block, quads, light, &mut cube, &mut sprite);
                        }
                        _ => {
                            let m = mat_mul(
                                c2w,
                                mat_mul(item_m, hand_flat_display(side, stack.item.is_tool())),
                            );
                            push_flat_item(&m, stack.item, light, &mut sprite, self.atlas_image.as_ref());
                        }
                    }
                }
                // Empty hand: the arm (empty offhand draws nothing).
                None => {
                    if side < 0.0 {
                        continue;
                    }
                    let arm_m = hand_arm_matrix(side, t);
                    // Arm skin box, then the sleeve overlay box: the overlay's
                    // own alpha decides where the cuff ends, like the model.
                    for part in [arm_part, sleeve_part] {
                        for (local, uv) in voxel_skeleton::entity::player_box_faces(
                            self.player_skin_slim,
                            part,
                            0,
                        ) {
                            arm.push(Vertex {
                                pos: mat_apply(&mat_mul(c2w, arm_m), local),
                                uv,
                                shade: 1.0,
                                light,
                            });
                        }
                    }
                }
            }
        }
        (arm, cube, sprite)
    }

    /// Drops every chunk mesh in the renderer (old-world meshes would
    /// otherwise be mistaken for the new world's by `has_mesh`).
    fn clear_renderer_meshes(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            for (cx, cz) in renderer.chunk_keys() {
                renderer.remove_chunk(cx, cz);
            }
        }
    }

    /// Loads `dir`'s world (caller has already saved the current world
    /// when switching) and enters it through the progressive Loading
    /// screen: swaps world/player/survival/inventory, clears renderer
    /// meshes, and remembers the spawn chunk as the meshing center. A
    /// brand-new world gets its meta written now.
    fn start_loading(
        &mut self,
        dir: &Path,
        seed_override: Option<u64>,
        new_meta: Option<NewWorldMeta>,
    ) {
        // World-switch/load entry point: drop any toast timestamp from
        // the outgoing world (cleared again below after a brand-new
        // world's initial meta write, so neither can toast on entry).
        self.last_successful_save = None;
        // The F6 preview is world-local debug state: it dies on switch.
        self.entity_preview = None;
        // Dropped items and mobs are world-local runtime state: they die
        // on switch.
        self.item_entities.clear();
        self.mobs.clear();
        self.particles.clear();
        // Cursor/grid leftovers return to the outgoing inventory first;
        // anything still homeless stays in the cursor/grid (never lost).
        self.return_cursor_and_grid();
        self.crafting_open = false;
        let loaded = load_world_from_inner(dir, seed_override, self.load_radius(), new_meta);
        let is_new_world = loaded.is_new_world;
        self.world = loaded.world;
        self.scan_repeaters();
        self.player = loaded.player;
        self.survival = loaded.survival;
        self.xp = loaded.xp;
        self.inventory = loaded.inventory;
        self.offhand_stack = loaded.offhand;
        self.spawn_pos = loaded.spawn_pos;
        self.time_of_day = loaded.time_of_day;
        self.seed = loaded.seed;
        self.world_name = loaded.name;
        self.game_mode = loaded.game_mode;
        self.difficulty = loaded.difficulty;
        self.allow_cheats = loaded.allow_cheats;
        self.current_world_dir = Some(dir.to_path_buf());
        // v0.35.2 (LAN re-audit N1): centre the Loading gate on the
        // RESTORED player chunk, not spawn â€” a returning player far
        // from spawn had required==0 forever (spawn area evicted by
        // player-centred streaming) and soft-locked on Loading.
        self.loading_center = Some(player_chunk(self.player.pos));
        self.time_accumulator = 0.0;
        self.fov_current = self.fov_base;
        self.fov_modifier = 1.0;
        // bob_phase removed (beta.5.4)
        // Walk-anim state is world-local too: a fresh world starts at rest.
        self.player_anim_pos = 0.0;
        self.player_anim_speed = 0.0;
        self.player_age = 0.0;
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_entity_preview();
        }
        self.clear_renderer_meshes();
        self.reset_input();
        if is_new_world {
            self.save_all();
        }
        // Loading completion advances only the autosave clock; the toast
        // stays cleared until a real in-world autosave succeeds.
        self.last_successful_save = None;
        self.set_screen(Some(Screen::Loading));
        self.release_cursor();
    }

    /// Swaps the backdrop back to the ephemeral world (no directory, no
    /// saves): used at boot without VOXEL_WORLD and after deleting the
    /// currently loaded world, so a deleted world is never resurrected
    /// by a later autosave. The open menu screen is left untouched.
    fn load_ephemeral_backdrop(&mut self) {
        self.return_cursor_and_grid();
        self.crafting_open = false;
        let loaded = ephemeral_loaded(self.load_radius());
        self.world = loaded.world;
        self.player = loaded.player;
        self.survival = loaded.survival;
        self.xp = loaded.xp;
        self.inventory = loaded.inventory;
        self.offhand_stack = loaded.offhand;
        self.spawn_pos = loaded.spawn_pos;
        self.time_of_day = loaded.time_of_day;
        self.seed = loaded.seed;
        self.world_name = loaded.name;
        self.game_mode = loaded.game_mode;
        self.difficulty = loaded.difficulty;
        self.allow_cheats = loaded.allow_cheats;
        self.current_world_dir = None;
        // The F6 preview belongs to the outgoing world: clear it here too.
        self.entity_preview = None;
        self.item_entities.clear();
        self.mobs.clear();
        self.particles.clear();
        self.loading_center = None;
        self.last_autosave = None;
        self.last_successful_save = None;
        self.time_accumulator = 0.0;
        self.fov_current = self.fov_base;
        self.fov_modifier = 1.0;
        // bob_phase removed (beta.5.4)
        // Walk-anim state is world-local too: a fresh world starts at rest.
        self.player_anim_pos = 0.0;
        self.player_anim_speed = 0.0;
        self.player_age = 0.0;
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_entity_preview();
        }
        self.clear_renderer_meshes();
        self.reset_input();
        self.release_cursor();
        if let Some(menu) = &mut self.menu {
            self.furnace_open_pos = None;
            self.chest_open_pos = None;
            menu.clear_chat();
            let pt = self.options.lang == menu::Lang::Pt;
            menu.push_chat(
                if pt {
                    "Bem-vindo ao Voxel Skeleton! Pressione T para conversar."
                } else {
                    "Welcome to Voxel Skeleton! Press T to chat."
                }
                .to_string(),
                ChatKind::System,
            );
        }
    }

    fn apply_present_mode(&mut self) {
        let desired = desired_present_mode(self.options.vsync, &self.present_modes);
        let needs = self
            .config
            .as_ref()
            .map(|config| config.present_mode != desired)
            .unwrap_or(false);
        if needs {
            if let Some(config) = &mut self.config {
                config.present_mode = desired;
            }
            self.reconfigure_surface();
        }
    }

    fn apply_fullscreen(&mut self) {
        if let Some(window) = &self.window {
            if self.options.fullscreen {
                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
            } else {
                window.set_fullscreen(None);
            }
        }
    }

    /// Applies a full options set from the menu and persists it.
    fn apply_options(&mut self, options: menu::GameOptions) {
        let options = options.clamped();
        self.options = options.clone();
        self.fov_base = options.fov as f32;
        self.fov_current = self.fov_base;
        self.fov_modifier = 1.0;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_draw_radius(options.render_distance);
            renderer.set_graphics_profile(
                options.graphics_fabulous(),
                options.graphics_clouds(),
            );
        }
        self.apply_present_mode();
        self.apply_fullscreen();
        save_options_file(&self.options_path, &options);
    }

    /// Applies a Resource Packs page change: updates the persisted pack
    /// options, reloads the filtered/ordered packs, recomposes the atlas
    /// and reloads it into the renderer, rebuilds the block-model map
    /// and the menu's GUI button, HUD and container sprites from the
    /// new packs, remeshes the chunks already in memory with the new
    /// model map, and refreshes the cached `pack_infos`.
    fn reload_resource_packs(&mut self, disabled: Vec<String>, order: Vec<String>) {
        self.options.disabled_packs = disabled.clone();
        self.options.pack_order = order.clone();
        let options_path = self.options_path.clone();
        save_options_file(&options_path, &self.options);
        self.pack_infos = build_pack_infos(&disabled, &order);
        let (atlas, pack_textures) =
            load_startup_atlas_and_packs_filtered(&disabled, &order);
        self.atlas_image = Some(clone_atlas(&atlas));
        let packs = filtered_resource_packs(&disabled, &order);
        self.block_models = build_block_models(&packs);
        self.item_quads = build_item_quads(&self.block_models.base);
        let device = self.device.clone();
        let queue = self.queue.clone();
        if let (Some(renderer), Some(device), Some(queue)) =
            (self.renderer.as_mut(), device.as_ref(), queue.as_ref())
        {
            renderer.reload_atlas(device, queue, &atlas);
        }
        // Entity textures reload with the packs (pack image or procedural
        // fallback per species); sizes refresh for the mesh builder, and
        // the player-skin slim flag refreshes with the same resolution
        // the doll below reads (one pack map, one winner).
        let entity_upload = self
            .renderer
            .as_mut()
            .map(|renderer| upload_entity_textures(renderer, &pack_textures));
        if let Some((sizes, slim)) = entity_upload {
            self.entity_texture_sizes = sizes;
            self.player_skin_slim = slim;
        }
        let gui_buttons = gui_buttons_from_pack(&self.egui_ctx, &pack_textures);
        let hud_sprites = hud_sprites_from_pack(&self.egui_ctx, &pack_textures);
        let container_sprites = container_sprites_from_pack(&self.egui_ctx, &pack_textures);
        let skin = skin_from_pack(&self.egui_ctx, &pack_textures).or_else(|| {
            find_skin_file()
                .and_then(|p| load_skin_file(&p))
                .and_then(|img| skin_texture_from_image(&self.egui_ctx, &img))
        });
        if let Some(menu) = &mut self.menu {
            menu.set_atlas(&self.egui_ctx, &atlas);
            menu.set_gui_buttons(gui_buttons);
            menu.set_title_strings(load_pack_lang(&packs));
            menu.set_hud_sprites(hud_sprites);
            menu.set_container_sprites(container_sprites);
            menu.set_block_models(self.block_models.base.clone());
            menu.set_skin(skin);
            menu.set_skin_slim(self.player_skin_slim);
        }
        // Drain any pending relight before remeshing with the new model
        // map, so vertices sample converged light. The affected list
        // needs no separate pass here: the loop below remeshes every
        // loaded chunk that already has a mesh â€” a superset of the
        // light-affected chunks â€” with the fresh values.
        let _affected = self.world.apply_light_dirty_affected();
        // Remesh every loaded chunk that already has a mesh in memory so
        // the new model map applies without a restart.
        let coords: Vec<(i32, i32)> = self
            .world
            .loaded_chunk_positions()
            .into_iter()
            .filter(|&(cx, cz)| {
                self.renderer
                    .as_ref()
                    .map(|r| r.has_mesh(cx, cz))
                    .unwrap_or(false)
            })
            .collect();
        for ((cx, cz), mesh) in self.mesh_chunks_parallel(&coords) {
            if let Some(renderer) = &mut self.renderer {
                renderer.set_chunk_mesh(cx, cz, &mesh);
            }
        }
        eprintln!(
            "resource packs reloaded ({} disabled, {} in order)",
            disabled.len(),
            order.len()
        );
    }

    /// Vanilla death drops (v0.35.6): everything carried
    /// (inventory, offhand, cursor, craft grid) pops out as item
    /// entities at the death spot and XP is lost (no XP orbs in
    /// this game yet). Creative never reaches here (guarded).
    fn drop_all_on_death(&mut self) {
        if self.is_creative() {
            return;
        }
        let centre = [
            self.player.pos[0] + 0.5,
            self.player.pos[1] + 0.5,
            self.player.pos[2] + 0.5,
        ];
        let mut drops: Vec<ItemStack> = Vec::new();
        for slot in &mut self.inventory.slots {
            if let Some(stack) = slot.take() {
                drops.push(stack);
            }
        }
        if let Some(stack) = self.offhand_stack.take() {
            drops.push(stack);
        }
        if let Some(stack) = self.cursor_stack.take() {
            drops.push(stack);
        }
        for cell in &mut self.craft_grid {
            if let Some(stack) = cell.take() {
                drops.push(stack);
            }
        }
        for stack in drops {
            let vel = drop_toss(&mut self.rng_state);
            self.spawn_dropped_stack(stack, centre, vel);
        }
        self.xp = 0;
    }

    /// Shared dead-player handling for entering play in the current
    /// world (Continue/LoadWorld/NewWorld naming it): a dead player
    /// respawns at spawn with fresh survival (its inventory was
    /// dropped at the moment of death; see drop_all_on_death).
    fn respawn_if_dead(&mut self) {
        if !self.is_creative() && self.survival.is_dead() {
            self.player = Player::new(self.spawn_pos);
            self.survival = self.fresh_survival();
        }
    }

    fn is_current_world(&self, dir: &Path) -> bool {
        self.current_world_dir
            .as_deref()
            .map(|current| paths_equal(current, dir))
            .unwrap_or(false)
    }

    /// Creates (or, on the legacy action, enters) a new world from display
    /// data: a unique folder slug under `worlds_root()`, an empty seed
    /// becomes a time+pid random one, Creative forces difficulty
    /// "normal", and entry goes through the Loading screen.
    fn create_new_world(
        &mut self,
        display_name: &str,
        seed: Option<u64>,
        game_mode_value: &str,
        difficulty_value: &str,
        allow_cheats: bool,
        flat: bool,
    ) {
        let display_name = display_name.trim();
        if display_name.is_empty() {
            eprintln!("refusing to create world with empty name");
            return;
        }
        let game_mode = game_mode_from_canonical(game_mode_value);
        let difficulty = if game_mode == GameMode::Creative {
            "normal".to_string()
        } else {
            canonical_difficulty(difficulty_value)
        };
        let seed = seed.unwrap_or_else(random_seed);
        let root = worlds_root();
        let slug = unique_world_slug(display_name, &root);
        let dir = match ensure_world_dir(&root, &slug) {
            Ok(dir) => dir,
            Err(e) => {
                eprintln!("failed to create world dir for '{slug}': {e}");
                return;
            }
        };
        let creation = NewWorldMeta {
            name: display_name.to_string(),
            game_mode,
            difficulty,
            allow_cheats,
            flat,
        };
        // Return cursor/grid leftovers to the outgoing inventory first
        // (so they persist in its save), then save it (no-op while
        // ephemeral); homeless leftovers stay in the cursor/grid.
        self.return_cursor_and_grid();
        self.save_all();
        self.start_loading(&dir, Some(seed), Some(creation));
    }

    /// Deletes a world folder after validating it lives under
    /// `worlds_root()`. Deleting the loaded world swaps the backdrop back
    /// to the ephemeral world *without* saving first, so nothing
    /// resurrects the folder afterwards.
    fn delete_world(&mut self, dir: &Path) {
        if !is_path_under_root(&worlds_root(), dir) {
            eprintln!("refusing to delete world outside worlds root: {}", dir.display());
            return;
        }
        let was_loaded = self.is_current_world(dir);
        match std::fs::remove_dir_all(dir) {
            Ok(()) => {}
            Err(e) => {
                eprintln!("failed to delete world {}: {e}", dir.display());
                return;
            }
        }
        if was_loaded {
            self.load_ephemeral_backdrop();
        }
    }

    fn chat_sys(&mut self, text: String) {
        if let Some(menu) = &mut self.menu {
            menu.push_chat(text, ChatKind::System);
        }
    }

    fn can_use_cheats(&self) -> bool {
        self.allow_cheats || self.game_mode == GameMode::Creative
    }

    fn cheat_denied(&mut self) -> bool {
        if self.can_use_cheats() {
            return false;
        }
        let pt = self.options.lang == menu::Lang::Pt;
        self.chat_sys(
            if pt {
                "Sem permissÃ£o (ative as trapaÃ§as ou use o criativo)."
            } else {
                "No permission (enable cheats or use creative)."
            }
            .to_string(),
        );
        true
    }

    /// Handles one submitted chat line: plain text becomes a player
    /// message; `/...` runs a command (cheat-gated where relevant).
    fn handle_chat_send(&mut self, text: String) {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let pt = self.options.lang == menu::Lang::Pt;
        if !trimmed.starts_with('/') {
            let line = if pt {
                format!("<Jogador> {trimmed}")
            } else {
                format!("<Player> {trimmed}")
            };
            if let Some(menu) = &mut self.menu {
                menu.push_chat(line.clone(), ChatKind::Player);
            }
            self.net_send(net::NetMsg::Chat {
                from_player: true,
                text: line,
            });
            return;
        }
        let mut parts = trimmed[1..].split_whitespace();
        let cmd = parts.next().unwrap_or("").to_lowercase();
        let args: Vec<&str> = parts.collect();
        match cmd.as_str() {
            "help" => {
                for line in [
                    if pt {
                        "/gamemode <sobrevivÃªncia|criativo>"
                    } else {
                        "/gamemode <survival|creative>"
                    },
                    "/tp <x> <y> <z>  (~ = relativo)",
                    "/summon <mob>",
                    "/time set <dia|noite|0..24000>",
                    "/give <item> [qtd]",
                    "/kill",
                    "/seed",
                ] {
                    self.chat_sys(line.to_string());
                }
            }
            "seed" => self.chat_sys(format!("Seed: {}", self.seed)),
            "gamemode" => {
                if self.cheat_denied() {
                    return;
                }
                match args.first().copied().unwrap_or("") {
                    "creative" | "criativo" => {
                        self.game_mode = GameMode::Creative;
                        self.chat_sys(
                            if pt { "Modo: Criativo" } else { "Game mode: Creative" }.to_string(),
                        );
                    }
                    "survival" | "sobrevivÃªncia" | "sobrevivencia" => {
                        self.game_mode = GameMode::Survival;
                        self.chat_sys(
                            if pt {
                                "Modo: SobrevivÃªncia"
                            } else {
                                "Game mode: Survival"
                            }
                            .to_string(),
                        );
                    }
                    _ => self.chat_sys(
                        if pt {
                            "Uso: /gamemode <sobrevivÃªncia|criativo>"
                        } else {
                            "Usage: /gamemode <survival|creative>"
                        }
                        .to_string(),
                    ),
                }
            }
            "tp" => {
                if self.cheat_denied() {
                    return;
                }
                match parse_tp_args(&args, self.player.pos) {
                    Some(p) => {
                        self.player.pos = p;
                        self.player.vel = [0.0, 0.0, 0.0];
                        let (cx, cz) = player_chunk(p);
                        self.world.ensure_area(cx, cz, 1);
                        self.chat_sys(format!(
                            "{} [{:.0}, {:.0}, {:.0}]",
                            if pt { "Teleportado para" } else { "Teleported to" },
                            p[0],
                            p[1],
                            p[2]
                        ));
                    }
                    None => self.chat_sys(
                        if pt { "Uso: /tp <x> <y> <z>" } else { "Usage: /tp <x> <y> <z>" }
                            .to_string(),
                    ),
                }
            }
            "summon" => {
                if self.cheat_denied() {
                    return;
                }
                match args.first().and_then(|n| mob_kind_from_command(n)) {
                    Some(kind) => {
                        let (sin_yaw, cos_yaw) = self.player.yaw.sin_cos();
                        let (ax, az) = (
                            self.player.pos[0] + sin_yaw * 3.0,
                            self.player.pos[2] + cos_yaw * 3.0,
                        );
                        self.world.ensure_chunk(
                            (ax.floor() as i32).div_euclid(16),
                            (az.floor() as i32).div_euclid(16),
                        );
                        let feet = ground_feet(&self.world, ax, az);
                        let mut mob = make_mob(kind, feet, self.player.yaw.to_degrees());
                        mob.id = self.next_mob_id;
                        self.next_mob_id += 1;
                        if self.lan_hosting && self.net_writer.is_some() {
                            self.net_send(net::NetMsg::MobSpawn {
                                id: mob.id,
                                kind: format!("{:?}", mob.kind),
                                pos: mob.pos,
                                yaw: mob.yaw,
                            });
                        }
                        self.mobs.push(mob);
                        self.chat_sys(format!(
                            "{} {:?}",
                            if pt {
                                "Invocado:"
                            } else {
                                "Summoned:"
                            },
                            kind
                        ));
                    }
                    None => self.chat_sys(
                        if pt {
                            "Uso: /summon <mob> (ex.: warden, phantom)"
                        } else {
                            "Usage: /summon <mob> (e.g. warden, phantom)"
                        }
                        .to_string(),
                    ),
                }
            }
            "time" => {
                if self.cheat_denied() {
                    return;
                }
                let usage = || {
                    if pt {
                        "Uso: /time set <dia|noite|ticks>"
                    } else {
                        "Usage: /time set <day|night|ticks>"
                    }
                };
                if args.first() != Some(&"set") {
                    self.chat_sys(usage().to_string());
                    return;
                }
                match args.get(1).copied() {
                    Some("day") | Some("dia") => {
                        self.time_of_day = NEW_WORLD_TIME_OF_DAY;
                        self.chat_sys(if pt { "Hora: dia" } else { "Time set: day" }.to_string());
                    }
                    Some("night") | Some("noite") => {
                        self.time_of_day = 13000;
                        self.chat_sys(
                            if pt { "Hora: noite" } else { "Time set: night" }.to_string(),
                        );
                    }
                    Some(v) => match v.parse::<u32>() {
                        Ok(t) => {
                            self.time_of_day = t % TICKS_PER_DAY;
                            self.chat_sys(format!("{}: {}", if pt { "Hora" } else { "Time" }, self.time_of_day));
                        }
                        Err(_) => self.chat_sys(usage().to_string()),
                    },
                    None => self.chat_sys(usage().to_string()),
                }
            }
            "give" => {
                if self.cheat_denied() {
                    return;
                }
                let name = args.first().copied().unwrap_or("");
                match resolve_give_item(name) {
                    Some(item) => {
                        let count = args
                            .get(1)
                            .and_then(|s| s.parse::<u32>().ok())
                            .map(|n| n.clamp(1, 64))
                            .unwrap_or(1);
                        let leftover = self.inventory.add_item(item, count);
                        if leftover == 0 {
                            self.chat_sys(format!("+{count} {}", item.canonical_name()));
                        } else {
                            self.chat_sys(format!(
                                "+{} {} ({} sem espaÃ§o)",
                                count - leftover,
                                item.canonical_name(),
                                leftover
                            ));
                        }
                    }
                    None => self.chat_sys(
                        if pt {
                            format!("Item desconhecido: {name}")
                        } else {
                            format!("Unknown item: {name}")
                        },
                    ),
                }
            }
            "kill" => {
                if self.cheat_denied() {
                    return;
                }
                self.survival.damage(1000.0);
                self.chat_sys(
                    if pt {
                        "VocÃª se matou com /kill"
                    } else {
                        "Killed yourself with /kill"
                    }
                    .to_string(),
                );
            }
            _ => self.chat_sys(
                if pt {
                    format!("Comando desconhecido: /{cmd}")
                } else {
                    format!("Unknown command: /{cmd}")
                },
            ),
        }
    }

    fn net_send(&mut self, msg: net::NetMsg) {
        use std::io::Write as _;
        if let Some(w) = &self.net_writer {
            if let Ok(mut s) = w.lock() {
                let _ = s.write_all(&net::encode_frame(&msg));
            }
        }
        self.java_on_net_msg(&msg);
    }

    /// Opens the LAN listener (one peer). The Hello goes out on accept.
    fn start_lan_host(&mut self) {
        if self.lan_hosting || self.is_lan_client || self.net_writer.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<NetEvent>();
        let tx2 = tx.clone();
        // Port fallback: 25565 may already be held (voxel-server running
        // next to the game, a second instance...) -> scan the next 15
        // ports and announce the chosen one.
        let mut bound = None;
        for off in 0..16u16 {
            let port = net::LAN_PORT.saturating_add(off);
            if let Ok(listener) = std::net::TcpListener::bind(("0.0.0.0", port)) {
                bound = Some((listener, port));
                break;
            }
        }
        let Some((listener, lan_port)) = bound else {
            let pt = self.options.lang == menu::Lang::Pt;
            self.chat_sys(
                if pt {
                    "LAN falhou: nenhuma porta livre".to_string()
                } else {
                    "LAN failed: no free port".to_string()
                },
            );
            return;
        };
        self.lan_port = lan_port;
        std::thread::spawn(move || {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = net::configure_lan_stream(&stream);
                    let writer = std::sync::Arc::new(std::sync::Mutex::new(
                        stream.try_clone().expect("clone peer stream"),
                    ));
                    let _ = tx2.send(NetEvent::AcceptedWithWriter(writer));
                    spawn_reader(stream, tx2);
                }
                Err(e) => {
                    let _ = tx.send(NetEvent::ConnectFailed(format!("accept: {e}")));
                }
            }
        });
        self.net_rx = Some(rx);
        self.lan_hosting = true;
        // v0.31 UDP discovery announcer (clients find us automatically).
        {
            let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            self.lan_announce_players
                .store(1, std::sync::atomic::Ordering::Relaxed);
            let _ = net::spawn_discovery_responder(
                self.world_name.clone(),
                self.lan_port,
                self.lan_announce_players.clone(),
                alive.clone(),
            );
            self.lan_announce_alive = Some(alive);
        }
        let pt = self.options.lang == menu::Lang::Pt;
        self.chat_sys(
            if pt {
                format!("LAN aberta na porta {} â€” aguardando jogador...", self.lan_port)
            } else {
                format!("LAN open on port {} â€” waiting for a player...", self.lan_port)
            },
        );
    }

    fn stop_lan_announcer(&mut self) {
        if let Some(alive) = self.lan_announce_alive.take() {
            alive.store(false, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Starts (or restarts) a LAN discovery scan window in the
    /// background; results land in `lan_found` when the window closes.
    fn start_lan_scan(&mut self) {
        if self.lan_scan_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<Vec<net::LanServer>>();
        std::thread::spawn(move || {
            let found = net::scan_lan(Duration::from_secs(3));
            let _ = tx.send(found);
        });
        self.lan_scan_rx = Some(rx);
        self.lan_scan_started = Some(Instant::now());
    }

    /// Connects to a LAN host (address with optional port).
    fn connect_lan(&mut self, addr: String) {
        if self.is_lan_client || self.lan_hosting {
            return;
        }
        let addr = normalize_lan_addr(&addr);
        let (tx, rx) = std::sync::mpsc::channel::<NetEvent>();
        let tx2 = tx.clone();
        std::thread::spawn(move || match net::connect_timeout(&addr, net::LAN_CONNECT_TIMEOUT) {
            Ok(stream) => {
                let writer = std::sync::Arc::new(std::sync::Mutex::new(
                    stream.try_clone().expect("clone peer stream"),
                ));
                let _ = tx2.send(NetEvent::AcceptedWithWriter(writer));
                spawn_reader(stream, tx2);
            }
            Err(e) => {
                let _ = tx.send(NetEvent::ConnectFailed(format!("{e}")));
            }
        });
        self.net_rx = Some(rx);
        self.net_connect_deadline = Some(Instant::now() + net::LAN_HELLO_TIMEOUT);
        if let Some(menu) = &mut self.menu {
            let pt = self.options.lang == menu::Lang::Pt;
            menu.set_mp_status(
                if pt { "Conectando ao servidor..." } else { "Connecting to the server..." }.to_string(),
            );
        }
    }

    /// Menu Java connect (beta.6.7): arm the lazy connector in
    /// `poll_java` with the typed/discovered address.
    fn connect_java(&mut self, addr: String) {
        if self.java_writer.is_some() || self.java_rx.is_some() {
            return;
        }
        self.java_addr = Some(addr);
        if let Some(menu) = &mut self.menu {
            let pt = self.options.lang == menu::Lang::Pt;
            menu.set_mp_status(
                if pt {
                    "Conectando ao servidor Java..."
                } else {
                    "Connecting to the Java server..."
                }
                .to_string(),
            );
        }
    }

    /// Drains the LAN event channel: hello application (client), remote
    /// pose/blocks/chat, disconnect handling (client falls back to the
    /// ephemeral title backdrop; the host just loses its peer).
    /// Java-protocol client (beta.6.6): lazy-connect after boot when
    /// VOXEL_JAVA_SERVER is set, then drain wire events into the
    /// local world/player exactly like LAN events.
    fn poll_java(&mut self) {
        // Java LAN discovery feed for the multiplayer list (beta.6.7).
        if !self.java_disc_started {
            self.java_disc_started = true;
            let (tx, rx) = std::sync::mpsc::channel::<(String, String)>();
            std::thread::spawn(move || {
                voxel_skeleton::java_client::discover_lan_forever(tx);
            });
            self.java_disc_rx = Some(rx);
        }
        if let Some(rx) = &self.java_disc_rx {
            let mut fresh: Vec<(String, String)> = Vec::new();
            while let Ok(pair) = rx.try_recv() {
                fresh.push(pair);
            }
            for pair in fresh {
                if !self.java_found.iter().any(|(_, a)| *a == pair.1) {
                    self.java_found.push(pair);
                }
            }
        }
        if self.java_writer.is_none() && self.java_rx.is_none() {
            if let Some(addr) = self.java_addr.clone() {
                if self.boot_stage >= 6 {
                    // "auto": resolve against the running multicast
                    // listener instead of rebinding UDP 4445 (that
                    // bind failed with os error 10048 when the menu
                    // feed was already up). Wait until a host is heard.
                    let addr = if addr == "auto" {
                        match self.java_found.first() {
                            Some((_, a)) => a.clone(),
                            None => String::new(),
                        }
                    } else {
                        addr
                    };
                    if addr.is_empty() {
                        return;
                    }
                    self.java_addr = Some(addr.clone());
                    let (tx, rx) = std::sync::mpsc::channel();
                    let name = std::env::var("VOXEL_JAVA_NAME")
                        .ok()
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| "VoxelPlayer".to_string());
                    match voxel_skeleton::java_client::spawn(&addr, &name, tx) {
                        Ok(w) => {
                            self.java_writer = Some(w);
                            self.java_rx = Some(rx);
                            self.world.set_external(true);
                        }
                        Err(e) => {
                            eprintln!("Java server connect failed: {e}");
                            self.java_addr = None;
                            self.java_in_game = false;
                            if let Some(menu) = &mut self.menu {
                                menu.set_mp_status(format!("Falha ao conectar: {e}"));
                            }
                        }
                    }
                }
            }
        }
        // Outbound gameplay packets ONLY after Connected (beta.6.19):
        // java_writer exists from TCP connect, but login/configuration
        // packets are still in flight â€” sending play-state packets
        // (tick_end/carried/creative_slot) then makes the Java server
        // drop the connection ("server closed"). The headless probe
        // never sent early, which is why it passed while the game
        // failed.
        if self.java_in_game {
            if let Some(w) = &self.java_writer {
            let sel = self.inventory.selected as i16;
            if sel != self.java_last_carried {
                self.java_last_carried = sel;
                w.carried(sel);
            }
            // Creative inventory: keep the server's held slot equal
            // to our selected stack so place/destroy act on it.
            // Creative-mode slot writes ONLY in creative gamemode â€”
            // in survival the server must own the inventory.
            let held = if self.java_gamemode == 1 {
                self.inventory.selected_stack().and_then(|st| match st.item {
                    Item::Block(b) => Some((b, st.count as i32)),
                    _ => None,
                })
            } else {
                None
            };
            if self.java_gamemode == 1 {
                let want = held.and_then(|(b, n)| {
                    vanilla_item_id_for_block(b).map(|iid| (self.inventory.selected as i16, iid, n))
                });
                let want = match want {
                    Some(w) => Some(w),
                    None => Some((self.inventory.selected as i16, 0, 0)),
                };
                if want != self.java_last_creative {
                    if let Some((slot, iid, n)) = want {
                        w.creative_slot(slot, iid, n);
                        self.java_last_creative = want;
                    }
                }
            }
            let due = self
                .java_last_tick
                .map(|t| t.elapsed() >= Duration::from_millis(50))
                .unwrap_or(true);
            if due {
                self.java_last_tick = Some(Instant::now());
                w.tick_end();
            }
            }
        }
        let events: Vec<voxel_skeleton::java_client::JavaEvent> = match &self.java_rx {
            Some(rx) => {
                let mut v = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    v.push(ev);
                }
                v
            }
            None => return,
        };
        for ev in events {
            use voxel_skeleton::java_client::JavaEvent as JE;
            match ev {
                JE::Connected => {
                    // Fresh external shell (mirrors the LAN Hello
                    // entry): chunks arrive over the wire from here.
                    self.world = World::new(self.seed);
                    self.world.set_external(true);
                    self.survival = Survival::new();
                    self.inventory = Inventory::new();
                    self.xp = 0;
                    self.current_world_dir = None;
                    self.item_entities.clear();
                    self.mobs.clear();
                    self.java_players.clear();
                    self.java_dig_cell = None;
                    self.particles.clear();
                    self.clear_renderer_meshes();
                    self.loading_center = Some(player_chunk(self.player.pos));
                    // Re-anchor fall tracking on the (still panorama)
                    // pose; the Teleport event right after re-anchors
                    // again at the server spawn.
                    let p = self.player.pos;
                    let (py, pp) = (self.player.yaw, self.player.pitch);
                    self.player.teleport(p, py, pp);
                    self.java_in_game = true;
                    if let Some(menu) = &mut self.menu {
                        menu.clear_chat();
                    }
                    self.chat_sys("[Java] connected".to_string());
                    self.release_cursor();
                    self.set_screen(Some(Screen::Loading));
                }
                JE::Teleport { id, x, y, z, yaw, pitch } => {
                    // teleport() re-anchors the fall peak (beta.6.19):
                    // the panorama player's peak sits at panorama-spawn
                    // height, and the first grounded tick would report
                    // that whole drop as fall damage â€” instant death.
                    // Wire yaw/pitch are degrees (pitch + = down);
                    // Player stores radians (pitch + = up).
                    self.player.teleport(
                        [x as f32, (y + 64.0) as f32, z as f32],
                        yaw.to_radians(),
                        (-pitch.to_radians()).clamp(-1.55, 1.55),
                    );
                    // Keep the loading mesh center on the server's
                    // spawn, not the panorama player's chunk (the
                    // Loading screen otherwise meshes the wrong area
                    // and never completes).
                    if self.java_in_game {
                        self.loading_center = Some(player_chunk(self.player.pos));
                    }
                    if let Some(w) = &self.java_writer {
                        w.accept_teleport(id);
                    }
                }
                JE::GameMode(g) => {
                    self.java_gamemode = g;
                    self.game_mode = if g == 1 {
                        GameMode::Creative
                    } else {
                        GameMode::Survival
                    };
                }
                JE::Respawn => {
                    // Server respawned us: leave the death screen with
                    // a fresh survival state; the teleport + health
                    // packets that follow place and fill us in.
                    self.survival = Survival::new();
                    self.reset_input();
                    if let Some(menu) = &mut self.menu {
                        menu.clear_chat();
                    }
                    self.set_screen(None);
                    self.grab_cursor();
                }
                JE::Chunk { cx, cz, bytes } => {
                    if self.world.put_chunk_bytes(cx, cz, bytes) {
                        self.remesh_dirty(cx, cz);
                    }
                }
                JE::ForgetChunk { cx, cz } => {
                    self.world.unload_chunk(cx, cz);
                }
                JE::BlockUpdate { x, y, z, block } => {
                    let iy = y + 64;
                    if (0..voxel_skeleton::world::CHUNK_Y as i32).contains(&iy) {
                        let old = self.world.get_block(x, iy, z);
                        if old.is_chest_like_container() && !block.is_chest_like_container() {
                            self.world.take_chest(x, iy, z);
                        }
                        if old == Block::Furnace && block != Block::Furnace {
                            self.world.take_furnace(x, iy, z);
                        }
                        if self.world.get_block(x, iy, z) != block
                            && self.world.set_block(x, iy, z, block)
                        {
                            self.remesh_dirty(x, z);
                            self.refresh_powered_around(x, iy, z);
                        }
                    }
                }
                JE::Chat(text) => {
                    if let Some(menu) = &mut self.menu {
                        menu.push_chat(text, ChatKind::Player);
                    }
                }
                JE::InventoryContent { window: _, slots } => {
                    for (jslot, stack) in slots.iter().enumerate() {
                        let count = stack.map(|si| si.count.clamp(1, 64) as u8);
                        let item = stack.and_then(|si| java_item_to_item(si.item));
                        match java_inv_target(jslot) {
                            Some(t) if t < 36 => {
                                self.inventory.slots[t] = item.map(|it| ItemStack {
                                    item: it,
                                    count: count.unwrap_or(1),
                                    durability: None,
                                });
                            }
                            Some(_) => {
                                self.offhand_stack = item.map(|it| ItemStack {
                                    item: it,
                                    count: count.unwrap_or(1),
                                    durability: None,
                                });
                            }
                            None => {}
                        }
                    }
                }
                JE::InventorySlot { window: _, slot, item } => {
                    let count = item.map(|si| si.count.clamp(1, 64) as u8);
                    let mapped = item.and_then(|si| java_item_to_item(si.item));
                    match java_inv_target(slot as usize) {
                        Some(t) if t < 36 => {
                            self.inventory.slots[t] = mapped.map(|it| ItemStack {
                                item: it,
                                count: count.unwrap_or(1),
                                durability: None,
                            });
                        }
                        Some(_) => {
                            self.offhand_stack = mapped.map(|it| ItemStack {
                                item: it,
                                count: count.unwrap_or(1),
                                durability: None,
                            });
                        }
                        None => {}
                    }
                }
                JE::HeldSlot { slot } => {
                    self.inventory.selected = (slot.clamp(0, 8)) as usize;
                }
                JE::CursorItem(item) => {
                    self.cursor_stack = item.and_then(|si| {
                        java_item_to_item(si.item).map(|it| ItemStack {
                            item: it,
                            count: si.count.clamp(1, 64) as u8,
                            durability: None,
                        })
                    });
                }
                JE::SetHealth { health, food } => {
                    self.survival.health = health.clamp(0.0, 20.0);
                    self.survival.food = food.clamp(0, 20);
                }
                JE::EntitySpawn { id, type_name, x, y, z, yaw, pitch } => {
                    // Wire coords are Java Y (min_y -64); local sim
                    // space is index Y â€” convert once at ingress.
                    let iy = (y + 64.0) as f32;
                    if type_name == "item" {
                        self.java_item_pos.insert(id, [x as f32, iy, z as f32]);
                    } else if type_name == "player" {
                        // Mirrored Java player (beta.6.21): rendered with
                        // the same RemotePose path as the LAN peer.
                        let pos = [x as f32, iy, z as f32];
                        let yawr = yaw.to_radians();
                        self.java_players.insert(
                            id,
                            RemotePose {
                                pos,
                                yaw: yawr,
                                pitch: -pitch.to_radians(),
                                walk_pos: 0.0,
                                walk_speed: 0.0,
                                swing: 0.0,
                                sneaking: false,
                                crouch: 0.0,
                                swim: 0.0,
                                age: 0.0,
                                prev_pos: pos,
                                render_pos: pos,
                                prev_yaw: yawr,
                                render_yaw: yawr,
                                interp_t: 1.0,
                                held: None,
                                aiming_bow: false,
                            },
                        );
                    } else if let Some(kind) = java_mob_kind(&type_name) {
                        let mid = JAVA_MOB_ID_BASE + id as u64;
                        if !self.mobs.iter().any(|m| m.id == mid) {
                            let mut m = make_mob(kind, [x as f32, iy, z as f32], yaw);
                            m.id = mid;
                            m.target_yaw = yaw;
                            self.mobs.push(m);
                        }
                    }
                }
                JE::EntityMove { id, dx, dy, dz, yaw, pitch } => {
                    let delta = [dx as f32 / 4096.0, dy as f32 / 4096.0, dz as f32 / 4096.0];
                    if let Some(rp) = self.java_players.get_mut(&id) {
                        rp.prev_pos = rp.pos;
                        rp.pos[0] += delta[0];
                        rp.pos[1] += delta[1];
                        rp.pos[2] += delta[2];
                        let horiz = delta[0].hypot(delta[2]);
                        rp.walk_pos += horiz * 2.2;
                        rp.walk_speed = if horiz > 0.002 { 1.0 } else { 0.0 };
                        if let Some(y) = yaw {
                            rp.prev_yaw = rp.yaw;
                            rp.yaw = y.to_radians();
                        }
                        if let Some(p) = pitch {
                            rp.pitch = -p.to_radians();
                        }
                        rp.interp_t = 0.0;
                    }
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.id == JAVA_MOB_ID_BASE + id as u64) {
                        m.pos[0] += delta[0];
                        m.pos[1] += delta[1];
                        m.pos[2] += delta[2];
                        if let Some(y) = yaw {
                            m.yaw = y;
                            m.target_yaw = y;
                        }
                    }
                    if let Some(pos) = self.java_item_pos.get_mut(&id) {
                        pos[0] += delta[0];
                        pos[1] += delta[1];
                        pos[2] += delta[2];
                    }
                }
                JE::EntityTeleport { id, x, y, z, yaw, pitch } => {
                    let iy = (y + 64.0) as f32;
                    if let Some(rp) = self.java_players.get_mut(&id) {
                        rp.prev_pos = rp.pos;
                        rp.pos = [x as f32, iy, z as f32];
                        rp.prev_yaw = rp.yaw;
                        rp.yaw = yaw.to_radians();
                        rp.pitch = -pitch.to_radians();
                        rp.interp_t = 0.0;
                    }
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.id == JAVA_MOB_ID_BASE + id as u64) {
                        m.pos = [x as f32, iy, z as f32];
                        m.yaw = yaw;
                        m.target_yaw = yaw;
                    }
                    if let Some(pos) = self.java_item_pos.get_mut(&id) {
                        *pos = [x as f32, iy, z as f32];
                    }
                }
                JE::EntityRemove(ids) => {
                    self.mobs.retain(|m| {
                        if m.id < JAVA_MOB_ID_BASE {
                            return true;
                        }
                        !ids.contains(&((m.id - JAVA_MOB_ID_BASE) as i32))
                    });
                    for id in &ids {
                        self.java_item_pos.remove(id);
                        self.java_players.remove(id);
                    }
                }
                JE::ItemEntityData { id, item } => {
                    if let (Some(si), Some(pos)) = (item, self.java_item_pos.get(&id).copied()) {
                        if let Some(it) = java_item_to_item(si.item) {
                            let stack = ItemStack {
                                item: it,
                                count: si.count.clamp(1, 64) as u8,
                                durability: None,
                            };
                            self.spawn_dropped_stack(stack, pos, [0.0; 3]);
                        }
                    }
                }
                JE::Disconnect(msg) => {
                    eprintln!("[Java] disconnect: {msg}");
                    let was_in_game = self.java_in_game;
                    self.java_writer = None;
                    self.java_rx = None;
                    self.java_addr = None;
                    self.java_in_game = false;
                    self.world.set_external(false);
                    if was_in_game {
                        self.load_ephemeral_backdrop();
                        self.set_screen(Some(Screen::Title));
                        self.chat_sys(format!("[Java] {msg}"));
                    } else if let Some(menu) = &mut self.menu {
                        menu.set_mp_status(format!("[Java] {msg}"));
                    }
                }
            }
        }
    }

    /// Mirror LAN outbound messages onto the Java wire (beta.6.6):
    /// block edits become dig/place packets, Pos becomes movement,
    /// Chat becomes chat. Local edits already applied locally; the
    /// server echo (block_update) re-applies idempotently.
    fn java_on_net_msg(&mut self, msg: &net::NetMsg) {
        if !self.java_in_game {
            return;
        }
        let Some(w) = &self.java_writer else { return };
        match msg {
            net::NetMsg::Block { x, y, z, block } => {
                self.java_seq = self.java_seq.wrapping_add(1);
                let jy = *y - 64;
                if *block == Block::Air.id() {
                    // Dig completion (beta.6.21): STOP if a START went
                    // out via Breaking, else START+STOP (instant break).
                    let cell = (*x, jy, *z);
                    if self.java_dig_cell == Some(cell) {
                        self.java_seq = self.java_seq.wrapping_add(1);
                        w.destroy(*x, jy, *z, 2, 1, self.java_seq);
                    } else {
                        w.destroy(*x, jy, *z, 0, 1, self.java_seq);
                        self.java_seq = self.java_seq.wrapping_add(1);
                        w.destroy(*x, jy, *z, 2, 1, self.java_seq);
                    }
                    self.java_dig_cell = None;
                } else {
                    // use_item_on references the CLICKED block + face;
                    // find a solid neighbour of the placed cell.
                    let mut click = None;
                    for (face, (dx, dy, dz)) in [
                        (0, (0, -1, 0)), // face 0 = down: clicked above
                        (1, (0, 1, 0)),
                        (2, (0, 0, -1)),
                        (3, (0, 0, 1)),
                        (4, (-1, 0, 0)),
                        (5, (1, 0, 0)),
                    ] {
                        let (nx, ny, nz) = (*x + dx, *y + dy, *z + dz);
                        let nb = self.world.get_block(nx, ny, nz);
                        if nb != Block::Air && nb != Block::Water && nb != Block::Lava {
                            click = Some((face, nx, ny - 64, nz));
                            break;
                        }
                    }
                    if let Some((face, cx, cy, cz)) = click {
                        w.place(
                            cx,
                            cy,
                            cz,
                            face,
                            *x as f64 + 0.5,
                            jy as f64,
                            *z as f64 + 0.5,
                            self.java_seq,
                        );
                    }
                }
            }
            net::NetMsg::Breaking { x, y, z, stage } => {
                // Dig start/abort mirroring (beta.6.21): first crack
                // stage on a cell sends START, a -1 reset sends ABORT.
                let cell = (*x, *y - 64, *z);
                if *stage >= 0 {
                    if self.java_dig_cell != Some(cell) {
                        self.java_seq = self.java_seq.wrapping_add(1);
                        w.destroy(*x, *y - 64, *z, 0, 1, self.java_seq);
                        self.java_dig_cell = Some(cell);
                    }
                } else if self.java_dig_cell == Some(cell) {
                    self.java_seq = self.java_seq.wrapping_add(1);
                    w.destroy(*x, *y - 64, *z, 1, 1, self.java_seq);
                    self.java_dig_cell = None;
                }
            }
            net::NetMsg::Chat { text, .. } => {
                // Local chat text is pre-formatted "<name> body"; the
                // Java server wraps it with our name itself â€” send the
                // bare body or Java shows "<<name> body>".
                let name = std::env::var("VOXEL_JAVA_NAME")
                    .ok()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "VoxelPlayer".to_string());
                let body = text
                    .strip_prefix(&format!("<{name}> "))
                    .unwrap_or(text.as_str());
                w.chat(body);
            }
            net::NetMsg::MobHit { id, .. } => {
                if *id >= JAVA_MOB_ID_BASE {
                    w.attack((*id - JAVA_MOB_ID_BASE) as i32);
                }
            }
            net::NetMsg::DropItem { .. } => w.drop_item(false),
            net::NetMsg::Pos { pos, yaw, pitch, .. } => {
                // Radians (ours) -> degrees (wire); pitch sign flips
                // (ours +up, wire +down).
                w.move_pos_rot(
                    pos[0] as f64,
                    (pos[1] - 64.0) as f64,
                    pos[2] as f64,
                    yaw.to_degrees(),
                    -pitch.to_degrees(),
                    self.player.on_ground,
                );
            }
            _ => {}
        }
    }

    fn poll_net(&mut self) {
        self.poll_java();
        let events: Vec<NetEvent> = match &self.net_rx {
            Some(rx) => {
                let mut v = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    v.push(ev);
                }
                v
            }
            None => return,
        };
        for ev in events {
            match ev {
                NetEvent::AcceptedWithWriter(w) => {
                    self.net_writer = Some(w);
                    if self.lan_hosting {
                        let hello = net::NetMsg::Hello {
                            protocol: net::LAN_PROTOCOL,
                            name: self.world_name.clone(),
                            seed: self.seed,
                            flat: self.world.is_flat(),
                            game_mode: match self.game_mode {
                                GameMode::Creative => "creative".to_string(),
                                GameMode::Survival => "survival".to_string(),
                            },
                            difficulty: self.difficulty.clone(),
                            time_of_day: self.time_of_day,
                            spawn: self.spawn_pos,
                            pos: self.player.pos,
                            yaw: self.player.yaw,
                            pitch: self.player.pitch,
                        };
                        self.net_send(hello);
                        self.lan_announce_players
                            .store(2, std::sync::atomic::Ordering::Relaxed);
                        let pt = self.options.lang == menu::Lang::Pt;
                        self.chat_sys(
                            if pt {
                                "Jogador conectado Ã  LAN".to_string()
                            } else {
                                "Player joined the LAN".to_string()
                            },
                        );
                    }
                }
                NetEvent::Hello(msg) => self.apply_lan_hello(*msg),
                NetEvent::Pos {
                    pos,
                    yaw,
                    pitch,
                    walk_pos,
                    walk_speed,
                    swing,
                    sneaking,
                    swim,
                    held_item,
                    aiming_bow,
                } => {
                    // Interpolation restart: ease from the CURRENT
                    // render pose to the new target over one interval.
                    let (prev_pos, render_pos, prev_yaw, render_yaw, crouch0, age0, walk_corr) =
                        match &self.remote_player {
                            Some(rp) => (
                                rp.render_pos,
                                rp.render_pos,
                                rp.render_yaw,
                                rp.render_yaw,
                                rp.crouch,
                                rp.age,
                                rp.walk_pos + (walk_pos - rp.walk_pos) * 0.35,
                            ),
                            None => (pos, pos, yaw, yaw, 0.0, 0.0, walk_pos),
                        };
                    self.remote_player = Some(RemotePose {
                        pos,
                        yaw,
                        pitch,
                        walk_pos: walk_corr,
                        walk_speed,
                        swing,
                        sneaking,
                        crouch: crouch0,
                        swim,
                        age: age0,
                        prev_pos,
                        render_pos,
                        prev_yaw,
                        render_yaw,
                        interp_t: 0.0,
                        held: if held_item.is_empty() {
                            None
                        } else {
                            Item::from_canonical_name(&held_item)
                        },
                        aiming_bow,
                    });
                }
                NetEvent::DropItem {
                    id,
                    item,
                    count,
                    pos,
                    vel,
                } => {
                    if !self.item_entities.iter().any(|e| e.id == id) {
                        if let Some(it) = Item::from_canonical_name(&item) {
                            if push_item_entity(
                                &mut self.item_entities,
                                ItemStack::new(it, count),
                                pos,
                                vel,
                            ) {
                                if let Some(e) = self.item_entities.last_mut() {
                                    e.id = id;
                                }
                            }
                        }
                    }
                }
                NetEvent::PickupItem { id } => {
                    self.item_entities.retain(|e| e.id != id);
                }
                NetEvent::Breaking { x, y, z, stage } => {
                    self.remote_crack = if stage < 0 {
                        None
                    } else {
                        Some(([x, y, z], stage.min(9) as u8))
                    };
                }
                NetEvent::MobSpawn { id, kind, pos, yaw } => {
                    if !self.mobs.iter().any(|m| m.id == id) {
                        if let Some(k) = mob_kind_from_name(&kind) {
                            self.mobs.push(Mob {
                                id,
                                kind: k,
                                pos,
                                vel: [0.0; 3],
                                yaw,
                                target_yaw: yaw,
                                state: MobState::Idle,
                                state_timer: 1.0,
                                health: mob_max_health(k),
                                hurt_timer: 0.0,
                                death_timer: 0.0,
                                age: 0.0,
                                anim_pos: 0.0,
                                anim_speed: 0.0,
                                flap: 0.0,
                                flap_speed: 0.0,
                                flapping: 0.0,
                                graze_tick: 0.0,
                                on_ground: true,
                                tick_accumulator: 0.0,
                                attack_cooldown: 0.0,
                                invuln_time: 0.0,
                                last_hurt: 0.0,
                                swing_timer: 0.0,
                                size: mob_default_size(k),
                                effect_timer: 0.0,
        hold: false,
                            });
                        }
                    }
                }
                NetEvent::MobPose {
                    id,
                    pos,
                    yaw,
                    walk_pos,
                    walk_speed,
                    swing,
                } => {
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                        m.pos = pos;
                        m.yaw = yaw;
                        m.target_yaw = yaw;
                        m.anim_pos = walk_pos;
                        m.anim_speed = walk_speed;
                        m.swing_timer = if swing > 0.0 { (1.0 - swing) * 0.3 } else { 0.0 };
                        m.on_ground = true;
                    }
                }
                NetEvent::MobDespawn { id } => {
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                        if m.death_timer <= 0.0 {
                            m.death_timer = MOB_DEATH_TIME;
                        }
                    }
                }
                NetEvent::MobHit {
                    id,
                    damage,
                    dir,
                    crit,
                } => {
                    // Clientâ†’host: host applies to its authoritative mob.
                    if crit {
                        if let Some(m) = self.mobs.iter().find(|m| m.id == id) {
                            let at = [m.pos[0], m.pos[1] + 0.9, m.pos[2]];
                            spawn_crit_burst(&mut self.particles, at, &mut self.rng_state);
                        }
                    }
                    let mut died: Option<(EntityKind, u8, [f32; 3])> = None;
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                        if m.death_timer <= 0.0 {
                            let applied = mob_hurt(m, damage);
                            m.health -= applied;
                            m.hurt_timer = MOB_HURT_TIME;
                            if applied > 0.0 {
                                let glen = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-3);
                                let (ddx, ddz) = (dir[0] / glen, dir[1] / glen);
                                m.vel[0] = m.vel[0] * 0.5 + ddx * 0.4;
                                m.vel[2] = m.vel[2] * 0.5 + ddz * 0.4;
                                m.vel[1] = if m.on_ground {
                                    (m.vel[1] * 0.5 + 0.4).min(0.4)
                                } else {
                                    m.vel[1] * 0.5
                                };
                                if m.kind.is_hostile() {
                                    m.state = MobState::Chase;
                                } else {
                                    m.state = MobState::Flee;
                                    m.state_timer = 3.0;
                                }
                            }
                            if m.health <= 0.0 && m.death_timer <= 0.0 {
                                m.death_timer = MOB_DEATH_TIME;
                                died = Some((
                                    m.kind,
                                    m.size,
                                    [m.pos[0], m.pos[1] + 0.4, m.pos[2]],
                                ));
                            }
                        }
                    }
                    if let Some((kind, size, pos)) = died {
                        self.mob_death_rewards(kind, size, pos);
                        self.net_send(net::NetMsg::MobDespawn { id });
                    }
                }
                NetEvent::ArrowSpawn {
                    pos,
                    vel,
                    base_damage,
                } => {
                    self.arrows.push(Arrow {
                        pos,
                        vel,
                        from_player: false,
                        stuck: false,
                        age: 0.0,
                        base_damage,
                        effect: 0,
                    });
                }
                NetEvent::Hit { damage, dir, crit } => {
                    // v0.31 PvP: remote melee hit on THIS player.
                    if !self.is_creative() && damage > 0.0 {
                        self.survival.damage_typed(damage, 0.1, true);
                        let glen = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-3);
                        let (dx, dz) = (dir[0] / glen, dir[1] / glen);
                        self.player.vel[0] = self.player.vel[0] * 0.5 + dx * 0.4;
                        self.player.vel[2] = self.player.vel[2] * 0.5 + dz * 0.4;
                        self.player.vel[1] = if self.player.on_ground {
                            (self.player.vel[1] * 0.5 + 0.4).min(0.4)
                        } else {
                            self.player.vel[1] * 0.5
                        };
                        if crit {
                            let at = [
                                self.player.pos[0],
                                self.player.pos[1] + 0.9,
                                self.player.pos[2],
                            ];
                            spawn_crit_burst(&mut self.particles, at, &mut self.rng_state);
                        }
                    }
                }
                NetEvent::Block { x, y, z, block } => {
                    let b = Block::from_id(block);
                    // A remote edit replacing a container removes its
                    // stored state too (contents are not LAN-synced;
                    // the block itself is).
                    let old = self.world.get_block(x, y, z);
                    if old.is_chest_like_container() && !b.is_chest_like_container() {
                        self.world.take_chest(x, y, z);
                    }
                    if old == Block::Furnace && b != Block::Furnace {
                        self.world.take_furnace(x, y, z);
                    }
                    if self.world.get_block(x, y, z) != b && self.world.set_block(x, y, z, b) {
                        self.remesh_dirty(x, z);
                        if b.is_repeater() {
                            self.register_repeater((x, y, z));
                        } else {
                            self.unregister_repeater((x, y, z));
                        }
                        // v0.26: remote power edits drive local doors too.
                        self.refresh_powered_around(x, y, z);
                    }
                }
                NetEvent::Chat { from_player, text } => {
                    if let Some(menu) = &mut self.menu {
                        menu.push_chat(
                            text,
                            if from_player {
                                ChatKind::Player
                            } else {
                                ChatKind::System
                            },
                        );
                    }
                }
                NetEvent::Gone => {
                    self.net_writer = None;
                    self.net_rx = None;
                    self.net_connect_deadline = None;
                    self.remote_player = None;
                    if self.is_lan_client {
                        self.is_lan_client = false;
                        self.load_ephemeral_backdrop();
                        self.set_screen(Some(Screen::Title));
                        let pt = self.options.lang == menu::Lang::Pt;
                        self.chat_sys(
                            if pt {
                                "Desconectado do servidor LAN"
                            } else {
                                "Disconnected from the LAN server"
                            }
                            .to_string(),
                        );
                    } else if self.lan_hosting {
                        self.lan_hosting = false;
                        self.stop_lan_announcer();
                        let pt = self.options.lang == menu::Lang::Pt;
                        self.chat_sys(
                            if pt {
                                "Jogador desconectou da LAN"
                            } else {
                                "Player left the LAN"
                            }
                            .to_string(),
                        );
                    }
                    return;
                }
                NetEvent::ConnectFailed(e) => {
                    self.lan_hosting = false;
                    self.stop_lan_announcer();
                    self.net_rx = None;
                    self.net_connect_deadline = None;
                    if let Some(menu) = &mut self.menu {
                        let pt = self.options.lang == menu::Lang::Pt;
                        menu.set_mp_status(format!(
                            "{}: {e}",
                            if pt { "Falha" } else { "Failed" }
                        ));
                    }
                    let pt = self.options.lang == menu::Lang::Pt;
                    self.chat_sys(format!(
                        "{}: {e}",
                        if pt { "LAN falhou" } else { "LAN failed" }
                    ));
                    return;
                }
            }
        }
    }

    /// Client side: adopt the host's world identity (same seed generates
    /// the same terrain; only live edits sync in v1).
    fn apply_lan_hello(&mut self, msg: net::NetMsg) {
        if self.lan_hosting || self.is_lan_client {
            return;
        }
        if let net::NetMsg::Hello {
            protocol,
            name,
            seed,
            flat,
            game_mode,
            difficulty,
            time_of_day,
            spawn,
            pos,
            yaw,
            pitch,
        } = msg
        {
            if protocol != net::LAN_PROTOCOL {
                let pt = self.options.lang == menu::Lang::Pt;
                self.chat_sys(
                    if pt {
                        "Protocolo incompatÃ­vel com o host"
                    } else {
                        "Incompatible protocol with host"
                    }
                    .to_string(),
                );
                return;
            }
            let mut world = World::new(seed);
            world.set_flat(flat);
            // Generate around the JOIN position (the host's current
            // pos), not the world spawn: the client enters through
            // the progressive Loading screen (below) and streams the
            // rest â€” entering play instantly over unmeshed terrain
            // was the client's severe input lag (v0.35.1).
            let (scx, scz) = player_chunk(pos);
            world.ensure_area(scx, scz, self.load_radius().min(3));
            self.world = world;
            self.player = Player::new(pos);
            self.player.yaw = yaw;
            self.player.pitch = pitch;
            self.survival = Survival::new();
            self.survival
                .set_difficulty(difficulty_from_canonical(&difficulty));
            self.inventory = Inventory::new();
            self.xp = 0;
            self.spawn_pos = spawn;
            self.time_of_day = time_of_day;
            self.seed = seed;
            self.world_name = name;
            self.game_mode = game_mode_from_canonical(&game_mode);
            self.difficulty = difficulty;
            self.allow_cheats = false;
            self.current_world_dir = None;
            self.is_lan_client = true;
            self.net_connect_deadline = None;
            self.scan_repeaters();
            self.item_entities.clear();
            self.mobs.clear();
            self.particles.clear();
            self.clear_renderer_meshes();
            self.loading_center = Some(player_chunk(pos));
            self.time_accumulator = 0.0;
            // Seed the remote pose from Hello so the host is visible the
            // instant the client joins (first Pos arrives ~0.1s later).
            self.remote_player = Some(RemotePose {
                pos,
                yaw,
                pitch,
                walk_pos: 0.0,
                walk_speed: 0.0,
                swing: 0.0,
                sneaking: false,
                crouch: 0.0,
                swim: 0.0,
                age: 0.0,
                prev_pos: pos,
                render_pos: pos,
                prev_yaw: yaw,
                render_yaw: yaw,
                interp_t: 1.0,
                held: None,
                aiming_bow: false,
            });
            if let Some(menu) = &mut self.menu {
                self.furnace_open_pos = None;
                self.chest_open_pos = None;
            menu.clear_chat();
            }
            let pt = self.options.lang == menu::Lang::Pt;
            self.chat_sys(
                if pt {
                    "Conectado ao mundo LAN"
                } else {
                    "Connected to the LAN world"
                }
                .to_string(),
            );
            // Enter through the progressive Loading screen like a
            // singleplayer world load: it releases the cursor, meshes
            // the join area (streaming budget in render_frame), and
            // hands over to play only when meshed == required. The
            // host was already in-world; entering play instantly here
            // made every frame pay generation+meshing+relight.
            self.release_cursor();
            self.set_screen(Some(Screen::Loading));
        }
    }

    fn handle_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::OpenLan => {
                self.start_lan_host();
            }
            MenuAction::ConnectLan(addr) => {
                // A row click on a discovered Java host (or the same
                // address typed by hand) must take the Java wire, not
                // the Rust LAN protocol â€” dialing the latter against a
                // Java server just times out with no useful message.
                let trimmed = addr.trim().to_string();
                if self.java_found.iter().any(|(_, a)| *a == trimmed) {
                    self.connect_java(trimmed);
                } else {
                    self.connect_lan(addr);
                }
            }
            MenuAction::ConnectJava(addr) => {
                self.connect_java(addr);
            }
            MenuAction::LanRefresh => {
                self.lan_scan_rx = None;
                self.lan_scan_started = None;
                self.start_lan_scan();
            }
            MenuAction::FurnaceSlotClick { which, button } => {
                if let Some((x, y, z)) = self.furnace_open_pos {
                    if button == SlotButton::QuickMove {
                        let mut temp = {
                            let egg = self.world.furnace_mut(x, y, z);
                            [egg.input.take(), egg.fuel.take(), egg.output.take()]
                        };
                        let idx = (which as usize).min(2);
                        quick_move_stack(&mut temp[idx], &mut self.inventory.slots);
                        let egg = self.world.furnace_mut(x, y, z);
                        egg.input = temp[0].take();
                        egg.fuel = temp[1].take();
                        egg.output = temp[2].take();
                    } else {
                        // Vanilla furnace slots validate placement:
                        // input takes smeltables, fuel takes fuel,
                        // output is take-only (pickup still works).
                        let allowed = match which {
                            0 => self
                                .cursor_stack
                                .map_or(true, |c| smelt_result(c.item).is_some()),
                            1 => self
                                .cursor_stack
                                .map_or(true, |c| fuel_seconds(c.item) > 0.0),
                            _ => self.cursor_stack.is_none(),
                        };
                        if allowed {
                            let egg = self.world.furnace_mut(x, y, z);
                            let target = match which {
                                0 => &mut egg.input,
                                1 => &mut egg.fuel,
                                _ => &mut egg.output,
                            };
                            match button {
                                SlotButton::Left => {
                                    cursor_left_click(&mut self.cursor_stack, target)
                                }
                                SlotButton::Right => {
                                    cursor_right_click(&mut self.cursor_stack, target)
                                }
                                SlotButton::QuickMove => unreachable!("handled above"),
                            }
                        }
                    }
                    // v0.35.2: a comparator may be reading this furnace.
                    self.refresh_powered_around(x, y, z);
                }
            }
            MenuAction::ChestSlotClick { slot, button } => {
                if let Some((x, y, z)) = self.chest_open_pos {
                    if slot < voxel_skeleton::inventory::CHEST_SLOTS {
                        if button == SlotButton::QuickMove {
                            let chest = self.world.chest_mut(x, y, z);
                            quick_move_stack(&mut chest.slots[slot], &mut self.inventory.slots);
                        } else {
                            let chest = self.world.chest_mut(x, y, z);
                            let target = &mut chest.slots[slot];
                            match button {
                                SlotButton::Left => {
                                    cursor_left_click(&mut self.cursor_stack, target)
                                }
                                SlotButton::Right => {
                                    cursor_right_click(&mut self.cursor_stack, target)
                                }
                                SlotButton::QuickMove => unreachable!("handled above"),
                            }
                        }
                        // v0.35.2: a comparator may be reading this chest.
                        self.refresh_powered_around(x, y, z);
                    }
                }
            }
            MenuAction::ChatSend(text) => {
                self.handle_chat_send(text);
            }
            MenuAction::CreativePick(stack) => {
                // Return any carried stack to the inventory first;
                // only take the pick when the cursor ends up empty
                // (a full inventory keeps the old stack, no loss).
                if let Some(held) = self.cursor_stack.take() {
                    self.cursor_stack =
                        return_stack_to_inventory(&mut self.inventory, held);
                }
                if self.cursor_stack.is_none() {
                    self.cursor_stack = Some(stack);
                }
            }
            MenuAction::CloseSignEditor => {
                if let Some(menu) = &mut self.menu {
                    if let Some((pos, lines)) = menu.take_sign_edit() {
                        let st = self.world.sign_mut(pos.0, pos.1, pos.2);
                        st.lines = lines;
                    }
                }
                self.set_screen(None);
                self.grab_cursor();
            }
            MenuAction::CancelSignEditor => {
                if let Some(menu) = &mut self.menu {
                    menu.take_sign_edit();
                }
                self.set_screen(None);
                self.grab_cursor();
            }
            MenuAction::None => {}
            MenuAction::ContinueSelected => {
                // From the title, Continue enters the most-recently-
                // modified world when it differs from the loaded one
                // (`list_worlds` is already sorted modified desc); from
                // pause it simply resumes. With no worlds at all and only
                // the ephemeral backdrop loaded there is nothing to
                // continue into, so the title stays up.
                if matches!(self.screen(), Some(Screen::Title)) {
                    match list_worlds(&worlds_root()).into_iter().next() {
                        Some(most_recent) => {
                            if !self.is_current_world(&most_recent.dir) {
                                self.return_cursor_and_grid();
                                self.save_all();
                                self.start_loading(&most_recent.dir, None, None);
                                return;
                            }
                        }
                        None => {
                            if self.current_world_dir.is_none() {
                                return;
                            }
                        }
                    }
                }
                // A dead player who went back to the title and continues
                // respawns here (kept inventory), matching the boot path.
                self.respawn_if_dead();
                self.reset_input();
                self.set_screen(None);
                self.grab_cursor();
            }
            MenuAction::LoadWorld(dir) => {
                if self.is_current_world(&dir) {
                    self.respawn_if_dead();
                    self.reset_input();
                    self.set_screen(None);
                    self.grab_cursor();
                } else {
                    self.return_cursor_and_grid();
                    self.save_all();
                    self.start_loading(&dir, None, None);
                }
            }
            MenuAction::NewWorld { name, seed } => {
                // Legacy action: plain Survival/normal creation.
                self.create_new_world(&name, seed, "survival", "normal", false, false);
            }
            MenuAction::NewWorldData {
                name,
                seed,
                game_mode,
                difficulty,
                allow_cheats,
                flat,
            } => {
                self.create_new_world(&name, seed, &game_mode, &difficulty, allow_cheats, flat);
            }
            MenuAction::DeleteWorld(dir) => self.delete_world(&dir),
            MenuAction::RenameWorld { dir, new_name } => {
                let new_name = new_name.trim();
                if new_name.is_empty() {
                    eprintln!("refusing to rename world {} to an empty name", dir.display());
                    return;
                }
                // Display name only: the folder never moves.
                match load_meta(&dir) {
                    Some(mut meta) => {
                        meta.name = new_name.to_string();
                        if let Err(e) = save_meta(&dir, &meta) {
                            eprintln!("failed to save renamed meta {}: {e}", dir.display());
                            return;
                        }
                    }
                    None => {
                        eprintln!("refusing to rename world without valid meta: {}", dir.display());
                        return;
                    }
                }
                if self.is_current_world(&dir) {
                    self.world_name = new_name.to_string();
                }
            }
            MenuAction::SetDifficulty(difficulty) => {
                let canonical = canonical_difficulty(&difficulty);
                self.difficulty = canonical.clone();
                self.survival
                    .set_difficulty(difficulty_from_canonical(&canonical));
                if let Some(dir) = self.current_world_dir.clone() {
                    let meta = self.current_meta();
                    match save_meta(&dir, &meta) {
                        Ok(()) => {
                            // Successful meta write: advance the autosave
                            // clock and stamp the toast (same instant).
                            let now = Instant::now();
                            self.last_autosave = Some(now);
                            self.last_successful_save = Some(now);
                        }
                        Err(e) => eprintln!("failed to save difficulty meta: {e}"),
                    }
                }
            }
            MenuAction::SaveWorld => {
                self.save_all();
            }
            MenuAction::ExitToTitle => {
                self.return_cursor_and_grid();
                self.crafting_open = false;
                self.save_all();
                self.reset_input();
                self.release_cursor();
                self.set_screen(Some(Screen::Title));
            }
            MenuAction::Respawn => {
                if self.java_in_game {
                    // Server-authoritative respawn: ask the Java server
                    // (client_command perform_respawn); it answers with
                    // respawn + teleport + health. A local Player::new
                    // here would strand us at the panorama spawn in an
                    // empty external world.
                    if let Some(w) = &self.java_writer {
                        w.perform_respawn();
                    }
                    self.return_cursor_and_grid();
                    self.reset_input();
                } else {
                    self.return_cursor_and_grid();
                    self.player = Player::new(self.spawn_pos);
                    self.survival = self.fresh_survival();
                    self.reset_input();
                    self.set_screen(None);
                    self.grab_cursor();
                }
            }
            MenuAction::Quit => {
                self.return_cursor_and_grid();
                self.save_all();
                self.quit_requested = true;
            }
            MenuAction::OptionsChanged(options) => self.apply_options(options),
            MenuAction::OpenResourcePacksFolder => open_resource_packs_folder(),
            MenuAction::ResourcePacksChanged { disabled, order } => {
                self.reload_resource_packs(disabled, order)
            }
            MenuAction::InventorySlotClick { slot, button } => {
                self.handle_inventory_slot_click(slot, button);
            }
            MenuAction::CraftSlotClick { cell, button } => {
                self.handle_craft_slot_click(cell, button);
            }
            MenuAction::CraftResultClick => self.handle_craft_result_click(),
            MenuAction::InventoryHotkey { slot, hotkey } => {
                // Empty cursor: 1-9 swap-moves a hovered stack with the
                // hotbar, or selects the hotbar slot when the hovered one
                // is empty (vanilla). Held stack: the hotkey swaps the
                // carried stack with that hotbar slot (vanilla).
                if self.cursor_stack.is_none() {
                    if self.inventory.slots[slot].is_some() {
                        self.inventory.swap_slots(slot, hotkey);
                    } else {
                        self.inventory.set_selected(hotkey);
                    }
                } else {
                    swap_cursor_with_hotbar(&mut self.cursor_stack, &mut self.inventory, hotkey);
                }
            }
        }
    }

    /// Active crafting width: 3 on a crafting table, 2 otherwise. The
    /// active cells are the contiguous prefix `0..width*width` of
    /// `craft_grid`, which is exactly the slice the matcher consumes.
    fn craft_width(&self) -> usize {
        if self.crafting_open { 3 } else { 2 }
    }

    fn handle_inventory_slot_click(&mut self, slot: usize, button: SlotButton) {
        if slot >= voxel_skeleton::inventory::INV_SLOTS {
            // Offhand sentinel: the inventory UI's offhand slot lives
            // outside the 36-slot array, and `App::offhand_stack` owns
            // that stack (no armor system exists, so any out-of-range
            // index is the offhand slot until one does).
            if button == SlotButton::QuickMove {
                quick_move_stack(&mut self.offhand_stack, &mut self.inventory.slots);
                return;
            }
            let cursor = &mut self.cursor_stack;
            let target = &mut self.offhand_stack;
            match button {
                SlotButton::Left => cursor_left_click(cursor, target),
                SlotButton::Right => cursor_right_click(cursor, target),
                SlotButton::QuickMove => unreachable!("handled above"),
            }
            return;
        }
        // v0.35.3 shift-click (quick-move): with a container open the
        // other side is the container; otherwise hotbar <-> backpack.
        if button == SlotButton::QuickMove {
            if let Some((x, y, z)) = self.chest_open_pos {
                let chest = self.world.chest_mut(x, y, z);
                quick_move_stack(&mut self.inventory.slots[slot], &mut chest.slots);
                self.refresh_powered_around(x, y, z);
                return;
            }
            if let Some((x, y, z)) = self.furnace_open_pos {
                let mut temp = {
                    let f = self.world.furnace_mut(x, y, z);
                    [f.input.take(), f.fuel.take(), f.output.take()]
                };
                // Vanilla furnace quick-move routes by item type:
                // smeltables to input, fuels to the fuel slot.
                let dest_range = match self.inventory.slots[slot].map(|s| s.item) {
                    Some(item) if smelt_result(item).is_some() => 0..1,
                    Some(item) if fuel_seconds(item) > 0.0 => 1..2,
                    _ => 0..0,
                };
                quick_move_stack(&mut self.inventory.slots[slot], &mut temp[dest_range]);
                let f = self.world.furnace_mut(x, y, z);
                f.input = temp[0].take();
                f.fuel = temp[1].take();
                f.output = temp[2].take();
                self.refresh_powered_around(x, y, z);
                return;
            }
            let (hot, back) = self.inventory.slots.split_at_mut(9);
            if slot < 9 {
                quick_move_stack(&mut hot[slot], back);
            } else {
                quick_move_stack(&mut back[slot - 9], hot);
            }
            return;
        }
        // Vanilla pickup semantics on every slot (v0.35.1: the old
        // hotbar-select affordance made LMB never pick a hotbar stack
        // up; number keys/scroll still change the held slot).
        let cursor = &mut self.cursor_stack;
        let target = &mut self.inventory.slots[slot];
        inventory_slot_click(slot, button, cursor, target);
    }

    fn handle_craft_slot_click(&mut self, cell: usize, button: SlotButton) {
        let width = self.craft_width();
        if cell >= width * width || cell >= self.craft_grid.len() {
            return;
        }
        let cursor = &mut self.cursor_stack;
        let target = &mut self.craft_grid[cell];
        match button {
            SlotButton::Left => cursor_left_click(cursor, target),
            SlotButton::Right => cursor_right_click(cursor, target),
            SlotButton::QuickMove => {
                quick_move_stack(target, &mut self.inventory.slots);
            }
        }
    }

    /// Left-click on the crafting result: consume one unit from each
    /// pattern cell of the active grid and add the result to the
    /// inventory (tools land in an empty slot at full durability). When
    /// the inventory cannot take the full result, the leftover goes to
    /// the cursor if it can hold it; if neither fits, nothing is consumed.
    fn handle_craft_result_click(&mut self) {
        let width = self.craft_width();
        let active_len = width * width;
        let Some(result) = match_recipe(&self.craft_grid[..active_len], width) else {
            return;
        };
        // Fit pre-check on a clone, so a full inventory never eats the grid.
        let mut sim = self.inventory.clone();
        let leftover = sim.add_item(result.item, u32::from(result.count));
        let cursor_takes = leftover == 0
            || match self.cursor_stack {
                None => true,
                Some(cursor) => {
                    cursor.item == result.item
                        && !result.item.is_tool()
                        && cursor.durability.is_none()
                        && result.durability.is_none()
                        && u32::from(cursor.count) + leftover <= 64
                }
            };
        if !cursor_takes {
            return;
        }
        let Some(consumed) = consume_recipe(&mut self.craft_grid[..active_len], width) else {
            return;
        };
        let leftover = self
            .inventory
            .add_item(consumed.item, u32::from(consumed.count));
        if leftover > 0 {
            let mut rest = consumed;
            rest.count = leftover as u8;
            // The fit pre-check above guarantees the cursor can take it:
            // empty cursor takes the stack, a matching one tops up.
            if let Some(cursor) = &mut self.cursor_stack {
                debug_assert_eq!(cursor.item, rest.item);
                cursor.count += rest.count;
            } else {
                self.cursor_stack = Some(rest);
            }
        }
    }

    fn current_meta(&self) -> WorldMeta {
        WorldMeta {
            version: SAVE_FORMAT_VERSION,
            name: self.world_name.clone(),
            seed: self.seed,
            game_mode: self.game_mode,
            difficulty: self.difficulty.clone(),
            allow_cheats: self.allow_cheats,
            flat: self.world.is_flat(),
            furnaces: self
                .world
                .furnaces()
                .iter()
                .map(|(&(x, y, z), f)| SavedFurnace {
                    x,
                    y,
                    z,
                    input: stack_to_saved(f.input),
                    fuel: stack_to_saved(f.fuel),
                    output: stack_to_saved(f.output),
                    cook_time: f.cook_time,
                    burn_time: f.burn_time,
                    burn_max: f.burn_max,
                })
                .collect(),
            chests: self
                .world
                .chests()
                .iter()
                .map(|(&(x, y, z), c)| SavedChest {
                    x,
                    y,
                    z,
                    items: c
                        .slots
                        .iter()
                        .map(|slot| stack_to_saved(*slot))
                        .collect(),
                })
                .collect(),
            signs: self
                .world
                .signs()
                .iter()
                .map(|(&(x, y, z), s)| SavedSign {
                    x,
                    y,
                    z,
                    lines: s.lines.to_vec(),
                    rotation: s.rotation,
                    color: s.color,
                    glowing: s.glowing,
                    waxed: s.waxed,
                })
                .collect(),
            spawn: self.spawn_pos,
            time_of_day: self.time_of_day,
            player: SavedPlayer {
                pos: self.player.pos,
                yaw: self.player.yaw,
                pitch: self.player.pitch,
                health: self.survival.health,
                food: self.survival.food,
                saturation: self.survival.saturation,
                exhaustion: self.survival.exhaustion,
                xp: self.xp,
                offhand: stack_to_saved(self.offhand_stack),
                inventory: self
                    .inventory
                    .to_saved()
                    .into_iter()
                    .map(|slot| {
                        slot.map(|(item, count, durability)| SavedStack {
                            block: item.canonical_name().to_string(),
                            count,
                            durability,
                        })
                    })
                    .collect(),
            },
        }
    }

    /// Saves every dirty chunk plus the full meta. Errors are logged, not
    /// propagated: autosave/close must never panic the game loop. While
    /// the ephemeral backdrop is loaded this is a no-op (returns false)
    /// so nothing is ever written to disk from the title backdrop. A
    /// fully successful save stamps both `last_autosave` (clock) and
    /// `last_successful_save` (toast); a meta-only success stamps only
    /// the clock, so a failed chunk write never toasts as saved.
    fn save_all(&mut self) -> bool {
        if self.is_lan_client || self.java_writer.is_some() {
            return true; // client worlds are ephemeral: never write them
        }
        let Some(dir) = self.current_world_dir.clone() else {
            return false;
        };
        let chunks_ok = match save_dirty_chunks(&mut self.world, &dir) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("save_dirty_chunks failed: {e}");
                false
            }
        };
        let meta = self.current_meta();
        let meta_ok = match save_meta(&dir, &meta) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("save_meta failed: {e}");
                false
            }
        };
        if meta_ok {
            let now = Instant::now();
            self.last_autosave = Some(now);
            if chunks_ok {
                self.last_successful_save = Some(now);
            }
        }
        chunks_ok && meta_ok
    }

    /// Before any `ensure_area` eviction in a frame: if a dirty chunk sits
    /// beyond `load_radius + 2` (Chebyshev) of the player chunk, the next
    /// `ensure_area` would evict and discard it â€” save dirty chunks first.
    fn save_doomed_dirty_before_ensure(&mut self) {
        let Some(dir) = self.current_world_dir.clone() else {
            return;
        };
        let (pcx, pcz) = player_chunk(self.player.pos);
        let keep = self.load_radius() as i64 + 2;
        let doomed = self.world.dirty_chunks().iter().any(|&(cx, cz)| {
            (cx as i64 - pcx as i64)
                .abs()
                .max((cz as i64 - pcz as i64).abs())
                > keep
        });
        if doomed {
            match save_dirty_chunks(&mut self.world, &dir) {
                Ok(n) => eprintln!("saved {n} dirty chunk(s) before unload"),
                Err(e) => eprintln!("save before unload failed: {e}"),
            }
        }
    }

    /// Reloads saved chunks from disk for not-yet-loaded chunks in the load
    /// area, before `ensure_area` would generate pristine terrain over
    /// their saved edits (e.g. chunks saved before an eviction).
    fn reset_breaking(&mut self) {
        self.break_target = None;
        self.break_progress = 0.0;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_crack(None);
        }
        // v0.32: tell the peer our crack stopped.
        if let Some((cell, _)) = self.break_sent.take() {
            self.net_send(net::NetMsg::Breaking {
                x: cell[0],
                y: cell[1],
                z: cell[2],
                stage: -1,
            });
        }
    }

    fn grab_cursor(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let grabbed = window
            .set_cursor_grab(CursorGrabMode::Confined)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Locked))
            .is_ok();
        if grabbed {
            window.set_cursor_visible(false);
            self.captured = true;
        }
    }

    fn release_cursor(&mut self) {
        if let Some(window) = &self.window {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
        }
        self.captured = false;
    }

    /// Gameplay keys only: called from `window_event` solely in `Playing`
    /// (no screen open). Esc opens the pause screen, E the inventory;
    /// both go through the centralized input reset + cursor release.
    /// F3 toggles the debug overlay under this same no-screen guard
    /// (and the menu re-checks `screen.is_none()` before flipping).
    fn handle_key(&mut self, event: KeyEvent) {
        let pressed = event.state == ElementState::Pressed;
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        match code {
            KeyCode::KeyW => {
                self.input.forward = pressed;
                if pressed && !event.repeat {
                    let now = Instant::now();
                    if sprint_double_tap(self.last_w_press, now, true) {
                        self.w_double_tap_sprint = true;
                    }
                    self.last_w_press = Some(now);
                } else if !pressed {
                    self.w_double_tap_sprint = false;
                }
            }
            KeyCode::KeyS => self.input.back = pressed,
            KeyCode::KeyA => self.input.left = pressed,
            KeyCode::KeyD => self.input.right = pressed,
            KeyCode::Space => {
                self.input.jump = pressed;
                // Creative flight is toggled by DOUBLE-TAPPING jump (vanilla),
                // not by a letter key.
                if pressed && !event.repeat && self.is_creative() {
                    let now = Instant::now();
                    if sprint_double_tap(self.last_space_press, now, true) {
                        self.player.flying = !self.player.flying;
                        self.last_space_press = None;
                    } else {
                        self.last_space_press = Some(now);
                    }
                }
            }
            // Shift (either side): fly descend via `down`, sneak via
            // `sneak` (the player ignores sneak while flying). Both
            // flags are tracked so releasing one Shift while the other
            // is still held does not drop the state.
            KeyCode::ShiftLeft => {
                self.shift_left_held = pressed;
                let shift = self.shift_left_held || self.shift_right_held;
                self.input.down = shift;
                self.input.sneak = shift && !self.player.flying;
            }
            KeyCode::ShiftRight => {
                self.shift_right_held = pressed;
                let shift = self.shift_left_held || self.shift_right_held;
                self.input.down = shift;
                self.input.sneak = shift && !self.player.flying;
            }
            KeyCode::ControlLeft => self.ctrl_left_held = pressed,
            KeyCode::ControlRight => self.ctrl_right_held = pressed,

            KeyCode::Digit1 if pressed => {
                self.inventory.set_selected(0);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit2 if pressed => {
                self.inventory.set_selected(1);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit3 if pressed => {
                self.inventory.set_selected(2);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit4 if pressed => {
                self.inventory.set_selected(3);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit5 if pressed => {
                self.inventory.set_selected(4);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit6 if pressed => {
                self.inventory.set_selected(5);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit7 if pressed => {
                self.inventory.set_selected(6);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit8 if pressed => {
                self.inventory.set_selected(7);
                self.eat_progress = 0.0;
            }
            KeyCode::Digit9 if pressed => {
                self.inventory.set_selected(8);
                self.eat_progress = 0.0;
            }
            // F1 hides/shows the HUD (vanilla); toggle lives on the menu
            // like F3's debug overlay, F3 stays visible while hidden.
            KeyCode::F1 if pressed && !event.repeat => {
                if let Some(menu) = &mut self.menu {
                    let hidden = menu.hud_hidden();
                    menu.set_hud_hidden(!hidden);
                }
            }
            KeyCode::F3 if pressed && !event.repeat => {
                if let Some(menu) = &mut self.menu {
                    menu.toggle_debug();
                }
            }
            // F6 cycles the static entity preview (off -> Pig -> Cow ->
            // Sheep -> Chicken -> off). Gameplay keys only run with no
            // screen open, i.e. with a world open; the preview also clears
            // on world switch (start_loading / load_ephemeral_backdrop).
            KeyCode::F6 if pressed && !event.repeat => {
                self.entity_preview = next_entity_preview(self.entity_preview);
            }
            // F5 cycles the camera perspective (1st -> 3rd back -> 3rd
            // front/selfie -> 1st). Same no-screen guard as F3/F6 (this
            // handler only runs with no screen open); never persisted.
            KeyCode::F5 if pressed && !event.repeat => {
                self.perspective = self.perspective.next();
            }
            // Q drops one unit of the selected hotbar stack (gameplay
            // keys only run with no screen open, so menus never drop).
            KeyCode::KeyQ if pressed && !event.repeat => {
                self.drop_selected_hotbar_item();
            }
            // F swaps the selected hotbar stack with the offhand (vanilla;
            // the inventory screen's offhand slot reaches the same stack
            // through the `slot >= INV_SLOTS` sentinel).
            KeyCode::KeyF if pressed && !event.repeat => {
                std::mem::swap(
                    &mut self.offhand_stack,
                    &mut self.inventory.slots[self.inventory.selected],
                );
                self.eat_progress = 0.0;
            }
            KeyCode::Escape if pressed && !event.repeat => self.open_pause(),
            KeyCode::KeyE if pressed && !event.repeat => self.open_inventory(),
            _ => {}
        }
    }

    /// Keys while a screen is open (gameplay keys are suppressed by the
    /// caller; the event has already been forwarded to egui, which is
    /// what drives sliders/text fields/inventory hotkeys): Esc in
    /// Paused/Inventory closes back to play (mouse free; next click
    /// recaptures), E in Paused/Inventory also closes back to play.
    /// Title/Dead ignore both (E is text input on the title screen).
    fn handle_screen_key(&mut self, event: KeyEvent) {
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        // The sign editor closes on Esc even while a line has focus
        // (vanilla), so this runs before the text-field gate below.
        if self.screen() == Some(Screen::SignEditor) && code == KeyCode::Escape {
            self.handle_menu_action(MenuAction::CloseSignEditor);
            return;
        }
        // Text fields own the keyboard while focused: typing "e" in
        // a search box must not close the inventory (and digits/Q
        // must not hotkey-swap/drop). egui unfocuses on the first
        // Esc itself, vanilla-style.
        if self.menu.as_ref().is_some_and(|m| m.text_focused()) {
            return;
        }
        match (self.screen(), code) {
            (Some(Screen::Paused), KeyCode::Escape) => {
                self.reset_input();
                self.set_screen(None);
                self.grab_cursor();
            }
            (Some(Screen::Paused), KeyCode::KeyE) => {
                self.reset_input();
                self.set_screen(None);
                self.grab_cursor();
            }
            (Some(Screen::Inventory), KeyCode::Escape | KeyCode::KeyE) => {
                self.close_inventory();
            }
            // With a stack on the cursor the inventory hotbar keys swap it
            // with that hotbar slot (menu.rs stays silent while the cursor
            // is occupied), and Q tosses one unit of it into the world.
            (Some(Screen::Inventory), key) if self.cursor_stack.is_some() => {
                if let Some(hotkey) = digit_hotkey(key) {
                    swap_cursor_with_hotbar(&mut self.cursor_stack, &mut self.inventory, hotkey);
                    self.eat_progress = 0.0;
                } else if key == KeyCode::KeyQ {
                    self.drop_cursor_hotbar_item();
                }
            }
            _ => {}
        }
    }

    /// Remeshes already-meshed chunks whose sampled sky light changed
    /// under a relight drain (`apply_light_dirty_affected`), so border
    /// strips of neighbour chunks don't keep pre-edit baked light.
    /// Bounded: only affected chunks that are loaded AND already have
    /// a mesh (unmeshed chunks get fresh light when `mesh_batch` later
    /// builds them); `skip` lists chunks the caller just rebuilt.
    /// Builds meshes for many chunks across worker threads (bulk paths:
    /// pack reload, light-affected remesh). Results keep input order.
    /// Falls back to sequential for tiny batches.
    fn mesh_chunks_parallel(&self, coords: &[(i32, i32)]) -> Vec<((i32, i32), MeshData)> {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(4)
            .max(1);
        if coords.len() <= 1 || threads == 1 {
            return coords
                .iter()
                .map(|&(cx, cz)| {
                    (
                        (cx, cz),
                        build_chunk_mesh_with_models_ao(&self.world, cx, cz, &self.block_models, self.ao_enabled()),
                    )
                })
                .collect();
        }
        let ao_enabled = self.ao_enabled();
        let chunk_size = coords.len().div_ceil(threads);
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for slice in coords.chunks(chunk_size) {
                let world = &self.world;
                let models = &self.block_models;
                handles.push(scope.spawn(move || {
                    slice
                        .iter()
                        .map(|&(cx, cz)| {
                            (
                                (cx, cz),
                                build_chunk_mesh_with_models_ao(world, cx, cz, models, ao_enabled),
                            )
                        })
                        .collect::<Vec<_>>()
                }));
            }
            let mut out = Vec::with_capacity(coords.len());
            for h in handles {
                out.extend(h.join().expect("mesh worker panicked"));
            }
            out
        })
    }

    /// v0.35.9 perf: queue light-affected remeshes for capped
    /// per-frame draining instead of unbounded joined remeshes.
    fn queue_remesh_light_affected(&mut self, affected: Vec<(i32, i32)>) {
        for c in affected {
            if self.world.loaded(c.0, c.1)
                && self
                    .renderer
                    .as_ref()
                    .map(|r| r.has_mesh(c.0, c.1))
                    .unwrap_or(false)
                && !self.pending_remesh.contains(&c)
            {
                self.pending_remesh.push(c);
            }
        }
    }

    fn drain_pending_remesh(&mut self, max: usize) {
        if self.pending_remesh.is_empty() {
            return;
        }
        let n = max.min(self.pending_remesh.len());
        let batch: Vec<(i32, i32)> = self.pending_remesh.drain(..n).collect();
        for ((cx, cz), mesh) in self.mesh_chunks_parallel(&batch) {
            if let Some(renderer) = &mut self.renderer {
                renderer.set_chunk_mesh(cx, cz, &mesh);
            }
        }
    }

    fn remesh_light_affected(&mut self, affected: Vec<(i32, i32)>, skip: &[(i32, i32)]) {
        let coords: Vec<(i32, i32)> = affected
            .into_iter()
            .filter(|&(cx, cz)| {
                !skip.contains(&(cx, cz))
                    && self.world.loaded(cx, cz)
                    && self
                        .renderer
                        .as_ref()
                        .map(|r| r.has_mesh(cx, cz))
                        .unwrap_or(false)
            })
            .collect();
        for ((cx, cz), mesh) in self.mesh_chunks_parallel(&coords) {
            if let Some(renderer) = &mut self.renderer {
                renderer.set_chunk_mesh(cx, cz, &mesh);
            }
        }
    }

    fn remesh_dirty(&mut self, x: i32, z: i32) {
        // Drain only the edited chunk's light neighbourhood now
        // (v0.35.9 perf: the rest of the backlog stays for the
        // per-frame budgeted drain instead of stalling every edit).
        let affected = self.world.drain_light_around(
            x.div_euclid(voxel_skeleton::world::CHUNK_X as i32),
            z.div_euclid(voxel_skeleton::world::CHUNK_Z as i32),
        );
        let edit_chunks = dirty_chunks_for_edit(x, z);
        for &(cx, cz) in &edit_chunks {
            if self.world.loaded(cx, cz) {
                let mesh =
                    build_chunk_mesh_with_models_ao(&self.world, cx, cz, &self.block_models, self.ao_enabled());
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_chunk_mesh(cx, cz, &mesh);
                }
            }
        }
        // Neighbour chunks across the border whose light changed (but
        // whose geometry an edit-chunk remesh doesn't cover) refresh
        // their baked light too; edit chunks were just rebuilt above.
        self.remesh_light_affected(affected, &edit_chunks);
    }

    fn aim_hit(&self) -> Option<voxel_skeleton::raycast::RayHit> {
        raycast(
            &self.world,
            self.player.eye_pos(),
            self.player.look_dir(),
            REACH,
        )
    }

    /// Builds the F3 snapshot from existing state (called per frame
    /// only while the overlay is open; see the `set_debug` call site in
    /// `render_frame`). Yaw display wraps the unbounded radian yaw to
    /// 0..360 (0 = +Z = south in the player/world convention; see
    /// `menu::cardinal_label`); pitch is the raw player pitch in
    /// degrees (positive = looking up, matching `look_dir`'s
    /// `sin(pitch)` Y component). Meshed chunks = meshes currently in
    /// the renderer (`chunk_keys().len()`).
    fn build_debug_info(&self, frame_ms: f32) -> DebugInfo {
        let lang = self.options.lang;
        let pos = self.player.pos;
        let cell = [
            pos[0].floor() as i32,
            pos[1].floor() as i32,
            pos[2].floor() as i32,
        ];
        let target = self.aim_hit().map(|hit| {
            let block = self
                .world
                .get_block(hit.block[0], hit.block[1], hit.block[2]);
            block
                .canonical_name()
                .strip_prefix("minecraft:")
                .unwrap_or_else(|| block.canonical_name())
                .to_string()
        });
        let yaw_deg = self.player.yaw.to_degrees().rem_euclid(360.0);
        DebugInfo {
            fps: self.fps_rolling,
            frame_ms,
            frame_times_ms: self.frame_times_ms.iter().copied().collect(),
            pos,
            chunk: player_chunk(pos),
            yaw_deg,
            pitch_deg: self.player.pitch.to_degrees(),
            cardinal: if lang == menu::Lang::Pt {
                cardinal_from_yaw(yaw_deg)
            } else {
                cardinal_label(lang, yaw_deg)
            },
            biome_label: biome_label(lang, self.world.biome_at(cell[0], cell[2])),
            target,
            seed: self.seed,
            time_label: debug_time_label(self.time_of_day),
            mode_label: game_mode_label(
                lang,
                if self.is_creative() {
                    "creative"
                } else {
                    "survival"
                },
            ),
            difficulty_label: if self.is_creative() {
                String::new()
            } else {
                difficulty_label(lang, &self.difficulty)
            },
            light_sky: self.world.light_at(cell[0], cell[1], cell[2]),
            light_block: self.world.block_light_at(cell[0], cell[1], cell[2]),
            chunks_loaded: self.world.loaded_chunk_positions().len(),
            chunks_meshed: self
                .renderer
                .as_ref()
                .map(|r| r.chunk_keys().len())
                .unwrap_or(0),
        }
    }

    /// Hold-to-break: while LMB is held, progress on the aimed block by
    /// `dt / effective_seconds`; a new/released target zeroes progress and
    /// the crack stage shown is `min(9, floor(progress * 10))`. The target
    /// key includes the held item identity, so swapping the held stack
    /// mid-break (handâ†’tool included) also restarts progress. Survival
    /// time is tool-aware ([`effective_break_seconds`]); on completion it
    /// grants [`break_drops`] for the held item, damages the held tool
    /// once, adds 0.005 mining exhaustion, and leaves roll a 0.5% apple â€”
    /// but only if every drop (plus a rolled apple) fits in the current
    /// inventory (clone-simulated first); with a full inventory the break
    /// aborts with progress reset and the block left intact. Creative
    /// stays instant with no drops/durability/exhaustion.
    /// Unbreakable blocks (Bedrock/Air/Water) never progress â€” this keeps
    /// the v0.1 bedrock guard. Eating (held RMB + apple) suppresses
    /// breaking entirely.
    fn update_breaking(&mut self, dt: f32) {
        if !self.lmb_held || !self.captured || self.is_eating_candidate() {
            self.reset_breaking();
            return;
        }
        // A mob under the crosshair owns the click: no block breaking
        // through it (vanilla reach rule).
        if self.aim_mob().is_some() {
            self.reset_breaking();
            return;
        }
        let Some(hit) = self.aim_hit() else {
            self.reset_breaking();
            return;
        };
        let block = self.world.get_block(hit.block[0], hit.block[1], hit.block[2]);
        let held = self.inventory.selected_stack().map(|stack| stack.item);
        let seconds = if self.is_creative() {
            block.break_seconds_hand()
        } else {
            // Jar audit: eyes submerged Ã—0.2 speed, airborne Ã·5.
            let eye = self.player.eye_pos();
            let submerged = self.world.get_block(
                eye[0].floor() as i32,
                eye[1].floor() as i32,
                eye[2].floor() as i32,
            ) == Block::Water;
            effective_break_seconds_env(block, held, submerged, self.player.on_ground)
        };
        let Some(seconds) = seconds else {
            self.reset_breaking();
            return;
        };
        if self.break_target != Some((hit.block, held)) {
            self.break_target = Some((hit.block, held));
            self.break_progress = 0.0;
        }
        if self.is_creative() {
            // Instant break: progress completes on the first held frame.
            self.break_progress = 1.0;
        } else {
            self.break_progress += dt / seconds;
        }
        if self.break_progress >= 1.0 {
            let (broken_block, broken_state) = self.world.get_block_state(
                hit.block[0],
                hit.block[1],
                hit.block[2],
            );
            if self
                .world
                .set_block(hit.block[0], hit.block[1], hit.block[2], Block::Air)
            {
                self.remesh_dirty(hit.block[0], hit.block[2]);
                // v0.22: breaking one door half clears the other half
                // directly (single drop comes from the broken half).
                if let Some(pair) = block.door_pair() {
                    let py = if block.is_door_lower() {
                        hit.block[1] + 1
                    } else {
                        hit.block[1] - 1
                    };
                    if self.world.get_block(hit.block[0], py, hit.block[2]) == pair
                        && self.world.set_block(hit.block[0], py, hit.block[2], Block::Air)
                    {
                        self.net_send(net::NetMsg::Block {
                            x: hit.block[0],
                            y: py,
                            z: hit.block[2],
                            block: Block::Air.id(),
                        });
                    }
                }
                // v0.35.4: breaking one bed half clears the other
                // (the drop comes from the broken half's drop table).
                if let (Some(partner), Some(pp)) =
                    (block.bed_other_half(), block.bed_partner_pos(hit.block))
                {
                    if self.world.get_block(pp[0], pp[1], pp[2]) == partner
                        && self.world.set_block(pp[0], pp[1], pp[2], Block::Air)
                    {
                        self.net_send(net::NetMsg::Block {
                            x: pp[0],
                            y: pp[1],
                            z: pp[2],
                            block: Block::Air.id(),
                        });
                        self.remesh_dirty(pp[0], pp[2]);
                    }
                }
                if block.is_repeater() {
                    self.unregister_repeater((hit.block[0], hit.block[1], hit.block[2]));
                }
                // A broken sign takes its text with it.
                self.world.take_sign(hit.block[0], hit.block[1], hit.block[2]);
                // Generated two-cell blocks (door halves, bed halves):
                // clear the partner cell, then let neighbors reconnect.
                self.clear_generated_pair(hit.block, broken_block, broken_state);
                self.apply_neighbor_updates(hit.block[0], hit.block[1], hit.block[2]);
                // v0.25: breaking a power source closes its doors.
                self.refresh_powered_around(hit.block[0], hit.block[1], hit.block[2]);
                // v0.35: creative break removes the chest state with
                // the block (contents vanish, like vanilla creative);
                // survival spill happens below with the other drops.
                if self.is_creative() && block.is_chest_like_container() {
                    self.world
                        .take_chest(hit.block[0], hit.block[1], hit.block[2]);
                }
                if !self.is_creative() {
                    // Vanilla: the broken block's drops pop out as item
                    // entities at the block (never straight into the
                    // inventory); a full inventory simply leaves them on
                    // the ground. Pickup then goes through the item system.
                    let centre = [
                        hit.block[0] as f32 + 0.5,
                        hit.block[1] as f32 + 0.5,
                        hit.block[2] as f32 + 0.5,
                    ];
                    let mut drops = break_drops(block, held);
                    // v0.35.5: gravel drops flint ~10% of the time (vanilla).
                    if block == Block::Gravel && self.rng_state % 10 == 0 {
                        drops = vec![Item::Flint];
                    }
                    for drop in drops {
                        let vel = drop_toss(&mut self.rng_state);
                        self.spawn_dropped_item(drop, 1, centre, vel);
                    }
                    if block == Block::Leaves && roll_leaves_apple(&mut self.rng_state) {
                        let vel = drop_toss(&mut self.rng_state);
                        self.spawn_dropped_item(Item::Apple, 1, centre, vel);
                    }
                    self.inventory.damage_selected_tool();
                    self.survival.add_exhaustion(0.005);
                    self.xp = self.xp.saturating_add(ore_break_xp(block, held));
                    // Block-break debris in the block's own textures.
                    if block == Block::Furnace {
                        if let Some(state) =
                            self.world.take_furnace(hit.block[0], hit.block[1], hit.block[2])
                        {
                            for stack in [state.input, state.fuel, state.output]
                                .into_iter()
                                .flatten()
                            {
                                let vel = drop_toss(&mut self.rng_state);
                                self.spawn_dropped_item(stack.item, stack.count, centre, vel);
                            }
                        }
                    }
                    // v0.35: a broken chest spills its contents (the
                    // chest item itself already dropped via break_drops).
                    if block.is_chest_like_container() {
                        if let Some(state) =
                            self.world.take_chest(hit.block[0], hit.block[1], hit.block[2])
                        {
                            for stack in state.slots.into_iter().flatten() {
                                let vel = drop_toss(&mut self.rng_state);
                                self.spawn_dropped_item(stack.item, stack.count, centre, vel);
                            }
                        }
                    }
                    spawn_block_break_particles(
                        &mut self.particles,
                        block,
                        centre,
                        self.rng_state.wrapping_add(0xB10C),
                    );
                }
                self.net_send(net::NetMsg::Block {
                    x: hit.block[0],
                    y: hit.block[1],
                    z: hit.block[2],
                    block: Block::Air.id(),
                });
            }
            self.reset_breaking();
            return;
        }
        let stage = ((self.break_progress * 10.0).floor() as u8).min(9);
        if let Some(renderer) = &mut self.renderer {
            renderer.set_crack(Some((hit.block, stage)));
        }
        // v0.32: mirror our crack stage to the peer (once per change).
        if self.break_sent != Some((hit.block, stage)) {
            self.break_sent = Some((hit.block, stage));
            self.net_send(net::NetMsg::Breaking {
                x: hit.block[0],
                y: hit.block[1],
                z: hit.block[2],
                stage: stage as i32,
            });
        }
    }

    /// Placement variant for stairs/slabs: stairs take the player's
    /// horizontal facing; slabs become top-half on a bottom-face click.
    fn placed_block_variant(block: Block, player: &Player, normal: [i32; 3]) -> Block {
        // v0.35 chest: front (latch) faces the player â€” opposite the
        // dominant horizontal look direction (vanilla FACING rule).
        if block.is_chest() {
            let look = player.look_dir();
            let front = if look[0].abs() > look[2].abs() {
                if look[0] > 0.0 { [-1, 0, 0] } else { [1, 0, 0] }
            } else if look[2] > 0.0 {
                [0, 0, -1]
            } else {
                [0, 0, 1]
            };
            return Block::chest_variant(front);
        }
        // v0.29 repeaters output away from the player (horizontal).
        if block.is_repeater() {
            let look = player.look_dir();
            let dir = if look[0].abs() > look[2].abs() {
                if look[0] > 0.0 { [1, 0, 0] } else { [-1, 0, 0] }
            } else if look[2] > 0.0 {
                [0, 0, 1]
            } else {
                [0, 0, -1]
            };
            return Block::repeater_variant(dir, false);
        }
        // v0.35.2 comparators output away from the player (like repeaters).
        if block.is_comparator() {
            let look = player.look_dir();
            let dir = if look[0].abs() > look[2].abs() {
                if look[0] > 0.0 {
                    [1, 0, 0]
                } else {
                    [-1, 0, 0]
                }
            } else if look[2] > 0.0 {
                [0, 0, 1]
            } else {
                [0, 0, -1]
            };
            return Block::comparator_variant(dir, false, false);
        }
        // v0.35.4 beds: foot variant facing the player's look
        // direction (the head extends that way, like vanilla).
        if block.is_bed_foot() {
            let look = player.look_dir();
            let dir = if look[0].abs() > look[2].abs() {
                if look[0] > 0.0 {
                    [1, 0, 0]
                } else {
                    [-1, 0, 0]
                }
            } else if look[2] > 0.0 {
                [0, 0, 1]
            } else {
                [0, 0, -1]
            };
            return Block::bed_foot_variant(block, dir);
        }
        // v0.28 pistons face the way the player looks (dominant axis,
        // including up/down when aiming steeply).
        if block.is_piston_base() {
            let look = player.look_dir();
            let dir = if look[1].abs() >= look[0].abs() && look[1].abs() >= look[2].abs() {
                if look[1] > 0.0 { [0, 1, 0] } else { [0, -1, 0] }
            } else if look[0].abs() > look[2].abs() {
                if look[0] > 0.0 { [1, 0, 0] } else { [-1, 0, 0] }
            } else if look[2] > 0.0 {
                [0, 0, 1]
            } else {
                [0, 0, -1]
            };
            return Block::piston_variant(block.is_sticky_piston(), dir);
        }
        let cobble_stair = matches!(
            block,
            Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
        );
        let oak_stair = matches!(
            block,
            Block::OakStairsNorth
                | Block::OakStairsSouth
                | Block::OakStairsWest
                | Block::OakStairsEast
        );
        if cobble_stair || oak_stair {
            let (north, south, west, east) = if cobble_stair {
                (
                    Block::CobbleStairsNorth,
                    Block::CobbleStairsSouth,
                    Block::CobbleStairsWest,
                    Block::CobbleStairsEast,
                )
            } else {
                (
                    Block::OakStairsNorth,
                    Block::OakStairsSouth,
                    Block::OakStairsWest,
                    Block::OakStairsEast,
                )
            };
            let look = player.look_dir();
            return if look[0].abs() > look[2].abs() {
                if look[0] > 0.0 {
                    east
                } else {
                    west
                }
            } else if look[2] > 0.0 {
                south
            } else {
                north
            };
        }
        match block {
            Block::OakSlab if normal == [0, -1, 0] => Block::OakSlabTop,
            Block::CobbleSlab if normal == [0, -1, 0] => Block::CobbleSlabTop,
            // v0.22 trapdoors: bottom-face click mounts the top half.
            Block::OakTrapdoor if normal == [0, -1, 0] => Block::OakTrapdoorTop,
            Block::SpruceTrapdoor if normal == [0, -1, 0] => Block::SpruceTrapdoorTop,
            Block::BirchTrapdoor if normal == [0, -1, 0] => Block::BirchTrapdoorTop,
            _ => block,
        }
    }

    /// One staged-boot step (v0.31). Stage 0: world load/assign.
    /// Stage 1: startup atlas compose. Stage 2: renderer + menu.
    /// Stage 3: repeater scan + first mesh batch. Then boot_stage = 4.
    fn boot_step(&mut self) {
        // Minimum dwell per stage so the splash reads as a real
        // loading screen (the stages themselves can finish in
        // milliseconds on a warm machine, which reads as a flash).
        let min_ms = u128::from(self.boot_stage) * 500;
        if self.boot_started.elapsed().as_millis() < min_ms {
            return;
        }
        match self.boot_stage {
            0 => {
                let load_radius = self.options.render_distance + 1;
                let loaded = if self.boot_env_present {
                    let dir = self.boot_dir.clone().expect("env boot has a dir");
                    let dir_existed = dir.is_dir();
                    let loaded = load_world_from(&dir, None, load_radius);
                    if loaded.is_new_world && dir_existed {
                        eprintln!(
                            "world '{}' meta missing/invalid in {}; starting a new world in the same folder",
                            loaded.name,
                            dir.display()
                        );
                    }
                    self.current_world_dir = Some(dir);
                    loaded
                } else {
                    // No VOXEL_WORLD: ephemeral title backdrop (the
                    // fixed-seed panorama world), never persisted.
                    ephemeral_loaded(load_radius)
                };
                let save_new = loaded.is_new_world && self.boot_env_present;
                self.world = loaded.world;
                self.player = loaded.player;
                self.inventory = loaded.inventory;
        self.offhand_stack = loaded.offhand;
                self.survival = loaded.survival;
                self.xp = loaded.xp;
                self.world_name = loaded.name;
                self.game_mode = loaded.game_mode;
                self.difficulty = loaded.difficulty;
                self.allow_cheats = loaded.allow_cheats;
                self.seed = loaded.seed;
                self.spawn_pos = loaded.spawn_pos;
                self.time_of_day = loaded.time_of_day;
                self.loading_center = if self.boot_env_present {
                    Some(player_chunk(self.spawn_pos))
                } else {
                    None
                };
                if save_new {
                    self.save_all();
                    self.last_successful_save = None;
                }
                self.boot_stage = 1;
            }
            1 => {
                // Options were loaded in `App::new`, before the atlas:
                // the initial atlas is born filtered/ordered by the
                // persisted pack options.
                self.boot_atlas = Some(load_startup_atlas_and_packs_filtered(
                    &self.options.disabled_packs,
                    &self.options.pack_order,
                ));
                self.boot_stage = 2;
            }
            2 => {
                let (atlas, pack_textures) = self.boot_atlas.take().expect("stage 1 atlas");
                self.atlas_image = Some(clone_atlas(&atlas));
                let surface = self.surface.as_ref().expect("surface present");
                let device = self.device.clone().expect("device present");
                let queue = self.queue.clone().expect("queue present");
                let config = self.config.as_ref().expect("config present");
                let mut renderer =
                    Renderer::new(surface, &device, &queue, config.format, &atlas);
                renderer.set_render_scale(if software_adapter() {
                    SOFTWARE_RENDER_SCALE
                } else {
                    1.0
                });
                renderer.resize(config.width, config.height);
                renderer.set_draw_radius(effective_render_distance(
                    self.options.render_distance,
                ));
                let (fabulous, clouds) = effective_graphics(
                    self.options.graphics_fabulous(),
                    self.options.graphics_clouds(),
                );
                renderer.set_graphics_profile(fabulous, clouds);
                // Entity textures: pack images when present, procedural
                // solid tints per species otherwise (sizes kept for UV
                // scaling). The slim flag comes from the same
                // resolution the doll reads.
                let (entity_sizes, player_slim) =
                    upload_entity_textures(&mut renderer, &pack_textures);
                self.entity_texture_sizes = entity_sizes;
                self.player_skin_slim = player_slim;
                // egui menu over the same device/format; the atlas
                // pixels are copied into an egui texture inside
                // GameMenu::new (nearest), so `atlas` can drop after.
                let gui_buttons = gui_buttons_from_pack(&self.egui_ctx, &pack_textures);
                let hud_sprites = hud_sprites_from_pack(&self.egui_ctx, &pack_textures);
                let container_sprites =
                    container_sprites_from_pack(&self.egui_ctx, &pack_textures);
                let skin = skin_from_pack(&self.egui_ctx, &pack_textures).or_else(|| {
                    find_skin_file()
                        .and_then(|p| load_skin_file(&p))
                        .and_then(|img| skin_texture_from_image(&self.egui_ctx, &img))
                });
                let packs = filtered_resource_packs(
                    &self.options.disabled_packs,
                    &self.options.pack_order,
                );
                self.block_models = build_block_models(&packs);
                self.item_quads = build_item_quads(&self.block_models.base);
                // Swap assets into the EXISTING menu (created at
                // resumed for the splash): recreating GameMenu here
                // would strand its egui font/atlas textures in the old
                // renderer (egui-wgpu panics on unallocated updates).
                if let Some(menu) = &mut self.menu {
                    menu.set_boot_assets(
                        &self.egui_ctx,
                        &atlas,
                        gui_buttons,
                        hud_sprites,
                        container_sprites,
                    );
                    menu.set_title_strings(load_pack_lang(&packs));
                    menu.set_block_models(self.block_models.base.clone());
                    menu.set_skin(skin);
                    menu.set_skin_slim(self.player_skin_slim);
                    if self.start_at_title {
                        // Keep the Boot splash ON TOP through stages
                        // 3-4: the panorama renders behind it and the
                        // Title screen only swaps in when the fade-out
                        // starts (stage 5). Switching here (the old
                        // behaviour) dismissed the splash ~1 s in,
                        // before a single panorama chunk was meshed.
                        menu.set_screen(Some(Screen::Boot));
                    } else {
                        // VOXEL_WORLD boot: enter through the progressive
                        // loading screen (meshing continues there).
                        menu.set_screen(Some(Screen::Loading));
                    }
                }
                self.renderer = Some(renderer);
                self.boot_stage = 3;
            }
            3 => {
                self.scan_repeaters();
                self.boot_stage = 4;
            }
            4 => {
                // Panorama stage (title boot): mesh the fixed-seed
                // backdrop world fully BEHIND the splash before showing
                // it, so the title never opens on an unrendered panorama.
                // Env boot goes through the progressive Loading screen.
                if self.start_at_title {
                    let center = player_chunk(self.spawn_pos);
                    let radius = self.load_radius();
                    let (meshed, required) = self.mesh_batch(center, radius, 24);
                    self.boot_pano_frac = if required > 0 {
                        meshed as f32 / required as f32
                    } else {
                        0.0
                    };
                    if panorama_meshing_complete(required, meshed, self.boot_pano_presented) {
                        eprintln!(
                            "boot: panorama meshed {meshed}/{required} chunks, presented behind splash; fading out"
                        );
                        self.boot_stage = 5;
                        self.boot_fade_started = Some(Instant::now());
                        if let Some(menu) = &mut self.menu {
                            menu.set_screen(Some(Screen::Title));
                        }
                    }
                } else {
                    self.boot_stage = 5;
                }
            }
            5 => {
                // Fade-out (title boot): the menu paints the splash as
                // a translucent overlay whose alpha comes from
                // `boot_fade_started`; when it reaches 0 the boot is
                // done. Env boot has no fade and finishes at once.
                let done = match self.boot_fade_started {
                    None => true,
                    Some(started) => started.elapsed().as_millis() as u64 >= BOOT_FADE_OUT_MS,
                };
                if done {
                    self.boot_stage = 6;
                    self.boot_fade_started = None;
                }
            }
            _ => {}
        }
    }

    /// Rebuilds the repeater registry from loaded chunk data (world
    /// entry): clears pending switches, registers every repeater.
    fn scan_repeaters(&mut self) {
        self.repeater_cells.clear();
        self.repeater_pending.clear();
        for (cx, cz) in self.world.loaded_chunk_positions() {
            let Some(bytes) = self.world.chunk_data(cx, cz) else {
                continue;
            };
            for (i, &id) in bytes.iter().enumerate() {
                let b = Block::from_id(id);
                if b.is_repeater() {
                    let lx = (i % 16) as i32;
                    let lz = ((i / 16) % 16) as i32;
                    let y = (i / 256) as i32;
                    self.repeater_cells
                        .insert((cx * 16 + lx, y, cz * 16 + lz));
                }
            }
        }
    }

    fn register_repeater(&mut self, pos: (i32, i32, i32)) {
        self.repeater_cells.insert(pos);
    }

    fn unregister_repeater(&mut self, pos: (i32, i32, i32)) {
        self.repeater_cells.remove(&pos);
        self.repeater_pending.remove(&pos);
    }

    /// Repeater input (v0.29): the cell BEHIND the repeater â€” active
    /// source, powered dust on it, or a chained repeater feeding it.
    fn repeater_input_on(&self, pos: (i32, i32, i32), facing: [i32; 3]) -> bool {
        let behind = (pos.0 - facing[0], pos.1 - facing[1], pos.2 - facing[2]);
        let b = self.world.get_block(behind.0, behind.1, behind.2);
        b.is_power_source_on()
            || (b == Block::RedstoneDust && self.world.dust_level(behind.0, behind.1, behind.2) > 0)
            || (b.is_repeater_on() && b.repeater_facing() == Some(facing))
            || (b.is_comparator_on() && b.comparator_facing() == Some(facing))
    }

    /// Per-frame repeater evaluation: schedule output flips after the
    /// configured delay (1 tick = 0.1s per step, vanilla), apply when
    /// due if the input still wants them, then refresh power around.
    /// v0.35.2: comparator variant refresh in a Â±2 box around a
    /// change (input cone: back cell, through-block cell, sides).
    /// Returns true when any comparator flipped on/off.
    fn evaluate_comparators_around(&mut self, x: i32, y: i32, z: i32) -> bool {
        let mut changed = false;
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let (px, py, pz) = (x + dx, y + dy, z + dz);
                    let cur = self.world.get_block(px, py, pz);
                    if !cur.is_comparator() {
                        continue;
                    }
                    let out = self.world.comparator_output(px, py, pz);
                    let Some(want) = cur.comparator_with_on(out > 0) else {
                        continue;
                    };
                    if want != cur && self.set_block_synced(px, py, pz, want) {
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    fn tick_repeaters(&mut self) {
        if self.repeater_cells.is_empty() {
            return;
        }
        let now = Instant::now();
        let cells: Vec<(i32, i32, i32)> = self.repeater_cells.iter().copied().collect();
        for pos in cells {
            let cur = self.world.get_block(pos.0, pos.1, pos.2);
            let Some(facing) = cur.repeater_facing() else {
                self.unregister_repeater(pos);
                continue;
            };
            let cur_on = cur.is_repeater_on();
            let want = self.repeater_input_on(pos, facing);
            if want == cur_on {
                self.repeater_pending.remove(&pos);
                continue;
            }
            let due = match self.repeater_pending.get(&pos) {
                Some(&(target, at)) if target == want => at,
                _ => {
                    let delay = self.world.repeater_delay_at(pos.0, pos.1, pos.2);
                    let at = now + Duration::from_millis(u64::from(delay) * 100);
                    self.repeater_pending.insert(pos, (want, at));
                    continue;
                }
            };
            if now >= due {
                self.repeater_pending.remove(&pos);
                let variant = Block::repeater_variant(facing, want);
                if self.set_block_synced(pos.0, pos.1, pos.2, variant) {
                    self.refresh_powered_around(pos.0, pos.1, pos.2);
                }
            }
        }
    }

    /// Applies `powered_updates` around a changed cell (v0.25): doors
    /// and trapdoors next to a power source open, and close again when
    /// the source goes away. Manual toggles persist until the next
    /// power change nearby (documented simplification).
    fn refresh_powered_around(&mut self, x: i32, y: i32, z: i32) {
        self.refresh_powered_inner(x, y, z, true);
    }

    fn refresh_powered_inner(&mut self, x: i32, y: i32, z: i32, allow_pistons: bool) {
        // v0.35.2: comparators evaluate around the change, dust
        // re-derives (seeding from comparator outputs), then
        // comparators re-evaluate once with the fresh dust and dust
        // re-derives again if any output flipped; doors/lamps read
        // the settled dust (v0.26 order otherwise preserved).
        self.evaluate_comparators_around(x, y, z);
        self.world.recompute_dust_around(x, y, z);
        if self.evaluate_comparators_around(x, y, z) {
            self.world.recompute_dust_around(x, y, z);
        }
        let updates = powered_updates(&self.world, x, y, z);
        let mut dirty_xz: Vec<(i32, i32)> = Vec::new();
        for ((ux, uy, uz), block) in updates {
            if self.world.set_block(ux, uy, uz, block) {
                self.net_send(net::NetMsg::Block {
                    x: ux,
                    y: uy,
                    z: uz,
                    block: block.id(),
                });
                if !dirty_xz.contains(&(ux, uz)) {
                    dirty_xz.push((ux, uz));
                }
            }
        }
        for (dx, dz) in dirty_xz {
            self.remesh_dirty(dx, dz);
        }
        // v0.28: pistons in the neighbourhood follow their own power.
        // A move re-runs dust+doors once (no piston re-entry: no loops).
        if allow_pistons && self.evaluate_pistons_around(x, y, z) {
            self.refresh_powered_inner(x, y, z, false);
        }
    }

    /// Scans the 3Ã—3Ã—3 neighbourhood for piston bases and extends or
    /// retracts them to match `cell_powered` at their cell. Returns
    /// true when any piston actually moved.
    fn evaluate_pistons_around(&mut self, x: i32, y: i32, z: i32) -> bool {
        let mut moved = false;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let p = [x + dx, y + dy, z + dz];
                    let base = self.world.get_block(p[0], p[1], p[2]);
                    if !base.is_piston_base() {
                        continue;
                    }
                    let dir = base.piston_facing().expect("piston base has facing");
                    let front = [p[0] + dir[0], p[1] + dir[1], p[2] + dir[2]];
                    let extended =
                        self.world.get_block(front[0], front[1], front[2]) == Block::piston_head_variant(dir);
                    let powered = cell_powered(&self.world, p[0], p[1], p[2]);
                    if powered && !extended {
                        moved |= self.piston_extend(p, base, dir, front);
                    } else if !powered && extended {
                        moved |= self.piston_retract(p, base, dir, front);
                    }
                }
            }
        }
        moved
    }

    /// Writes a block with LAN sync + remesh bookkeeping.
    fn set_block_synced(&mut self, x: i32, y: i32, z: i32, block: Block) -> bool {
        if self.world.set_block(x, y, z, block) {
            self.net_send(net::NetMsg::Block {
                x,
                y,
                z,
                block: block.id(),
            });
            self.remesh_dirty(x, z);
            true
        } else {
            false
        }
    }

    /// Migrates a container block's stored state with the block when a
    /// piston moves it (v0.35 chest; furnace gets the same treatment).
    fn migrate_container_state(&mut self, from: [i32; 3], to: [i32; 3], block: Block) {
        if block.is_chest_like_container() {
            if let Some(state) = self.world.take_chest(from[0], from[1], from[2]) {
                self.world.set_chest(to[0], to[1], to[2], state);
            }
            if self.chest_open_pos == Some((from[0], from[1], from[2])) {
                self.chest_open_pos = Some((to[0], to[1], to[2]));
            }
        }
        if block == Block::Furnace {
            if let Some(state) = self.world.take_furnace(from[0], from[1], from[2]) {
                self.world.set_furnace(to[0], to[1], to[2], state);
            }
            if self.furnace_open_pos == Some((from[0], from[1], from[2])) {
                self.furnace_open_pos = Some((to[0], to[1], to[2]));
            }
        }
    }

    /// Piston extension: pushes the contiguous pushable run (â‰¤12) in
    /// front of the base one step, head into the vacated front cell.
    /// Aborts cleanly (no changes) on an unpushable/endless/out-of-
    /// player chain. Air/water cells terminate the run.
    fn piston_extend(&mut self, p: [i32; 3], _base: Block, dir: [i32; 3], front: [i32; 3]) -> bool {
        let mut chain: Vec<([i32; 3], Block)> = Vec::new();
        let mut cell = front;
        loop {
            let b = self.world.get_block(cell[0], cell[1], cell[2]);
            if b == Block::Air || b == Block::Water {
                break;
            }
            if !b.is_pushable() || chain.len() >= 12 {
                return false;
            }
            chain.push((cell, b));
            cell = [cell[0] + dir[0], cell[1] + dir[1], cell[2] + dir[2]];
        }
        // Player standing in any destination cell cancels the move.
        for &(c, _) in &chain {
            let dest = [c[0] + dir[0], c[1] + dir[1], c[2] + dir[2]];
            if block_cell_intersects_player(&self.player, dest) {
                return false;
            }
        }
        if block_cell_intersects_player(&self.player, front) && !chain.is_empty() {
            return false;
        }
        let _ = p;
        for (c, b) in chain.iter().rev() {
            let dest = [c[0] + dir[0], c[1] + dir[1], c[2] + dir[2]];
            self.migrate_container_state(*c, dest, *b);
            self.set_block_synced(dest[0], dest[1], dest[2], *b);
        }
        self.set_block_synced(front[0], front[1], front[2], Block::piston_head_variant(dir))
    }

    /// Piston retraction: head removed; sticky also pulls the block
    /// beyond the head back into the front cell.
    fn piston_retract(&mut self, _p: [i32; 3], base: Block, dir: [i32; 3], front: [i32; 3]) -> bool {
        if base.is_sticky_piston() {
            let beyond = [front[0] + dir[0], front[1] + dir[1], front[2] + dir[2]];
            let b = self.world.get_block(beyond[0], beyond[1], beyond[2]);
            if b.is_pushable() && !block_cell_intersects_player(&self.player, front) {
                self.migrate_container_state(beyond, front, b);
                if self.set_block_synced(front[0], front[1], front[2], b) {
                    self.set_block_synced(beyond[0], beyond[1], beyond[2], Block::Air);
                    return true;
                }
                return false;
            }
        }
        self.set_block_synced(front[0], front[1], front[2], Block::Air)
    }

    /// v0.22: placing a door lower half also places its upper half in the
    /// cell above (air/water only, never into the player).
    /// Bed head-cell clearance for placement (v0.35.4): the head
    /// cell must be air/water and free of the player, else the
    /// whole placement is refused (vanilla bed rules).
    fn bed_head_cell_ok(&self, foot: [i32; 3], block: Block) -> bool {
        let Some(dir) = block.bed_facing() else {
            return true;
        };
        let head = [foot[0] + dir[0], foot[1] + dir[1], foot[2] + dir[2]];
        let existing = self.world.get_block(head[0], head[1], head[2]);
        (existing == Block::Air || existing == Block::Water)
            && !block_cell_intersects_player(&self.player, head)
    }

    fn place_bed_head(&mut self, target: [i32; 3], block: Block) {
        let Some(head_block) = block.bed_head_variant() else {
            return;
        };
        let Some(dir) = block.bed_facing() else {
            return;
        };
        let head = [target[0] + dir[0], target[1] + dir[1], target[2] + dir[2]];
        if self.world.set_block(head[0], head[1], head[2], head_block) {
            self.net_send(net::NetMsg::Block {
                x: head[0],
                y: head[1],
                z: head[2],
                block: head_block.id(),
            });
            self.remesh_dirty(head[0], head[2]);
        }
    }

    /// Opens the sign editor for the sign at `pos` (creates its text entry
    /// on first open). Releases the cursor like every container screen.
    fn open_sign_editor(&mut self, pos: [i32; 3]) {
        self.reset_input();
        self.release_cursor();
        let lines = self
            .world
            .sign_at(pos[0], pos[1], pos[2])
            .map(|s| s.lines.clone())
            .unwrap_or_default();
        if let Some(menu) = &mut self.menu {
            menu.open_sign_editor((pos[0], pos[1], pos[2]), lines);
        }
        self.set_screen(Some(Screen::SignEditor));
    }

    /// Places one generated block with its vanilla state, the paired cell
    /// (door upper half, bed head) and refreshes the neighbors. Returns
    /// false when the placement is refused (nothing written).
    fn place_generated(
        &mut self,
        block: Block,
        hit: &voxel_skeleton::raycast::RayHit,
        click: [f32; 3],
    ) -> bool {
        use voxel_skeleton::placement;
        let mut target = [
            hit.block[0] + hit.normal[0],
            hit.block[1] + hit.normal[1],
            hit.block[2] + hit.normal[2],
        ];
        let mut replacing = false;
        if let Some(merged) =
            placement::slab_merge_target(&self.world, hit.block, block, hit.normal, click)
        {
            target = merged;
            replacing = true;
        } else if placement::family_of(block) == voxel_skeleton::blockstate::Family::Candle {
            let hit_block = self.world.get_block(hit.block[0], hit.block[1], hit.block[2]);
            if hit_block == block {
                target = hit.block;
                replacing = true;
            }
        }
        let (existing, existing_state) =
            self.world.get_block_state(target[0], target[1], target[2]);
        if !replacing && existing != Block::Air && existing != Block::Water {
            return false;
        }
        let ctx = placement::PlaceCtx {
            target,
            normal: hit.normal,
            click,
            look: self.player.look_dir(),
            existing,
            existing_state,
            replacing,
        };
        let Some(placed) = placement::placement(block, &ctx, &self.world) else {
            return false;
        };
        if block_cell_intersects_player(&self.player, target) {
            return false;
        }
        if let Some((epos, _, _)) = placed.extra {
            if block_cell_intersects_player(&self.player, epos) {
                return false;
            }
        }
        if !self.set_generated_synced(target[0], target[1], target[2], placed.block, placed.state) {
            return false;
        }
        // Signs keep their rotation (and later text) in the sign map: the
        // jar blockstate carries no properties for them.
        if matches!(
            voxel_skeleton::blockstate::family(placed.block),
            voxel_skeleton::blockstate::Family::Sign
                | voxel_skeleton::blockstate::Family::WallSign
        ) {
            let rotation = if hit.normal[1] != 0 {
                voxel_skeleton::placement::sign_rotation(self.player.look_dir())
            } else {
                match voxel_skeleton::placement::dir_name(hit.normal) {
                    "south" => 0,
                    "west" => 4,
                    "north" => 8,
                    _ => 12,
                }
            };
            self.world.set_sign(
                target[0],
                target[1],
                target[2],
                SignState {
                    rotation,
                    ..Default::default()
                },
            );
        }
        self.swing_timer = HAND_SWING_TIME;
        if let Some((epos, eblock, estate)) = placed.extra {
            self.set_generated_synced(epos[0], epos[1], epos[2], eblock, estate);
        }
        self.apply_neighbor_updates(target[0], target[1], target[2]);
        if let Some((epos, _, _)) = placed.extra {
            self.apply_neighbor_updates(epos[0], epos[1], epos[2]);
        }
        true
    }

    /// Writes a generated block state: LAN sync sends the block id (the
    /// packet has no state byte yet), then the chunk remeshes.
    fn set_generated_synced(&mut self, x: i32, y: i32, z: i32, block: Block, state: u8) -> bool {
        if self.world.set_block_state(x, y, z, block, state) {
            self.net_send(net::NetMsg::Block {
                x,
                y,
                z,
                block: block.id(),
            });
            self.remesh_dirty(x, z);
            true
        } else {
            false
        }
    }

    /// Clears the partner cell of a generated two-cell block (door halves
    /// share one block id; bed head/foot differ by state).
    fn clear_generated_pair(&mut self, pos: [i32; 3], block: Block, state: u8) {
        use voxel_skeleton::blockstate::{family, state_prop, Family};
        let fam = family(block);
        if fam != Family::Door && fam != Family::Bed {
            return;
        }
        let partner = if fam == Family::Door {
            let half = state_prop(block, state, "half").unwrap_or("lower");
            [pos[0], pos[1] + if half == "lower" { 1 } else { -1 }, pos[2]]
        } else {
            let part = state_prop(block, state, "part").unwrap_or("foot");
            let facing = state_prop(block, state, "facing").unwrap_or("north");
            let d = voxel_skeleton::placement::dir_vec(facing);
            let sign = if part == "foot" { 1 } else { -1 };
            [
                pos[0] + d[0] * sign,
                pos[1] + d[1] * sign,
                pos[2] + d[2] * sign,
            ]
        };
        if self.world.get_block(partner[0], partner[1], partner[2]) == block {
            self.world
                .set_block(partner[0], partner[1], partner[2], Block::Air);
            self.net_send(net::NetMsg::Block {
                x: partner[0],
                y: partner[1],
                z: partner[2],
                block: Block::Air.id(),
            });
            self.remesh_dirty(partner[0], partner[2]);
        }
    }

    /// Applies the neighbor state recomputes around a changed cell
    /// (fence/wall/pane connections, stair shapes, gate in_wall, popped
    /// attachments) with LAN sync and remesh per changed cell.
    fn apply_neighbor_updates(&mut self, x: i32, y: i32, z: i32) {
        let updates = voxel_skeleton::placement::neighbor_updates(&self.world, x, y, z);
        for (pos, block, state) in updates {
            if block == Block::Air {
                if self.world.set_block(pos[0], pos[1], pos[2], Block::Air) {
                    self.world.take_sign(pos[0], pos[1], pos[2]);
                    self.net_send(net::NetMsg::Block {
                        x: pos[0],
                        y: pos[1],
                        z: pos[2],
                        block: Block::Air.id(),
                    });
                    self.remesh_dirty(pos[0], pos[2]);
                }
            } else if self.world.set_block_state(pos[0], pos[1], pos[2], block, state) {
                self.net_send(net::NetMsg::Block {
                    x: pos[0],
                    y: pos[1],
                    z: pos[2],
                    block: block.id(),
                });
                self.remesh_dirty(pos[0], pos[2]);
            }
        }
    }

    /// Vanilla bed use (v0.35.4): at night, sleep until morning and
    /// set the respawn point at the bed. Daytime refuses with a
    /// chat line. Monsters/other players do not block sleep here.
    fn try_sleep(&mut self, pos: [i32; 3]) {
        let t = self.time_of_day;
        if !(13000..=23459).contains(&t) {
            if let Some(menu) = &mut self.menu {
                let pt = self.options.lang == menu::Lang::Pt;
                menu.push_chat(
                    if pt {
                        "VocÃª sÃ³ pode dormir Ã  noite.".to_string()
                    } else {
                        "You can only sleep at night.".to_string()
                    },
                    ChatKind::System,
                );
            }
            return;
        }
        self.spawn_pos = [pos[0] as f32 + 0.5, pos[1] as f32 + 1.0, pos[2] as f32 + 0.5];
        self.time_of_day = 0;
        self.swing_timer = HAND_SWING_TIME;
    }

    fn place_door_upper(&mut self, target: [i32; 3], block: Block) {
        if !block.is_door_lower() {
            return;
        }
        let Some(upper) = block.door_pair() else {
            return;
        };
        let above = [target[0], target[1] + 1, target[2]];
        let existing = self.world.get_block(above[0], above[1], above[2]);
        if existing != Block::Air && existing != Block::Water {
            return;
        }
        if block_cell_intersects_player(&self.player, above) {
            return;
        }
        if self.world.set_block(above[0], above[1], above[2], upper) {
            self.net_send(net::NetMsg::Block {
                x: above[0],
                y: above[1],
                z: above[2],
                block: upper.id(),
            });
        }
    }

    fn place_block(&mut self) {
        let Some(hit) = self.aim_hit() else {
            return;
        };
        // Eye inside the hit block: breaking is allowed, placing is not.
        if hit.normal == [0, 0, 0] {
            return;
        }
        // v0.23 use-toggle (vanilla right-click): doors/trapdoors flip
        // open<->closed (both door halves together), candles flip
        // lit<->unlit â€” unless sneaking, which places a block instead.
        if !self.input.sneak {
            let aimed = self.world.get_block(hit.block[0], hit.block[1], hit.block[2]);
            // Signs open their editor on right-click (vanilla), before any
            // open/close toggle.
            if matches!(
                voxel_skeleton::blockstate::family(aimed),
                voxel_skeleton::blockstate::Family::Sign
                    | voxel_skeleton::blockstate::Family::WallSign
            ) {
                self.open_sign_editor(hit.block);
                return;
            }
            // v0.29: right-clicking a repeater cycles its delay 1â†’4.
            if aimed.is_repeater() {
                let cur = self.world.repeater_delay_at(hit.block[0], hit.block[1], hit.block[2]);
                let next = cur % 4 + 1;
                self.world
                    .set_repeater_delay(hit.block[0], hit.block[1], hit.block[2], next);
                return;
            }
            // v0.35.4: right-clicking a bed sleeps (night only).
            if aimed.is_bed() {
                self.try_sleep(hit.block);
                return;
            }
            // v0.35.2: right-clicking a comparator toggles compare/subtract.
            if aimed.is_comparator() {
                if let Some(toggled) = aimed.comparator_toggled_mode() {
                    if self.set_block_synced(hit.block[0], hit.block[1], hit.block[2], toggled) {
                        self.refresh_powered_around(hit.block[0], hit.block[1], hit.block[2]);
                    }
                }
                return;
            }
            if let Some(toggled) = aimed
                .toggled_open()
                .or_else(|| aimed.candle_toggled())
                .or_else(|| aimed.power_toggled())
            {
                if self.world.set_block(hit.block[0], hit.block[1], hit.block[2], toggled) {
                    self.net_send(net::NetMsg::Block {
                        x: hit.block[0],
                        y: hit.block[1],
                        z: hit.block[2],
                        block: toggled.id(),
                    });
                    if let Some(pair) = aimed.door_pair() {
                        let py = if aimed.is_door_lower() {
                            hit.block[1] + 1
                        } else {
                            hit.block[1] - 1
                        };
                        if self.world.get_block(hit.block[0], py, hit.block[2]) == pair {
                            if let Some(pair_toggled) = pair.toggled_open() {
                                if self.world.set_block(hit.block[0], py, hit.block[2], pair_toggled) {
                                    self.net_send(net::NetMsg::Block {
                                        x: hit.block[0],
                                        y: py,
                                        z: hit.block[2],
                                        block: pair_toggled.id(),
                                    });
                                }
                            }
                        }
                    }
                    self.remesh_dirty(hit.block[0], hit.block[2]);
                    // v0.25: power sources re-evaluate neighbouring
                    // doors/trapdoors; pressed buttons schedule release.
                    if aimed.power_toggled().is_some() {
                        let release = match toggled {
                            Block::StoneButtonPressed => {
                                Some((Instant::now() + Duration::from_millis(1000), Block::StoneButton))
                            }
                            Block::WoodenButtonPressed => {
                                Some((Instant::now() + Duration::from_millis(1500), Block::WoodenButton))
                            }
                            _ => None,
                        };
                        if let Some((at, base)) = release {
                            self.button_expiries.push((
                                (hit.block[0], hit.block[1], hit.block[2]),
                                at,
                                base,
                            ));
                        }
                        self.refresh_powered_around(hit.block[0], hit.block[1], hit.block[2]);
                    }
                }
                return;
            }
        }
        let target = [
            hit.block[0] + hit.normal[0],
            hit.block[1] + hit.normal[1],
            hit.block[2] + hit.normal[2],
        ];
        // Generated blocks (Block::Other with a state table) get their
        // vanilla state from `placement`, which also owns the two-cell
        // door/bed writes and the slab/candle merge.
        let held_block: Option<Block> = match self.inventory.selected_stack() {
            Some(stack) => match stack.item {
                Item::Block(b) if b != Block::Air && b != Block::Water => Some(b),
                _ => None,
            },
            None if self.is_creative() => Some(HOTBAR[self.inventory.selected]),
            None => None,
        };
        let eye = self.player.eye_pos();
        let look = self.player.look_dir();
        let click = [
            eye[0] + look[0] * hit.dist,
            eye[1] + look[1] * hit.dist,
            eye[2] + look[2] * hit.dist,
        ];
        if let Some(held) = held_block {
            if voxel_skeleton::blockstate::gen_table(held).is_some() {
                if self.is_creative() {
                    self.place_generated(held, &hit, click);
                    return;
                }
                match self.inventory.decrement_selected() {
                    Some(Item::Block(placed)) if placed == held => {}
                    _ => return,
                }
                if !self.place_generated(held, &hit, click) {
                    let leftover = self.inventory.add_item(Item::Block(held), 1);
                    if leftover > 0 {
                        eprintln!("could not refund {held:?} after refused generated placement");
                    }
                }
                return;
            }
        }
        let existing = self.world.get_block(target[0], target[1], target[2]);
        if existing != Block::Air && existing != Block::Water {
            return;
        }
        if block_cell_intersects_player(&self.player, target) {
            return;
        }
        // Redstone dust is placed by the redstone ITEM (vanilla): the
        // item is the single redstone entry in the menus.
        if self.inventory.selected_stack().map(|s| s.item) == Some(Item::Redstone) {
            let supported = self
                .world
                .get_block(target[0], target[1] - 1, target[2])
                .is_solid();
            if supported && self.world.set_block(target[0], target[1], target[2], Block::RedstoneDust)
            {
                self.swing_timer = HAND_SWING_TIME;
                if !self.is_creative() {
                    self.inventory.decrement_selected();
                }
                self.refresh_powered_around(target[0], target[1], target[2]);
                self.remesh_dirty(target[0], target[2]);
                self.net_send(net::NetMsg::Block {
                    x: target[0],
                    y: target[1],
                    z: target[2],
                    block: Block::RedstoneDust.id(),
                });
            }
            return;
        }
        if self.is_creative() {
            // Place without consuming: the selected block stack when it
            // holds a placeable block; the HOTBAR palette block for the
            // selected slot only when the slot is empty. A selected tool
            // or food item places nothing.
            let block = match self.inventory.selected_stack() {
                Some(stack) => match stack.item {
                    Item::Block(b) if b != Block::Air && b != Block::Water => Some(b),
                    _ => None,
                },
                None => Some(HOTBAR[self.inventory.selected]),
            };
            let Some(block) = block else {
                return;
            };
            let block = Self::placed_block_variant(block, &self.player, hit.normal);
            if block.is_bed() && !self.bed_head_cell_ok(target, block) {
                return;
            }
            if self.world.set_block(target[0], target[1], target[2], block) {
                self.swing_timer = HAND_SWING_TIME;
                self.place_door_upper(target, block);
                self.place_bed_head(target, block);
                if block.is_repeater() {
                    self.register_repeater((target[0], target[1], target[2]));
                }
                self.refresh_powered_around(target[0], target[1], target[2]);
                self.remesh_dirty(target[0], target[2]);
                self.net_send(net::NetMsg::Block {
                    x: target[0],
                    y: target[1],
                    z: target[2],
                    block: block.id(),
                });
            }
            return;
        }
        // Survival: peek first â€” only a selected placeable block stack
        // places, and only once every guard above has passed. A selected
        // tool/food item places nothing and is never consumed.
        let Some(block) = self
            .inventory
            .selected_stack()
            .and_then(|stack| match stack.item {
                Item::Block(b) if b != Block::Air && b != Block::Water => Some(b),
                _ => None,
            })
        else {
            return;
        };
        match self.inventory.decrement_selected() {
            Some(Item::Block(placed)) if placed == block => {}
            _ => return,
        }
        let block = Self::placed_block_variant(block, &self.player, hit.normal);
        if block.is_bed() && !self.bed_head_cell_ok(target, block) {
            let leftover = self.inventory.add_item(Item::Block(block), 1);
            if leftover > 0 {
                eprintln!("could not refund {block:?} after refused bed placement");
            }
            return;
        }
        if self.world.set_block(target[0], target[1], target[2], block) {
            self.swing_timer = HAND_SWING_TIME;
            self.place_door_upper(target, block);
            self.place_bed_head(target, block);
            if block.is_repeater() {
                self.register_repeater((target[0], target[1], target[2]));
            }
            self.refresh_powered_around(target[0], target[1], target[2]);
            self.remesh_dirty(target[0], target[2]);
            self.net_send(net::NetMsg::Block {
                x: target[0],
                y: target[1],
                z: target[2],
                block: block.id(),
            });
        } else {
            let leftover = self.inventory.add_item(Item::Block(block), 1);
            if leftover > 0 {
                eprintln!("could not refund {block:?} after failed placement");
            }
        }
    }

    fn reconfigure_surface(&mut self) {
        if let (Some(surface), Some(device), Some(config)) = (
            self.surface.as_ref(),
            self.device.as_ref(),
            self.config.as_ref(),
        ) {
            surface.configure(device, config);
        }
    }

    /// Meshes at most `max_chunks` still-unmeshed loaded chunks inside
    /// `radius` of `center`, returning (meshed, required) counts over that
    /// disc so the loading screen can show a real percentage.
    fn mesh_batch(&mut self, center: (i32, i32), radius: i32, max_chunks: usize) -> (usize, usize) {
        let (ccx, ccz) = center;
        let mut required = 0usize;
        let mut meshed = 0usize;
        let mut missing: Vec<(i32, i32)> = Vec::new();
        for cx in (ccx - radius)..=(ccx + radius) {
            for cz in (ccz - radius)..=(ccz + radius) {
                if !self.world.loaded(cx, cz) {
                    continue;
                }
                required += 1;
                let has = self
                    .renderer
                    .as_ref()
                    .map(|r| r.has_mesh(cx, cz))
                    .unwrap_or(false);
                if has {
                    meshed += 1;
                } else if !self.world.is_light_dirty(cx, cz) {
                    // v0.35.9 perf: chunks whose light is still
                    // draining wait (meshing now would bake stale
                    // light and force a remesh right after).
                    missing.push((cx, cz));
                }
            }
        }
        // v0.33 parallel meshing: scoped threads over the missing set
        // (World + models are shared read-only; GPU upload stays on
        // this thread). Identical meshes, near-linear speedup.
        // v0.35.9 perf: nearest chunks mesh first (scan order
        // spent the budget on far-corner chunks often evicted
        // before use).
        missing.sort_by_key(|&(cx, cz)| {
            let dx = cx as i64 - ccx as i64;
            let dz = cz as i64 - ccz as i64;
            dx * dx + dz * dz
        });
        let batch: Vec<(i32, i32)> = missing.into_iter().take(max_chunks).collect();
        let built = batch.len();
        if built > 1 && self.renderer.is_some() {
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(built)
                .max(1);
            let world = &self.world;
            let models = &self.block_models;
            let ao_enabled = self.ao_enabled();
            let results: Vec<Vec<((i32, i32), MeshData)>> = std::thread::scope(|scope| {
                let mut handles = Vec::new();
                let chunk_size = built.div_ceil(threads).max(1);
                for slice in batch.chunks(chunk_size) {
                    handles.push(scope.spawn(move || {
                        slice
                            .iter()
                            .map(|&(cx, cz)| {
                                (cx, cz)
                            })
                            .map(|(cx, cz)| {
                                ((cx, cz), build_chunk_mesh_with_models_ao(world, cx, cz, models, ao_enabled))
                            })
                            .collect::<Vec<_>>()
                    }));
                }
                handles
                    .into_iter()
                    .map(|h| h.join().expect("mesh worker thread"))
                    .collect()
            });
            if let Some(renderer) = &mut self.renderer {
                for part in &results {
                    for ((cx, cz), mesh) in part {
                        renderer.set_chunk_mesh(*cx, *cz, mesh);
                    }
                }
            }
        } else {
            for (cx, cz) in batch {
                let mesh = build_chunk_mesh_with_models_ao(&self.world, cx, cz, &self.block_models, self.ao_enabled());
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_chunk_mesh(cx, cz, &mesh);
                }
            }
        }
        (meshed + built, required)
    }

    fn render_frame(&mut self) {
        if self.suspended || self.surface.is_none() {
            return;
        }
        // v0.31 staged boot: one heavy stage per frame; the menu's
        // Screen::Boot splash paints between them (progress rides
        // MenuUiState.loading) while the 3D panorama renders behind
        // it. Stage 5 (fade-out) ends the sequence at stage 6.
        if self.boot_stage < 6 && self.boot_painted {
            self.boot_step();
        }
        if self.renderer.is_none() {
            return;
        }

        // FPS limiter: sleep out the remainder of the frame interval
        // before doing any work this frame.
        if self.options.max_fps > 0 {
            let interval = Duration::from_secs_f64(1.0 / f64::from(self.options.max_fps));
            let elapsed = self.last_frame.elapsed();
            if elapsed < interval {
                std::thread::sleep(interval - elapsed);
            }
        }

        let now = Instant::now();
        let raw_dt = (now - self.last_frame).as_secs_f32();
        let dt = raw_dt.clamp(0.0, MAX_DT);
        self.last_frame = now;

        // F3 bookkeeping on the same clock: raw (unclamped) frame
        // duration into the ~120-sample ring, and the frame count for
        // the rolling 0.5 s FPS window (`fps_average` on completion).
        let frame_ms = raw_dt * 1000.0;
        if frame_ms.is_finite() {
            if self.frame_times_ms.len() >= 120 {
                self.frame_times_ms.pop_front();
            }
            self.frame_times_ms.push_back(frame_ms);
        }
        // TEMP FPS-LOG (remove): VOXEL_FPS_LOG=1 prints windowed avg.
        if std::env::var_os("VOXEL_FPS_LOG").is_some() && self.frame_times_ms.len() == 120 {
            static FPS_COUNT: std::sync::atomic::AtomicU32 =
                std::sync::atomic::AtomicU32::new(0);
            if FPS_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 120 == 0 {
                let avg: f32 = self.frame_times_ms.iter().sum::<f32>() / 120.0;
                eprintln!("fps-log: avg_ms={avg:.2} fps={:.1}", 1000.0 / avg);
            }
        }
        self.fps_window_frames += 1;
        let fps_window_secs = now.duration_since(self.fps_window_start).as_secs_f32();
        if fps_window_secs >= 0.5 {
            self.fps_rolling = fps_average(self.fps_window_frames, fps_window_secs);
            self.fps_window_frames = 0;
            self.fps_window_start = now;
        }

        // Frozen while any screen is open: no player/survival/time/
        // breaking/autosave updates (chunk streaming below still runs so
        // the 3D backdrop behind the menus stays built).
        let playing = self.screen().is_none();
        let on_title = matches!(self.screen(), Some(Screen::Title));
        // Panorama framing also applies while the Boot splash is still
        // up (stages 2-4): the backdrop renders behind the splash with
        // the title camera, so the first revealed frame is already
        // the orbiting panorama, not the player's eye view.
        let on_panorama = on_title
            || (self.start_at_title && matches!(self.boot_stage, 2 | 3 | 4));
        let on_loading = matches!(self.screen(), Some(Screen::Loading));
        let mut loading_state: Option<(u8, String)> = None;

        // LAN networking runs on EVERY frame, menus included: the host
        // sends Hello from the pause menu and the client drains
        // Hello/ConnectFailed from the Multiplayer screen. Gating this on
        // `playing` deadlocked both sides ("Conectando..." forever).
        self.poll_net();
        self.net_pos_acc += dt;
        if self.net_pos_acc >= 0.1 && (self.net_writer.is_some() || self.java_writer.is_some()) {
            self.net_pos_acc = 0.0;
            let msg = net::NetMsg::Pos {
                pos: self.player.pos,
                yaw: self.player.yaw,
                pitch: self.player.pitch,
                walk_pos: self.player_anim_pos,
                walk_speed: self.player_anim_speed,
                swing: if self.swing_timer > 0.0 {
                    1.0 - (self.swing_timer / HAND_SWING_TIME).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                sneaking: self.player.sneaking,
                swim: self.swim_amount,
                held_item: self
                    .inventory
                    .selected_stack()
                    .map(|s| s.item.canonical_name().to_string())
                    .unwrap_or_default(),
                aiming_bow: self.bow_charging,
            };
            self.net_send(msg);
            // v0.33: host streams mob poses on the same 100ms cadence.
            if self.lan_hosting {
                let poses: Vec<net::NetMsg> = self
                    .mobs
                    .iter()
                    .filter(|m| m.id != 0)
                    .map(|m| {
                        net::NetMsg::MobPose {
                            id: m.id,
                            pos: m.pos,
                            yaw: m.yaw,
                            walk_pos: m.anim_pos,
                            walk_speed: m.anim_speed,
                            swing: if m.swing_timer > 0.0 {
                                1.0 - m.swing_timer / 0.3
                            } else {
                                0.0
                            },
                        }
                    })
                    .collect();
                for msg in poses {
                    self.net_send(msg);
                }
            }
        }
        // v0.31 LAN discovery: auto-scan while the multiplayer screen
        // is open (throttled), collect results async.
        if matches!(self.screen(), Some(Screen::Multiplayer)) {
            let due = self
                .lan_scan_started
                .map(|t| t.elapsed() > Duration::from_secs(6))
                .unwrap_or(true);
            if self.lan_scan_rx.is_none() && due {
                self.start_lan_scan();
            }
        }
        if let Some(rx) = &self.lan_scan_rx {
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv() {
                Ok(found) => {
                    self.lan_found = found
                        .into_iter()
                        .map(|s| (s.motd, s.addr))
                        .collect();
                    self.lan_scan_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.lan_scan_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(deadline) = self.net_connect_deadline {
            if Instant::now() >= deadline && !self.is_lan_client {
                self.net_connect_deadline = None;
                self.net_rx = None;
                self.net_writer = None;
                let pt = self.options.lang == menu::Lang::Pt;
                if let Some(menu) = &mut self.menu {
                    menu.set_mp_status(
                        if pt {
                            "Falha: tempo esgotado â€” o host nÃ£o respondeu".to_string()
                        } else {
                            "Failed: connection timed out â€” host did not respond".to_string()
                        },
                    );
                }
                self.chat_sys(
                    if pt {
                        "LAN falhou: tempo esgotado (sem Hello do host)"
                    } else {
                        "LAN failed: timed out (no Hello from host)"
                    }
                    .to_string(),
                );
            }
        }

        if playing {
            // Day/night clock: dt * 20 ticks/s, fractional ticks accumulate.
            self.time_accumulator += dt * 20.0;
            let whole_ticks = self.time_accumulator.floor() as u32;
            self.time_accumulator -= whole_ticks as f32;
            self.time_of_day = (self.time_of_day + whole_ticks) % TICKS_PER_DAY;

            // Shift state: descend while flying, sneak on the ground
            // (recomputed here so toggling flight with F while Shift is
            // held switches immediately; `Player::update` re-gates sneak
            // on `!flying` as well).
            self.input.down = self.shift_left_held || self.shift_right_held;
            self.input.sneak = self.input.down && !self.player.flying;

            // Sprint input: held Ctrl (either side) or double-tapped W,
            // forward only, never flying or sneaking; hunger-gated in
            // Survival, free in Creative. (`Player::update` re-checks
            // forward/back/flying/sneak, so the gate holds either way.)
            self.input.sprint = (self.ctrl_left_held
                || self.ctrl_right_held
                || self.w_double_tap_sprint)
                && self.input.forward
                && !self.input.back
                && !self.input.sneak
                && (self.is_creative() || self.survival.can_sprint());

            // Periodic autosave (dirty chunks + meta) every 5 s. Saves only
            // happen in play and on explicit menu/close actions, and never
            // while the ephemeral backdrop is loaded.
            let autosave_due = match self.last_autosave {
                Some(last) => now.duration_since(last) >= AUTOSAVE_INTERVAL,
                None => true,
            };
            if autosave_due && self.current_world_dir.is_some() {
                let saved = self.save_all();
                if !saved {
                    // Throttle retries without losing the 5 s cadence.
                    // Failure arms ONLY the autosave clock: it must not
                    // stamp `last_successful_save` (no toast on failure).
                    self.last_autosave = Some(Instant::now());
                }
            }
        }

        // Stream chunks around the player and keep meshes in sync. Dirty
        // chunks that the coming ensure_area would evict must be saved
        // before it runs; saved chunks in the load area reload from disk
        // before ensure_area would regenerate them pristine. On the
        // title screen the panorama camera orbits the spawn point, so
        // stream/mesh around spawn instead (player pos is untouched).
        let stream_center_pos = if on_panorama { self.spawn_pos } else { self.player.pos };
        let (pcx, pcz) = player_chunk(stream_center_pos);
        self.save_doomed_dirty_before_ensure();
        // v0.35.9 perf: one budgeted load-or-generate loop â€”
        // nearest missing chunk first; saved chunks load from disk
        // inside the same budget instead of a synchronous
        // all-chunks load before the slice (the old pre-loop did
        // unbounded fs reads + born-lit recomputes in one frame).
        // Eviction retains run once via ensure_area_budgeted(0)
        // (gated internally on center change). Born-light is
        // deferred for generated/loaded chunks (the drain below
        // catches up; mesh_batch skips light-dirty chunks).
        let stream_t0 = Instant::now();
        self.world.ensure_area_budgeted(pcx, pcz, self.load_radius(), 0);
        self.world.set_defer_born_light(true);
        let mut budget_left = if on_loading { 3 } else { usize::MAX };
        loop {
            if budget_left == 0 {
                break;
            }
            let Some((mx, mz)) =
                self.world.nearest_missing_chunk(pcx, pcz, self.load_radius())
            else {
                break;
            };
            let loaded_saved = self.current_world_dir.as_ref().is_some_and(|dir| {
                voxel_skeleton::save::load_chunk_into(&mut self.world, dir, mx, mz)
            });
            if !loaded_saved {
                self.world.ensure_chunk(mx, mz);
            }
            budget_left -= 1;
            if !on_loading && stream_t0.elapsed() >= Duration::from_millis(4) {
                break;
            }
        }
        self.world.set_defer_born_light(false);

        // Scan radius = draw radius = render distance; the load radius
        // above only loads chunks one ring further out. Meshing runs in
        // batches of at most 8 per frame, both for the progressive
        // loading screen (centered on the spawn chunk) and for normal
        // in-game streaming (centered on the player).
        // Drain the deferred relight (generation/edits since last frame)
        // before any meshing this frame, so `mesh_batch` samples fresh
        // per-vertex light. Edit-driven remeshes between frames drain it
        // themselves in `remesh_dirty`; this call is a no-op then.
        // Already-meshed chunks whose light changed across a border are
        // remeshed right away; affected chunks without a mesh yet pick
        // up the fresh light when `mesh_batch` builds them below.
        let drain_t0 = Instant::now();
        let gen_el = stream_t0.elapsed();
        let affected = if on_loading {
            self.world.apply_light_dirty_affected()
        } else {
            self.world.apply_light_dirty_timed(Duration::from_millis(4))
        };
        if on_loading {
            self.remesh_light_affected(affected, &[]);
        } else {
            self.queue_remesh_light_affected(affected);
            self.drain_pending_remesh(4);
        }
        let drain_el = drain_t0.elapsed();
        let mesh_radius = self.mesh_scan_radius();
        let mesh_center = if on_loading {
            self.loading_center.unwrap_or_else(|| player_chunk(self.spawn_pos))
        } else {
            (pcx, pcz)
        };
        // In play, skip this frame's mesh batch once the streaming
        // slice is spent (the counts only drive the Loading screen);
        // in play the batch is also halved so a parallel mesh burst
        // cannot eat the whole frame either.
        let (meshed, required) =
            if on_loading || drain_t0.elapsed() < Duration::from_millis(8) {
                self.mesh_batch(
                    mesh_center,
                    mesh_radius,
                    if on_loading { MESH_BATCH_PER_FRAME } else { 4 },
                )
            } else {
                (0, 0)
            };
        let mesh_el = drain_t0.elapsed();
        let mesh_abs_el = stream_t0.elapsed();
        if std::env::var_os("VOXEL_PERF_LOG").is_some() {
            static PERF_COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if PERF_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 120 == 0 {
                eprintln!(
                    "perf-log: gen={:.1}ms drain={:.1}ms mesh_cum={:.1}ms pending={}",
                    gen_el.as_secs_f64() * 1000.0,
                    drain_el.as_secs_f64() * 1000.0,
                    mesh_el.as_secs_f64() * 1000.0,
                    self.pending_remesh.len()
                );
            }
        }
        if on_loading {
            // Never dismiss on an unenumerated world (required == 0
            // passed trivially before the first batch â€” the same
            // gate shape as the panorama stage).
            if required > 0 && meshed >= required {
                // Complete: enter play and restart the autosave clock
                // ONLY. No save happened here, so the toast timestamp
                // stays cleared (on load) until a real autosave succeeds.
                self.loading_center = None;
                self.last_autosave = Some(Instant::now());
                self.set_screen(None);
            } else {
                let pct = ((meshed * 100) / required.max(1)) as u8;
                loading_state = Some((pct.min(100), "Carregando blocosâ€¦".to_string()));
            }
        }

        let keys = self
            .renderer
            .as_ref()
            .map(|r| r.chunk_keys())
            .unwrap_or_default();
        for (cx, cz) in keys {
            if !self.world.loaded(cx, cz) {
                if let Some(renderer) = &mut self.renderer {
                    renderer.remove_chunk(cx, cz);
                }
            }
        }

        let keys_el = stream_t0.elapsed();
        if playing {
            self.player.speed_factor = self.player_effects.speed_factor();
            let pos_before = self.player.pos;
            let events = self.player.update(&self.world, &self.input, dt);

            // Walk bob state lives in Player (jar walkDist/bob,
            // beta.5.4); this frame's horizontal displacement only
            // feeds the third-person walk animation below.
            let horizontal =
                (self.player.pos[0] - pos_before[0]).hypot(self.player.pos[2] - pos_before[2]);

            // Walk animation for the third-person player model: the same
            // blend the mobs use, driven by this frame's actual horizontal
            // move (independent of the bobbing option, which only moves
            // the first-person eye).
            step_walk_anim(
                &mut self.player_anim_pos,
                &mut self.player_anim_speed,
                horizontal,
                dt,
            );
            self.player_age += dt;
            // Sprint foot dust (vanilla sprint particles at the feet).
            if self.player.sprinting
                && self.player.on_ground
                && horizontal > 0.1
                && mob_rand(&mut self.rng_state) % 1000 < (dt * 8000.0) as u64
            {
                let pos = [
                    self.player.pos[0],
                    self.player.pos[1] + 0.08,
                    self.player.pos[2],
                ];
                spawn_particle_ex(
                    &mut self.particles,
                    ParticleKind::Poof,
                    pos,
                    [0.0, 0.4, 0.0],
                    0.5,
                    None,
                );
            }
            // Chat open releases the cursor for typing; closing regrab.
            let chat_open_now = self.menu.as_ref().is_some_and(|m| m.chat_open());
            if chat_open_now && self.captured {
                self.release_cursor();
            } else if !chat_open_now && self.chat_open_prev && self.screen().is_none() {
                self.grab_cursor();
            }
            self.chat_open_prev = chat_open_now;
            // Body yaw chase (Â§2.2): 20 Hz ticks like the entity tick.
            self.body_tick_acc += dt;
            while self.body_tick_acc >= 0.05 {
                self.body_tick_acc -= 0.05;
                let head_deg = self.player.yaw.to_degrees();
                let body = self.body_yaw_deg.unwrap_or(head_deg);
                self.body_yaw_deg = Some(tick_head_turn(body, head_deg));
            }

            if !self.is_creative() {
                // Survival loop: price this frame's movement events
                // (sprint-jump takes priority over a plain jump â€” never
                // both), fall damage only through fall_damage_for, then
                // tick hunger/regen/starvation. Creative skips all of it:
                // no exhaustion, no fall damage, no death.
                let jump_exhaustion = if events.sprint_jumped {
                    0.2
                } else if events.jumped {
                    0.05
                } else {
                    0.0
                };
                // Jar audit: sprint distance is priced only on the
                // ground (`checkMovementStatistics` on-ground branch);
                // swimming has its own 0.01 rate. Sprint-jump already
                // charged 0.2 above.
                let sprint_exhaustion = if self.player.on_ground && events.swam_distance <= 0.0 {
                    events.sprinted_distance * 0.1
                } else {
                    0.0
                };
                let exhaustion =
                    sprint_exhaustion + events.swam_distance * 0.01 + jump_exhaustion;
                if exhaustion > 0.0 {
                    self.survival.add_exhaustion(exhaustion);
                }
                if events.landed_fall_distance > 0.0 {
                    // fall.json: 0.0 exhaustion, does not scale.
                    self.survival.damage_typed(
                        fall_damage_for(events.landed_fall_distance),
                        0.0,
                        false,
                    );
                }
                if events.drowning_damage > 0.0 {
                    // drown.json: 0.0 exhaustion, does not scale.
                    self.survival
                        .damage_typed(events.drowning_damage, 0.0, false);
                }
                // v0.28 hard-landing dust in the ground block's texture.
                if events.landed_fall_distance > 3.0 {
                    let feet = self.player.pos;
                    let ground = self.world.get_block(
                        feet[0].floor() as i32,
                        feet[1].floor() as i32 - 1,
                        feet[2].floor() as i32,
                    );
                    spawn_block_break_particles(
                        &mut self.particles,
                        ground,
                        [feet[0], feet[1] + 0.1, feet[2]],
                        self.rng_state.wrapping_add(0x1A9D),
                    );
                }
                // Status-effect damage (poison floors at 1 hp inside
                // the tick; wither can kill) before the survival tick
                // and the death check below.
                let effect_dmg = if self.is_creative() {
                    // Creative players take no effect damage (timers
                    // still advance below via a zero-health tick? no:
                    // skip entirely to keep creative clean).
                    self.player_effects.tick(dt, f32::INFINITY)
                } else {
                    self.player_effects.tick(dt, self.survival.health)
                };
                if effect_dmg > 0.0 && !self.is_creative() {
                    self.survival.damage(effect_dmg);
                }
                self.survival.tick(dt);
                // v0.33 hurt flash trigger: any health drop lights it.
                if self.survival.health < self.player_prev_health - 0.001 {
                    self.player_hurt_timer = 0.5;
                }
                self.player_prev_health = self.survival.health;
                if self.player_hurt_timer > 0.0 {
                    self.player_hurt_timer = (self.player_hurt_timer - dt).max(0.0);
                }
                if self.survival.is_dead() {
                    // Death screen (no instant respawn anymore): cursor/grid
                    // leftovers return to the inventory, freeze play, free
                    // the cursor and clear every held input/crack state.
                    self.return_cursor_and_grid();
                    self.drop_all_on_death();
                    self.crafting_open = false;
                    self.reset_input();
                    self.release_cursor();
                    self.set_screen(Some(Screen::Dead));
                }
            }
            // Local void guard is singleplayer-only: in Java mode the
            // server is authoritative (its teleport fixes any fall).
            if !self.java_in_game {
                respawn_if_fallen(&mut self.player, &self.world);
            }

            self.update_eating(dt);
            if self.bow_charging && self.rmb_held {
                self.bow_charge = (self.bow_charge + dt).min(1.0);
            }
            // v0.26: pressure plates follow the player's feet cell.
            {
                let bx = self.player.pos[0].floor() as i32;
                let bz = self.player.pos[2].floor() as i32;
                let by = (self.player.pos[1] - 0.01).floor() as i32;
                let under = self.world.get_block(bx, by, bz);
                let standing_on: Option<(i32, i32, i32)> = if under.plate_toggled().is_some() {
                    Some((bx, by, bz))
                } else {
                    None
                };
                if standing_on != self.pressed_plate {
                    if let Some((px, py, pz)) = self.pressed_plate {
                        let cur = self.world.get_block(px, py, pz);
                        if cur.is_power_source_on() {
                            if let Some(base) = cur.plate_toggled() {
                                if self.world.set_block(px, py, pz, base) {
                                    self.net_send(net::NetMsg::Block {
                                        x: px,
                                        y: py,
                                        z: pz,
                                        block: base.id(),
                                    });
                                    self.remesh_dirty(px, pz);
                                    self.refresh_powered_around(px, py, pz);
                                }
                            }
                        }
                    }
                    self.pressed_plate = standing_on;
                    if let Some((px, py, pz)) = standing_on {
                        let cur = self.world.get_block(px, py, pz);
                        if let Some(pressed) = cur.plate_toggled() {
                            if self.world.set_block(px, py, pz, pressed) {
                                self.net_send(net::NetMsg::Block {
                                    x: px,
                                    y: py,
                                    z: pz,
                                    block: pressed.id(),
                                });
                                self.remesh_dirty(px, pz);
                                self.refresh_powered_around(px, py, pz);
                            }
                        }
                    }
                }
            }
            // v0.28 ambient particles (vanilla families): sampled
            // tries around the player emit flames (lit candles/torches,
            // powered dust sparkles), furnace smoke, and head bubbles
            // while submerged; water entry splashes once per crossing.
            {
                let feet = self.player.pos;
                let feet_block = self.world.get_block(
                    feet[0].floor() as i32,
                    feet[1].floor() as i32,
                    feet[2].floor() as i32,
                );
                let in_water = feet_block == Block::Water;
                if in_water && !self.was_in_water && self.player.vel[1] < -0.05 {
                    for i in 0..10u64 {
                        let st = self.rng_state.wrapping_add(i.wrapping_mul(0x1024));
                        let a = (st % 628) as f32 / 100.0;
                        spawn_particle_ex(
                            &mut self.particles,
                            ParticleKind::Splash,
                            [feet[0] + a.cos() * 0.3, feet[1] + 0.2, feet[2] + a.sin() * 0.3],
                            [a.cos() * 1.2, 2.0 + (st % 10) as f32 * 0.15, a.sin() * 1.2],
                            0.5,
                            None,
                        );
                    }
                }
                self.was_in_water = in_water;
                self.particle_emit_acc += dt;
                if self.particle_emit_acc >= 0.08 {
                    self.particle_emit_acc = 0.0;
                    let eye = self.player.eye_pos();
                    let head_water = self.world.get_block(
                        eye[0].floor() as i32,
                        eye[1].floor() as i32,
                        eye[2].floor() as i32,
                    ) == Block::Water;
                    if head_water {
                        for i in 0..2u64 {
                            let st = self.rng_state.wrapping_add(0xB0B1_0000 + i);
                            let v = next_rng(&mut self.rng_state);
                            let _ = st;
                            spawn_particle_ex(
                                &mut self.particles,
                                ParticleKind::Bubble,
                                [
                                    eye[0] + ((v % 100) as f32 / 100.0 - 0.5) * 0.5,
                                    eye[1] + 0.1,
                                    eye[2] + (((v >> 8) % 100) as f32 / 100.0 - 0.5) * 0.5,
                                ],
                                [0.0, 0.4, 0.0],
                                1.2,
                                None,
                            );
                        }
                    }
                    for _ in 0..10 {
                        let v = next_rng(&mut self.rng_state);
                        let ox = ((v % 21) as i32) - 10;
                        let oy = (((v >> 8) % 11) as i32) - 3;
                        let oz = (((v >> 16) % 21) as i32) - 10;
                        let (bx, by, bz) = (
                            feet[0].floor() as i32 + ox,
                            feet[1].floor() as i32 + oy,
                            feet[2].floor() as i32 + oz,
                        );
                        let b = self.world.get_block(bx, by, bz);
                        let cx = bx as f32 + 0.5;
                        let cz = bz as f32 + 0.5;
                        match b {
                            Block::CandleLit
                            | Block::WhiteCandleLit
                            | Block::OrangeCandleLit
                            | Block::RedstoneTorch => {
                                spawn_particle_ex(
                                    &mut self.particles,
                                    ParticleKind::Flame,
                                    [cx, by as f32 + 0.75, cz],
                                    [0.0, 0.6, 0.0],
                                    0.45,
                                    None,
                                );
                            }
                            Block::RedstoneDust if self.world.dust_level(bx, by, bz) > 0 => {
                                spawn_particle_ex(
                                    &mut self.particles,
                                    ParticleKind::Flame,
                                    [cx, by as f32 + 0.12, cz],
                                    [0.0, 0.25, 0.0],
                                    0.4,
                                    Some(40),
                                );
                            }
                            Block::Furnace if self.world.furnace_lit(bx, by, bz) => {
                                spawn_particle_ex(
                                    &mut self.particles,
                                    ParticleKind::Smoke,
                                    [cx, by as f32 + 1.05, cz],
                                    [0.0, 0.7, 0.0],
                                    1.4,
                                    None,
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }
            // v0.29: repeaters evaluate every frame (cheap: registry
            // is empty unless repeaters exist in loaded chunks).
            self.tick_repeaters();
            // v0.25: release due buttons (stone 1.0s / wooden 1.5s),
            // then re-evaluate their doors.
            if !self.button_expiries.is_empty() {
                let now = Instant::now();
                let mut due: Vec<((i32, i32, i32), Block)> = Vec::new();
                self.button_expiries.retain(|(pos, at, base)| {
                    if now >= *at {
                        due.push((*pos, *base));
                        false
                    } else {
                        true
                    }
                });
                for ((px, py, pz), base) in due {
                    if self.world.get_block(px, py, pz) == base.power_toggled().unwrap_or(base) {
                        if self.world.set_block(px, py, pz, base) {
                            self.net_send(net::NetMsg::Block {
                                x: px,
                                y: py,
                                z: pz,
                                block: base.id(),
                            });
                            self.remesh_dirty(px, pz);
                        }
                    }
                    self.refresh_powered_around(px, py, pz);
                }
            }
            self.update_breaking(dt);
            // v0.32: peer's crack shows when we are not mining ourselves.
            if self.break_target.is_none() {
                if let Some(crack) = self.remote_crack {
                    if let Some(renderer) = &mut self.renderer {
                        renderer.set_crack(Some(crack));
                    }
                }
            }
            self.tick_item_entities(dt);
            self.tick_mobs(dt);
            // v0.31: remote walk phase integrates locally between
            // packets; crouch eases toward the broadcast sneak state.
            if let Some(rp) = &mut self.remote_player {
                rp.age += dt * MOB_TICK_HZ;
                rp.walk_pos += rp.walk_speed * dt * MOB_TICK_HZ;
                let target = if rp.sneaking { 1.0 } else { 0.0 };
                rp.crouch += (target - rp.crouch) * (dt * 10.0).clamp(0.0, 1.0);
                // v0.32 pose interpolation over the 100 ms packet gap.
                rp.interp_t = (rp.interp_t + dt / 0.1).min(1.0);
                let t = rp.interp_t;
                let e = t * t * (3.0 - 2.0 * t);
                rp.render_pos = [
                    rp.prev_pos[0] + (rp.pos[0] - rp.prev_pos[0]) * e,
                    rp.prev_pos[1] + (rp.pos[1] - rp.prev_pos[1]) * e,
                    rp.prev_pos[2] + (rp.pos[2] - rp.prev_pos[2]) * e,
                ];
                let mut dyaw = (rp.yaw - rp.prev_yaw).rem_euclid(std::f32::consts::TAU);
                if dyaw > std::f32::consts::PI {
                    dyaw -= std::f32::consts::TAU;
                }
                rp.render_yaw = rp.prev_yaw + dyaw * e;
            }
            // Mirrored Java players: same pose interpolation (walk_pos
            // advances on move packets instead of over time).
            for rp in self.java_players.values_mut() {
                rp.age += dt * MOB_TICK_HZ;
                rp.interp_t = (rp.interp_t + dt / 0.1).min(1.0);
                let t = rp.interp_t;
                let e = t * t * (3.0 - 2.0 * t);
                rp.render_pos = [
                    rp.prev_pos[0] + (rp.pos[0] - rp.prev_pos[0]) * e,
                    rp.prev_pos[1] + (rp.pos[1] - rp.prev_pos[1]) * e,
                    rp.prev_pos[2] + (rp.pos[2] - rp.prev_pos[2]) * e,
                ];
                let mut dyaw = (rp.yaw - rp.prev_yaw).rem_euclid(std::f32::consts::TAU);
                if dyaw > std::f32::consts::PI {
                    dyaw -= std::f32::consts::TAU;
                }
                rp.render_yaw = rp.prev_yaw + dyaw * e;
            }
            self.tick_furnaces(dt);
            update_particles(&mut self.particles, dt);
            // Software rasterizer: every particle is CPU pixels.
        let particle_cap = if software_adapter() {
            self.options.particle_cap().min(256)
        } else {
            self.options.particle_cap()
        };
            if self.particles.len() > particle_cap {
                let excess = self.particles.len() - particle_cap;
                self.particles.drain(..excess);
            }
            self.swing_timer = (self.swing_timer - dt).max(0.0);
            // Holding attack keeps swinging like vanilla: the swing
            // restarts every HAND_SWING_TIME while LMB is held (breaking
            // a block or swinging at the air), not just on the press.
            if self.lmb_held && self.captured && self.swing_timer <= 0.0 {
                self.swing_timer = HAND_SWING_TIME;
            }

            // Dynamic FOV (jar audit): modifier target =
            // (flying ? 1.1 : 1) Ã— ((sprinting ? 1.3 : 1) + 1)/2, easing
            // halfway per tick (frame-rate-free factor 1âˆ’0.5^(dtÂ·20)),
            // clamped 0.1..=1.5; render FOV = base Ã— modifier.
            let target_mod = if self.options.fov_effects {
                let speed_ratio = if self.player.sprinting { 1.3 } else { 1.0 };
                let fly = if self.player.flying { 1.1 } else { 1.0 };
                let mut m = fly * (speed_ratio + 1.0) * 0.5;
                // Jar: bow draw narrows (<= -15% at full draw) and
                // fluid in camera scales by 0.85714287 (beta.5.4).
                if self.bow_charging {
                    let bf = self.bow_charge.min(1.0);
                    m *= 1.0 - 0.15 * bf * bf;
                }
                let eye = self.player.eye_pos();
                if self.world.get_block(
                    eye[0].floor() as i32,
                    eye[1].floor() as i32,
                    eye[2].floor() as i32,
                ) == Block::Water
                {
                    m *= 0.85714287;
                }
                m
            } else {
                1.0
            };
            let factor = 1.0 - 0.5f32.powf(dt * 20.0);
            self.fov_modifier += (target_mod - self.fov_modifier) * factor;
            self.fov_modifier = self.fov_modifier.clamp(0.1, 1.5);
            self.fov_current = self.fov_base * self.fov_modifier;
        } else if on_panorama {
            // Slow panorama drift over the title backdrop (no player/
            // time update; the player's facing is never mutated here).
            self.panorama_yaw += dt * 0.05;
        }

        // Day/night lighting for this frame; the brightness option
        // multiplies the daylight factor before it reaches the renderer
        // (clamped to 0.0..=2.0 there, so >1.0 multipliers brighten).
        // Pause/inventory/death additionally dim the world by 0.55 so the
        // open screen reads as "over a darkened backdrop"; Title and
        // Loading keep the full effective daylight.
        let daylight = daylight_at(self.time_of_day);
        let pause_dim = if matches!(
            self.screen(),
            Some(Screen::Paused | Screen::Inventory | Screen::Dead)
        ) {
            0.55
        } else {
            1.0
        };
        // Sky dims with pause too: scale RGB by the same pause_dim factor
        // (alpha unchanged) so the clear color matches terrain. Hoisted
        // out of the renderer borrow: the same colour is reused as the
        // dry-air fog colour below.
        let mut sky = sky_color_at(daylight);
        sky[0] *= pause_dim;
        sky[1] *= pause_dim;
        sky[2] *= pause_dim;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_daylight(
                render::effective_daylight(daylight, self.options.brightness) * pause_dim,
            );
            renderer.set_sky_color(sky);
            renderer.set_time_of_day(self.time_of_day);
        }

        // 3D HUD (hotbar/crosshair) and the selection highlight are drawn
        // only in play: with any screen open (incl. Loading) both stay off
        // so nothing shows behind the egui menus. `aim_hit` itself is
        // ungated, so the highlight must be gated here, not assumed None.
        // When the pack provides a HUD hotbar sprite, egui owns the hotbar
        // (and the crosshair sprite when present), so the 3D hotbar and
        // crosshair stand down; the highlight stays gated by screen only.
        let hud_active = self
            .menu
            .as_ref()
            .is_some_and(|menu| menu.hud_sprites().hotbar.is_some());
        let show_hud_3d = self.screen().is_none() && !hud_active;
        let show_crosshair_3d = show_hud_3d
            && self
                .menu
                .as_ref()
                .map_or(true, |menu| menu.hud_sprites().crosshair.is_none());
        let highlight = if self.screen().is_none() {
            self.aim_hit()
        } else {
            None
        };
        let aspect = {
            let config = self.config.as_ref().expect("surface configured");
            config.width as f32 / config.height.max(1) as f32
        };
        // Jar walk bob (beta.5.4): pose matrix from Player state,
        // applied to world + hand in every perspective when the
        // viewBobbing option is on (vanilla has no FP-only gate).
        let tick_pt = self.player.tick_fraction();
        let bob_m = bob_view_matrix(&self.player, tick_pt, self.options.view_bobbing);
        let render_eye = {
            let mut e = self.player.render_pos(tick_pt);
            e[1] += self.player.render_eye_height(tick_pt);
            e
        };
        // Title uses the panorama camera orbiting spawn; every other
        // screen (and play) keeps the player's eye camera untouched.
        // The eye that built the matrix is kept alongside it: fog needs
        // the camera position, which `draw` cannot recover from the
        // matrix alone.
        let (view_proj, camera_pos) = if on_panorama {
            (
                panorama_view_proj(self.spawn_pos, self.panorama_yaw, aspect, self.fov_current),
                panorama_eye(self.spawn_pos, self.panorama_yaw),
            )
        } else if self.perspective.is_third_person()
            && !matches!(
                self.screen(),
                Some(
                    Screen::Title
                        | Screen::SelectWorld
                        | Screen::CreateWorld
                        | Screen::Loading
                        | Screen::Boot,
                )
            )
        {
            // Third-person (behind or selfie-front): shortened camera
            // offset from the eye, no bob; front mode inverts the view.
            // Excluded on the title/select/create/loading backdrops (same
            // list that hides the player model below): those keep the
            // first-person framing instead of shifting to the offset eye.
            let (eye, forward) =
                perspective_camera(&self.world, &self.player, self.perspective, tick_pt);
            (
                mat_mul(look_at_view_proj(eye, forward, aspect, self.fov_current), bob_m),
                eye,
            )
        } else {
            (
                mat_mul(
                    view_proj(&self.player, aspect, self.fov_current, tick_pt),
                    bob_m,
                ),
                render_eye,
            )
        };
        // Hand pass at the jar's fixed 70Â° (`getFov(camera, pt, false)`):
        // same eye/look as the frame camera, fixed vertical FOV, so the
        // hand and held item keep their size at any world FOV setting.
        let play_el = stream_t0.elapsed();
        let hand_vp = mat_mul(
            look_at_view_proj(
                camera_pos,
                look_dir_yaw_pitch(
                    self.player.render_yaw(tick_pt),
                    self.player.render_pitch(tick_pt),
                ),
                aspect,
                70.0,
            ),
            bob_m,
        );
        if let Some(renderer) = &mut self.renderer {
            renderer.set_hand_view_proj(hand_vp);
        }
        let hud = HudData {
            selected: self.inventory.selected,
            tiles: hud_tiles(&self.inventory),
        };

        let frame = match self
            .surface
            .as_ref()
            .expect("surface present")
            .get_current_texture()
        {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                self.reconfigure_surface();
                return;
            }
            Err(e) => {
                // Throttled: log only when the error changes, not every frame.
                let debug = format!("{e:?}");
                if self.last_surface_error.as_deref() != Some(debug.as_str()) {
                    eprintln!("surface error: {debug}");
                    self.last_surface_error = Some(debug);
                }
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let device = self.device.clone().expect("device present");
        let queue = self.queue.clone().expect("queue present");
        // egui-wgpu's ScreenDescriptor carries no format (the Renderer
        // was created with the surface format in `resumed`).
        let size = {
            let config = self.config.as_ref().expect("surface configured");
            [config.width, config.height]
        };
        let pc = (pcx, pcz);
        // Per-frame fog uniforms: underwater when the camera eye cell is
        // water, otherwise dry-air fog scaled by the render distance and
        // coloured with this frame's (pause-dimmed) sky colour.
        let eye_cell = [
            camera_pos[0].floor() as i32,
            camera_pos[1].floor() as i32,
            camera_pos[2].floor() as i32,
        ];
        let underwater = self.world.get_block(eye_cell[0], eye_cell[1], eye_cell[2]) == Block::Water;
        let (fog_color, fog_near, fog_far) =
            frame_fog(underwater, sky, self.options.render_distance);
        // Entity draw list this frame: the F6 static preview (fixed offset
        // ahead of the player) plus every simulated mob, each built from its
        // animation pose (`pose_at`). Dying mobs tip over (Z tilt) over
        // `MOB_DEATH_TIME`. Hidden while any screen is open; kinds/kinds
        // also clear on world switch.
        let tick_el = stream_t0.elapsed();
        let mut entity_preview: Vec<(EntityKind, Vec<voxel_skeleton::mesher::Vertex>, Option<Vec<voxel_skeleton::mesher::Vertex>>)> = Vec::new();
        // Mob held-item sprites (beta.5.6), merged into the item passes.
        let mut mob_held_sprite: Vec<voxel_skeleton::mesher::Vertex> = Vec::new();
        if self.screen().is_none() {
            if let Some(kind) = self.entity_preview {
                let pos = entity_preview_feet(&self.world, &self.player, 3.0);
                let cell = entity_light_cell(pos, mob_dims(kind, mob_default_size(kind)).0);
                let light = [
                    self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                    self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                ];
                let yaw_deg = self.player.yaw.to_degrees();
                let real_size = |wool: bool| {
                    self.entity_texture_sizes
                        .get(&(kind, wool))
                        .map(|&(w, h)| (w as u16, h as u16))
                        .unwrap_or_else(|| kind.texture_size())
                };
                let mut base =
                    build_entity_layer_mesh(kind, pos, yaw_deg, light, false, real_size(false));
                if kind == EntityKind::WitherSkeleton {
                    scale_vertices_about_axes(&mut base, pos, [1.2, 1.2, 1.2]);
                }
                let wool = if kind == EntityKind::Sheep {
                    Some(build_entity_layer_mesh(
                        kind,
                        pos,
                        yaw_deg,
                        light,
                        true,
                        real_size(true),
                    ))
                } else {
                    None
                };
                entity_preview.push((kind, base, wool));
            }
            for m in &self.mobs {
                let cell = entity_light_cell(m.pos, mob_dims(m.kind, m.size).0);
                // Hurt mobs carry the red-flash marker (negative hurt
                // fraction) in the block-light channel.
                let light = if m.hurt_timer > 0.0 {
                    [
                        self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                        -(m.hurt_timer / MOB_HURT_TIME).clamp(0.0, 1.0),
                    ]
                } else {
                    [
                        self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                        self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                    ]
                };
                let head_yaw = yaw_delta(m.yaw, self.player.yaw + 180.0)
                    .to_radians()
                    .clamp(-0.87, 0.87);
                let anim = AnimState {
                    walk_pos: m.anim_pos,
                    walk_speed: m.anim_speed,
                    // Jar attackAnim progress over the 6-tick WHACK;
                    // skeleton/pillager instead feed the bow/crossbow
                    // draw progress over the shot cooldown (jar
                    // attackTime â€” beta.5.6 use animations).
                    swing: if matches!(
                        m.kind,
                        EntityKind::Skeleton
                            | EntityKind::Stray
                            | EntityKind::Bogged
                            | EntityKind::Pillager
                    ) && m.state == MobState::Chase
                    {
                        let total = if m.kind == EntityKind::Pillager { 2.2 } else { 2.0 };
                        1.0 - (m.attack_cooldown / total).clamp(0.0, 1.0)
                    } else if m.swing_timer > 0.0 {
                        1.0 - m.swing_timer / 0.3
                    } else {
                        0.0
                    },
                    head_yaw,
                    head_pitch: 0.0,
                    age_ticks: m.age * MOB_TICK_HZ,
                    graze_tick: m.graze_tick,
                    flap: m.flap,
                    flap_speed: m.flap_speed,
                    // Jar zombie/skeleton arm overrides key off the
                    // aggressive (target-set) render-state flag.
                    aggressive: m.state == MobState::Chase,
                    ..AnimState::default()
                };
                let pose = pose_at(m.kind, &anim);
                let pose_offsets = voxel_skeleton::entity::pose_offsets_at(m.kind, &anim);
                let yaw_deg = m.yaw;
                let real_size = |wool: bool| {
                    self.entity_texture_sizes
                        .get(&(m.kind, wool))
                        .map(|&(w, h)| (w as u16, h as u16))
                        .unwrap_or_else(|| m.kind.texture_size())
                };
                let mut base = voxel_skeleton::entity::build_entity_layer_mesh_posed_offsets(
                    m.kind,
                    m.pos,
                    yaw_deg,
                    light,
                    false,
                    real_size(false),
                    &pose,
                    &pose_offsets,
                );
                let mut wool = if m.kind == EntityKind::Sheep {
                    Some(voxel_skeleton::entity::build_entity_layer_mesh_posed_offsets(
                        m.kind,
                        m.pos,
                        yaw_deg,
                        light,
                        true,
                        real_size(true),
                        &pose,
                        &pose_offsets,
                    ))
                } else {
                    None
                };
                // Slime-family visual size + hop squash: the jar cubes
                // are authored 8px (0.5 block) and scaled to the
                // 0.51Â·size hitbox (beta.5.6); the squash breathes with
                // the hop cycle (walk phase), taller when stretched.
                if matches!(m.kind, EntityKind::Slime | EntityKind::MagmaCube) {
                    let s = m.size as f32 * 1.02;
                    let ph2 = (m.anim_pos * 0.6662 * 2.0).sin();
                    let sy = 1.0 + 0.18 * ph2 * m.anim_speed;
                    let sxz = 1.0 - 0.09 * ph2 * m.anim_speed;
                    scale_vertices_about_axes(&mut base, m.pos, [s * sxz, s * sy, s * sxz]);
                }
                // Wither skeleton: jar layer scaling Ã—1.2 over the
                // skeleton geometry (beta.5.6).
                if m.kind == EntityKind::WitherSkeleton {
                    scale_vertices_about_axes(&mut base, m.pos, [1.2, 1.2, 1.2]);
                }
                // Held item in the right hand (beta.5.6): same chain as
                // the remote player's held pass, anchored on the mob's
                // right-arm part (pivot + pose rotation).
                if let (Some(held), Some(arm)) =
                    (mob_held_item(m.kind), mob_right_arm_part(m.kind))
                {
                    let pivot = voxel_skeleton::entity::model_for(m.kind).parts[arm].pivot;
                    let base_m = mat_chain(&[
                        player_part_matrix(
                            m.pos,
                            yaw_deg,
                            pivot,
                            pose[arm],
                            pose_offsets[arm],
                        ),
                        mat_rot_x(-90f32.to_radians()),
                        mat_rot_y(180f32.to_radians()),
                        mat_translate(1.0, 2.0, -10.0),
                    ]);
                    let mm = mat_mul(
                        base_m,
                        match held {
                            Item::Bow => mat_chain(&[
                                mat_translate(-1.0, -2.0, 2.5),
                                mat_rot_x(-80f32.to_radians()),
                                mat_rot_y(260f32.to_radians()),
                                mat_rot_z(-40.0f32.to_radians()),
                                mat_scale(16.0 * 0.9),
                            ]),
                            _ => mat_chain(&[
                                mat_translate(0.0, 4.0, 0.5),
                                mat_rot_y(-90f32.to_radians()),
                                mat_rot_z(55f32.to_radians()),
                                mat_scale(16.0 * 0.85),
                            ]),
                        },
                    );
                    push_flat_item(
                        &mm,
                        held,
                        light,
                        &mut mob_held_sprite,
                        self.atlas_image.as_ref(),
                    );
                }
                if m.death_timer > 0.0 {
                    // Jar `LivingEntityRenderer.setupRotations`: tip by
                    // sqrt(clamp((deathTime-1)/20*1.6)) * 90Â°, deathTime
                    // in ticks since death (full tip â‰ˆ13.5 ticks).
                    let death_ticks =
                        (1.0 - m.death_timer / MOB_DEATH_TIME) * MOB_DEATH_TIME * MOB_TICK_HZ;
                    let f = ((death_ticks - 1.0) / 20.0 * 1.6).clamp(0.0, 1.0).sqrt();
                    let angle = f * std::f32::consts::FRAC_PI_2;
                    tilt_vertices_z(&mut base, m.pos, angle);
                    if let Some(w) = wool.as_mut() {
                        tilt_vertices_z(w, m.pos, angle);
                    }
                }
                if m.kind == EntityKind::Creeper && m.state == MobState::Fuse {
                    // Jar `Creeper.getSwelling` + `CreeperRenderer.scale`:
                    // f = swellTicks/(30-2) clamped; c = fâ´; wiggle =
                    // 1+sin(100f)Â·fÂ·0.01; scale XZ (1+0.4c)Â·wiggle,
                    // Y (1+0.1c)/wiggle, about the feet.
                    let elapsed_ticks = ((1.5 - m.state_timer) * MOB_TICK_HZ).max(0.0);
                    let f = (elapsed_ticks / 28.0).clamp(0.0, 1.0);
                    let c = (f * f) * (f * f);
                    let wiggle = 1.0 + (f * 100.0).sin() * f * 0.01;
                    let sxz = (1.0 + 0.4 * c) * wiggle;
                    let sy = (1.0 + 0.1 * c) / wiggle;
                    scale_vertices_about_axes(&mut base, m.pos, [sxz, sy, sxz]);
                    if let Some(w) = wool.as_mut() {
                        scale_vertices_about_axes(w, m.pos, [sxz, sy, sxz]);
                    }
                }
                entity_preview.push((m.kind, base, wool));
            }
        }
        // Remote LAN peer held-item verts (v0.33), merged into the
        // item passes below alongside the local player's.
        let mut remote_cube: Vec<voxel_skeleton::mesher::Vertex> = Vec::new();
        let mut remote_sprite: Vec<voxel_skeleton::mesher::Vertex> = Vec::new();
        // Remote LAN peer + mirrored Java players: same player
        // geometry/texture at their last broadcast pose (v0.31+).
        let java_peer_list: Vec<&RemotePose> = self.java_players.values().collect();
        let render_peers: Vec<&RemotePose> = self
            .remote_player
            .iter()
            .chain(java_peer_list.iter().copied())
            .collect();
        for rp in render_peers {
            let cell = entity_light_cell(rp.render_pos, mob_height(EntityKind::PlayerWide));
            let light = [
                self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
            ];
            let real_size = self
                .entity_texture_sizes
                .get(&(EntityKind::PlayerWide, false))
                .map(|&(w, h)| (w as u16, h as u16))
                .unwrap_or_else(|| EntityKind::PlayerWide.texture_size());
            // v0.31: remote peer animates from the broadcast state
            // (was a static default pose â€” peers looked frozen).
            let pose = pose_at(
                EntityKind::PlayerWide,
                &AnimState {
                    walk_pos: rp.walk_pos,
                    walk_speed: rp.walk_speed,
                    swing: rp.swing,
                    swim: rp.swim,
                    crouch: rp.crouch,
                    head_yaw: 0.0,
                    head_pitch: -rp.pitch,
                    age_ticks: rp.age,
                    holding_item: rp.held.is_some(),
                    aiming_bow: rp.aiming_bow,
                    ..AnimState::default()
                },
            );
            let offsets = voxel_skeleton::entity::player_crouch_offsets(rp.crouch);
            let verts = build_player_mesh_posed_offsets(
                false,
                &pose,
                &offsets,
                rp.render_pos,
                rp.render_yaw.to_degrees(),
                light,
                real_size,
            );
            entity_preview.push((EntityKind::PlayerWide, verts, None));
            // v0.33: remote held item (right hand, jar third-person
            // display â€” same chain as the local player's held pass).
            if let Some(held_item) = rp.held {
                let model_geo = voxel_skeleton::entity::model_for_player(false);
                let pivot = model_geo.parts[4].pivot;
                let base = mat_chain(&[
                    player_part_matrix(
                        rp.render_pos,
                        rp.render_yaw.to_degrees(),
                        pivot,
                        pose[4],
                        offsets[4],
                    ),
                    mat_rot_x(-90f32.to_radians()),
                    mat_rot_y(180f32.to_radians()),
                    mat_translate(1.0, 2.0, -10.0),
                ]);
                match held_item {
                    Item::Block(block) if block != Block::Air && block != Block::Water => {
                        let m = mat_mul(
                            base,
                            mat_chain(&[
                                mat_translate(0.0, 2.5, 0.0),
                                mat_rot_x(75f32.to_radians()),
                                mat_rot_y(45f32.to_radians()),
                                mat_scale(16.0 * 0.375),
                            ]),
                        );
                        push_block_item(&m, block, self.item_quads_for(block), light, &mut remote_cube, &mut remote_sprite);
                    }
                    _ => {
                        let m = mat_mul(
                            base,
                            match held_item {
                                Item::Bow => mat_chain(&[
                                    mat_translate(-1.0, -2.0, 2.5),
                                    mat_rot_x(-80f32.to_radians()),
                                    mat_rot_y(260f32.to_radians()),
                                    mat_rot_z(-40.0f32.to_radians()),
                                    mat_scale(16.0 * 0.9),
                                ]),
                                item if item.is_tool() => mat_chain(&[
                                    mat_translate(0.0, 4.0, 0.5),
                                    mat_rot_y(-90f32.to_radians()),
                                    mat_rot_z(55f32.to_radians()),
                                    mat_scale(16.0 * 0.85),
                                ]),
                                _ => mat_chain(&[
                                    mat_translate(0.0, 3.0, 1.0),
                                    mat_scale(16.0 * 0.55),
                                ]),
                            },
                        );
                        push_flat_item(&m, held_item, light, &mut remote_sprite, self.atlas_image.as_ref());
                    }
                }
            }
        }
        // Third-person player model (Â§5 geometry, skin texture from the
        // entity cache): posed at the player's feet with body yaw = look
        // yaw, light sampled at the player's body centre (F4b: the feet
        // cell can land in the ground block under the player). Rendered
        // only in third-person modes; hidden on the title/select/loading
        // backdrops (pause/inventory/death keep it, like the preview's
        // in-world backdrop). Slim skins get the Â§5 slim arms (the
        // geometry must match the skin or the arm texture stretches).
        // Held items are appended to the world item passes: right hand =
        // selected hotbar stack, left hand = offhand stack.
        let crouch = if self.player.sneaking { 1.0 } else { 0.0 };
        let (player_model, held_cube, held_sprite) = if self.perspective.is_third_person()
            && !matches!(
                self.screen(),
                Some(
                    Screen::Title
                        | Screen::SelectWorld
                        | Screen::CreateWorld
                        | Screen::Loading
                        | Screen::Boot,
                )
            ) {
            let cell = entity_light_cell(self.player.pos, mob_height(EntityKind::PlayerWide));
            // Hurt flash: negative block channel = red mix (same marker
            // mobs use), driven by player_hurt_timer (0.5s window).
            let light = [
                self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                if self.player_hurt_timer > 0.0 {
                    -(self.player_hurt_timer / 0.5).clamp(0.0, 1.0)
                } else {
                    self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0
                },
            ];
            let real_size = self
                .entity_texture_sizes
                .get(&(EntityKind::PlayerWide, false))
                .map(|&(w, h)| (w as u16, h as u16))
                .unwrap_or_else(|| EntityKind::PlayerWide.texture_size());
            let yaw_deg = self
                .body_yaw_deg
                .unwrap_or_else(|| self.player.yaw.to_degrees());
            let swing_progress =
                1.0 - (self.swing_timer / HAND_SWING_TIME).clamp(0.0, 1.0);
            // Swim blend (jar `swimAmount` ramps Â±0.09/tick toward the
            // visually-swimming state): snapped here to in-water and
            // airborne â€” the ramp needs a persistent integrator.
            let feet_cell = [
                self.player.pos[0].floor() as i32,
                self.player.pos[1].floor() as i32,
                self.player.pos[2].floor() as i32,
            ];
            // Jar swim amount integrates Â±0.09/tick toward in-water.
            {
                let in_water = !self.player.on_ground
                    && self.world.get_block(feet_cell[0], feet_cell[1], feet_cell[2])
                        == Block::Water;
                let step = 0.09 * 20.0 * dt;
                if in_water {
                    self.swim_amount = (self.swim_amount + step).min(1.0);
                } else {
                    self.swim_amount = (self.swim_amount - step).max(0.0);
                }
            }
            let swim = self.swim_amount;
            let anim = AnimState {
                walk_pos: self.player_anim_pos,
                walk_speed: self.player_anim_speed,
                // Swing progress shares the hand's clock: 0 at the click,
                // 1 at rest (the pose curve is zero at both ends).
                swing: swing_progress,
                swim,
                holding_item: self.inventory.selected_stack().is_some(),
                holding_item_left: self.offhand_stack.is_some(),
                aiming_bow: self.bow_charging,
                // Body yaw lags the look (Â§2.2 tickHeadTurn); the head
                // takes the remaining relative yaw, clamped Â±50Â°.
                head_yaw: relative_head_yaw(yaw_deg.to_radians(), self.player.yaw),
                // `pose_at` rotates the head part about part-space X, whose
                // positive direction tips the face DOWN (part Y points
                // down); `Player::pitch` is positive looking UP (`look_dir`
                // y = sin pitch), so the engine pitch enters negated.
                head_pitch: -self.player.pitch,
                age_ticks: self.player_age * MOB_TICK_HZ,
                crouch,
                ..AnimState::default()
            };
            let pose = pose_at(EntityKind::PlayerWide, &anim);
            // Crouch translations + attack-swing arm pivot shifts
            // (jar `setupAttackAnimation` Â±5px), summed per part.
            let crouch_offsets = voxel_skeleton::entity::player_crouch_offsets(crouch);
            let attack_offsets = voxel_skeleton::entity::player_attack_offsets(swing_progress);
            let offsets: Vec<[f32; 3]> = crouch_offsets
                .iter()
                .zip(&attack_offsets)
                .map(|(c, a)| [c[0] + a[0], c[1] + a[1], c[2] + a[2]])
                .collect();
            let model = build_player_mesh_posed_offsets(
                self.player_skin_slim,
                &pose,
                &offsets,
                self.player.pos,
                yaw_deg,
                light,
                real_size,
            );
            // Held items: (arm part, side sign j, stack). Jar chain
            // (ItemInHandLayer.submitArmWithItem, 1.21.11): arm part
            // transform, Rx(-90Â°)Â·Ry(180Â°), translate(j/16, 0.125, -0.625)
            // with j=+1 right / -1 left, then the Â§8.2 third-person
            // display transform. The item inherits the arm pose (walk
            // swing included) instead of staying body-aligned.
            let model_geo = voxel_skeleton::entity::model_for_player(self.player_skin_slim);
            let hands = [
                (4usize, 1.0f32, self.inventory.selected_stack()),
                (6, -1.0, self.offhand_stack),
            ];
            let mut cube = Vec::new();
            let mut sprite = Vec::new();
            for (arm_part, j, stack) in hands {
                let Some(stack) = stack else { continue };
                let pivot = model_geo.parts[arm_part].pivot;
                let base = mat_chain(&[
                    player_part_matrix(
                        self.player.pos,
                        yaw_deg,
                        pivot,
                        pose[arm_part],
                        offsets[arm_part],
                    ),
                    mat_rot_x(-90f32.to_radians()),
                    mat_rot_y(180f32.to_radians()),
                    // Jar translate (j/16, 0.125, -0.625) blocks, in part
                    // px here: our part matrix scales px by 1/16, so the
                    // values go in Ã—16 or the item stays at the shoulder.
                    mat_translate(j, 2.0, -10.0),
                ]);
                match stack.item {
                    Item::Block(block) if block != Block::Air && block != Block::Water => {
                        // Â§8.2 third-person block: trans [0,2.5,0]px,
                        // rot [75,45,0] (PoseStack X then Y), scale 0.375.
                        let m = mat_mul(
                            base,
                            mat_chain(&[
                                mat_translate(0.0, 2.5, 0.0),
                                mat_rot_x(75f32.to_radians()),
                                mat_rot_y(45f32.to_radians()),
                                mat_scale(16.0 * 0.375),
                            ]),
                        );
                        push_block_item(&m, block, self.item_quads_for(block), light, &mut cube, &mut sprite);
                    }
                    _ => {
                        // Third-person flat display rows (jar item models):
                        // bow has its own row (item/bow.json), handheld
                        // tools use item/handheld.json, everything else
                        // item/generated.json (rot 0, trans [0,3,1], 0.55).
                        let m = mat_mul(
                            base,
                            match stack.item {
                                Item::Bow => mat_chain(&[
                                    mat_translate(-1.0, -2.0, 2.5),
                                    mat_rot_x(-80f32.to_radians()),
                                    mat_rot_y((270.0 * j - 10.0).to_radians()),
                                    mat_rot_z(-40.0f32.to_radians() * j),
                                    mat_scale(16.0 * 0.9),
                                ]),
                                item if item.is_tool() => mat_chain(&[
                                    mat_translate(0.0, 4.0, 0.5),
                                    mat_rot_y(-j * 90f32.to_radians()),
                                    mat_rot_z(j * 55f32.to_radians()),
                                    mat_scale(16.0 * 0.85),
                                ]),
                                _ => mat_chain(&[
                                    mat_translate(0.0, 3.0, 1.0),
                                    mat_scale(16.0 * 0.55),
                                ]),
                            },
                        );
                        push_flat_item(&m, stack.item, light, &mut sprite, self.atlas_image.as_ref());
                    }
                }
            }
            (Some(model), cube, sprite)
        } else {
            (None, Vec::new(), Vec::new())
        };
        // Item entities (runtime drops): rebuilt each frame from the
        // live list (bob/spin are pure functions of age in render.rs).
        // Hidden on the title/select/create/loading backdrops like the
        // player model; pause/inventory keep them frozen in the backdrop.
        let item_draws: Vec<ItemDraw> = if matches!(
            self.screen(),
            Some(
                Screen::Title | Screen::SelectWorld | Screen::CreateWorld | Screen::Loading,
            )
        ) {
            Vec::new()
        } else {
            self.item_entities
                .iter()
                .map(|e| {
                    // Resting drops hover just above the ground; half of the
                    // small stack height (+0.25) keeps the sample in the air
                    // cell instead of the floor block when pos.y settles a
                    // hair under the surface.
                    let cell = entity_light_cell(e.pos, 0.5);
                    ItemDraw {
                        item: e.stack.item,
                        pos: e.pos,
                        age: e.age,
                        light: [
                            self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                            self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                        ],
                    }
                })
                .collect()
        };
        let (mut item_cubes, mut item_sprites) =
            build_item_entity_vertices(&item_draws, &self.item_quads);
        // Third-person held items ride the same atlas passes.
        item_cubes.extend_from_slice(&held_cube);
        item_sprites.extend_from_slice(&held_sprite);
        item_cubes.extend_from_slice(&remote_cube);
        item_sprites.extend_from_slice(&remote_sprite);
        item_sprites.extend_from_slice(&mob_held_sprite);
        // Particles ride the flat-item transparent pass; billboards face
        // the player look (exact in first person, approximate in third).
        {
            let forward = self.player.look_dir();
            let right = v_norm(v_cross(forward, [0.0, 1.0, 0.0]));
            let up = v_cross(right, forward);
            append_particle_vertices(&self.particles, right, up, &mut item_sprites);
        }
        // Arrows: two crossed quads along the shaft (tile 84).
        {
            use voxel_skeleton::mesher::Vertex;
            let (u0, v0, u1, v1) = voxel_skeleton::texture::atlas_uv(84);
            for a in &self.arrows {
                let mut fwd = v_norm(a.vel);
                if fwd == [0.0, 0.0, 0.0] {
                    fwd = [1.0, 0.0, 0.0];
                }
                let up_ref = if fwd[1].abs() > 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                let right = v_norm(v_cross(fwd, up_ref));
                let up2 = v_cross(right, fwd);
                let cell = [
                    a.pos[0].floor() as i32,
                    a.pos[1].floor() as i32,
                    a.pos[2].floor() as i32,
                ];
                let light = [
                    self.world.light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                    self.world.block_light_at(cell[0], cell[1], cell[2]) as f32 / 15.0,
                ];
                let tip = [
                    a.pos[0] + fwd[0] * 0.28,
                    a.pos[1] + fwd[1] * 0.28,
                    a.pos[2] + fwd[2] * 0.28,
                ];
                let tail = [
                    a.pos[0] - fwd[0] * 0.28,
                    a.pos[1] - fwd[1] * 0.28,
                    a.pos[2] - fwd[2] * 0.28,
                ];
                for axis in [right, up2] {
                    let off = |p: [f32; 3], s: f32| {
                        [p[0] + axis[0] * s, p[1] + axis[1] * s, p[2] + axis[2] * s]
                    };
                    let mk = |p: [f32; 3], uv: [f32; 2]| Vertex {
                        pos: p,
                        uv,
                        shade: 1.0,
                        light,
                    };
                    let q = [
                        mk(off(tip, 0.05), [u1, v0]),
                        mk(off(tail, 0.05), [u0, v0]),
                        mk(off(tail, -0.05), [u0, v1]),
                        mk(off(tip, -0.05), [u1, v1]),
                    ];
                    item_sprites.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
                }
            }
        }
        let pre_draw_el = stream_t0.elapsed();
        let (hand_arm, hand_cube, hand_sprite) = self.build_hand_vertices();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("voxel-frame"),
        });
        if let Some(renderer) = &mut self.renderer {
            renderer.set_camera_pos(camera_pos);
            renderer.set_fog(fog_color, fog_near, fog_far);
            renderer.set_entity_preview(entity_preview);
            renderer.set_player_model(player_model);
            renderer.set_item_entities(item_cubes, item_sprites);
            renderer.set_hand_vertices(hand_arm, hand_cube, hand_sprite);
            let draw_t0 = Instant::now();
            renderer.draw(
                &device,
                &queue,
                &view,
                view_proj,
                pc,
                highlight,
                &hud,
                show_hud_3d,
                show_crosshair_3d,
                &mut encoder,
            );
            if std::env::var_os("VOXEL_PERF_LOG").is_some() {
                static M_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static K_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static P_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static A_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static E_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static TRIS_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static OTRIS_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static POTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static CTRIS_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PCTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static TTRIS_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PTTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static DCHUNK_SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                static PDC: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                TRIS_SUM.fetch_add(renderer.drawn_tris() as u64, std::sync::atomic::Ordering::Relaxed);
                let (ot, ct, tt, dc) = renderer.drawn_split();
                OTRIS_SUM.fetch_add(ot as u64, std::sync::atomic::Ordering::Relaxed);
                CTRIS_SUM.fetch_add(ct as u64, std::sync::atomic::Ordering::Relaxed);
                TTRIS_SUM.fetch_add(tt as u64, std::sync::atomic::Ordering::Relaxed);
                DCHUNK_SUM.fetch_add(dc as u64, std::sync::atomic::Ordering::Relaxed);
                static C3: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                use std::sync::atomic::Ordering::Relaxed as O3;
                M_SUM.fetch_add(mesh_abs_el.as_micros() as u64, O3);
                K_SUM.fetch_add((keys_el - mesh_abs_el).as_micros() as u64, O3);
                P_SUM.fetch_add((play_el - keys_el).as_micros() as u64, O3);
                A_SUM.fetch_add((tick_el - play_el).as_micros() as u64, O3);
                E_SUM.fetch_add((pre_draw_el - tick_el).as_micros() as u64, O3);
                let n3 = C3.fetch_add(1, O3) + 1;
                if n3 % 120 == 0 {
                    let win = |sum: &std::sync::atomic::AtomicU64, prev: &std::sync::atomic::AtomicU64| -> f64 {
                        let cur = sum.load(O3);
                        let d = (cur - prev.load(O3)) as f64 / 120.0 / 1000.0;
                        prev.store(cur, O3);
                        d
                    };
                    eprintln!(
                        "perf-log3: mesh={:.2} keys={:.2} play={:.2} acquire={:.2} ents={:.2} tris={:.0} opq={:.0} cut={:.0} trn={:.0} chunks={:.0} size={}x{}",
                        win(&M_SUM, &PM),
                        win(&K_SUM, &PK),
                        win(&P_SUM, &PP),
                        win(&A_SUM, &PA),
                        win(&E_SUM, &PE),
                        win(&TRIS_SUM, &PTR),
                        win(&OTRIS_SUM, &POTR),
                        win(&CTRIS_SUM, &PCTR),
                        win(&TTRIS_SUM, &PTTR),
                        win(&DCHUNK_SUM, &PDC),
                        size[0],
                        size[1]
                    );
                }
            }
            if std::env::var_os("VOXEL_PERF_LOG").is_some() {
                static PRE_SUM: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0);
                static DRAW_SUM: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0);
                static TICK_SUM: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0);
                static ENT_SUM: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0);
                static DRAW_COUNT: std::sync::atomic::AtomicU32 =
                    std::sync::atomic::AtomicU32::new(0);
                PRE_SUM.fetch_add(pre_draw_el.as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                TICK_SUM.fetch_add(tick_el.as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                ENT_SUM.fetch_add((pre_draw_el - tick_el).as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                DRAW_SUM.fetch_add(draw_t0.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                let n = DRAW_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if n % 120 == 0 {
                    eprintln!(
                        "perf-log2: pre_draw_avg={:.2}ms ticks_avg={:.2}ms ents_avg={:.2}ms draw_cpu_avg={:.2}ms",
                        PRE_SUM.load(std::sync::atomic::Ordering::Relaxed) as f64 / n as f64 / 1000.0,
                        TICK_SUM.load(std::sync::atomic::Ordering::Relaxed) as f64 / n as f64 / 1000.0,
                        ENT_SUM.load(std::sync::atomic::Ordering::Relaxed) as f64 / n as f64 / 1000.0,
                        DRAW_SUM.load(std::sync::atomic::Ordering::Relaxed) as f64 / n as f64 / 1000.0
                    );
                }
            }
        }
        // egui pass on top of the 3D frame (own encoder, LoadOp::Load):
        // the open menu screen, or only the survival HUD when playing.
        // The world list is read from disk only for the title screen.
        let egui_ctx = self.egui_ctx.clone();
        let on_worlds_screens = matches!(
            self.screen(),
            Some(Screen::Title | Screen::SelectWorld | Screen::CreateWorld)
        );
        let worlds = if on_worlds_screens {
            list_worlds(&worlds_root())
        } else {
            Vec::new()
        };
        let (xp_level, xp_progress) = level_from_total_xp(self.xp);
        let ui_state = MenuUiState {
            worlds,
            inventory: &self.inventory,
            health: self.survival.health,
            food: self.survival.food,
            air_supply: self.player.air_supply,
            attack_progress: {
                let held = self.inventory.selected_stack().map(|s| s.item);
                let delay_ticks = 20.0 / attack_speed(held);
                let ticker_ticks = self
                    .last_attack_at
                    .map(|t| t.elapsed().as_secs_f32() * 20.0)
                    .unwrap_or(f32::INFINITY);
                ((ticker_ticks + 0.5) / delay_ticks).clamp(0.0, 1.0)
            },
            attack_target_living: self
                .aim_mob()
                .map_or(false, |i| self.mobs[i].health > 5.0),
            xp_level,
            xp_progress,
            fov: self.options.fov,
            render_distance: self.options.render_distance,
            sensitivity: self.options.sensitivity,
            options: self.options.clone(),
            loading: if self.boot_stage < 5 {
                // Boot splash progress (stage fractions -> percent;
                // stage 4 is the panorama mesh sweep).
                let pct = match self.boot_stage {
                    0 => 5u8,
                    1 => 30,
                    2 => 60,
                    3 => 85,
                    _ => (85.0 + 15.0 * self.boot_pano_frac) as u8,
                };
                Some((pct, String::new()))
            } else {
                loading_state
            },
            // Vanilla fade-out overlay alpha (1 = opaque splash,
            // 0 = gone); computed from the fade start so it keeps
            // animating even while boot_step's dwell gate holds.
            boot_fade_alpha: self
                .boot_fade_started
                .map(|started| boot_fade_out_alpha(started.elapsed().as_millis() as u64))
                .unwrap_or(0.0),
            creative: self.is_creative(),
            // Toast derives ONLY from the last successful save (<2s);
            // the menu additionally gates on `autosave_indicator`.
            show_autosave_toast: toast_visible(self.last_successful_save, now),
            in_world: !matches!(
                self.screen(),
                Some(Screen::Title | Screen::SelectWorld | Screen::CreateWorld | Screen::Loading)
            ),
            difficulty: if self.current_world_dir.is_some() {
                self.difficulty.clone()
            } else {
                "normal".to_string()
            },
            crafting_table: self.crafting_open,
            furnace: self.furnace_open_pos.is_some(),
            furnace_input: self
                .furnace_open_pos
                .and_then(|(x, y, z)| self.world.furnace_at(x, y, z))
                .and_then(|f| f.input),
            furnace_fuel: self
                .furnace_open_pos
                .and_then(|(x, y, z)| self.world.furnace_at(x, y, z))
                .and_then(|f| f.fuel),
            furnace_output: self
                .furnace_open_pos
                .and_then(|(x, y, z)| self.world.furnace_at(x, y, z))
                .and_then(|f| f.output),
            furnace_cook: self
                .furnace_open_pos
                .and_then(|(x, y, z)| self.world.furnace_at(x, y, z))
                .map(|f| (f.cook_time / 10.0).clamp(0.0, 1.0))
                .unwrap_or(0.0),
            furnace_burn: self
                .furnace_open_pos
                .and_then(|(x, y, z)| self.world.furnace_at(x, y, z))
                .map(|f| if f.burn_max > 0.0 { f.burn_time / f.burn_max } else { 0.0 })
                .unwrap_or(0.0),
            chest_is_barrel: self
                .chest_open_pos
                .is_some_and(|(x, y, z)| self.world.get_block(x, y, z) == Block::Barrel),
            chest: self.chest_open_pos.and_then(|(x, y, z)| {
                // Only while the block there is still a chest (a LAN
                // peer / explosion may have removed it mid-screen).
                if self.world.get_block(x, y, z).is_chest_like_container() {
                    self.world.chest_at(x, y, z).map(|c| &c.slots)
                } else {
                    None
                }
            }),
            craft_grid: &self.craft_grid,
            cursor: self.cursor_stack.as_ref(),
            packs: self.pack_infos.clone(),
            lan_servers: self.lan_found.clone(),
            java_servers: self.java_found.clone(),
            lan_scanning: self.lan_scan_rx.is_some(),
        };
        // F3 snapshot: built only while the overlay is open and no
        // screen is up (the paint side is `paint_hud`-only), so a
        // closed overlay costs nothing beyond the toggle check.
        if self.menu.as_ref().map(|m| m.debug_overlay()).unwrap_or(false)
            && self.screen().is_none()
        {
            let info = self.build_debug_info(frame_ms);
            if let Some(menu) = &mut self.menu {
                menu.set_debug(info);
            }
        }
        // The real offhand stack lives here (it swaps with the cursor); the
        // menu only displays it in the offhand slot.
        if let Some(menu) = &mut self.menu {
            menu.set_offhand(self.offhand_stack);
        }
        let action = if std::env::var_os("VOXEL_NO_EGUI").is_some() {
            MenuAction::None
        } else {
            match &mut self.menu {
                Some(menu) => menu.show(&egui_ctx, &device, &queue, &view, size, &ui_state, &mut encoder),
                None => MenuAction::None,
            }
        };
        if action != MenuAction::None {
            self.handle_menu_action(action);
        }
        queue.submit(Some(encoder.finish()));
        frame.present();
        self.boot_painted = true;
        // Stage-4 gate latch: a fully-meshed panorama frame has now
        // actually been presented behind the splash, so the next
        // boot_step may start the fade-out (stage 5).
        if self.start_at_title && self.boot_stage == 4 && self.boot_pano_frac >= 1.0 {
            self.boot_pano_presented = true;
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        // Size to at most 80% of the primary monitor (logical px, min 320 per
        // axis) and center it below; without a monitor, keep the old default.
        let primary_monitor = event_loop.primary_monitor();
        let mut window_attrs = WindowAttributes::default().with_title("Voxel Skeleton");
        match &primary_monitor {
            Some(monitor) if monitor.scale_factor() > 0.0 => {
                let scale = monitor.scale_factor();
                let physical = monitor.size();
                let logical_w = physical.width as f64 / scale;
                let logical_h = physical.height as f64 / scale;
                let desired_w = (1280.0f64).min(logical_w * 0.8).max(320.0);
                let desired_h = (720.0f64).min(logical_h * 0.8).max(320.0);
                window_attrs =
                    window_attrs.with_inner_size(LogicalSize::new(desired_w, desired_h));
            }
            _ => {
                window_attrs =
                    window_attrs.with_inner_size(LogicalSize::new(1280.0, 720.0));
            }
        }
        let window = match event_loop.create_window(window_attrs) {
            Ok(window) => window,
            Err(e) => {
                eprintln!("failed to create window: {e}");
                event_loop.exit();
                return;
            }
        };
        let window = Arc::new(window);
        // Center on the window's current monitor (falling back to the
        // primary monitor captured above). i32 math throughout; the clamp
        // keeps the corner on-monitor when the window exceeds the monitor.
        if let Some(monitor) = window.current_monitor().or(primary_monitor) {
            let outer = window.outer_size();
            let mon_pos = monitor.position();
            let mon_size = monitor.size();
            let x = mon_pos
                .x
                .saturating_add((mon_size.width as i32).saturating_sub(outer.width as i32) / 2)
                .max(mon_pos.x);
            let y = mon_pos
                .y
                .saturating_add((mon_size.height as i32).saturating_sub(outer.height as i32) / 2)
                .max(mon_pos.y);
            window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        }

        let instance = wgpu::Instance::default();
        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(e) => {
                eprintln!("failed to create wgpu surface: {e}");
                event_loop.exit();
                return;
            }
        };
        // Adapter selection (beta.5 patch): enumerate every adapter
        // and try them in order â€” real GPUs first (discrete before
        // integrated, Vulkan/Dx12 before GL), the CPU fallback
        // (WARP) before Intel-integrated GL (whose driver shears
        // textures on the operator's HD2500), GL last. Each
        // candidate must successfully create a device, configure
        // the surface AND build the renderer; failures fall through
        // to the next candidate instead of crashing the launch.
        // VOXEL_GPU=warp forces the old WARP-first behavior.
        fn adapter_rank(info: &wgpu::AdapterInfo) -> u32 {
            const INTEL_VENDOR: u32 = 0x8086;
            if info.backend == wgpu::Backend::Gl
                && info.device_type == wgpu::DeviceType::IntegratedGpu
                && info.vendor == INTEL_VENDOR
            {
                return 90;
            }
            let ty = match info.device_type {
                wgpu::DeviceType::DiscreteGpu => 0,
                wgpu::DeviceType::IntegratedGpu => 10,
                wgpu::DeviceType::VirtualGpu => 20,
                wgpu::DeviceType::Cpu => 40,
                _ => 30,
            };
            let be = match info.backend {
                wgpu::Backend::Vulkan => 0,
                wgpu::Backend::Dx12 => 1,
                wgpu::Backend::Metal => 2,
                wgpu::Backend::Gl => 3,
                _ => 4,
            };
            ty + be
        }
        let force_warp = std::env::var("VOXEL_GPU").is_ok_and(|v| v.eq_ignore_ascii_case("warp"));
        let mut candidates: Vec<wgpu::Adapter> = Vec::new();
        let mut enumerated = instance.enumerate_adapters(wgpu::Backends::all());
        for a in &enumerated {
            eprintln!("adapter-candidate: {:?}", a.get_info());
        }
        enumerated.sort_by_key(|a| adapter_rank(&a.get_info()));
        if force_warp {
            if let Some(fb) = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: true,
            })) {
                candidates.push(fb);
            }
        }
        candidates.extend(enumerated);
        // Final safety net: the software fallback request itself.
        if let Some(fb) = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: true,
        })) {
            candidates.push(fb);
        }
        if candidates.is_empty() {
            eprintln!("no suitable GPU adapter found");
            event_loop.exit();
            return;
        }
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);
        // v0.31 staged boot: placeholder renderer + menu exist NOW so
        // the rust-orange splash can paint through the proven menu
        // pipeline; stages swap in the real atlas/assets in place.
        let placeholder_atlas = voxel_skeleton::texture::generate_atlas(0);
        let mut chosen: Option<(
            wgpu::SurfaceConfiguration,
            wgpu::Device,
            wgpu::Queue,
            Renderer,
        )> = None;
        for adapter in candidates {
            let info = adapter.get_info();
            // Conservative limits first, downlevel fallbacks after.
            let mut device_queue = None;
            for lim in [
                adapter.limits(),
                wgpu::Limits::downlevel_defaults(),
                wgpu::Limits::downlevel_webgl2_defaults(),
            ] {
                match block_on(adapter.request_device(
                    &wgpu::DeviceDescriptor {
                        label: Some("voxel-device"),
                        required_features: wgpu::Features::empty(),
                        required_limits: lim,
                        memory_hints: wgpu::MemoryHints::default(),
                    },
                    None,
                )) {
                    Ok(pair) => {
                        device_queue = Some(pair);
                        break;
                    }
                    Err(e) => eprintln!("adapter-device-failed ({info:?}): {e}"),
                }
            }
            let Some((device, queue)) = device_queue else {
                continue;
            };
            // Surface validation/compilation failures loudly instead of
            // silently dropping draws (front-F5 investigation, v0.35.2).
            device.on_uncaptured_error(Box::new(|e| eprintln!("wgpu uncaptured error: {e}")));
            let caps = surface.get_capabilities(&adapter);
            self.present_modes = caps.present_modes.clone();
            let mut config = match surface.get_default_config(&adapter, width, height) {
                Some(config) => config,
                None => {
                    eprintln!("surface not supported by adapter {info:?}");
                    continue;
                }
            };
            config.present_mode = desired_present_mode(self.options.vsync, &self.present_modes);
            surface.configure(&device, &config);
            let needed = (config.width, config.height, config.format);
            let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut renderer =
                    Renderer::new(&surface, &device, &queue, needed.2, &placeholder_atlas);
                renderer.set_render_scale(if software_adapter() {
                    SOFTWARE_RENDER_SCALE
                } else {
                    1.0
                });
                renderer.resize(needed.0, needed.1);
                renderer
            }));
            match built {
                Ok(mut renderer) => {
                    SOFTWARE_ADAPTER.store(
                        info.device_type == wgpu::DeviceType::Cpu,
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    renderer.set_draw_radius(effective_render_distance(
                        self.options.render_distance,
                    ));
                    let (fabulous, clouds) = effective_graphics(
                        self.options.graphics_fabulous(),
                        self.options.graphics_clouds(),
                    );
                    renderer.set_graphics_profile(fabulous, clouds);
                    eprintln!("adapter-info: {info:?}");
                    chosen = Some((config, device, queue, renderer));
                    break;
                }
                Err(payload) => {
                    let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                        (*s).to_string()
                    } else if let Some(s) = payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "unknown panic".to_string()
                    };
                    eprintln!("renderer-init panicked on {info:?}: {msg} â€” trying next adapter");
                }
            }
        }
        let Some((config, device, queue, mut renderer)) = chosen else {
            eprintln!("no adapter could initialize the renderer");
            event_loop.exit();
            return;
        };
        let mut menu = GameMenu::new(
            &self.egui_ctx,
            &placeholder_atlas,
            &device,
            config.format,
            window.clone(),
            None,
            hud_sprites_from_pack(&self.egui_ctx, &HashMap::new()),
            menu::ContainerSprites::default(),
        );
        menu.set_screen(Some(Screen::Boot));
        self.surface = Some(surface);
        self.device = Some(device);
        self.queue = Some(queue);
        self.config = Some(config);
        self.renderer = Some(renderer);
        self.menu = Some(menu);
        if self.options.fullscreen {
            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        // Dwell clock starts when the splash first becomes visible.
        self.boot_started = Instant::now();
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // Routing: egui receives every event while a screen is open, and
        // resizes always (so it tracks the window size in play too).
        // Gameplay handlers below then stay gated on `Playing`.
        let screen_open = self.screen().is_some();
        let is_resize = matches!(event, WindowEvent::Resized(_));
        // Keyboard always reaches egui too: the in-world chat opens
        // with T (paint_chat reads egui input) and text fields need
        // the keys; gameplay handlers below stay gated as before
        // (and silent while chat is open).
        let is_keyboard = matches!(event, WindowEvent::KeyboardInput { .. });
        if is_resize || screen_open || is_keyboard {
            let ctx = self.egui_ctx.clone();
            if let Some(menu) = &mut self.menu {
                menu.handle_event(&ctx, &event);
            }
        }
        match event {
            WindowEvent::CloseRequested => {
                // Saves before exiting with or without a screen open.
                self.return_cursor_and_grid();
                self.save_all();
                event_loop.exit();
            }
            WindowEvent::Focused(true) => {
                self.was_focused = true;
            }
            WindowEvent::Focused(false) => {
                self.reset_input();
                // Alt-tabbing out of live play pauses (vanilla);
                // already-open screens/chat keep their state. A
                // launch that never held focus must not self-pause.
                if self.was_focused
                    && self.boot_stage >= 6
                    && self.screen().is_none()
                    && self.current_world_dir.is_some()
                    && !self.menu.as_ref().is_some_and(|m| m.chat_open())
                {
                    self.was_focused = false;
                    self.open_pause();
                } else {
                    self.was_focused = false;
                    self.release_cursor();
                }
            }
            WindowEvent::Resized(size) => {
                if size.width == 0 || size.height == 0 {
                    self.suspended = true;
                    return;
                }
                self.suspended = false;
                if let Some(config) = &mut self.config {
                    config.width = size.width;
                    config.height = size.height;
                }
                self.reconfigure_surface();
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // Chat captures the keyboard while open (the menu reads
                // the same egui events itself); gameplay keys stay silent.
                if self.menu.as_ref().is_some_and(|m| m.chat_open()) {
                    return;
                }
                if screen_open {
                    self.handle_screen_key(event);
                } else {
                    self.handle_key(event);
                }
            }
            WindowEvent::MouseInput {
                state, button, ..
            } if !screen_open => {
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        if self.captured {
                            self.lmb_held = true;
                            self.swing_timer = HAND_SWING_TIME;
                            // One hit per press on the aimed mob; holding
                            // the button keeps breaking the block behind.
                            self.attack_mob();
                        } else {
                            self.grab_cursor();
                        }
                    }
                    (MouseButton::Middle, ElementState::Pressed) => {
                        if self.captured {
                            self.pick_block();
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        self.lmb_held = false;
                    }
                    (MouseButton::Right, ElementState::Pressed) => {
                        if self.captured {
                            self.rmb_held = true;
                            // Bow draw owns the click while held (release
                            // fires); feeding a mob next, then placement.
                            let bow_ready = matches!(
                                self.inventory.selected_stack().map(|s| s.item),
                                Some(Item::Bow)
                            ) && (self.is_creative()
                                || self.inventory.slots.iter().any(|s| {
                                    s.map(|st| st.item) == Some(Item::Arrow)
                                }));
                            if bow_ready {
                                self.bow_charging = true;
                                self.bow_charge = 0.0;
                            } else if let Some(Item::SpawnEgg(kind)) =
                                self.inventory.selected_stack().map(|s| s.item)
                            {
                                // Spawn eggs take precedence over feeding
                                // and container opening (vanilla use).
                                self.use_spawn_egg(kind);
                                self.swing_timer = HAND_SWING_TIME;
                            } else if matches!(
                                self.inventory.selected_stack().map(|s| s.item),
                                Some(Item::FlintAndSteel)
                            ) {
                                self.use_flint_and_steel();
                                self.swing_timer = HAND_SWING_TIME;
                            } else if !self.feed_mob() {
                                // Chest first (v0.35): sneaking places a
                                // block instead of opening, like vanilla
                                // container interaction.
                                let aiming_chest = !self.input.sneak
                                    && self.aim_hit().is_some_and(|hit| {
                                        self.world
                                            .get_block(hit.block[0], hit.block[1], hit.block[2])
                                            .is_chest()
                                    });
                                if aiming_chest {
                                    let hit = self.aim_hit().expect("aimed chest intact");
                                    self.open_chest((hit.block[0], hit.block[1], hit.block[2]));
                                    if self.screen() == Some(Screen::Inventory) {
                                        return;
                                    }
                                    // Blocked by the cell above: fall
                                    // through to normal use/placement.
                                }
                                let aiming_barrel = !self.input.sneak
                                    && self.aim_hit().is_some_and(|hit| {
                                        self.world
                                            .get_block(hit.block[0], hit.block[1], hit.block[2])
                                            == Block::Barrel
                                    });
                                if aiming_barrel {
                                    let hit = self.aim_hit().expect("aimed barrel intact");
                                    self.open_chest((hit.block[0], hit.block[1], hit.block[2]));
                                    if self.screen() == Some(Screen::Inventory) {
                                        return;
                                    }
                                }
                                let aiming_furnace = self.aim_hit().is_some_and(|hit| {
                                    self.world.get_block(hit.block[0], hit.block[1], hit.block[2])
                                        == Block::Furnace
                                });
                                if aiming_furnace {
                                    let hit = self.aim_hit().expect("aimed furnace intact");
                                    self.open_furnace((hit.block[0], hit.block[1], hit.block[2]));
                                    return;
                                }
                                let aiming_table = self.aim_hit().is_some_and(|hit| {
                                    self.world.get_block(hit.block[0], hit.block[1], hit.block[2])
                                        == Block::CraftingTable
                                });
                                if aiming_table {
                                    // Opens the 3x3 grid instead of placing;
                                    // open_* resets rmb/eat state.
                                    self.open_crafting_table();
                                } else if self.is_eating_candidate() {
                                    // Eating owns held RMB: no placement.
                                    self.eat_progress = 0.0;
                                } else {
                                    self.place_block();
                                    self.swing_timer = HAND_SWING_TIME;
                                }
                            }
                        }
                    }
                    (MouseButton::Right, ElementState::Released) => {
                        if self.bow_charging {
                            self.fire_player_arrow();
                            self.bow_charging = false;
                            self.bow_charge = 0.0;
                        }
                        self.rmb_held = false;
                        self.eat_progress = 0.0;
                    }
                    _ => {}
                }
            }
            // Vanilla click-outside-to-drop while the inventory is open:
            // a press on the dim backdrop (outside the container panel)
            // throws the carried stack - left: whole stack, right: one
            // unit. Presses on the panel are slot/hotkey routing instead.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } if screen_open && self.screen() == Some(Screen::Inventory) => {
                if outside_press_throws(self.pointer_over_panel(), self.cursor_stack.is_some()) {
                    match button {
                        MouseButton::Left => {
                            self.drop_cursor_stack();
                        }
                        MouseButton::Right => {
                            self.drop_cursor_hotbar_item();
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !screen_open => {
                let scroll_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32,
                };
                if scroll_y > 0.0 {
                    // Wheel up = previous slot.
                    self.inventory.selected = (self.inventory.selected + 8) % 9;
                    self.eat_progress = 0.0;
                    self.bow_charging = false;
                    self.bow_charge = 0.0;
                } else if scroll_y < 0.0 {
                    self.inventory.selected = (self.inventory.selected + 1) % 9;
                    self.eat_progress = 0.0;
                    self.bow_charging = false;
                    self.bow_charge = 0.0;
                }
            }
            WindowEvent::RedrawRequested => {
                self.render_frame();
                if self.quit_requested {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if self.captured && self.screen().is_none() {
                let sign_x = if self.options.invert_x { -1.0 } else { 1.0 };
                let sign_y = if self.options.invert_y { -1.0 } else { 1.0 };
                let sens_x = sign_x * mouse_sens_rad(self.options.sensitivity);
                let sens_y = sign_y * mouse_sens_rad(self.options.sensitivity);
                self.player.yaw -= dx as f32 * sens_x;
                self.player.pitch =
                    (self.player.pitch - dy as f32 * sens_y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.quit_requested {
            event_loop.exit();
            return;
        }
        if self.suspended {
            return;
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

struct StderrLogger;
impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Debug
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("[{} {}] {}", record.level(), record.target(), record.args());
        }
    }
    fn flush(&self) {}
}
static STDERR_LOGGER: StderrLogger = StderrLogger;

fn main() {
    if std::env::var_os("VOXEL_LOG").is_some() {
        let _ = log::set_logger(&STDERR_LOGGER);
        log::set_max_level(log::LevelFilter::Debug);
    }
    let event_loop = EventLoop::new().expect("create event loop");
    let mut app = App::new();
    event_loop
        .run_app(&mut app)
        .expect("run voxel-skeleton event loop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprint_double_tap_350ms_window_and_w_held_gate() {
        let t0 = Instant::now();
        // No previous press: never active.
        assert!(!sprint_double_tap(None, t0, true));
        // Re-press inside the window with W held: active (incl. boundary).
        assert!(sprint_double_tap(
            Some(t0),
            t0 + Duration::from_millis(300),
            true
        ));
        assert!(sprint_double_tap(
            Some(t0),
            t0 + Duration::from_millis(350),
            true
        ));
        // Past the window: inactive.
        assert!(!sprint_double_tap(
            Some(t0),
            t0 + Duration::from_millis(400),
            true
        ));
        // W released: inactive regardless of timing.
        assert!(!sprint_double_tap(
            Some(t0),
            t0 + Duration::from_millis(100),
            false
        ));
        // A future stamp never activates.
        assert!(!sprint_double_tap(Some(t0 + Duration::from_secs(1)), t0, true));
    }

    #[test]
    fn entity_preview_cycle_order_is_off_pig_cow_sheep_chicken_zombie_skeleton_creeper_spider_off() {
        assert_eq!(next_entity_preview(None), Some(EntityKind::Pig));
        assert_eq!(
            next_entity_preview(Some(EntityKind::Pig)),
            Some(EntityKind::Cow)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Cow)),
            Some(EntityKind::Sheep)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Sheep)),
            Some(EntityKind::Chicken)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Chicken)),
            Some(EntityKind::Zombie)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Zombie)),
            Some(EntityKind::Skeleton)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Skeleton)),
            Some(EntityKind::Creeper)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Creeper)),
            Some(EntityKind::Spider)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Spider)),
            Some(EntityKind::Husk)
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Warden)),
            None,
            "cycle ends at the warden"
        );
        assert_eq!(
            next_entity_preview(Some(EntityKind::Phantom)),
            Some(EntityKind::Warden)
        );
    }

    #[test]
    fn entity_light_cell_samples_the_body_centre_not_the_feet() {
        // A mob standing on a floor: feet at y=11 on top of the block at
        // y=10 must sample the air cell (11) it occupies, never the floor
        // block below (10).
        let mob = entity_light_cell([8.5, 11.0, 8.5], mob_height(EntityKind::Pig));
        assert_eq!(mob[1], 11, "0.9-tall mob at y=11 samples the air cell, not the floor");
        // Feet wedged 1 mm into the floor top (what physics settling
        // produces): the feet cell floors into the ground block, the body
        // centre does not. This is the F4b dark-mob case.
        let wedged = entity_light_cell([8.5, 10.999, 8.5], mob_height(EntityKind::Chicken));
        assert_eq!(wedged[1], 11, "0.7-tall chicken at y=10.999 samples y=11");
        // A 2-block-tall entity samples its centre, one block up.
        let tall = entity_light_cell([8.5, 11.0, 8.5], 2.0);
        assert_eq!(tall[1], 12, "2-block entity samples its centre");
        // X/Z stay the entity's own column.
        assert_eq!((mob[0], mob[2]), (8, 8));
    }

    #[test]
    fn entity_preview_feet_is_three_ahead_on_local_ground() {
        let world = World::new(DEFAULT_SEED);
        // yaw 0 = +Z: 3 ahead of (8.5, *, 8.5) is (8.5, *, 11.5), column (8, 11).
        let player = Player::new([8.5, 0.0, 8.5]);
        let feet = entity_preview_feet(&world, &player, 3.0);
        assert!((feet[0] - 8.5).abs() < 1e-4);
        assert!((feet[2] - 11.5).abs() < 1e-4);
        assert_eq!(feet[1], (world.height_at(8, 11) + 1) as f32);

        // yaw +90deg = +X: 3 ahead is (11.5, *, 8.5), column (11, 8).
        let mut east = Player::new([8.5, 0.0, 8.5]);
        east.yaw = std::f32::consts::FRAC_PI_2;
        let feet = entity_preview_feet(&world, &east, 3.0);
        assert!((feet[0] - 11.5).abs() < 1e-4);
        assert!((feet[2] - 8.5).abs() < 1e-4);
        assert_eq!(feet[1], (world.height_at(11, 8) + 1) as f32);
    }

    #[test]
    fn f5_perspective_cycle_order_and_wrap() {
        assert_eq!(Perspective::default(), Perspective::FirstPerson);
        assert_eq!(
            Perspective::FirstPerson.next(),
            Perspective::ThirdPersonBack
        );
        assert_eq!(
            Perspective::ThirdPersonBack.next(),
            Perspective::ThirdPersonFront
        );
        assert_eq!(
            Perspective::ThirdPersonFront.next(),
            Perspective::FirstPerson
        );
        assert!(!Perspective::FirstPerson.is_third_person());
        assert!(Perspective::ThirdPersonBack.is_third_person());
        assert!(Perspective::ThirdPersonFront.is_third_person());
    }

    #[test]
    fn camera_distance_free_is_max_and_wall_shortens() {
        // ensure_chunk generates terrain; clear it so only the blocks
        // placed below can shorten the ray.
        fn clear_world() -> World {
            let mut w = World::new(DEFAULT_SEED);
            w.ensure_chunk(0, 0);
            for x in 0..16 {
                for y in 0..64 {
                    for z in 0..16 {
                        assert!(w.set_block(x, y, z, Block::Air));
                    }
                }
            }
            w
        }
        let mut world = clear_world();
        let origin = [8.5, 12.5, 8.5];
        // Free path: the full target distance.
        assert_eq!(
            camera_distance(&world, origin, [1.0, 0.0, 0.0], 4.0),
            4.0
        );
        // Wall cell at x=11 (face 2.5 ahead of the eye): exact DDA stop
        // a hair before the face.
        assert!(world.set_block(11, 12, 8, Block::Stone));
        let dist = camera_distance(&world, origin, [1.0, 0.0, 0.0], 4.0);
        assert!((dist - 2.45).abs() < 1e-4, "wall dist {dist}");
        // Diagonal ray into a lone corner block must not tunnel past it
        // (point sampling at 0.25 steps skipped corners like this).
        let mut diag = clear_world();
        assert!(diag.set_block(9, 12, 9, Block::Stone));
        let d = camera_distance(&diag, origin, [1.0, 0.0, 1.0], 4.0);
        assert!(d < 1.0, "diagonal must stop at the corner block, dist {d}");
        // Non-solid (glass is solid here; water is not) never shortens:
        // a water cell ahead leaves the free distance intact.
        let mut water_world = clear_world();
        assert!(water_world.set_block(10, 12, 8, Block::Water));
        assert_eq!(
            camera_distance(&water_world, origin, [1.0, 0.0, 0.0], 4.0),
            4.0
        );
    }

    #[test]
    fn perspective_front_camera_inverts_offset_and_view() {
        let world = World::new(DEFAULT_SEED);
        // yaw 0 = +Z, pitch 0: eye is (8.5, 11.62, 8.5).
        let player = Player::new([8.5, 10.0, 8.5]);
        let (eye, fwd) = perspective_camera(&world, &player, Perspective::FirstPerson, 0.0);
        assert_eq!(eye, player.eye_pos());
        assert_eq!(fwd, [0.0, 0.0, 1.0]);

        // Back: camera behind the eye (-forward), view keeps looking +Z.
        let (eye, fwd) = perspective_camera(&world, &player, Perspective::ThirdPersonBack, 0.0);
        assert!((eye[2] - (8.5 - 4.0)).abs() < 1e-4, "back eye {eye:?}");
        assert_eq!(fwd, [0.0, 0.0, 1.0]);

        // Front (selfie): camera ahead of the eye at EYE HEIGHT
        // (horizontal offset, v0.35.1), aimed back at the chest.
        let (eye, fwd) = perspective_camera(&world, &player, Perspective::ThirdPersonFront, 0.0);
        assert!((eye[2] - (8.5 + 4.0)).abs() < 1e-4, "front eye {eye:?}");
        assert!((eye[1] - 11.62).abs() < 1e-4, "front camera stays at head height: {eye:?}");
        // Aim = normalize(chest - cam) = normalize([0, -0.42, -4]).
        assert!(
            fwd[0].abs() < 1e-4 && (fwd[1] + 0.1045).abs() < 1e-3 && (fwd[2] + 0.9945).abs() < 1e-3,
            "front view {fwd:?}"
        );
    }

    #[test]
    fn third_person_front_camera_actually_faces_the_player() {
        // Regression (v0.35.1): in front/selfie mode the camera moved
        // ahead of the player but kept looking along +look, so the
        // player was behind the camera and invisible. The player
        // centre must project in FRONT of the front-mode camera
        // (clip w > 0) near the horizontal centre, for any yaw/pitch.
        let world = World::new(DEFAULT_SEED);
        let project = |vp: &[[f32; 4]; 4], p: [f32; 3]| -> [f32; 4] {
            let v = [p[0], p[1], p[2], 1.0];
            let mut clip = [0.0f32; 4];
            for (r, row) in vp.iter().enumerate() {
                clip[r] = (0..4).map(|c| row[c] * v[c]).sum();
            }
            clip
        };
        for yaw in [0.0f32, 1.57, 3.14, 4.71, 0.7, 2.9] {
            for pitch in [-0.4f32, 0.0, 0.4] {
                let mut player = Player::new([8.5, 10.0, 20.5]);
                player.yaw = yaw;
                player.pitch = pitch;
                for mode in [Perspective::ThirdPersonBack, Perspective::ThirdPersonFront] {
                    let (eye, fwd) = perspective_camera(&world, &player, mode, 0.0);
                    if mode == Perspective::ThirdPersonFront {
                        // Front camera stays at head height at any pitch
                        // (horizontal offset; never dives to the ground).
                        assert!(
                            (eye[1] - player.eye_pos()[1]).abs() < 1e-4,
                            "front eye height {eye:?} vs eye_pos {:?} (pitch {pitch})",
                            player.eye_pos()
                        );
                    }
                    let vp = look_at_view_proj(eye, fwd, 16.0 / 9.0, 70.0);
                    let chest = [player.pos[0], player.pos[1] + 1.2, player.pos[2]];
                    let clip = project(&vp, chest);
                    assert!(
                        clip[3] > 0.5,
                        "{mode:?} yaw {yaw} pitch {pitch}: player centre behind camera (clip {clip:?}, eye {eye:?}, fwd {fwd:?})"
                    );
                    let ndx = clip[0] / clip[3];
                    assert!(
                        ndx.abs() < 0.35,
                        "{mode:?} yaw {yaw} pitch {pitch}: player off-centre x ndc {ndx}"
                    );
                }
            }
        }
    }

    #[test]
    fn procedural_player_skin_has_region_tints() {
        let img = procedural_player_skin_image();
        assert_eq!((img.width(), img.height()), (64, 64));
        let rgba = img.to_rgba8();
        // Torso front teal (body front rect (20,20)-(28,32)).
        assert_eq!(rgba.get_pixel(24, 26).0, [0, 170, 170, 255]);
        // Head front skin tone (front segment (8,8)-(16,16), away from eyes).
        assert_eq!(rgba.get_pixel(12, 10).0, [197, 167, 140, 255]);
        // Hair top (16,0)-(24,8); pants leg (right_leg front (4,20)-(8,32)).
        assert_eq!(rgba.get_pixel(20, 4).0, [74, 50, 29, 255]);
        assert_eq!(rgba.get_pixel(5, 26).0, [55, 60, 150, 255]);
    }

    #[test]
    fn resolve_player_skin_image_pack_priority_and_zero_skip() {
        fn solid(w: u32, h: u32, px: [u8; 4]) -> DynamicImage {
            DynamicImage::ImageRgba8(ImageBuffer::from_pixel(w, h, Rgba(px)))
        }
        // Wide steve present (non-empty) beats flattened + slim entries.
        let mut map: HashMap<String, DynamicImage> = HashMap::new();
        map.insert(
            "entity/player/slim/steve.png".to_string(),
            solid(4, 4, [255, 0, 0, 255]),
        );
        map.insert(
            "entity/player/steve.png".to_string(),
            solid(4, 4, [0, 255, 0, 255]),
        );
        map.insert(
            "entity/player/wide/steve.png".to_string(),
            solid(4, 4, [0, 0, 255, 255]),
        );
        let (img, slim) = resolve_player_skin_image(&map).expect("wide steve wins");
        assert!(!slim, "wide steve pack skin must resolve wide");
        assert_eq!(img.to_rgba8().get_pixel(0, 0).0, [0, 0, 255, 255]);

        // Zero-size wide steve is skipped; flattened steve then beats slim.
        map.insert(
            "entity/player/wide/steve.png".to_string(),
            solid(0, 0, [0, 0, 255, 255]),
        );
        let (img, slim) = resolve_player_skin_image(&map).expect("flattened steve wins");
        assert!(!slim, "flattened steve pack skin must resolve wide");
        assert_eq!(img.to_rgba8().get_pixel(0, 0).0, [0, 255, 0, 255]);
    }

    #[test]
    fn skin_key_is_slim_table() {
        // Slim-folder keys are slim regardless of the named skin; alex-named
        // keys are slim in any folder/flattened spelling (vanilla default:
        // Steve = wide model, Alex = slim model); steve wide/flattened keys
        // stay wide.
        assert!(skin_key_is_slim("entity/player/slim/steve.png"));
        assert!(skin_key_is_slim("entity/player/slim/alex.png"));
        assert!(skin_key_is_slim("entity/player/wide/alex.png"));
        assert!(skin_key_is_slim("entity/player/alex.png"));
        assert!(!skin_key_is_slim("entity/player/wide/steve.png"));
        assert!(!skin_key_is_slim("entity/player/steve.png"));
    }

    #[test]
    fn resolve_player_skin_alex_or_slim_key_wins_slim_steve_wins_wide() {
        fn solid(px: [u8; 4]) -> DynamicImage {
            DynamicImage::ImageRgba8(ImageBuffer::from_pixel(4, 4, Rgba(px)))
        }
        // Brief Step 1: a synthetic map with only alex resolves slim=true.
        // Covers every alex spelling that can win the priority scan.
        for (key, px) in [
            ("entity/player/wide/alex.png", [10, 0, 0, 255]),
            ("entity/player/alex.png", [20, 0, 0, 255]),
            ("entity/player/slim/alex.png", [30, 0, 0, 255]),
            ("entity/player/slim/steve.png", [40, 0, 0, 255]),
        ] {
            let mut map: HashMap<String, DynamicImage> = HashMap::new();
            map.insert(key.to_string(), solid(px));
            let (img, slim) =
                resolve_player_skin_image_from(&map, None).expect("sole skin key wins");
            assert!(slim, "{key} must resolve slim");
            assert_eq!(img.to_rgba8().get_pixel(0, 0).0, px, "{key} image");
        }
        // Pack steve wins over alex (priority order unchanged: only the
        // winning key decides slim-ness) -> wide, steve image.
        let mut map: HashMap<String, DynamicImage> = HashMap::new();
        map.insert(
            "entity/player/wide/alex.png".to_string(),
            solid([10, 0, 0, 255]),
        );
        map.insert(
            "entity/player/wide/steve.png".to_string(),
            solid([0, 0, 99, 255]),
        );
        let (img, slim) = resolve_player_skin_image_from(&map, None).expect("steve wins");
        assert!(!slim, "winning wide steve key must resolve wide");
        assert_eq!(img.to_rgba8().get_pixel(0, 0).0, [0, 0, 99, 255]);
        // Zero-size slim alex is skipped; with no file either, resolution is
        // None (the caller then feeds the procedural wide fallback).
        let mut map: HashMap<String, DynamicImage> = HashMap::new();
        map.insert(
            "entity/player/slim/alex.png".to_string(),
            DynamicImage::ImageRgba8(ImageBuffer::from_pixel(0, 0, Rgba([1, 1, 1, 255]))),
        );
        assert!(resolve_player_skin_image_from(&map, None).is_none());
    }

    #[test]
    fn resolve_player_skin_file_reads_slim_flag_next_to_skin_png() {
        // Temp-dir pattern from the resourcepack tests (no tempfile dep).
        struct Tmp(std::path::PathBuf);
        impl Tmp {
            fn new(name: &str) -> Self {
                let path = std::env::temp_dir()
                    .join(format!("voxel-skinres-{}-{name}", std::process::id()));
                let _ = std::fs::remove_dir_all(&path);
                std::fs::create_dir_all(&path).expect("create temp dir");
                Self(path)
            }
        }
        impl Drop for Tmp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let tmp = Tmp::new("flag");
        let dir = tmp.0.join("resourcepacks");
        std::fs::create_dir_all(&dir).expect("create resourcepacks dir");
        let skin_path = dir.join("skin.png");
        DynamicImage::ImageRgba8(ImageBuffer::from_pixel(4, 4, Rgba([7, 7, 7, 255])))
            .save(&skin_path)
            .expect("save skin.png");
        let empty: HashMap<String, DynamicImage> = HashMap::new();
        // No flag next to the found skin.png -> wide.
        let (img, slim) = resolve_player_skin_image_from(&empty, Some(&skin_path))
            .expect("loose skin.png resolves");
        assert!(!slim, "missing skin-model.txt must be wide");
        assert_eq!(img.to_rgba8().get_pixel(0, 0).0, [7, 7, 7, 255]);
        // Flag slim -> slim; wide/garbled -> wide; case/whitespace tolerated.
        for (content, expected) in [
            ("slim", true),
            ("wide", false),
            ("garbage", false),
            (" Slim\n", true),
        ] {
            std::fs::write(dir.join("skin-model.txt"), content).expect("write flag");
            let (_img, slim) = resolve_player_skin_image_from(&empty, Some(&skin_path))
                .expect("loose skin.png resolves");
            assert_eq!(slim, expected, "flag {content:?}");
        }
        // A pack skin still wins over the loose file (priority unchanged),
        // and its own key decides slim-ness (wide steve -> wide here).
        std::fs::write(dir.join("skin-model.txt"), "slim").expect("write flag");
        let mut map: HashMap<String, DynamicImage> = HashMap::new();
        map.insert(
            "entity/player/wide/steve.png".to_string(),
            DynamicImage::ImageRgba8(ImageBuffer::from_pixel(4, 4, Rgba([1, 2, 3, 255]))),
        );
        let (img, slim) = resolve_player_skin_image_from(&map, Some(&skin_path))
            .expect("pack skin wins");
        assert!(!slim, "winning pack steve key must resolve wide");
        assert_eq!(img.to_rgba8().get_pixel(0, 0).0, [1, 2, 3, 255]);
    }

    #[test]
    fn spawn_is_on_grass_with_clear_air_above_head() {
        let mut world = World::new(DEFAULT_SEED);
        world.ensure_area(0, 0, 2);

        let spawn = spawn_position(&world);
        let feet = [
            spawn[0].floor() as i32,
            spawn[1].floor() as i32,
            spawn[2].floor() as i32,
        ];
        assert_eq!(spawn[1], feet[1] as f32, "feet rest on a block boundary");

        let under_feet = world.get_block(feet[0], feet[1] - 1, feet[2]);
        assert_ne!(under_feet, Block::Leaves);
        assert_ne!(under_feet, Block::Log);
        // Beta.6.12 (jar-faithful fields): seed 1337's spawn search
        // lands on a badlands column â€” any dry-land top is a valid
        // spawn surface (vanilla does not require grass).
        assert!(
            matches!(
                under_feet,
                Block::Grass
                    | Block::RedSand
                    | Block::Sand
                    | Block::SnowyGrass
                    | Block::CoarseDirt
                    | Block::Podzol
                    | Block::Mycelium
                    | Block::Mud
                    | Block::Terracotta
                    | Block::Stone
            ),
            "spawn must rest on dry land, got {under_feet:?}"
        );

        // The player's own cells are clear, and there are at least two
        // cells of air above the head (head top is at feet + 1.8).
        assert_eq!(world.get_block(feet[0], feet[1], feet[2]), Block::Air);
        assert_eq!(world.get_block(feet[0], feet[1] + 1, feet[2]), Block::Air);
        assert_eq!(world.get_block(feet[0], feet[1] + 2, feet[2]), Block::Air);
        assert_eq!(world.get_block(feet[0], feet[1] + 3, feet[2]), Block::Air);

        // The whole 3x3 footprint is clear air for feet..=feet+3, so no
        // trunk/leaf block sits immediately beside the spawn either.
        for dx in -1..=1_i32 {
            for dz in -1..=1_i32 {
                for dy in 0..=3_i32 {
                    assert_eq!(
                        world.get_block(feet[0] + dx, feet[1] + dy, feet[2] + dz),
                        Block::Air,
                        "3x3 airspace must be clear at dx={dx} dz={dz} dy={dy}"
                    );
                }
            }
        }
    }

    #[test]
    fn panorama_eye_orbits_spawn_at_radius_14_and_height_6() {
        let spawn = [8.5, 40.0, 8.5];
        for yaw in [0.0_f32, 0.7, 1.9, 4.2] {
            let eye = panorama_eye(spawn, yaw);
            assert!((eye[1] - (spawn[1] + 6.0)).abs() < 1e-6, "eye={eye:?} yaw={yaw}");
            let dx = eye[0] - spawn[0];
            let dz = eye[2] - spawn[2];
            assert!(
                ((dx * dx + dz * dz).sqrt() - 14.0).abs() < 1e-4,
                "eye={eye:?} yaw={yaw} radius={}",
                (dx * dx + dz * dz).sqrt()
            );
        }
        // The full panorama matrix stays finite for a sane aspect/fov.
        let m = panorama_view_proj(spawn, 0.7, 16.0 / 9.0, 70.0);
        assert!(m.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn panorama_gate_requires_chunks_mesh_and_a_presented_frame() {
        // The bug this guards: `meshed >= required` at 0/0 dismissed
        // the splash before the panorama worker enumerated anything.
        assert!(!panorama_meshing_complete(0, 0, true));
        assert!(!panorama_meshing_complete(0, 0, false));
        // Meshed but never presented behind the splash: still held.
        assert!(!panorama_meshing_complete(169, 169, false));
        // Partially meshed: held even if a frame was presented.
        assert!(!panorama_meshing_complete(169, 168, true));
        // All three conditions: the fade may start.
        assert!(panorama_meshing_complete(169, 169, true));
        assert!(panorama_meshing_complete(169, 200, true));
    }

    #[test]
    fn boot_fade_out_alpha_matches_vanilla_1000ms_ramp() {
        assert_eq!(BOOT_FADE_OUT_MS, 1000);
        assert!((boot_fade_out_alpha(0) - 1.0).abs() < 1e-6);
        assert!((boot_fade_out_alpha(250) - 0.75).abs() < 1e-6);
        assert!((boot_fade_out_alpha(500) - 0.5).abs() < 1e-6);
        assert!((boot_fade_out_alpha(999) - 0.001).abs() < 1e-6);
        assert_eq!(boot_fade_out_alpha(1000), 0.0);
        assert_eq!(boot_fade_out_alpha(60_000), 0.0);
    }

    #[test]
    fn respawn_if_fallen_resets_below_void_threshold_only() {
        let mut world = World::new(DEFAULT_SEED);
        world.ensure_area(0, 0, 2);
        let spawn = spawn_position(&world);

        let mut player = Player::new([spawn[0], -11.0, spawn[2]]);
        player.vel = [1.0, -5.0, 2.0];
        player.flying = true;
        respawn_if_fallen(&mut player, &world);
        assert_eq!(player.pos, spawn);
        assert_eq!(player.vel, [0.0, 0.0, 0.0]);
        assert!(!player.flying);

        // Above the threshold the player is untouched.
        let mut safe = Player::new([spawn[0], -5.0, spawn[2]]);
        safe.vel = [0.0, -1.0, 0.0];
        safe.flying = true;
        respawn_if_fallen(&mut safe, &world);
        assert_eq!(safe.pos, [spawn[0], -5.0, spawn[2]]);
        assert_eq!(safe.vel, [0.0, -1.0, 0.0]);
        assert!(safe.flying);
    }

    #[test]
    fn debug_fps_average_and_time_label() {
        // fps_average(frames, window_secs): plain rate, zero-safe.
        assert_eq!(fps_average(60, 1.0), 60.0);
        assert_eq!(fps_average(30, 0.5), 60.0);
        assert_eq!(fps_average(0, 0.5), 0.0);
        assert_eq!(fps_average(60, 0.0), 0.0);
        assert_eq!(fps_average(60, -1.0), 0.0);
        // Tick 0 is sunrise in this game (`daylight_at` phase 0 rises
        // through 0 at t=0): 06:00. 6000=noon, 12000=sunset, 18000=midnight.
        assert_eq!(debug_time_label(0), "06:00");
        assert_eq!(debug_time_label(1000), "07:00");
        assert_eq!(debug_time_label(6000), "12:00");
        assert_eq!(debug_time_label(12000), "18:00");
        assert_eq!(debug_time_label(18000), "00:00");
        assert_eq!(debug_time_label(25000), "07:00");
    }

    #[test]
    fn daylight_at_noon_is_bright_and_midnight_is_dim() {
        assert!(daylight_at(6000) >= 0.9, "noon = {}", daylight_at(6000));
        assert!(daylight_at(18000) <= 0.3, "midnight = {}", daylight_at(18000));
        assert!((daylight_at(6000) - 1.0).abs() < 1e-6);
        assert!((daylight_at(18000) - 0.18).abs() < 1e-6);
    }

    #[test]
    fn daylight_at_descends_monotonically_from_noon_to_midnight() {
        let mut prev = daylight_at(6000);
        for t in (6100..=18000).step_by(100) {
            let cur = daylight_at(t);
            assert!(cur <= prev + 1e-6, "t={t}: {cur} > previous {prev}");
            assert!((0.18..=1.0).contains(&cur), "t={t}: {cur} out of range");
            prev = cur;
        }
    }

    #[test]
    fn daylight_at_wraps_the_day() {
        assert_eq!(daylight_at(24000), daylight_at(0));
        assert_eq!(daylight_at(30000), daylight_at(6000));
        let sky_noon = sky_color_at(daylight_at(6000));
        let sky_midnight = sky_color_at(daylight_at(18000));
        assert_eq!(sky_noon, [0.45, 0.65, 0.95, 1.0]);
        assert_eq!(sky_midnight, [0.02, 0.03, 0.08, 1.0]);
    }

    #[test]
    fn brightness_above_one_reaches_renderer_value_above_one_at_noon() {
        // Noon daylight is 1.0; with the Video brightness multiplier
        // (>1.0) the value handed to the renderer must stay >1.0 (the
        // old 0.0..=1.0 clamp in `set_daylight` silently capped it).
        let noon = daylight_at(6000);
        assert!((noon - 1.0).abs() < 1e-6);
        let brightened = render::effective_daylight(noon, 1.5);
        assert!(brightened > 1.0, "expected >1.0 at noon, got {brightened}");
        assert!((brightened - 1.5).abs() < 1e-6);
        assert_eq!(render::effective_daylight(noon, 2.0), 2.0);
        // Default multiplier unchanged, ceiling still applies.
        assert_eq!(render::effective_daylight(noon, 1.0), 1.0);
        assert_eq!(render::effective_daylight(noon, 3.0), 2.0);
    }

    #[test]
    fn frame_fog_dry_air_scales_with_render_distance() {
        let sky = [0.45, 0.65, 0.95, 1.0];
        let (color, near, far) = frame_fog(false, sky, 5);
        assert_eq!(color, sky, "dry fog colour is the frame sky colour");
        assert!((near - 5.0 * 16.0 * 0.55).abs() < 1e-6, "near={near}");
        assert!((far - 5.0 * 16.0 * 0.95).abs() < 1e-6, "far={far}");
        assert!(far > near);
        // Wider render distance pushes both edges out proportionally.
        let (_, near8, far8) = frame_fog(false, sky, 8);
        assert!((near8 - 8.0 * 16.0 * 0.55).abs() < 1e-6);
        assert!((far8 - 8.0 * 16.0 * 0.95).abs() < 1e-6);
    }

    #[test]
    fn frame_fog_underwater_is_dense_and_short() {
        let sky = [0.45, 0.65, 0.95, 1.0];
        let (color, near, far) = frame_fog(true, sky, 5);
        assert_eq!(color, UNDERWATER_FOG_COLOR);
        assert_eq!(near, 1.0);
        assert_eq!(far, 14.0);
    }

    #[test]
    fn ore_break_xp_table_requires_the_right_pickaxe() {
        // v0.27 jar audit: iron/copper/gold give 0 on break (smelt-only);
        // wooden pick is below harvest tier for iron+ ores (no drops, no xp).
        let pick = Some(Item::IronPickaxe);
        for (block, xp) in [
            (Block::CoalOre, 1),
            (Block::IronOre, 0),
            (Block::CopperOre, 0),
            (Block::GoldOre, 0),
            (Block::RedstoneOre, 2),
            (Block::LapisOre, 2),
            (Block::DiamondOre, 4),
            (Block::EmeraldOre, 4),
        ] {
            assert_eq!(ore_break_xp(block, pick), xp, "{block:?} with iron pickaxe");
            assert_eq!(ore_break_xp(block, None), 0, "{block:?} bare hand");
        }
        assert_eq!(ore_break_xp(Block::DiamondOre, Some(Item::WoodenPickaxe)), 0);
        assert_eq!(ore_break_xp(Block::IronOre, Some(Item::WoodenPickaxe)), 0);
        // Non-ores never grant XP, whatever the tool.
        assert_eq!(ore_break_xp(Block::Stone, pick), 0);
        assert_eq!(ore_break_xp(Block::Dirt, None), 0);
    }

    #[test]
    fn creeper_fuses_and_explodes_at_close_range() {
        let w = item_floor_world();
        let mut mobs = vec![mob_of(EntityKind::Creeper, [8.5, 11.0, 8.5])];
        let mut rng = 1u64;
        let mut arrows = Vec::new();
        let mut events = MobEvents::default();
        for _ in 0..40 {
            events = update_mobs(
                &w,
                &mut mobs,
                [10.0, 11.0, 8.5], true,
                false,
                0.05,
                &mut rng,
                &mut arrows,
                true);
            if !events.explosions.is_empty() {
                break;
            }
        }
        assert_eq!(events.explosions.len(), 1, "fuse must blow at close range");
        assert_eq!(events.explosions[0].1, EntityKind::Creeper);
    }

    #[test]
    fn skeleton_looses_arrows_at_range() {
        let w = item_floor_world();
        let mut mobs = vec![mob_of(EntityKind::Skeleton, [8.5, 11.0, 8.5])];
        let mut rng = 1u64;
        let mut arrows: Vec<Arrow> = Vec::new();
        update_mobs(
            &w,
            &mut mobs,
            [16.5, 11.0, 8.5], true,
            false,
            0.05,
            &mut rng,
            &mut arrows,
            false);
        assert_eq!(arrows.len(), 1, "skeleton must loose an arrow");
        assert!(!arrows[0].from_player);
        assert!(arrows[0].vel[0] > 0.5, "arrow flies toward the player");
    }

    #[test]
    fn player_arrow_damages_and_kills_mobs() {
        let w = item_floor_world();
        let mut mobs = vec![mob_of(EntityKind::Pig, [10.5, 11.0, 8.5])];
        let mut arrows = vec![Arrow {
            pos: [8.5, 11.5, 8.5],
            vel: [3.0, 0.0, 0.0],
            from_player: true,
            stuck: false,
            age: 0.0,
            base_damage: 2.0,
            effect: 0,
        }];
        let mut hits = Vec::new();
        let mut deaths = Vec::new();
        for _ in 0..4 {
            deaths = step_arrows(&w, &mut arrows, &mut mobs, [0.0, 0.0, 0.0], &mut hits, &mut Vec::new());
            if !deaths.is_empty() || arrows[0].stuck {
                break;
            }
        }
        assert!(arrows[0].stuck, "arrow must stick in the pig");
        assert_eq!(mobs[0].health, 4.0, "6 damage from a player arrow");
        assert!(deaths.is_empty());
        // Second arrow finishes it (invulnerability window lapses
        // between real shots; the fixture calls step_arrows directly).
        mobs[0].health = 5.0;
        mobs[0].invuln_time = 0.0;
        arrows[0] = Arrow {
            pos: [8.5, 11.5, 8.5],
            vel: [3.0, 0.0, 0.0],
            from_player: true,
            stuck: false,
            age: 0.0,
            base_damage: 2.0,
            effect: 0,
        };
        deaths = step_arrows(&w, &mut arrows, &mut mobs, [0.0, 0.0, 0.0], &mut hits, &mut Vec::new());
        assert_eq!(deaths, vec![0], "lethal arrow records the death index");
        assert!(mobs[0].death_timer > 0.0);
    }

    #[test]
    fn mob_drops_match_species_tables() {
        for roll in [0u64, 1, 7, 12345, u64::MAX] {
            let zombie = mob_drops(EntityKind::Zombie, roll);
            assert!(zombie.iter().all(|(i, c)| *i == Item::RottenFlesh && *c <= 2));
            let skel = mob_drops(EntityKind::Skeleton, roll);
            assert!(skel
                .iter()
                .all(|(i, c)| matches!(i, Item::Bone | Item::Arrow) && *c <= 2));
            let pig = mob_drops(EntityKind::Pig, roll);
            assert_eq!(pig.len(), 1);
            assert_eq!(pig[0].0, Item::RawPorkchop);
            assert!((1..=3).contains(&pig[0].1));
            let sheep = mob_drops(EntityKind::Sheep, roll);
            assert!(sheep
                .iter()
                .any(|(i, c)| *i == Item::Block(Block::WhiteWool) && *c == 1));
            assert!(EntityKind::Zombie.is_hostile() && EntityKind::Skeleton.is_hostile());
            assert!(!EntityKind::Pig.is_hostile());
        }
        assert_eq!(mob_xp(EntityKind::Zombie, 0), 5);
        assert_eq!(mob_xp(EntityKind::Skeleton, 999), 5);
    }

    #[test]
    fn mob_xp_is_species_weighted_and_bounded() {
        assert_eq!(mob_xp(EntityKind::Chicken, 0), 1);
        assert_eq!(mob_xp(EntityKind::Chicken, u64::MAX), 1);
        for kind in [EntityKind::Pig, EntityKind::Cow, EntityKind::Sheep] {
            let mut seen = [false; 4];
            for roll in 0..12u64 {
                let xp = mob_xp(kind, roll);
                assert!((1..=3).contains(&xp), "{kind:?} roll {roll} -> {xp}");
                seen[xp as usize] = true;
            }
            assert!(seen[1] && seen[2] && seen[3], "{kind:?} must span 1..=3");
        }
    }

    #[test]
    fn toast_visible_only_for_recent_successful_save() {
        let now = Instant::now();
        // Never saved / cleared on load: no toast (loading completion
        // only advances the autosave clock, never this timestamp).
        assert!(!toast_visible(None, now));
        // Just saved, and just inside the 2 s window: visible.
        assert!(toast_visible(Some(now), now));
        assert!(toast_visible(
            Some(now - Duration::from_millis(1_500)),
            now
        ));
        // At/after the window, and future stamps: not visible.
        assert!(!toast_visible(
            Some(now - Duration::from_secs(2)),
            now
        ));
        assert!(!toast_visible(
            Some(now - Duration::from_secs(3)),
            now
        ));
        assert!(!toast_visible(
            Some(now + Duration::from_secs(1)),
            now
        ));
    }

    #[test]
    fn inventory_from_saved_filters_air_and_keeps_tool_durability() {
        let saved = |block: &str, count: u8, durability: Option<u16>| {
            Some(SavedStack {
                block: block.to_string(),
                count,
                durability,
            })
        };
        let inv = inventory_from_saved(&[
            // Hand-edited air stack: filtered to an empty slot, no ghost.
            saved("minecraft:air", 5, None),
            saved("minecraft:wooden_pickaxe", 1, Some(42)),
            saved("minecraft:stick", 3, None),
            saved("minecraft:crafting_table", 2, None),
            saved("minecraft:desconhecido", 1, None),
            None,
            // v0.6 content round-trips through the same canonical-name path.
            saved("minecraft:coal", 7, None),
            saved("minecraft:raw_iron", 3, None),
            saved("minecraft:raw_copper", 2, None),
            saved("minecraft:raw_gold", 1, None),
            saved("minecraft:redstone", 9, None),
            saved("minecraft:lapis_lazuli", 4, None),
            saved("minecraft:diamond", 2, None),
            saved("minecraft:emerald", 1, None),
            saved("minecraft:sandstone", 12, None),
            saved("minecraft:snow_block", 6, None),
            saved("minecraft:cactus", 5, None),
            saved("minecraft:deepslate", 8, None),
            saved("minecraft:coal_ore", 1, None),
            saved("minecraft:diamond_ore", 1, None),
            saved("minecraft:emerald_ore", 1, None),
        ]);
        assert_eq!(inv.slots[0], None, "air must not materialize a stack");
        assert_eq!(
            inv.slots[1],
            Some(ItemStack {
                item: Item::WoodenPickaxe,
                count: 1,
                durability: Some(42),
            })
        );
        assert_eq!(
            inv.slots[2],
            Some(ItemStack::new(Item::Stick, 3))
        );
        assert_eq!(
            inv.slots[3],
            Some(ItemStack::new(Item::Block(Block::CraftingTable), 2))
        );
        assert_eq!(inv.slots[4], None, "unknown names stay empty");
        assert_eq!(inv.slots[5], None);
        assert_eq!(inv.slots[6], Some(ItemStack::new(Item::Coal, 7)));
        assert_eq!(inv.slots[7], Some(ItemStack::new(Item::RawIron, 3)));
        assert_eq!(inv.slots[8], Some(ItemStack::new(Item::RawCopper, 2)));
        assert_eq!(inv.slots[9], Some(ItemStack::new(Item::RawGold, 1)));
        assert_eq!(inv.slots[10], Some(ItemStack::new(Item::Redstone, 9)));
        assert_eq!(inv.slots[11], Some(ItemStack::new(Item::Lapis, 4)));
        assert_eq!(inv.slots[12], Some(ItemStack::new(Item::Diamond, 2)));
        assert_eq!(inv.slots[13], Some(ItemStack::new(Item::Emerald, 1)));
        assert_eq!(
            inv.slots[14],
            Some(ItemStack::new(Item::Block(Block::Sandstone), 12))
        );
        assert_eq!(
            inv.slots[15],
            Some(ItemStack::new(Item::Block(Block::SnowyGrass), 6))
        );
        assert_eq!(
            inv.slots[16],
            Some(ItemStack::new(Item::Block(Block::Cactus), 5))
        );
        assert_eq!(
            inv.slots[17],
            Some(ItemStack::new(Item::Block(Block::Deepslate), 8))
        );
        assert_eq!(
            inv.slots[18],
            Some(ItemStack::new(Item::Block(Block::CoalOre), 1))
        );
        assert_eq!(
            inv.slots[19],
            Some(ItemStack::new(Item::Block(Block::DiamondOre), 1))
        );
        assert_eq!(
            inv.slots[20],
            Some(ItemStack::new(Item::Block(Block::EmeraldOre), 1))
        );
    }

    #[test]
    fn hud_tiles_derive_from_inventory_slots_via_icon_tile() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Planks), 16), 0);
        assert_eq!(inv.add_item(Item::Apple, 2), 0);
        let tiles = hud_tiles(&inv);
        assert_eq!(tiles[0], Some(Item::Block(Block::Planks).icon_tile()));
        assert_eq!(tiles[1], Some(Item::Apple.icon_tile()));
        assert!(tiles[2..].iter().all(|tile| tile.is_none()));
    }

    #[test]
    fn quarantine_chunks_if_meta_invalid_renames_only_when_invalid() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "voxel-quarantine-test-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create temp root");

        // Invalid meta + chunk .bin files: chunks/ is renamed aside.
        let bad = root.join("badworld");
        std::fs::create_dir_all(bad.join("chunks")).expect("create bad chunks");
        std::fs::write(bad.join("chunks").join("0_0.bin"), b"chunk").expect("write bin");
        std::fs::write(bad.join("chunks").join("1_2.bin"), b"chunk").expect("write bin");
        assert!(quarantine_chunks_if_meta_invalid(&bad, false));
        assert!(
            bad.join("chunks-corrupt-backup").join("0_0.bin").is_file(),
            "quarantined chunk must be preserved in the backup"
        );
        assert!(
            chunk_file_names(&bad).is_empty(),
            "no .bin may remain loadable in chunks/ after quarantine"
        );

        // Valid meta: untouched even with chunk .bin files present.
        let good = root.join("goodworld");
        std::fs::create_dir_all(good.join("chunks")).expect("create good chunks");
        std::fs::write(good.join("chunks").join("0_0.bin"), b"chunk").expect("write bin");
        assert!(!quarantine_chunks_if_meta_invalid(&good, true));
        assert!(good.join("chunks").join("0_0.bin").is_file());
        assert!(!good.join("chunks-corrupt-backup").exists());

        // Backup name already taken: falls back to the -2 suffix.
        let again = root.join("againworld");
        std::fs::create_dir_all(again.join("chunks")).expect("create again chunks");
        std::fs::create_dir_all(again.join("chunks-corrupt-backup"))
            .expect("create existing backup");
        std::fs::write(again.join("chunks").join("0_0.bin"), b"chunk").expect("write bin");
        assert!(quarantine_chunks_if_meta_invalid(&again, false));
        assert!(again.join("chunks-corrupt-backup-2").join("0_0.bin").is_file());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_options_sensitivity_rad_per_pixel_migrates_to_multiplier() {
        // Legacy file: sensitivity stored as rad/px (0.0025 = 1.0x), and
        // every newer field missing (serde defaults fill them in).
        let legacy = r#"{"fov":80,"render_distance":6,"sensitivity":0.0025}"#;
        let options = parse_options_text(legacy).expect("legacy options must parse");
        assert_eq!(options.fov, 80);
        assert_eq!(options.render_distance, 6);
        assert!(
            (options.sensitivity - 1.0).abs() < 1e-6,
            "0.0025 rad/px must migrate to multiplier 1.0, got {}",
            options.sensitivity
        );
        assert!(options.vsync, "missing vsync defaults to true");
        assert!(!options.fullscreen, "missing fullscreen defaults to false");
        assert_eq!(options.lang, menu::Lang::Pt);

        // A current-format multiplier passes through (clamped), untouched.
        let current = parse_options_text(r#"{"sensitivity":1.5}"#).expect("current parses");
        assert!((current.sensitivity - 1.5).abs() < 1e-6);
    }

    #[test]
    fn unique_world_slug_suffixes_on_collision_and_slugifies_display_names() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "voxel-slug-test-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create temp root");

        // Spaces and punctuation slugify; accents become separators.
        assert_eq!(unique_world_slug("Meu Mundo!", &root), "meu-mundo");
        assert_eq!(slug_base("AÃ§Ã£o e Aventura"), "a-o-e-aventura");

        // Collisions get -2, -3, ... suffixes.
        std::fs::create_dir_all(root.join("meu-mundo")).expect("create taken slug");
        assert_eq!(unique_world_slug("Meu Mundo!", &root), "meu-mundo-2");
        std::fs::create_dir_all(root.join("meu-mundo-2")).expect("create taken slug 2");
        assert_eq!(unique_world_slug("Meu Mundo!", &root), "meu-mundo-3");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn difficulty_canonical_roundtrips_and_falls_back_to_normal() {
        assert_eq!(difficulty_from_canonical("peaceful"), Difficulty::Peaceful);
        assert_eq!(difficulty_from_canonical("easy"), Difficulty::Easy);
        assert_eq!(difficulty_from_canonical("normal"), Difficulty::Normal);
        assert_eq!(difficulty_from_canonical("hard"), Difficulty::Hard);
        assert_eq!(difficulty_from_canonical("bogus"), Difficulty::Normal);
        assert_eq!(canonical_difficulty("HARD"), "hard");
        assert_eq!(canonical_difficulty(""), "normal");
    }

    #[test]
    fn try_eat_consumes_one_apple_and_applies_food_and_saturation() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Apple, 3), 0);
        let mut survival = Survival::new();
        survival.food = 18;
        survival.saturation = 10.0;
        assert!(try_eat(&mut inv, &mut survival));
        // Exactly one apple consumed from the selected slot.
        assert_eq!(inv.selected_stack(), Some(ItemStack::new(Item::Apple, 2)));
        // food = min(20, 18 + 4); saturation = min(food, 10 + 2.4).
        assert_eq!(survival.food, 20);
        assert!((survival.saturation - 12.4).abs() < 1e-6);

        // Saturation caps at the new food level.
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Apple, 1), 0);
        let mut survival = Survival::new();
        survival.food = 19;
        survival.saturation = 18.0;
        assert!(try_eat(&mut inv, &mut survival));
        assert_eq!(survival.food, 20);
        assert_eq!(survival.saturation, 20.0);
        assert_eq!(inv.selected_stack(), None);
    }

    #[test]
    fn try_eat_refuses_full_hunger_or_non_apple_without_consuming() {
        // Full hunger: no consume, no stat change.
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Apple, 3), 0);
        let mut survival = Survival::new(); // food 20, saturation 5
        assert!(!try_eat(&mut inv, &mut survival));
        assert_eq!(inv.selected_stack(), Some(ItemStack::new(Item::Apple, 3)));
        assert_eq!(survival.food, 20);
        assert_eq!(survival.saturation, 5.0);

        // Selected slot holds a block, not an apple: nothing consumed.
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 2), 0);
        let mut survival = Survival::new();
        survival.food = 10;
        survival.saturation = 1.0;
        assert!(!try_eat(&mut inv, &mut survival));
        assert_eq!(inv.count_of(Item::Block(Block::Dirt)), 2);
        assert_eq!(survival.food, 10);
        assert_eq!(survival.saturation, 1.0);

        // Empty selected slot: nothing to eat.
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Apple, 1), 0);
        inv.set_selected(4);
        assert!(!try_eat(&mut inv, &mut survival));
        assert_eq!(inv.count_of(Item::Apple), 1);
    }

    #[test]
    fn roll_leaves_apple_is_deterministic_and_advances_state() {
        let seed = 0x243f_6a88_85a3_08d3;
        let mut a = seed;
        let mut b = seed;
        let seq_a: Vec<bool> = (0..64).map(|_| roll_leaves_apple(&mut a)).collect();
        let seq_b: Vec<bool> = (0..64).map(|_| roll_leaves_apple(&mut b)).collect();
        assert_eq!(seq_a, seq_b, "same seed must roll the same sequence");
        assert_ne!(a, seed, "state must advance");
        assert_eq!(a, b);

        // Zero state is reseeded, not stuck: still deterministic per seed.
        let mut z1 = 0u64;
        let mut z2 = 0u64;
        assert_eq!(roll_leaves_apple(&mut z1), roll_leaves_apple(&mut z2));
        assert_ne!(z1, 0);

        // ~0.5% over a long deterministic run (expected ~100 per 20k):
        // catches an always/never roll while staying seed-stable.
        let mut state = 1u64;
        let hits = (0..20_000).filter(|_| roll_leaves_apple(&mut state)).count();
        assert!(
            (1..=400).contains(&hits),
            "20k rolls from seed 1 should hit a few apples, got {hits}"
        );
    }

    #[test]
    fn effective_break_seconds_tool_divisors_and_speeds() {
        let hand = None;
        // Blocks needing no specific tool: divisor 30 even by hand.
        assert_eq!(effective_break_seconds(Block::Dirt, hand), Some(0.75));
        assert_eq!(effective_break_seconds(Block::Log, hand), Some(3.0));
        assert_eq!(
            effective_break_seconds(Block::CraftingTable, hand),
            Some(3.75)
        );
        // Stone/Cobblestone by hand: divisor 100, speed 1.
        assert_eq!(effective_break_seconds(Block::Stone, hand), Some(7.5));
        assert_eq!(effective_break_seconds(Block::Cobblestone, hand), Some(10.0));
        // Correct pickaxes: divisor 30 with tool speed.
        assert_eq!(
            effective_break_seconds(Block::Stone, Some(Item::WoodenPickaxe)),
            Some(1.15) // ceil(1.5*30/2)=23 ticks
        );
        assert_eq!(
            effective_break_seconds(Block::Cobblestone, Some(Item::StonePickaxe)),
            Some(0.75) // ceil(2*30/4)=15 ticks
        );
        // Correct axes on wood: divisor 30 with tool speed.
        assert_eq!(
            effective_break_seconds(Block::Log, Some(Item::StoneAxe)),
            Some(0.75)
        );
        assert_eq!(
            effective_break_seconds(Block::Planks, Some(Item::WoodenAxe)),
            Some(1.5)
        );
        // Wrong tool on stone: divisor 100, speed 1 (axe speed does not
        // apply to stone).
        assert_eq!(
            effective_break_seconds(Block::Stone, Some(Item::StoneAxe)),
            Some(7.5)
        );
        // Wrong tool on a no-tool-needed block: divisor 30, speed 1.
        assert_eq!(
            effective_break_seconds(Block::Log, Some(Item::WoodenPickaxe)),
            Some(3.0)
        );
        // Unbreakable / non-breakable blocks have no time.
        for block in [Block::Air, Block::Water, Block::Bedrock] {
            assert_eq!(effective_break_seconds(block, hand), None, "{block:?}");
        }
    }

    // Re-pinned to vanilla `AbstractContainerMenu` semantics (was: RMB
    // picked exactly 1, RMB topped a same-item stack up to 64, LMB always
    // swapped): RMB picks CEIL(n/2) and places exactly 1, LMB merges a
    // same-item stack instead of swapping.
    #[test]
    fn cursor_clicks_match_vanilla_pickup_semantics() {
        let dirt = |count: u8| Some(ItemStack::new(Item::Block(Block::Dirt), count));
        let stone = |count: u8| Some(ItemStack::new(Item::Block(Block::Stone), count));

        // Left: empty cursor picks up the whole stack.
        let mut cursor = None;
        let mut target = dirt(5);
        cursor_left_click(&mut cursor, &mut target);
        assert_eq!(cursor, dirt(5));
        assert_eq!(target, None);
        // Left: same item merges up to 64 instead of swapping.
        let mut cursor = dirt(10);
        let mut target = dirt(60);
        cursor_left_click(&mut cursor, &mut target);
        assert_eq!(target, dirt(64));
        assert_eq!(cursor, dirt(6));
        // Left: different item swaps with the occupied target.
        let mut cursor = dirt(5);
        let mut target = stone(2);
        cursor_left_click(&mut cursor, &mut target);
        assert_eq!(cursor, stone(2));
        assert_eq!(target, dirt(5));
        // Left: a durability-carrying stack never merges, it swaps.
        let worn = Some(ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        });
        let fresh = Some(ItemStack::new(Item::StonePickaxe, 1));
        let mut cursor = worn;
        let mut target = fresh;
        cursor_left_click(&mut cursor, &mut target);
        assert_eq!(cursor, fresh);
        assert_eq!(target, worn);

        // Right: empty cursor picks up CEIL(n/2): 5 -> 3 held / 2 left.
        let mut cursor = None;
        let mut target = dirt(5);
        cursor_right_click(&mut cursor, &mut target);
        assert_eq!(cursor, dirt(3));
        assert_eq!(target, dirt(2));
        // Right: even counts split evenly, 4 -> 2 / 2.
        let mut cursor = None;
        let mut target = dirt(4);
        cursor_right_click(&mut cursor, &mut target);
        assert_eq!(cursor, dirt(2));
        assert_eq!(target, dirt(2));
        // Right: a single unit moves whole.
        let mut cursor = None;
        let mut target = dirt(1);
        cursor_right_click(&mut cursor, &mut target);
        assert_eq!(cursor, dirt(1));
        assert_eq!(target, None);
        // Right: full cursor places exactly 1 into an empty target.
        let mut cursor = dirt(10);
        let mut empty = None;
        cursor_right_click(&mut cursor, &mut empty);
        assert_eq!(empty, dirt(1));
        assert_eq!(cursor, dirt(9));
        // Right: same item places exactly 1 (no top-up to 64).
        let mut cursor = dirt(10);
        let mut target = dirt(60);
        cursor_right_click(&mut cursor, &mut target);
        assert_eq!(target, dirt(61));
        assert_eq!(cursor, dirt(9));
        // Right: a full same-item target stays a no-op.
        let mut cursor = dirt(10);
        let mut target = dirt(64);
        cursor_right_click(&mut cursor, &mut target);
        assert_eq!(target, dirt(64));
        assert_eq!(cursor, dirt(10));
        // Right: a tool never merges into a same-tool stack.
        let mut cursor = Some(ItemStack::new(Item::WoodenPickaxe, 1));
        let mut target = Some(ItemStack::new(Item::WoodenPickaxe, 1));
        cursor_right_click(&mut cursor, &mut target);
        assert!(target.unwrap().count == 1 && cursor.unwrap().count == 1);
        // Right: different items do not merge or swap.
        let mut cursor = dirt(3);
        let mut target = stone(3);
        cursor_right_click(&mut cursor, &mut target);
        assert_eq!(cursor, dirt(3));
        assert_eq!(target, stone(3));
    }

    #[test]
    fn inventory_slot_click_is_vanilla_pickup_on_every_slot() {
        let dirt = |count: u8| Some(ItemStack::new(Item::Block(Block::Dirt), count));
        let stone = |count: u8| Some(ItemStack::new(Item::Block(Block::Stone), count));
        // Empty cursor + LMB on a hotbar slot: picks the stack up
        // (vanilla; regression v0.35.1 â€” the old select-only affordance
        // made LMB never grab a hotbar item).
        let mut cursor = None;
        let mut target = dirt(5);
        inventory_slot_click(3, SlotButton::Left, &mut cursor, &mut target);
        assert_eq!(cursor, dirt(5));
        assert_eq!(target, None);
        // Empty cursor + LMB outside the hotbar: same pickup.
        let mut cursor = None;
        let mut target = dirt(5);
        inventory_slot_click(20, SlotButton::Left, &mut cursor, &mut target);
        assert_eq!(cursor, dirt(5));
        assert_eq!(target, None);
        // Empty cursor + RMB on a hotbar slot: half-pick.
        let mut cursor = None;
        let mut target = dirt(5);
        inventory_slot_click(3, SlotButton::Right, &mut cursor, &mut target);
        assert_eq!(cursor, dirt(3));
        assert_eq!(target, dirt(2));
        // Held cursor + LMB on a hotbar slot: swaps.
        let mut cursor = dirt(1);
        let mut target = stone(2);
        inventory_slot_click(3, SlotButton::Left, &mut cursor, &mut target);
        assert_eq!(cursor, stone(2));
        assert_eq!(target, dirt(1));
    }

    #[test]
    fn hotbar_key_with_held_cursor_swaps_with_hotbar_slot() {
        let dirt = |count: u8| Some(ItemStack::new(Item::Block(Block::Dirt), count));
        let stone = |count: u8| Some(ItemStack::new(Item::Block(Block::Stone), count));
        let mut inv = Inventory::new();
        inv.slots[2] = stone(3);
        // Held stack swaps with the occupied hotbar slot.
        let mut cursor = dirt(5);
        swap_cursor_with_hotbar(&mut cursor, &mut inv, 2);
        assert_eq!(cursor, stone(3));
        assert_eq!(inv.slots[2], dirt(5));
        // Held stack moves into an empty hotbar slot.
        let mut cursor = dirt(5);
        swap_cursor_with_hotbar(&mut cursor, &mut inv, 4);
        assert_eq!(cursor, None);
        assert_eq!(inv.slots[4], dirt(5));
        // Out-of-range hotkey: no-op.
        let before = (cursor, inv.clone());
        swap_cursor_with_hotbar(&mut cursor, &mut inv, 9);
        assert_eq!((cursor, inv), before);
        // Digit mapping 1-9 -> 0-8, and non-digits map to nothing.
        assert_eq!(digit_hotkey(KeyCode::Digit1), Some(0));
        assert_eq!(digit_hotkey(KeyCode::Digit9), Some(8));
        assert_eq!(digit_hotkey(KeyCode::KeyQ), None);
        assert_eq!(digit_hotkey(KeyCode::Escape), None);
    }

    #[test]
    fn q_on_cursor_drops_one_unit_and_a_tool_whole() {
        let player = Player::new([8.5, 11.0, 8.5]); // yaw 0 = +Z, pitch 0
        // One unit leaves a multi-unit cursor stack per press.
        let mut cursor = Some(ItemStack::new(Item::Block(Block::Dirt), 5));
        let mut items: Vec<ItemEntity> = Vec::new();
        assert!(drop_cursor_item(&mut cursor, &player, &mut items));
        assert_eq!(cursor, Some(ItemStack::new(Item::Block(Block::Dirt), 4)));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].stack, ItemStack::new(Item::Block(Block::Dirt), 1));
        assert!(items[0].pos[2] > player.pos[2], "spawned ahead: {:?}", items[0]);
        assert!(items[0].vel[2] > 0.0 && items[0].vel[1] > 0.0);
        // A tool leaves whole with its durability and empties the cursor.
        let worn = ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        };
        let mut cursor = Some(worn);
        assert!(drop_cursor_item(&mut cursor, &player, &mut items));
        assert_eq!(cursor, None);
        assert_eq!(items[1].stack, worn);
        // Empty cursor: nothing drops.
        let mut cursor = None;
        assert!(!drop_cursor_item(&mut cursor, &player, &mut items));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn return_stack_to_inventory_keeps_leftover_when_full() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 36 * 64), 0);
        // Stackable leftover comes back as a partial stack.
        assert_eq!(
            return_stack_to_inventory(&mut inv, ItemStack::new(Item::Apple, 2)),
            Some(ItemStack::new(Item::Apple, 2))
        );
        // A worn tool keeps its exact durability in the leftover.
        let worn = ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        };
        assert_eq!(return_stack_to_inventory(&mut inv, worn), Some(worn));
        // With a free slot the worn tool lands intact.
        inv.slots[35] = None;
        assert_eq!(return_stack_to_inventory(&mut inv, worn), None);
        assert_eq!(inv.slots[35], Some(worn));
    }

    #[test]
    fn outside_press_throws_only_with_a_cursor_outside_the_panel() {
        use egui::{Id, LayerId, Order};
        // The panel is the egui menu window (non-background layer); the
        // dimmed backdrop is the background layer.
        let panel = LayerId::new(Order::Middle, Id::new("menu-window"));
        assert!(press_over_panel(Some(panel)));
        assert!(!press_over_panel(Some(LayerId::background())));
        assert!(!press_over_panel(None));
        // Only a press outside the panel with a carried stack drops.
        assert!(outside_press_throws(false, true));
        assert!(!outside_press_throws(true, true)); // inside: slot routing
        assert!(!outside_press_throws(false, false)); // nothing carried
        assert!(!outside_press_throws(true, false));
    }

    #[test]
    fn outside_click_throws_the_whole_carried_stack() {
        let player = Player::new([8.5, 11.0, 8.5]); // yaw 0 = +Z, pitch 0
        let mut items: Vec<ItemEntity> = Vec::new();
        let mut cursor = Some(ItemStack::new(Item::Block(Block::Dirt), 5));
        assert!(throw_cursor_stack(&mut cursor, &player, &mut items));
        assert_eq!(cursor, None, "the whole stack leaves the cursor");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].stack, ItemStack::new(Item::Block(Block::Dirt), 5));
        assert!(items[0].pos[2] > player.pos[2], "spawned ahead: {:?}", items[0]);
        // A worn tool leaves whole with its durability.
        let worn = ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        };
        let mut cursor = Some(worn);
        assert!(throw_cursor_stack(&mut cursor, &player, &mut items));
        assert_eq!(cursor, None);
        assert_eq!(items[1].stack, worn);
        // Empty cursor: nothing to throw.
        let mut cursor = None;
        assert!(!throw_cursor_stack(&mut cursor, &player, &mut items));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn closing_returns_the_cursor_stack_or_throws_the_overflow() {
        let player = Player::new([8.5, 11.0, 8.5]);
        let mut items: Vec<ItemEntity> = Vec::new();
        // Room in the inventory: the stack lands there, nothing is thrown.
        let mut inv = Inventory::new();
        let mut cursor = Some(ItemStack::new(Item::Block(Block::Dirt), 5));
        assert!(!return_cursor_or_throw(&mut inv, &mut cursor, &player, &mut items));
        assert_eq!(cursor, None);
        assert!(items.is_empty());
        assert_eq!(inv.slots[0], Some(ItemStack::new(Item::Block(Block::Dirt), 5)));
        // Full inventory: the overflow is thrown instead of staying hidden.
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 36 * 64), 0);
        let mut cursor = Some(ItemStack::new(Item::Apple, 2));
        assert!(return_cursor_or_throw(&mut inv, &mut cursor, &player, &mut items));
        assert_eq!(cursor, None);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].stack, ItemStack::new(Item::Apple, 2));
        // A worn tool needs an exact slot; with none free durability survives.
        let worn = ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        };
        let mut cursor = Some(worn);
        assert!(return_cursor_or_throw(&mut inv, &mut cursor, &player, &mut items));
        assert_eq!(cursor, None);
        assert_eq!(items[1].stack, worn);
        // Empty cursor: no-op.
        let mut cursor = None;
        assert!(!return_cursor_or_throw(&mut inv, &mut cursor, &player, &mut items));
        assert_eq!(items.len(), 2);
    }

    fn item_floor_world() -> World {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        for x in 0..16 {
            for y in 0..384 {
                for z in 0..16 {
                    assert!(w.set_block(x, y, z, Block::Air));
                }
            }
        }
        for x in 0..16 {
            for z in 0..16 {
                assert!(w.set_block(x, 10, z, Block::Stone));
            }
        }
        w
    }

    fn item_entity(item: Item, count: u8, pos: [f32; 3]) -> ItemEntity {
        ItemEntity {
            stack: ItemStack::new(item, count),
            pos,
            vel: [0.0, 0.0, 0.0],
            age: 0.0,
            on_ground: false,
            id: 0,
        }
    }

    #[test]
    fn item_entity_lands_on_top_solid_block_and_stays() {
        let w = item_floor_world();
        let mut e = item_entity(Item::Block(Block::Dirt), 1, [8.5, 15.0, 8.5]);
        for _ in 0..180 {
            step_item_entity(&w, &mut e, 1.0 / 60.0);
        }
        assert!(e.on_ground, "entity = {e:?}");
        assert!(
            (e.pos[1] - (11.0 + ITEM_REST_OFFSET)).abs() < 1e-4,
            "rest y = {}",
            e.pos[1]
        );
        assert_eq!(e.vel[1], 0.0);
        assert!(e.age > 0.0);
        for _ in 0..60 {
            step_item_entity(&w, &mut e, 1.0 / 60.0);
        }
        assert!(e.on_ground);
        assert!((e.pos[1] - (11.0 + ITEM_REST_OFFSET)).abs() < 1e-4);
    }

    #[test]
    fn item_entity_at_terminal_velocity_lands_on_one_thick_platform() {
        // Cleared world with a single 1-thick stone platform at y=20
        // (top face 21) over air/void â€” no floor beneath to catch a
        // tunneled entity.
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        for x in 0..16 {
            for y in 0..64 {
                for z in 0..16 {
                    assert!(w.set_block(x, y, z, Block::Air));
                }
            }
        }
        assert!(w.set_block(8, 20, 8, Block::Stone));
        // Terminal velocity at MAX_DT travels 2.0 blocks/step; from
        // y=29.2 the centre cells go 29,27,25,23,21,19 â€” skipping the
        // platform cell (20) entirely unless the landing scan sweeps
        // the cells between the previous and new centre.
        let mut e = item_entity(Item::Apple, 1, [8.5, 29.2, 8.5]);
        e.vel = [0.0, ITEM_TERMINAL_VELOCITY, 0.0];
        for _ in 0..20 {
            step_item_entity(&w, &mut e, MAX_DT);
        }
        assert!(e.on_ground, "entity must land on the platform: {e:?}");
        assert!(
            (e.pos[1] - (21.0 + ITEM_REST_OFFSET)).abs() < 1e-4,
            "rest y on platform top = {}",
            e.pos[1]
        );
        // And it is not void-despawned by the update pass.
        let mut items = vec![e];
        let mut inv = Inventory::new();
        update_item_entities(&w, &mut items, &mut inv, [0.5, 11.0, 0.5], MAX_DT);
        assert_eq!(items.len(), 1, "landed entity must survive update");
        assert!(items[0].on_ground);
    }

    #[test]
    fn item_entity_falls_when_support_block_removed() {
        let mut w = item_floor_world();
        let mut e = item_entity(Item::Apple, 1, [8.5, 11.0 + ITEM_REST_OFFSET, 8.5]);
        e.on_ground = true;
        assert!(w.set_block(8, 10, 8, Block::Air));
        for _ in 0..30 {
            step_item_entity(&w, &mut e, 1.0 / 60.0);
        }
        assert!(e.pos[1] < 11.0, "entity should fall through removed support: {e:?}");
        assert!(!e.on_ground);
    }

    #[test]
    fn q_drop_reduces_selected_stack_and_spawns_with_look_impulse() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 5), 0);
        let player = Player::new([8.5, 11.0, 8.5]); // yaw 0 = +Z, pitch 0
        let mut items: Vec<ItemEntity> = Vec::new();
        assert!(drop_selected_item(&mut inv, &player, &mut items));
        assert_eq!(
            inv.selected_stack(),
            Some(ItemStack::new(Item::Block(Block::Dirt), 4))
        );
        assert_eq!(items.len(), 1);
        let e = &items[0];
        assert_eq!(e.stack, ItemStack::new(Item::Block(Block::Dirt), 1));
        assert_eq!(e.age, 0.0);
        assert!(e.pos[2] > player.pos[2], "spawned ahead of player: {e:?}");
        assert!(e.vel[2] > 0.0, "impulse along +Z look: {e:?}");
        assert!(e.vel[1] > 0.0, "small upward toss: {e:?}");

        // Empty selected slot drops nothing.
        let mut empty = Inventory::new();
        let mut items2: Vec<ItemEntity> = Vec::new();
        assert!(!drop_selected_item(&mut empty, &player, &mut items2));
        assert!(items2.is_empty());
    }

    #[test]
    fn q_drop_tool_preserves_durability_and_empties_slot() {
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        });
        let player = Player::new([8.5, 11.0, 8.5]);
        let mut items: Vec<ItemEntity> = Vec::new();
        assert!(drop_selected_item(&mut inv, &player, &mut items));
        assert_eq!(inv.slots[0], None);
        assert_eq!(
            items[0].stack,
            ItemStack {
                item: Item::StonePickaxe,
                count: 1,
                durability: Some(17),
            }
        );
    }

    #[test]
    fn pickup_requires_min_age_and_radius() {
        let w = item_floor_world();
        let player_pos = [8.5, 11.0, 8.5];
        // Too young: age gate blocks pickup even at the player's feet.
        let mut inv = Inventory::new();
        let mut young = item_entity(Item::Apple, 1, [8.5, 11.0 + ITEM_REST_OFFSET, 8.5]);
        young.age = 0.49;
        young.on_ground = true;
        let mut items = vec![young];
        update_item_entities(&w, &mut items, &mut inv, player_pos, 0.0);
        assert_eq!(inv.count_of(Item::Apple), 0);
        assert_eq!(items.len(), 1);
        // Old enough: picked up.
        items[0].age = ITEM_PICKUP_MIN_AGE;
        update_item_entities(&w, &mut items, &mut inv, player_pos, 0.0);
        assert_eq!(inv.count_of(Item::Apple), 1);
        assert!(items.is_empty());

        // Out of radius: stays on the ground.
        let mut inv2 = Inventory::new();
        let mut far = item_entity(Item::Apple, 1, [13.5, 11.0 + ITEM_REST_OFFSET, 8.5]);
        far.age = 5.0;
        far.on_ground = true;
        let mut items2 = vec![far];
        update_item_entities(&w, &mut items2, &mut inv2, player_pos, 0.0);
        assert_eq!(inv2.count_of(Item::Apple), 0);
        assert_eq!(items2.len(), 1);
    }

    #[test]
    fn pickup_tops_existing_stack_to_64_and_leaves_remainder_when_full() {
        let w = item_floor_world();
        let player_pos = [8.5, 11.0, 8.5];
        // Full inventory except one partial dirt stack: pickup tops it up
        // to 64 and the remaining 6 stay on the ground (no duplication).
        let mut inv = Inventory::new();
        for slot in inv.slots.iter_mut() {
            *slot = Some(ItemStack::new(Item::Block(Block::Stone), 64));
        }
        inv.slots[0] = Some(ItemStack::new(Item::Block(Block::Dirt), 60));
        let mut e = item_entity(Item::Block(Block::Dirt), 10, [8.5, 11.0 + ITEM_REST_OFFSET, 8.5]);
        e.age = 1.0;
        e.on_ground = true;
        let mut items = vec![e];
        update_item_entities(&w, &mut items, &mut inv, player_pos, 0.0);
        assert_eq!(
            inv.slots[0],
            Some(ItemStack::new(Item::Block(Block::Dirt), 64))
        );
        assert_eq!(inv.count_of(Item::Block(Block::Dirt)), 64);
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].stack,
            ItemStack::new(Item::Block(Block::Dirt), 6),
            "remainder stays on the ground"
        );
    }

    #[test]
    fn pickup_uses_empty_slot_after_topping_existing() {
        let w = item_floor_world();
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemStack::new(Item::Block(Block::Dirt), 60));
        let mut e = item_entity(Item::Block(Block::Dirt), 10, [8.5, 11.0 + ITEM_REST_OFFSET, 8.5]);
        e.age = 1.0;
        e.on_ground = true;
        let mut items = vec![e];
        update_item_entities(&w, &mut items, &mut inv, [8.5, 11.0, 8.5], 0.0);
        assert_eq!(inv.slots[0], Some(ItemStack::new(Item::Block(Block::Dirt), 64)));
        assert_eq!(inv.slots[1], Some(ItemStack::new(Item::Block(Block::Dirt), 6)));
        assert!(items.is_empty());
    }

    #[test]
    fn item_entity_in_unloaded_chunk_holds_position() {
        let w = item_floor_world(); // only chunk (0, 0) loaded
        let mut e = item_entity(Item::Apple, 1, [80.5, 30.0, 80.5]);
        for _ in 0..60 {
            step_item_entity(&w, &mut e, 1.0 / 60.0);
        }
        assert_eq!(e.pos, [80.5, 30.0, 80.5], "unloaded column must not void-fall");
        assert!(e.age > 0.0, "age still advances toward despawn");
    }

    #[test]
    fn item_entity_below_void_despawns() {
        let w = item_floor_world();
        let mut e = item_entity(Item::Apple, 1, [8.5, -20.0, 8.5]);
        e.age = 1.0;
        let mut items = vec![e];
        let mut inv = Inventory::new();
        update_item_entities(&w, &mut items, &mut inv, [8.5, 11.0, 8.5], 1.0 / 60.0);
        assert!(items.is_empty(), "void entity must despawn: {items:?}");
    }

    #[test]
    fn spawn_push_clamps_counts_rejects_air_and_despawns_at_300s() {
        let mut items: Vec<ItemEntity> = Vec::new();
        assert!(push_item_entity(
            &mut items,
            ItemStack {
                item: Item::Block(Block::Dirt),
                count: 200,
                durability: None,
            },
            [8.5, 12.0, 8.5],
            [0.0, 0.0, 0.0],
        ));
        assert_eq!(items[0].stack.count, 64);
        // Tools always count 1.
        assert!(push_item_entity(
            &mut items,
            ItemStack::new(Item::WoodenPickaxe, 5),
            [8.5, 12.0, 8.5],
            [0.0, 0.0, 0.0],
        ));
        assert_eq!(items[1].stack.count, 1);
        // Air never spawns.
        assert!(!push_item_entity(
            &mut items,
            ItemStack::new(Item::Block(Block::Air), 1),
            [8.5, 12.0, 8.5],
            [0.0, 0.0, 0.0],
        ));
        assert_eq!(items.len(), 2);

        let w = item_floor_world();
        items[0].age = ITEM_DESPAWN_AGE - 0.01;
        items[0].pos = [8.5, 11.0 + ITEM_REST_OFFSET, 8.5];
        items[0].on_ground = true;
        items[1].pos = [13.5, 11.0 + ITEM_REST_OFFSET, 8.5];
        items[1].age = 1.0;
        items[1].on_ground = true;
        let mut inv = Inventory::new();
        update_item_entities(&w, &mut items, &mut inv, [0.5, 11.0, 0.5], 0.05);
        assert_eq!(items.len(), 1, "300s entity despawned, other kept: {items:?}");
        assert_eq!(items[0].stack.item, Item::WoodenPickaxe);
    }

    // ---- v0.11 T8: particles ----

    #[test]
    fn particles_age_expire_and_scatter() {
        let mut particles = Vec::new();
        spawn_particle(&mut particles, ParticleKind::Heart, [1.0, 2.0, 3.0], 7);
        assert_eq!(particles.len(), 1);
        let p = particles[0];
        assert!(p.vel[1] > 0.0, "hearts pop upward: {:?}", p.vel);
        assert!(p.vel[0].abs() <= 0.6 && p.vel[2].abs() <= 0.6, "scatter bounds");
        update_particles(&mut particles, 0.3);
        assert_eq!(particles.len(), 1, "still alive at 0.3s");
        assert!(particles[0].age > 0.29);
        update_particles(&mut particles, 0.5);
        assert!(particles.is_empty(), "expired past its 0.7s life");
        // Placeholder art mapping stays stable per kind.
        assert_ne!(particle_tile(ParticleKind::Heart), particle_tile(ParticleKind::Poof));
    }

    // ---- v0.11 T5 / v0.12.1 P2: first-person hands ----

    /// Camera-space point through the real look-at + perspective matrix
    /// (eye at origin, forward -Z, vertical fov) â†’ NDC xy. Mirrors the
    /// renderer's convention: right-handed view, wgpu clip depth, vertical
    /// fov and aspect = width/height.
    fn project_ndc(p: [f32; 3], aspect: f32, fov_y_deg: f32) -> [f32; 2] {
        let vp = look_at_view_proj([0.0; 3], [0.0, 0.0, -1.0], aspect, fov_y_deg);
        let v = [p[0], p[1], p[2], 1.0];
        let mut clip = [0.0f32; 4];
        for (r, row) in vp.iter().enumerate() {
            clip[r] = (0..4).map(|c| row[c] * v[c]).sum();
        }
        assert!(clip[3] > 0.0, "corner behind the eye: {clip:?}");
        [clip[0] / clip[3], clip[1] / clip[3]]
    }

    /// Eight part-space corners of one player-model box.
    fn part_box_corners(slim: bool, part: usize, box_index: usize) -> Vec<[f32; 3]> {
        let b = &voxel_skeleton::entity::model_for_player(slim).parts[part].boxes[box_index];
        let off = b.effective_offset();
        let size = b.effective_size();
        let mut out = Vec::with_capacity(8);
        for ux in [0.0, 1.0] {
            for uy in [0.0, 1.0] {
                for uz in [0.0, 1.0] {
                    out.push([
                        off[0] + ux * size[0],
                        off[1] + uy * size[1],
                        off[2] + uz * size[2],
                    ]);
                }
            }
        }
        out
    }

    #[test]
    fn hand_arm_projects_into_the_bottom_right_at_rest() {
        // Literal jar chain (Â§8.1): the arm enters from the bottom-right and
        // is partly off-screen below (like Java), never floating mid-screen.
        let m = hand_arm_matrix(1.0, 0.0);
        let ndc: Vec<[f32; 2]> = part_box_corners(false, 4, 0)
            .iter()
            .map(|&c| project_ndc(mat_apply(&m, c), 16.0 / 9.0, 70.0))
            .collect();
        for (i, p) in ndc.iter().enumerate() {
            // Java lets the arm touch/pass the right edge (x slightly > 1).
            assert!(
                p[0] >= -0.1 && p[0] <= 1.3,
                "arm corner {i} must stay on the right half: {p:?}"
            );
            assert!(
                p[1] <= 0.1 && p[1] >= -2.0,
                "arm corner {i} must stay in the lower part: {p:?}"
            );
        }
        assert!(
            ndc.iter().any(|p| (0.0..1.0).contains(&p[0]) && (-1.0..0.0).contains(&p[1])),
            "no arm corner visible in the lower-right: {ndc:?}"
        );
        // The topmost corner is the near-visible end; it must be inside.
        let top = ndc
            .iter()
            .copied()
            .fold([0.0f32, f32::NEG_INFINITY], |acc, p| {
                if p[1] > acc[1] {
                    p
                } else {
                    acc
                }
            });
        assert!(
            top[0] >= -1.0 && top[0] <= 1.0 && top[1] >= -1.0 && top[1] <= 1.0,
            "topmost arm corner outside the viewport: {top:?}"
        );
    }

    #[test]
    fn hand_block_item_is_jar_sized_in_the_lower_right() {
        // A held block at rest at the jar display scale (0.40, no
        // calibration shrink): lower-right quadrant, touching the
        // right/bottom edges like Java, but never covering the centre
        // of the screen.
        let m = mat_mul(hand_item_matrix(1.0, 0.0), hand_block_display(1.0));
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for cs in ITEM_CUBE_FACES.iter().flat_map(|f| f.2) {
            let p = project_ndc(
                mat_apply(&m, [cs[0] - 0.5, cs[1] - 0.5, cs[2] - 0.5]),
                16.0 / 9.0,
                70.0,
            );
            min_x = min_x.min(p[0]);
            max_x = max_x.max(p[0]);
            min_y = min_y.min(p[1]);
            max_y = max_y.max(p[1]);
        }
        // Java's held item touches/passes the bottom-right edges; the
        // near bottom corner projects well below the viewport, but
        // the block must stay in the lower-right and never reach the
        // centre. Measured at jar scale 0.40: x 0.31..1.03,
        // y -2.16..-0.37 (NDC, y up).
        assert!(
            min_x >= 0.15 && max_x <= 1.35 && min_y >= -2.6 && max_y <= -0.1,
            "block item outside the corner: x {min_x}..{max_x} y {min_y}..{max_y}"
        );
        assert!(
            min_x > 0.0 && max_y < 0.0,
            "block item must sit in the lower-right quadrant: x {min_x}..{max_x} y {min_y}..{max_y}"
        );
        assert!(
            (max_x - min_x) > 0.4 && (max_x - min_x) < 1.0,
            "block item covers {:.0}% of the screen width",
            (max_x - min_x) * 50.0
        );
    }

    #[test]
    fn flat_item_extrudes_its_alpha_silhouette() {
        // Vanilla `builtin/generated` cuboids (beta.5.6): opaque texels
        // greedy-meshed into maximal rectangles, each a 1-texel-thick
        // box; a transparent tile falls back to the single quad.
        let mut atlas = voxel_skeleton::texture::generate_atlas(0);
        // Stick tile (13) at col 13, row 0: left half opaque.
        for ty in 0..16u32 {
            for tx in 0..16u32 {
                let idx = (((ty * atlas.width) + (13 * 16 + tx)) * 4 + 3) as usize;
                atlas.rgba[idx] = if tx < 8 { 255 } else { 0 };
            }
        }
        let mut verts = Vec::new();
        push_flat_item(
            &mat_identity(),
            Item::Stick,
            [1.0, 0.0],
            &mut verts,
            Some(&atlas),
        );
        // The 8x16 solid half greedy-meshes into ONE cuboid:
        // front+back+4 rim walls = 6 quads = 36 verts.
        assert_eq!(verts.len(), 36, "greedy cuboid vertex count");
        // Slab thickness: |z| == 1/32 everywhere (identity matrix).
        assert!(
            verts.iter().all(|v| (v.pos[2].abs() - 1.0 / 32.0).abs() < 1e-6),
            "extrusion depth must be one texel"
        );
        // Fully transparent tile (wooden pickaxe tile 14 zeroed):
        // falls back to the legacy single quad.
        for ty in 0..16u32 {
            for tx in 0..16u32 {
                let idx = (((ty * atlas.width) + (14 * 16 + tx)) * 4 + 3) as usize;
                atlas.rgba[idx] = 0;
            }
        }
        let mut fallback = Vec::new();
        push_flat_item(
            &mat_identity(),
            Item::WoodenPickaxe,
            [1.0, 0.0],
            &mut fallback,
            Some(&atlas),
        );
        assert_eq!(fallback.len(), 6, "transparent tile keeps the legacy quad");
        // No atlas at all: legacy quad too.
        let mut no_atlas = Vec::new();
        push_flat_item(
            &mat_identity(),
            Item::Stick,
            [1.0, 0.0],
            &mut no_atlas,
            None,
        );
        assert_eq!(no_atlas.len(), 6);
    }

    #[test]
    fn item_cube_faces_are_planar_on_their_axis() {
        // Regression (0.12.2): the West face had a corner at x=1, so its two
        // triangles cut through the cube interior (stretched texture, hole,
        // visible inside of the block on every block item).
        for (face, _shade, cs) in &ITEM_CUBE_FACES {
            let (axis, value): (usize, f32) = match face {
                Face::Top => (1, 1.0),
                Face::Bottom => (1, 0.0),
                Face::North => (2, 0.0),
                Face::South => (2, 1.0),
                Face::East => (0, 1.0),
                Face::West => (0, 0.0),
            };
            assert!(
                cs.iter().all(|c| c[axis] == value),
                "{face:?} face has a corner off its plane: {cs:?}"
            );
        }
    }

    #[test]
    fn offhand_swaps_to_the_left_side() {
        // The jar chain is NOT a pure mirror (rotateX(200Â°) has the same sign
        // for both hands); the left hand must simply land on the left side of
        // the view while the right stays on the right.
        let corners = part_box_corners(false, 4, 0);
        let x_span = |side: f32| {
            let xs: Vec<f32> = corners
                .iter()
                .map(|&c| project_ndc(mat_apply(&hand_arm_matrix(side, 0.0), c), 16.0 / 9.0, 70.0)[0])
                .collect();
            (
                xs.iter().copied().fold(f32::INFINITY, f32::min),
                xs.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            )
        };
        let (rmin, rmax) = x_span(1.0);
        let (lmin, lmax) = x_span(-1.0);
        assert!(rmin > 0.0, "right hand must stay right: {rmin}..{rmax}");
        assert!(lmax < 0.0, "left hand must stay left: {lmin}..{lmax}");
    }

    #[test]
    fn hand_swing_starts_and_ends_at_rest_and_moves_between() {
        // Jar `applyItemArmAttackTransform` brackets the swing with
        // rotateY(sideÂ·45Â°) and rotateY(sideÂ·-45Â°), so at rest/end the
        // rotation is identity (vanilla applies no preswing yaw outside
        // a swing â€” the anchor translate only).
        let base = mat_identity();
        let rotation_dev = |m: &Mat4| {
            let mut sum = 0.0;
            for r in 0..3 {
                for c in 0..3 {
                    let expect = base[r][c];
                    sum += (m[r][c] - expect).abs();
                }
            }
            sum
        };
        assert!(rotation_dev(&hand_item_matrix(1.0, 0.0)) < 1e-5, "rest");
        assert!(rotation_dev(&hand_item_matrix(1.0, 1.0)) < 1e-5, "end");
        assert!(
            rotation_dev(&hand_item_matrix(1.0, 0.25)) > 0.5,
            "mid-swing must rotate"
        );
    }

    #[test]
    fn crouch_pose_matches_research_table() {
        let stand = pose_at(EntityKind::PlayerWide, &AnimState::default());
        let crouched = pose_at(
            EntityKind::PlayerWide,
            &AnimState {
                crouch: 1.0,
                ..AnimState::default()
            },
        );
        // Â§2.3: body.xRot = 0.5; both arms xRot += 0.4; head rotation
        // untouched (its crouch part is the 4.2 px lowering).
        assert!((crouched[2][0] - 0.5).abs() < 1e-6, "body {}", crouched[2][0]);
        assert!((crouched[4][0] - 0.4).abs() < 1e-6, "right arm");
        assert!((crouched[6][0] - 0.4).abs() < 1e-6, "left arm");
        assert_eq!(crouched[0], stand[0], "head rotation unchanged");
        assert_eq!(crouched[5], crouched[4], "sleeve follows arm");
        assert_eq!(crouched[9], crouched[8], "pants follow leg");

        let offsets = voxel_skeleton::entity::player_crouch_offsets(1.0);
        assert_eq!(offsets[0], [0.0, 4.2, 0.0], "head lowered 4.2");
        assert_eq!(offsets[2], [0.0, 3.2, 0.0], "body lowered 3.2");
        assert_eq!(offsets[4], [0.0, 3.2, 0.0], "arm lowered 3.2");
        assert_eq!(offsets[8], [0.0, 0.0, 4.0], "leg shifted 4 back");
        let half = voxel_skeleton::entity::player_crouch_offsets(0.5);
        assert!((half[0][1] - 2.1).abs() < 1e-6);

        // The crouched head really sits lower in world space.
        let mesh_at = |c: f32| {
            let state = AnimState {
                crouch: c,
                ..AnimState::default()
            };
            let pose = pose_at(EntityKind::PlayerWide, &state);
            let off = voxel_skeleton::entity::player_crouch_offsets(c);
            voxel_skeleton::entity::build_player_mesh_posed_offsets(
                false,
                &pose,
                &off,
                [0.0; 3],
                0.0,
                [1.0, 1.0],
                (64, 64),
            )
        };
        let head_top = |m: &[voxel_skeleton::mesher::Vertex]| {
            m.iter().take(36).map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max)
        };
        let rest = mesh_at(0.0);
        let low = mesh_at(1.0);
        assert!(
            head_top(&low) < head_top(&rest),
            "crouched head top {} vs {}",
            head_top(&low),
            head_top(&rest)
        );
        // crouch 0 is byte-identical to the plain posed builder
        let plain = voxel_skeleton::entity::build_player_mesh_posed(
            false,
            &pose_at(EntityKind::PlayerWide, &AnimState::default()),
            [0.0; 3],
            0.0,
            [1.0, 1.0],
            (64, 64),
        );
        assert_eq!(rest, plain);
    }

    #[test]
    fn third_person_held_item_sits_at_the_wrist() {
        // The jar chain (part â†’ Rx(-90Â°)Â·Ry(180Â°) â†’ translate(j/16, .125,
        // -.625) â†’ display) must land the item centre at the wrist end of
        // the arm box (part space [0,12,0]px), not inside the body or at
        // the shoulder. Regression (0.12.3): the item vanished in F5.
        let geo = voxel_skeleton::entity::model_for_player(false);
        let pose = pose_at(EntityKind::PlayerWide, &AnimState::default());
        let offsets = voxel_skeleton::entity::player_crouch_offsets(0.0);
        for (arm_part, j) in [(4usize, 1.0f32), (6usize, -1.0f32)] {
            let pivot = geo.parts[arm_part].pivot;
            let part_m = player_part_matrix(
                [0.0, 0.0, 0.0],
                0.0,
                pivot,
                pose[arm_part],
                offsets[arm_part],
            );
            let wrist = mat_apply(&part_m, [0.0, 12.0, 0.0]);
            let base = mat_chain(&[
                part_m,
                mat_rot_x(-90f32.to_radians()),
                mat_rot_y(180f32.to_radians()),
                mat_translate(j, 2.0, -10.0),
            ]);
            let m = mat_mul(
                base,
                mat_chain(&[
                    mat_translate(0.0, 2.5, 0.0),
                    mat_rot_x(75f32.to_radians()),
                    mat_rot_y(45f32.to_radians()),
                    mat_scale(16.0 * 0.375),
                ]),
            );
            let centre = mat_apply(&m, [0.0, 0.0, 0.0]);
            let d = ((centre[0] - wrist[0]).powi(2)
                + (centre[1] - wrist[1]).powi(2)
                + (centre[2] - wrist[2]).powi(2))
                .sqrt();
            assert!(
                d < 0.35,
                "arm {arm_part}: item centre {centre:?} vs wrist {wrist:?} (d={d:.3})"
            );
        }
    }

    #[test]
    fn lan_addr_normalization_appends_default_port() {
        assert_eq!(normalize_lan_addr("127.0.0.1"), "127.0.0.1:25565");
        assert_eq!(normalize_lan_addr(" 192.168.0.2:25566 "), "192.168.0.2:25566");
        assert_eq!(normalize_lan_addr("meu-pc"), "meu-pc:25565");
    }

    #[test]
    fn placed_stairs_face_the_player_and_slabs_pick_top_half() {
        let mut p = Player::new([0.5, 40.0, 0.5]);
        // yaw 0 faces +Z (south).
        p.yaw = 0.0;
        assert_eq!(
            App::placed_block_variant(Block::OakStairsNorth, &p, [0, 1, 0]),
            Block::OakStairsSouth
        );
        p.yaw = std::f32::consts::PI;
        assert_eq!(
            App::placed_block_variant(Block::OakStairsSouth, &p, [0, 1, 0]),
            Block::OakStairsNorth
        );
        p.yaw = std::f32::consts::FRAC_PI_2;
        assert_eq!(
            App::placed_block_variant(Block::CobbleStairsWest, &p, [0, 1, 0]),
            Block::CobbleStairsEast
        );
        p.yaw = 3.0 * std::f32::consts::FRAC_PI_2;
        assert_eq!(
            App::placed_block_variant(Block::CobbleStairsEast, &p, [0, 1, 0]),
            Block::CobbleStairsWest
        );
        // Slab clicked from below becomes the top half.
        assert_eq!(
            App::placed_block_variant(Block::OakSlab, &p, [0, -1, 0]),
            Block::OakSlabTop
        );
        assert_eq!(
            App::placed_block_variant(Block::CobbleSlab, &p, [0, 1, 0]),
            Block::CobbleSlab
        );
        // v0.22 trapdoor clicked from below becomes the top half.
        assert_eq!(
            App::placed_block_variant(Block::OakTrapdoor, &p, [0, -1, 0]),
            Block::OakTrapdoorTop
        );
        assert_eq!(
            App::placed_block_variant(Block::SpruceTrapdoor, &p, [0, 1, 0]),
            Block::SpruceTrapdoor
        );
        // Non-stair/slab blocks pass through untouched.
        assert_eq!(
            App::placed_block_variant(Block::Stone, &p, [0, -1, 0]),
            Block::Stone
        );
    }

    #[test]
    fn powered_lever_opens_adjacent_door_both_halves() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        assert!(w.set_block(5, 10, 5, Block::OakDoorLower));
        assert!(w.set_block(5, 11, 5, Block::OakDoorUpper));
        // No source: closed door needs no update.
        assert!(powered_updates(&w, 6, 10, 5).is_empty());
        // Lever on next to the lower half opens BOTH halves.
        assert!(w.set_block(6, 10, 5, Block::LeverOn));
        let ups = powered_updates(&w, 6, 10, 5);
        assert_eq!(
            ups,
            vec![
                ((5, 10, 5), Block::OakDoorLowerOpen),
                ((5, 11, 5), Block::OakDoorUpperOpen),
            ]
        );
        // Apply the opening, then lever off: both halves close again.
        for ((ux, uy, uz), blk) in &ups {
            assert!(w.set_block(*ux, *uy, *uz, *blk));
        }
        assert!(w.set_block(6, 10, 5, Block::Lever));
        let ups = powered_updates(&w, 6, 10, 5);
        assert!(ups.contains(&((5, 10, 5), Block::OakDoorLower)), "{ups:?}");
        assert!(ups.contains(&((5, 11, 5), Block::OakDoorUpper)), "{ups:?}");
        // Redstone torch powers a trapdoor too.
        assert!(w.set_block(5, 10, 6, Block::OakTrapdoor));
        assert!(w.set_block(6, 10, 6, Block::RedstoneTorch));
        let ups = powered_updates(&w, 6, 10, 6);
        assert!(ups.contains(&((5, 10, 6), Block::OakTrapdoorOpen)), "{ups:?}");
    }

    #[test]
    fn dust_run_powers_door_at_its_end() {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        assert!(w.set_block(5, 10, 5, Block::OakDoorLower));
        assert!(w.set_block(5, 11, 5, Block::OakDoorUpper));
        assert!(w.set_block(2, 10, 5, Block::LeverOn));
        assert!(w.set_block(3, 10, 5, Block::RedstoneDust));
        assert!(w.set_block(4, 10, 5, Block::RedstoneDust));
        w.recompute_dust_around(4, 10, 5);
        assert_eq!(w.dust_level(4, 10, 5), 14);
        // Refresh is keyed on the changed cell (the dust run's end).
        let ups = powered_updates(&w, 4, 10, 5);
        assert!(ups.contains(&((5, 10, 5), Block::OakDoorLowerOpen)), "{ups:?}");
    }

    #[test]
    fn placed_pistons_face_the_look_direction() {
        let mut p = Player::new([0.5, 40.0, 0.5]);
        p.yaw = 0.0; // faces +Z (south)
        p.pitch = 0.0;
        assert_eq!(
            App::placed_block_variant(Block::PistonNorth, &p, [0, 1, 0]),
            Block::PistonSouth
        );
        assert_eq!(
            App::placed_block_variant(Block::StickyPistonNorth, &p, [0, 1, 0]),
            Block::StickyPistonSouth
        );
        p.yaw = std::f32::consts::PI; // faces north
        assert_eq!(
            App::placed_block_variant(Block::PistonEast, &p, [0, 1, 0]),
            Block::PistonNorth
        );
    }

    #[test]
    fn v0353_quick_move_merges_then_empty_slot() {
        let mut source = Some(ItemStack::new(Item::Block(Block::Dirt), 40));
        let mut dest: [Option<ItemStack>; 36] = [None; 36];
        dest[0] = Some(ItemStack::new(Item::Block(Block::Dirt), 40));
        dest[1] = Some(ItemStack::new(Item::Block(Block::Stone), 64));
        assert!(quick_move_stack(&mut source, &mut dest));
        assert_eq!(dest[0].unwrap().count, 64, "merged 24 into the partial stack");
        assert_eq!(dest[2].unwrap().count, 16, "remainder in the first empty slot");
        assert!(source.is_none());
        // Tools move whole into the first empty slot, never merged.
        let mut source = Some(ItemStack::new(Item::WoodenPickaxe, 1));
        assert!(quick_move_stack(&mut source, &mut dest));
        assert_eq!(dest[3].unwrap().item, Item::WoodenPickaxe);
        // Full destination: nothing moves, source kept.
        let mut full: [Option<ItemStack>; 2] = [
            Some(ItemStack::new(Item::Block(Block::Stone), 64)),
            Some(ItemStack::new(Item::Block(Block::Stone), 64)),
        ];
        let mut source = Some(ItemStack::new(Item::Block(Block::Dirt), 5));
        assert!(!quick_move_stack(&mut source, &mut full));
        assert_eq!(source.unwrap().count, 5);
    }

    #[test]
    fn v0352_lamp_lights_with_power() {
        let mut w = World::new(1337);
        w.ensure_chunk(0, 0);
        assert!(w.set_block(5, 10, 5, Block::RedstoneLamp));
        assert!(w.set_block(6, 10, 5, Block::LeverOn));
        let updates = powered_updates(&w, 6, 10, 5);
        assert!(
            updates.contains(&((5, 10, 5), Block::RedstoneLampOn)),
            "lamp should light: {updates:?}"
        );
        assert!(w.set_block(6, 10, 5, Block::Lever));
        let updates = powered_updates(&w, 6, 10, 5);
        assert!(
            !updates.iter().any(|&(_, b)| b == Block::RedstoneLampOn),
            "lamp should stay dark: {updates:?}"
        );
    }

    #[test]
    fn placed_repeaters_output_away_from_player() {
        let mut p = Player::new([0.5, 40.0, 0.5]);
        p.yaw = 0.0; // faces +Z (south)
        p.pitch = 0.0;
        assert_eq!(
            App::placed_block_variant(Block::RepeaterNorth, &p, [0, 1, 0]),
            Block::RepeaterSouth
        );
        p.yaw = std::f32::consts::FRAC_PI_2; // faces +X (east) per stairs test
        assert_eq!(
            App::placed_block_variant(Block::RepeaterNorthOn, &p, [0, 1, 0]),
            Block::RepeaterEast
        );
    }

    #[test]
    fn tp_args_absolute_and_relative() {
        assert_eq!(
            parse_tp_args(&["1", "2.5", "-3"], [10.0, 64.0, 10.0]),
            Some([1.0, 2.5, -3.0])
        );
        assert_eq!(
            parse_tp_args(&["~", "~1.5", "~-2"], [10.0, 64.0, 10.0]),
            Some([10.0, 65.5, 8.0])
        );
        assert_eq!(parse_tp_args(&["1", "2"], [0.0; 3]), None);
        assert_eq!(parse_tp_args(&["1", "x", "3"], [0.0; 3]), None);
        // Non-finite coordinates are rejected (would null the meta).
        assert_eq!(parse_tp_args(&["inf", "64", "0"], [0.0; 3]), None);
        assert_eq!(parse_tp_args(&["NaN", "64", "0"], [0.0; 3]), None);
        assert_eq!(parse_tp_args(&["~inf", "64", "0"], [0.0; 3]), None);
        assert_eq!(parse_tp_args(&["1e40", "64", "0"], [0.0; 3]), None);
    }

    #[test]
    fn give_item_resolves_bare_and_namespaced_names() {
        assert_eq!(resolve_give_item("stone"), Some(Item::Block(Block::Stone)));
        assert_eq!(
            resolve_give_item("minecraft:stone_bricks"),
            Some(Item::Block(Block::StoneBricks))
        );
        assert_eq!(resolve_give_item("apple"), Some(Item::Apple));
        assert_eq!(resolve_give_item("nao_existe"), None);
    }

    #[test]
    fn tick_head_turn_chases_then_drags_at_fifty_degrees() {
        // Small turn: pure 0.3 chase.
        assert!((tick_head_turn(0.0, 10.0) - 3.0).abs() < 1e-4);
        // Big snap: chase to 27, then drag so the head sits at +50.
        assert!((tick_head_turn(0.0, 90.0) - 40.0).abs() < 1e-4);
        assert!((tick_head_turn(0.0, -90.0) + 40.0).abs() < 1e-4);
        // Wrap: 170 â†’ -170 is a +20 turn, not -340.
        assert!((tick_head_turn(170.0, -170.0) - 176.0).abs() < 1e-4);
        // Settled: no motion.
        assert!((tick_head_turn(45.0, 45.0) - 45.0).abs() < 1e-4);
    }

    #[test]
    fn relative_head_yaw_is_zero_when_body_follows_look() {
        assert_eq!(relative_head_yaw(0.3, 0.3), 0.0);
        let clamped = relative_head_yaw(0.0, 90f32.to_radians());
        assert!(
            (clamped - voxel_skeleton::entity::HEAD_YAW_LIMIT).abs() < 1e-5,
            "clamped {clamped}"
        );
        // Wraps the short way: body 350Â°, look 10Â° â†’ +20Â°.
        let d = relative_head_yaw(350f32.to_radians(), 10f32.to_radians());
        assert!((d - 20f32.to_radians()).abs() < 1e-4, "wrapped {d}");
    }

    #[test]
    fn third_person_hand_item_sits_at_the_hand() {
        let pivot = voxel_skeleton::entity::model_for_player(false).parts[4].pivot;
        let m = player_part_matrix([0.0; 3], 0.0, pivot, [0.0; 3], [0.0; 3]);
        // Hand centre: pivot (-5,2,0) + box centre (-1,6,0) = (-6,12,0) px
        // â†’ engine (-0.375, 0.75, 0).
        let p = mat_apply(&m, [-1.0, 10.0, 0.0]);
        assert!(
            (p[0] + 0.375).abs() < 1e-5 && (p[1] - 0.75).abs() < 1e-5 && p[2].abs() < 1e-5,
            "{p:?}"
        );
        // Yaw 90Â°: the hand swings to +Z.
        let m = player_part_matrix([0.0; 3], 90.0, pivot, [0.0; 3], [0.0; 3]);
        let p = mat_apply(&m, [-1.0, 10.0, 0.0]);
        assert!(
            p[0].abs() < 1e-5 && (p[2] - 0.375).abs() < 1e-5,
            "{p:?}"
        );
    }

    #[test]
    fn walk_anim_blend_matches_the_mob_formula() {
        let dt = 1.0 / 60.0;
        let (mut pos, mut speed) = (0.0f32, 0.0f32);
        // Walking ~4.3 blocks/s: target = min(4.3/20*4, 1) = 0.86.
        for _ in 0..120 {
            step_walk_anim(&mut pos, &mut speed, 4.3 * dt, dt);
        }
        assert!((speed - 0.86).abs() < 0.02, "walk speed {speed}");
        // 2 s at 20 ticks/s with speed ~0.86.
        assert!(pos > 30.0, "position advanced {pos}");
        // Sprinting clamps the target at 1.
        let mut sprint_speed = speed;
        for _ in 0..240 {
            step_walk_anim(&mut pos, &mut sprint_speed, 7.0 * dt, dt);
        }
        assert!((sprint_speed - 1.0).abs() < 0.01, "sprint {sprint_speed}");
        // Standing still decays the speed; only the momentum tail moves.
        let before = pos;
        for _ in 0..60 {
            step_walk_anim(&mut pos, &mut speed, 0.0, dt);
        }
        assert!(speed < 0.1, "decayed {speed}");
        assert!(pos - before < 3.0, "momentum tail {}", pos - before);
        // Zero dt is a no-op.
        let (mut p0, mut s0) = (5.0f32, 0.5f32);
        step_walk_anim(&mut p0, &mut s0, 1.0, 0.0);
        assert_eq!((p0, s0), (5.0, 0.5));
    }

    // ---- v0.11 T3: mobs ----

    /// Air-filled chunk with no floor: free-fall tests (nothing to land on).
    fn mob_air_world() -> World {
        let mut w = World::new(DEFAULT_SEED);
        w.ensure_chunk(0, 0);
        for x in 0..16 {
            for y in 0..64 {
                for z in 0..16 {
                    assert!(w.set_block(x, y, z, Block::Air));
                }
            }
        }
        w
    }

    fn mob_of(kind: EntityKind, pos: [f32; 3]) -> Mob {
        Mob {
            id: 0,
            kind,
            pos,
            vel: [0.0; 3],
            yaw: 0.0,
            target_yaw: 0.0,
            state: MobState::Idle,
            state_timer: 5.0,
            health: mob_max_health(kind),
            hurt_timer: 0.0,
            death_timer: 0.0,
            age: 0.0,
            anim_pos: 0.0,
            anim_speed: 0.0,
            flap: 0.0,
            flap_speed: 0.0,
            flapping: 0.0,
            graze_tick: 0.0,
            on_ground: false,
            tick_accumulator: 0.0,
            attack_cooldown: 0.0,
            invuln_time: 0.0,
            last_hurt: 0.0,
            swing_timer: 0.0,
            size: mob_default_size(kind),
            effect_timer: 0.0,
        hold: false,
        }
    }

    #[test]
    fn ray_aabb_hits_box_ahead_and_misses_parallel_outside() {
        let origin = [0.5, 0.5, 0.5];
        let dir = [0.0, 0.0, 1.0];
        let min = [-0.5, 0.0, 2.0];
        let max = [1.5, 2.0, 4.0];
        let t = ray_aabb(origin, dir, min, max).expect("ray crosses the box front at z=2");
        assert!((t - 1.5).abs() < 1e-4, "entry at z=2 from z=0.5 is 1.5, got {t}");
        // Parallel and outside: no hit.
        assert_eq!(
            ray_aabb([3.0, 0.5, 0.5], dir, min, max),
            None,
            "x=3 misses the box x range"
        );
        // Origin inside: distance 0.
        assert_eq!(ray_aabb([0.5, 1.0, 3.0], dir, min, max), Some(0.0));
        // Nearest of two boxes: the caller compares t; smaller t wins.
        let near = ray_aabb(origin, dir, [0.0, 0.0, 1.0], [1.0, 1.0, 2.0]).unwrap();
        assert!(near < t);
    }

    #[test]
    fn yaw_delta_takes_the_shortest_wrap() {
        assert!((yaw_delta(350.0, 10.0) - 20.0).abs() < 1e-4);
        assert!((yaw_delta(10.0, 350.0) + 20.0).abs() < 1e-4);
        assert!((yaw_delta(0.0, 180.0) - 180.0).abs() < 1e-4);
        assert_eq!(wrap_yaw(-90.0), 270.0);
        assert_eq!(wrap_yaw(720.0), 0.0);
    }

    #[test]
    fn mob_spawn_table_by_biome() {
        assert_eq!(mob_spawn_kinds(Biome::Desert), &[] as &[EntityKind]);
        assert_eq!(mob_spawn_kinds(Biome::SnowyPlains), &[] as &[EntityKind]);
        assert!(mob_spawn_kinds(Biome::Plains).contains(&EntityKind::Pig));
        assert!(mob_spawn_kinds(Biome::Plains).contains(&EntityKind::Chicken));
        assert_eq!(mob_spawn_kinds(Biome::Jungle), &[EntityKind::Chicken]);
    }

    #[test]
    fn hostile_roster_is_fully_tabled() {
        // Every hostile kind has a health pool, an XP value and a
        // drops row that at least sometimes yields something (the two
        // documented exceptions drop nothing until their biomes land).
        for kind in EntityKind::HOSTILE {
            assert!(kind.is_hostile(), "{kind:?}");
            assert!(mob_max_health(kind) > 0.0, "{kind:?} health");
            assert!(mob_height(kind) > 0.0, "{kind:?} height");
            assert_eq!(mob_xp(kind, 7), 5, "{kind:?} xp");
            let any_drop = (0..64u64).any(|roll| !mob_drops(kind, roll).is_empty());
            let documented_empty = matches!(
                kind,
                EntityKind::MagmaCube | EntityKind::Warden
            );
            assert!(any_drop || documented_empty, "{kind:?} never drops");
        }
        // Signature drops actually occur.
        let drops_of = |kind: EntityKind, want: Item| {
            (0..4096u64).any(|roll| mob_drops(kind, roll).iter().any(|(i, _)| *i == want))
        };
        assert!(drops_of(EntityKind::Enderman, Item::EnderPearl));
        assert!(drops_of(EntityKind::Phantom, Item::PhantomMembrane));
        assert!(drops_of(EntityKind::CaveSpider, Item::SpiderEye));
        assert!(drops_of(EntityKind::Drowned, Item::CopperIngot));
        assert!(
            mob_drops(EntityKind::Vindicator, 0)
                .iter()
                .any(|(i, _)| *i == Item::IronAxe),
            "vindicator always drops its axe"
        );
    }

    #[test]
    fn hostile_pools_match_biomes() {
        let desert = hostile_surface_pool(Biome::Desert);
        assert!(desert.contains(&EntityKind::Husk));
        assert!(!desert.contains(&EntityKind::Stray));
        assert!(hostile_surface_pool(Biome::SnowyPlains).contains(&EntityKind::Stray));
        assert!(hostile_surface_pool(Biome::Ocean).contains(&EntityKind::Drowned));
        let plains = hostile_surface_pool(Biome::Plains);
        for k in [
            EntityKind::Enderman,
            EntityKind::Phantom,
            EntityKind::Witch,
            EntityKind::Pillager,
            EntityKind::Slime,
        ] {
            assert!(plains.contains(&k), "plains pool missing {k:?}");
        }
        assert!(hostile_surface_pool(Biome::Jungle).contains(&EntityKind::Bogged));
        let ug = hostile_underground_pool();
        for k in [
            EntityKind::CaveSpider,
            EntityKind::WitherSkeleton,
            EntityKind::Warden,
            EntityKind::Enderman,
        ] {
            assert!(ug.contains(&k), "underground pool missing {k:?}");
        }
    }

    #[test]
    fn summon_names_resolve() {
        assert_eq!(
            mob_kind_from_command("wither_skeleton"),
            Some(EntityKind::WitherSkeleton)
        );
        assert_eq!(
            mob_kind_from_command("minecraft:phantom"),
            Some(EntityKind::Phantom)
        );
        assert_eq!(mob_kind_from_command("WARDEN"), Some(EntityKind::Warden));
        assert_eq!(mob_kind_from_command("bogus_mob"), None);
    }

    #[test]
    fn pillager_shoots_from_band() {
        let w = item_floor_world();
        let mut mobs = vec![mob_of(EntityKind::Pillager, [8.5, 11.0, 8.5])];
        let mut rng = 7u64;
        let mut arrows = Vec::new();
        let events = update_mobs(
            &w,
            &mut mobs,
            [18.5, 11.0, 8.5], true,
            false,
            0.05,
            &mut rng,
            &mut arrows,
            true);
        assert!(
            !events.arrow_spawns.is_empty() || !arrows.is_empty(),
            "pillager at 10 blocks must loose a bolt immediately"
        );
    }

    #[test]
    fn phantom_flies_toward_player_without_gravity() {
        let mut w = mob_air_world();
        // Keep the chunk loaded for the whole flight column.
        let mut mobs = vec![mob_of(EntityKind::Phantom, [8.5, 30.0, 8.5])];
        let mut rng = 3u64;
        let mut arrows = Vec::new();
        let start = mobs[0].pos;
        for _ in 0..20 {
            update_mobs(
                &w,
                &mut mobs,
                [18.5, 11.0, 8.5], true,
                false,
                0.05,
                &mut rng,
                &mut arrows,
                true);
        }
        let p = mobs[0].pos;
        assert!(p[0] > start[0] + 2.0, "phantom closes in: {p:?} vs {start:?}");
        assert!(p[1] < start[1] - 3.0, "phantom dives (no gravity fall): {p:?}");
        let _ = &mut w;
    }

    #[test]
    fn undead_burn_in_daylight_husk_does_not() {
        let mut w = item_floor_world();
        w.apply_light_dirty();
        assert!(
            w.light_at(8, 11, 8) >= 12,
            "fixture sky light must read daylight, got {}",
            w.light_at(8, 11, 8)
        );
        let mut rng = 5u64;
        let mut arrows = Vec::new();
        let mut zombie = vec![mob_of(EntityKind::Zombie, [8.5, 11.0, 8.5])];
        let hp0 = zombie[0].health;
        for _ in 0..20 {
            update_mobs(
                &w,
                &mut zombie,
                [40.5, 11.0, 8.5], true,
                false,
                0.05,
                &mut rng,
                &mut arrows,
                false);
        }
        assert!(
            zombie[0].health < hp0,
            "zombie must burn in daylight: {} -> {}",
            hp0,
            zombie[0].health
        );
        let mut husk = vec![mob_of(EntityKind::Husk, [8.5, 11.0, 8.5])];
        let hp0 = husk[0].health;
        for _ in 0..20 {
            update_mobs(
                &w,
                &mut husk,
                [40.5, 11.0, 8.5], true,
                false,
                0.05,
                &mut rng,
                &mut arrows,
                false);
        }
        assert_eq!(husk[0].health, hp0, "husk is immune to daylight burning");
    }

    #[test]
    fn player_effects_poison_floors_wither_kills_slowness_slows() {
        let mut fx = PlayerEffects::default();
        fx.apply_poison(5.0);
        // 3 seconds at 1.0 hp: poison must never drop below 1.
        let mut hp = 3.0f32;
        for _ in 0..60 {
            let d = fx.tick(0.05, hp);
            hp -= d;
        }
        assert_eq!(hp, 1.0, "poison floors at 1 hp");
        assert_eq!(fx.speed_factor(), 1.0);
        fx.apply_slowness(8.0, 2);
        assert!((fx.speed_factor() - 0.7225).abs() < 1e-4, "slowness II = x0.85^2");
        fx.apply_wither(3.0);
        let mut hp = 2.0f32;
        for _ in 0..60 {
            let d = fx.tick(0.05, hp);
            hp -= d;
            if hp <= 0.0 {
                break;
            }
        }
        assert!(hp <= 0.0, "wither must be lethal, hp={hp}");
    }

    #[test]
    fn slime_dims_scale_with_size_and_split_sizes() {
        assert_eq!(mob_dims(EntityKind::Slime, 4), (2.04, 1.02));
        assert_eq!(mob_dims(EntityKind::Slime, 2), (1.02, 0.51));
        assert_eq!(mob_dims(EntityKind::MagmaCube, 1), (0.51, 0.255));
        assert_eq!(mob_dims(EntityKind::Zombie, 1), (1.95, 0.45));
        assert_eq!(mob_default_size(EntityKind::Slime), 4);
        assert_eq!(mob_default_size(EntityKind::Zombie), 1);
    }

    #[test]
    fn witch_regenerates_when_hurt() {
        let w = item_floor_world();
        let mut mobs = vec![mob_of(EntityKind::Witch, [8.5, 11.0, 8.5])];
        mobs[0].health = 10.0;
        let mut rng = 11u64;
        let mut arrows = Vec::new();
        for _ in 0..60 {
            update_mobs(
                &w,
                &mut mobs,
                [40.5, 11.0, 8.5], true,
                false,
                0.05,
                &mut rng,
                &mut arrows,
                true);
        }
        assert!(
            mobs[0].health > 10.0,
            "witch must regenerate over 3s, hp={}",
            mobs[0].health
        );
    }

    #[test]
    fn mob_falls_and_lands_on_the_floor() {
        let w = item_floor_world(); // floor top at y=11
        let mut m = mob_of(EntityKind::Pig, [8.5, 20.0, 8.5]);
        for _ in 0..240 {
            step_mob(&w, &mut m, 1.0 / 60.0);
        }
        assert!((m.pos[1] - 11.0).abs() < 0.01, "landed at {}", m.pos[1]);
        assert!(m.on_ground);
        // Grounded ticks keep the gravity residual in vel (the downward
        // move was clamped, then gravity re-applied) - same as the player.
        assert!(
            (m.vel[1] - (-MOB_GRAVITY_PER_TICK * MOB_VERTICAL_DRAG)).abs() < 1e-3,
            "vel.y = {}",
            m.vel[1]
        );
        for _ in 0..120 {
            step_mob(&w, &mut m, 1.0 / 60.0);
        }
        assert!((m.pos[1] - 11.0).abs() < 0.01, "stayed on the floor: {}", m.pos[1]);
        assert!(m.on_ground);
    }

    #[test]
    fn mob_physics_runs_on_the_fixed_tick_accumulator() {
        let w = item_floor_world();
        // Three 60 Hz frames add up to exactly one 20 Hz tick.
        let mut a = mob_of(EntityKind::Pig, [8.5, 20.0, 8.5]);
        for _ in 0..3 {
            step_mob(&w, &mut a, 1.0 / 60.0);
        }
        let mut b = mob_of(EntityKind::Pig, [8.5, 20.0, 8.5]);
        step_mob(&w, &mut b, MOB_TICK);
        assert!((a.pos[1] - b.pos[1]).abs() < 1e-3, "a = {} b = {}", a.pos[1], b.pos[1]);
        assert!((a.vel[1] - b.vel[1]).abs() < 1e-3);
        // A huge frame is capped at five ticks (spiral-of-death guard).
        let mut capped = mob_of(EntityKind::Pig, [8.5, 20.0, 8.5]);
        step_mob(&w, &mut capped, 10.0);
        let mut five = mob_of(EntityKind::Pig, [8.5, 20.0, 8.5]);
        for _ in 0..5 {
            step_mob(&w, &mut five, MOB_TICK);
        }
        assert!(
            (capped.pos[1] - five.pos[1]).abs() < 1e-3,
            "capped = {} five = {}",
            capped.pos[1],
            five.pos[1]
        );
    }

    #[test]
    fn mob_fall_speed_approaches_drag_terminal_without_a_hard_clamp() {
        let w = mob_air_world(); // no floor: free fall
        let mut m = mob_of(EntityKind::Pig, [8.5, 60.0, 8.5]);
        for _ in 0..300 {
            step_mob(&w, &mut m, MOB_TICK);
        }
        assert!(!m.on_ground);
        // Drag caps the fall at gravity * drag / (1 - drag) = 3.92 b/tick
        // (78.4 blocks/s), approached asymptotically.
        let terminal = -(MOB_GRAVITY_PER_TICK * MOB_VERTICAL_DRAG / (1.0 - MOB_VERTICAL_DRAG));
        assert!(
            (m.vel[1] - terminal).abs() < 0.01,
            "vel.y = {} terminal = {terminal}",
            m.vel[1]
        );
    }

    #[test]
    fn mob_walks_and_does_not_enter_the_floor() {
        let w = item_floor_world();
        let mut m = mob_of(EntityKind::Cow, [8.5, 11.0, 8.5]);
        m.state = MobState::Wander;
        m.yaw = 90.0; // east (step_mob moves along the current yaw)
        let start_x = m.pos[0];
        for _ in 0..60 {
            step_mob(&w, &mut m, 1.0 / 60.0);
        }
        assert!(m.pos[0] > start_x + 0.5, "wandered east: {}", m.pos[0]);
        assert!(m.pos[1] >= 11.0 - 0.001, "never sinks into the floor");
    }

    #[test]
    fn fleeing_mob_moves_away_from_the_player() {
        let w = item_floor_world();
        let mut m = mob_of(EntityKind::Pig, [8.5, 11.0, 8.5]);
        m.state = MobState::Flee;
        m.state_timer = 3.0;
        m.target_yaw = 90.0; // player is west, so flee east
        let mut mobs = vec![m];
        let mut rng = 1u64;
        let start_x = mobs[0].pos[0];
        for _ in 0..30 {
            update_mobs(&w, &mut mobs, [0.5, 11.0, 8.5], true, false, 1.0 / 60.0, &mut rng, &mut Vec::new(), false);
        }
        assert!(mobs[0].pos[0] > start_x, "fled east: {}", mobs[0].pos[0]);
    }

    #[test]
    fn mob_blocked_by_one_block_wall_jumps_over_it() {
        let mut w = item_floor_world(); // floor top at y=11
        // One-block wall at x = 10 (top at y = 12), full depth.
        for z in 0..16 {
            assert!(w.set_block(10, 11, z, Block::Stone));
        }
        let mut m = mob_of(EntityKind::Pig, [8.5, 11.0, 8.5]);
        m.state = MobState::Wander;
        m.yaw = 90.0; // east, into the wall
        let mut max_y = m.pos[1];
        let mut landed_east = false;
        for tick in 0..300 {
            step_mob(&w, &mut m, 1.0 / 60.0);
            max_y = max_y.max(m.pos[1]);
            assert!(
                !mob_cell_blocked(&w, m.kind, m.size, m.pos),
                "tick {tick}: mob inside a solid block at {:?}",
                m.pos
            );
            if m.pos[0] > 11.5 && m.on_ground && (m.pos[1] - 11.0).abs() < 0.01 {
                landed_east = true;
                break;
            }
        }
        // The jump arc (0.42 impulse, apex 1.2522) rises above the wall top
        // instead of teleporting onto it...
        assert!(max_y > 12.0, "jump rose above the wall top: {max_y}");
        // ...and the mob ends on the far side, back on the floor.
        assert!(landed_east, "mob did not cross the wall: {:?}", m.pos);
    }

    #[test]
    fn mob_walking_off_a_ledge_does_not_jitter_or_step_back_up() {
        let mut w = item_floor_world(); // floor top at y=11
        // One-block platform for x < 8: standing top at y = 12.
        for x in 0..8 {
            for z in 0..16 {
                assert!(w.set_block(x, 11, z, Block::Stone));
            }
        }
        let mut m = mob_of(EntityKind::Pig, [7.0, 12.0, 8.5]);
        m.state = MobState::Wander;
        m.yaw = 90.0; // east, toward the drop
        let (mut prev_x, mut prev_y) = (m.pos[0], m.pos[1]);
        let mut fell = false;
        for tick in 0..90 {
            step_mob(&w, &mut m, 1.0 / 60.0);
            // No teleport: the mob never gains height and never snaps back.
            assert!(
                m.pos[1] <= prev_y + 1e-4,
                "tick {tick}: y stepped back up {} -> {}",
                prev_y,
                m.pos[1]
            );
            assert!(
                m.pos[0] >= prev_x - 1e-4,
                "tick {tick}: x jittered back {} -> {}",
                prev_x,
                m.pos[0]
            );
            if m.pos[1] < prev_y - 1e-4 {
                fell = true;
            }
            prev_x = m.pos[0];
            prev_y = m.pos[1];
        }
        assert!(fell, "mob never fell off the ledge");
        assert!(m.on_ground, "mob should settle on the lower floor");
        assert!((m.pos[1] - 11.0).abs() < 0.01, "settled at {}", m.pos[1]);
    }

    #[test]
    fn mobs_despawn_far_away_and_after_the_death_timer() {
        let w = item_floor_world();
        let mut mobs = vec![
            mob_of(EntityKind::Pig, [8.5, 11.0, 8.5]),
            mob_of(EntityKind::Cow, [200.0, 11.0, 8.5]),
        ];
        let mut rng = 1u64;
        update_mobs(&w, &mut mobs, [8.5, 11.0, 8.5], true, false, 0.0, &mut rng, &mut Vec::new(), false);
        assert_eq!(mobs.len(), 1, "far mob despawned");
        // A killed mob: health 0 + death timer; it is removed when the
        // tip-over timer expires (kept while dying).
        mobs[0].health = 0.0;
        mobs[0].death_timer = 0.05;
        update_mobs(&w, &mut mobs, [8.5, 11.0, 8.5], true, false, 0.02, &mut rng, &mut Vec::new(), false);
        assert_eq!(mobs.len(), 1, "still kept while the death timer runs");
        update_mobs(&w, &mut mobs, [8.5, 11.0, 8.5], true, false, 0.1, &mut rng, &mut Vec::new(), false);
        assert!(mobs.is_empty(), "death timer expired");
    }

    #[test]
    fn spawn_cell_requires_light_air_and_headroom() {
        let mut w = item_floor_world(); // open sky above the y=11 floor
        w.apply_light_dirty(); // the air fill + floor above mark light dirty
        assert!(mob_spawn_cell_ok(&w, EntityKind::Pig, 8.5, 11.0, 8.5));
        // Tall species needs the head cell free.
        let mut roofed = item_floor_world();
        assert!(roofed.set_block(8, 11, 8, Block::Stone));
        assert!(!mob_spawn_cell_ok(&roofed, EntityKind::Cow, 8.5, 11.0, 8.5));
        // A covered column has no open-sky light at the feet.
        let mut dark = item_floor_world();
        for x in 0..16 {
            for z in 0..16 {
                assert!(dark.set_block(x, 20, z, Block::Stone));
            }
        }
        dark.apply_light_dirty();
        assert_eq!(dark.light_at(8, 11, 8), 0);
        assert!(!mob_spawn_cell_ok(&dark, EntityKind::Pig, 8.5, 11.0, 8.5));
    }
}
