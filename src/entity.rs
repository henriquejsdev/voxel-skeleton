//! Vanilla entity models (temperate pig / cow / sheep / chicken, plus the
//! §5 wide and slim player) built from the literal geometry tables in
//! `.superpowers/sdd/2026-12-13-v0.10-engine-models/entity-models-report.md`
//! (§2 inventory/paths, §3 pig, §4 cow, §5 player, §6 sheep+wool, §7 chicken,
//! §10 gaps).
//! No Mojang asset is embedded: the geometry lives here as numbers and the
//! textures are loaded from the user's resource pack at runtime (see
//! `render.rs` / `main.rs`); without a pack a solid procedural tint per
//! species is uploaded instead ([`EntityKind::fallback_tint`]).
//!
//! Conventions (research §1, all numbers in vanilla model pixels, 16px =
//! 1 block):
//! - A part's pivot is its `PartPose` offset in root model space. Part-space
//!   Y points **down** and the model front is **-Z** (bigger model y = lower;
//!   quadruped/chicken feet end at model y=24). Only the `body` parts carry a
//!   base rotation (`xRot = +PI/2`), which lays their long box along the
//!   body axis. The chicken `beak`/`red_thing` children of `head` have ZERO
//!   pose relative to the head, so they are flattened into root parts whose
//!   pivot is the head pivot plus the (zero) child offset.
//! - A box is `offset`/`size` (= `addBox(x,y,z,dx,dy,dz)` after
//!   `texOffs(u,v)`). [`EntityBox::uv`] stores the **resolved footprint
//!   rectangle** `(u0, v0, u1, v1)` = `(u, v) - (u+2dz+2dx, v+dz+dy)` from the
//!   research tables (the per-face rects listed there are exactly what the
//!   §1 face formula produces from this footprint plus the undeformed
//!   size), so one rectangle serves every face. Mirror is a per-box flag: it
//!   does not move the box, it flips U inside each face rect (research §1).
//! - **Deform** (sheep wool, §6): `offset`/`size` stay the literal jar
//!   numbers and `deform` is the `CubeDeformation` grow `g`; the rendered
//!   box is `offset-g` / `size+2g` ([`EntityBox::effective_offset`] /
//!   [`EntityBox::effective_size`]). UV slicing always uses the
//!   **undeformed** size (deform does not change UVs, §6). A dedicated field
//!   is kept (instead of baking inflation into offset/size) precisely so the
//!   builder can slice face rects with the undeformed dims while expanding
//!   the geometry.
//! - Only the temperate variants are modelled in this slice (§8
//!   cold/warm variants are out of scope).
//!
//! Feet-origin normalization (per species): every species' legs bottom out
//! at root model y=24 (pig legs 18+6, cow/sheep legs 12+12, chicken legs
//! 19+5), so world Y is `(24 - y_root_model)/16` above `pos` — i.e.
//! `pos` is the feet point under the entity centre and the model top is
//! pig 1.0 block (model y=8), cow 1.5625 (horns at y=-1), sheep base
//! 1.375 / wool head 1.4125 (sheep min root y comes from the deformed wool
//! head at 6-4.6=1.4), chicken 0.9375 (head top y=9).
//!
//! Model -> engine transform: root model point `(x, y, z)` (Y down, front
//! -Z) becomes engine-local `(x, 24-y, -z)/16` (the rotation 180deg about X
//! plus the feet shift; front now +Z, matching the player convention
//! yaw 0 = looking +Z/south). Body yaw then rotates about Y so that
//! `yaw_deg = 0` faces +Z and `+90` faces +X — the same convention as
//! `Player::yaw` degrees, so `main` can pass the player's yaw directly.

use crate::mesher::Vertex;

/// Temperate passive animals modelled in this slice, plus the wide
/// player model (research §5) rendered in third person (game v0.10 T11).
/// `ALL` lists only the passives: the player texture does not come from
/// the pack-key loop (its resolution reuses the menu skin priority —
/// pack keys then a loose `skin.png` file, see `main.rs`), so it is
/// uploaded separately under [`EntityKind::PlayerWide`].
///
/// The slim player (v0.11) is deliberately **not** a separate kind: it is
/// a geometry parameter ([`model_for_player`] / [`build_player_mesh`]).
/// The entity texture cache is keyed by kind and `render.rs` (out of
/// scope for this task) draws the third-person player through the
/// `(PlayerWide, false)` bind group, so the skin image keeps that one
/// cache key in both variants and only the CPU-built mesh (arm boxes and
/// their UV slicing) changes with `slim`. A dedicated `PlayerSlim` kind
/// would need a new exhaustive match arm plus a second bind-group lookup
/// in `render.rs` for zero rendering benefit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntityKind {
    Pig,
    Cow,
    Sheep,
    Chicken,
    PlayerWide,
    Zombie,
    Skeleton,
    Creeper,
    Spider,
    // v1.0.0-alpha.1 hostile roster (Overworld + summon-only kinds;
    // dimension-bound kinds join with their dimensions — see
    // docs/roadmap-1.0.md).
    Husk,
    Drowned,
    Stray,
    Bogged,
    WitherSkeleton,
    CaveSpider,
    Enderman,
    Witch,
    Pillager,
    Vindicator,
    Evoker,
    Slime,
    MagmaCube,
    Phantom,
    Warden,
    Wolf,
    Villager,
    IronGolem,
    Fox,
    Rabbit,
    Bat,
    Bee,
    Squid,
    PolarBear,
    Goat,
    Parrot,
    Turtle,
    Dolphin,
}

impl EntityKind {
    pub const ALL: [EntityKind; 14] = [
        EntityKind::Pig,
        EntityKind::Cow,
        EntityKind::Sheep,
        EntityKind::Chicken,
        EntityKind::Wolf,
        EntityKind::Villager,
        EntityKind::Fox,
        EntityKind::Rabbit,
        EntityKind::Bat,
        EntityKind::Bee,
        EntityKind::PolarBear,
        EntityKind::Goat,
        EntityKind::Parrot,
        EntityKind::Turtle,
    ];

    /// Every modelled mob kind (passives + hostiles, no player):
    /// the texture upload/loader set (beta.5.3 — hostiles were
    /// never uploaded before, so they rendered invisible).
    pub const ALL_KINDS: [EntityKind; 36] = [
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
        EntityKind::Wolf,
        EntityKind::Villager,
        EntityKind::IronGolem,
        EntityKind::Fox,
        EntityKind::Rabbit,
        EntityKind::Bat,
        EntityKind::Bee,
        EntityKind::Squid,
        EntityKind::PolarBear,
        EntityKind::Goat,
        EntityKind::Parrot,
        EntityKind::Turtle,
        EntityKind::Dolphin,
    ];

    /// 26.x pack aliases for the renamed temperate textures (the
    /// 26.4 dump uses `pig_temperate.png` style names; 1.21.11 uses
    /// `temperate_pig.png`). Tried after the jar key, never uploaded
    /// as a second layer.
    pub fn pack_texture_aliases(self) -> &'static [&'static str] {
        match self {
            EntityKind::Pig => &["entity/pig/pig_temperate.png"],
            EntityKind::Cow => &["entity/cow/cow_temperate.png"],
            EntityKind::Chicken => &["entity/chicken/chicken_temperate.png"],
            // beta.5.6: 26.x moved witch/phantom into per-species
            // folders (jar 1.21.11 has them flat at entity/*.png).
            EntityKind::Witch => &["entity/witch/witch.png"],
            EntityKind::Phantom => &["entity/phantom/phantom.png"],
            // 26.x moved the bat into its own folder and prefixes the
            // rabbit variants with `rabbit_`.
            EntityKind::Bat => &["entity/bat/bat.png"],
            EntityKind::Rabbit => &["entity/rabbit/rabbit_white.png"],
            _ => &[],
        }
    }

    /// Hostile species (night/underground spawns, chase AI). Kept out
    /// of [`Self::ALL`] so passive spawn pools never pick them.
    pub const HOSTILE: [EntityKind; 19] = [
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
    ];

    pub fn is_hostile(self) -> bool {
        matches!(
            self,
            EntityKind::Zombie
                | EntityKind::Skeleton
                | EntityKind::Creeper
                | EntityKind::Spider
                | EntityKind::Husk
                | EntityKind::Drowned
                | EntityKind::Stray
                | EntityKind::Bogged
                | EntityKind::WitherSkeleton
                | EntityKind::CaveSpider
                | EntityKind::Enderman
                | EntityKind::Witch
                | EntityKind::Pillager
                | EntityKind::Vindicator
                | EntityKind::Evoker
                | EntityKind::Slime
                | EntityKind::MagmaCube
                | EntityKind::Phantom
                | EntityKind::Warden
        )
    }

    /// Jar `LayerDefinition.create(mesh, W, H)` texture size, verified
    /// against the 1.21.11 PNG headers: pig/cow/zombie family 64x64,
    /// skeleton family + enderman + slime 64x32, phantom 64x64,
    /// witch 64x128, warden 128x128 (beta.5.3 audit fix — wrong
    /// sizes squashed every hostile's UVs into the wrong sheet band).
    pub fn texture_size(self) -> (u16, u16) {
        match self {
            EntityKind::Pig
            | EntityKind::Cow
            | EntityKind::PlayerWide
            | EntityKind::Zombie
            | EntityKind::Husk
            | EntityKind::Drowned
            | EntityKind::Pillager
            | EntityKind::Vindicator
            | EntityKind::Evoker
            | EntityKind::MagmaCube
            | EntityKind::Phantom => (64, 64),
            EntityKind::Sheep
            | EntityKind::Chicken
            | EntityKind::Creeper
            | EntityKind::Spider
            | EntityKind::CaveSpider
            | EntityKind::Skeleton
            | EntityKind::Stray
            | EntityKind::Bogged
            | EntityKind::WitherSkeleton
            | EntityKind::Enderman
            | EntityKind::Wolf
            | EntityKind::Rabbit
            | EntityKind::Slime => (64, 32),
            EntityKind::Fox => (48, 32),
            EntityKind::Bat => (32, 32),
            EntityKind::Bee => (64, 64),
            EntityKind::Squid => (64, 32),
            EntityKind::PolarBear => (128, 64),
            EntityKind::Goat => (64, 64),
            EntityKind::Parrot => (32, 32),
            EntityKind::Turtle => (128, 64),
            EntityKind::Dolphin => (64, 64),
            EntityKind::Witch => (64, 128),
            EntityKind::Warden => (128, 128),
            EntityKind::IronGolem => (128, 128),
            EntityKind::Villager => (64, 64),
        }
    }

    /// Resource-pack texture keys (path after `textures/`, the loader's key
    /// form) from the 26.4 pack inventory (research §2.2): the temperate
    /// adult textures. Sheep lists its base skin first and the wool layer
    /// second; every other species has exactly one texture.
    ///
    /// **Positional contract:** `main.rs` (`upload_entity_textures`) reads
    /// index 1 as the sheep wool layer, so only [`EntityKind::Sheep`] may
    /// return two keys. A pack that renames a texture gets the name
    /// REPLACED here, never appended: an appended key would upload as a
    /// wool layer, and a key absent from the pack would overwrite the
    /// loaded base texture with the flat fallback tint.
    pub fn pack_texture_keys(self) -> &'static [&'static str] {
        match self {
            EntityKind::Pig => &["entity/pig/temperate_pig.png"],
            EntityKind::Cow => &["entity/cow/temperate_cow.png"],
            EntityKind::Sheep => &["entity/sheep/sheep.png", "entity/sheep/sheep_wool.png"],
            EntityKind::Chicken => &["entity/chicken/temperate_chicken.png"],
            // Canonical vanilla-default descriptor (research §2.1). The
            // world upload in `main.rs` actually tries the full menu skin
            // priority (`SKIN_TEXTURE_KEYS`: wide/flat steve+alex, slim
            // variants, then a loose `skin.png`) before its procedural
            // fallback, so this list is documentation, not the resolver.
            EntityKind::PlayerWide => &["entity/player/wide/steve.png"],
            EntityKind::Zombie => &["entity/zombie/zombie.png"],
            EntityKind::Wolf => &["entity/wolf/wolf.png"],
            EntityKind::Villager => &["entity/villager/villager.png"],
            EntityKind::IronGolem => &["entity/iron_golem/iron_golem.png"],
            EntityKind::Fox => &["entity/fox/fox.png"],
            EntityKind::Rabbit => &["entity/rabbit/white.png"],
            EntityKind::Bat => &["entity/bat.png"],
            EntityKind::Bee => &["entity/bee/bee.png"],
            EntityKind::Squid => &["entity/squid/squid.png"],
            EntityKind::PolarBear => &["entity/bear/polarbear.png"],
            EntityKind::Goat => &["entity/goat/goat.png"],
            EntityKind::Parrot => &["entity/parrot/parrot_red.png"],
            EntityKind::Turtle => &["entity/turtle/big_sea_turtle.png"],
            EntityKind::Dolphin => &["entity/dolphin.png"],
            EntityKind::Skeleton => &["entity/skeleton/skeleton.png"],
            EntityKind::Creeper => &["entity/creeper/creeper.png"],
            EntityKind::Spider => &["entity/spider/spider.png"],
            EntityKind::Husk => &["entity/zombie/husk.png"],
            EntityKind::Drowned => &["entity/zombie/drowned.png"],
            EntityKind::Stray => &["entity/skeleton/stray.png"],
            EntityKind::Bogged => &["entity/skeleton/bogged.png"],
            EntityKind::WitherSkeleton => &["entity/skeleton/wither_skeleton.png"],
            EntityKind::CaveSpider => &["entity/spider/cave_spider.png"],
            EntityKind::Enderman => &["entity/enderman/enderman.png"],
            EntityKind::Witch => &["entity/witch.png"],
            EntityKind::Pillager => &["entity/illager/pillager.png"],
            EntityKind::Vindicator => &["entity/illager/vindicator.png"],
            EntityKind::Evoker => &["entity/illager/evoker.png"],
            EntityKind::Slime => &["entity/slime/slime.png"],
            EntityKind::MagmaCube => &["entity/slime/magmacube.png"],
            EntityKind::Phantom => &["entity/phantom.png"],
            EntityKind::Warden => &["entity/warden/warden.png"],
        }
    }

    /// Solid procedural fallback tint uploaded when the pack has no texture
    /// for this species (`wool_layer` selects the sheep wool tint). The
    /// whole texture is filled with this colour, so every UV lands on a
    /// solid species colour.
    pub fn fallback_tint(self, wool_layer: bool) -> [u8; 4] {
        match (self, wool_layer) {
            (EntityKind::Pig, _) => [238, 168, 178, 255],
            (EntityKind::Cow, _) => [140, 97, 71, 255],
            (EntityKind::Sheep, true) => [235, 235, 231, 255],
            (EntityKind::Sheep, false) => [115, 108, 101, 255],
            (EntityKind::Chicken, _) => [242, 242, 237, 255],
            // Steve shirt teal; the world fallback in `main.rs` builds a
            // coarse region-tinted 64x64 skin instead of this solid.
            (EntityKind::PlayerWide, _) => [0, 170, 170, 255],
            (EntityKind::Zombie, _) => [76, 105, 70, 255],
            (EntityKind::Skeleton, _) => [192, 192, 192, 255],
            (EntityKind::Creeper, _) => [70, 140, 60, 255],
            (EntityKind::Spider, _) => [60, 50, 45, 255],
            (EntityKind::Husk, _) => [168, 144, 92, 255],
            (EntityKind::Wolf, _) => [208, 206, 202, 255],
            (EntityKind::Villager, _) => [150, 110, 90, 255],
            (EntityKind::IronGolem, _) => [200, 190, 170, 255],
            (EntityKind::Fox, _) => [200, 120, 60, 255],
            (EntityKind::Rabbit, _) => [226, 222, 214, 255],
            (EntityKind::Bat, _) => [90, 70, 55, 255],
            (EntityKind::Bee, _) => [220, 180, 60, 255],
            (EntityKind::Squid, _) => [80, 90, 120, 255],
            (EntityKind::PolarBear, _) => [235, 232, 225, 255],
            (EntityKind::Goat, _) => [220, 215, 205, 255],
            (EntityKind::Parrot, _) => [200, 40, 40, 255],
            (EntityKind::Turtle, _) => [90, 140, 90, 255],
            (EntityKind::Dolphin, _) => [160, 170, 180, 255],
            (EntityKind::Drowned, _) => [92, 138, 122, 255],
            (EntityKind::Stray, _) => [166, 178, 188, 255],
            (EntityKind::Bogged, _) => [104, 126, 84, 255],
            (EntityKind::WitherSkeleton, _) => [58, 58, 58, 255],
            (EntityKind::CaveSpider, _) => [86, 64, 140, 255],
            (EntityKind::Enderman, _) => [22, 22, 26, 255],
            (EntityKind::Witch, _) => [96, 74, 110, 255],
            (EntityKind::Pillager, _) => [122, 96, 84, 255],
            (EntityKind::Vindicator, _) => [110, 84, 76, 255],
            (EntityKind::Evoker, _) => [88, 92, 96, 255],
            (EntityKind::Slime, _) => [124, 196, 116, 255],
            (EntityKind::MagmaCube, _) => [176, 84, 36, 255],
            (EntityKind::Phantom, _) => [72, 86, 98, 255],
            (EntityKind::Warden, _) => [36, 84, 84, 255],
        }
    }
}

/// One box of an entity part. `offset`/`size` are the literal jar
/// `addBox` numbers (model px, part space); `uv` is the resolved footprint
/// rect `(u0, v0, u1, v1)` in texture px; `mirror` flips U per face;
/// `deform` is the `CubeDeformation` grow (0 except the sheep wool layer).
#[derive(Clone, Debug, PartialEq)]
pub struct EntityBox {
    pub offset: [f32; 3],
    pub size: [f32; 3],
    pub uv: [u16; 4],
    pub mirror: bool,
    pub deform: f32,
}

impl EntityBox {
    /// Box min corner after deformation: `offset - deform` per axis.
    pub fn effective_offset(&self) -> [f32; 3] {
        [
            self.offset[0] - self.deform,
            self.offset[1] - self.deform,
            self.offset[2] - self.deform,
        ]
    }

    /// Box size after deformation: `size + 2*deform` per axis.
    pub fn effective_size(&self) -> [f32; 3] {
        [
            self.size[0] + 2.0 * self.deform,
            self.size[1] + 2.0 * self.deform,
            self.size[2] + 2.0 * self.deform,
        ]
    }
}

/// One part: root-model-space pivot, base pose rotation (radians, XYZ),
/// its boxes, and whether it belongs to the sheep wool layer (research §6;
/// `false` for every non-sheep part).
#[derive(Clone, Debug, PartialEq)]
pub struct EntityPart {
    pub pivot: [f32; 3],
    pub rotation: [f32; 3],
    pub wool: bool,
    pub boxes: Vec<EntityBox>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntityModel {
    pub parts: Vec<EntityPart>,
}

fn bx(offset: [f32; 3], size: [f32; 3], uv: [u16; 4], mirror: bool) -> EntityBox {
    EntityBox {
        offset,
        size,
        uv,
        mirror,
        deform: 0.0,
    }
}

fn bx_deformed(offset: [f32; 3], size: [f32; 3], uv: [u16; 4], deform: f32) -> EntityBox {
    EntityBox {
        offset,
        size,
        uv,
        mirror: false,
        deform,
    }
}

fn part(pivot: [f32; 3], rotation: [f32; 3], boxes: Vec<EntityBox>) -> EntityPart {
    EntityPart {
        pivot,
        rotation,
        wool: false,
        boxes,
    }
}

fn wool_part(pivot: [f32; 3], rotation: [f32; 3], boxes: Vec<EntityBox>) -> EntityPart {
    EntityPart {
        pivot,
        rotation,
        wool: true,
        boxes,
    }
}

const NO_ROT: [f32; 3] = [0.0, 0.0, 0.0];
const X_ROT_90: [f32; 3] = [std::f32::consts::FRAC_PI_2, 0.0, 0.0];

/// One face of a box: outward normal (part space, Y down), the four unit
/// corners, the per-corner UV selector (corner takes rect u1/v1 instead of
/// u0/v0) and the index into [`face_rects_px`].
struct FaceDef {
    normal: [f32; 3],
    corners: [[f32; 3]; 4],
    uv_sel: [(bool, bool); 4],
    rect: usize,
}

/// Face table, index order: north front (-Z), south back (+Z), west (-X),
/// east (+X), physical TOP (minY), physical BOTTOM (maxY).
///
/// Orientation convention (verified against the vanilla skin net +
/// outside-viewer reading, and Steve's jar pixels): side faces keep
/// the texture upright (v0 on the min-Y edge) with u running as seen
/// from outside (front: u0 at x min; back: u0 at x max; west: u0 at
/// z max; east: u0 at z min); the physical top maps u0 to x min and
/// v0 to z min; the physical bottom maps u0 to x min and v0 to z MAX.
/// [`tests::entity_face_uv_oracle`] re-derives this independently for
/// every box of every model.
const FACES: [FaceDef; 6] = [
    FaceDef {
        normal: [0.0, 0.0, -1.0],
        corners: [[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
        uv_sel: [(true, false), (false, false), (false, true), (true, true)],
        rect: 0,
    },
    FaceDef {
        normal: [0.0, 0.0, 1.0],
        corners: [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
        uv_sel: [(true, false), (false, false), (false, true), (true, true)],
        rect: 1,
    },
    FaceDef {
        normal: [-1.0, 0.0, 0.0],
        corners: [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
        uv_sel: [(true, false), (false, false), (false, true), (true, true)],
        rect: 2,
    },
    FaceDef {
        normal: [1.0, 0.0, 0.0],
        corners: [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]],
        uv_sel: [(true, false), (false, false), (false, true), (true, true)],
        rect: 3,
    },
    FaceDef {
        normal: [0.0, -1.0, 0.0],
        corners: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        uv_sel: [(false, false), (true, false), (true, true), (false, true)],
        rect: 4,
    },
    FaceDef {
        normal: [0.0, 1.0, 0.0],
        corners: [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
        uv_sel: [(false, true), (false, false), (true, false), (true, true)],
        rect: 5,
    },
];

/// The six face rects `(u0, v0, u1, v1)` of `b` in texture px, indexed
/// like [`FACES`]. The jar's `Direction.DOWN` rect is the physical TOP
/// because part-space Y points down (see [`FACES`]).
fn face_rects_px(b: &EntityBox) -> [[f32; 4]; 6] {
    let (u, v) = (b.uv[0] as f32, b.uv[1] as f32);
    let (dx, dy, dz) = (b.size[0], b.size[1], b.size[2]);
    [
        [u + dz, v + dz, u + dz + dx, v + dz + dy], // north front (-Z)
        [u + 2.0 * dz + dx, v + dz, u + 2.0 * dz + 2.0 * dx, v + dz + dy], // south back
        [u, v + dz, u + dz, v + dz + dy],           // west (-X)
        [u + dz + dx, v + dz, u + 2.0 * dz + dx, v + dz + dy], // east (+X)
        [u + dz, v, u + dz + dx, v + dz],           // physical TOP (minY)
        [u + dz + dx, v, u + dz + 2.0 * dx, v + dz], // physical BOTTOM (maxY)
    ]
}

/// The literal temperate model tables for `kind` (research §3/§4/§6/§7).
/// Cold/warm variants (§8) are intentionally not included in this slice.
/// Jar `SkeletonModel.createBodyLayer` (`hfg.f`, beta.5.6): the
/// humanoid base (head 8³@(0,0), body 8×12×4@(16,16)) with thin 2px
/// arms (`texOffs(40,16)`, box 2×12×2 at (-1,-2,-1)) and legs
/// (`texOffs(0,16)`, box 2×12×2 at (-1,0,-1)); left limbs reuse the
/// right-side regions mirrored. 64×32 sheet, 6 parts.
fn skeleton_model() -> EntityModel {
    let arm = |mirror: bool| bx([-1.0, -2.0, -1.0], [2.0, 12.0, 2.0], [40, 16, 48, 30], mirror);
    let leg = |mirror: bool| bx([-1.0, 0.0, -1.0], [2.0, 12.0, 2.0], [0, 16, 8, 30], mirror);
    EntityModel {
        parts: vec![
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)],
            ), // head
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16, 16, 40, 32], false)],
            ), // body
            part([-5.0, 2.0, 0.0], NO_ROT, vec![arm(false)]), // right_arm
            part([5.0, 2.0, 0.0], NO_ROT, vec![arm(true)]),  // left_arm
            part([-2.0, 12.0, 0.0], NO_ROT, vec![leg(false)]), // right_leg
            part([2.0, 12.0, 0.0], NO_ROT, vec![leg(true)]),  // left_leg
        ],
    }
}

/// Wither skeleton (beta.5.6): the jar registers the wither layer as
/// the skeleton layer scaled ×1.2 (`hdp.scaling(1.2)` in the layer
/// registry). The geometry is therefore the skeleton's verbatim; the
/// ×1.2 lives at render scale in main.rs (box sizes double as UV
/// layout input here, so baking the scale in would corrupt UVs).
fn wither_skeleton_model() -> EntityModel {
    skeleton_model()
}

/// Zombie family (v1.1.8): the jar `ZombieModel` adds no geometry over
/// `HumanoidModel.createMesh`, so this is the humanoid mesh transcribed
/// from the decompiled 1.21.11 source: head 8x8x8@(0,0), body
/// 8x12x4@(16,16), arms 4x12x4@(40,16) with the box at x = -3 and pivot
/// (-5,2,0), legs 4x12x4@(0,16) at pivot (+-1.9,12,0). Left limbs mirror
/// the same regions (u2 = u + 2*(w+d), v2 = v + h + d).
fn zombie_model() -> EntityModel {
    let arm = |mirror: bool| bx([-3.0, -2.0, -2.0], [4.0, 12.0, 4.0], [40, 16, 56, 32], mirror);
    let leg = |mirror: bool| bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16, 16, 32], mirror);
    EntityModel {
        parts: vec![
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)],
            ), // head
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16, 16, 40, 32], false)],
            ), // body
            part([-5.0, 2.0, 0.0], NO_ROT, vec![arm(false)]), // right_arm
            part([5.0, 2.0, 0.0], NO_ROT, vec![arm(true)]),   // left_arm
            part([-1.9, 12.0, 0.0], NO_ROT, vec![leg(false)]), // right_leg
            part([1.9, 12.0, 0.0], NO_ROT, vec![leg(true)]),   // left_leg
        ],
    }
}

/// Enderman (beta.5.6), jar `EndermanModel.createBodyLayer` (`hee.e`,
/// 64×32): head 8³@(0,0) at pivot (0,-13,0) with a -0.5-inflate hat
/// box @(0,16), body 8×12×4@(32,16) at (0,-14,0), and 2×30×2 arms/
/// legs all at texOffs(56,0) (left pair mirrored). 7 parts, flattened
/// from the jar's head→hat nesting (same pivot).
fn enderman_model() -> EntityModel {
    let limb = |mirror: bool| bx([-1.0, -2.0, -1.0], [2.0, 30.0, 2.0], [56, 0, 64, 32], mirror);
    let leg = |mirror: bool| bx([-1.0, 0.0, -1.0], [2.0, 30.0, 2.0], [56, 0, 64, 32], mirror);
    EntityModel {
        parts: vec![
            part(
                [0.0, -13.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)],
            ), // head
            part(
                [0.0, -13.0, 0.0],
                NO_ROT,
                vec![bx_deformed(
                    [-4.0, -8.0, -4.0],
                    [8.0, 8.0, 8.0],
                    [0, 16, 32, 32],
                    -0.5,
                )],
            ), // hat
            part(
                [0.0, -14.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [32, 16, 56, 32], false)],
            ), // body
            part([-5.0, -12.0, 0.0], NO_ROT, vec![limb(false)]), // right_arm
            part([5.0, -12.0, 0.0], NO_ROT, vec![limb(true)]),  // left_arm
            part([-2.0, -5.0, 0.0], NO_ROT, vec![leg(false)]),  // right_leg
            part([2.0, -5.0, 0.0], NO_ROT, vec![leg(true)]),    // left_leg
        ],
    }
}

/// Witch (beta.5.6), jar `WitchModel.createPartDefinition` (`hft.e`,
/// 64×128) on the villager base (`hgd.e`): head 8×10×8@(0,0), nose
/// 2×4×2@(24,0) at (0,-2,0) with the -0.25-inflate mole, robe body
/// 8×12×6@(16,20) + jacket 8×20×6@(0,38) inflate 0.5, crossed arms,
/// 4×12×4 legs — plus the 4-segment hat chain (brim @(0,64) 10×2×10,
/// then 7×4×7@(0,76), 4×4×4@(0,87), 1×2×1@(0,95) inflate 0.25, each
/// tilted a notch more). Nested pivots/rotations flattened into
/// world space (rotations accumulated down the chain).
fn witch_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -10.0, -4.0], [8.0, 10.0, 8.0], [0, 0, 32, 18], false)],
            ), // head
            part(
                [-5.0, -10.03125, -5.0],
                NO_ROT,
                vec![bx([0.0, 0.0, 0.0], [10.0, 2.0, 10.0], [0, 64, 40, 76], false)],
            ), // hat (brim)
            part(
                [-3.25, -14.03125, -3.0],
                [-0.05235988, 0.0, 0.02617994],
                vec![bx([0.0, 0.0, 0.0], [7.0, 4.0, 7.0], [0, 76, 28, 87], false)],
            ), // hat2
            part(
                [-1.5, -18.03125, -1.0],
                [-0.15707976, 0.0, 0.07853982],
                vec![bx([0.0, 0.0, 0.0], [4.0, 4.0, 4.0], [0, 87, 16, 95], false)],
            ), // hat3
            part(
                [0.25, -20.03125, 1.0],
                [-0.3665193, 0.0, 0.1832596],
                vec![bx_deformed([0.0, 0.0, 0.0], [1.0, 2.0, 1.0], [0, 95, 4, 98], 0.25)],
            ), // hat4
            part(
                [0.0, -2.0, 0.0],
                NO_ROT,
                vec![bx([-1.0, -1.0, -6.0], [2.0, 4.0, 2.0], [24, 0, 32, 6], false)],
            ), // nose
            part(
                [0.0, -4.0, 0.0],
                NO_ROT,
                vec![bx_deformed([0.0, 3.0, -6.75], [1.0, 1.0, 1.0], [0, 0, 4, 2], -0.25)],
            ), // mole
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![
                    bx([-4.0, 0.0, -3.0], [8.0, 12.0, 6.0], [16, 20, 44, 38], false),
                    bx_deformed([-4.0, 0.0, -3.0], [8.0, 20.0, 6.0], [0, 38, 28, 64], 0.5),
                ],
            ), // body + jacket
            part(
                [0.0, 3.0, -1.0],
                [-0.75, 0.0, 0.0],
                vec![
                    bx([-8.0, -2.0, -2.0], [4.0, 8.0, 4.0], [44, 22, 60, 34], false),
                    bx([4.0, -2.0, -2.0], [4.0, 8.0, 4.0], [44, 22, 60, 34], true),
                    bx([-4.0, 2.0, -2.0], [8.0, 4.0, 4.0], [40, 38, 56, 46], false),
                ],
            ), // arms (crossed)
            part([-2.0, 12.0, 0.0], NO_ROT, vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 22, 16, 38], false)]), // right_leg
            part([2.0, 12.0, 0.0], NO_ROT, vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 22, 16, 38], true)]),  // left_leg
        ],
    }
}

/// Illagers (beta.5.6), jar `IllagerModel.createPartDefinition`
/// (`hep.e`, 64×64): villager-base head/body/legs with the unibrow
/// hat box @(32,0) (8×12×8 inflate 0.45 — hidden for the vindicator,
/// whose renderer never unhides it), nose, robe body and separate
/// 4×12×4 arms @(40,46). The crossed-arms part is omitted: the jar
/// swaps it against the separate arms by pose, and this builder has
/// no per-part visibility — separate arms win (they animate).
fn illager_model(with_hat: bool) -> EntityModel {
    let mut parts = vec![part(
        [0.0, 0.0, 0.0],
        NO_ROT,
        vec![bx([-4.0, -10.0, -4.0], [8.0, 10.0, 8.0], [0, 0, 32, 18], false)],
    )]; // head
    if with_hat {
        parts.push(part(
            [0.0, 0.0, 0.0],
            NO_ROT,
            vec![bx_deformed(
                [-4.0, -10.0, -4.0],
                [8.0, 12.0, 8.0],
                [32, 0, 64, 20],
                0.45,
            )],
        )); // hat
    }
    parts.push(part(
        [0.0, -2.0, 0.0],
        NO_ROT,
        vec![bx([-1.0, -1.0, -6.0], [2.0, 4.0, 2.0], [24, 0, 32, 6], false)],
    )); // nose
    parts.push(part(
        [0.0, 0.0, 0.0],
        NO_ROT,
        vec![
            bx([-4.0, 0.0, -3.0], [8.0, 12.0, 6.0], [16, 20, 44, 38], false),
            bx_deformed([-4.0, 0.0, -3.0], [8.0, 20.0, 6.0], [0, 38, 28, 64], 0.5),
        ],
    )); // body + robe
    parts.push(part(
        [-5.0, 2.0, 0.0],
        NO_ROT,
        vec![bx([-3.0, -2.0, -2.0], [4.0, 12.0, 4.0], [40, 46, 56, 62], false)],
    )); // right_arm
    parts.push(part(
        [5.0, 2.0, 0.0],
        NO_ROT,
        vec![bx([-1.0, -2.0, -2.0], [4.0, 12.0, 4.0], [40, 46, 56, 62], true)],
    )); // left_arm
    parts.push(part(
        [-2.0, 12.0, 0.0],
        NO_ROT,
        vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 22, 16, 38], false)],
    )); // right_leg
    parts.push(part(
        [2.0, 12.0, 0.0],
        NO_ROT,
        vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 22, 16, 38], true)],
    )); // left_leg
    EntityModel { parts }
}

/// Warden (beta.5.6), jar `WardenModel.createPartDefinition` (`hfr.a`,
/// 128×128): nested bone(0,24)→body(0,-21)→head(0,-13) chain plus
/// ribcage planes (9×21×0), tendril planes (16×16×0), 8×28×8 arms
/// and 6×13×6 legs — pivots accumulated to world model space here.
fn warden_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 3.0, 0.0],
                NO_ROT,
                vec![bx([-9.0, -13.0, -4.0], [18.0, 21.0, 11.0], [0, 0, 58, 32], false)],
            ), // body
            part(
                [-7.0, 1.0, -4.0],
                NO_ROT,
                vec![bx([-2.0, -11.0, -0.1], [9.0, 21.0, 0.0], [90, 11, 108, 32], false)],
            ), // right_ribcage
            part(
                [7.0, 1.0, -4.0],
                NO_ROT,
                vec![bx([-7.0, -11.0, -0.1], [9.0, 21.0, 0.0], [90, 11, 108, 32], true)],
            ), // left_ribcage
            part(
                [0.0, -10.0, 0.0],
                NO_ROT,
                vec![bx([-8.0, -16.0, -5.0], [16.0, 16.0, 10.0], [0, 32, 52, 58], false)],
            ), // head
            part(
                [-8.0, -22.0, 0.0],
                NO_ROT,
                vec![bx([-16.0, -13.0, 0.0], [16.0, 16.0, 0.0], [52, 32, 84, 48], false)],
            ), // right_tendril
            part(
                [8.0, -22.0, 0.0],
                NO_ROT,
                vec![bx([0.0, -13.0, 0.0], [16.0, 16.0, 0.0], [58, 0, 90, 16], false)],
            ), // left_tendril
            part(
                [-13.0, -10.0, 1.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -4.0], [8.0, 28.0, 8.0], [44, 50, 76, 86], false)],
            ), // right_arm
            part(
                [13.0, -10.0, 1.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -4.0], [8.0, 28.0, 8.0], [0, 58, 32, 94], false)],
            ), // left_arm
            part(
                [-5.9, 11.0, 0.0],
                NO_ROT,
                vec![bx([-3.1, 0.0, -3.0], [6.0, 13.0, 6.0], [76, 48, 100, 67], false)],
            ), // right_leg
            part(
                [5.9, 11.0, 0.0],
                NO_ROT,
                vec![bx([-2.9, 0.0, -3.0], [6.0, 13.0, 6.0], [76, 76, 100, 95], false)],
            ), // left_leg
        ],
    }
}

/// Wolf (v1.1.9), jar `WolfModel.createBodyLayer` (`hcw.a`, 64x32):
/// head 6x6x4@(0,0) at (-1,13.5,-7) with ears 2x2x1@(16,14) at x +-2 and
/// muzzle 3x3x4@(0,10); body 6x9x6@(18,14) pivot (0,14,2) tilted 90deg;
/// mane 8x6x7@(21,0) pivot (-1,14,-3) tilted 90deg; legs 2x8x2@(0,18) at
/// (+-?,16,7/-4); tail 2x8x2@(9,18) pivot (-1,12,8) tilted 0.628.
fn wolf_model() -> EntityModel {
    let leg = |mirror: bool| bx([0.0, 0.0, -1.0], [2.0, 8.0, 2.0], [0, 18, 8, 28], mirror);
    EntityModel {
        parts: vec![
            part(
                [-1.0, 13.5, -7.0],
                NO_ROT,
                vec![
                    bx([-2.0, -3.0, -2.0], [6.0, 6.0, 4.0], [0, 0, 20, 10], false),
                    bx([-2.0, -5.0, 0.0], [2.0, 2.0, 1.0], [16, 14, 22, 17], false),
                    bx([2.0, -5.0, 0.0], [2.0, 2.0, 1.0], [16, 14, 22, 17], false),
                    bx([-0.5, -0.001, -5.0], [3.0, 3.0, 4.0], [0, 10, 14, 17], false),
                ],
            ),
            part(
                [0.0, 14.0, 2.0],
                [1.5707964, 0.0, 0.0],
                vec![bx([-3.0, -2.0, -3.0], [6.0, 9.0, 6.0], [18, 14, 42, 29], false)],
            ),
            part(
                [-1.0, 14.0, -3.0],
                [1.5707964, 0.0, 0.0],
                vec![bx([-3.0, -3.0, -3.0], [8.0, 6.0, 7.0], [21, 0, 51, 13], false)],
            ),
            part([-2.5, 16.0, 7.0], NO_ROT, vec![leg(true)]),
            part([0.5, 16.0, 7.0], NO_ROT, vec![leg(false)]),
            part([-2.5, 16.0, -4.0], NO_ROT, vec![leg(true)]),
            part([0.5, 16.0, -4.0], NO_ROT, vec![leg(false)]),
            part(
                [-1.0, 12.0, 8.0],
                [0.62831855, 0.0, 0.0],
                vec![bx([0.0, 0.0, -1.0], [2.0, 8.0, 2.0], [9, 18, 17, 28], false)],
            ),
        ],
    }
}

/// Villager (v1.2.0), jar `VillagerModel.e` (`hgd.e`, 64x64): head
/// 8x10x8@(0,0) with 0.51-inflated hat@(32,0) and nose 2x4x2@(24,0),
/// body 8x12x6@(16,20) + 0.5 jacket@(0,38), arms at (0,3,-1) tilted
/// -0.75 rad (8x6x4 sleeves plus the crossed 8x4x4 hands@(40,38)),
/// legs 4x12x4@(0,22) at +-2.
fn villager_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![
                    bx([-4.0, -10.0, -4.0], [8.0, 10.0, 8.0], [0, 0, 32, 18], false),
                    bx_deformed([-4.0, -10.0, -4.0], [8.0, 10.0, 8.0], [32, 0, 64, 18], 0.51),
                    bx([-1.0, -1.0, -6.0], [2.0, 4.0, 2.0], [24, 0, 32, 6], false),
                ],
            ),
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![
                    bx([-4.0, 0.0, -3.0], [8.0, 12.0, 6.0], [16, 20, 44, 38], false),
                    bx_deformed([-4.0, 0.0, -3.0], [8.0, 20.0, 6.0], [0, 38, 28, 64], 0.5),
                ],
            ),
            part(
                [0.0, 3.0, -1.0],
                [-0.75, 0.0, 0.0],
                vec![
                    bx([-8.0, -2.0, -2.0], [4.0, 8.0, 4.0], [44, 22, 60, 34], false),
                    bx([4.0, -2.0, -2.0], [4.0, 8.0, 4.0], [44, 22, 60, 34], true),
                    bx([-4.0, 2.0, -2.0], [8.0, 4.0, 4.0], [40, 38, 64, 46], false),
                ],
            ),
            part(
                [-2.0, 12.0, 0.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 22, 16, 38], false)],
            ),
            part(
                [2.0, 12.0, 0.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 22, 16, 38], true)],
            ),
        ],
    }
}

/// Iron golem (v1.2.0), jar `IronGolemModel.a` (`hbr.a`, 128x128): head
/// 8x10x8@(0,0) + nose, body 18x12x11@(0,40) + 0.5 overlay@(0,70), arms
/// 4x30x6@(60,21)/(60,58), legs 6x16x5@(37,0)/(60,0), pivots from the jar.
fn iron_golem_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, -7.0, -2.0],
                NO_ROT,
                vec![
                    bx([-4.0, -12.0, -5.5], [8.0, 10.0, 8.0], [0, 0, 32, 18], false),
                    bx([-1.0, -5.0, -7.5], [2.0, 4.0, 2.0], [24, 0, 32, 6], false),
                ],
            ),
            part(
                [0.0, -7.0, 0.0],
                NO_ROT,
                vec![
                    bx([-9.0, -2.0, -6.0], [18.0, 12.0, 11.0], [0, 40, 58, 63], false),
                    bx_deformed([-4.5, 10.0, -3.0], [9.0, 5.0, 6.0], [0, 70, 30, 81], 0.5),
                ],
            ),
            part(
                [0.0, -7.0, 0.0],
                NO_ROT,
                vec![bx([-13.0, -2.5, -3.0], [4.0, 30.0, 6.0], [60, 21, 80, 57], false)],
            ),
            part(
                [0.0, -7.0, 0.0],
                NO_ROT,
                vec![bx([9.0, -2.5, -3.0], [4.0, 30.0, 6.0], [60, 58, 80, 94], true)],
            ),
            part(
                [-4.0, 11.0, 0.0],
                NO_ROT,
                vec![bx([-3.5, -3.0, -3.0], [6.0, 16.0, 5.0], [37, 0, 59, 21], false)],
            ),
            part(
                [5.0, 11.0, 0.0],
                NO_ROT,
                vec![bx([-3.5, -3.0, -3.0], [6.0, 16.0, 5.0], [60, 0, 82, 21], true)],
            ),
        ],
    }
}

/// Fox (v1.1.13), jar `FoxModel.a` (`hbg.a`, 48x32): head 8x6x6@(1,5) at
/// (-1,16.5,-3) with 2x2x1 ears@(8,1)/(15,1) and nose 4x2x3@(6,18),
/// body 6x11x6@(24,15) pivot (0,16,-6) tilted 90deg, legs 2x6x2@
/// (4,24)/(13,24) at +-1/-5, tail 4x9x5@(30,0) behind the body.
fn fox_model() -> EntityModel {
    let left_leg = || bx([2.0, 0.5, -1.0], [2.0, 6.0, 2.0], [4, 24, 12, 32], false);
    let right_leg = || bx([2.0, 0.5, -1.0], [2.0, 6.0, 2.0], [13, 24, 21, 32], false);
    EntityModel {
        parts: vec![
            part(
                [-1.0, 16.5, -3.0],
                NO_ROT,
                vec![
                    bx([-3.0, -2.0, -5.0], [8.0, 6.0, 6.0], [1, 5, 29, 17], false),
                    bx([-3.0, -4.0, -4.0], [2.0, 2.0, 1.0], [8, 1, 14, 4], false),
                    bx([3.0, -4.0, -4.0], [2.0, 2.0, 1.0], [15, 1, 21, 4], false),
                    bx([-1.0, 2.01, -8.0], [4.0, 2.0, 3.0], [6, 18, 20, 23], false),
                ],
            ),
            part(
                [0.0, 16.0, -6.0],
                [1.5707964, 0.0, 0.0],
                vec![bx([-3.0, 3.999, -3.5], [6.0, 11.0, 6.0], [24, 15, 48, 32], false)],
            ),
            part([-5.0, 17.5, 7.0], NO_ROT, vec![right_leg()]),
            part([-1.0, 17.5, 7.0], NO_ROT, vec![left_leg()]),
            part([-5.0, 17.5, 0.0], NO_ROT, vec![right_leg()]),
            part([-1.0, 17.5, 0.0], NO_ROT, vec![left_leg()]),
            part(
                [-4.0, 17.0, 9.0],
                [1.5707964, 0.0, 0.0],
                vec![bx([2.0, 0.0, -1.0], [4.0, 9.0, 5.0], [30, 0, 48, 14], false)],
            ),
        ],
    }
}

/// Rabbit (v1.1.14), jar `RabbitModel.a` (`hcl.a`, 64x32): head 5x4x5@
/// (32,0) at (0,16,-1) with 2x5x1 ears@(52,0)/(58,0) and nose
/// 1x1x1@(32,9), body 6x5x10@(0,0) pivot (0,19,8) tilted -0.35, front
/// legs 2x7x2@(8,15)/(0,15), hind legs 2x4x5@(30,15)/(16,15) tilted
/// -0.37 (feet merged into the leg part) and tail 3x3x2@(52,6).
fn rabbit_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 16.0, -1.0],
                NO_ROT,
                vec![
                    bx([-2.5, -4.0, -5.0], [5.0, 4.0, 5.0], [32, 0, 52, 9], false),
                    bx([-2.5, -9.0, -1.0], [2.0, 5.0, 1.0], [52, 0, 58, 6], false),
                    bx([0.5, -9.0, -1.0], [2.0, 5.0, 1.0], [58, 0, 64, 6], false),
                    bx([-0.5, -2.5, -5.5], [1.0, 1.0, 1.0], [32, 9, 36, 11], false),
                ],
            ),
            part(
                [0.0, 19.0, 8.0],
                [-0.34906584, 0.0, 0.0],
                vec![bx([-3.0, -2.0, -10.0], [6.0, 5.0, 10.0], [0, 0, 32, 15], false)],
            ),
            part(
                [3.0, 17.5, 3.7],
                [-0.36651915, 0.0, 0.0],
                vec![bx([-1.0, 0.0, 0.0], [2.0, 4.0, 5.0], [30, 15, 44, 24], false)],
            ),
            part(
                [-3.0, 17.5, 3.7],
                [-0.36651915, 0.0, 0.0],
                vec![bx([-1.0, 0.0, 0.0], [2.0, 4.0, 5.0], [16, 15, 30, 24], false)],
            ),
            part(
                [3.0, 17.0, -1.0],
                [-0.19198622, 0.0, 0.0],
                vec![bx([-1.0, 0.0, -1.0], [2.0, 7.0, 2.0], [8, 15, 16, 24], false)],
            ),
            part(
                [-3.0, 17.0, -1.0],
                [-0.19198622, 0.0, 0.0],
                vec![bx([-1.0, 0.0, -1.0], [2.0, 7.0, 2.0], [0, 15, 8, 24], false)],
            ),
            part(
                [0.0, 20.0, 7.0],
                [-0.3490659, 0.0, 0.0],
                vec![bx([-1.5, -1.5, 0.0], [3.0, 3.0, 2.0], [52, 6, 62, 11], false)],
            ),
            // Hind feet are children of the legs with the opposite tilt
            // (jar hdi.b(0.36651915)), flattened into their own parts.
            part(
                [3.0, 17.5, 3.7],
                [0.0, 0.0, 0.0],
                vec![bx([-1.0, 5.5, -3.7], [2.0, 1.0, 7.0], [26, 24, 44, 32], false)],
            ),
            part(
                [-3.0, 17.5, 3.7],
                [0.0, 0.0, 0.0],
                vec![bx([-1.0, 5.5, -3.7], [2.0, 1.0, 7.0], [8, 24, 26, 32], false)],
            ),
        ],
    }
}

/// Bat (v1.1.15), jar `BatModel.a` (`gzs.a`, 32x32): head 4x3x2@(0,7) at
/// (0,17,0) with ear plates 3x5x0@(1,15)/(8,15), body 3x5x2@(0,0), wings
/// 2x7x0@(12,0)/(12,7) with 6x8x0 tips@(16,0)/(16,8), feet 3x2x0@(16,16).
/// Child pivots are folded into the flattened parts.
fn bat_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 17.0, 0.0],
                NO_ROT,
                vec![
                    bx([-2.0, -3.0, -1.0], [4.0, 3.0, 2.0], [0, 7, 12, 12], false),
                    bx([-4.0, -6.0, 0.0], [3.0, 5.0, 0.0], [1, 15, 7, 20], false),
                    bx([1.0, -6.0, 0.0], [3.0, 5.0, 0.0], [8, 15, 14, 20], false),
                ],
            ),
            part(
                [0.0, 17.0, 0.0],
                NO_ROT,
                vec![bx([-1.5, 0.0, -1.0], [3.0, 5.0, 2.0], [0, 0, 10, 7], false)],
            ),
            part(
                [-1.5, 17.0, 0.0],
                NO_ROT,
                vec![
                    bx([-2.0, -2.0, 0.0], [2.0, 7.0, 0.0], [12, 0, 16, 7], false),
                    bx([-8.0, -2.0, 0.0], [6.0, 8.0, 0.0], [16, 0, 28, 8], false),
                ],
            ),
            part(
                [1.5, 17.0, 0.0],
                NO_ROT,
                vec![
                    bx([0.0, -2.0, 0.0], [2.0, 7.0, 0.0], [12, 7, 16, 14], false),
                    bx([2.0, -2.0, 0.0], [6.0, 8.0, 0.0], [16, 8, 28, 16], false),
                ],
            ),
            part(
                [0.0, 22.0, 0.0],
                NO_ROT,
                vec![bx([-1.5, 0.0, 0.0], [3.0, 2.0, 0.0], [16, 16, 22, 18], false)],
            ),
        ],
    }
}

/// Bee (v1.1.16), jar `BeeModel.a` (`haa.a`, 64x64): body 7x7x10@(0,0)
/// at (0,19,0) with stinger 0x1x2@(26,7) and antennae 1x2x3@(2,0)/(2,3),
/// wings 9x0x6@(0,18) at (+-1.5,15,-3) tilted +-0.26, legs 7x2x0@(26,1)/
/// (26,3)/(26,5) at (1.5,22,-2/0/2).
fn bee_model() -> EntityModel {
    let leg = |uv: [u16; 4]| bx([-5.0, 0.0, 0.0], [7.0, 2.0, 0.0], uv, false);
    EntityModel {
        parts: vec![
            part(
                [0.0, 19.0, 0.0],
                NO_ROT,
                vec![
                    bx([-3.5, -4.0, -5.0], [7.0, 7.0, 10.0], [0, 0, 34, 17], false),
                    bx([0.0, -1.0, 5.0], [0.0, 1.0, 2.0], [26, 7, 30, 10], false),
                    bx([1.5, -2.0, -3.0], [1.0, 2.0, 3.0], [2, 0, 10, 5], false),
                    bx([-2.5, -2.0, -3.0], [1.0, 2.0, 3.0], [2, 3, 10, 8], false),
                ],
            ),
            part(
                [-1.5, 15.0, -3.0],
                [0.0, -0.2618, 0.0],
                vec![bx([-9.0, 0.0, 0.0], [9.0, 0.0, 6.0], [0, 18, 30, 24], false)],
            ),
            part(
                [1.5, 15.0, -3.0],
                [0.0, 0.2618, 0.0],
                vec![bx([0.0, 0.0, 0.0], [9.0, 0.0, 6.0], [0, 18, 30, 24], true)],
            ),
            part([1.5, 22.0, -2.0], NO_ROT, vec![leg([26, 1, 40, 3])]),
            part([1.5, 22.0, 0.0], NO_ROT, vec![leg([26, 3, 40, 5])]),
            part([1.5, 22.0, 2.0], NO_ROT, vec![leg([26, 5, 40, 7])]),
        ],
    }
}

/// Squid (v1.1.17), jar `SquidModel.a` (`hcs.a`, 64x32): body
/// 12x16x12@(0,0) at (0,8,0) inflated 0.02, plus eight tentacles
/// 2x18x2@(48,0) on a ring of radius 5 at y=15, each yawed to its angle.
fn squid_model() -> EntityModel {
    let mut parts = vec![part(
        [0.0, 8.0, 0.0],
        NO_ROT,
        vec![bx_deformed([-6.0, -8.0, -6.0], [12.0, 16.0, 12.0], [0, 0, 48, 28], 0.02)],
    )];
    for i in 0..8 {
        let theta = i as f32 * std::f32::consts::PI * 2.0 / 8.0;
        let x = theta.cos() * 5.0;
        let z = theta.sin() * 5.0;
        let yaw = i as f32 * std::f32::consts::PI * -2.0 / 8.0 + 1.5707964;
        parts.push(part(
            [x, 15.0, z],
            [0.0, yaw, 0.0],
            vec![bx([-1.0, 0.0, -1.0], [2.0, 18.0, 2.0], [48, 0, 56, 20], false)],
        ));
    }
    EntityModel { parts }
}

/// Polar bear (v1.1.18), jar `PolarBearModel.a` (`hcj.a`, 128x64): head
/// 7x7x7@(0,0) at (0,10,-16) with mouth 5x3x3@(0,44) and 2x2x1 ears@
/// (26,0), body 14x14x11@(0,19) + 12x12x10@(39,0) pivot (-2,9,12)
/// tilted 90deg, legs 4x10x8@(50,22) hind at +-4.5 and 4x10x6@(50,40)
/// front at +-3.5.
fn polar_bear_model() -> EntityModel {
    let hind = || bx([-2.0, 0.0, -2.0], [4.0, 10.0, 8.0], [50, 22, 74, 40], false);
    let front = || bx([-2.0, 0.0, -2.0], [4.0, 10.0, 6.0], [50, 40, 70, 56], false);
    EntityModel {
        parts: vec![
            part(
                [0.0, 10.0, -16.0],
                NO_ROT,
                vec![
                    bx([-3.5, -3.0, -3.0], [7.0, 7.0, 7.0], [0, 0, 28, 14], false),
                    bx([-2.5, 1.0, -6.0], [5.0, 3.0, 3.0], [0, 44, 16, 50], false),
                    bx([-4.5, -4.0, -1.0], [2.0, 2.0, 1.0], [26, 0, 32, 3], false),
                    bx([2.5, -4.0, -1.0], [2.0, 2.0, 1.0], [26, 0, 32, 3], true),
                ],
            ),
            part(
                [-2.0, 9.0, 12.0],
                [1.5707964, 0.0, 0.0],
                vec![
                    bx([-5.0, -13.0, -7.0], [14.0, 14.0, 11.0], [0, 19, 50, 44], false),
                    bx([-4.0, -25.0, -7.0], [12.0, 12.0, 10.0], [39, 0, 83, 22], false),
                ],
            ),
            part([-4.5, 14.0, 6.0], NO_ROT, vec![hind()]),
            part([4.5, 14.0, 6.0], NO_ROT, vec![hind()]),
            part([-3.5, 14.0, -8.0], NO_ROT, vec![front()]),
            part([3.5, 14.0, -8.0], NO_ROT, vec![front()]),
        ],
    }
}

/// Goat (v1.1.19), jar `GoatModel.a` (`hbo.a`, 64x64): head at
/// (1,14,0) with 3x2x1 ears@(2,61), goatee 0x7x5@(23,52), horns 2x7x2@
/// (12,55) as own parts, nose 5x7x10@(34,46) tilted 0.96; body
/// 9x11x16@(1,1) + 11x14x11@(0,28); legs 3x6x3@(36/49,29) hind and
/// 3x10x3@(49/35,2) front at the jar pivots.
fn goat_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [1.0, 14.0, 0.0],
                NO_ROT,
                vec![
                    bx([-6.0, -11.0, -10.0], [3.0, 2.0, 1.0], [2, 61, 10, 64], false),
                    bx([2.0, -11.0, -10.0], [3.0, 2.0, 1.0], [2, 61, 10, 64], true),
                    bx([-0.5, -3.0, -14.0], [0.0, 7.0, 5.0], [23, 52, 33, 64], false),
                ],
            ),
            part([0.0, 0.0, 0.0], NO_ROT, vec![bx([-0.01, -16.0, -10.0], [2.0, 7.0, 2.0], [12, 55, 20, 64], false)]),
            part([0.0, 0.0, 0.0], NO_ROT, vec![bx([-2.99, -16.0, -10.0], [2.0, 7.0, 2.0], [12, 55, 20, 64], false)]),
            part(
                [1.0, 6.0, -8.0],
                [0.9599, 0.0, 0.0],
                vec![bx([-3.0, -4.0, -8.0], [5.0, 7.0, 10.0], [34, 46, 64, 63], false)],
            ),
            part(
                [0.0, 24.0, 0.0],
                NO_ROT,
                vec![
                    bx([-4.0, -17.0, -7.0], [9.0, 11.0, 16.0], [1, 1, 51, 28], false),
                    bx([-5.0, -18.0, -8.0], [11.0, 14.0, 11.0], [0, 28, 44, 53], false),
                ],
            ),
            part([1.0, 14.0, 4.0], NO_ROT, vec![bx([0.0, 4.0, 0.0], [3.0, 6.0, 3.0], [36, 29, 48, 38], false)]),
            part([-3.0, 14.0, 4.0], NO_ROT, vec![bx([0.0, 4.0, 0.0], [3.0, 6.0, 3.0], [49, 29, 61, 38], false)]),
            part([1.0, 14.0, -6.0], NO_ROT, vec![bx([0.0, 0.0, 0.0], [3.0, 10.0, 3.0], [49, 2, 61, 15], false)]),
            part([-3.0, 14.0, -6.0], NO_ROT, vec![bx([0.0, 0.0, 0.0], [3.0, 10.0, 3.0], [35, 2, 47, 15], false)]),
        ],
    }
}

/// Parrot (v1.1.21), jar `ParrotModel.a` (`hce.a`, 32x32): body
/// 3x6x3@(2,8) tilted 0.49 at (0,16.5,-3), tail 3x4x1@(22,1), wings
/// 1x5x3@(19,8) at +-1.5, head 2x3x2@(2,2) at (0,15.69,-2.76) carrying
/// the 2x1x4 crown, two beaks and the 0x5x4 crest, legs 1x2x1@(14,18).
fn parrot_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 16.5, -3.0],
                [0.4937, 0.0, 0.0],
                vec![bx([-1.5, 0.0, -1.5], [3.0, 6.0, 3.0], [2, 8, 14, 17], false)],
            ),
            part(
                [0.0, 21.07, 1.16],
                [1.015, 0.0, 0.0],
                vec![bx([-1.5, -1.0, -1.0], [3.0, 4.0, 1.0], [22, 1, 30, 6], false)],
            ),
            part(
                [1.5, 16.94, -2.76],
                [-0.6981, -3.1415927, 0.0],
                vec![bx([-0.5, 0.0, -1.5], [1.0, 5.0, 3.0], [19, 8, 27, 16], false)],
            ),
            part(
                [-1.5, 16.94, -2.76],
                [-0.6981, -3.1415927, 0.0],
                vec![bx([-0.5, 0.0, -1.5], [1.0, 5.0, 3.0], [19, 8, 27, 16], false)],
            ),
            part(
                [0.0, 15.69, -2.76],
                NO_ROT,
                vec![
                    bx([-1.0, -1.5, -1.0], [2.0, 3.0, 2.0], [2, 2, 10, 7], false),
                    bx([-1.0, -2.5, -3.0], [2.0, 1.0, 4.0], [10, 0, 22, 5], false),
                    bx([-0.5, -2.0, -2.0], [1.0, 2.0, 1.0], [11, 7, 15, 10], false),
                    bx([-0.5, -1.75, -2.95], [1.0, 2.0, 1.0], [16, 7, 20, 10], false),
                    bx([0.0, -6.15, -1.85], [0.0, 5.0, 4.0], [2, 18, 10, 27], false),
                ],
            ),
            part(
                [1.0, 22.0, -1.05],
                [-0.0299, 0.0, 0.0],
                vec![bx([-0.5, 0.0, -0.5], [1.0, 2.0, 1.0], [14, 18, 18, 21], false)],
            ),
            part(
                [-1.0, 22.0, -1.05],
                [-0.0299, 0.0, 0.0],
                vec![bx([-0.5, 0.0, -0.5], [1.0, 2.0, 1.0], [14, 18, 18, 21], false)],
            ),
        ],
    }
}

/// Turtle (v1.1.23), jar `TurtleModel.a` (`hcu.a`, 128x64): head 6x5x6@
/// (3,0) at (0,19,-10), shell 19x20x6@(7,37) + belly 11x18x3@(31,1) +
/// plastron 9x18x1@(70,33) on the body pivot (0,11,-10) tilted 90deg,
/// hind flippers 4x1x10@(1,23)/(1,12) at +-3.5, front flippers
/// 13x1x5@(27,30)/(27,24) at +-5.
fn turtle_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 19.0, -10.0],
                NO_ROT,
                vec![bx([-3.0, -1.0, -3.0], [6.0, 5.0, 6.0], [3, 0, 27, 11], false)],
            ),
            part(
                [0.0, 11.0, -10.0],
                [1.5707964, 0.0, 0.0],
                vec![
                    bx([-9.5, 3.0, -10.0], [19.0, 20.0, 6.0], [7, 37, 57, 63], false),
                    bx([-5.5, 3.0, -13.0], [11.0, 18.0, 3.0], [31, 1, 59, 22], false),
                    bx([-4.5, 3.0, -14.0], [9.0, 18.0, 1.0], [70, 33, 90, 52], false),
                ],
            ),
            part(
                [-3.5, 22.0, 11.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, 0.0], [4.0, 1.0, 10.0], [1, 23, 29, 34], false)],
            ),
            part(
                [3.5, 22.0, 11.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, 0.0], [4.0, 1.0, 10.0], [1, 12, 29, 23], false)],
            ),
            part(
                [-5.0, 21.0, -4.0],
                NO_ROT,
                vec![bx([-13.0, 0.0, -2.0], [13.0, 1.0, 5.0], [27, 30, 63, 36], false)],
            ),
            part(
                [5.0, 21.0, -4.0],
                NO_ROT,
                vec![bx([0.0, 0.0, -2.0], [13.0, 1.0, 5.0], [27, 24, 63, 30], false)],
            ),
        ],
    }
}

/// Dolphin (v1.1.23), jar `DolphinModel.a` (`han.a`, 64x64): body
/// 8x7x13@(22,0) at (0,22,-5) with dorsal fin 1x4x5@(51,0), side fins
/// 1x4x7@(48,20), tail 4x5x11@(0,19) with 10x1x6 fin@(19,20), head
/// 8x7x6@(0,0) and nose 2x2x4@(0,13).
fn dolphin_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 22.0, -5.0],
                NO_ROT,
                vec![bx([-4.0, -7.0, 0.0], [8.0, 7.0, 13.0], [22, 0, 64, 20], false)],
            ),
            part(
                [0.0, 22.0, -5.0],
                [1.0471976, 0.0, 0.0],
                vec![bx([-0.5, 0.0, 8.0], [1.0, 4.0, 5.0], [51, 0, 63, 9], false)],
            ),
            part(
                [2.0, 20.0, -1.0],
                [1.0471976, 0.0, 2.0943952],
                vec![bx([-0.5, -4.0, 0.0], [1.0, 4.0, 7.0], [48, 20, 64, 31], false)],
            ),
            part(
                [-2.0, 20.0, -1.0],
                [1.0471976, 0.0, -2.0943952],
                vec![bx([-0.5, -4.0, 0.0], [1.0, 4.0, 7.0], [48, 20, 64, 31], true)],
            ),
            part(
                [0.0, 19.5, 6.0],
                [-0.10471976, 0.0, 0.0],
                vec![
                    bx([-2.0, -2.5, 0.0], [4.0, 5.0, 11.0], [0, 19, 26, 35], false),
                    bx([-5.0, -0.5, 9.0], [10.0, 1.0, 6.0], [19, 20, 51, 27], false),
                ],
            ),
            part(
                [0.0, 18.0, -8.0],
                NO_ROT,
                vec![
                    bx([-4.0, -3.0, -3.0], [8.0, 7.0, 6.0], [0, 0, 28, 13], false),
                    bx([-1.0, 2.0, -7.0], [2.0, 2.0, 4.0], [0, 13, 12, 19], false),
                ],
            ),
        ],
    }
}

pub fn model_for(kind: EntityKind) -> EntityModel {
    match kind {
        EntityKind::Pig => pig_model(),
        EntityKind::Cow => cow_model(),
        EntityKind::Sheep => sheep_model(),
        EntityKind::Chicken => chicken_model(),
        EntityKind::PlayerWide => player_model(false),
        // beta.5.6: per-species official geometry from the 1.21.11 jar
        // model classes (zombie = stripped humanoid, skeleton = thin
        // limbs, wither = skeleton ×1.2, enderman/witch/illager/warden
        // bespoke; see the model fns above).
        EntityKind::Zombie | EntityKind::Husk | EntityKind::Drowned => zombie_model(),
        EntityKind::Skeleton | EntityKind::Stray | EntityKind::Bogged => skeleton_model(),
        EntityKind::WitherSkeleton => wither_skeleton_model(),
        EntityKind::Enderman => enderman_model(),
        EntityKind::Witch => witch_model(),
        EntityKind::Pillager | EntityKind::Evoker => illager_model(true),
        EntityKind::Vindicator => illager_model(false),
        EntityKind::Warden => warden_model(),
        EntityKind::Creeper => creeper_model(),
        EntityKind::Spider | EntityKind::CaveSpider => spider_model(),
        EntityKind::Slime => slime_model(),
        EntityKind::MagmaCube => magma_cube_model(),
        EntityKind::Phantom => phantom_model(),
        EntityKind::Wolf => wolf_model(),
        EntityKind::Villager => villager_model(),
        EntityKind::IronGolem => iron_golem_model(),
        EntityKind::Fox => fox_model(),
        EntityKind::Rabbit => rabbit_model(),
        EntityKind::Bat => bat_model(),
        EntityKind::Bee => bee_model(),
        EntityKind::Squid => squid_model(),
        EntityKind::PolarBear => polar_bear_model(),
        EntityKind::Goat => goat_model(),
        EntityKind::Parrot => parrot_model(),
        EntityKind::Turtle => turtle_model(),
        EntityKind::Dolphin => dolphin_model(),
    }
}

/// The player model for the resolved skin variant (research §5):
/// `slim = false` is the wide model, byte-identical to
/// `model_for(EntityKind::PlayerWide)`; `slim = true` differs only in the
/// two arm boxes and their sleeves (3px wide, §5 slim table — see
/// [`player_model`]). Head/hat/body/jacket/legs/pants are identical.
pub fn model_for_player(slim: bool) -> EntityModel {
    player_model(slim)
}

/// Per-frame animation input for [`pose_at`], blended by the caller from
/// the walk-animation state (`walk_pos`/`walk_speed`, research §1),
/// attack swing progress (§6.1), head look (§2.2), age, plus the
/// species-specific drives: sheep graze countdown (§4, 40 ticks) and the
/// chicken wing flap integrator (§5). All angles in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AnimState {
    /// `WalkAnimationState.position` (already baby-scaled).
    pub walk_pos: f32,
    /// `WalkAnimationState.speed`, 0..=1.
    pub walk_speed: f32,
    /// Attack-swing progress `getAttackAnim`, 0..=1 (WHACK type only).
    pub swing: f32,
    /// Head yaw relative to the body (radians, pre-clamp).
    pub head_yaw: f32,
    /// Head pitch (radians, positive = looking up in engine terms).
    pub head_pitch: f32,
    /// Continuous age in ticks (`ageInTicks`).
    pub age_ticks: f32,
    /// Sheep graze countdown, 0..=40 (0 = not grazing).
    pub graze_tick: f32,
    /// Chicken flap phase integrator (§5 `flap`).
    pub flap: f32,
    /// Chicken flap speed 0..=1 (§5 `flapSpeed`).
    pub flap_speed: f32,
    /// Crouch (sneak) blend, 0..=1 (§2.3): 0 standing, 1 fully crouched.
    /// Rotations live in [`pose_at`]; the model-px translations the
    /// vanilla pose also carries live in [`player_crouch_offsets`].
    pub crouch: f32,
    /// `HumanoidRenderState.swimAmount` (1.21.11 jar `idy.ab`): 0 dry,
    /// 1 fully swimming. Drives the HumanoidModel swim stroke cycle.
    pub swim: f32,
    /// Zombie/Skeleton `isAggressive` render-state flag (target set):
    /// zombie arm-raise depth and the skeleton aim gate.
    pub aggressive: bool,
    /// Right arm holds an item (`HumanoidModel$ArmPose.ITEM`): walk swing
    /// damped `xRot*0.5-0.31415927`, `yRot=0` (jar `gzo` poseRightArm).
    pub holding_item: bool,
    /// Left arm holds an item (same ITEM pose on the left arm).
    pub holding_item_left: bool,
    /// Right-handed bow draw (`ArmPose.BOW_AND_ARROW`): both arms raised
    /// to `-π/2+headPitch` with the jar yRot offsets.
    pub aiming_bow: bool,
}

/// Relative-head clamp: quadruped/sheep/pig/cow ±50°, player ±50°
/// (blocking ±15° is a UI nuance not modelled in this slice) [jar §2.2].
pub const HEAD_YAW_LIMIT: f32 = 50.0 * std::f32::consts::PI / 180.0;
/// Head pitch clamp [public: entity pitch ≤ 90°].
const HEAD_PITCH_LIMIT: f32 = 90.0 * std::f32::consts::PI / 180.0;

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

/// Sheep graze position scale (§4, corrected ramp): 0 outside the window,
/// 1 on the plateau 4..=36, linear ramps at both ends counting down from 40.
fn sheep_graze_position_scale(t: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t < 4.0 {
        t / 4.0
    } else if t <= 36.0 {
        1.0
    } else {
        (40.0 - t) / 4.0
    }
}

/// Sheep graze head pitch (§4): the wobble on the plateau, the constant
/// 0.6283 rad on the ramps, and `idle_pitch` when not grazing.
/// Jar `Sheep.getHeadEatAngleScale` (`cxj.M`): `eatTick>4 && <=36` wobbles
/// `0.62831855 + 0.21991149*sin(((eatTick-4-partial)/32)*28.7)`, any
/// `eatTick>0` outside that window is the constant, else the entity pitch.
fn sheep_graze_angle_scale(t: f32, idle_pitch: f32) -> f32 {
    if t <= 0.0 {
        idle_pitch
    } else if t <= 4.0 {
        0.62831855
    } else if t <= 36.0 {
        0.62831855 + 0.21991149 * (((t - 4.0) / 32.0) * 28.7).sin()
    } else {
        0.62831855
    }
}

/// `HumanoidModel.quadraticArmUpdate` (jar `gzo.a(F)F`): `t*t - 65*t`.
/// Used by the swim stroke to sweep the arm zRot targets.
fn quadratic_arm_update(t: f32) -> f32 {
    t * t - 65.0 * t
}

/// `Mth.rotLerpRad(delta, start, target)`: lerp along the wrapped angle.
fn rot_lerp_rad(delta: f32, start: f32, target: f32) -> f32 {
    let d = (target - start + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    start + d * delta
}

/// `AnimationUtils.bobModelPart(part, age, amp)` deltas (jar `gzj.a`):
/// `(zRot, xRot)` idle-breathing sway added to an arm.
fn arm_bob_delta(age: f32, amp: f32) -> (f32, f32) {
    (
        amp * ((age * 0.09).cos() * 0.05 + 0.05),
        amp * (age * 0.067).sin() * 0.05,
    )
}

/// Per-part rotation pose (radians, XYZ, additive on the part's base
/// rotation) for `kind`, aligned with `model_for(kind).parts` order (the
/// same order `model_for_player` keeps). Formulas verified against the
/// 1.21.11 jar (`HumanoidModel`/`QuadrupedModel`/species models):
/// - shared walk engine: `ph = walk_pos * 0.6662`, `S = walk_speed`
///   (jar `* 2 * 0.5 / speedValue`, speedValue is 1 for adults here);
/// - humanoids: legs ±1.4·S antiphase, arms ±1.0·S counter-swing,
///   ITEM/BOW_AND_ARROW arm poses, WHACK swing (body twist, outQuart
///   arc), crouch, idle bob, swim strokes, zombie/skeleton overrides;
/// - quadrupeds/creeper: trot ±1.4·S, right-hind + left-front in phase;
/// - sheep: graze pitch from the angle scale (drop in `pose_offsets_at`);
/// - chicken: alternating legs, wing `zRot = ±(sin(flap)+1)·flapSpeed`;
/// - spider: yRot waves on `2·ph`, |sin| zRot terms on `ph`.
/// Model-px translations live in [`pose_offsets_at`] (sheep) and
/// [`player_crouch_offsets`] + [`player_attack_offsets`] (player).
/// Not modelled: riding pose, elytra `speedValue` divisor (always 1
/// here), STAB/spear swing type, left-arm attacks (right arm only).
pub fn pose_at(kind: EntityKind, state: &AnimState) -> Vec<[f32; 3]> {
    let model = model_for(kind);
    // Humanoid staging is 12-wide (jar order incl. overlays); the
    // skeleton-family models strip overlays to 6 parts and compact
    // at the end of their match arm below.
    // beta.5.6: enderman/witch/illager/warden carry bespoke models and
    // their own pose arms below (no 12-wide humanoid staging).
    let humanoid = matches!(
        kind,
        EntityKind::PlayerWide
            | EntityKind::Zombie
            | EntityKind::Skeleton
            | EntityKind::Husk
            | EntityKind::Drowned
            | EntityKind::Stray
            | EntityKind::Bogged
            | EntityKind::WitherSkeleton
    );
    let staging = if humanoid && model.parts.len() == 6 {
        12
    } else {
        model.parts.len()
    };
    let mut pose = vec![[0.0f32; 3]; staging];
    let ph = state.walk_pos * 0.6662;
    let s = clamp(state.walk_speed, 0.0, 1.0);
    // Head look is shared by every species (parts 0/1/2 depending on the
    // model: the head and its flattened children).
    let head_rot = [
        clamp(state.head_pitch, -HEAD_PITCH_LIMIT, HEAD_PITCH_LIMIT),
        clamp(state.head_yaw, -HEAD_YAW_LIMIT, HEAD_YAW_LIMIT),
        0.0,
    ];
    match kind {
        EntityKind::PlayerWide
        | EntityKind::Zombie
        | EntityKind::Skeleton
        | EntityKind::Husk
        | EntityKind::Drowned
        | EntityKind::Stray
        | EntityKind::Bogged
        | EntityKind::WitherSkeleton => {
            // Order: head, hat, body, jacket, right_arm, right_sleeve,
            // left_arm, left_sleeve, right_leg, right_pants, left_leg,
            // left_pants. Sequence follows jar `HumanoidModel.setupAnim`
            // (`gzo.a(idy)`): head → walk limbs → arm poses → attack
            // animation → crouch → idle bob → swim strokes → (subclass
            // zombie/skeleton arm overrides).
            let pi = std::f32::consts::PI;
            let swim = clamp(state.swim, 0.0, 1.0);
            // Head pitch blends toward -π/4 while swimming (jar: rotLerp
            // to -0.7853982 by swimAmount when not fall-flying).
            let head_pitch = if swim > 0.0 {
                rot_lerp_rad(swim, head_rot[0], -0.7853982)
            } else {
                head_rot[0]
            };
            pose[0] = [head_pitch, head_rot[1], 0.0];
            pose[4][0] = (ph + std::f32::consts::PI).cos() * s;
            pose[6][0] = ph.cos() * s;
            pose[8][0] = ph.cos() * 1.4 * s;
            pose[10][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[8][1] = 0.005;
            pose[8][2] = 0.005;
            pose[10][1] = -0.005;
            pose[10][2] = -0.005;
            // Arm poses (jar `poseRightArm`/`poseLeftArm` switches):
            // ITEM damps the walk swing, BOW_AND_ARROW raises both arms.
            if state.holding_item {
                pose[4][0] = pose[4][0] * 0.5 - 0.31415927;
                pose[4][1] = 0.0;
            }
            if state.holding_item_left {
                pose[6][0] = pose[6][0] * 0.5 - 0.31415927;
                pose[6][1] = 0.0;
            }
            if state.aiming_bow {
                let aim_x = -std::f32::consts::FRAC_PI_2 + pose[0][0];
                pose[4][1] = -0.1 + head_rot[1];
                pose[6][1] = 0.1 + head_rot[1] + 0.4;
                pose[4][0] = aim_x;
                pose[6][0] = aim_x;
            }
            // WHACK attack swing (§6.2) on the right arm. The matching
            // ±5px arm pivot offsets live in `player_attack_offsets`.
            let t = clamp(state.swing, 0.0, 1.0);
            if t > 0.0 {
                let body_yaw = (t.sqrt() * std::f32::consts::TAU).sin() * 0.2;
                let e4 = 1.0 - (1.0 - t).powi(4);
                let arc = (e4 * std::f32::consts::PI).sin();
                let u = (t * std::f32::consts::PI).sin() * (0.7 - pose[0][0]) * 0.75;
                pose[2][1] = body_yaw;
                pose[4][0] -= arc * 1.2 + u;
                pose[4][1] += body_yaw * 2.0;
                pose[4][2] += (t * std::f32::consts::PI).sin() * -0.4;
                // Jar also rolls the off arm by the body twist.
                pose[6][0] += body_yaw;
            }
            // Crouch (§2.3): body pitched forward 0.5, both arms +0.4.
            // The matching model-px translations (head/body/arms lowered,
            // legs shifted back) are in `player_crouch_offsets`.
            let crouch = clamp(state.crouch, 0.0, 1.0);
            if crouch > 0.0 {
                pose[2][0] += 0.5 * crouch;
                pose[4][0] += 0.4 * crouch;
                pose[6][0] += 0.4 * crouch;
            }
            // Idle breathing bob (`AnimationUtils.bobModelPart`, applied
            // after crouch in the jar; zombie/skeleton overrides below
            // wipe and re-apply it via `bobArms`, same net deltas).
            let (bob_z, bob_x) = arm_bob_delta(state.age_ticks, 1.0);
            pose[4][2] += bob_z;
            pose[4][0] += bob_x;
            pose[6][2] -= bob_z;
            pose[6][0] -= bob_x;
            // Swim stroke cycle (jar `gzo` swim block): phase from
            // walk_pos % 26, three sub-phases blending the arms between
            // the walk pose and raised strokes; legs kick by walk_pos/3.
            // The attacking (right) arm's factor is zeroed while swinging.
            if swim > 0.0 {
                let swim_r = if t > 0.0 { 0.0 } else { swim };
                let swim_l = swim;
                let phase = state.walk_pos.rem_euclid(26.0);
                let half_pi = std::f32::consts::FRAC_PI_2;
                if phase < 14.0 {
                    pose[6][0] = rot_lerp_rad(swim_l, pose[6][0], 0.0);
                    pose[4][0] += (0.0 - pose[4][0]) * swim_r;
                    pose[6][1] = rot_lerp_rad(swim_l, pose[6][1], pi);
                    pose[4][1] += (pi - pose[4][1]) * swim_r;
                    let sweep = 1.8707964 * quadratic_arm_update(phase)
                        / quadratic_arm_update(14.0);
                    pose[6][2] = rot_lerp_rad(swim_l, pose[6][2], pi + sweep);
                    pose[4][2] += ((pi - sweep) - pose[4][2]) * swim_r;
                } else if phase < 22.0 {
                    let f = (phase - 14.0) / 8.0;
                    pose[6][0] = rot_lerp_rad(swim_l, pose[6][0], half_pi * f);
                    pose[4][0] += (half_pi * f - pose[4][0]) * swim_r;
                    pose[6][1] = rot_lerp_rad(swim_l, pose[6][1], pi);
                    pose[4][1] += (pi - pose[4][1]) * swim_r;
                    pose[6][2] = rot_lerp_rad(swim_l, pose[6][2], 5.012389 - 1.8707964 * f);
                    pose[4][2] += ((1.2707963 + 1.8707964 * f) - pose[4][2]) * swim_r;
                } else if phase < 26.0 {
                    let f = (phase - 22.0) / 4.0;
                    let target_x = half_pi - half_pi * f;
                    pose[6][0] = rot_lerp_rad(swim_l, pose[6][0], target_x);
                    pose[4][0] += (target_x - pose[4][0]) * swim_r;
                    pose[6][1] = rot_lerp_rad(swim_l, pose[6][1], pi);
                    pose[4][1] += (pi - pose[4][1]) * swim_r;
                    pose[6][2] = rot_lerp_rad(swim_l, pose[6][2], pi);
                    pose[4][2] += (pi - pose[4][2]) * swim_r;
                }
                pose[10][0] = pose[10][0]
                    + (0.3 * (state.walk_pos * 0.33333334 + pi).sin() - pose[10][0]) * swim;
                pose[8][0] = pose[8][0]
                    + (0.3 * (state.walk_pos * 0.33333334).sin() - pose[8][0]) * swim;
            }
            // Species arm overrides run after the humanoid pose in the
            // jar (subclass setupAnim) and re-apply the bob once.
            if matches!(kind, EntityKind::Zombie | EntityKind::Husk | EntityKind::Drowned) {
                // `AnimationUtils.animateZombieArms` (jar `gzj`): both
                // arms raised forward (-π/1.5 aggressive, -π/2.25 calm),
                // attack-time dip, then bobArms.
                let base = -pi / if state.aggressive { 1.5 } else { 2.25 };
                let f7 = (t * std::f32::consts::PI).sin();
                let ease = 1.0 - (1.0 - t) * (1.0 - t);
                let f8 = (ease * std::f32::consts::PI).sin();
                let dip = f7 * 1.2 - f8 * 0.4;
                pose[4][2] = bob_z;
                pose[4][1] = -(0.1 - f7 * 0.6);
                pose[4][0] = base + dip + bob_x;
                pose[6][2] = -bob_z;
                pose[6][1] = 0.1 - f7 * 0.6;
                pose[6][0] = base + dip - bob_x;
            } else if matches!(
                kind,
                EntityKind::Skeleton | EntityKind::Stray | EntityKind::Bogged
            ) && state.aggressive
            {
                // `SkeletonModel.setupAnim` aim (jar `hfg`): arms level
                // at -π/2 with the attack-time dip, zRot zeroed, bobArms.
                let f3 = (t * std::f32::consts::PI).sin();
                let ease = 1.0 - (1.0 - t) * (1.0 - t);
                let f4 = (ease * std::f32::consts::PI).sin();
                let dip = f3 * 1.2 - f4 * 0.4;
                pose[4][2] = bob_z;
                pose[4][1] = -(0.1 - f3 * 0.6);
                pose[4][0] = -std::f32::consts::FRAC_PI_2 - dip + bob_x;
                pose[6][2] = -bob_z;
                pose[6][1] = 0.1 - f3 * 0.6;
                pose[6][0] = -std::f32::consts::FRAC_PI_2 - dip - bob_x;
            }
            // Overlay children follow their parents (same pivots).
            for (child, parent) in [(1, 0), (3, 2), (5, 4), (7, 6), (9, 8), (11, 10)] {
                pose[child] = pose[parent];
            }
            // Stripped skeleton-family models (6 parts): compact
            // the 12-wide staging pose to the base parts only.
            if model.parts.len() == 6 {
                return vec![pose[0], pose[2], pose[4], pose[6], pose[8], pose[10]];
            }
        }
        EntityKind::Enderman => {
            // Order: head, hat, body, right_arm, left_arm, right_leg,
            // left_leg. Jar `EndermanModel.setupAnim` (`hee`): after the
            // humanoid walk, every limb's xRot is halved and clamped to
            // ±0.4; the hat follows the head. (Stare arm-thrust and the
            // block-carry pose need render-state flags we don't carry;
            // aggressive gets the small outward arm roll as a stand-in.)
            pose[0] = head_rot;
            pose[1] = head_rot;
            let c04 = |v: f32| v.clamp(-0.4, 0.4);
            pose[3][0] = c04((ph + std::f32::consts::PI).cos() * s * 0.5);
            pose[4][0] = c04(ph.cos() * s * 0.5);
            pose[5][0] = c04(ph.cos() * 1.4 * s * 0.5);
            pose[6][0] = c04((ph + std::f32::consts::PI).cos() * 1.4 * s * 0.5);
            if state.aggressive {
                pose[3][2] = 0.08726646;
                pose[4][2] = -0.08726646;
            }
        }
        EntityKind::Witch => {
            // Order: head, hat, hat2, hat3, hat4, nose, mole, body
            // (+jacket boxes), arms, right_leg, left_leg. Jar
            // `WitchModel` (`hft`): head look, legs ±1.4·speed·0.5
            // shuffle, nose wiggle (sin/cos of age·0.01·(age%10),
            // 4.5°/2.5°). Hat chain and mole are flattened children —
            // they copy the head/nose pose.
            pose[0] = head_rot;
            for i in 1..=4 {
                pose[i] = head_rot;
            }
            let l1 = state.age_ticks * 0.01 * (state.age_ticks % 10.0);
            let wig_x = l1.sin() * 4.5 * std::f32::consts::PI / 180.0;
            let wig_z = l1.cos() * 2.5 * std::f32::consts::PI / 180.0;
            pose[5] = [head_rot[0] + wig_x, head_rot[1], wig_z];
            pose[6] = pose[5];
            pose[9][0] = ph.cos() * 1.4 * s * 0.5;
            pose[10][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s * 0.5;
        }
        EntityKind::Pillager | EntityKind::Vindicator | EntityKind::Evoker => {
            // Order: head, [hat], nose, body, right_arm, left_arm,
            // right_leg, left_leg. Jar `IllagerModel` (`hep`, the
            // non-celebrating branch): head look, arms ±2.0·speed·0.5,
            // legs ±1.4·speed·0.5. Hat (when present) and nose are
            // flattened head children and copy the head pose.
            let nose = if model.parts.len() == 8 { 2 } else { 1 };
            pose[0] = head_rot;
            if nose == 2 {
                pose[1] = head_rot;
            }
            pose[nose] = head_rot;
            let (r_arm, l_arm, r_leg, l_leg) = (nose + 2, nose + 3, nose + 4, nose + 5);
            pose[r_arm][0] = (ph + std::f32::consts::PI).cos() * 2.0 * s * 0.5;
            pose[l_arm][0] = ph.cos() * 2.0 * s * 0.5;
            pose[r_leg][0] = ph.cos() * 1.4 * s * 0.5;
            pose[l_leg][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s * 0.5;
            // Use animations (beta.5.6): `state.swing` carries the melee
            // WHACK for vindicator/evoker, and the crossbow draw
            // progress for the pillager (fed from the shot cooldown).
            let t = clamp(state.swing, 0.0, 1.0);
            if t > 0.0 {
                if kind == EntityKind::Pillager {
                    // Charge pose (jar `hep` pose c): both arms raised
                    // out to the sides (zRot ±135°) as the draw completes.
                    let k = (t * 3.0).min(1.0);
                    pose[r_arm][2] += 2.3561945 * k;
                    pose[l_arm][2] -= 2.3561945 * k;
                    pose[r_arm][0] = pose[r_arm][0] * (1.0 - k) - 0.35 * k;
                    pose[l_arm][0] = pose[l_arm][0] * (1.0 - k) - 0.35 * k;
                } else {
                    let arc = (t * std::f32::consts::PI).sin();
                    pose[r_arm][0] -= arc * 2.0;
                    pose[r_arm][1] -= arc * 0.35;
                }
            }
        }
        EntityKind::Warden => {
            // Order: body, right_ribcage, left_ribcage, head,
            // right_tendril, left_tendril, right_arm, left_arm,
            // right_leg, left_leg. Jar `WardenModel` (`hfr`): walk phase
            // ph3 = walkPos·0.8662, k2 = min(0.5, 3·speed), k6 = min(0.35,
            // k2); legs ±cos(ph3)·k2, arms ∓0.8·(cos/sin)·k2, body
            // pitch/roll, head sway; idle breathing sway on age·0.1;
            // tendrils swing with anger·cos(age·2.25)·π·0.1.
            let pi = std::f32::consts::PI;
            let ph3 = state.walk_pos * 0.8662;
            let k2 = (3.0 * s).min(0.5);
            let k6 = k2.min(0.35);
            let t = state.age_ticks * 0.1;
            let (sin3, cos3) = ph3.sin_cos();
            pose[3] = [
                head_rot[0] + 0.06 * t.sin() - 1.2 * sin3 * k6,
                head_rot[1],
                0.06 * t.cos() + 0.3 * sin3 * k2,
            ];
            pose[0] = [cos3 * k6 + 0.025 * t.cos(), 0.0, 0.1 * sin3 * k2 + 0.025 * t.sin()];
            // Ribcages ride on the body.
            pose[1] = pose[0];
            pose[2] = pose[0];
            pose[8][0] = cos3 * k2;
            pose[9][0] = (ph3 + pi).cos() * k2;
            pose[6][0] = -0.8 * sin3 * k2;
            pose[7][0] = -0.8 * cos3 * k2;
            let anger = if state.aggressive { 1.0 } else { 0.15 };
            let sway = anger * (state.age_ticks * 2.25).cos() * pi * 0.1;
            pose[4][0] = -sway;
            pose[5][0] = sway;
        }
        EntityKind::Creeper => {
            // Order: head, body, right_hind, left_hind, right_front,
            // left_front. Jar `CreeperModel.setupAnim` (`hea`): rightHind
            // and leftFront take cos(ph), the other diagonal antiphase —
            // the same trot as the quadrupeds.
            pose[0] = head_rot;
            pose[2][0] = ph.cos() * 1.4 * s; // right_hind
            pose[3][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s; // left_hind
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s; // right_front
            pose[5][0] = ph.cos() * 1.4 * s; // left_front
        }
        EntityKind::Spider | EntityKind::CaveSpider => {
            // Order: head, body0, body1, then leg pairs hind /
            // middle-hind / middle-front / front (right,left each).
            // Waves run on 2p (research §5.2): yRot/zRot deltas on the
            // §4 base rotations, right legs negative, left positive.
            pose[0] = head_rot;
            let p2 = ph * 2.0;
            let w = [
                p2.cos() * 0.4 * s,
                (p2 + std::f32::consts::PI).cos() * 0.4 * s,
                (p2 + std::f32::consts::FRAC_PI_2).cos() * 0.4 * s,
                (p2 + 3.0 * std::f32::consts::FRAC_PI_2).cos() * 0.4 * s,
            ];
            // Jar `SpiderModel.setupAnim` (`hfl`): the |sin| zRot terms
            // run on the single phase `ph`, not on `2*ph` like yRot.
            let a = [
                ph.sin().abs() * 0.4 * s,
                (ph + std::f32::consts::PI).sin().abs() * 0.4 * s,
                (ph + std::f32::consts::FRAC_PI_2).sin().abs() * 0.4 * s,
                (ph + 3.0 * std::f32::consts::FRAC_PI_2).sin().abs() * 0.4 * s,
            ];
            for i in 0..4 {
                let r = 3 + i * 2;
                let l = r + 1;
                pose[r][1] -= w[i];
                pose[r][2] -= a[i];
                pose[l][1] += w[i];
                pose[l][2] += a[i];
            }
        }
        EntityKind::Villager => {
            // Part order: head, body, arms, right_leg, left_leg.
            pose[0] = head_rot;
            pose[3][0] = ph.cos() * 1.4 * s * 0.5;
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s * 0.5;
        }
        EntityKind::IronGolem => {
            // Part order: head, body, right_arm, left_arm, right_leg,
            // left_leg (jar IronGolemModel.setupAnim).
            pose[0] = head_rot;
            pose[2][0] = (-0.2 + 1.5 * ph.cos()) * s;
            pose[3][0] = (-0.2 - 1.5 * ph.cos()) * s;
            pose[4][0] = -1.5 * ph.cos() * s;
            pose[5][0] = 1.5 * ph.cos() * s;
        }
        EntityKind::Turtle => {
            // Part order: head, shell (body+belly+plastron), right_hind,
            // left_hind, right_front, left_front (jar TurtleModel).
            pose[0] = head_rot;
            pose[2][0] = ph.cos() * 1.4 * s;
            pose[3][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[5][0] = ph.cos() * 1.4 * s;
        }
        EntityKind::Dolphin => {
            // Part order: body, back_fin, left_fin, right_fin, tail,
            // head (jar DolphinModel). Tail beats with the walk phase.
            pose[4][0] = ph.cos() * 0.4 * s;
        }
        EntityKind::Parrot => {
            // Part order: body, tail, left_wing, right_wing, head,
            // left_leg, right_leg (jar ParrotModel). Wings flap fast.
            pose[4] = head_rot;
            let flap = (state.age_ticks * 6.0).sin() * 0.6;
            pose[2][2] = flap;
            pose[3][2] = -flap;
        }
        EntityKind::Goat => {
            // Part order: head, horns x2, nose, body, 4 legs (jar
            // GoatModel). Legs are parts 5..9.
            pose[0] = head_rot;
            pose[5][0] = ph.cos() * 1.4 * s;
            pose[6][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[7][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[8][0] = ph.cos() * 1.4 * s;
        }
        EntityKind::PolarBear => {
            // Part order: head, body, right_hind, left_hind,
            // right_front, left_front (jar PolarBearModel).
            pose[0] = head_rot;
            pose[2][0] = ph.cos() * 1.4 * s;
            pose[3][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[5][0] = ph.cos() * 1.4 * s;
        }
        EntityKind::Squid => {
            // Part order: body, then the eight tentacles (jar SquidModel).
            let wave = (state.age_ticks * 0.3).sin() * 0.2;
            for p in pose.iter_mut().skip(1) {
                p[0] = wave;
            }
        }
        EntityKind::Bee => {
            // Part order: body, right_wing, left_wing, front/middle/
            // back leg (jar BeeModel). Wings buzz around Z.
            let flap = (state.age_ticks * 8.0).sin() * 0.5;
            pose[1][2] = flap;
            pose[2][2] = -flap;
        }
        EntityKind::Bat => {
            // Part order: head, body, right_wing, left_wing, feet
            // (jar BatModel). Wings flap around Z while airborne.
            pose[0] = head_rot;
            let flap = (state.age_ticks * 0.5).sin() * 0.5 * s;
            pose[2][2] = -flap;
            pose[3][2] = flap;
        }
        EntityKind::Rabbit => {
            // Part order: head, body, left_hind, right_hind,
            // left_front, right_front, tail (jar RabbitModel).
            pose[0] = head_rot;
            pose[2][0] = ph.cos() * 1.4 * s;
            pose[3][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[5][0] = ph.cos() * 1.4 * s;
        }
        EntityKind::Fox => {
            // Part order: head, body, right_hind, left_hind,
            // right_front, left_front, tail (jar FoxModel).
            pose[0] = head_rot;
            pose[2][0] = ph.cos() * 1.4 * s;
            pose[3][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[5][0] = ph.cos() * 1.4 * s;
        }
        EntityKind::Wolf => {
            // Part order: head, body, mane, right_hind, left_hind,
            // right_front, left_front, tail (jar WolfModel).
            pose[0] = head_rot;
            pose[3][0] = ph.cos() * 1.4 * s;
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[5][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            pose[6][0] = ph.cos() * 1.4 * s;
            pose[7][0] = 0.62831855 + ph.cos() * 0.5 * s;
        }
        EntityKind::Pig | EntityKind::Cow | EntityKind::Sheep => {
            // Base order: head, body, right_hind, left_hind, right_front,
            // left_front. Sheep appends the wool layer at 6..12 with the
            // same pivots (mirrored from the base pose below).
            pose[0] = head_rot;
            pose[2][0] = ph.cos() * 1.4 * s; // right hind
            pose[3][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s; // left hind
            pose[4][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s; // right front
            pose[5][0] = ph.cos() * 1.4 * s; // left front
            if kind == EntityKind::Sheep && state.graze_tick > 0.0 {
                let t = state.graze_tick;
                let angle = sheep_graze_angle_scale(t, head_rot[0]);
                // Jar `SheepModel.setupAnim` sets head.xRot to the angle
                // scale outright; the 9px drop is a pivot translation,
                // carried by `pose_offsets_at` (not faked as pitch).
                pose[0] = [angle, head_rot[1], 0.0];
            }
            if kind == EntityKind::Sheep {
                for i in 0..6 {
                    pose[i + 6] = pose[i];
                }
            }
        }
        EntityKind::Chicken => {
            // Order: head, beak, wattle, body, right_leg, left_leg,
            // right_wing, left_wing. Beak/wattle are flattened children of
            // the head (same pivot) and follow it.
            pose[0] = head_rot;
            pose[1] = head_rot;
            pose[2] = head_rot;
            // Jar `ChickenModel.setupAnim` (`hag`): rightLeg cos(ph),
            // leftLeg cos(ph+π) (the fields take the phases directly).
            pose[4][0] = ph.cos() * 1.4 * s;
            pose[5][0] = (ph + std::f32::consts::PI).cos() * 1.4 * s;
            let wing = (state.flap.sin() + 1.0) * state.flap_speed;
            pose[6][2] = wing;
            pose[7][2] = -wing;
        }
        EntityKind::Slime | EntityKind::MagmaCube => {
            // Rigid shell cubes: no part rotations in the jar either
            // (the squash is a render-scale effect in main.rs).
        }
        EntityKind::Phantom => {
            // Order: body, tail_base, tail_tip, left_wing_base,
            // left_wing_tip, right_wing_base, right_wing_tip, head.
            // Jar `PhantomModel.setupAnim` (`het`): wing zRot =
            // sin(flap)·16° (tips carry the same delta on top of their
            // base pose — flattened, so both segments get it), tail
            // xRot = -(5+sin(2·flap)·5)°. Head keeps its base pitch
            // (the jar applies no look rotation). `state.flap` is the
            // shared flap-phase integrator from main.rs.
            let flap = state.flap.sin() * 16.0 * std::f32::consts::PI / 180.0;
            pose[3][2] = flap;
            pose[4][2] = flap;
            pose[5][2] = -flap;
            pose[6][2] = -flap;
            let tail = -(5.0 + (state.flap * 2.0).sin() * 5.0) * std::f32::consts::PI / 180.0;
            pose[1][0] = tail;
            pose[2][0] = tail;
        }
    }
    pose
}

/// Crouch pose translations from research §2.3 [jar-constants], in part
/// space (model px, Y down) and indexed like the player model parts:
/// head and hat lowered 4.2 px, body/jacket 3.2, both arms/sleeves 3.2,
/// both legs/pants shifted 4.0 px backward (+Z). `crouch` 0..=1 blends the
/// whole set; the matching rotations (body 0.5, arms +0.4) are applied by
/// [`pose_at`] from [`AnimState::crouch`].
pub fn player_crouch_offsets(crouch: f32) -> Vec<[f32; 3]> {
    let c = clamp(crouch, 0.0, 1.0);
    let head = [0.0, 4.2 * c, 0.0];
    let body = [0.0, 3.2 * c, 0.0];
    let arm = [0.0, 3.2 * c, 0.0];
    let leg = [0.0, 0.0, 4.0 * c];
    vec![
        head, head, body, body, arm, arm, arm, arm, leg, leg, leg, leg,
    ]
}

/// Per-part model-px translations for non-player kinds (all-zero except
/// the sheep graze and the beta.5.6 flattened-head-child pivot
/// compensation). Jar `SheepModel.setupAnim` (`hco`) adds the graze
/// position scale × 9.0 (× ageScale, 1 for adults) to the head pivot Y
/// (down-positive part space) — the head drop that pairs with the pitch
/// in [`pose_at`]. Wool head shares the base head pivot/translation.
pub fn pose_offsets_at(kind: EntityKind, state: &AnimState) -> Vec<[f32; 3]> {
    let model = model_for(kind);
    let mut offsets = vec![[0.0f32; 3]; model.parts.len()];
    if kind == EntityKind::Sheep && state.graze_tick > 0.0 {
        let drop = 9.0 * sheep_graze_position_scale(state.graze_tick);
        offsets[0] = [0.0, drop, 0.0];
        offsets[6] = [0.0, drop, 0.0]; // wool head, same pivot
    }
    // Flattened head children (beta.5.6): `pose_at` copies the head
    // rotation onto them (witch hat chain/nose/mole, illager hat/nose,
    // enderman hat), but the builder rotates each part around its OWN
    // pivot — uncompensated, the witch's hat segments swing apart when
    // she looks around. Translate each pivot along the arc the parent
    // rotation implies: R·(pivot−parent) − (pivot−parent).
    let head_rot = [
        clamp(state.head_pitch, -HEAD_PITCH_LIMIT, HEAD_PITCH_LIMIT),
        clamp(state.head_yaw, -HEAD_YAW_LIMIT, HEAD_YAW_LIMIT),
        0.0,
    ];
    if head_rot[0] != 0.0 || head_rot[1] != 0.0 {
        let mut comp = |idx: usize, parent_pivot: [f32; 3]| {
            if let Some(part) = model.parts.get(idx) {
                let rel = [
                    part.pivot[0] - parent_pivot[0],
                    part.pivot[1] - parent_pivot[1],
                    part.pivot[2] - parent_pivot[2],
                ];
                let rotated = rotate_part(rel, head_rot);
                offsets[idx] = [
                    rotated[0] - rel[0],
                    rotated[1] - rel[1],
                    rotated[2] - rel[2],
                ];
            }
        };
        match kind {
            EntityKind::Witch => {
                for i in 1..=6 {
                    comp(i, [0.0, 0.0, 0.0]);
                }
            }
            EntityKind::Pillager | EntityKind::Evoker => {
                comp(1, [0.0, 0.0, 0.0]);
                comp(2, [0.0, 0.0, 0.0]);
            }
            EntityKind::Vindicator => comp(1, [0.0, 0.0, 0.0]),
            EntityKind::Enderman => comp(1, [0.0, -13.0, 0.0]),
            _ => {}
        }
    }
    offsets
}

/// Attack-swing arm pivot translations (jar `HumanoidModel.
/// setupAttackAnimation`, `gzo.b`): with body twist
/// `θ = sin(√t·2π)·0.2`, the right arm pivot shifts
/// `(-5·cosθ, 0, +5·sinθ)` model px and the left arm the opposite
/// (ageScale 1 for adults). Sleeves follow their arms (children in the
/// vanilla hierarchy, flat parts here). Zero when not swinging. Add
/// elementwise to [`player_crouch_offsets`] before building.
pub fn player_attack_offsets(swing: f32) -> Vec<[f32; 3]> {
    let zero = [0.0f32; 3];
    let t = clamp(swing, 0.0, 1.0);
    // Zero at BOTH ends: the hand-swing clock reports 1.0 at rest, and
    // the ±5px pivot shift must vanish there (vanilla attackAnim is 0
    // at rest) — otherwise the arms sit permanently displaced outward.
    if t <= 0.0 || t >= 1.0 {
        return vec![zero; 12];
    }
    let theta = (t.sqrt() * std::f32::consts::TAU).sin() * 0.2;
    let (s, c) = theta.sin_cos();
    let right = [-5.0 * c, 0.0, 5.0 * s];
    let left = [5.0 * c, 0.0, -5.0 * s];
    vec![
        zero, zero, zero, zero, right, right, left, left, zero, zero, zero, zero,
    ]
}

/// Creeper: 64x32, 6 parts, 6 boxes, no base rotations (body built
/// upright). Transcribed from the v0.18 extraction report §3/§6 (jar
/// `CreeperModel.createBodyLayer`); deform assumed NONE (TODO-1 there).
fn creeper_model() -> EntityModel {
    let leg = || bx([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], [0, 16, 16, 26], false);
    EntityModel {
        parts: vec![
            part(
                [0.0, 6.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)],
            ), // head
            part(
                [0.0, 6.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16, 16, 40, 32], false)],
            ), // body
            part([-2.0, 18.0, 4.0], NO_ROT, vec![leg()]), // right_hind_leg
            part([2.0, 18.0, 4.0], NO_ROT, vec![leg()]),  // left_hind_leg
            part([-2.0, 18.0, -4.0], NO_ROT, vec![leg()]), // right_front_leg
            part([2.0, 18.0, -4.0], NO_ROT, vec![leg()]),  // left_front_leg
        ],
    }
}

/// Spider: 64x32, 11 parts, 11 boxes (jar `SpiderModel`): head, body0,
/// body1 and eight rotated leg segments (four right unmirrored extending
/// -X, four left mirrored extending +X). Base leg rotations are literal
/// (xRot=0, yRot/zRot pairs) — transcribed at full precision.
fn spider_model() -> EntityModel {
    let right_leg = || bx([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], [18, 0, 54, 4], false);
    let left_leg = || bx([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], [18, 0, 54, 4], true);
    const P4: f32 = 0.7853981852531433;
    const P8: f32 = 0.39269909262657166;
    const MID: f32 = 0.5811946392059326;
    EntityModel {
        parts: vec![
            part(
                [0.0, 15.0, -3.0],
                NO_ROT,
                vec![bx([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], [32, 4, 64, 20], false)],
            ), // head
            part(
                [0.0, 15.0, 0.0],
                NO_ROT,
                vec![bx([-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], [0, 0, 24, 12], false)],
            ), // body0
            part(
                [0.0, 15.0, 9.0],
                NO_ROT,
                vec![bx([-5.0, -4.0, -6.0], [10.0, 8.0, 12.0], [0, 12, 44, 32], false)],
            ), // body1
            part([-4.0, 15.0, 2.0], [0.0, P4, -P4], vec![right_leg()]),
            part([4.0, 15.0, 2.0], [0.0, -P4, P4], vec![left_leg()]),
            part([-4.0, 15.0, 1.0], [0.0, P8, -MID], vec![right_leg()]),
            part([4.0, 15.0, 1.0], [0.0, -P8, MID], vec![left_leg()]),
            part([-4.0, 15.0, 0.0], [0.0, -P8, -MID], vec![right_leg()]),
            part([4.0, 15.0, 0.0], [0.0, P8, MID], vec![left_leg()]),
            part([-4.0, 15.0, -1.0], [0.0, -P4, -P4], vec![right_leg()]),
            part([4.0, 15.0, -1.0], [0.0, P4, P4], vec![left_leg()]),
        ],
    }
}

/// Slime (beta.5.6), jar `SlimeModel` (`hfj`): outer cube 8³@(0,0)
/// layered over the inner model (cube 6³@(0,16) + eye/mouth boxes at
/// texOffs(32,0)/(32,4)/(32,8)), all at the feet pivot (model y=24 in
/// our space; the jar authors the boxes at y=16..24). The size-4/2/1
/// scaling + squash live in the renderer (main.rs).
fn slime_model() -> EntityModel {
    let inner = |off: [f32; 3], size: [f32; 3], uv: [u16; 4]| part([0.0, 24.0, 0.0], NO_ROT, vec![bx(off, size, uv, false)]);
    EntityModel {
        parts: vec![
            part(
                [0.0, 24.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)],
            ), // outer cube
            inner([-3.0, -7.0, -3.0], [6.0, 6.0, 6.0], [0, 16, 24, 28]), // inner cube
            inner([-3.25, -6.0, -3.5], [2.0, 2.0, 2.0], [32, 0, 40, 4]), // right eye
            inner([1.25, -6.0, -3.5], [2.0, 2.0, 2.0], [32, 4, 40, 8]),  // left eye
            inner([0.0, -3.0, -3.5], [1.0, 1.0, 1.0], [32, 8, 36, 10]),  // mouth
        ],
    }
}

/// Magma cube (beta.5.6), jar `MagmaCubeModel.createPartDefinition`
/// (`hfi.a`, 64×64): eight 8×1×8 shell layers (cube0 at texOffs(0,0),
/// cube1-3 at (0,9n), cube4-7 at (32,9n-36)) stacked y=16..24 plus the
/// 4³ inside cube @(24,40). The squash layer-spread the jar applies
/// in setupAnim is folded into the renderer's squash scale.
fn magma_cube_model() -> EntityModel {
    let mut parts = Vec::with_capacity(9);
    for n in 0..8u16 {
        let (u, v) = if n == 0 {
            (0, 0)
        } else if n < 4 {
            (0, 9 * n)
        } else {
            (32, 9 * n - 36)
        };
        parts.push(part(
            [0.0, 24.0, 0.0],
            NO_ROT,
            vec![bx(
                [-4.0, n as f32 - 8.0, -4.0],
                [8.0, 1.0, 8.0],
                [u, v, u + 32, v + 9],
                false,
            )],
        ));
    }
    parts.push(part(
        [0.0, 24.0, 0.0],
        NO_ROT,
        vec![bx([-2.0, -6.0, -2.0], [4.0, 4.0, 4.0], [24, 40, 40, 48], false)],
    )); // inside cube
    EntityModel { parts }
}

/// Phantom (beta.5.6), jar `PhantomModel.createPartDefinition`
/// (`het.a`, 64×64): body 5×3×9@(0,8) with two-segment tail
/// (3×2×6@(3,20) → 1×1×6@(4,29)), two-segment wings (base 6×2×9@
/// (23,12) → tip 13×1×9@(16,24), mirrored right side) and head
/// 7×3×5@(0,0). Jar pivots are nested under `body`; flattened to
/// world pivots here, shifted +10y so the body rides at the same
/// height above the entity position as the alpha.1 model did.
/// Wing/tail base rotations (∓0.1 zRot, body -0.1 xRot, head 0.2
/// xRot) are baked into the parts; tips carry the accumulated ±0.2.
fn phantom_model() -> EntityModel {
    EntityModel {
        parts: vec![
            part(
                [0.0, 10.0, 0.0],
                [-0.1, 0.0, 0.0],
                vec![bx([-3.0, -2.0, -8.0], [5.0, 3.0, 9.0], [0, 8, 28, 20], false)],
            ), // body
            part(
                [0.0, 8.0, 1.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, 0.0], [3.0, 2.0, 6.0], [3, 20, 21, 28], false)],
            ), // tail_base
            part(
                [0.0, 8.5, 7.0],
                NO_ROT,
                vec![bx([-1.0, 0.0, 0.0], [1.0, 1.0, 6.0], [4, 29, 18, 36], false)],
            ), // tail_tip
            part(
                [2.0, 8.0, -8.0],
                [0.0, 0.0, 0.1],
                vec![bx([0.0, 0.0, 0.0], [6.0, 2.0, 9.0], [23, 12, 53, 23], false)],
            ), // left_wing_base
            part(
                [8.0, 8.0, -8.0],
                [0.0, 0.0, 0.2],
                vec![bx([0.0, 0.0, 0.0], [13.0, 1.0, 9.0], [16, 24, 60, 34], false)],
            ), // left_wing_tip
            part(
                [-3.0, 8.0, -8.0],
                [0.0, 0.0, -0.1],
                vec![bx([-6.0, 0.0, 0.0], [6.0, 2.0, 9.0], [23, 12, 53, 23], true)],
            ), // right_wing_base
            part(
                [-9.0, 8.0, -8.0],
                [0.0, 0.0, -0.2],
                vec![bx([-13.0, 0.0, 0.0], [13.0, 1.0, 9.0], [16, 24, 60, 34], true)],
            ), // right_wing_tip
            part(
                [0.0, 11.0, -7.0],
                [0.2, 0.0, 0.0],
                vec![bx([-4.0, -2.0, -5.0], [7.0, 3.0, 5.0], [0, 0, 24, 8], false)],
            ), // head
        ],
    }
}

/// Research §3: quadruped helper (legSize 6), head replaced. 6 parts, 7 boxes.
fn pig_model() -> EntityModel {
    // Shared leg box; right legs unmirrored, left legs mirrored.
    let leg = |mirror: bool| bx([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], [0, 16, 16, 26], mirror);
    EntityModel {
        parts: vec![
            part(
                [0.0, 12.0, -6.0],
                NO_ROT,
                vec![
                    bx([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false),
                    bx([-2.0, 0.0, -9.0], [4.0, 3.0, 1.0], [16, 16, 26, 20], false),
                ],
            ),
            part(
                [0.0, 11.0, 2.0],
                X_ROT_90,
                vec![bx(
                    [-5.0, -10.0, -7.0],
                    [10.0, 16.0, 8.0],
                    [28, 8, 64, 32],
                    false,
                )],
            ),
            part([-3.0, 18.0, 7.0], NO_ROT, vec![leg(false)]),
            part([3.0, 18.0, 7.0], NO_ROT, vec![leg(true)]),
            part([-3.0, 18.0, -5.0], NO_ROT, vec![leg(false)]),
            part([3.0, 18.0, -5.0], NO_ROT, vec![leg(true)]),
        ],
    }
}

/// Research §4: fully custom cow (leg height 12). 6 parts, 10 boxes.
/// Horns are separate 1x3x1 boxes inside the head part on both sides;
/// there are no ear boxes on the temperate cow.
fn cow_model() -> EntityModel {
    // Shared leg box; right legs unmirrored, left legs mirrored.
    let leg = |mirror: bool| bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16, 16, 32], mirror);
    EntityModel {
        parts: vec![
            part(
                [0.0, 4.0, -8.0],
                NO_ROT,
                vec![
                    bx([-4.0, -4.0, -6.0], [8.0, 8.0, 6.0], [0, 0, 28, 14], false),
                    bx([-3.0, 1.0, -7.0], [6.0, 3.0, 1.0], [1, 33, 15, 37], false),
                    // right_horn
                    bx([-5.0, -5.0, -5.0], [1.0, 3.0, 1.0], [22, 0, 26, 4], false),
                    // left_horn
                    bx([4.0, -5.0, -5.0], [1.0, 3.0, 1.0], [22, 0, 26, 4], false),
                ],
            ),
            part(
                [0.0, 5.0, 2.0],
                X_ROT_90,
                vec![
                    bx([-6.0, -10.0, -7.0], [12.0, 18.0, 10.0], [18, 4, 62, 32], false),
                    // tail
                    bx([-2.0, 2.0, -8.0], [4.0, 6.0, 1.0], [52, 0, 62, 7], false),
                ],
            ),
            part([-4.0, 12.0, 7.0], NO_ROT, vec![leg(false)]),
            part([4.0, 12.0, 7.0], NO_ROT, vec![leg(true)]),
            part([-4.0, 12.0, -5.0], NO_ROT, vec![leg(false)]),
            part([4.0, 12.0, -5.0], NO_ROT, vec![leg(true)]),
        ],
    }
}

/// Research §6: base sheep (quadruped helper legSize 12, head/body replaced;
/// right-leg builder mirrored, left-leg builder not) plus the separate
/// inflated wool layer (head deform 0.6, body deform 1.75, legs deform 0.5
/// with the shorter 4x6x4 box). 12 parts, 12 boxes.
fn sheep_model() -> EntityModel {
    let base_leg = |mirror: bool| {
        bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16, 16, 32], mirror)
    };
    let wool_leg = || bx_deformed([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], [0, 16, 16, 26], 0.5);
    EntityModel {
        parts: vec![
            // Base layer (`sheep.png`).
            part(
                [0.0, 6.0, -8.0],
                NO_ROT,
                vec![bx([-3.0, -4.0, -6.0], [6.0, 6.0, 8.0], [0, 0, 28, 14], false)],
            ),
            part(
                [0.0, 5.0, 2.0],
                X_ROT_90,
                vec![bx([-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], [28, 8, 56, 30], false)],
            ),
            part([-3.0, 12.0, 7.0], NO_ROT, vec![base_leg(true)]),
            part([3.0, 12.0, 7.0], NO_ROT, vec![base_leg(false)]),
            part([-3.0, 12.0, -5.0], NO_ROT, vec![base_leg(true)]),
            part([3.0, 12.0, -5.0], NO_ROT, vec![base_leg(false)]),
            // Wool layer (`sheep_wool.png`): same pivots, inflated boxes.
            wool_part(
                [0.0, 6.0, -8.0],
                NO_ROT,
                vec![bx_deformed([-3.0, -4.0, -4.0], [6.0, 6.0, 6.0], [0, 0, 24, 12], 0.6)],
            ),
            wool_part(
                [0.0, 5.0, 2.0],
                X_ROT_90,
                vec![bx_deformed(
                    [-4.0, -10.0, -7.0],
                    [8.0, 16.0, 6.0],
                    [28, 8, 56, 30],
                    1.75,
                )],
            ),
            wool_part([-3.0, 12.0, 7.0], NO_ROT, vec![wool_leg()]),
            wool_part([3.0, 12.0, 7.0], NO_ROT, vec![wool_leg()]),
            wool_part([-3.0, 12.0, -5.0], NO_ROT, vec![wool_leg()]),
            wool_part([3.0, 12.0, -5.0], NO_ROT, vec![wool_leg()]),
        ],
    }
}

/// Research §7: chicken (not a quadruped). 8 parts, 8 boxes. The `beak` and
/// `red_thing` (wattle) children of `head` carry a ZERO pose, so as flat
/// root parts they share the head pivot (0,15,-4) with their literal box
/// offsets. All builders unmirrored.
///
/// Leg texture note (F4, checked pixel-wise against the 1.21.11 jar
/// `temperate_chicken.png` and the identical 26.4 pack copy): the leg
/// footprint (26,0)-(38,8) is mostly transparent in the vanilla art (12 of
/// 96 texels opaque), so the foot reads as a thin sliver - vanilla
/// behaviour, not a mesher bug. Do not "fix" it by moving the leg UVs:
/// they are the literal jar `texOffs(26,0)`.
fn chicken_model() -> EntityModel {
    let leg = || bx([-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], [26, 0, 38, 8], false);
    EntityModel {
        parts: vec![
            part(
                [0.0, 15.0, -4.0],
                NO_ROT,
                vec![bx([-2.0, -6.0, -2.0], [4.0, 6.0, 3.0], [0, 0, 14, 9], false)],
            ),
            // beak (child of head, ZERO pose)
            part(
                [0.0, 15.0, -4.0],
                NO_ROT,
                vec![bx([-2.0, -4.0, -4.0], [4.0, 2.0, 2.0], [14, 0, 26, 4], false)],
            ),
            // red_thing / wattle (child of head, ZERO pose)
            part(
                [0.0, 15.0, -4.0],
                NO_ROT,
                vec![bx([-1.0, -2.0, -3.0], [2.0, 2.0, 2.0], [14, 4, 22, 8], false)],
            ),
            part(
                [0.0, 16.0, 0.0],
                X_ROT_90,
                vec![bx([-3.0, -4.0, -3.0], [6.0, 8.0, 6.0], [0, 9, 24, 23], false)],
            ),
            part([-2.0, 19.0, 1.0], NO_ROT, vec![leg()]),
            part([1.0, 19.0, 1.0], NO_ROT, vec![leg()]),
            part(
                [-4.0, 13.0, 0.0],
                NO_ROT,
                vec![bx([0.0, 0.0, -3.0], [1.0, 4.0, 6.0], [24, 13, 38, 23], false)],
            ),
            part(
                [4.0, 13.0, 0.0],
                NO_ROT,
                vec![bx([-1.0, 0.0, -3.0], [1.0, 4.0, 6.0], [24, 13, 38, 23], false)],
            ),
        ],
    }
}

/// Research §5: player (wide classic Steve / slim). 12 parts, 12 boxes.
/// The overlay children (`hat`, `jacket`, sleeves, pants) carry ZERO poses
/// relative to their parents, so as flat root parts they share the parent
/// pivot with their literal box offsets (the chicken flattening rule).
/// Overlay deforms: hat +0.5, jacket/sleeves/pants +0.25. All builders
/// unmirrored (§5: PlayerModel replaces the mirrored Humanoid left
/// arm/leg with fresh unmirrored ones).
///
/// Slim differs from wide only in the arms (§5 slim-vs-wide summary):
/// arm width 4->3 with the box anchored at the shoulder — right arm box
/// x -3->-2 at pivot (-5,2,0), left arm box x stays -1 at pivot (5,2,0)
/// (slim left arm spans pivot-relative -1..2 vs wide -1..3). TexOffs are
/// unchanged; the footprint rects shrink to (40,16)-(54,32) /
/// (40,32)-(54,48) / (32,48)-(46,64) / (48,48)-(62,64), and the §1 face
/// formula then yields the slim face rects of the §5 slim table (the 4th
/// texture column of each arm region is simply unused by slim boxes).
/// Head/hat/body/jacket/legs/pants are identical in both variants.
fn player_model(slim: bool) -> EntityModel {
    let right_arm_offset = if slim {
        [-2.0, -2.0, -2.0]
    } else {
        [-3.0, -2.0, -2.0]
    };
    let arm_size = if slim {
        [3.0, 12.0, 4.0]
    } else {
        [4.0, 12.0, 4.0]
    };
    let right_arm_uv: [u16; 4] = if slim { [40, 16, 54, 32] } else { [40, 16, 56, 32] };
    let right_sleeve_uv: [u16; 4] = if slim { [40, 32, 54, 48] } else { [40, 32, 56, 48] };
    let left_arm_uv: [u16; 4] = if slim { [32, 48, 46, 64] } else { [32, 48, 48, 64] };
    let left_sleeve_uv: [u16; 4] = if slim { [48, 48, 62, 64] } else { [48, 48, 64, 64] };
    EntityModel {
        parts: vec![
            // head (+ hat overlay sharing the head pivot).
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)],
            ),
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx_deformed(
                    [-4.0, -8.0, -4.0],
                    [8.0, 8.0, 8.0],
                    [32, 0, 64, 16],
                    0.5,
                )],
            ),
            // body (+ jacket overlay sharing the body pivot).
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16, 16, 40, 32], false)],
            ),
            part(
                [0.0, 0.0, 0.0],
                NO_ROT,
                vec![bx_deformed(
                    [-4.0, 0.0, -2.0],
                    [8.0, 12.0, 4.0],
                    [16, 32, 40, 48],
                    0.25,
                )],
            ),
            // right_arm (wide 4px / slim 3px) + right_sleeve, pivot (-5,2,0).
            part(
                [-5.0, 2.0, 0.0],
                NO_ROT,
                vec![bx(right_arm_offset, arm_size, right_arm_uv, false)],
            ),
            part(
                [-5.0, 2.0, 0.0],
                NO_ROT,
                vec![bx_deformed(right_arm_offset, arm_size, right_sleeve_uv, 0.25)],
            ),
            // left_arm (wide 4px / slim 3px, unmirrored) + left_sleeve, pivot (5,2,0).
            // The left box x (-1) is the same in both variants (§5).
            part(
                [5.0, 2.0, 0.0],
                NO_ROT,
                vec![bx([-1.0, -2.0, -2.0], arm_size, left_arm_uv, false)],
            ),
            part(
                [5.0, 2.0, 0.0],
                NO_ROT,
                vec![bx_deformed([-1.0, -2.0, -2.0], arm_size, left_sleeve_uv, 0.25)],
            ),
            // right_leg + right_pants, pivot (-1.9,12,0).
            part(
                [-1.9, 12.0, 0.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16, 16, 32], false)],
            ),
            part(
                [-1.9, 12.0, 0.0],
                NO_ROT,
                vec![bx_deformed(
                    [-2.0, 0.0, -2.0],
                    [4.0, 12.0, 4.0],
                    [0, 32, 16, 48],
                    0.25,
                )],
            ),
            // left_leg (unmirrored) + left_pants, pivot (1.9,12,0).
            part(
                [1.9, 12.0, 0.0],
                NO_ROT,
                vec![bx([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [16, 48, 32, 64], false)],
            ),
            part(
                [1.9, 12.0, 0.0],
                NO_ROT,
                vec![bx_deformed(
                    [-2.0, 0.0, -2.0],
                    [4.0, 12.0, 4.0],
                    [0, 48, 16, 64],
                    0.25,
                )],
            ),
        ],
    }
}

/// Root model y of the feet bottom for every species in this slice (legs
/// bottom out at 24; see the module docs for the per-species heights).
const FEET_Y_MODEL: f32 = 24.0;
/// Model px in one block.
const MODEL_PX_PER_BLOCK: f32 = 16.0;

/// Builds the full static mesh for `kind` at feet position `pos` (world
/// blocks), body yaw `yaw_deg` (player-yaw degrees: 0 faces +Z/south, +90
/// faces +X/east), with `light` ([sky, block], each level/15) copied to
/// every vertex — the caller samples the world light. UVs are the box
/// footprint rects normalized by the jar `texture_size`.
/// Warning (sheep callers): this builds **all** layers, including the wool
/// parts that sample `sheep_wool.png` — sheep callers must use
/// [`build_entity_layer_mesh`] per layer instead.
pub fn build_entity_mesh(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
) -> Vec<Vertex> {
    build_internal(
        kind,
        pos,
        yaw_deg,
        light,
        None,
        kind.texture_size(),
        &[],
    )
}

/// [`build_entity_mesh`] with a per-part animation pose from
/// [`pose_at`] (one XYZ rotation per part, same order; a shorter slice
/// leaves the remaining parts at the base pose). Empty pose is
/// byte-identical to [`build_entity_mesh`].
pub fn build_entity_mesh_posed(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    pose: &[[f32; 3]],
) -> Vec<Vertex> {
    build_internal(kind, pos, yaw_deg, light, None, kind.texture_size(), pose)
}

/// Like [`build_entity_mesh`] but the source image is `real_size` px.
///
/// Real-image-size handling: a pack image that uniformly scales the whole
/// jar layout (an HD pack at 2x, or a scaled-down file) keeps the jar
/// layout in *relative* coordinates, so the supported mapping scales the
/// pixel rect by `real/jar` and renormalizes by `real` — which cancels to
/// `rect/jar` (research §2's "scale by filePx/textureSize, or use
/// normalized uv/textureSize"). UVs are therefore computed in that scaled
/// form explicitly (never `rect/real`, which would run off the image for a
/// half-size file). A non-uniform canvas (layout padded/cropped instead of
/// scaled) is not supported by this mapping.
pub fn build_entity_mesh_with_size(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    real_size: (u16, u16),
) -> Vec<Vertex> {
    build_internal(kind, pos, yaw_deg, light, None, real_size, &[])
}

/// Builds one texture layer of `kind` (`wool_layer = true` selects the
/// sheep wool parts — the ones that sample `sheep_wool.png`; for the other
/// species every part is in the base layer). `real_size` is handled exactly
/// as in [`build_entity_mesh_with_size`].
pub fn build_entity_layer_mesh(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    wool_layer: bool,
    real_size: (u16, u16),
) -> Vec<Vertex> {
    build_internal(
        kind,
        pos,
        yaw_deg,
        light,
        Some(wool_layer),
        real_size,
        &[],
    )
}

/// [`build_entity_layer_mesh`] with a per-part animation pose
/// ([`pose_at`]; empty = byte-identical to the unposed builder).
pub fn build_entity_layer_mesh_posed(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    wool_layer: bool,
    real_size: (u16, u16),
    pose: &[[f32; 3]],
) -> Vec<Vertex> {
    build_internal(kind, pos, yaw_deg, light, Some(wool_layer), real_size, pose)
}

/// [`build_entity_layer_mesh_posed`] with per-part model-px translations
/// ([`pose_offsets_at`]; empty = the plain posed builder). Offsets are
/// applied in part space after the pose rotation, before the
/// model→engine mapping (same contract as the player offsets builder).
#[allow(clippy::too_many_arguments)]
pub fn build_entity_layer_mesh_posed_offsets(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    wool_layer: bool,
    real_size: (u16, u16),
    pose: &[[f32; 3]],
    offsets: &[[f32; 3]],
) -> Vec<Vertex> {
    let model = model_for(kind);
    build_with_model_offsets(
        kind.texture_size(),
        &model,
        pos,
        yaw_deg,
        light,
        Some(wool_layer),
        real_size,
        pose,
        offsets,
    )
}

/// Builds the static third-person player mesh for the resolved skin
/// variant (`slim` selects the §5 slim arm geometry, see
/// [`model_for_player`]); `real_size` is handled exactly as in
/// [`build_entity_mesh_with_size`]. Design note: slim is a geometry
/// parameter, not an `EntityKind` — the skin texture stays uploaded
/// under `(EntityKind::PlayerWide, false)` (the key `render.rs` draws
/// the player model through), and only this CPU-built mesh changes.
pub fn build_player_mesh(
    slim: bool,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    real_size: (u16, u16),
) -> Vec<Vertex> {
    build_player_mesh_posed(slim, &[], pos, yaw_deg, light, real_size)
}

/// [`build_player_mesh`] with a per-part animation pose ([`pose_at`] over
/// the player model order; empty = byte-identical to the unposed builder).
pub fn build_player_mesh_posed(
    slim: bool,
    pose: &[[f32; 3]],
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    real_size: (u16, u16),
) -> Vec<Vertex> {
    build_player_mesh_posed_offsets(slim, pose, &[], pos, yaw_deg, light, real_size)
}

/// [`build_player_mesh_posed`] with per-part model-px translations
/// ([`player_crouch_offsets`]; empty = byte-identical to the plain posed
/// builder). Offsets are applied in part space after the pose rotation,
/// before the model→engine mapping.
#[allow(clippy::too_many_arguments)]
pub fn build_player_mesh_posed_offsets(
    slim: bool,
    pose: &[[f32; 3]],
    offsets: &[[f32; 3]],
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    real_size: (u16, u16),
) -> Vec<Vertex> {
    let model = model_for_player(slim);
    build_with_model_offsets(
        EntityKind::PlayerWide.texture_size(),
        &model,
        pos,
        yaw_deg,
        light,
        None,
        real_size,
        pose,
        offsets,
    )
}

/// One box of the player model as local triangles in part space (model px,
/// Y down, the part pivot at the origin): `(position, uv)` pairs, six
/// vertices per face with the same outward winding and skin UV convention
/// as the world mesh. The first-person hand re-poses these boxes in camera
/// space against the shared player-skin texture, so the hand is the real
/// arm/sleeve geometry instead of a flat quad.
pub fn player_box_faces(
    slim: bool,
    part: usize,
    box_index: usize,
) -> Vec<([f32; 3], [f32; 2])> {
    let model = model_for_player(slim);
    let Some(p) = model.parts.get(part) else {
        return Vec::new();
    };
    let Some(b) = p.boxes.get(box_index) else {
        return Vec::new();
    };
    let eff_off = b.effective_offset();
    let eff_size = b.effective_size();
    let rects = face_rects_px(b);
    let jar = EntityKind::PlayerWide.texture_size();
    let mut out = Vec::with_capacity(36);
    for face in &FACES {
        let rect = rects[face.rect];
        let mut verts = [[0.0f32; 3]; 4];
        let mut uvs = [[0.0f32; 2]; 4];
        for i in 0..4 {
            let unit = face.corners[i];
            verts[i] = [
                eff_off[0] + unit[0] * eff_size[0],
                eff_off[1] + unit[1] * eff_size[1],
                eff_off[2] + unit[2] * eff_size[2],
            ];
            let (sel_u, sel_v) = face.uv_sel[i];
            let take_u1 = sel_u ^ b.mirror;
            let px_u = if take_u1 { rect[2] } else { rect[0] };
            let px_v = if sel_v { rect[3] } else { rect[1] };
            uvs[i] = [px_u / jar.0 as f32, px_v / jar.1 as f32];
        }
        for &i in &[0usize, 1, 2, 0, 2, 3] {
            out.push((verts[i], uvs[i]));
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_internal(
    kind: EntityKind,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    layer: Option<bool>,
    real_size: (u16, u16),
    pose: &[[f32; 3]],
) -> Vec<Vertex> {
    let model = model_for(kind);
    build_with_model(
        kind.texture_size(),
        &model,
        pos,
        yaw_deg,
        light,
        layer,
        real_size,
        pose,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_with_model(
    jar: (u16, u16),
    model: &EntityModel,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    layer: Option<bool>,
    real_size: (u16, u16),
    pose: &[[f32; 3]],
) -> Vec<Vertex> {
    build_with_model_offsets(
        jar, model, pos, yaw_deg, light, layer, real_size, pose, &[],
    )
}

#[allow(clippy::too_many_arguments)]
fn build_with_model_offsets(
    jar: (u16, u16),
    model: &EntityModel,
    pos: [f32; 3],
    yaw_deg: f32,
    light: [f32; 2],
    layer: Option<bool>,
    real_size: (u16, u16),
    pose: &[[f32; 3]],
    offsets: &[[f32; 3]],
) -> Vec<Vertex> {
    let real = if real_size.0 == 0 || real_size.1 == 0 {
        jar
    } else {
        real_size
    };
    let (sin_yaw, cos_yaw) = yaw_deg.to_radians().sin_cos();
    // 6 vertices per face, 6 faces per box.
    let mut out = Vec::with_capacity(model.parts.len() * 36);
    for (index, part) in model.parts.iter().enumerate() {
        if let Some(want_wool) = layer {
            if part.wool != want_wool {
                continue;
            }
        }
        // Animation pose is additive on the part's base rotation; parts
        // past the pose slice keep the base pose.
        let part_pose = pose.get(index).copied().unwrap_or([0.0; 3]);
        let part_offset = offsets.get(index).copied().unwrap_or([0.0; 3]);
        for b in &part.boxes {
            emit_box(
                b,
                part,
                part_pose,
                part_offset,
                pos,
                sin_yaw,
                cos_yaw,
                light,
                jar,
                real,
                &mut out,
            );
        }
    }
    out
}

fn rot_x(p: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c]
}

fn rot_y(p: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

fn rot_z(p: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
}

/// Base-pose rotation applied X, then Y, then Z (the tables only ever use a
/// single X rotation, so the order is unobservable for this slice).
fn rotate_part(p: [f32; 3], rotation: [f32; 3]) -> [f32; 3] {
    rot_z(rot_y(rot_x(p, rotation[0]), rotation[1]), rotation[2])
}

/// Face shade by dominant world-normal axis, using the mesher's table
/// (`mesher.rs` FACES: top 1.0, bottom 0.55, north/south 0.65,
/// east/west 0.8). Note: the task brief's parenthetical transposes the
/// last two pairs; the mesher code is the source of truth for "the same
/// table as the mesher", so world parity wins.
fn shade_for_normal(n: [f32; 3]) -> f32 {
    let (ax, ay, az) = (n[0].abs(), n[1].abs(), n[2].abs());
    if ay >= ax && ay >= az {
        if n[1] > 0.0 {
            1.0
        } else {
            0.55
        }
    } else if az >= ax {
        0.65 // north / south
    } else {
        0.8 // east / west
    }
}

/// XZ rotation matrix part shared by positions and normals: yaw about Y
/// mapping +Z toward +X as yaw increases (player convention).
fn yaw_rotate(p: [f32; 3], sin_yaw: f32, cos_yaw: f32) -> [f32; 3] {
    [
        p[0] * cos_yaw + p[2] * sin_yaw,
        p[1],
        -p[0] * sin_yaw + p[2] * cos_yaw,
    ]
}

#[allow(clippy::too_many_arguments)]
fn emit_box(
    b: &EntityBox,
    part: &EntityPart,
    part_pose: [f32; 3],
    part_offset: [f32; 3],
    pos: [f32; 3],
    sin_yaw: f32,
    cos_yaw: f32,
    light: [f32; 2],
    jar: (u16, u16),
    real: (u16, u16),
    out: &mut Vec<Vertex>,
) {
    let eff_off = b.effective_offset();
    let eff_size = b.effective_size();

    // Transform one part-space corner: base part rotation plus the
    // animation pose about the pivot, then model->engine (x, 24-y, -z)/16,
    // then body yaw, then +pos (feet).
    let rotation = [
        part.rotation[0] + part_pose[0],
        part.rotation[1] + part_pose[1],
        part.rotation[2] + part_pose[2],
    ];
    let corner_world = |unit: [f32; 3]| -> [f32; 3] {
        let local = [
            eff_off[0] + unit[0] * eff_size[0],
            eff_off[1] + unit[1] * eff_size[1],
            eff_off[2] + unit[2] * eff_size[2],
        ];
        let rotated = rotate_part(local, rotation);
        let root_model = [
            part.pivot[0] + rotated[0] + part_offset[0],
            part.pivot[1] + rotated[1] + part_offset[1],
            part.pivot[2] + rotated[2] + part_offset[2],
        ];
        let engine_local = [
            root_model[0] / MODEL_PX_PER_BLOCK,
            (FEET_Y_MODEL - root_model[1]) / MODEL_PX_PER_BLOCK,
            -root_model[2] / MODEL_PX_PER_BLOCK,
        ];
        let yawed = yaw_rotate(engine_local, sin_yaw, cos_yaw);
        [pos[0] + yawed[0], pos[1] + yawed[1], pos[2] + yawed[2]]
    };

    let rects = face_rects_px(b);

    // Pixel -> normalized: scale the jar pixel rect by real/jar, then
    // divide by the real pixel size (see build_entity_mesh_with_size docs).
    let norm_u = |px: f32| -> f32 { (px * real.0 as f32 / jar.0 as f32) / real.0 as f32 };
    let norm_v = |px: f32| -> f32 { (px * real.1 as f32 / jar.1 as f32) / real.1 as f32 };

    for face in &FACES {
        // World normal: base rotation, then model->engine, then body yaw.
        let n1 = rotate_part(face.normal, part.rotation);
        let n2 = [n1[0], -n1[1], -n1[2]];
        let n_world = yaw_rotate(n2, sin_yaw, cos_yaw);
        let shade = shade_for_normal(n_world);
        let rect = rects[face.rect];

        let mut verts = [[0.0f32; 3]; 4];
        let mut uvs = [[0.0f32; 2]; 4];
        for i in 0..4 {
            verts[i] = corner_world(face.corners[i]);
            let (sel_u, sel_v) = face.uv_sel[i];
            // Mirror flips U inside the face rect.
            let take_u1 = sel_u ^ b.mirror;
            let px_u = if take_u1 { rect[2] } else { rect[0] };
            let px_v = if sel_v { rect[3] } else { rect[1] };
            uvs[i] = [norm_u(px_u), norm_v(px_v)];
        }
        let order = [0usize, 1, 2, 0, 2, 3];
        for &i in &order {
            out.push(Vertex {
                pos: verts[i],
                uv: uvs[i],
                shade,
                light,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total_boxes(kind: EntityKind) -> usize {
        model_for(kind).parts.iter().map(|p| p.boxes.len()).sum()
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn find_part<'a>(model: &'a EntityModel, pivot: [f32; 3]) -> &'a EntityPart {
        model
            .parts
            .iter()
            .find(|p| p.pivot == pivot)
            .expect("part with pivot must exist")
    }

    #[test]
    fn pig_has_six_parts_head_box_and_seven_boxes() {
        let model = model_for(EntityKind::Pig);
        assert_eq!(model.parts.len(), 6);
        assert_eq!(total_boxes(EntityKind::Pig), 7);
        let head = find_part(&model, [0.0, 12.0, -6.0]);
        assert_eq!(head.boxes[0].offset, [-4.0, -4.0, -8.0]);
        assert_eq!(head.boxes[0].size, [8.0, 8.0, 8.0]);
        assert_eq!(head.boxes[0].uv, [0, 0, 32, 16]);
        // Snout.
        assert_eq!(head.boxes[1].size, [4.0, 3.0, 1.0]);
        assert_eq!(head.boxes[1].offset, [-2.0, 0.0, -9.0]);
    }

    #[test]
    fn cow_horns_exist_on_both_sides() {
        let model = model_for(EntityKind::Cow);
        let head = find_part(&model, [0.0, 4.0, -8.0]);
        let horns: Vec<&EntityBox> = head
            .boxes
            .iter()
            .filter(|b| b.size == [1.0, 3.0, 1.0])
            .collect();
        assert_eq!(horns.len(), 2);
        assert!(horns.iter().any(|b| approx(b.offset[0], -5.0)));
        assert!(horns.iter().any(|b| approx(b.offset[0], 4.0)));
        assert!(horns.iter().all(|b| b.uv == [22, 0, 26, 4]));
    }

    #[test]
    fn sheep_wool_layer_has_inflated_boxes_separate_from_base() {
        let model = model_for(EntityKind::Sheep);
        let wool_parts: Vec<&EntityPart> =
            model.parts.iter().filter(|p| p.wool).collect();
        let base_parts: Vec<&EntityPart> =
            model.parts.iter().filter(|p| !p.wool).collect();
        assert_eq!(base_parts.len(), 6);
        assert_eq!(wool_parts.len(), 6);

        // Wool body: jar box (8,16,6) deform 1.75 -> effective (11.5,19.5,9.5).
        let wool_body = wool_parts
            .iter()
            .find(|p| p.rotation[0] > 1.0)
            .expect("wool body part");
        assert_eq!(wool_body.boxes.len(), 1);
        assert!(approx(wool_body.boxes[0].deform, 1.75));
        assert_eq!(wool_body.boxes[0].effective_size(), [11.5, 19.5, 9.5]);
        assert_eq!(
            wool_body.boxes[0].effective_offset(),
            [-5.75, -11.75, -8.75]
        );

        // Wool head: deform 0.6 -> effective 7.2 cube.
        let wool_head = wool_parts
            .iter()
            .find(|p| p.pivot == [0.0, 6.0, -8.0])
            .expect("wool head part");
        assert!(approx(wool_head.boxes[0].deform, 0.6));
        assert_eq!(wool_head.boxes[0].effective_size(), [7.2, 7.2, 7.2]);

        // Base body stays undeformed.
        let base_body = base_parts
            .iter()
            .find(|p| p.rotation[0] > 1.0)
            .expect("base body part");
        assert!(approx(base_body.boxes[0].deform, 0.0));
        assert_eq!(base_body.boxes[0].effective_size(), [8.0, 16.0, 6.0]);
    }

    #[test]
    fn only_sheep_has_a_second_wool_texture_key() {
        // `main.rs` (`upload_entity_textures`) reads key index 1 as the
        // sheep wool layer and uploads the fallback tint for any key the
        // pack lacks, so a second key on another species would either
        // upload as wool or overwrite the base texture. Guard the contract.
        for kind in EntityKind::ALL {
            let expected = if kind == EntityKind::Sheep { 2 } else { 1 };
            assert_eq!(
                kind.pack_texture_keys().len(),
                expected,
                "{kind:?} key count"
            );
        }
    }

    #[test]
    fn chicken_leg_box_matches_research_and_fits_the_texture() {
        // Research §7: shared leg builder texOffs(26,0),
        // addBox(-1,0,-3, 3,5,3); pivots (-2,19,1) / (1,19,1).
        let model = model_for(EntityKind::Chicken);
        let (tw, th) = EntityKind::Chicken.texture_size();
        let mut legs: Vec<&EntityPart> = model.parts.iter().filter(|p| p.pivot[1] == 19.0).collect();
        legs.sort_by(|a, b| a.pivot[0].partial_cmp(&b.pivot[0]).unwrap());
        assert_eq!(legs.len(), 2, "right and left leg");
        assert_eq!(legs[0].pivot, [-2.0, 19.0, 1.0]);
        assert_eq!(legs[1].pivot, [1.0, 19.0, 1.0]);
        for leg in legs {
            assert_eq!(leg.boxes.len(), 1);
            let b = &leg.boxes[0];
            assert_eq!(b.offset, [-1.0, 0.0, -3.0]);
            assert_eq!(b.size, [3.0, 5.0, 3.0]);
            // §1 footprint formula: (u,v)-(u+2dz+2dx, v+dz+dy).
            assert_eq!(b.uv, [26, 0, 38, 8]);
            assert!(!b.mirror);
            // Whole footprint inside the 64x32 chicken texture.
            assert!(b.uv[2] <= tw && b.uv[3] <= th, "{b:?} outside {tw}x{th}");
            // Bottom of the leg = pivot + offset + height = feet (root y 24).
            assert!(approx(leg.pivot[1] + b.offset[1] + b.size[1], 24.0));
        }
    }

    #[test]
    fn chicken_foot_is_emitted_below_the_body() {
        // The leg box runs from the body bottom (root y 19) down to the feet
        // (root y 24): the mesher must emit vertices strictly below the body
        // and they must be the leg's (leg footprint UVs), so a dropped leg
        // or a leg hidden inside the body fails here even though the mesh
        // still has other geometry.
        let mesh = build_entity_mesh(EntityKind::Chicken, [0.0; 3], 0.0, [1.0, 1.0]);
        let body_bottom = (24.0 - 19.0) / 16.0;
        let leg_uv = [26.0 / 64.0, 0.0, 38.0 / 64.0, 8.0 / 32.0];
        let min_y = mesh.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
        assert!(approx(min_y, 0.0), "feet must touch the origin: {min_y}");
        let below: Vec<&Vertex> = mesh
            .iter()
            .filter(|v| v.pos[1] < body_bottom - 1e-4)
            .collect();
        assert!(!below.is_empty(), "no vertices below the body: foot missing");
        for v in below {
            assert!(v.pos[1] <= body_bottom + 1e-4, "leg above body? {}", v.pos[1]);
            assert!(
                v.uv[0] >= leg_uv[0] - 1e-5 && v.uv[0] <= leg_uv[2] + 1e-5,
                "below-body u {} outside leg rect",
                v.uv[0]
            );
            assert!(
                v.uv[1] >= leg_uv[1] - 1e-5 && v.uv[1] <= leg_uv[3] + 1e-5,
                "below-body v {} outside leg rect",
                v.uv[1]
            );
        }
        // The leg's top face is exactly the body's bottom plane.
        assert!(mesh.iter().any(|v| approx(v.pos[1], body_bottom)));
    }

    #[test]
    fn chicken_beak_and_wattle_present() {
        let model = model_for(EntityKind::Chicken);
        assert_eq!(model.parts.len(), 8);
        let all: Vec<&EntityBox> = model.parts.iter().flat_map(|p| p.boxes.iter()).collect();
        // Beak.
        assert!(all
            .iter()
            .any(|b| b.offset == [-2.0, -4.0, -4.0] && b.size == [4.0, 2.0, 2.0]));
        // Wattle ("red_thing").
        assert!(all
            .iter()
            .any(|b| b.offset == [-1.0, -2.0, -3.0] && b.size == [2.0, 2.0, 2.0]));
    }

    #[test]
    fn mirror_flags_match_research_per_species() {
        // Pig: right legs unmirrored, left legs mirrored.
        let pig = model_for(EntityKind::Pig);
        let leg = |p: &EntityPart| p.boxes[0].mirror;
        assert!(!leg(find_part(&pig, [-3.0, 18.0, 7.0]))); // right hind
        assert!(leg(find_part(&pig, [3.0, 18.0, 7.0]))); // left hind
        assert!(!leg(find_part(&pig, [-3.0, 18.0, -5.0]))); // right front
        assert!(leg(find_part(&pig, [3.0, 18.0, -5.0]))); // left front

        // Cow: same pattern (left mirrored).
        let cow = model_for(EntityKind::Cow);
        assert!(!leg(find_part(&cow, [-4.0, 12.0, 7.0])));
        assert!(leg(find_part(&cow, [4.0, 12.0, 7.0])));
        assert!(!leg(find_part(&cow, [-4.0, 12.0, -5.0])));
        assert!(leg(find_part(&cow, [4.0, 12.0, -5.0])));

        // Sheep base: opposite — right legs mirrored, left legs not.
        let sheep = model_for(EntityKind::Sheep);
        let base_leg = |pivot: [f32; 3]| {
            sheep
                .parts
                .iter()
                .find(|p| !p.wool && p.pivot == pivot)
                .expect("base leg")
                .boxes[0]
                .mirror
        };
        assert!(base_leg([-3.0, 12.0, 7.0]));
        assert!(!base_leg([3.0, 12.0, 7.0]));
        assert!(base_leg([-3.0, 12.0, -5.0]));
        assert!(!base_leg([3.0, 12.0, -5.0]));
    }

    #[test]
    fn part_and_box_counts_match_research() {
        assert_eq!(model_for(EntityKind::Pig).parts.len(), 6);
        assert_eq!(total_boxes(EntityKind::Pig), 7);
        assert_eq!(model_for(EntityKind::Cow).parts.len(), 6);
        assert_eq!(total_boxes(EntityKind::Cow), 10);
        assert_eq!(model_for(EntityKind::Sheep).parts.len(), 12);
        assert_eq!(total_boxes(EntityKind::Sheep), 12);
        assert_eq!(model_for(EntityKind::Chicken).parts.len(), 8);
        assert_eq!(total_boxes(EntityKind::Chicken), 8);
    }

    #[test]
    fn texture_sizes_and_pack_keys_match_research() {
        assert_eq!(EntityKind::Pig.texture_size(), (64, 64));
        assert_eq!(EntityKind::Cow.texture_size(), (64, 64));
        assert_eq!(EntityKind::Sheep.texture_size(), (64, 32));
        assert_eq!(EntityKind::Chicken.texture_size(), (64, 32));
        assert_eq!(
            EntityKind::Pig.pack_texture_keys(),
            &["entity/pig/temperate_pig.png"]
        );
        assert_eq!(
            EntityKind::Cow.pack_texture_keys(),
            &["entity/cow/temperate_cow.png"]
        );
        assert_eq!(
            EntityKind::Sheep.pack_texture_keys(),
            &["entity/sheep/sheep.png", "entity/sheep/sheep_wool.png"]
        );
        assert_eq!(
            EntityKind::Chicken.pack_texture_keys(),
            &["entity/chicken/temperate_chicken.png"]
        );
        // Beta.5.3 jar sizes: skeleton family/enderman/slime sheets
        // are 64x32, phantom 64x64, witch 64x128, warden 128x128.
        assert_eq!(EntityKind::Skeleton.texture_size(), (64, 32));
        assert_eq!(EntityKind::Enderman.texture_size(), (64, 32));
        assert_eq!(EntityKind::Slime.texture_size(), (64, 32));
        assert_eq!(EntityKind::Phantom.texture_size(), (64, 64));
        assert_eq!(EntityKind::Witch.texture_size(), (64, 128));
        assert_eq!(EntityKind::Warden.texture_size(), (128, 128));
        assert_eq!(
            EntityKind::Witch.pack_texture_keys(),
            &["entity/witch.png"]
        );
        assert_eq!(
            EntityKind::Phantom.pack_texture_keys(),
            &["entity/phantom.png"]
        );
    }

    #[test]
    fn footprint_uvs_are_consistent_with_undeformed_sizes() {
        // footprint w = 2dz+2dx, h = dz+dy for every box (research §1).
        for kind in EntityKind::ALL {
            for part in model_for(kind).parts {
                for b in &part.boxes {
                    let w = (b.uv[2] - b.uv[0]) as f32;
                    let h = (b.uv[3] - b.uv[1]) as f32;
                    assert!(
                        approx(w, 2.0 * b.size[2] + 2.0 * b.size[0]),
                        "{kind:?} footprint width {w} vs size {:?}",
                        b.size
                    );
                    assert!(
                        approx(h, b.size[2] + b.size[1]),
                        "{kind:?} footprint height {h} vs size {:?}",
                        b.size
                    );
                }
            }
        }
    }

    #[test]
    fn mesh_counts_uv_range_and_feet_origin() {
        for kind in EntityKind::ALL {
            let mesh = build_entity_mesh(kind, [10.0, 20.0, -4.0], 0.0, [1.0, 0.0]);
            assert_eq!(
                mesh.len(),
                total_boxes(kind) * 36,
                "{kind:?} vertex count"
            );
            let (tw, th) = kind.texture_size();
            for v in &mesh {
                assert!(v.uv[0] >= -1e-6 && v.uv[0] <= 1.0 + 1e-6, "{kind:?} u {}", v.uv[0]);
                assert!(v.uv[1] >= -1e-6 && v.uv[1] <= 1.0 + 1e-6, "{kind:?} v {}", v.uv[1]);
                assert!(v.uv[0] * tw as f32 <= tw as f32 + 1e-3);
                assert!(v.uv[1] * th as f32 <= th as f32 + 1e-3);
                assert_eq!(v.light, [1.0, 0.0]);
                // Feet origin: nothing below pos.y. Rotated limbs (rabbit
                // legs, wolf body) can protrude a fraction of a pixel past
                // the feet plane in the jar geometry itself.
                assert!(v.pos[1] >= 20.0 - 0.1, "{kind:?} below feet {}", v.pos[1]);
            }
            // Feet touch pos.y exactly (legs bottom at model y=24).
            let min_y = mesh.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
            assert!((min_y - 20.0).abs() < 0.1, "{kind:?} min_y {min_y}");
        }
    }

    #[test]
    fn pig_mesh_height_is_one_block_and_cow_taller() {
        let pig = build_entity_mesh(EntityKind::Pig, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        let pig_top = pig.iter().map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(approx(pig_top, 1.0), "pig top {pig_top}");

        let cow = build_entity_mesh(EntityKind::Cow, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        let cow_top = cow.iter().map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max);
        // Horns top: model y=-1 -> (24-(-1))/16 = 1.5625.
        assert!(approx(cow_top, 1.5625), "cow top {cow_top}");
    }

    #[test]
    fn sized_builder_keeps_normalized_uvs_inside_unit_square() {
        // A uniformly scaled pack image (here half size) must not push
        // normalized UVs out of [0,1]: pixel rects scale by real/jar and
        // renormalize by real, cancelling out.
        let jar = build_entity_mesh(EntityKind::Pig, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        let half = build_entity_mesh_with_size(
            EntityKind::Pig,
            [0.0, 0.0, 0.0],
            0.0,
            [1.0, 1.0],
            (32, 32),
        );
        assert_eq!(jar.len(), half.len());
        for (a, b) in jar.iter().zip(half.iter()) {
            assert!(approx(a.uv[0], b.uv[0]) && approx(a.uv[1], b.uv[1]));
            assert!(b.uv[0] >= 0.0 && b.uv[0] <= 1.0 && b.uv[1] >= 0.0 && b.uv[1] <= 1.0);
        }
    }

    #[test]
    fn layer_builder_sheep_splits_base_and_wool() {
        let base = build_entity_layer_mesh(
            EntityKind::Sheep,
            [0.0, 0.0, 0.0],
            0.0,
            [1.0, 1.0],
            false,
            (64, 32),
        );
        let wool = build_entity_layer_mesh(
            EntityKind::Sheep,
            [0.0, 0.0, 0.0],
            0.0,
            [1.0, 1.0],
            true,
            (64, 32),
        );
        let all = build_entity_mesh(EntityKind::Sheep, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        assert_eq!(base.len(), 6 * 36);
        assert_eq!(wool.len(), 6 * 36);
        assert_eq!(base.len() + wool.len(), all.len());
    }

    #[test]
    fn yaw_ninety_rotates_front_to_east() {
        // Player-yaw convention: yaw 0 faces +Z (south), +90 faces +X (east).
        // Build at yaw=90 and check the snout/front extent now reaches +X:
        // engine-local front (+Z, snout tip at 15/16 = 0.9375) rotates onto
        // +X, while the hind rear (-9/16 = -0.5625) lands on -X.
        let mesh = build_entity_mesh(EntityKind::Pig, [0.0, 0.0, 0.0], 90.0, [1.0, 1.0]);
        let max_x = mesh.iter().map(|v| v.pos[0]).fold(f32::NEG_INFINITY, f32::max);
        let min_x = mesh.iter().map(|v| v.pos[0]).fold(f32::INFINITY, f32::min);
        assert!(approx(max_x, 0.9375), "front extent on +X: max_x {max_x}");
        assert!(approx(min_x, -0.5625), "rear extent on -X: min_x {min_x}");
        // And the yaw-0 baseline this rotates from: front extent on +Z.
        let flat = build_entity_mesh(EntityKind::Pig, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        let max_z = flat.iter().map(|v| v.pos[2]).fold(f32::NEG_INFINITY, f32::max);
        assert!(approx(max_z, 0.9375), "yaw0 front on +Z: max_z {max_z}");
    }

    #[test]
    fn player_wide_geometry_matches_section5() {
        let model = model_for(EntityKind::PlayerWide);
        assert_eq!(model.parts.len(), 12);
        assert_eq!(total_boxes(EntityKind::PlayerWide), 12);
        assert_eq!(EntityKind::PlayerWide.texture_size(), (64, 64));
        // Head + hat (deform 0.5), body + jacket (deform 0.25).
        assert_eq!(model.parts[0].boxes[0].uv, [0, 0, 32, 16]);
        assert_eq!(model.parts[0].boxes[0].size, [8.0, 8.0, 8.0]);
        assert_eq!(model.parts[1].boxes[0].uv, [32, 0, 64, 16]);
        assert!(approx(model.parts[1].boxes[0].deform, 0.5));
        assert_eq!(model.parts[2].boxes[0].uv, [16, 16, 40, 32]);
        assert_eq!(model.parts[3].boxes[0].uv, [16, 32, 40, 48]);
        assert!(approx(model.parts[3].boxes[0].deform, 0.25)); // jacket
        // Index-based asserts for the remaining parts (pivot lookup is
        // ambiguous: overlays share their parent's pivot). Order:
        // 0 head, 1 hat, 2 body, 3 jacket, 4 right_arm, 5 right_sleeve,
        // 6 left_arm, 7 left_sleeve, 8 right_leg, 9 right_pants,
        // 10 left_leg, 11 left_pants (research §5).
        assert_eq!(model.parts[0].pivot, [0.0, 0.0, 0.0]);
        assert_eq!(model.parts[1].pivot, [0.0, 0.0, 0.0]); // hat child of head
        assert_eq!(model.parts[2].pivot, [0.0, 0.0, 0.0]);
        assert_eq!(model.parts[3].pivot, [0.0, 0.0, 0.0]); // jacket child of body
        assert_eq!(model.parts[3].boxes[0].offset, [-4.0, 0.0, -2.0]);
        assert_eq!(model.parts[3].boxes[0].size, [8.0, 12.0, 4.0]);
        // right_sleeve shares the right_arm pivot/box, own UV + deform.
        assert_eq!(model.parts[5].pivot, [-5.0, 2.0, 0.0]);
        assert_eq!(model.parts[5].boxes[0].offset, [-3.0, -2.0, -2.0]);
        assert_eq!(model.parts[5].boxes[0].size, [4.0, 12.0, 4.0]);
        assert_eq!(model.parts[5].boxes[0].uv, [40, 32, 56, 48]);
        assert!(approx(model.parts[5].boxes[0].deform, 0.25));
        // left_arm / left_sleeve both unmirrored (PlayerModel replacement).
        assert_eq!(model.parts[6].pivot, [5.0, 2.0, 0.0]);
        assert_eq!(model.parts[7].pivot, [5.0, 2.0, 0.0]);
        assert_eq!(model.parts[7].boxes[0].offset, [-1.0, -2.0, -2.0]);
        assert_eq!(model.parts[7].boxes[0].size, [4.0, 12.0, 4.0]);
        assert_eq!(model.parts[7].boxes[0].uv, [48, 48, 64, 64]);
        assert!(approx(model.parts[7].boxes[0].deform, 0.25));
        assert!(!model.parts[6].boxes[0].mirror);
        assert!(!model.parts[7].boxes[0].mirror);
        // Legs at +/-1.9 pivots + pants overlays (deform +0.25).
        assert_eq!(model.parts[8].pivot, [-1.9, 12.0, 0.0]);
        assert_eq!(model.parts[8].boxes[0].offset, [-2.0, 0.0, -2.0]);
        assert_eq!(model.parts[8].boxes[0].size, [4.0, 12.0, 4.0]);
        assert_eq!(model.parts[8].boxes[0].uv, [0, 16, 16, 32]);
        assert!(approx(model.parts[8].boxes[0].deform, 0.0));
        assert_eq!(model.parts[9].pivot, [-1.9, 12.0, 0.0]);
        assert_eq!(model.parts[9].boxes[0].uv, [0, 32, 16, 48]);
        assert!(approx(model.parts[9].boxes[0].deform, 0.25));
        assert_eq!(model.parts[10].pivot, [1.9, 12.0, 0.0]);
        assert_eq!(model.parts[10].boxes[0].uv, [16, 48, 32, 64]);
        assert!(!model.parts[10].boxes[0].mirror);
        assert_eq!(model.parts[11].pivot, [1.9, 12.0, 0.0]);
        assert_eq!(model.parts[11].boxes[0].uv, [0, 48, 16, 64]);
        assert!(approx(model.parts[11].boxes[0].deform, 0.25));
        // No player box is mirrored (§5 unmirrored replacements).
        assert!(model.parts.iter().all(|p| p.boxes.iter().all(|b| !b.mirror)));
        // Wide arms are 4px (slim would be 3px); left arm unmirrored.
        let right_arm = find_part(&model, [-5.0, 2.0, 0.0]);
        assert_eq!(right_arm.boxes[0].size, [4.0, 12.0, 4.0]);
        assert_eq!(right_arm.boxes[0].uv, [40, 16, 56, 32]);
        let left_arm = find_part(&model, [5.0, 2.0, 0.0]);
        assert_eq!(left_arm.boxes[0].size, [4.0, 12.0, 4.0]);
        assert_eq!(left_arm.boxes[0].uv, [32, 48, 48, 64]);
        assert!(!left_arm.boxes[0].mirror);
        // Legs at +/-1.9 pivots; base legs bottom at model y=24, but the
        // pants deform (+0.25) extends them to 24.25 -> mesh min y =
        // -(0.25)/16 = -0.015625 (vanilla pants overshoot the feet).
        // Hat top (0.5 deform) at model y=-8.5 -> (24+8.5)/16 = 2.03125.
        let mesh = build_entity_mesh(EntityKind::PlayerWide, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        assert_eq!(mesh.len(), 12 * 36);
        let min_y = mesh.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
        let max_y = mesh.iter().map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(approx(min_y, -0.015625), "player feet (pants deform) {min_y}");
        assert!(approx(max_y, 2.03125), "player hat top {max_y}");
    }

    #[test]
    fn player_slim_geometry_matches_section5_slim_table() {
        // Research §5 slim table (base-parts table + slim-vs-wide summary +
        // slim face-rect rows): only the arms/sleeves change vs wide —
        // width 4->3, right arm box x -3->-2 at pivot (-5,2,0), left arm
        // box x stays -1 at pivot (5,2,0); footprints end at u=54/46/62.
        let slim = model_for_player(true);
        let wide = model_for_player(false);
        // Wide stays byte-identical to the pre-existing wide model.
        assert_eq!(wide, model_for(EntityKind::PlayerWide));
        assert_eq!(slim.parts.len(), 12);
        assert_eq!(
            slim.parts.iter().map(|p| p.boxes.len()).sum::<usize>(),
            12
        );
        // right_arm (index 4) slim: (-2,-2,-2)/(3,12,4)/(40,16)->(40,16)-(54,32).
        let right_arm = &slim.parts[4];
        assert_eq!(right_arm.pivot, [-5.0, 2.0, 0.0]);
        assert_eq!(right_arm.boxes[0].offset, [-2.0, -2.0, -2.0]);
        assert_eq!(right_arm.boxes[0].size, [3.0, 12.0, 4.0]); // 3px, not wide 4px
        assert_eq!(right_arm.boxes[0].uv, [40, 16, 54, 32]);
        // right_sleeve (5): same slim box, own UV, deform +0.25.
        let right_sleeve = &slim.parts[5];
        assert_eq!(right_sleeve.boxes[0].offset, [-2.0, -2.0, -2.0]);
        assert_eq!(right_sleeve.boxes[0].size, [3.0, 12.0, 4.0]);
        assert_eq!(right_sleeve.boxes[0].uv, [40, 32, 54, 48]);
        assert!(approx(right_sleeve.boxes[0].deform, 0.25));
        // left_arm (6): (-1,-2,-2)/(3,12,4)/(32,48)->(32,48)-(46,64), unmirrored.
        let left_arm = &slim.parts[6];
        assert_eq!(left_arm.pivot, [5.0, 2.0, 0.0]);
        assert_eq!(left_arm.boxes[0].offset, [-1.0, -2.0, -2.0]);
        assert_eq!(left_arm.boxes[0].size, [3.0, 12.0, 4.0]);
        assert_eq!(left_arm.boxes[0].uv, [32, 48, 46, 64]);
        assert!(!left_arm.boxes[0].mirror);
        // left_sleeve (7): (-1,-2,-2)/(3,12,4)/(48,48)->(48,48)-(62,64), +0.25.
        let left_sleeve = &slim.parts[7];
        assert_eq!(left_sleeve.boxes[0].size, [3.0, 12.0, 4.0]);
        assert_eq!(left_sleeve.boxes[0].uv, [48, 48, 62, 64]);
        assert!(approx(left_sleeve.boxes[0].deform, 0.25));
        // Everything else identical to wide (§5: head/hat/body/jacket/
        // legs/pants unchanged — indices 0,1,2,3,8,9,10,11).
        for idx in [0usize, 1, 2, 3, 8, 9, 10, 11] {
            assert_eq!(slim.parts[idx], wide.parts[idx], "part {idx} must match wide");
        }
        // Footprint consistency for every slim box (w = 2dz+2dx, h = dz+dy).
        for part in &slim.parts {
            for b in &part.boxes {
                assert!(
                    approx((b.uv[2] - b.uv[0]) as f32, 2.0 * b.size[2] + 2.0 * b.size[0]),
                    "slim footprint width vs size {:?}",
                    b.size
                );
                assert!(
                    approx((b.uv[3] - b.uv[1]) as f32, b.size[2] + b.size[1]),
                    "slim footprint height vs size {:?}",
                    b.size
                );
            }
        }
    }

    #[test]
    fn player_slim_mesh_arms_span_three_px_not_four() {
        // World-space arm extent (sleeves included, deform +0.25 both):
        // wide arms reach ±8.25 model px, slim arms ±7.25 model px — the
        // 1 model-px (1/16 block) difference is exactly the 4px->3px width.
        let slim_mesh = build_player_mesh(true, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0], (64, 64));
        assert_eq!(slim_mesh.len(), 12 * 36);
        let max_x = slim_mesh.iter().map(|v| v.pos[0]).fold(f32::NEG_INFINITY, f32::max);
        let min_x = slim_mesh.iter().map(|v| v.pos[0]).fold(f32::INFINITY, f32::min);
        assert!(approx(max_x, 7.25 / 16.0), "slim arm extent +x {max_x}");
        assert!(approx(min_x, -7.25 / 16.0), "slim arm extent -x {min_x}");
        // Feet/hat extents unchanged from wide (identical leg/hat parts).
        let min_y = slim_mesh.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
        let max_y = slim_mesh.iter().map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(approx(min_y, -0.015625), "slim feet (pants deform) {min_y}");
        assert!(approx(max_y, 2.03125), "slim hat top {max_y}");
        for v in &slim_mesh {
            assert!(v.uv[0] >= -1e-6 && v.uv[0] <= 1.0 + 1e-6, "slim u {}", v.uv[0]);
            assert!(v.uv[1] >= -1e-6 && v.uv[1] <= 1.0 + 1e-6, "slim v {}", v.uv[1]);
        }
        let wide_mesh = build_player_mesh(false, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0], (64, 64));
        assert_eq!(wide_mesh.len(), slim_mesh.len());
        let w_max_x = wide_mesh.iter().map(|v| v.pos[0]).fold(f32::NEG_INFINITY, f32::max);
        assert!(approx(w_max_x, 8.25 / 16.0), "wide arm extent +x {w_max_x}");
        assert!(approx(w_max_x - max_x, 1.0 / 16.0), "arm width delta must be 1px");
    }

    #[test]
    fn shade_follows_mesher_table_by_world_normal() {
        // Top faces 1.0, bottom 0.55, north/south 0.65, east/west 0.8
        // (mesher.rs FACES). At yaw 0 the pig's east (+X world) faces carry
        // 0.8 and its front/back faces 0.65.
        let mesh = build_entity_mesh(EntityKind::Pig, [0.0, 0.0, 0.0], 0.0, [1.0, 1.0]);
        let shades: Vec<f32> = mesh.iter().map(|v| v.shade).collect();
        assert!(shades.iter().any(|s| approx(*s, 1.0)));
        assert!(shades.iter().any(|s| approx(*s, 0.55)));
        assert!(shades.iter().any(|s| approx(*s, 0.65)));
        assert!(shades.iter().any(|s| approx(*s, 0.8)));
    }

    // ---- v0.11 T2: pose engine ----

    fn anim(walk_pos: f32, speed: f32) -> AnimState {
        AnimState {
            walk_pos,
            walk_speed: speed,
            ..AnimState::default()
        }
    }

    #[test]
    fn zero_speed_gives_zero_walk_pose() {
        let pose = pose_at(EntityKind::Pig, &anim(3.7, 0.0));
        assert!(pose.iter().all(|r| *r == [0.0; 3]), "pose {pose:?}");
        let chicken = pose_at(EntityKind::Chicken, &anim(3.7, 0.0));
        assert!(chicken.iter().all(|r| *r == [0.0; 3]), "pose {chicken:?}");
        // Player: everything zero except the vanilla constant ±0.005 rad
        // leg tilt (§2.1 rightLeg.yRot/zRot +, left −) and the idle bob
        // (`bobModelPart` at age 0: zRot ±(cos0·0.05+0.05) = ±0.1, xRot 0),
        // both present at rest (jar `gzo`/`gzj`).
        let player = pose_at(EntityKind::PlayerWide, &anim(3.7, 0.0));
        for (i, rot) in player.iter().enumerate() {
            match i {
                4 | 5 => assert_eq!(*rot, [0.0, 0.0, 0.1], "right arm {i}"),
                6 | 7 => assert_eq!(*rot, [0.0, 0.0, -0.1], "left arm {i}"),
                8 | 9 => assert_eq!(*rot, [0.0, 0.005, 0.005], "right leg {i}"),
                10 | 11 => assert_eq!(*rot, [0.0, -0.005, -0.005], "left leg {i}"),
                _ => assert_eq!(*rot, [0.0; 3], "part {i}"),
            }
        }
    }

    #[test]
    fn quadruped_trot_matches_research_table() {
        // ph = 0: cos(0)=1, cos(π)=-1. Trot: right-hind + left-front in
        // phase (1.4), left-hind + right-front antiphase (-1.4).
        let pose = pose_at(EntityKind::Pig, &anim(0.0, 1.0));
        assert!(approx(pose[2][0], 1.4), "right hind {}", pose[2][0]);
        assert!(approx(pose[3][0], -1.4), "left hind {}", pose[3][0]);
        assert!(approx(pose[4][0], -1.4), "right front {}", pose[4][0]);
        assert!(approx(pose[5][0], 1.4), "left front {}", pose[5][0]);
        // Half a gait cycle later the diagonal pairs swap.
        let half = std::f32::consts::PI / 0.6662;
        let pose = pose_at(EntityKind::Pig, &anim(half, 1.0));
        assert!(approx(pose[2][0], -1.4), "right hind {}", pose[2][0]);
        assert!(approx(pose[5][0], -1.4), "left front {}", pose[5][0]);
    }

    #[test]
    fn player_limbs_swing_antiphase() {
        let pose = pose_at(EntityKind::PlayerWide, &anim(0.0, 1.0));
        // At ph=0: right arm cos(π)=-1, left arm cos(0)=+1,
        // right leg cos(0)·1.4, left leg cos(π)·1.4.
        assert!(approx(pose[4][0], -1.0), "right arm {}", pose[4][0]);
        assert!(approx(pose[6][0], 1.0), "left arm {}", pose[6][0]);
        assert!(approx(pose[8][0], 1.4), "right leg {}", pose[8][0]);
        assert!(approx(pose[10][0], -1.4), "left leg {}", pose[10][0]);
        // Overlay children follow their parents exactly.
        for (child, parent) in [(1, 0), (3, 2), (5, 4), (7, 6), (9, 8), (11, 10)] {
            assert_eq!(pose[child], pose[parent], "overlay {child} != {parent}");
        }
    }

    #[test]
    fn head_look_is_clamped() {
        let state = AnimState {
            head_yaw: 2.0,
            head_pitch: 2.0,
            ..AnimState::default()
        };
        let pose = pose_at(EntityKind::Pig, &state);
        assert!(approx(pose[0][0], HEAD_PITCH_LIMIT), "pitch {}", pose[0][0]);
        assert!(approx(pose[0][1], HEAD_YAW_LIMIT), "yaw {}", pose[0][1]);
        // Inside the limits the value passes through.
        let state = AnimState {
            head_yaw: -0.3,
            head_pitch: 0.2,
            ..AnimState::default()
        };
        let pose = pose_at(EntityKind::Cow, &state);
        assert!(approx(pose[0][0], 0.2) && approx(pose[0][1], -0.3));
    }

    #[test]
    fn whack_offsets_vanish_at_rest_progress_one() {
        // Regression: main's hand swing reports progress 1.0 at rest;
        // the ±5px pivots must be zero there or arms fly off the body.
        for off in player_attack_offsets(1.0) {
            assert_eq!(off, [0.0, 0.0, 0.0]);
        }
        for off in player_attack_offsets(0.0) {
            assert_eq!(off, [0.0, 0.0, 0.0]);
        }
        let mid = player_attack_offsets(0.5);
        assert!(mid[4][0].abs() > 1.0, "mid-swing pivots must move: {mid:?}");
    }

    #[test]
    fn whack_swing_at_half_progress_matches_the_curve() {
        let state = AnimState {
            swing: 0.5,
            ..AnimState::default()
        };
        let pose = pose_at(EntityKind::PlayerWide, &state);
        // t=0.5: bodyYaw = sin(sqrt(.5)·2π)·0.2; e4 = 1-(1-t)^4;
        // arc = sin(e4·π); u = sin(t·π)·(0.7-head.x)·0.75; arm.x -= arc·1.2+u,
        // arm.y += bodyYaw·2, arm.z += sin(t·π)·-0.4.
        let body_yaw = ((0.5f32).sqrt() * std::f32::consts::TAU).sin() * 0.2;
        let e4 = 1.0 - (0.5f32).powi(4);
        let arc = (e4 * std::f32::consts::PI).sin();
        let u = (0.5 * std::f32::consts::PI).sin() * 0.7 * 0.75;
        assert!(approx(pose[2][1], body_yaw), "body yaw {}", pose[2][1]);
        assert!(approx(pose[4][0], -(arc * 1.2 + u)), "arm x {}", pose[4][0]);
        assert!(approx(pose[4][1], body_yaw * 2.0), "arm y {}", pose[4][1]);
        // Jar applies the idle bob after the attack pose: at age 0 the
        // right arm zRot gains +(cos0·0.05+0.05) = +0.1 over the WHACK -0.4.
        assert!(approx(pose[4][2], -0.3), "arm z {}", pose[4][2]);
        // Off arm rolls by the body twist (jar setupAttackAnimation).
        assert!(approx(pose[6][0], body_yaw), "left arm x {}", pose[6][0]);
    }

    #[test]
    fn sheep_graze_pose_and_wool_follow() {
        let state = AnimState {
            graze_tick: 20.0,
            ..AnimState::default()
        };
        let pose = pose_at(EntityKind::Sheep, &state);
        // Jar `Sheep.getHeadEatAngleScale`: pitch is the angle scale
        // outright (0.62831855 + 0.21991149·sin(((20-4)/32)·28.7)); the
        // 9px drop is a translation (`pose_offsets_at`), not pitch.
        let expected = 0.62831855f32
            + 0.21991149 * (((20.0f32 - 4.0) / 32.0) * 28.7).sin();
        assert!(approx(pose[0][0], expected), "head {}", pose[0][0]);
        let offsets = pose_offsets_at(EntityKind::Sheep, &state);
        assert_eq!(offsets[0], [0.0, 9.0, 0.0], "plateau drop = 9px");
        assert_eq!(offsets[6], offsets[0], "wool head follows");
        // Wool layer mirrors the base pose (same pivots).
        for i in 0..6 {
            assert_eq!(pose[i + 6], pose[i], "wool part {}", i + 6);
        }
        // Ramps: t>36 uses the corrected (40-t+pt)/4 ramp → here plain
        // (40-t)/4 rotation-only approximation, angle still on the ramp.
        let ramp = pose_at(
            EntityKind::Sheep,
            &AnimState {
                graze_tick: 38.0,
                ..AnimState::default()
            },
        );
        assert!(ramp[0][0] < pose[0][0]);
    }

    #[test]
    fn chicken_wings_flap_symmetrically() {
        let state = AnimState {
            flap: std::f32::consts::FRAC_PI_2,
            flap_speed: 1.0,
            ..AnimState::default()
        };
        let pose = pose_at(EntityKind::Chicken, &state);
        // wing = (sin(π/2)+1)·1 = 2; right +2, left −2.
        assert!(approx(pose[6][2], 2.0), "right wing {}", pose[6][2]);
        assert!(approx(pose[7][2], -2.0), "left wing {}", pose[7][2]);
        // Beak and wattle follow the head.
        let look = pose_at(
            EntityKind::Chicken,
            &AnimState {
                head_yaw: 0.4,
                ..AnimState::default()
            },
        );
        assert_eq!(look[1], look[0]);
        assert_eq!(look[2], look[0]);
    }

    #[test]
    fn creeper_and_chicken_legs_match_jar_phases() {
        // Jar `CreeperModel.setupAnim`: rightHind/leftFront cos(ph).
        let creeper = pose_at(EntityKind::Creeper, &anim(0.0, 1.0));
        assert!(approx(creeper[2][0], 1.4), "right hind {}", creeper[2][0]);
        assert!(approx(creeper[3][0], -1.4), "left hind {}", creeper[3][0]);
        assert!(approx(creeper[4][0], -1.4), "right front {}", creeper[4][0]);
        assert!(approx(creeper[5][0], 1.4), "left front {}", creeper[5][0]);
        // Jar `ChickenModel.setupAnim`: rightLeg cos(ph), leftLeg cos(ph+π).
        let chicken = pose_at(EntityKind::Chicken, &anim(0.0, 1.0));
        assert!(approx(chicken[4][0], 1.4), "right leg {}", chicken[4][0]);
        assert!(approx(chicken[5][0], -1.4), "left leg {}", chicken[5][0]);
    }

    #[test]
    fn every_species_builds_a_valid_mesh() {
        // v1.0.0-alpha.1: the full hostile roster must build
        // non-empty meshes with in-range UVs and pose slices aligned
        // with their part lists (guards the shared-geometry routing).
        let mut kinds: Vec<EntityKind> = EntityKind::ALL.to_vec();
        kinds.extend(EntityKind::HOSTILE.iter().copied());
        kinds.push(EntityKind::PlayerWide);
        for kind in kinds {
            let model = model_for(kind);
            assert!(!model.parts.is_empty(), "{kind:?} has no parts");
            let pose = pose_at(kind, &AnimState::default());
            assert_eq!(pose.len(), model.parts.len(), "{kind:?} pose length");
            let mesh = build_entity_mesh(kind, [0.0, 64.0, 0.0], 0.0, [1.0, 1.0]);
            assert!(!mesh.is_empty(), "{kind:?} mesh empty");
            assert_eq!(mesh.len() % 6, 0, "{kind:?} mesh not triangulated");
            for v in &mesh {
                assert!(
                    (0.0..=1.0).contains(&v.uv[0]) && (0.0..=1.0).contains(&v.uv[1]),
                    "{kind:?} uv out of range: {:?}",
                    v.uv
                );
            }
        }
    }

    #[test]
    fn zombie_and_skeleton_arm_overrides_match_jar() {
        // Zombie at rest, aggressive: base -π/1.5, yRot ∓0.1, bob at age 0.
        let zombie = pose_at(
            EntityKind::Zombie,
            &AnimState {
                aggressive: true,
                ..AnimState::default()
            },
        );
        let base = -std::f32::consts::PI / 1.5;
        // Zombie model strips overlays (beta.5.6): compacted indices
        // (right arm = 2, left arm = 3), like the skeleton below.
        assert!(approx(zombie[2][0], base), "right arm {}", zombie[2][0]);
        assert!(approx(zombie[3][0], base), "left arm {}", zombie[3][0]);
        assert!(approx(zombie[2][1], -0.1) && approx(zombie[3][1], 0.1));
        assert!(approx(zombie[2][2], 0.1) && approx(zombie[3][2], -0.1));
        // Calm zombie: -π/2.25.
        let calm = pose_at(EntityKind::Zombie, &AnimState::default());
        assert!(approx(calm[2][0], -std::f32::consts::PI / 2.25));
        // Skeleton aiming (aggressive, attackTime 0): arms level -π/2.
        let skel = pose_at(
            EntityKind::Skeleton,
            &AnimState {
                aggressive: true,
                ..AnimState::default()
            },
        );
        // Skeleton models strip overlays: compacted indices
        // (right arm = 2, left arm = 3; beta.5.4).
        assert!(approx(skel[2][0], -std::f32::consts::FRAC_PI_2));
        assert!(approx(skel[3][0], -std::f32::consts::FRAC_PI_2));
        assert!(approx(skel[2][1], -0.1) && approx(skel[3][1], 0.1));
        // Not aggressive: no override, walk pose stands.
        let idle = pose_at(EntityKind::Skeleton, &anim(0.0, 1.0));
        assert!(approx(idle[2][0], -1.0), "idle right arm {}", idle[2][0]);
    }

    #[test]
    fn swim_stroke_and_attack_offsets_match_jar() {
        // Attack pivot offsets at t=0.5: θ = sin(√.5·2π)·0.2.
        let offs = player_attack_offsets(0.5);
        let theta = ((0.5f32).sqrt() * std::f32::consts::TAU).sin() * 0.2;
        assert!(approx(offs[4][0], -5.0 * theta.cos()));
        assert!(approx(offs[4][2], 5.0 * theta.sin()));
        assert_eq!(offs[5], offs[4], "sleeve follows arm");
        assert!(approx(offs[6][0], 5.0 * theta.cos()));
        assert!(player_attack_offsets(0.0).iter().all(|o| *o == [0.0; 3]));
        // Swim phase A at walk_pos 0 (phase 0): arms blend fully (swim=1)
        // to xRot 0, yRot π; head pitch rotLerp to -π/4.
        let state = AnimState {
            swim: 1.0,
            ..AnimState::default()
        };
        let pose = pose_at(EntityKind::PlayerWide, &state);
        assert!(approx(pose[0][0], -std::f32::consts::FRAC_PI_4), "head {}", pose[0][0]);
        assert!(approx(pose[4][0], 0.0), "right arm x {}", pose[4][0]);
        assert!(
            approx(pose[6][1].abs(), std::f32::consts::PI),
            "left arm y {}",
            pose[6][1]
        );
        // Swinging zeroes the right swim factor: right arm keeps its
        // walk/bob pose instead of blending to the stroke pose.
        let swinging = pose_at(
            EntityKind::PlayerWide,
            &AnimState {
                swim: 1.0,
                swing: 0.5,
                ..AnimState::default()
            },
        );
        let dry = pose_at(
            EntityKind::PlayerWide,
            &AnimState {
                swing: 0.5,
                ..AnimState::default()
            },
        );
        assert!(approx(swinging[4][1], dry[4][1]), "right arm must not swim-blend");
    }

    #[test]
    fn item_and_bow_arm_poses_match_jar() {
        // ITEM pose at walk_pos 0: right xRot = -1*0.5-0.31415927, yRot 0.
        let held = pose_at(
            EntityKind::PlayerWide,
            &AnimState {
                walk_pos: 0.0,
                walk_speed: 1.0,
                holding_item: true,
                ..AnimState::default()
            },
        );
        assert!(approx(held[4][0], -0.5 - 0.31415927), "held {}", held[4][0]);
        assert!(approx(held[4][1], 0.0));
        // BOW_AND_ARROW: both arms -π/2+headPitch, yRot -0.1/+0.5 offsets.
        let bow = pose_at(
            EntityKind::PlayerWide,
            &AnimState {
                aiming_bow: true,
                head_yaw: 0.3,
                head_pitch: 0.2,
                ..AnimState::default()
            },
        );
        assert!(approx(bow[4][0], -std::f32::consts::FRAC_PI_2 + 0.2));
        assert!(approx(bow[6][0], -std::f32::consts::FRAC_PI_2 + 0.2));
        assert!(approx(bow[4][1], -0.1 + 0.3));
        assert!(approx(bow[6][1], 0.1 + 0.3 + 0.4));
    }

    /// Bounds `(u0, v0, u1, v1)` of a vertex run's UVs.
    fn uv_bounds(verts: &[Vertex]) -> [f32; 4] {
        let mut b = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for v in verts {
            b[0] = b[0].min(v.uv[0]);
            b[1] = b[1].min(v.uv[1]);
            b[2] = b[2].max(v.uv[0]);
            b[3] = b[3].max(v.uv[1]);
        }
        b
    }

    #[test]
    fn player_emitted_face_uvs_match_section5_and_hd_normalization() {
        // §5 wide table: head front (8,8)-(16,16), right-arm front
        // (44,20)-(48,32), as emitted (not just the stored footprint).
        let mesh = build_entity_mesh(EntityKind::PlayerWide, [0.0; 3], 0.0, [1.0, 1.0]);
        let head_front = uv_bounds(&mesh[0..6]);
        assert!(approx(head_front[0], 8.0 / 64.0) && approx(head_front[1], 8.0 / 64.0));
        assert!(approx(head_front[2], 16.0 / 64.0) && approx(head_front[3], 16.0 / 64.0));
        // Part order head, hat, body, jacket, right_arm → box at 4*36.
        let arm_front = uv_bounds(&mesh[4 * 36..4 * 36 + 6]);
        assert!(approx(arm_front[0], 44.0 / 64.0) && approx(arm_front[1], 20.0 / 64.0));
        assert!(approx(arm_front[2], 48.0 / 64.0) && approx(arm_front[3], 32.0 / 64.0));
        // Front-face V is upright: the top vertices carry the smaller v.
        let top_v = mesh[0..6]
            .iter()
            .filter(|v| v.pos[1] > 2.0 - 1e-4)
            .map(|v| v.uv[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let bottom_v = mesh[0..6]
            .iter()
            .filter(|v| v.pos[1] < 2.0 - 1e-4)
            .map(|v| v.uv[1])
            .fold(f32::INFINITY, f32::min);
        assert!(
            top_v < bottom_v,
            "head front V flipped: top {top_v} bottom {bottom_v}"
        );
        // A 2x HD skin keeps the same normalized UVs: normalization is
        // rect/jar (rect*real/jar / real cancels), never rect/real.
        let hd =
            build_entity_mesh_with_size(EntityKind::PlayerWide, [0.0; 3], 0.0, [1.0, 1.0], (128, 128));
        assert_eq!(mesh.len(), hd.len());
        for (a, b) in mesh.iter().zip(hd.iter()) {
            assert!(approx(a.uv[0], b.uv[0]) && approx(a.uv[1], b.uv[1]));
        }
    }

    #[test]
    fn player_positive_head_pitch_tips_the_face_down() {
        // `pose_at` head X is a part-space rotation: positive tips the face
        // DOWN (part Y points down), so main.rs negates Player::pitch
        // (positive = looking up) before building the state.
        let build = |head_pitch: f32| {
            let pose = pose_at(
                EntityKind::PlayerWide,
                &AnimState {
                    head_pitch,
                    ..AnimState::default()
                },
            );
            build_player_mesh_posed(false, &pose, [0.0; 3], 0.0, [1.0, 1.0], (64, 64))
        };
        let avg_y = |m: &[Vertex]| m[0..6].iter().map(|v| v.pos[1]).sum::<f32>() / 6.0;
        let rest = build(0.0);
        let down = build(0.5);
        assert!(
            avg_y(&down) < avg_y(&rest),
            "positive pitch must lower the face: {} vs {}",
            avg_y(&down),
            avg_y(&rest)
        );
    }

    #[test]
    fn entity_face_uv_oracle() {
        // Independent re-derivation of the face UV convention (vanilla
        // skin net + outside-viewer reading; y-down part space, engine
        // z = -part z so the part NORTH face is the character's front):
        //  - side faces keep the texture upright (v0 on the min-Y edge); u
        //    follows the horizontal axis seen from outside (north/front:
        //    u0 at x min; south/back: u0 at x max; west: u0 at z max;
        //    east: u0 at z min);
        //  - physical top (minY): u0 at x min, v0 at z min;
        //  - physical bottom (maxY): u0 at x min, v0 at z max.
        // Mirror flips U inside the rect. Every box of every model must
        // satisfy it, and the six rects must equal the footprint formula.
        for kind in EntityKind::ALL {
            let model = model_for(kind);
            for (pi, part) in model.parts.iter().enumerate() {
                for (bi, b) in part.boxes.iter().enumerate() {
                    let rects = face_rects_px(b);
                    for (fi, face) in FACES.iter().enumerate() {
                        let rect = rects[face.rect];
                        for (ci, corner) in face.corners.iter().enumerate() {
                            let (su, sv) = face.uv_sel[ci];
                            let got_u = if su ^ b.mirror { rect[2] } else { rect[0] };
                            let got_v = if sv { rect[3] } else { rect[1] };
                            let (mut eu, ev) = match fi {
                                0 => (corner[0], corner[1]),
                                1 => (1.0 - corner[0], corner[1]),
                                2 => (1.0 - corner[2], corner[1]),
                                3 => (corner[2], corner[1]),
                                4 => (corner[0], corner[2]),
                                _ => (corner[0], 1.0 - corner[2]),
                            };
                            if b.mirror {
                                eu = 1.0 - eu;
                            }
                            let exp_u = rect[0] + eu * (rect[2] - rect[0]);
                            let exp_v = rect[1] + ev * (rect[3] - rect[1]);
                            assert!(
                                (got_u - exp_u).abs() < 1e-4 && (got_v - exp_v).abs() < 1e-4,
                                "{kind:?} part {pi} box {bi} face {fi} corner {ci}: \
                                 got ({got_u},{got_v}) expected ({exp_u},{exp_v})"
                            );
                        }
                    }
                    // The six rects are exactly the footprint formula set.
                    let (u, v) = (b.uv[0] as f32, b.uv[1] as f32);
                    let (dx, dy, dz) = (b.size[0], b.size[1], b.size[2]);
                    let expected = [
                        [u + dz, v + dz, u + dz + dx, v + dz + dy],
                        [u + 2.0 * dz + dx, v + dz, u + 2.0 * dz + 2.0 * dx, v + dz + dy],
                        [u, v + dz, u + dz, v + dz + dy],
                        [u + dz + dx, v + dz, u + 2.0 * dz + dx, v + dz + dy],
                        [u + dz, v, u + dz + dx, v + dz],
                        [u + dz + dx, v, u + dz + 2.0 * dx, v + dz],
                    ];
                    for fi in 0..6 {
                        assert_eq!(
                            rects[FACES[fi].rect],
                            expected[fi],
                            "{kind:?} part {pi} box {bi} face {fi} rect"
                        );
                    }
                    // All six rects are pairwise distinct (no face shares
                    // another face's rect) - except for zero-thickness
                    // plates (wings, ears), whose two coincident faces are
                    // degenerate by construction.
                    if b.size.iter().all(|s| *s > 0.0) {
                        for a in 0..6 {
                            for c in (a + 1)..6 {
                                assert_ne!(
                                    rects[FACES[a].rect],
                                    rects[FACES[c].rect],
                                    "{kind:?} part {pi} box {bi}: faces {a} and {c} share a rect"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn posed_builder_with_empty_pose_is_byte_identical() {
        let plain = build_entity_mesh(EntityKind::Pig, [1.0, 2.0, 3.0], 45.0, [0.5, 1.0]);
        let posed = build_entity_mesh_posed(
            EntityKind::Pig,
            [1.0, 2.0, 3.0],
            45.0,
            [0.5, 1.0],
            &[],
        );
        assert_eq!(plain, posed);
        let plain_player = build_player_mesh(false, [0.0; 3], 0.0, [1.0, 1.0], (64, 64));
        let posed_player = build_player_mesh_posed(
            false,
            &[],
            [0.0; 3],
            0.0,
            [1.0, 1.0],
            (64, 64),
        );
        assert_eq!(plain_player, posed_player);
    }
}




