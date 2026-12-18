use std::path::PathBuf;

use image::imageops::FilterType;
use image::DynamicImage;

pub const ATLAS_TILES: u32 = 2048;
pub const TILE_PX: u32 = 16;
pub const ATLAS_W: u32 = 256;
pub const ATLAS_H: u32 = 2048;

/// Plains biome tints applied to pack-sourced grayscale grass/leaves tiles
/// at compose time (real packs ship those textures grayscale).
pub const GRASS_TINT: [u8; 3] = [0x91, 0xBD, 0x59];
pub const FOLIAGE_TINT: [u8; 3] = [0x48, 0xB5, 0x18];

/// Resource-pack key of the grass-side overlay composited over tile 1.
const GRASS_SIDE_OVERLAY_PATH: &str = "block/grass_block_side_overlay.png";

/// Rounded per-channel multiply: `(c * t + 127) / 255`.
fn tint_channel(c: u8, t: u8) -> u8 {
    ((c as u32 * t as u32 + 127) / 255) as u8
}

fn tint_px(px: &mut [u8; 4], tint: [u8; 3]) {
    px[0] = tint_channel(px[0], tint[0]);
    px[1] = tint_channel(px[1], tint[1]);
    px[2] = tint_channel(px[2], tint[2]);
}

/// RGBA8 atlas image, top row first. Width/height are in pixels.
pub struct AtlasImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Companion art that rides with the atlas to the renderer: the mining
    /// crack strip and the sun/moon/cloud billboards (pack-sourced when the
    /// pack ships them, procedural otherwise). Delivered inside this struct
    /// so no extra wiring in `main` is needed.
    pub aux: AuxTextures,
}

/// One RGBA8 image, top row first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TexImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl TexImage {
    fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self { width, height, rgba }
    }
}

/// Stages in the mining-crack strip (vanilla `destroy_stage_0..9`).
pub const DESTROY_STAGES: u32 = 10;
/// Edge of one crack stage tile in pixels.
pub const DESTROY_TILE_PX: u32 = 16;

/// Vanilla destroy-stage textures, in stage order.
const DESTROY_STAGE_PATHS: [&str; 10] = [
    "block/destroy_stage_0.png",
    "block/destroy_stage_1.png",
    "block/destroy_stage_2.png",
    "block/destroy_stage_3.png",
    "block/destroy_stage_4.png",
    "block/destroy_stage_5.png",
    "block/destroy_stage_6.png",
    "block/destroy_stage_7.png",
    "block/destroy_stage_8.png",
    "block/destroy_stage_9.png",
];

/// Pack key of the sun billboard (26.4 path, verified in the zip).
pub const SUN_TEXTURE_PATH: &str = "environment/celestial/sun.png";
/// Pack key of the moon billboard (26.4 path, verified in the zip).
pub const MOON_TEXTURE_PATH: &str = "environment/celestial/moon/full_moon.png";
/// Pack key of the cloud layer texture (26.4 path, verified in the zip).
pub const CLOUDS_TEXTURE_PATH: &str = "environment/clouds.png";

/// Pack keys beyond [`TILE_PATHS`] consumed by [`compose_atlas`]; the
/// resource-pack loader includes them in its needed-keys set.
pub const AUX_TEXTURE_KEYS: [&str; 13] = [
    DESTROY_STAGE_PATHS[0],
    DESTROY_STAGE_PATHS[1],
    DESTROY_STAGE_PATHS[2],
    DESTROY_STAGE_PATHS[3],
    DESTROY_STAGE_PATHS[4],
    DESTROY_STAGE_PATHS[5],
    DESTROY_STAGE_PATHS[6],
    DESTROY_STAGE_PATHS[7],
    DESTROY_STAGE_PATHS[8],
    DESTROY_STAGE_PATHS[9],
    SUN_TEXTURE_PATH,
    MOON_TEXTURE_PATH,
    CLOUDS_TEXTURE_PATH,
];

/// Companion textures built alongside the block atlas: the crack strip
/// (`DESTROY_STAGES * DESTROY_TILE_PX` x `DESTROY_TILE_PX`, stage N at
/// columns `N * DESTROY_TILE_PX`) and the sky billboards.
#[derive(Clone)]
pub struct AuxTextures {
    pub crack: TexImage,
    pub sun: TexImage,
    pub moon: TexImage,
    pub clouds: TexImage,
}


/// Relative path under `textures/` for each tile index (indices match the
/// block registry in `block.rs`: grass top/side, dirt, stone, planks, log
/// side/top, leaves, sand, glass, water, bedrock, cobblestone; then item
/// icons and the crafting-table faces in row 1 of the atlas; then the
/// v0.6 block tiles 22..=35 in row 1/2 of the 16x3 atlas; then the ore item
/// icons 36..=43 on row 2; then the v0.8 face tiles 44..=47 on row 2).
pub const TILE_PATHS: [Option<&'static str>; 2048] = [
    Some("block/grass_block_top.png"),
    Some("block/grass_block_side.png"),
    Some("block/dirt.png"),
    Some("block/stone.png"),
    Some("block/oak_planks.png"),
    Some("block/oak_log.png"),
    Some("block/oak_log_top.png"),
    Some("block/oak_leaves.png"),
    Some("block/sand.png"),
    Some("block/glass.png"),
    Some("block/water_still.png"),
    Some("block/bedrock.png"),
    Some("block/cobblestone.png"),
    Some("item/stick.png"),
    Some("item/wooden_pickaxe.png"),
    Some("item/stone_pickaxe.png"),
    Some("block/crafting_table_top.png"),
    Some("block/crafting_table_side.png"),
    Some("block/crafting_table_front.png"),
    Some("item/wooden_axe.png"),
    Some("item/stone_axe.png"),
    Some("item/apple.png"),
    Some("block/sandstone.png"),
    Some("block/snow.png"),
    Some("block/grass_block_snow.png"),
    Some("block/cactus_side.png"),
    Some("block/cactus_top.png"),
    Some("block/deepslate.png"),
    Some("block/coal_ore.png"),
    Some("block/iron_ore.png"),
    Some("block/copper_ore.png"),
    Some("block/gold_ore.png"),
    Some("block/redstone_ore.png"),
    Some("block/lapis_ore.png"),
    Some("block/diamond_ore.png"),
    Some("block/emerald_ore.png"),
    Some("item/coal.png"),
    Some("item/raw_iron.png"),
    Some("item/raw_copper.png"),
    Some("item/raw_gold.png"),
    Some("item/redstone.png"),
    Some("item/lapis_lazuli.png"),
    Some("item/diamond.png"),
    Some("item/emerald.png"),
    Some("block/deepslate_top.png"),
    Some("block/sandstone_top.png"),
    Some("block/sandstone_bottom.png"),
    Some("block/cactus_bottom.png"),
    // v0.13 block batch (tiles 48..=79, rows 3-4 of the 16x5 atlas).
    Some("block/stone_bricks.png"),
    Some("block/pumpkin_side.png"),
    Some("block/pumpkin_top.png"),
    Some("block/melon_side.png"),
    Some("block/melon_top.png"),
    Some("block/bookshelf.png"),
    Some("block/hay_block_side.png"),
    Some("block/hay_block_top.png"),
    Some("block/terracotta.png"),
    Some("block/white_wool.png"),
    Some("block/red_wool.png"),
    Some("block/glowstone.png"),
    Some("block/quartz_block_side.png"),
    Some("block/quartz_block_top.png"),
    Some("block/quartz_block_bottom.png"),
    Some("block/purpur_block.png"),
    Some("block/end_stone.png"),
    Some("block/obsidian.png"),
    Some("block/netherrack.png"),
    Some("block/soul_sand.png"),
    Some("block/gravel.png"),
    Some("block/clay.png"),
    Some("block/tnt_side.png"),
    Some("block/tnt_top.png"),
    Some("block/tnt_bottom.png"),
    Some("block/birch_log.png"),
    Some("block/birch_log_top.png"),
    Some("block/birch_planks.png"),
    Some("block/spruce_log.png"),
    Some("block/spruce_log_top.png"),
    Some("block/spruce_planks.png"),
    Some("block/ice.png"),
    // v0.16 item icons (tiles 80..=93; 94-95 spare).
    Some("item/wooden_sword.png"),
    Some("item/stone_sword.png"),
    Some("item/rotten_flesh.png"),
    Some("item/bone.png"),
    Some("item/arrow.png"),
    Some("item/bow.png"),
    Some("item/string.png"),
    Some("item/gunpowder.png"),
    Some("item/leather.png"),
    Some("item/feather.png"),
    Some("item/porkchop.png"),
    Some("item/beef.png"),
    Some("item/chicken.png"),
    Some("item/mutton.png"),
    // v0.19 furnace + iron tier (tiles 94..=108; 109-111 spare).
    Some("block/furnace_side.png"),
    Some("block/furnace_top.png"),
    Some("block/furnace_front.png"),
    Some("block/furnace_front_on.png"),
    Some("item/iron_ingot.png"),
    Some("item/iron_pickaxe.png"),
    Some("item/iron_axe.png"),
    Some("item/iron_sword.png"),
    Some("item/cooked_porkchop.png"),
    Some("item/cooked_beef.png"),
    Some("item/cooked_chicken.png"),
    Some("item/cooked_mutton.png"),
    Some("item/copper_ingot.png"),
    Some("item/gold_ingot.png"),
    Some("item/charcoal.png"),
    // v0.22 doors/candle (tiles 109-111).
    Some("block/oak_door_bottom.png"),
    Some("block/oak_door_top.png"),
    Some("item/honeycomb.png"),
    // v0.28 pistons + slime ball (tiles 112-115).
    Some("block/piston_side.png"),
    Some("block/piston_front.png"),
    Some("block/piston_top.png"),
    Some("item/slime_ball.png"),
    // v0.35 chest (tiles 116-119; 120-127 spare). Vanilla chests use
    // the entity sheet (entity/chest/normal.png), which the block
    // atlas cannot cut per-face, so these are procedural tiles with
    // pack-override keys for packs that ship block-level chest tiles.
    Some("block/chest_top.png"),
    Some("block/chest_side.png"),
    Some("block/chest_front.png"),
    Some("block/chest_lid_front.png"),
    // v0.35.2 comparator/lamp/quartz (tiles 120-124; 125-127 spare).
    Some("block/redstone_lamp.png"),
    Some("block/redstone_lamp_on.png"),
    Some("block/comparator.png"),
    Some("block/comparator_on.png"),
    Some("item/quartz.png"),
    // v0.35.3 visual batch (tiles 125-147; 148-159 spare): block
    // textures the jar models reference that the atlas lacked.
    Some("block/redstone_dust.png"),
    Some("block/redstone_torch.png"),
    Some("block/redstone_torch_off.png"),
    Some("block/spruce_door_bottom.png"),
    Some("block/spruce_door_top.png"),
    Some("block/birch_door_bottom.png"),
    Some("block/birch_door_top.png"),
    Some("block/oak_trapdoor.png"),
    Some("block/spruce_trapdoor.png"),
    Some("block/birch_trapdoor.png"),
    Some("block/candle.png"),
    Some("block/candle_lit.png"),
    Some("block/white_candle.png"),
    Some("block/white_candle_lit.png"),
    Some("block/orange_candle.png"),
    Some("block/orange_candle_lit.png"),
    Some("block/lever.png"),
    Some("block/smooth_stone.png"),
    Some("block/repeater.png"),
    Some("block/repeater_on.png"),
    Some("block/piston_bottom.png"),
    Some("block/piston_top_sticky.png"),
    Some("block/piston_inner.png"),
    // v0.35.3 barrel (tiles 148-150; 151-159 spare).
    Some("block/barrel_side.png"),
    Some("block/barrel_top.png"),
    Some("block/barrel_bottom.png"),
    Some("item/flint.png"),
    Some("item/tripwire_hook.png"),
    // v1.0.0-alpha.1 hostile-mob drops (tiles 153-158; 159 spare).
    Some("item/ender_pearl.png"),
    Some("item/blaze_rod.png"),
    Some("item/ghast_tear.png"),
    Some("item/phantom_membrane.png"),
    Some("item/spider_eye.png"),
    Some("item/prismarine_shard.png"),
    // v1.0.0-alpha.2 spawn eggs (tiles 159-181, SPAWN_EGG_KINDS order).
    Some("item/pig_spawn_egg.png"),
    Some("item/cow_spawn_egg.png"),
    Some("item/sheep_spawn_egg.png"),
    Some("item/chicken_spawn_egg.png"),
    Some("item/zombie_spawn_egg.png"),
    Some("item/skeleton_spawn_egg.png"),
    Some("item/creeper_spawn_egg.png"),
    Some("item/spider_spawn_egg.png"),
    Some("item/husk_spawn_egg.png"),
    Some("item/drowned_spawn_egg.png"),
    Some("item/stray_spawn_egg.png"),
    Some("item/bogged_spawn_egg.png"),
    Some("item/wither_skeleton_spawn_egg.png"),
    Some("item/cave_spider_spawn_egg.png"),
    Some("item/enderman_spawn_egg.png"),
    Some("item/witch_spawn_egg.png"),
    Some("item/pillager_spawn_egg.png"),
    Some("item/vindicator_spawn_egg.png"),
    Some("item/evoker_spawn_egg.png"),
    Some("item/slime_spawn_egg.png"),
    Some("item/magma_cube_spawn_egg.png"),
    Some("item/phantom_spawn_egg.png"),
    Some("item/warden_spawn_egg.png"),
    // beta.4b cave blocks (tiles 182-184; 185-191 spare).
    Some("block/sculk.png"),
    Some("block/moss_block.png"),
    Some("block/dripstone_block.png"),
    // beta.5.4 diamond tools + flint & steel + fire (tiles 185-189).
    Some("item/diamond_pickaxe.png"),
    Some("item/diamond_axe.png"),
    Some("item/diamond_sword.png"),
    Some("item/flint_and_steel.png"),
    Some("block/fire_0.png"),
    None,
    None,
    Some("block/jungle_log.png"),
    Some("block/jungle_log_top.png"),
    Some("block/jungle_planks.png"),
    Some("block/granite.png"),
    Some("block/diorite.png"),
    Some("block/andesite.png"),
    Some("block/polished_granite.png"),
    Some("block/polished_diorite.png"),
    Some("block/polished_andesite.png"),
    Some("block/tuff.png"),
    Some("block/calcite.png"),
    Some("block/red_sand.png"),
    Some("block/red_sandstone.png"),
    Some("block/cobbled_deepslate.png"),
    Some("block/polished_deepslate.png"),
    Some("block/deepslate_bricks.png"),
    Some("block/deepslate_tiles.png"),
    Some("block/smooth_stone.png"),
    Some("item/golden_pickaxe.png"),
    Some("item/golden_axe.png"),
    Some("item/golden_sword.png"),
    Some("item/wooden_shovel.png"),
    Some("item/stone_shovel.png"),
    Some("item/iron_shovel.png"),
    Some("item/golden_shovel.png"),
    Some("item/diamond_shovel.png"),
    Some("item/wooden_hoe.png"),
    Some("item/stone_hoe.png"),
    Some("item/iron_hoe.png"),
    Some("item/golden_hoe.png"),
    Some("item/diamond_hoe.png"),
    Some("block/lava_still.png"),
    Some("block/snow.png"),
    Some("block/coarse_dirt.png"),
    Some("block/packed_ice.png"),
    Some("block/powder_snow.png"),
    Some("block/ice.png"),
    Some("block/terracotta.png"),
    Some("block/white_terracotta.png"),
    Some("block/orange_terracotta.png"),
    Some("block/yellow_terracotta.png"),
    Some("block/red_terracotta.png"),
    Some("block/brown_terracotta.png"),
    Some("block/light_gray_terracotta.png"),
    Some("block/mud.png"),
    Some("block/podzol_side.png"),
    Some("block/mycelium_side.png"),
    Some("block/podzol_top.png"),
    Some("block/mycelium_top.png"),
    Some("item/snowball.png"),
    Some("block/deepslate_iron_ore.png"),
    Some("block/raw_iron_block.png"),
    Some("block/raw_copper_block.png"),
    Some("block/deepslate_coal_ore.png"),
    Some("block/deepslate_copper_ore.png"),
    Some("block/deepslate_gold_ore.png"),
    Some("block/deepslate_redstone_ore.png"),
    Some("block/deepslate_lapis_ore.png"),
    Some("block/deepslate_diamond_ore.png"),
    Some("block/deepslate_emerald_ore.png"),
    Some("block/infested_stone.png"),
    Some("block/infested_deepslate.png"),
    Some("block/dark_oak_planks.png"),
    Some("block/dark_oak_fence.png"),
    Some("block/rail.png"),
    Some("block/cobweb.png"),
    Some("block/glow_lichen.png"),
    Some("block/pointed_dripstone.png"),
    Some("block/amethyst_block.png"),
    Some("block/budding_amethyst.png"),
    Some("block/amethyst_cluster.png"),
    Some("block/small_amethyst_bud.png"),
    Some("block/medium_amethyst_bud.png"),
    Some("block/large_amethyst_bud.png"),
    Some("block/smooth_basalt.png"),
    Some("block/chiseled_sandstone.png"),
    Some("block/cut_sandstone.png"),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    Some("all.png"),
    Some("block/acacia_door_bottom.png"),
    Some("block/acacia_leaves.png"),
    Some("block/acacia_log.png"),
    Some("block/acacia_log_top.png"),
    Some("block/acacia_planks.png"),
    Some("block/acacia_sapling.png"),
    Some("block/acacia_shelf.png"),
    Some("block/acacia_trapdoor.png"),
    Some("block/activator_rail.png"),
    Some("block/allium.png"),
    Some("block/ancient_debris_side.png"),
    Some("block/ancient_debris_top.png"),
    Some("block/anvil.png"),
    Some("block/azalea_leaves.png"),
    Some("block/azalea_side.png"),
    Some("block/azalea_top.png"),
    Some("block/azure_bluet.png"),
    Some("block/bamboo_block.png"),
    Some("block/bamboo_block_top.png"),
    Some("block/bamboo_door_bottom.png"),
    Some("block/bamboo_fence.png"),
    Some("block/bamboo_fence_gate.png"),
    Some("block/bamboo_mosaic.png"),
    Some("block/bamboo_planks.png"),
    Some("block/bamboo_shelf.png"),
    Some("block/bamboo_stage0.png"),
    Some("block/bamboo_stalk.png"),
    Some("block/bamboo_trapdoor.png"),
    Some("block/basalt_side.png"),
    Some("block/basalt_top.png"),
    Some("block/bee_nest_bottom.png"),
    Some("block/bee_nest_front.png"),
    Some("block/bee_nest_side.png"),
    Some("block/beehive_end.png"),
    Some("block/beehive_front.png"),
    Some("block/beehive_side.png"),
    Some("block/beetroots_stage0.png"),
    Some("block/big_dripleaf_side.png"),
    Some("block/big_dripleaf_stem.png"),
    Some("block/big_dripleaf_tip.png"),
    Some("block/big_dripleaf_top.png"),
    Some("block/birch_leaves.png"),
    Some("block/birch_sapling.png"),
    Some("block/birch_shelf.png"),
    Some("block/black_candle.png"),
    Some("block/black_concrete.png"),
    Some("block/black_concrete_powder.png"),
    Some("block/black_glazed_terracotta.png"),
    Some("block/black_shulker_box.png"),
    Some("block/black_stained_glass.png"),
    Some("block/black_stained_glass_pane_top.png"),
    Some("block/black_terracotta.png"),
    Some("block/black_wool.png"),
    Some("block/blackstone.png"),
    Some("block/blackstone_top.png"),
    Some("block/blast_furnace_front.png"),
    Some("block/blast_furnace_side.png"),
    Some("block/blast_furnace_top.png"),
    Some("block/blue_candle.png"),
    Some("block/blue_concrete.png"),
    Some("block/blue_concrete_powder.png"),
    Some("block/blue_glazed_terracotta.png"),
    Some("block/blue_ice.png"),
    Some("block/blue_orchid.png"),
    Some("block/blue_shulker_box.png"),
    Some("block/blue_stained_glass.png"),
    Some("block/blue_stained_glass_pane_top.png"),
    Some("block/blue_terracotta.png"),
    Some("block/blue_wool.png"),
    Some("block/bone_block_side.png"),
    Some("block/bone_block_top.png"),
    Some("block/brain_coral.png"),
    Some("block/brain_coral_block.png"),
    Some("block/brain_coral_fan.png"),
    Some("block/brewing_stand.png"),
    Some("block/bricks.png"),
    Some("block/brown_candle.png"),
    Some("block/brown_concrete.png"),
    Some("block/brown_concrete_powder.png"),
    Some("block/brown_glazed_terracotta.png"),
    Some("block/brown_mushroom.png"),
    Some("block/brown_mushroom_block.png"),
    Some("block/brown_shulker_box.png"),
    Some("block/brown_stained_glass.png"),
    Some("block/brown_stained_glass_pane_top.png"),
    Some("block/brown_wool.png"),
    Some("block/bubble_coral.png"),
    Some("block/bubble_coral_block.png"),
    Some("block/bubble_coral_fan.png"),
    Some("block/bush.png"),
    Some("block/cactus_flower.png"),
    Some("block/cake_bottom.png"),
    Some("block/cake_side.png"),
    Some("block/calibrated_sculk_sensor_input_side.png"),
    Some("block/campfire_log.png"),
    Some("block/carrots_stage0.png"),
    Some("block/cartography_table_side1.png"),
    Some("block/cartography_table_side2.png"),
    Some("block/cartography_table_side3.png"),
    Some("block/carved_pumpkin.png"),
    Some("block/cauldron_inner.png"),
    Some("block/cauldron_side.png"),
    Some("block/cave_vines.png"),
    Some("block/cave_vines_plant.png"),
    Some("block/chain_command_block_back.png"),
    Some("block/chain_command_block_front.png"),
    Some("block/chain_command_block_side.png"),
    Some("block/cherry_door_bottom.png"),
    Some("block/cherry_leaves.png"),
    Some("block/cherry_log.png"),
    Some("block/cherry_log_top.png"),
    Some("block/cherry_planks.png"),
    Some("block/cherry_sapling.png"),
    Some("block/cherry_shelf.png"),
    Some("block/cherry_trapdoor.png"),
    Some("block/chiseled_bookshelf_side.png"),
    Some("block/chiseled_bookshelf_top.png"),
    Some("block/chiseled_copper.png"),
    Some("block/chiseled_deepslate.png"),
    Some("block/chiseled_nether_bricks.png"),
    Some("block/chiseled_polished_blackstone.png"),
    Some("block/chiseled_quartz_block.png"),
    Some("block/chiseled_quartz_block_top.png"),
    Some("block/chiseled_red_sandstone.png"),
    Some("block/chiseled_resin_bricks.png"),
    Some("block/chiseled_stone_bricks.png"),
    Some("block/chiseled_tuff.png"),
    Some("block/chiseled_tuff_bricks.png"),
    Some("block/chiseled_tuff_bricks_top.png"),
    Some("block/chiseled_tuff_top.png"),
    Some("block/chorus_plant.png"),
    Some("block/closed_eyeblossom.png"),
    Some("block/coal_block.png"),
    Some("block/cocoa_stage0.png"),
    Some("block/command_block_back.png"),
    Some("block/command_block_front.png"),
    Some("block/command_block_side.png"),
    Some("block/composter_bottom.png"),
    Some("block/composter_side.png"),
    Some("block/conduit.png"),
    Some("block/copper_bars.png"),
    Some("block/copper_block.png"),
    Some("block/copper_bulb.png"),
    Some("block/copper_chain.png"),
    Some("block/copper_door_bottom.png"),
    Some("block/copper_grate.png"),
    Some("block/copper_lantern.png"),
    Some("block/copper_torch.png"),
    Some("block/copper_trapdoor.png"),
    Some("block/cornflower.png"),
    Some("block/cracked_deepslate_bricks.png"),
    Some("block/cracked_deepslate_tiles.png"),
    Some("block/cracked_nether_bricks.png"),
    Some("block/cracked_polished_blackstone_bricks.png"),
    Some("block/cracked_stone_bricks.png"),
    Some("block/crafter_bottom.png"),
    Some("block/crafter_east.png"),
    Some("block/crafter_north.png"),
    Some("block/crafter_south.png"),
    Some("block/crafter_west.png"),
    Some("block/creaking_heart_awake.png"),
    Some("block/creaking_heart_top_awake.png"),
    Some("block/crimson_door_bottom.png"),
    Some("block/crimson_fungus.png"),
    Some("block/crimson_nylium_side.png"),
    Some("block/crimson_planks.png"),
    Some("block/crimson_roots.png"),
    Some("block/crimson_shelf.png"),
    Some("block/crimson_stem.png"),
    Some("block/crimson_stem_top.png"),
    Some("block/crimson_trapdoor.png"),
    Some("block/crying_obsidian.png"),
    Some("block/cut_copper.png"),
    Some("block/cut_red_sandstone.png"),
    Some("block/cyan_candle.png"),
    Some("block/cyan_concrete.png"),
    Some("block/cyan_concrete_powder.png"),
    Some("block/cyan_glazed_terracotta.png"),
    Some("block/cyan_shulker_box.png"),
    Some("block/cyan_stained_glass.png"),
    Some("block/cyan_stained_glass_pane_top.png"),
    Some("block/cyan_terracotta.png"),
    Some("block/cyan_wool.png"),
    Some("block/dandelion.png"),
    Some("block/dark_oak_door_bottom.png"),
    Some("block/dark_oak_leaves.png"),
    Some("block/dark_oak_log.png"),
    Some("block/dark_oak_log_top.png"),
    Some("block/dark_oak_sapling.png"),
    Some("block/dark_oak_shelf.png"),
    Some("block/dark_oak_trapdoor.png"),
    Some("block/dark_prismarine.png"),
    Some("block/daylight_detector_side.png"),
    Some("block/dead_brain_coral.png"),
    Some("block/dead_brain_coral_block.png"),
    Some("block/dead_brain_coral_fan.png"),
    Some("block/dead_bubble_coral.png"),
    Some("block/dead_bubble_coral_block.png"),
    Some("block/dead_bubble_coral_fan.png"),
    Some("block/dead_bush.png"),
    Some("block/dead_fire_coral.png"),
    Some("block/dead_fire_coral_block.png"),
    Some("block/dead_fire_coral_fan.png"),
    Some("block/dead_horn_coral.png"),
    Some("block/dead_horn_coral_block.png"),
    Some("block/dead_horn_coral_fan.png"),
    Some("block/dead_tube_coral.png"),
    Some("block/dead_tube_coral_block.png"),
    Some("block/dead_tube_coral_fan.png"),
    Some("block/detector_rail.png"),
    Some("block/diamond_block.png"),
    Some("block/dirt_path_side.png"),
    Some("block/dragon_egg.png"),
    Some("block/dried_ghast_hydration_0_bottom.png"),
    Some("block/dried_ghast_hydration_0_east.png"),
    Some("block/dried_ghast_hydration_0_north.png"),
    Some("block/dried_ghast_hydration_0_south.png"),
    Some("block/dried_ghast_hydration_0_west.png"),
    Some("block/dried_kelp_bottom.png"),
    Some("block/dried_kelp_side.png"),
    Some("block/emerald_block.png"),
    Some("block/enchanting_table_bottom.png"),
    Some("block/enchanting_table_side.png"),
    Some("block/end_portal_frame_side.png"),
    Some("block/end_rod.png"),
    Some("block/end_stone_bricks.png"),
    Some("block/exposed_chiseled_copper.png"),
    Some("block/exposed_copper.png"),
    Some("block/exposed_copper_bars.png"),
    Some("block/exposed_copper_bulb.png"),
    Some("block/exposed_copper_chain.png"),
    Some("block/exposed_copper_door_bottom.png"),
    Some("block/exposed_copper_grate.png"),
    Some("block/exposed_copper_lantern.png"),
    Some("block/exposed_copper_trapdoor.png"),
    Some("block/exposed_cut_copper.png"),
    Some("block/exposed_lightning_rod.png"),
    Some("block/fern.png"),
    Some("block/fire_coral.png"),
    Some("block/fire_coral_block.png"),
    Some("block/fire_coral_fan.png"),
    Some("block/firefly_bush.png"),
    Some("block/fletching_table_front.png"),
    Some("block/fletching_table_side.png"),
    Some("block/flower_pot.png"),
    Some("block/flowering_azalea_leaves.png"),
    Some("block/flowering_azalea_side.png"),
    Some("block/flowering_azalea_top.png"),
    Some("block/frogspawn.png"),
    Some("block/frosted_ice_0.png"),
    Some("block/gilded_blackstone.png"),
    Some("block/glass_pane_top.png"),
    Some("block/glow_item_frame.png"),
    Some("block/gold_block.png"),
    Some("block/gray_candle.png"),
    Some("block/gray_concrete.png"),
    Some("block/gray_concrete_powder.png"),
    Some("block/gray_glazed_terracotta.png"),
    Some("block/gray_shulker_box.png"),
    Some("block/gray_stained_glass.png"),
    Some("block/gray_stained_glass_pane_top.png"),
    Some("block/gray_terracotta.png"),
    Some("block/gray_wool.png"),
    Some("block/green_candle.png"),
    Some("block/green_concrete.png"),
    Some("block/green_concrete_powder.png"),
    Some("block/green_glazed_terracotta.png"),
    Some("block/green_shulker_box.png"),
    Some("block/green_stained_glass.png"),
    Some("block/green_stained_glass_pane_top.png"),
    Some("block/green_terracotta.png"),
    Some("block/green_wool.png"),
    Some("block/hanging_roots.png"),
    Some("block/honey_block_bottom.png"),
    Some("block/honeycomb_block.png"),
    Some("block/hopper_inside.png"),
    Some("block/hopper_outside.png"),
    Some("block/horn_coral.png"),
    Some("block/horn_coral_block.png"),
    Some("block/horn_coral_fan.png"),
    Some("block/iron_bars.png"),
    Some("block/iron_block.png"),
    Some("block/iron_chain.png"),
    Some("block/iron_door_bottom.png"),
    Some("block/iron_trapdoor.png"),
    Some("block/item_frame.png"),
    Some("block/jack_o_lantern.png"),
    Some("block/jigsaw_bottom.png"),
    Some("block/jigsaw_side.png"),
    Some("block/jigsaw_top.png"),
    Some("block/jukebox_side.png"),
    Some("block/jungle_door_bottom.png"),
    Some("block/jungle_leaves.png"),
    Some("block/jungle_sapling.png"),
    Some("block/jungle_shelf.png"),
    Some("block/jungle_trapdoor.png"),
    Some("block/kelp.png"),
    Some("block/kelp_plant.png"),
    Some("block/ladder.png"),
    Some("block/lantern.png"),
    Some("block/lapis_block.png"),
    Some("block/large_fern_bottom.png"),
    Some("block/leaf_litter.png"),
    Some("block/lectern_base.png"),
    Some("block/light_blue_candle.png"),
    Some("block/light_blue_concrete.png"),
    Some("block/light_blue_concrete_powder.png"),
    Some("block/light_blue_glazed_terracotta.png"),
    Some("block/light_blue_shulker_box.png"),
    Some("block/light_blue_stained_glass.png"),
    Some("block/light_blue_stained_glass_pane_top.png"),
    Some("block/light_blue_terracotta.png"),
    Some("block/light_blue_wool.png"),
    Some("block/light_gray_candle.png"),
    Some("block/light_gray_concrete.png"),
    Some("block/light_gray_concrete_powder.png"),
    Some("block/light_gray_glazed_terracotta.png"),
    Some("block/light_gray_shulker_box.png"),
    Some("block/light_gray_stained_glass.png"),
    Some("block/light_gray_stained_glass_pane_top.png"),
    Some("block/light_gray_wool.png"),
    Some("block/lightning_rod.png"),
    Some("block/lilac_bottom.png"),
    Some("block/lily_of_the_valley.png"),
    Some("block/lily_pad.png"),
    Some("block/lime_candle.png"),
    Some("block/lime_concrete.png"),
    Some("block/lime_concrete_powder.png"),
    Some("block/lime_glazed_terracotta.png"),
    Some("block/lime_shulker_box.png"),
    Some("block/lime_stained_glass.png"),
    Some("block/lime_stained_glass_pane_top.png"),
    Some("block/lime_terracotta.png"),
    Some("block/lime_wool.png"),
    Some("block/lodestone_side.png"),
    Some("block/lodestone_top.png"),
    Some("block/loom_bottom.png"),
    Some("block/loom_front.png"),
    Some("block/loom_side.png"),
    Some("block/magenta_candle.png"),
    Some("block/magenta_concrete.png"),
    Some("block/magenta_concrete_powder.png"),
    Some("block/magenta_glazed_terracotta.png"),
    Some("block/magenta_shulker_box.png"),
    Some("block/magenta_stained_glass.png"),
    Some("block/magenta_stained_glass_pane_top.png"),
    Some("block/magenta_terracotta.png"),
    Some("block/magenta_wool.png"),
    Some("block/magma.png"),
    Some("block/mangrove_door_bottom.png"),
    Some("block/mangrove_leaves.png"),
    Some("block/mangrove_log.png"),
    Some("block/mangrove_log_top.png"),
    Some("block/mangrove_planks.png"),
    Some("block/mangrove_propagule.png"),
    Some("block/mangrove_roots_side.png"),
    Some("block/mangrove_roots_top.png"),
    Some("block/mangrove_shelf.png"),
    Some("block/mangrove_trapdoor.png"),
    Some("block/melon_stem.png"),
    Some("block/mossy_cobblestone.png"),
    Some("block/mossy_stone_bricks.png"),
    Some("block/mud_bricks.png"),
    Some("block/muddy_mangrove_roots_side.png"),
    Some("block/muddy_mangrove_roots_top.png"),
    Some("block/mushroom_stem.png"),
    Some("block/nether_bricks.png"),
    Some("block/nether_gold_ore.png"),
    Some("block/nether_portal.png"),
    Some("block/nether_quartz_ore.png"),
    Some("block/nether_sprouts.png"),
    Some("block/nether_wart_block.png"),
    Some("block/nether_wart_stage0.png"),
    Some("block/netherite_block.png"),
    Some("block/note_block.png"),
    Some("block/oak_sapling.png"),
    Some("block/oak_shelf.png"),
    Some("block/observer_back.png"),
    Some("block/observer_front.png"),
    Some("block/observer_side.png"),
    Some("block/observer_top.png"),
    Some("block/ochre_froglight_side.png"),
    Some("block/ochre_froglight_top.png"),
    Some("block/open_eyeblossom.png"),
    Some("block/orange_concrete.png"),
    Some("block/orange_concrete_powder.png"),
    Some("block/orange_glazed_terracotta.png"),
    Some("block/orange_shulker_box.png"),
    Some("block/orange_stained_glass.png"),
    Some("block/orange_stained_glass_pane_top.png"),
    Some("block/orange_tulip.png"),
    Some("block/orange_wool.png"),
    Some("block/oxeye_daisy.png"),
    Some("block/oxidized_chiseled_copper.png"),
    Some("block/oxidized_copper.png"),
    Some("block/oxidized_copper_bars.png"),
    Some("block/oxidized_copper_bulb.png"),
    Some("block/oxidized_copper_chain.png"),
    Some("block/oxidized_copper_door_bottom.png"),
    Some("block/oxidized_copper_grate.png"),
    Some("block/oxidized_copper_lantern.png"),
    Some("block/oxidized_copper_trapdoor.png"),
    Some("block/oxidized_cut_copper.png"),
    Some("block/oxidized_lightning_rod.png"),
    Some("block/packed_mud.png"),
    Some("block/pale_hanging_moss.png"),
    Some("block/pale_moss_block.png"),
    Some("block/pale_moss_carpet.png"),
    Some("block/pale_oak_door_bottom.png"),
    Some("block/pale_oak_leaves.png"),
    Some("block/pale_oak_log.png"),
    Some("block/pale_oak_log_top.png"),
    Some("block/pale_oak_planks.png"),
    Some("block/pale_oak_sapling.png"),
    Some("block/pale_oak_shelf.png"),
    Some("block/pale_oak_trapdoor.png"),
    Some("block/pearlescent_froglight_side.png"),
    Some("block/pearlescent_froglight_top.png"),
    Some("block/peony_bottom.png"),
    Some("block/pink_candle.png"),
    Some("block/pink_concrete.png"),
    Some("block/pink_concrete_powder.png"),
    Some("block/pink_glazed_terracotta.png"),
    Some("block/pink_petals.png"),
    Some("block/pink_petals_stem.png"),
    Some("block/pink_shulker_box.png"),
    Some("block/pink_stained_glass.png"),
    Some("block/pink_stained_glass_pane_top.png"),
    Some("block/pink_terracotta.png"),
    Some("block/pink_tulip.png"),
    Some("block/pink_wool.png"),
    Some("block/pitcher_crop_bottom.png"),
    Some("block/pitcher_crop_bottom_stage_4.png"),
    Some("block/pitcher_crop_side.png"),
    Some("block/pointed_dripstone_down_base.png"),
    Some("block/polished_basalt_side.png"),
    Some("block/polished_basalt_top.png"),
    Some("block/polished_blackstone.png"),
    Some("block/polished_blackstone_bricks.png"),
    Some("block/polished_tuff.png"),
    Some("block/poppy.png"),
    Some("block/potatoes_stage0.png"),
    Some("block/powered_rail.png"),
    Some("block/prismarine.png"),
    Some("block/prismarine_bricks.png"),
    Some("block/pumpkin_stem.png"),
    Some("block/purple_candle.png"),
    Some("block/purple_concrete.png"),
    Some("block/purple_concrete_powder.png"),
    Some("block/purple_glazed_terracotta.png"),
    Some("block/purple_shulker_box.png"),
    Some("block/purple_stained_glass.png"),
    Some("block/purple_stained_glass_pane_top.png"),
    Some("block/purple_terracotta.png"),
    Some("block/purple_wool.png"),
    Some("block/purpur_pillar.png"),
    Some("block/purpur_pillar_top.png"),
    Some("block/quartz_bricks.png"),
    Some("block/quartz_pillar.png"),
    Some("block/quartz_pillar_top.png"),
    Some("block/raw_gold_block.png"),
    Some("block/red_candle.png"),
    Some("block/red_concrete.png"),
    Some("block/red_concrete_powder.png"),
    Some("block/red_glazed_terracotta.png"),
    Some("block/red_mushroom.png"),
    Some("block/red_mushroom_block.png"),
    Some("block/red_nether_bricks.png"),
    Some("block/red_sandstone_bottom.png"),
    Some("block/red_sandstone_top.png"),
    Some("block/red_shulker_box.png"),
    Some("block/red_stained_glass.png"),
    Some("block/red_stained_glass_pane_top.png"),
    Some("block/red_tulip.png"),
    Some("block/redstone_block.png"),
    Some("block/redstone_dust_dot.png"),
    Some("block/reinforced_deepslate_bottom.png"),
    Some("block/reinforced_deepslate_side.png"),
    Some("block/repeating_command_block_back.png"),
    Some("block/repeating_command_block_front.png"),
    Some("block/repeating_command_block_side.png"),
    Some("block/resin_block.png"),
    Some("block/resin_bricks.png"),
    Some("block/resin_clump.png"),
    Some("block/respawn_anchor_bottom.png"),
    Some("block/respawn_anchor_side0.png"),
    Some("block/rooted_dirt.png"),
    Some("block/rose_bush_bottom.png"),
    Some("block/scaffolding_side.png"),
    Some("block/scaffolding_top.png"),
    Some("block/sculk_catalyst_bottom.png"),
    Some("block/sculk_catalyst_side.png"),
    Some("block/sculk_sensor_bottom.png"),
    Some("block/sculk_sensor_side.png"),
    Some("block/sculk_shrieker_bottom.png"),
    Some("block/sculk_shrieker_side.png"),
    Some("block/sculk_vein.png"),
    Some("block/sea_lantern.png"),
    Some("block/sea_pickle.png"),
    Some("block/seagrass.png"),
    Some("block/short_dry_grass.png"),
    Some("block/short_grass.png"),
    Some("block/shroomlight.png"),
    Some("block/shulker_box.png"),
    Some("block/slime_block.png"),
    Some("block/small_dripleaf_stem_bottom.png"),
    Some("block/smithing_table_bottom.png"),
    Some("block/smithing_table_front.png"),
    Some("block/smithing_table_side.png"),
    Some("block/smoker_bottom.png"),
    Some("block/smoker_front.png"),
    Some("block/smoker_side.png"),
    Some("block/smooth_stone_slab_side.png"),
    Some("block/sniffer_egg_not_cracked_bottom.png"),
    Some("block/sniffer_egg_not_cracked_east.png"),
    Some("block/sniffer_egg_not_cracked_north.png"),
    Some("block/sniffer_egg_not_cracked_south.png"),
    Some("block/sniffer_egg_not_cracked_west.png"),
    Some("block/soul_fire_0.png"),
    Some("block/soul_lantern.png"),
    Some("block/soul_soil.png"),
    Some("block/soul_torch.png"),
    Some("block/spawner.png"),
    Some("block/sponge.png"),
    Some("block/spore_blossom_base.png"),
    Some("block/spruce_leaves.png"),
    Some("block/spruce_sapling.png"),
    Some("block/spruce_shelf.png"),
    Some("block/stonecutter_bottom.png"),
    Some("block/stonecutter_side.png"),
    Some("block/stripped_acacia_log.png"),
    Some("block/stripped_acacia_log_top.png"),
    Some("block/stripped_bamboo_block.png"),
    Some("block/stripped_bamboo_block_top.png"),
    Some("block/stripped_birch_log.png"),
    Some("block/stripped_birch_log_top.png"),
    Some("block/stripped_cherry_log.png"),
    Some("block/stripped_cherry_log_top.png"),
    Some("block/stripped_crimson_stem.png"),
    Some("block/stripped_crimson_stem_top.png"),
    Some("block/stripped_dark_oak_log.png"),
    Some("block/stripped_dark_oak_log_top.png"),
    Some("block/stripped_jungle_log.png"),
    Some("block/stripped_jungle_log_top.png"),
    Some("block/stripped_mangrove_log.png"),
    Some("block/stripped_mangrove_log_top.png"),
    Some("block/stripped_oak_log.png"),
    Some("block/stripped_oak_log_top.png"),
    Some("block/stripped_pale_oak_log.png"),
    Some("block/stripped_pale_oak_log_top.png"),
    Some("block/stripped_spruce_log.png"),
    Some("block/stripped_spruce_log_top.png"),
    Some("block/stripped_warped_stem.png"),
    Some("block/stripped_warped_stem_top.png"),
    Some("block/structure_block_corner.png"),
    Some("block/sugar_cane.png"),
    Some("block/sunflower_bottom.png"),
    Some("block/suspicious_gravel_0.png"),
    Some("block/suspicious_sand_0.png"),
    Some("block/sweet_berry_bush_stage0.png"),
    Some("block/tall_dry_grass.png"),
    Some("block/tall_grass_bottom.png"),
    Some("block/tall_seagrass_bottom.png"),
    Some("block/target_side.png"),
    Some("block/target_top.png"),
    Some("block/test_block_accept.png"),
    Some("block/test_instance_block.png"),
    Some("block/tinted_glass.png"),
    Some("block/torch.png"),
    Some("block/torchflower.png"),
    Some("block/torchflower_crop_stage0.png"),
    Some("block/trial_spawner_bottom.png"),
    Some("block/trial_spawner_side_active.png"),
    Some("block/tripwire.png"),
    Some("block/tripwire_hook.png"),
    Some("block/tube_coral.png"),
    Some("block/tube_coral_block.png"),
    Some("block/tube_coral_fan.png"),
    Some("block/tuff_bricks.png"),
    Some("block/turtle_egg.png"),
    Some("block/twisting_vines.png"),
    Some("block/twisting_vines_plant.png"),
    Some("block/vault_bottom.png"),
    Some("block/vault_front_on.png"),
    Some("block/vault_side_on.png"),
    Some("block/verdant_froglight_side.png"),
    Some("block/verdant_froglight_top.png"),
    Some("block/vine.png"),
    Some("block/warped_door_bottom.png"),
    Some("block/warped_fungus.png"),
    Some("block/warped_nylium_side.png"),
    Some("block/warped_planks.png"),
    Some("block/warped_roots.png"),
    Some("block/warped_shelf.png"),
    Some("block/warped_stem.png"),
    Some("block/warped_stem_top.png"),
    Some("block/warped_trapdoor.png"),
    Some("block/warped_wart_block.png"),
    Some("block/weathered_chiseled_copper.png"),
    Some("block/weathered_copper.png"),
    Some("block/weathered_copper_bars.png"),
    Some("block/weathered_copper_bulb.png"),
    Some("block/weathered_copper_chain.png"),
    Some("block/weathered_copper_door_bottom.png"),
    Some("block/weathered_copper_grate.png"),
    Some("block/weathered_copper_lantern.png"),
    Some("block/weathered_copper_trapdoor.png"),
    Some("block/weathered_cut_copper.png"),
    Some("block/weathered_lightning_rod.png"),
    Some("block/weeping_vines.png"),
    Some("block/weeping_vines_plant.png"),
    Some("block/wet_sponge.png"),
    Some("block/wheat_stage0.png"),
    Some("block/white_concrete.png"),
    Some("block/white_concrete_powder.png"),
    Some("block/white_glazed_terracotta.png"),
    Some("block/white_shulker_box.png"),
    Some("block/white_stained_glass.png"),
    Some("block/white_stained_glass_pane_top.png"),
    Some("block/white_tulip.png"),
    Some("block/wildflowers.png"),
    Some("block/wildflowers_stem.png"),
    Some("block/wither_rose.png"),
    Some("block/yellow_candle.png"),
    Some("block/yellow_concrete.png"),
    Some("block/yellow_concrete_powder.png"),
    Some("block/yellow_glazed_terracotta.png"),
    Some("block/yellow_shulker_box.png"),
    Some("block/yellow_stained_glass.png"),
    Some("block/yellow_stained_glass_pane_top.png"),
    Some("block/yellow_wool.png"),
    Some("item/barrier.png"),
    Some("item/light_00.png"),
    Some("item/structure_void.png"),
    Some("missingno.png"),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
];

/// Deterministic per-pixel hash (xorshift/multiply avalanche, no external RNG).
fn hash_pixel(seed: u64, tile: u32, x: u32, y: u32) -> u32 {
    let mut h = seed
        .wrapping_add(0x9E37_79B9_7F4A_7C15)
        ^ (tile as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (x as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ (y as u64).wrapping_mul(0x2545_F491_4F6C_DD1D);
    h ^= h >> 12;
    h ^= h << 25;
    h ^= h >> 27;
    let v = h.wrapping_mul(0x2545_F491_4F6C_DD1D);
    ((v >> 32) as u32) ^ (v as u32)
}

fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

fn jitter(n: u32, amount: u32) -> i32 {
    let span = 2 * amount + 1;
    (n % span) as i32 - amount as i32
}

fn rgb(r: i32, g: i32, b: i32, a: u8) -> [u8; 4] {
    [clamp_u8(r), clamp_u8(g), clamp_u8(b), a]
}

fn dirt_pixel(n: u32) -> [u8; 4] {
    let mut d = jitter(n, 14);
    if n % 9 == 0 {
        d -= 22;
    } else if n % 23 == 0 {
        d += 18;
    }
    rgb(134 + d, 96 + d, 67 + d, 255)
}

fn grass_pixel(n: u32) -> [u8; 4] {
    let mut d = jitter(n, 18);
    if n % 17 == 0 {
        d -= 25;
    }
    rgb(84 + d, 170 + d, 62 + d, 255)
}

fn snow_pixel(n: u32) -> [u8; 4] {
    let d = jitter(n, 8);
    rgb(245 + d, 250 + d, 252 + d, 255)
}

/// Stone background shared by the ore tiles (same 4x4-cell gray as tile 3).
fn stone_bg_pixel(seed: u64, tile: u32, x: u32, y: u32, n: u32) -> [u8; 4] {
    let cell = hash_pixel(seed, tile + 100, x / 4, y / 4);
    let gray = 125 + jitter(cell, 16) + jitter(n, 8);
    rgb(gray, gray, gray + 2, 255)
}

/// Ore tile: stone background with 2x2-cell speckles of the ore color
/// (roughly one cell in four), jittered by a single shared delta so the
/// speckle hue separation survives intact.
/// Deepslate ore tile: dark blue-gray deepslate background with speckles.
fn deepslate_ore_pixel(seed: u64, tile: u32, x: u32, y: u32, n: u32, ore: [i32; 3]) -> [u8; 4] {
    let speckle = hash_pixel(seed, tile + 300, x / 2, y / 2);
    let d = jitter(n, 8) + jitter(hash_pixel(seed, tile + 100, y, 0), 10);
    if speckle % 4 == 0 {
        rgb(ore[0] + d, ore[1] + d, ore[2] + d, 255)
    } else {
        rgb(62 + d, 64 + d, 74 + d, 255)
    }
}

fn ore_pixel(seed: u64, tile: u32, x: u32, y: u32, n: u32, ore: [i32; 3]) -> [u8; 4] {
    let speckle = hash_pixel(seed, tile + 300, x / 2, y / 2);
    if speckle % 4 == 0 {
        let d = jitter(n, 10);
        rgb(ore[0] + d, ore[1] + d, ore[2] + d, 255)
    } else {
        stone_bg_pixel(seed, tile, x, y, n)
    }
}

/// Diagonal handle shared by the stick/tool icons: the anti-diagonal band
/// `x + y in 14..=16` clipped to `2..=13` on both axes, so no corner of the
/// tile is ever touched (item backgrounds stay transparent at the corners).
fn on_handle(x: u32, y: u32) -> bool {
    (14..=16).contains(&(x + y)) && (2..=13).contains(&x) && (2..=13).contains(&y)
}

fn handle_pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    let d = jitter(n, 10);
    if x + y == 14 {
        rgb(170 + d, 135 + d, 90 + d, 255)
    } else {
        rgb(138 + d, 100 + d, 60 + d, 255)
    }
}

fn stick_pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    if on_handle(x, y) {
        handle_pixel(n, x, y)
    } else {
        [0, 0, 0, 0]
    }
}

/// Pickaxe head: a shallow arc across the top, two texels thick, dipping
/// at both ends (center y=2..3, ends y=4..6 for x=13).
fn on_pickaxe_head(x: u32, y: u32) -> bool {
    if !(1..=13).contains(&x) {
        return false;
    }
    let dx = x as i32 - 7;
    let arc_y = 2 + (dx * dx) / 10;
    let y = y as i32;
    y == arc_y || y == arc_y + 1
}

fn pickaxe_pixel(n: u32, x: u32, y: u32, head: [i32; 3]) -> [u8; 4] {
    if on_pickaxe_head(x, y) {
        let d = jitter(n, 10);
        rgb(head[0] + d, head[1] + d, head[2] + d, 255)
    } else if on_handle(x, y) {
        handle_pixel(n, x, y)
    } else {
        [0, 0, 0, 0]
    }
}

/// Axe head: a wedge tapering from the top row down to the handle end at
/// the upper right (`x >= y + 7` inside `x in 9..=13, y in 1..=5`).
fn on_axe_head(x: u32, y: u32) -> bool {
    (9..=13).contains(&x) && (1..=5).contains(&y) && x as i32 >= y as i32 + 7
}

fn axe_pixel(n: u32, x: u32, y: u32, head: [i32; 3]) -> [u8; 4] {
    if on_axe_head(x, y) {
        let d = jitter(n, 10);
        if x == 13 {
            // Cutting edge runs lighter than the wedge body.
            rgb(head[0] + 30 + d, head[1] + 30 + d, head[2] + 30 + d, 255)
        } else {
            rgb(head[0] + d, head[1] + d, head[2] + d, 255)
        }
    } else if on_handle(x, y) {
        handle_pixel(n, x, y)
    } else {
        [0, 0, 0, 0]
    }
}

fn apple_pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    // Leaf: a few green texels upper right of the stem.
    if matches!((x, y), (10, 3) | (11, 2) | (12, 2) | (13, 3) | (11, 3) | (12, 3)) {
        let d = jitter(n, 10);
        return rgb(72 + d, 160 + d, 48 + d, 255);
    }
    // Stem: brown, rising from the top of the fruit.
    if (x == 8 && (3..=5).contains(&y)) || (x == 7 && y == 5) {
        let d = jitter(n, 8);
        return rgb(110 + d, 78 + d, 42 + d, 255);
    }
    // Fruit: a circle of radius ~5 centered at (8, 10).
    let dx = x as i32 - 8;
    let dy = y as i32 - 10;
    if dx * dx + dy * dy <= 28 {
        let d = jitter(n, 12);
        if (x, y) == (6, 8) {
            rgb(232 + d, 96 + d, 80 + d, 255)
        } else {
            rgb(198 + d, 38 + d, 36 + d, 255)
        }
    } else {
        [0, 0, 0, 0]
    }
}

/// Ore-item icons (tiles 36..=43): simple centered pixel-art shapes on a
/// transparent background, in the same seeded-hash jitter style as the
/// tool/apple icons (13..=21). No shape touches a tile corner.
fn in_lump_cluster(x: u32, y: u32) -> bool {
    // A few overlapping lumps clustered mid-tile (coal / raw nuggets).
    let lumps = [(6i32, 7i32, 5i32), (10, 9, 5), (7, 11, 4), (11, 6, 2), (5, 10, 2)];
    lumps.iter().any(|&(cx, cy, r2)| {
        let dx = x as i32 - cx;
        let dy = y as i32 - cy;
        dx * dx + dy * dy <= r2
    })
}

fn in_gem_cluster(x: u32, y: u32) -> bool {
    // Overlapping chunky blocks (lapis cluster).
    ((4..=7).contains(&x) && (5..=8).contains(&y))
        || ((8..=11).contains(&x) && (7..=10).contains(&y))
        || ((6..=9).contains(&x) && (9..=12).contains(&y))
}

fn cluster_pixel(
    n: u32,
    inside: bool,
    base: [i32; 3],
    light: [i32; 3],
    dark: [i32; 3],
) -> [u8; 4] {
    if !inside {
        return [0, 0, 0, 0];
    }
    let d = jitter(n, 10);
    if n % 9 == 0 {
        rgb(light[0] + d, light[1] + d, light[2] + d, 255)
    } else if n % 13 == 0 {
        rgb(dark[0] + d, dark[1] + d, dark[2] + d, 255)
    } else {
        rgb(base[0] + d, base[1] + d, base[2] + d, 255)
    }
}

fn redstone_pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    // Small mound widening toward the base, plus specks along the base row.
    let in_mound = (y == 7 && (7..=8).contains(&x))
        || ((8..=9).contains(&y) && (6..=9).contains(&x))
        || ((10..=11).contains(&y) && (5..=10).contains(&x))
        || (y == 12 && (4..=11).contains(&x));
    let base_speck = y == 13 && (3..=12).contains(&x) && n % 3 == 0;
    if !in_mound && !base_speck {
        return [0, 0, 0, 0];
    }
    let d = jitter(n, 12);
    if base_speck || n % 8 == 0 {
        rgb(255 + d, 92 + d, 72 + d, 255)
    } else if y >= 11 {
        rgb(185 + d, 22 + d, 20 + d, 255)
    } else {
        rgb(230 + d, 34 + d, 28 + d, 255)
    }
}

fn diamond_pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    // Faceted gem: wide crown, tapering point at the bottom.
    let (lo, hi) = match y {
        3 => (6, 9),
        4 => (5, 10),
        5..=9 => (4, 11),
        10 => (5, 10),
        11 => (6, 9),
        12 => (7, 8),
        _ => return [0, 0, 0, 0],
    };
    if !(lo..=hi).contains(&x) {
        return [0, 0, 0, 0];
    }
    let d = jitter(n, 8);
    if y <= 4 {
        // Bright top facet.
        rgb(150 + d, 240 + d, 250 + d, 255)
    } else if y >= 11 {
        // Darker bottom point.
        rgb(42 + d, 182 + d, 212 + d, 255)
    } else if x == 7 || x == 8 {
        // Central facet ridge.
        rgb(120 + d, 232 + d, 245 + d, 255)
    } else {
        rgb(90 + d, 225 + d, 240 + d, 255)
    }
}

fn emerald_pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    // Green rectangle gem with the four corners cut off.
    if !(4..=11).contains(&x) || !(4..=11).contains(&y) {
        return [0, 0, 0, 0];
    }
    let cut = (x - 4) + (y - 4) < 2
        || (11 - x) + (y - 4) < 2
        || (x - 4) + (11 - y) < 2
        || (11 - x) + (11 - y) < 2;
    if cut {
        return [0, 0, 0, 0];
    }
    let d = jitter(n, 10);
    if n % 17 == 0 || x == 4 || y == 4 {
        // Light facet / sparkle along the top-left edges.
        rgb(95 + d, 235 + d, 150 + d, 255)
    } else if x == 11 || y == 11 {
        // Darker bottom-right facet.
        rgb(28 + d, 152 + d, 78 + d, 255)
    } else {
        rgb(45 + d, 200 + d, 105 + d, 255)
    }
}

fn crafting_base_pixel(n: u32, seed: u64, tile: u32, x: u32, y: u32) -> [u8; 4] {
    // Planks like tile 4: horizontal boards with a dark seam and a
    // staggered vertical joint per board.
    let board = y / 4;
    let bd = jitter(hash_pixel(seed, tile + 100, board, 0), 12);
    let d = jitter(n, 8);
    let mut r = 172 + bd + d;
    let mut g = 139 + bd + d;
    let mut b = 92 + bd / 2 + d;
    if y % 4 == 3 {
        r = r * 62 / 100;
        g = g * 62 / 100;
        b = b * 62 / 100;
    } else if (x + board * 5) % 8 == 7 {
        r = r * 75 / 100;
        g = g * 75 / 100;
        b = b * 75 / 100;
    }
    rgb(r, g, b, 255)
}

fn tile_pixel(seed: u64, tile: u32, x: u32, y: u32) -> [u8; 4] {
    let n = hash_pixel(seed, tile, x, y);
    match tile {
        0 => grass_pixel(n),
        1 => {
            if y < 4 {
                grass_pixel(n)
            } else {
                dirt_pixel(n)
            }
        }
        2 => dirt_pixel(n),
        3 => {
            let cell = hash_pixel(seed, tile + 100, x / 4, y / 4);
            let gray = 125 + jitter(cell, 16) + jitter(n, 8);
            rgb(gray, gray, gray + 2, 255)
        }
        4 => {
            // Planks: horizontal boards of 4 rows, dark seam at each board
            // bottom and a staggered vertical joint per board.
            let board = y / 4;
            let bd = jitter(hash_pixel(seed, tile + 100, board, 0), 12);
            let d = jitter(n, 8);
            let mut r = 172 + bd + d;
            let mut g = 139 + bd + d;
            let mut b = 92 + bd / 2 + d;
            if y % 4 == 3 {
                r = r * 62 / 100;
                g = g * 62 / 100;
                b = b * 62 / 100;
            } else if (x + board * 5) % 8 == 7 {
                r = r * 75 / 100;
                g = g * 75 / 100;
                b = b * 75 / 100;
            }
            rgb(r, g, b, 255)
        }
        5 => {
            // Log side: vertical bark veins.
            let col = jitter(hash_pixel(seed, tile + 100, x, 0), 8);
            let mut d = jitter(n, 9) + col;
            if x % 4 == 0 {
                d -= 28;
            } else if x % 4 == 2 {
                d += 10;
            }
            rgb(107 + d, 88 + d, 52 + d, 255)
        }
        6 => {
            // Log top: growth rings, bark on the outer ring.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = jitter(n, 7);
            if dist > 7.0 {
                rgb(107 + d, 88 + d, 52 + d, 255)
            } else if (dist * 1.4) as u32 % 2 == 0 {
                rgb(177 + d, 148 + d, 96 + d, 255)
            } else {
                rgb(146 + d, 118 + d, 74 + d, 255)
            }
        }
        7 => {
            // Leaves: dark green with darker "holes", but fully opaque alpha.
            if n % 6 == 0 {
                rgb(22, 48, 20, 255)
            } else {
                let d = jitter(n, 16);
                rgb(52 + d, 112 + d, 40 + d, 255)
            }
        }
        8 => {
            let mut d = jitter(n, 10);
            if n % 13 == 0 {
                d -= 18;
            }
            rgb(219 + d, 204 + d, 158 + d, 255)
        }
        9 => {
            // Glass: near-transparent interior, bright border frame.
            if x == 0 || y == 0 || x == TILE_PX - 1 || y == TILE_PX - 1 {
                rgb(225, 242, 246, 255)
            } else {
                rgb(190, 225, 232, 18)
            }
        }
        10 => {
            let mut d = jitter(n, 12);
            if (x + y) % 8 == 0 {
                d += 15;
            }
            rgb(48 + d, 96 + d, 205 + d, 180)
        }
        11 => {
            let cell = hash_pixel(seed, tile + 100, x / 3, y / 3);
            let base = if cell % 2 == 0 { 78 } else { 135 };
            let gray = base + jitter(n, 14);
            rgb(gray, gray, gray, 255)
        }
        12 => {
            // Cobblestone: 4x4 cells with dark mortar between them.
            if x % 4 == 0 || y % 4 == 0 {
                rgb(70 + jitter(n, 6), 70, 70, 255)
            } else {
                let cell = jitter(hash_pixel(seed, tile + 100, x / 4, y / 4), 20);
                let mut d = cell + jitter(n, 7);
                if x % 4 == 1 && y % 4 == 1 {
                    d += 18;
                }
                rgb(125 + d, 125 + d, 125 + d, 255)
            }
        }
        13 => stick_pixel(n, x, y),
        14 => pickaxe_pixel(n, x, y, [176, 142, 92]),
        15 => pickaxe_pixel(n, x, y, [128, 128, 128]),
        16 => {
            // Crafting table top: planks with a dark 3x3-style grid.
            let [r, g, b, a] = crafting_base_pixel(n, seed, tile, x, y);
            if x % 4 == 3 || y % 4 == 3 {
                rgb(r as i32 * 58 / 100, g as i32 * 58 / 100, b as i32 * 58 / 100, a)
            } else {
                [r, g, b, a]
            }
        }
        17 => {
            // Crafting table side: planks over a dark strip along the bottom.
            if y >= 13 {
                let d = jitter(n, 10);
                rgb(95 + d, 72 + d, 45 + d, 255)
            } else {
                crafting_base_pixel(n, seed, tile, x, y)
            }
        }
        18 => {
            // Crafting table front: planks + grid + dark tool silhouettes
            // (two hammer-like shapes in the upper cells).
            let on_silhouette = ((2..=5).contains(&x) && (2..=4).contains(&y))
                || ((3..=4).contains(&x) && (5..=8).contains(&y))
                || ((10..=13).contains(&x) && (2..=4).contains(&y))
                || ((11..=12).contains(&x) && (5..=8).contains(&y));
            if on_silhouette {
                let d = jitter(n, 8);
                rgb(60 + d, 45 + d, 30 + d, 255)
            } else {
                let [r, g, b, a] = crafting_base_pixel(n, seed, tile, x, y);
                if x % 4 == 3 || y % 4 == 3 {
                    rgb(r as i32 * 62 / 100, g as i32 * 62 / 100, b as i32 * 62 / 100, a)
                } else {
                    [r, g, b, a]
                }
            }
        }
        19 => axe_pixel(n, x, y, [165, 130, 85]),
        20 => axe_pixel(n, x, y, [130, 130, 130]),
        21 => apple_pixel(n, x, y),
        22 => {
            // Sandstone: pale warm tan with horizontal banding every 4 rows.
            let mut d = jitter(n, 9);
            if y % 4 == 3 {
                d -= 26;
            } else if y % 4 == 1 {
                d += 6;
            }
            rgb(222 + d, 208 + d, 164 + d, 255)
        }
        23 => snow_pixel(n),
        24 => {
            // Snowy grass side: snow cap (with a drip every 4th column)
            // over dirt.
            if y < 4 || (y == 4 && x % 4 == 0) {
                snow_pixel(n)
            } else {
                dirt_pixel(n)
            }
        }
        25 => {
            // Cactus side: ribbed green with pale spine specks.
            if (x % 4 == 2 && y % 5 == 2) || n % 23 == 0 {
                let d = jitter(n, 8);
                rgb(220 + d, 215 + d, 170 + d, 255)
            } else {
                let mut d = jitter(n, 10);
                if x % 4 == 0 {
                    d -= 22;
                } else if x % 4 == 2 {
                    d += 14;
                }
                rgb(52 + d, 125 + d, 52 + d, 255)
            }
        }
        26 => {
            // Cactus top: darker rim, lighter center.
            let d = jitter(n, 9);
            if x == 0 || y == 0 || x == TILE_PX - 1 || y == TILE_PX - 1 {
                rgb(35 + d, 92 + d, 35 + d, 255)
            } else if (4..=11).contains(&x) && (4..=11).contains(&y) {
                rgb(80 + d, 160 + d, 80 + d, 255)
            } else {
                rgb(55 + d, 130 + d, 55 + d, 255)
            }
        }
        27 => {
            // Deepslate: dark blue-gray with horizontal streaking.
            let row_d = jitter(hash_pixel(seed, tile + 100, y, 0), 14);
            let mut d = jitter(n, 8) + row_d;
            if y % 3 == 2 {
                d -= 20;
            }
            rgb(88 + d, 90 + d, 98 + d, 255)
        }
        28 => ore_pixel(seed, tile, x, y, n, [35, 35, 35]),
        29 => ore_pixel(seed, tile, x, y, n, [216, 175, 147]),
        30 => ore_pixel(seed, tile, x, y, n, [185, 105, 70]),
        31 => ore_pixel(seed, tile, x, y, n, [250, 220, 70]),
        32 => ore_pixel(seed, tile, x, y, n, [230, 30, 25]),
        33 => ore_pixel(seed, tile, x, y, n, [45, 70, 195]),
        34 => ore_pixel(seed, tile, x, y, n, [90, 225, 240]),
        35 => ore_pixel(seed, tile, x, y, n, [45, 200, 105]),
        // Ore item icons on a transparent background (tiles 36..=43).
        36 => cluster_pixel(
            n,
            in_lump_cluster(x, y),
            [38, 38, 38],
            [115, 115, 115],
            [18, 18, 18],
        ),
        37 => cluster_pixel(
            n,
            in_lump_cluster(x, y),
            [216, 175, 147],
            [238, 210, 185],
            [165, 130, 105],
        ),
        38 => cluster_pixel(
            n,
            in_lump_cluster(x, y),
            [185, 105, 70],
            [222, 148, 98],
            [145, 76, 50],
        ),
        39 => cluster_pixel(
            n,
            in_lump_cluster(x, y),
            [250, 220, 70],
            [255, 242, 145],
            [212, 178, 42],
        ),
        40 => redstone_pixel(n, x, y),
        41 => cluster_pixel(
            n,
            in_gem_cluster(x, y),
            [35, 60, 180],
            [102, 142, 238],
            [22, 38, 132],
        ),
        42 => diamond_pixel(n, x, y),
        43 => emerald_pixel(n, x, y),
        44 => {
            // Deepslate top: dark blue-gray, darker than the side (27),
            // with diagonal/horizontal streaks.
            let row_d = jitter(hash_pixel(seed, tile + 100, y, 0), 10);
            let mut d = jitter(n, 8) + row_d;
            if (x + y) % 5 == 0 {
                d -= 14;
            } else if y % 3 == 2 {
                d -= 16;
            }
            rgb(64 + d, 66 + d, 74 + d, 255)
        }
        // beta.4b cave tiles (atlas spare range 182..=184).
        182 => {
            // Sculk: near-black teal mass with pale cyan veins.
            let d = jitter(n, 6);
            let vein = hash_pixel(seed, tile + 100, x / 3, y / 3);
            if vein % 11 < 2 || (x + y * 2) % 13 == 0 {
                rgb(120 + d, 195 + d, 205 + d, 255)
            } else {
                rgb(14 + d, 24 + d, 30 + d, 255)
            }
        }
        183 => {
            // Moss block: blotchy greens.
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 22) + jitter(n, 8);
            if cell % 5 == 0 {
                rgb(72 + d, 108 + d, 52 + d, 255)
            } else {
                rgb(96 + d, 142 + d, 68 + d, 255)
            }
        }
        184 => {
            // Dripstone block: brown-gray with vertical streaks.
            let col = hash_pixel(seed, tile + 100, x, 0);
            let d = jitter(col, 14) + jitter(n, 8);
            if col % 4 == 0 {
                rgb(142 + d, 118 + d, 92 + d, 255)
            } else {
                rgb(168 + d, 142 + d, 112 + d, 255)
            }
        }
        // beta.5.4 diamond tools / flint & steel / fire (185-189):
        // stylized silhouettes — cyan diamond heads, brown handles;
        // fire is a yellow-orange flame tongue on transparency.
        185 => {
            // Diamond pickaxe: diagonal handle + curved cyan head.
            let d = jitter(n, 8);
            if (x + y) >= 13 && y <= 5 && x >= 2 {
                rgb(120 + d, 230 + d, 235 + d, 255)
            } else if (x as i32 - y as i32).abs() <= 1 && x >= 4 && y <= 13 {
                rgb(165 + d, 125 + d, 80 + d, 255)
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        186 => {
            // Diamond axe: brown handle + cyan blade block.
            let d = jitter(n, 8);
            if x >= 9 && y <= 7 {
                rgb(120 + d, 230 + d, 235 + d, 255)
            } else if (x as i32 - y as i32).abs() <= 1 && x >= 3 && y <= 13 {
                rgb(165 + d, 125 + d, 80 + d, 255)
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        187 => {
            // Diamond sword: diagonal cyan blade, brown grip.
            let d = jitter(n, 8);
            if (x as i32 - y as i32).abs() <= 1 && x + y >= 8 {
                rgb(120 + d, 230 + d, 235 + d, 255)
            } else if x >= 12 && y >= 12 {
                rgb(165 + d, 125 + d, 80 + d, 255)
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        188 => {
            // Flint and steel: gray striker bar + dark flint + spark.
            let d = jitter(n, 8);
            if x >= 3 && x <= 12 && y >= 7 && y <= 9 {
                rgb(150 + d, 150 + d, 150 + d, 255)
            } else if x >= 5 && x <= 9 && y >= 10 && y <= 13 {
                rgb(55 + d, 55 + d, 60 + d, 255)
            } else if x >= 11 && y <= 5 {
                rgb(255, 190 + d, 60, 255)
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        189 => {
            // Fire: orange/yellow flame cone, transparent edges.
            let d = jitter(n, 18);
            let cx = (x as i32 - 8).abs();
            let tip = 15 - y as i32;
            if cx <= tip / 2 + 1 && y >= 2 {
                if y >= 11 {
                    rgb(255, 215 + d, 90 + d, 255)
                } else if y >= 6 {
                    rgb(255, 160 + d, 40 + d, 255)
                } else {
                    rgb(235, 105 + d, 25 + d, 255)
                }
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        45 => {
            // Sandstone top: smooth light tan with a darker horizontal band.
            let mut d = jitter(n, 7);
            if y == 7 || y == 8 {
                d -= 26;
            } else if n % 19 == 0 {
                d -= 10;
            }
            rgb(233 + d, 219 + d, 176 + d, 255)
        }
        46 => {
            // Sandstone bottom: mid tan with a darker horizontal band.
            let mut d = jitter(n, 9);
            if y == 7 || y == 8 {
                d -= 30;
            } else if y % 4 == 3 {
                d -= 18;
            }
            rgb(196 + d, 182 + d, 140 + d, 255)
        }
        47 => {
            // Cactus bottom: dark ribbed green (vertical ribs every 4 columns).
            let mut d = jitter(n, 9);
            if x % 4 == 0 {
                d -= 20;
            } else if x % 4 == 2 {
                d += 10;
            }
            rgb(38 + d, 98 + d, 38 + d, 255)
        }
        48 => {
            // Stone bricks: regular courses with dark mortar.
            let course = y / 4;
            let joint = (x + (course % 2) * 4) % 8 == 7;
            let mut d = jitter(n, 10);
            if y % 4 == 3 || joint {
                d -= 45;
            }
            rgb(122 + d, 122 + d, 124 + d, 255)
        }
        49 => {
            // Pumpkin side: orange with darker vertical ribs.
            let mut d = jitter(n, 12);
            if x % 4 == 0 {
                d -= 42;
            } else if x % 4 == 2 {
                d += 14;
            }
            rgb(198 + d, 128 + d, 18 + d, 255)
        }
        50 => {
            // Pumpkin top: orange wedges + brown stem patch.
            let d = jitter(n, 10);
            if (6..=9).contains(&x) && (6..=9).contains(&y) {
                rgb(96 + d, 78 + d, 28 + d, 255)
            } else if x == y || x + y == 15 {
                rgb(170 + d, 108 + d, 14 + d, 255)
            } else {
                rgb(198 + d, 128 + d, 18 + d, 255)
            }
        }
        51 => {
            // Melon side: green with pale vertical stripes.
            let mut d = jitter(n, 10);
            if x % 4 >= 2 {
                d += 26;
            }
            rgb(168 + d, 190 + d, 48 + d, 255)
        }
        52 => {
            // Melon top: green with stem lines from the center.
            let d = jitter(n, 9);
            if x == 7 || y == 7 || x == y || x + y == 15 {
                rgb(120 + d, 150 + d, 34 + d, 255)
            } else {
                rgb(172 + d, 196 + d, 52 + d, 255)
            }
        }
        53 => {
            // Bookshelf: plank frame with colorful book spines between.
            if y < 2 || y > 12 || x == 0 || x == 15 {
                let d = jitter(n, 8);
                rgb(150 + d, 116 + d, 68 + d, 255)
            } else {
                let d = jitter(n, 10);
                match (x / 3) % 4 {
                    0 => rgb(168 + d, 52 + d, 44 + d, 255),
                    1 => rgb(52 + d, 88 + d, 168 + d, 255),
                    2 => rgb(64 + d, 128 + d, 64 + d, 255),
                    _ => rgb(196 + d, 176 + d, 120 + d, 255),
                }
            }
        }
        54 => {
            // Hay side: golden vertical streaks.
            let mut d = jitter(n, 14);
            if x % 3 == 0 {
                d -= 30;
            }
            rgb(196 + d, 168 + d, 52 + d, 255)
        }
        55 => {
            // Hay top: concentric bands.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let mut d = jitter(n, 10);
            if (dist * 1.3) as u32 % 2 == 0 {
                d -= 24;
            }
            rgb(206 + d, 176 + d, 56 + d, 255)
        }
        56 => {
            // Terracotta: warm reddish brown, faint horizontal bands.
            let mut d = jitter(n, 10);
            if y % 5 == 4 {
                d -= 14;
            }
            rgb(158 + d, 96 + d, 72 + d, 255)
        }
        57 => {
            let d = jitter(n, 9);
            rgb(232 + d, 232 + d, 228 + d, 255)
        }
        58 => {
            let d = jitter(n, 11);
            rgb(172 + d, 38 + d, 34 + d, 255)
        }
        59 => {
            // Glowstone: bright mottled cells.
            let cell = hash_pixel(seed, tile + 100, x / 4, y / 4);
            let mut d = jitter(n, 16);
            if cell % 3 == 0 {
                d -= 55;
            }
            rgb(255, 196 + d, 92 + d, 255)
        }
        60 => {
            // Quartz side: smooth white with one faint seam.
            let mut d = jitter(n, 5);
            if y == 7 {
                d -= 12;
            }
            rgb(238 + d, 236 + d, 228 + d, 255)
        }
        61 => {
            // Quartz top: smooth white, inset square seam.
            let mut d = jitter(n, 5);
            if x == 3 || x == 12 || y == 3 || y == 12 {
                d -= 14;
            }
            rgb(240 + d, 238 + d, 230 + d, 255)
        }
        62 => {
            // Quartz bottom: plain smooth white.
            let d = jitter(n, 5);
            rgb(234 + d, 232 + d, 224 + d, 255)
        }
        63 => {
            // Purpur: purple blocky noise in 2x2 cells.
            let cell = jitter(hash_pixel(seed, tile + 100, x / 2, y / 2), 18);
            let d = cell + jitter(n, 8);
            rgb(158 + d, 96 + d, 168 + d, 255)
        }
        64 => {
            // End stone: pale yellow with darker blotches.
            let mut d = jitter(n, 12);
            if n % 7 == 0 {
                d -= 38;
            }
            rgb(222 + d, 226 + d, 162 + d, 255)
        }
        65 => {
            // Obsidian: near-black glossy purple.
            let d = jitter(n, 7);
            rgb(22 + d, 14 + d, 30 + d, 255)
        }
        66 => {
            // Netherrack: dark red gore patches.
            let cell = jitter(hash_pixel(seed, tile + 100, x / 3, y / 3), 22);
            let d = cell + jitter(n, 9);
            rgb(112 + d, 46 + d, 42 + d, 255)
        }
        67 => {
            // Soul sand: brown with darker face-like blobs.
            let mut d = jitter(n, 11);
            let eye = (3..=5).contains(&x) || (10..=12).contains(&x);
            if eye && (5..=7).contains(&y) {
                d -= 55;
            } else if n % 9 == 0 {
                d -= 24;
            }
            rgb(92 + d, 70 + d, 54 + d, 255)
        }
        68 => {
            // Gravel: coarse grey/tan/brown speckle.
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(n, 12);
            match cell % 3 {
                0 => rgb(122 + d, 118 + d, 116 + d, 255),
                1 => rgb(142 + d, 128 + d, 112 + d, 255),
                _ => rgb(104 + d, 96 + d, 98 + d, 255),
            }
        }
        69 => {
            let d = jitter(n, 7);
            rgb(150 + d, 164 + d, 176 + d, 255)
        }
        70 => {
            // TNT side: red with a pale band and dark lettering block.
            let d = jitter(n, 10);
            if (6..=9).contains(&y) {
                if (4..=11).contains(&x) {
                    rgb(52 + d, 40 + d, 32 + d, 255)
                } else {
                    rgb(232 + d, 222 + d, 206 + d, 255)
                }
            } else {
                rgb(196 + d, 74 + d, 42 + d, 255)
            }
        }
        71 => {
            // TNT top: red with dark cross fuse.
            let d = jitter(n, 10);
            if x == 7 || y == 7 {
                rgb(84 + d, 64 + d, 48 + d, 255)
            } else {
                rgb(200 + d, 78 + d, 44 + d, 255)
            }
        }
        72 => {
            let d = jitter(n, 10);
            rgb(176 + d, 66 + d, 38 + d, 255)
        }
        73 => {
            // Birch bark: pale with short dark dashes.
            let mut d = jitter(n, 9);
            if y % 4 == 2 && x % 3 == 0 {
                d -= 80;
            }
            rgb(216 + d, 212 + d, 198 + d, 255)
        }
        74 => {
            // Birch top: pale rings.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let mut d = jitter(n, 7);
            if dist > 7.0 {
                d -= 60;
            } else if (dist * 1.4) as u32 % 2 == 0 {
                d += 6;
            }
            rgb(214 + d, 202 + d, 160 + d, 255)
        }
        75 => {
            // Birch planks: pale boards.
            let board = y / 4;
            let bd = jitter(hash_pixel(seed, tile + 100, board, 0), 10);
            let mut d = bd + jitter(n, 7);
            if y % 4 == 3 {
                d -= 42;
            }
            rgb(208 + d, 192 + d, 142 + d, 255)
        }
        76 => {
            // Spruce bark: dark vertical veins.
            let col = jitter(hash_pixel(seed, tile + 100, x, 0), 8);
            let mut d = jitter(n, 9) + col;
            if x % 4 == 0 {
                d -= 24;
            }
            rgb(92 + d, 72 + d, 46 + d, 255)
        }
        77 => {
            // Spruce top: dark rings.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = jitter(n, 7);
            if dist > 7.0 {
                rgb(92 + d, 72 + d, 46 + d, 255)
            } else if (dist * 1.4) as u32 % 2 == 0 {
                rgb(158 + d, 126 + d, 80 + d, 255)
            } else {
                rgb(120 + d, 94 + d, 58 + d, 255)
            }
        }
        78 => {
            // Spruce planks: dark boards.
            let board = y / 4;
            let bd = jitter(hash_pixel(seed, tile + 100, board, 0), 10);
            let mut d = bd + jitter(n, 7);
            if y % 4 == 3 {
                d -= 36;
            }
            rgb(124 + d, 98 + d, 62 + d, 255)
        }
        79 => {
            // Ice: pale blue with white cracks.
            let d = jitter(n, 8);
            if (x + y) % 7 == 0 {
                rgb(238, 250, 255, 190)
            } else {
                rgb(168 + d, 206 + d, 232 + d, 190)
            }
        }
        80 | 81 | 101 => {
            // Swords: diagonal blade (top-right), crossguard, handle.
            let blade = match tile {
                81 => [128, 128, 128],
                101 => [196, 196, 202],
                _ => [176, 142, 92],
            };
            let d = jitter(n, 8);
            let sum = x + y;
            if sum >= 10 && sum <= 12 && x >= 4 {
                rgb(blade[0] + d, blade[1] + d, blade[2] + d, 255) // blade band
            } else if sum == 10 && x < 5 {
                rgb(90 + d, 66 + d, 40 + d, 255) // crossguard
            } else if x <= 4 && y >= 11 {
                rgb(80 + d, 56 + d, 32 + d, 255) // handle
            } else {
                [0, 0, 0, 0]
            }
        }
        82 => {
            // Rotten flesh: mottled brown-red lump.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let mut d = jitter(n, 14);
            if dist > 6.5 {
                [0, 0, 0, 0]
            } else {
                if n % 5 == 0 {
                    d -= 42;
                }
                rgb(140 + d, 72 + d, 52 + d, 255)
            }
        }
        83 => {
            // Bone: diagonal shaft with knob ends.
            let d = jitter(n, 8);
            let on_shaft = (x as i32 - y as i32).abs() <= 1 && (3..=12).contains(&x);
            let knob = ((x as f32 - 3.0).powi(2) + (y as f32 - 12.0).powi(2) <= 4.5)
                || ((x as f32 - 12.0).powi(2) + (y as f32 - 3.0).powi(2) <= 4.5);
            if on_shaft || knob {
                rgb(232 + d, 228 + d, 210 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        84 => {
            // Arrow: diagonal shaft, head top-right, fletching bottom-left.
            let d = jitter(n, 8);
            let shaft = (x as i32 - y as i32).abs() <= 0 && (2..=13).contains(&x);
            let head = x >= 11 && y <= 4 && x + y >= 13;
            let fletch = x <= 3 && y >= 12;
            if head {
                rgb(170 + d, 170 + d, 175 + d, 255)
            } else if fletch {
                rgb(196 + d, 60 + d, 48 + d, 255)
            } else if shaft {
                rgb(140 + d, 108 + d, 64 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        85 => {
            // Bow: curved limb arc + string.
            let dx = x as f32 - 3.0;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = jitter(n, 8);
            let limb = dist > 6.0 && dist < 8.2 && x <= 10;
            if limb {
                rgb(150 + d, 104 + d, 52 + d, 255)
            } else if x == 10 && (2..=13).contains(&y) {
                rgb(230 + d, 230 + d, 230 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        86 => {
            // String: two wavy white strands on transparency.
            let d = jitter(n, 8);
            let y1 = 6 + (x % 4 < 2) as u32;
            let y2 = 10 + (x % 4 >= 2) as u32;
            if y == y1 || y == y2 {
                rgb(238 + d, 238 + d, 238 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        87 => {
            // Gunpowder: dark grey pile dots.
            let d = jitter(n, 10);
            if y >= 8 && n % 3 == 0 {
                rgb(70 + d, 70 + d, 74 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        88 => {
            // Leather: brown rounded hide blob.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = jitter(n, 10);
            if dist <= 6.0 {
                rgb(164 + d, 104 + d, 64 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        89 => {
            // Feather: white diagonal plume + shaft.
            let d = jitter(n, 8);
            let diag = (x as i32 - y as i32).abs() <= 2 && (2..=13).contains(&x);
            if diag {
                if (x as i32 - y as i32).abs() == 0 {
                    rgb(180 + d, 176 + d, 168 + d, 255)
                } else {
                    rgb(240 + d, 240 + d, 236 + d, 255)
                }
            } else {
                [0, 0, 0, 0]
            }
        }
        90 | 91 | 92 | 93 | 102 | 103 | 104 | 105 => {
            // Raw/cooked meats: colored chop blob + white bone knob.
            let (r0, g0, b0) = match tile {
                90 => (232, 132, 130),
                91 => (178, 62, 58),
                92 => (238, 170, 158),
                93 => (190, 74, 66),
                102 => (214, 144, 122),
                103 => (152, 92, 72),
                104 => (222, 182, 152),
                _ => (174, 92, 82),
            };
            let dx = x as f32 - 7.0;
            let dy = y as f32 - 7.0;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = jitter(n, 12);
            let bone = (x as f32 - 11.0).powi(2) + (y as f32 - 10.0).powi(2) <= 6.0;
            if bone {
                rgb(238 + d, 232 + d, 220 + d, 255)
            } else if dist <= 5.5 {
                rgb(r0 + d, g0 + d, b0 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        94 => {
            // Furnace side: cobble-grey with dark bands top/bottom.
            let cell = jitter(hash_pixel(seed, tile + 100, x / 4, y / 4), 14);
            let mut d = cell + jitter(n, 8);
            if y < 2 || y > 13 {
                d -= 30;
            }
            rgb(122 + d, 122 + d, 124 + d, 255)
        }
        95 => {
            // Furnace top: grey with a dark center square.
            let mut d = jitter(n, 8);
            if (5..=10).contains(&x) && (5..=10).contains(&y) {
                d -= 55;
            }
            rgb(138 + d, 138 + d, 140 + d, 255)
        }
        96 | 97 => {
            // Furnace front: stone frame + dark firebox; tile 97 (lit)
            // fills the firebox with flame oranges.
            let cell = jitter(hash_pixel(seed, tile + 100, x / 4, y / 4), 12);
            let d = cell + jitter(n, 8);
            let hole = (4..=11).contains(&x) && (9..=14).contains(&y);
            if hole {
                if tile == 97 {
                    if n % 3 == 0 {
                        rgb(255, 214, 92, 255)
                    } else {
                        rgb(232, 116, 28, 255)
                    }
                } else {
                    rgb(28, 24, 22, 255)
                }
            } else {
                rgb(128 + d, 128 + d, 130 + d, 255)
            }
        }
        98 | 106 | 107 => {
            // Ingots: trapezoid bar (iron/copper/gold by tile).
            let (r0, g0, b0) = match tile {
                106 => (216, 124, 78),
                107 => (252, 220, 72),
                _ => (216, 216, 220),
            };
            let d = jitter(n, 8);
            let in_bar = (y >= 6 && y <= 11 && x >= 3 && x <= 12)
                || (y == 5 && x >= 5 && x <= 10);
            if in_bar {
                let hi = if y <= 7 { 18 } else { 0 };
                rgb(r0 + d + hi, g0 + d + hi, b0 + d + hi, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        99 => pickaxe_pixel(n, x, y, [196, 196, 200]),
        100 => axe_pixel(n, x, y, [196, 196, 200]),
        108 => cluster_pixel(
            n,
            in_lump_cluster(x, y),
            [32, 32, 32],
            [74, 74, 74],
            [16, 16, 16],
        ),
        109 | 110 => {
            // Oak door bottom (109): planks with a dark window inset;
            // top (110): plain boards with a handle-side seam.
            let board = (y / 4) % 2 == 0;
            let mut d = jitter(n, 10) + if board { 6 } else { -6 };
            if tile == 109 && (3..=8).contains(&x) && (3..=9).contains(&y) {
                d -= 90;
            }
            if y % 4 == 3 {
                d -= 25;
            }
            rgb(176 + d, 144 + d, 96 + d, 255)
        }
        112 | 114 => {
            // Piston side/top: brown planks frame with iron-ish center.
            let d = jitter(n, 10);
            let frame = x < 2 || x > 13 || y < 2 || y > 13;
            if frame {
                rgb(150 + d, 110 + d, 70 + d, 255)
            } else {
                rgb(140 + d, 140 + d, 145 + d, 255)
            }
        }
        113 => {
            // Piston front: iron plate with dark cross slot.
            let d = jitter(n, 8);
            let cross = ((4..=11).contains(&x) && (7..=8).contains(&y))
                || ((7..=8).contains(&x) && (4..=11).contains(&y));
            if cross {
                rgb(70 + d, 70 + d, 75 + d, 255)
            } else {
                rgb(180 + d, 180 + d, 185 + d, 255)
            }
        }
        115 => {
            // Slime ball icon: green translucent blob.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 8.5;
            let inside = (dx * dx) / 16.0 + (dy * dy) / 12.0 <= 1.0;
            if inside {
                let d = jitter(n, 10);
                rgb(120 + d, 210 + d, 110 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        116 | 117 | 118 | 119 => {
            // Chest procedural tiles (v0.35): oak-brown boards with a
            // darker rim; 116 lid top, 117 side, 118 base front and
            // 119 lid front carry the two halves of the grey latch
            // (top-center of 118, bottom-center of 119), matching the
            // vanilla chest's latch straddling the lid seam.
            let d = jitter(n, 9);
            let board = (y / 4) % 2 == 0;
            let mut col = (168 + d + if board { 5 } else { -5 }, 120 + d, 62 + d);
            let rim = x == 0 || x == 15 || y == 0 || y == 15;
            if rim {
                col = (col.0 - 34, col.1 - 26, col.2 - 14);
            }
            if y <= 1 || y >= 14 {
                col = (col.0 - 26, col.1 - 20, col.2 - 10);
            }
            if y % 4 == 3 {
                col = (col.0 - 18, col.1 - 14, col.2 - 8);
            }
            let latch_x = (7..=8).contains(&x);
            match tile {
                118 if latch_x && y <= 3 => col = (96 + d, 92 + d, 88 + d),
                119 if latch_x && y >= 12 => col = (96 + d, 92 + d, 88 + d),
                _ => {}
            }
            rgb(col.0, col.1, col.2, 255)
        }
        111 => {
            // Honeycomb icon: amber hexagon-ish blob on transparency.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let inside = dx.abs() + dy.abs() * 0.8 <= 5.5;
            let d = jitter(n, 12);
            if inside {
                if (x + y) % 4 == 0 {
                    rgb(216 + d, 144 + d, 24 + d, 255)
                } else {
                    rgb(248 + d, 190 + d, 48 + d, 255)
                }
            } else {
                [0, 0, 0, 0]
            }
        }
        120 => {
            // Redstone lamp off (v0.35.2): warm grey face, dark frame.
            let d = jitter(n, 8);
            let frame = x == 0 || x == 15 || y == 0 || y == 15;
            if frame {
                rgb(96 + d, 84 + d, 70 + d, 255)
            } else {
                rgb(196 + d, 172 + d, 132 + d, 255)
            }
        }
        121 => {
            // Redstone lamp on: bright amber face, lit frame.
            let d = jitter(n, 8);
            let frame = x == 0 || x == 15 || y == 0 || y == 15;
            if frame {
                rgb(176 + d, 128 + d, 64 + d, 255)
            } else {
                rgb(255, 232 + d, 150 + d, 255)
            }
        }
        122 => {
            // Comparator top off (v0.35.2): grey slab, dark-red center.
            let d = jitter(n, 8);
            let center = (6..=9).contains(&x) && (6..=9).contains(&y);
            if center {
                rgb(116 + d, 34 + d, 26 + d, 255)
            } else {
                rgb(128 + d, 128 + d, 128 + d, 255)
            }
        }
        123 => {
            // Comparator top on: brighter red center.
            let d = jitter(n, 8);
            let center = (6..=9).contains(&x) && (6..=9).contains(&y);
            if center {
                rgb(214 + d, 52 + d, 34 + d, 255)
            } else {
                rgb(140 + d, 140 + d, 140 + d, 255)
            }
        }
        124 => {
            // Quartz item icon (v0.35.2): white crystal diamond.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            if dx.abs() + dy.abs() <= 5.5 {
                let d = jitter(n, 6);
                rgb(238 + d, 240 + d, 236 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        125 => {
            // Redstone dust on the ground (v0.35.3): dotted red cross
            // on transparency (pack `redstone_dust.png` overrides).
            let cross = ((7..=8).contains(&x) && (2..=13).contains(&y))
                || ((7..=8).contains(&y) && (2..=13).contains(&x))
                || ((5..=10).contains(&x) && (5..=10).contains(&y));
            let d = jitter(n, 18);
            if cross && (x + y) % 2 == 0 {
                rgb(196 + d, 24 + d, 18 + d, 255)
            } else if cross {
                rgb(150 + d, 16 + d, 12 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        126 | 127 => {
            // Redstone torch body (v0.35.3): stick + head cube.
            let d = jitter(n, 10);
            let head = (6..=9).contains(&x) && (2..=6).contains(&y);
            let stick = (7..=8).contains(&x) && (7..=15).contains(&y);
            if head {
                if tile == 126 {
                    rgb(232 + d, 64 + d, 40 + d, 255)
                } else {
                    rgb(122 + d, 44 + d, 36 + d, 255)
                }
            } else if stick {
                rgb(116 + d, 76 + d, 40 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        128 | 129 | 130 | 131 => {
            // Wooden door halves (v0.35.3): vertical boards; spruce
            // dark / birch pale; upper halves carry a window inset.
            let d = jitter(n, 8);
            let base = if tile <= 129 { (104, 78, 46) } else { (188, 164, 116) };
            let mut col = (base.0 + d, base.1 + d, base.2 + d);
            if x % 4 == 3 {
                col = (col.0 - 26, col.1 - 20, col.2 - 12);
            }
            if (tile == 129 || tile == 131) && (3..=12).contains(&x) && (3..=9).contains(&y) {
                col = (col.0 - 62, col.1 - 48, col.2 - 28);
            }
            if y <= 1 || y >= 14 {
                col = (col.0 - 20, col.1 - 14, col.2 - 8);
            }
            rgb(col.0, col.1, col.2, 255)
        }
        132 | 133 | 134 => {
            // Trapdoors (v0.35.3): horizontal boards + frame.
            let d = jitter(n, 8);
            let base = match tile {
                132 => (168, 128, 80),
                133 => (104, 78, 46),
                _ => (188, 164, 116),
            };
            let mut col = (base.0 + d, base.1 + d, base.2 + d);
            if y % 4 == 3 {
                col = (col.0 - 24, col.1 - 18, col.2 - 10);
            }
            if x == 0 || x == 15 || y == 0 || y == 15 {
                col = (col.0 - 34, col.1 - 26, col.2 - 14);
            }
            rgb(col.0, col.1, col.2, 255)
        }
        135 | 136 | 137 | 138 | 139 | 140 => {
            // Candles (v0.35.3): wax column; lit variants get a flame.
            let d = jitter(n, 8);
            let wax = (7..=8).contains(&x) && (5..=15).contains(&y);
            let lit = matches!(tile, 136 | 138 | 140);
            let flame = lit && (7..=8).contains(&x) && (1..=4).contains(&y);
            if flame {
                rgb(255, 196 + d, 64 + d, 255)
            } else if wax {
                let base = match tile {
                    139 | 140 => (232, 128, 48),
                    _ => (238, 232, 210),
                };
                rgb(base.0 + d, base.1 + d, base.2 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        141 => {
            // Lever (v0.35.3): cobble base + diagonal handle.
            let d = jitter(n, 10);
            let base = (4..=11).contains(&x) && (12..=15).contains(&y);
            let handle = x >= 6 && x <= 10 && y >= 3 && y <= 12 && (x + y) >= 13 && (x + y) <= 16;
            if base {
                rgb(128 + d, 128 + d, 128 + d, 255)
            } else if handle {
                rgb(150 + d, 104 + d, 52 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        142 => {
            // Smooth stone (v0.35.3): flat light grey.
            let d = jitter(n, 5);
            rgb(146 + d, 146 + d, 146 + d, 255)
        }
        143 | 144 => {
            // Repeater top (v0.35.3): stone with red circuit marks.
            let d = jitter(n, 8);
            let mark = ((7..=8).contains(&x) && (2..=13).contains(&y))
                || ((2..=13).contains(&x) && (7..=8).contains(&y));
            if mark {
                let c = if tile == 144 { 216 } else { 118 };
                rgb(c + d, 36 + d, 28 + d, 255)
            } else {
                rgb(126 + d, 126 + d, 126 + d, 255)
            }
        }
        145 => {
            // Piston bottom (v0.35.3): horizontal oak boards.
            let d = jitter(n, 8);
            let mut v = 168 + d;
            if y % 4 == 3 {
                v -= 34;
            }
            rgb(v, 128 + d, 80 + d, 255)
        }
        146 => {
            // Sticky piston top (v0.35.3): mottled slime green.
            let d = jitter(n, 16);
            let edge = x == 0 || x == 15 || y == 0 || y == 15;
            if edge {
                rgb(96 + d, 150 + d, 64 + d, 255)
            } else {
                rgb(126 + d, 196 + d, 92 + d, 255)
            }
        }
        147 => {
            // Piston inner recess (v0.35.3): dark hollow grey.
            let d = jitter(n, 8);
            let edge = x == 0 || x == 15 || y == 0 || y == 15;
            if edge {
                rgb(128 + d, 128 + d, 124 + d, 255)
            } else {
                rgb(74 + d, 74 + d, 72 + d, 255)
            }
        }
        148 => {
            // Barrel side (v0.35.3): vertical staves + dark bands.
            let d = jitter(n, 8);
            let mut col = (168 + d, 128 + d, 80 + d);
            if x % 4 == 3 {
                col = (col.0 - 30, col.1 - 22, col.2 - 12);
            }
            if y <= 2 || y >= 13 {
                col = (col.0 - 44, col.1 - 34, col.2 - 18);
            }
            rgb(col.0, col.1, col.2, 255)
        }
        149 => {
            // Barrel top (v0.35.3): planks with a dark rim.
            let d = jitter(n, 8);
            let mut col = (172 + d, 132 + d, 84 + d);
            if y % 4 == 3 {
                col = (col.0 - 26, col.1 - 20, col.2 - 10);
            }
            if x == 0 || x == 15 || y == 0 || y == 15 {
                col = (col.0 - 40, col.1 - 30, col.2 - 16);
            }
            rgb(col.0, col.1, col.2, 255)
        }
        150 => {
            // Barrel bottom (v0.35.3): darker planks.
            let d = jitter(n, 8);
            let mut v = 150 + d;
            if y % 4 == 3 {
                v -= 34;
            }
            rgb(v, 112 + d, 68 + d, 255)
        }
        151 => {
            // Flint item icon (v0.35.5): grey shard on transparency.
            let d = jitter(n, 14);
            let shard = (x >= 5 && x <= 11 && y >= 4 && y <= 12 && (x as i32 - y as i32).abs() <= 3)
                || (x >= 7 && x <= 9 && y >= 3 && y <= 13);
            if shard {
                rgb(120 + d, 120 + d, 124 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        152 => {
            // Tripwire hook icon (v0.35.7): iron hook + wooden handle.
            let d = jitter(n, 10);
            let hook = (x == 7 && y >= 4 && y <= 11) || (x >= 7 && x <= 11 && y == 4);
            let handle = (6..=9).contains(&x) && (12..=15).contains(&y);
            if hook {
                rgb(196 + d, 196 + d, 200 + d, 255)
            } else if handle {
                rgb(150 + d, 104 + d, 52 + d, 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        // beta.5.5 jungle wood + stone variants (tiles 192-209).
        192 => {
            // Jungle log side: reddish-brown vertical veins.
            let col = jitter(hash_pixel(seed, tile + 100, x, 0), 9);
            let mut d = jitter(n, 9) + col;
            if x % 4 == 0 {
                d -= 26;
            }
            rgb(105 + d, 80 + d, 52 + d, 255)
        }
        193 => {
            // Jungle log top: pale rings.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let d = jitter(n, 7);
            if dist > 7.0 {
                rgb(105 + d, 80 + d, 52 + d, 255)
            } else if (dist * 1.4) as u32 % 2 == 0 {
                rgb(205 + d, 175 + d, 125 + d, 255)
            } else {
                rgb(165 + d, 135 + d, 95 + d, 255)
            }
        }
        194 => {
            // Jungle planks: pale pink-brown boards.
            let board = y / 4;
            let bd = jitter(hash_pixel(seed, tile + 100, board, 0), 10);
            let mut d = bd + jitter(n, 7);
            if y % 4 == 3 {
                d -= 38;
            }
            rgb(175 + d, 130 + d, 95 + d, 255)
        }
        195 => {
            // Granite: pink-gray speckle.
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 16) + jitter(n, 6);
            if cell % 4 == 0 {
                rgb(160 + d, 120 + d, 115 + d, 255)
            } else {
                rgb(140 + d, 105 + d, 100 + d, 255)
            }
        }
        196 => {
            // Diorite: white with black speckles.
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 12) + jitter(n, 5);
            if cell % 5 == 0 {
                rgb(85 + d, 85 + d, 88 + d, 255)
            } else {
                rgb(195 + d, 195 + d, 192 + d, 255)
            }
        }
        197 => {
            // Andesite: mid gray speckle.
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 14) + jitter(n, 6);
            rgb(125 + d, 125 + d, 125 + d, 255)
        }
        198 => {
            let d = jitter(n, 7);
            rgb(148 + d, 112 + d, 108 + d, 255)
        }
        199 => {
            let d = jitter(n, 6);
            rgb(205 + d, 205 + d, 202 + d, 255)
        }
        200 => {
            let d = jitter(n, 7);
            rgb(135 + d, 135 + d, 135 + d, 255)
        }
        201 => {
            // Tuff: olive-gray blotches.
            let cell = hash_pixel(seed, tile + 100, x / 3, y / 3);
            let d = jitter(cell, 16) + jitter(n, 6);
            if cell % 3 == 0 {
                rgb(105 + d, 108 + d, 88 + d, 255)
            } else {
                rgb(122 + d, 122 + d, 102 + d, 255)
            }
        }
        202 => {
            // Calcite: near-white with faint veins.
            let d = jitter(n, 5);
            if (x + y * 3) % 11 == 0 {
                rgb(215 + d, 218 + d, 210 + d, 255)
            } else {
                rgb(238 + d, 240 + d, 236 + d, 255)
            }
        }
        203 => {
            // Red sand: fine orange-red jitter.
            let d = jitter(n, 10);
            rgb(190 + d, 105 + d, 70 + d, 255)
        }
        204 => {
            // Red sandstone: layered bands.
            let mut d = jitter(n, 9);
            if y % 4 == 3 {
                d -= 28;
            }
            rgb(175 + d, 95 + d, 60 + d, 255)
        }
        205 => {
            // Cobbled deepslate: dark 4px cells.
            let cell = hash_pixel(seed, tile + 100, x / 4, y / 4);
            let mut d = jitter(cell, 16) + jitter(n, 6);
            if x % 4 == 3 || y % 4 == 3 {
                d -= 22;
            }
            rgb(62 + d, 64 + d, 72 + d, 255)
        }
        206 => {
            // Polished deepslate: dark smooth with streaks.
            let mut d = jitter(n, 8);
            if (x + y) % 5 == 0 {
                d -= 12;
            }
            rgb(72 + d, 74 + d, 82 + d, 255)
        }
        207 => {
            // Deepslate bricks: brick courses.
            let row = y / 4;
            let off = if row % 2 == 0 { 0 } else { 4 };
            let mut base = 70 + jitter(hash_pixel(seed, tile + 100, (x + off) / 8, row), 12);
            base += jitter(n, 6);
            if y % 4 == 3 || (x + off) % 8 == 7 {
                base -= 24;
            }
            rgb(base, base + 2, base + 10, 255)
        }
        208 => {
            // Deepslate tiles: 4px grid plates.
            let mut base = 78 + jitter(hash_pixel(seed, tile + 100, x / 4, y / 4), 10);
            base += jitter(n, 5);
            if x % 4 == 3 || y % 4 == 3 {
                base -= 26;
            }
            rgb(base, base + 2, base + 10, 255)
        }
        209 => {
            // Smooth stone: even light gray.
            let d = jitter(n, 5);
            rgb(150 + d, 150 + d, 150 + d, 255)
        }
        // beta.5.5 golden tools + shovels/hoes (210-222): same silhouettes
        // as the diamond set, tier-tinted heads.
        210 | 211 | 212 => {
            let d = jitter(n, 8);
            let head = rgb(245 + d, 205 + d, 70 + d, 255);
            let grip = rgb(165 + d, 125 + d, 80 + d, 255);
            let diag = (x as i32 - y as i32).abs() <= 1;
            let (is_head, is_grip) = match tile {
                210 => ((x + y) >= 13 && y <= 5 && x >= 2, diag && x >= 4 && y <= 13),
                211 => (x >= 9 && y <= 7, diag && x >= 3 && y <= 13),
                _ => (diag && x + y >= 8, x >= 12 && y >= 12),
            };
            if is_head {
                head
            } else if is_grip {
                grip
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        213..=222 => {
            let d = jitter(n, 8);
            let head_col: [u8; 3] = match tile {
                213 | 218 => [170, 140, 90],
                214 | 219 => [155, 155, 155],
                215 | 220 => [215, 215, 215],
                216 | 221 => [245, 205, 70],
                _ => [120, 230, 235],
            };
            let head = rgb(
                head_col[0] as i32 + d,
                head_col[1] as i32 + d,
                head_col[2] as i32 + d,
                255,
            );
            let grip = rgb(165 + d, 125 + d, 80 + d, 255);
            let is_hoe = tile >= 218;
            let blade = if is_hoe {
                y <= 2 && x >= 2
            } else {
                y <= 5 && x <= 7 && x + y >= 2
            };
            let handle = (x as i32 - y as i32).abs() <= 1 && x >= 4 && y <= 13;
            if blade {
                head
            } else if handle {
                grip
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        223 => {
            // Lava still: molten orange-yellow churn (beta.6.1).
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 26) + jitter(n, 10);
            if cell % 7 == 0 {
                rgb(255, 214 + d, 90 + d, 255)
            } else if cell % 3 == 0 {
                rgb(245 + d, 150 + d, 30 + d, 255)
            } else {
                rgb(220 + d, 100 + d, 16 + d, 255)
            }
        }
        // beta.6.2 surface blocks (224-240).
        224 => { let d = jitter(n, 6); rgb(245 + d, 250 + d, 252 + d, 255) } // snow block
        225 => { // coarse dirt: dirt with gravel pebbles
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(n, 14);
            if cell % 6 == 0 { rgb(140 + d, 128 + d, 118 + d, 255) } else { rgb(134 + d, 96 + d, 67 + d, 255) }
        }
        226 => { // packed ice: pale blue with cracks
            let d = jitter(n, 10);
            if (x + y * 2) % 7 == 0 { rgb(160 + d, 200 + d, 235 + d, 255) } else { rgb(125 + d, 175 + d, 220 + d, 255) }
        }
        227 => { let d = jitter(n, 8); rgb(242 + d, 245 + d, 248 + d, 255) } // powder snow
        228 => { // ice: blue with white cracks
            let d = jitter(n, 12);
            if (x * 2 + y) % 6 == 0 { rgb(225 + d, 240 + d, 250 + d, 255) } else { rgb(145 + d, 185 + d, 225 + d, 255) }
        }
        229..=235 => { // terracotta + tints
            let base: [i32; 3] = match tile {
                229 => [158, 97, 68],
                230 => [215, 205, 198],
                231 => [205, 110, 54],
                232 => [220, 180, 80],
                233 => [165, 78, 58],
                234 => [110, 76, 56],
                _ => [185, 185, 185],
            };
            let d = jitter(n, 12);
            rgb(base[0] + d, base[1] + d, base[2] + d, 255)
        }
        236 => { let d = jitter(n, 12); rgb(92 + d, 70 + d, 58 + d, 255) } // mud
        237 => { // podzol side: dirt with root streaks
            let d = jitter(n, 14);
            if (x + y) % 5 == 0 { rgb(100 + d, 80 + d, 52 + d, 255) } else { rgb(134 + d, 96 + d, 67 + d, 255) }
        }
        238 => { // mycelium side: dirt with purple wash
            let d = jitter(n, 14);
            if (x + y) % 5 == 0 { rgb(118 + d, 100 + d, 130 + d, 255) } else { rgb(134 + d, 96 + d, 67 + d, 255) }
        }
        239 => { // podzol top: rooty brown
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 16) + jitter(n, 8);
            if cell % 4 == 0 { rgb(96 + d, 74 + d, 48 + d, 255) } else { rgb(122 + d, 96 + d, 62 + d, 255) }
        }
        240 => { // mycelium top: gray-purple
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 14) + jitter(n, 8);
            if cell % 4 == 0 { rgb(132 + d, 112 + d, 138 + d, 255) } else { rgb(112 + d, 96 + d, 118 + d, 255) }
        }
        241 => { // snowball: white ball on transparency
            let d = jitter(n, 6);
            let dx = x as i32 - 8;
            let dy = y as i32 - 8;
            if dx * dx + dy * dy <= 30 {
                rgb(248 + d, 250 + d, 252 + d, 255)
            } else {
                rgb(0, 0, 0, 0)
            }
        }
        242 => { // deepslate iron ore: dark stone + orange flecks
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(n, 10);
            if cell % 6 == 0 { rgb(216 + d, 175 + d, 145 + d, 255) } else { rgb(58 + d, 58 + d, 68 + d, 255) }
        }
        243 => { // raw iron block: tan metal with chips
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 14) + jitter(n, 6);
            if cell % 5 == 0 { rgb(150 + d, 124 + d, 108 + d, 255) } else { rgb(196 + d, 172 + d, 154 + d, 255) }
        }
        244 => { // raw copper block: orange metal with chips
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(cell, 14) + jitter(n, 6);
            if cell % 5 == 0 { rgb(170 + d, 96 + d, 66 + d, 255) } else { rgb(205 + d, 128 + d, 86 + d, 255) }
        }
        245 => deepslate_ore_pixel(seed, tile, x, y, n, [20, 20, 20]),
        246 => deepslate_ore_pixel(seed, tile, x, y, n, [185, 105, 70]),
        247 => deepslate_ore_pixel(seed, tile, x, y, n, [250, 220, 70]),
        248 => deepslate_ore_pixel(seed, tile, x, y, n, [230, 30, 25]),
        249 => deepslate_ore_pixel(seed, tile, x, y, n, [45, 70, 195]),
        250 => deepslate_ore_pixel(seed, tile, x, y, n, [90, 225, 240]),
        251 => deepslate_ore_pixel(seed, tile, x, y, n, [45, 200, 105]),
        252 => ore_pixel(seed, tile, x, y, n, [96, 90, 78]), // infested stone: cracked speckles
        253 => deepslate_ore_pixel(seed, tile, x, y, n, [44, 44, 54]), // infested deepslate
        254 => { // dark oak planks: deep brown boards
            let d = jitter(n, 8);
            if y % 4 == 3 { rgb(52 + d, 36 + d, 22 + d, 255) } else { rgb(84 + d, 62 + d, 38 + d, 255) }
        }
        255 => { // dark oak fence: dark post on transparency
            let d = jitter(n, 8);
            if (6..=9).contains(&x) || (3..=12).contains(&x) && (7..=9).contains(&y) { rgb(84 + d, 62 + d, 38 + d, 255) } else { rgb(0, 0, 0, 0) }
        }
        256 => { // rail: steel strips + ties on transparency
            if x % 4 == 0 { rgb(96, 78, 58, 255) }
            else if x == 3 || x == 12 || y == 3 || y == 12 { rgb(190, 190, 190, 255) }
            else { rgb(0, 0, 0, 0) }
        }
        257 => { // cobweb: white wisps on transparency
            let d = jitter(n, 10);
            let diag = (x + y) % 4 == 0 || (x as i32 - y as i32).abs() % 5 == 0;
            if diag && hash_pixel(seed, tile + 7, x / 2, y / 2) % 4 != 0 { rgb(235 + d, 235 + d, 235 + d, 255) } else { rgb(0, 0, 0, 0) }
        }
        258 => { // glow lichen: dark patch, luminous green flecks
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(n, 8);
            if cell % 3 == 0 { rgb(120 + d, 220 + d, 160 + d, 255) } else { rgb(52 + d, 78 + d, 52 + d, 255) }
        }
        259 => { // pointed dripstone: tan stone, vertical streaks
            let d = jitter(n, 8) + jitter(hash_pixel(seed, tile + 100, x, 0), 10);
            if x % 4 == 0 { rgb(96 + d, 82 + d, 66 + d, 255) } else { rgb(146 + d, 128 + d, 104 + d, 255) }
        }
        260 => { // amethyst block: violet crystal tiles
            let cell = hash_pixel(seed, tile + 100, x / 4, y / 4);
            let d = jitter(cell, 16) + jitter(n, 6);
            if x % 4 == 3 || y % 4 == 3 { rgb(120 + d, 84 + d, 168 + d, 255) } else { rgb(168 + d, 124 + d, 212 + d, 255) }
        }
        261 => { // budding amethyst: block with pale sprouts
            let cell = hash_pixel(seed, tile + 100, x / 2, y / 2);
            let d = jitter(n, 8);
            if cell % 7 == 0 { rgb(216 + d, 180 + d, 240 + d, 255) } else { rgb(144 + d, 102 + d, 190 + d, 255) }
        }
        262 => { // amethyst cluster: crystal spikes on transparency
            let spike = (x >= 3 && x <= 5 && y >= 2) || (x >= 10 && x <= 12 && y >= 5) || (y >= 12 && x >= 6 && x <= 9);
            let d = jitter(n, 10);
            if spike { rgb(186 + d, 140 + d, 232 + d, 255) } else { rgb(0, 0, 0, 0) }
        }
        263 => { // small bud: tiny crystal on transparency
            let d = jitter(n, 8);
            if x >= 6 && x <= 9 && y >= 8 { rgb(186 + d, 140 + d, 232 + d, 255) } else { rgb(0, 0, 0, 0) }
        }
        264 => { // medium bud
            let d = jitter(n, 8);
            if x >= 5 && x <= 10 && y >= 5 { rgb(186 + d, 140 + d, 232 + d, 255) } else { rgb(0, 0, 0, 0) }
        }
        265 => { // large bud
            let d = jitter(n, 8);
            if x >= 4 && x <= 11 && y >= 3 { rgb(186 + d, 140 + d, 232 + d, 255) } else { rgb(0, 0, 0, 0) }
        }
        266 => { // smooth basalt: dark gray with column streaks
            let d = jitter(n, 8) + jitter(hash_pixel(seed, tile + 100, x, 0), 10);
            if x % 5 == 4 { rgb(48 + d, 48 + d, 54 + d, 255) } else { rgb(86 + d, 86 + d, 92 + d, 255) }
        }
        267 => { // chiseled sandstone: carved glyph rows
            let d = jitter(n, 8);
            if y % 5 == 2 && x % 4 == 2 { rgb(120 + d, 108 + d, 74 + d, 255) } else { rgb(196 + d, 182 + d, 134 + d, 255) }
        }
        268 => { // cut sandstone: smooth bordered face
            let d = jitter(n, 8);
            if x <= 1 || y <= 1 || x >= 14 || y >= 14 { rgb(188 + d, 174 + d, 126 + d, 255) } else { rgb(204 + d, 190 + d, 142 + d, 255) }
        }
        _ => [255, 0, 255, 255],
    }
}

/// Procedural 48-tile atlas (256x48, tiles laid out row-major in a 16x3
/// grid), deterministic for a given seed.
pub fn generate_atlas(seed: u64) -> AtlasImage {
    let mut rgba = vec![0u8; (ATLAS_W * ATLAS_H * 4) as usize];
    for tile in 0..ATLAS_TILES {
        let col = tile % 16;
        let row = tile / 16;
        for y in 0..TILE_PX {
            for x in 0..TILE_PX {
                let px = tile_pixel(seed, tile, x, y);
                let i = (((row * TILE_PX + y) * ATLAS_W + col * TILE_PX + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&px);
            }
        }
    }
    AtlasImage {
        width: ATLAS_W,
        height: ATLAS_H,
        rgba,
        aux: AuxTextures::procedural(),
    }
}

/// UVs `(u0, v0, u1, v1)` for a tile, inset by half a texel on both axes to
/// avoid bleeding. Tiles are laid out row-major in a 16x3 grid
/// (`col = tile % 16`, `row = tile / 16`); tiles 0..=21 keep UVs equivalent
/// in texel space to the old 256x32 atlas (only the v denominator grows
/// from 32 to 48). Convention: v = 0 is the top of the image.
/// Out-of-range tiles clamp to the last tile.
pub fn atlas_uv(tile: u16) -> (f32, f32, f32, f32) {
    let t = (tile as u32).min(ATLAS_TILES - 1);
    let col = (t % 16) as f32;
    let row = (t / 16) as f32;
    let tile_px = TILE_PX as f32;
    let u0 = (col * tile_px + 0.5) / ATLAS_W as f32;
    let u1 = ((col + 1.0) * tile_px - 0.5) / ATLAS_W as f32;
    let v0 = (row * tile_px + 0.5) / ATLAS_H as f32;
    let v1 = ((row + 1.0) * tile_px - 0.5) / ATLAS_H as f32;
    (u0, v0, u1, v1)
}

/// Next value of a tiny deterministic xorshift64* RNG (crack walks only).
fn crack_rng_next(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Deterministic per-pixel hash for the crack art (same avalanche shape as
/// [`hash_pixel`]).
fn crack_hash(x: u32, y: u32, salt: u32) -> u32 {
    let mut h = 0x9E37_79B9_7F4A_7C15u64
        ^ (salt as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (x as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ (y as u64).wrapping_mul(0x2545_F491_4F6C_DD1D);
    h ^= h >> 12;
    h ^= h << 25;
    let v = h.wrapping_mul(0x2545_F491_4F6C_DD1D);
    ((v >> 32) as u32) ^ (v as u32)
}

/// Procedural crack strip: `DESTROY_STAGES` tiles of `DESTROY_TILE_PX` px.
///
/// Eight radial random-walk branches grow out of the tile centre. Every
/// stage reveals a longer prefix of the same walks, so cracks visibly
/// extend as the stage rises; a one-pixel halo and sparse chips (both
/// gated by stage-independent hashes) widen the coverage with it, and the
/// alpha of every drawn pixel rises with the stage. Non-crack pixels are
/// fully transparent.
fn procedural_crack_strip() -> TexImage {
    const STEPS: usize = 28;
    const DIRS: [[i32; 2]; 8] = [
        [1, 0],
        [1, 1],
        [0, 1],
        [-1, 1],
        [-1, 0],
        [-1, -1],
        [0, -1],
        [1, -1],
    ];
    let tile = DESTROY_TILE_PX;
    let strip_w = DESTROY_STAGES * tile;
    let mut rng = 0xA0761D6478BD642Fu64;
    let mut walks: Vec<Vec<[i32; 2]>> = Vec::new();
    for branch in 0..8 {
        let mut pos = [
            8 + ((crack_rng_next(&mut rng) % 3) as i32 - 1),
            8 + ((crack_rng_next(&mut rng) % 3) as i32 - 1),
        ];
        let mut dir = DIRS[branch];
        let mut walk = Vec::with_capacity(STEPS);
        for _ in 0..STEPS {
            walk.push(pos);
            if crack_rng_next(&mut rng) % 3 == 0 {
                if crack_rng_next(&mut rng) % 2 == 0 {
                    dir[0] = (dir[0] + ((crack_rng_next(&mut rng) % 3) as i32 - 1)).clamp(-1, 1);
                } else {
                    dir[1] = (dir[1] + ((crack_rng_next(&mut rng) % 3) as i32 - 1)).clamp(-1, 1);
                }
                if dir == [0, 0] {
                    dir = DIRS[branch];
                }
            }
            pos[0] += dir[0];
            pos[1] += dir[1];
            if pos[0] < 0 {
                pos[0] = 0;
                dir[0] = 1;
            } else if pos[0] > 15 {
                pos[0] = 15;
                dir[0] = -1;
            }
            if pos[1] < 0 {
                pos[1] = 0;
                dir[1] = 1;
            } else if pos[1] > 15 {
                pos[1] = 15;
                dir[1] = -1;
            }
        }
        walks.push(walk);
    }

    let mut rgba = vec![0u8; (strip_w * tile * 4) as usize];
    for stage in 0..DESTROY_STAGES as usize {
        // Steps revealed per branch: 3, 6, ..., 27, then capped at STEPS.
        let revealed = ((stage + 1) * 3).min(STEPS);
        let alpha_core = (130 + stage * 14).min(255) as u8;
        let alpha_halo = (55 + stage * 12) as u8;
        let alpha_chip = (35 + stage * 6) as u8;
        for y in 0..tile as i32 {
            for x in 0..tile as i32 {
                let mut core_step: Option<usize> = None;
                let mut neighbour_step: Option<usize> = None;
                for (i, p) in walks.iter().flat_map(|walk| walk.iter().enumerate()) {
                    if *p == [x, y] {
                        core_step = Some(core_step.map_or(i, |c: usize| c.min(i)));
                    }
                    if (p[0] - x).abs() <= 1 && (p[1] - y).abs() <= 1 {
                        neighbour_step = Some(neighbour_step.map_or(i, |c: usize| c.min(i)));
                    }
                }
                let h = crack_hash(x as u32, y as u32, 0xCACE);
                let px: [u8; 4] = if core_step.map_or(false, |s| s < revealed) {
                    [
                        (16 + (h % 20)) as u8,
                        (12 + (h % 16)) as u8,
                        (10 + (h % 12)) as u8,
                        alpha_core,
                    ]
                } else if neighbour_step.map_or(false, |s| s < revealed) && h % 3 != 0 {
                    [
                        (34 + (h % 16)) as u8,
                        (30 + (h % 14)) as u8,
                        (26 + (h % 12)) as u8,
                        alpha_halo,
                    ]
                } else if h % 100 < (stage as u32) * 2 {
                    [
                        (44 + (h % 14)) as u8,
                        (40 + (h % 12)) as u8,
                        (34 + (h % 10)) as u8,
                        alpha_chip,
                    ]
                } else {
                    [0, 0, 0, 0]
                };
                let idx = ((y as u32 * strip_w + stage as u32 * tile + x as u32) * 4) as usize;
                rgba[idx..idx + 4].copy_from_slice(&px);
            }
        }
    }
    TexImage::new(strip_w, tile, rgba)
}

/// Procedural disc billboard (sun/moon fallback): soft-edged circle with
/// optional darker crater cells.
fn celestial_disc(size: u32, core: [u8; 3], crater: [u8; 3], craters: &[(u32, u32, u32)]) -> TexImage {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let centre = (size as f32 - 1.0) / 2.0;
    let radius = size as f32 * 0.42;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - centre;
            let dy = y as f32 - centre;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = ((radius - dist) * 112.0).clamp(0.0, 255.0) as u8;
            if alpha == 0 {
                continue;
            }
            let mut color = core;
            for &(cx, cy, cr) in craters {
                let ddx = x as i32 - cx as i32;
                let ddy = y as i32 - cy as i32;
                if ddx * ddx + ddy * ddy <= (cr * cr) as i32 {
                    color = crater;
                }
            }
            let i = ((y * size + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[color[0], color[1], color[2], alpha]);
        }
    }
    TexImage::new(size, size, rgba)
}

/// Procedural cloud layer (fallback): chunky 4x4 hashed cells, white with
/// alpha, tiling cleanly under a Repeat sampler.
fn procedural_clouds() -> TexImage {
    const SIZE: u32 = 64;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let coarse = hash_pixel(0xC10D, 0, x / 8, y / 8) % 100;
            let fine = hash_pixel(0xC10D, 1, x / 4, y / 4) % 100;
            if coarse < 58 && fine < 78 {
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 225]);
            }
        }
    }
    TexImage::new(SIZE, SIZE, rgba)
}

impl AuxTextures {
    /// Fully procedural companion set (no pack): the same crack art the
    /// renderer used to generate, plus simple sun/moon discs and a chunky
    /// cloud layer.
    fn procedural() -> Self {
        Self {
            crack: procedural_crack_strip(),
            sun: celestial_disc(16, [255, 244, 196], [255, 244, 196], &[]),
            moon: celestial_disc(
                16,
                [226, 226, 214],
                [176, 176, 168],
                &[(5, 6, 2), (10, 5, 1), (8, 10, 2), (4, 11, 1)],
            ),
            clouds: procedural_clouds(),
        }
    }
}

/// Top-left square crop of a pack image, resized (nearest) to
/// `target` x `target` RGBA.
fn pack_square(
    pack_textures: &std::collections::HashMap<String, DynamicImage>,
    key: &str,
    target: u32,
) -> Option<TexImage> {
    let image = pack_textures.get(key)?;
    let side = image.width().min(image.height());
    if side == 0 {
        return None;
    }
    let rgba = image
        .crop_imm(0, 0, side, side)
        .resize_exact(target, target, FilterType::Nearest)
        .to_rgba8();
    Some(TexImage::new(target, target, rgba.into_raw()))
}

/// Pack image kept at its native size as RGBA.
fn pack_native(
    pack_textures: &std::collections::HashMap<String, DynamicImage>,
    key: &str,
) -> Option<TexImage> {
    let image = pack_textures.get(key)?;
    let rgba = image.to_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return None;
    }
    Some(TexImage::new(rgba.width(), rgba.height(), rgba.into_raw()))
}

/// Sun/moon pack art is a fully opaque black-background image (verified
/// 26.4: 32x32, black corners): ramp alpha in with luminance so the black
/// surround becomes transparent for alpha blending while the disc and its
/// shading stay.
fn luminance_to_alpha(mut image: TexImage) -> TexImage {
    for px in image.rgba.chunks_exact_mut(4) {
        let max = px[0].max(px[1]).max(px[2]) as u32;
        let ramp = (max * 255 / 64).min(255) as u32;
        px[3] = (px[3] as u32 * ramp / 255) as u8;
    }
    image
}

/// Pack overrides for [`AuxTextures`]: each destroy stage replaces its crack
/// column, sun/moon/clouds replace the procedural billboards. Anything the
/// pack lacks keeps the procedural fallback.
fn compose_aux(pack_textures: &std::collections::HashMap<String, DynamicImage>) -> AuxTextures {
    let mut aux = AuxTextures::procedural();
    let tile = DESTROY_TILE_PX;
    for (stage, path) in DESTROY_STAGE_PATHS.iter().enumerate() {
        let Some(image) = pack_square(pack_textures, path, tile) else {
            continue;
        };
        for y in 0..tile {
            for x in 0..tile {
                let src = ((y * tile + x) * 4) as usize;
                let dst =
                    ((y * DESTROY_STAGES * tile + stage as u32 * tile + x) * 4) as usize;
                aux.crack.rgba[dst..dst + 4].copy_from_slice(&image.rgba[src..src + 4]);
            }
        }
    }
    if let Some(sun) = pack_native(pack_textures, SUN_TEXTURE_PATH) {
        aux.sun = luminance_to_alpha(sun);
    }
    if let Some(moon) = pack_native(pack_textures, MOON_TEXTURE_PATH) {
        aux.moon = luminance_to_alpha(moon);
    }
    if let Some(clouds) = pack_native(pack_textures, CLOUDS_TEXTURE_PATH) {
        aux.clouds = clouds;
    }
    aux
}

/// Loads a user-provided `atlas.png` override: `$VOXEL_TEXTURE_DIR/atlas.png`
/// first, then `atlas.png` next to the executable. Any failure yields `None`.
/// The image is resized (nearest) to `ATLAS_W x ATLAS_H` (256x48), so an
/// old 256x32 override stretches vertically to the new 3-row atlas.
pub fn load_atlas_override() -> Option<AtlasImage> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("VOXEL_TEXTURE_DIR") {
        if !dir.is_empty() {
            candidates.push(PathBuf::from(dir).join("atlas.png"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("atlas.png"));
        }
    }
    for path in candidates {
        if let Ok(img) = image::open(&path) {
            let resized = img.resize_exact(ATLAS_W, ATLAS_H, FilterType::Nearest);
            let rgba = resized.to_rgba8().into_raw();
            return Some(AtlasImage {
                width: ATLAS_W,
                height: ATLAS_H,
                rgba,
                // An override atlas only covers the block tiles: the
                // crack/sky companions stay procedural.
                aux: AuxTextures::procedural(),
            });
        }
    }
    None
}

/// Starts from the procedural atlas and, for every tile whose `TILE_PATHS`
/// entry is present in `pack_textures`, pastes the top-left square crop of
/// the pack image resized (nearest) to 16x16 over that tile. Tile 10 (water)
/// additionally falls back to `block/water.png` when `block/water_still.png`
/// is absent, matching packs that only ship the unsuffixed name.
///
/// Pack-sourced grass/leaves tiles are biome-tinted (plains): tile 0 by
/// [`GRASS_TINT`] and tile 7 by [`FOLIAGE_TINT`], each RGB channel
/// multiplied with rounding and alpha unchanged. Tile 1 (grass side) is
/// never tinted itself: modern packs already bake the green fringe into
/// `block/grass_block_side.png` (verified 26.4: rows 0..3 are green) and
/// the grayscale `block/grass_block_side_overlay.png` is the tintable
/// layer. When both are present the overlay is grass-tinted and
/// alpha-blended over the side (vanilla's second layer), not multiplied
/// in. Pack tile 10 (water) is multiplied by
/// `crate::world::Biome::Plains.water_color()` (the biome water colormap,
/// `#3f76e4` for all current biomes), alpha unchanged. Procedural tiles
/// are never tinted.
pub fn compose_atlas(
    seed: u64,
    pack_textures: &std::collections::HashMap<String, DynamicImage>,
) -> AtlasImage {
    let mut atlas = generate_atlas(seed);
    // Grass-side overlay, prepared once (top-left square crop, resized to
    // 16x16) and only consumed for a pack-sourced tile 1 below.
    let grass_overlay = pack_textures.get(GRASS_SIDE_OVERLAY_PATH).and_then(|image| {
        let side = image.width().min(image.height());
        if side == 0 {
            return None;
        }
        Some(
            image
                .crop_imm(0, 0, side, side)
                .resize_exact(TILE_PX, TILE_PX, FilterType::Nearest)
                .to_rgba8(),
        )
    });
    for (tile, path) in TILE_PATHS.iter().enumerate() {
        let Some(key) = path else {
            continue;
        };
        let image = pack_textures.get(*key).or_else(|| {
            if tile == 10 {
                pack_textures.get("block/water.png")
            } else {
                None
            }
        });
        let Some(image) = image else {
            continue;
        };
        let side = image.width().min(image.height());
        if side == 0 {
            continue;
        }
        let cropped = image.crop_imm(0, 0, side, side);
        let resized = cropped.resize_exact(TILE_PX, TILE_PX, FilterType::Nearest);
        let rgba = resized.to_rgba8();
        let col = tile as u32 % 16;
        let row = tile as u32 / 16;
        for y in 0..TILE_PX {
            for x in 0..TILE_PX {
                let mut px = rgba.get_pixel(x, y).0;
                // Biome tint: only tiles actually replaced from the pack
                // (this branch), never procedural tiles.
                match tile {
                    0 => tint_px(&mut px, GRASS_TINT),
                    7 => tint_px(&mut px, FOLIAGE_TINT),
                    // Water colormap: pack `water_still` is multiplied by
                    // the biome water color (constant #3f76e4 today, see
                    // `Biome::water_color`); alpha kept exactly as the
                    // pack pixel's. Procedural tile 10 never reaches this
                    // branch and stays the finished blue.
                    10 => tint_px(&mut px, crate::world::Biome::Plains.water_color()),
                    _ => {}
                }
                let i = (((row * TILE_PX + y) * ATLAS_W + col * TILE_PX + x) * 4) as usize;
                atlas.rgba[i..i + 4].copy_from_slice(&px);
            }
        }
        // Grass-side overlay over the (already pasted, untinted) tile 1:
        // tinted_overlay = overlay * GRASS_TINT/255 (rounded), then the
        // standard alpha blend result = mix(side, tinted_overlay,
        // overlay_alpha/255) per channel with rounding; side alpha kept.
        // Alpha-blending (not multiplying) is what vanilla's second layer
        // does; multiplying darkened the already-green side into seams.
        if tile == 1 {
            if let Some(overlay) = &grass_overlay {
                for y in 0..TILE_PX {
                    for x in 0..TILE_PX {
                        let ov = overlay.get_pixel(x, y).0;
                        let mut tinted_ov = ov;
                        tint_px(&mut tinted_ov, GRASS_TINT);
                        let a = ov[3] as u32;
                        let i = ((y * ATLAS_W + TILE_PX + x) * 4) as usize;
                        for c in 0..3 {
                            let side_c = atlas.rgba[i + c] as u32;
                            let mixed = (side_c * (255 - a)
                                + tinted_ov[c] as u32 * a
                                + 127)
                                / 255;
                            atlas.rgba[i + c] = mixed as u8;
                        }
                    }
                }
            }
        }
    }
    // Chest faces cut from the entity sheet when a pack provides it
    // (vanilla chests are entity models; tiles 116-119 are the
    // lid-top / base-side / base-front / lid-front faces of the
    // 64x64 sheet: lid box at (0,0) 14x5x14, base at (0,19) 14x10x14,
    // BoxUV layout — front (latch) faces are the south faces).
    if let Some(sheet) = pack_textures.get("entity/chest/normal.png") {
        let regions = [
            (116u32, 14u32, 0u32, 14u32, 14u32),
            (117, 0, 33, 14, 10),
            (118, 42, 33, 14, 10),
            (119, 42, 14, 14, 5),
        ];
        for (tile, x0, y0, w, h) in regions {
            if x0 + w > sheet.width() || y0 + h > sheet.height() {
                continue;
            }
            let region = sheet
                .crop_imm(x0, y0, w, h)
                .resize_exact(TILE_PX, TILE_PX, FilterType::Nearest)
                .to_rgba8();
            let col = tile % 16;
            let row = tile / 16;
            for y in 0..TILE_PX {
                for x in 0..TILE_PX {
                    let px = region.get_pixel(x, y).0;
                    let i = (((row * TILE_PX + y) * ATLAS_W + col * TILE_PX + x) * 4) as usize;
                    atlas.rgba[i..i + 4].copy_from_slice(&px);
                }
            }
        }
    }
    // Companion art (crack strip, sun/moon/clouds) from the same pack map.
    atlas.aux = compose_aux(pack_textures);
    atlas
}

/// Startup entry point consumed by the renderer: the `atlas.png` override if
/// present, otherwise the procedural atlas composed with discovered packs,
/// filtered/ordered by `disabled`/`order` (pack `file_name`s; see
/// [`crate::resourcepack::order_and_filter_packs`]). The `atlas.png`
/// override still short-circuits with an empty map. The second element is
/// the pack-texture map the atlas was composed from (empty when the
/// `atlas.png` override short-circuits).
pub fn load_startup_atlas_and_packs_filtered(
    disabled: &[String],
    order: &[String],
) -> (AtlasImage, std::collections::HashMap<String, DynamicImage>) {
    if let Some(atlas) = load_atlas_override() {
        return (atlas, std::collections::HashMap::new());
    }
    let packs = crate::resourcepack::order_and_filter_packs(
        crate::resourcepack::discover_resourcepacks(),
        disabled,
        order,
    );
    eprintln!(
        "resource packs discovered ({}): {}",
        packs.len(),
        packs
            .iter()
            .map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ")
    );
    for pack in &packs {
        if let Some(description) = crate::resourcepack::read_pack_description(pack) {
            eprintln!("resource pack {}: {description}", pack.display());
        }
    }
    let pack_textures = crate::resourcepack::load_pack_textures(&packs);
    let atlas = compose_atlas(crate::world::DEFAULT_SEED, &pack_textures);
    (atlas, pack_textures)
}

/// Startup entry point consumed by the renderer: the `atlas.png` override if
/// present, otherwise the procedural atlas composed with discovered packs.
/// The second element is the discovered pack-texture map the atlas was
/// composed from (empty when the `atlas.png` override short-circuits).
/// Delegates to [`load_startup_atlas_and_packs_filtered`] with empty
/// disabled/order lists (current behaviour preserved).
pub fn load_startup_atlas_and_packs(
) -> (AtlasImage, std::collections::HashMap<String, DynamicImage>) {
    load_startup_atlas_and_packs_filtered(&[], &[])
}

/// Startup entry point consumed by the renderer: the `atlas.png` override if
/// present, otherwise the procedural atlas composed with discovered packs.
pub fn load_startup_atlas() -> AtlasImage {
    load_startup_atlas_and_packs_filtered(&[], &[]).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("voxel-texture-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tile_pixel(atlas: &AtlasImage, tile: u32, x: u32, y: u32) -> [u8; 4] {
        let col = tile % 16;
        let row = tile / 16;
        let px = col * TILE_PX + x;
        let py = row * TILE_PX + y;
        let i = ((py * atlas.width + px) * 4) as usize;
        [
            atlas.rgba[i],
            atlas.rgba[i + 1],
            atlas.rgba[i + 2],
            atlas.rgba[i + 3],
        ]
    }

    #[test]
    fn generated_atlas_has_expected_dimensions() {
        let atlas = generate_atlas(1337);
        assert_eq!(atlas.width, 256);
        assert_eq!(atlas.height, 2048);
        assert_eq!(atlas.width, ATLAS_W);
        assert_eq!(atlas.height, ATLAS_H);
        assert_eq!(ATLAS_TILES, 2048);
        assert_eq!(ATLAS_H, 2048);
        assert_eq!(ATLAS_W, 256);
        assert_eq!(TILE_PX, 16);
        assert_eq!(atlas.rgba.len(), 256 * 2048 * 4);
    }

    #[test]
    fn generated_atlas_is_deterministic() {
        let a = generate_atlas(1337);
        let b = generate_atlas(1337);
        assert_eq!(a.rgba, b.rgba);
        let c = generate_atlas(42);
        assert_ne!(a.rgba, c.rgba, "different seeds should vary the grain");
    }

    #[test]
    fn water_alpha_below_opaque_and_stone_fully_opaque() {
        let atlas = generate_atlas(1337);
        for y in 0..16 {
            for x in 0..16 {
                let water = tile_pixel(&atlas, 10, x, y);
                assert!(water[3] < 255, "water pixel alpha {} must be < 255", water[3]);
                assert_eq!(water[3], 180, "water alpha is 180 on every pixel");
                let stone = tile_pixel(&atlas, 3, x, y);
                assert_eq!(stone[3], 255, "stone pixel alpha must be 255");
                let leaves = tile_pixel(&atlas, 7, x, y);
                assert_eq!(leaves[3], 255, "leaves are opaque (full alpha)");
            }
        }
    }

    #[test]
    fn atlas_uv_within_unit_range_with_half_texel_inset() {
        let (u0, v0, u1, v1) = atlas_uv(1);
        assert!((0.0..=1.0).contains(&u0));
        assert!((0.0..=1.0).contains(&v0));
        assert!((0.0..=1.0).contains(&u1));
        assert!((0.0..=1.0).contains(&v1));
        assert!(u1 > u0);
        assert!(v1 > v0);
        // Half-texel inset: tile 1 spans x in [16, 32) of a 256-wide atlas.
        assert!((u0 - 16.5 / 256.0).abs() < 1e-6, "u0={u0}");
        assert!((u1 - 31.5 / 256.0).abs() < 1e-6, "u1={u1}");
        assert!((v0 - 0.5 / ATLAS_H as f32).abs() < 1e-6, "v0={v0}");
        assert!((v1 - 15.5 / ATLAS_H as f32).abs() < 1e-6, "v1={v1}");
        let (last_u0, _, last_u1, _) = atlas_uv(47);
        assert!(last_u0 < 1.0 && last_u1 <= 1.0 && last_u1 > last_u0);
    }

    #[test]
    fn atlas_uv_first_row_tiles_0_to_12_equivalent() {
        // Tiles 0..=12 stay in row 0: same u spans as the old 256x16 atlas,
        // v spans the top third of the 256x48 atlas (half-texel inset).
        // Texel-space equivalence: v0*48 == 0.5, v1*48 == 15.5 as before.
        for tile in 0..=12u16 {
            let (u0, v0, u1, v1) = atlas_uv(tile);
            let t = tile as f32;
            assert!((u0 - (t * 16.0 + 0.5) / 256.0).abs() < 1e-6, "tile {tile} u0={u0}");
            assert!((u1 - ((t + 1.0) * 16.0 - 0.5) / 256.0).abs() < 1e-6, "tile {tile} u1={u1}");
            assert!((v0 - 0.5 / ATLAS_H as f32).abs() < 1e-6, "tile {tile} v0={v0}");
            assert!((v1 - 15.5 / ATLAS_H as f32).abs() < 1e-6, "tile {tile} v1={v1}");
            assert!(v1 < 16.0 / ATLAS_H as f32, "tile {tile} must be in row 0");
        }
    }

    #[test]
    fn atlas_uv_row_major_second_row() {
        let (u0_16, v0_16, u1_16, v1_16) = atlas_uv(16);
        assert!(v0_16 >= 16.0 / ATLAS_H as f32, "tile 16 must fall in row 1, v0={v0_16}");
        assert!(v1_16 < 32.0 / ATLAS_H as f32, "tile 16 must stay in row 1, v1={v1_16}");
        assert!((v0_16 - 16.5 / ATLAS_H as f32).abs() < 1e-6, "v0_16={v0_16}");
        assert!((v1_16 - 31.5 / ATLAS_H as f32).abs() < 1e-6, "v1_16={v1_16}");
        assert!((u0_16 - 0.5 / 256.0).abs() < 1e-6, "u0_16={u0_16}");
        assert!((u1_16 - 15.5 / 256.0).abs() < 1e-6, "u1_16={u1_16}");
        let (u0_17, v0_17, u1_17, v1_17) = atlas_uv(17);
        assert!(u0_17 > u0_16 && u1_17 > u1_16, "tile 17 u must exceed tile 16 u");
        assert_eq!(v0_17, v0_16);
        assert_eq!(v1_17, v1_16);
    }

    #[test]
    fn atlas_uv_third_row_and_tile0_texel_equivalence() {
        // Tile 32 is the first tile of row 2 in the 16x3 grid.
        let (u0, v0, u1, v1) = atlas_uv(32);
        assert!(v0 >= 32.0 / ATLAS_H as f32, "tile 32 must fall in row 2, v0={v0}");
        assert!((u0 - 0.5 / 256.0).abs() < 1e-6, "u0={u0}");
        assert!((u1 - 15.5 / 256.0).abs() < 1e-6, "u1={u1}");
        assert!((v0 - 32.5 / ATLAS_H as f32).abs() < 1e-6, "v0={v0}");
        assert!((v1 - 47.5 / ATLAS_H as f32).abs() < 1e-6, "v1={v1}");
        // Tile 0 keeps the same texel-space spans as the old 256x32 atlas:
        // u in [0.5, 15.5] texels, v in [0.5, 15.5] texels (denominator now 48).
        let (u0, v0, u1, v1) = atlas_uv(0);
        assert!((u0 * 256.0 - 0.5).abs() < 1e-4, "tile0 u0 texel={}", u0 * 256.0);
        assert!((u1 * 256.0 - 15.5).abs() < 1e-4, "tile0 u1 texel={}", u1 * 256.0);
        assert!((v0 * ATLAS_H as f32 - 0.5).abs() < 1e-4, "tile0 v0 texel={}", v0 * ATLAS_H as f32);
        assert!((v1 * ATLAS_H as f32 - 15.5).abs() < 1e-4, "tile0 v1 texel={}", v1 * ATLAS_H as f32);
        // Out-of-range tiles clamp to the last tile.
        let last = (ATLAS_TILES - 1) as u16;
        assert_eq!(atlas_uv(ATLAS_TILES as u16), atlas_uv(last));
        assert_eq!(atlas_uv(u16::MAX), atlas_uv(last));
    }

    #[test]
    fn generated_v06_tiles_22_to_35_fully_opaque_with_semantics() {
        let atlas = generate_atlas(1337);
        for tile in 22..=35u32 {
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        tile_pixel(&atlas, tile, x, y)[3],
                        255,
                        "v0.6 tile {tile} pixel ({x},{y}) must be opaque"
                    );
                }
            }
        }
        // Snow (23) is bright white on every pixel.
        for y in 0..16 {
            for x in 0..16 {
                let p = tile_pixel(&atlas, 23, x, y);
                assert!(p[0] >= 200 && p[1] >= 200 && p[2] >= 200, "snow px {p:?}");
            }
        }
        // Deepslate (27) is dark gray on every pixel.
        for y in 0..16 {
            for x in 0..16 {
                let p = tile_pixel(&atlas, 27, x, y);
                assert!(p[0] <= 150 && p[1] <= 150 && p[2] <= 150, "deepslate px {p:?}");
            }
        }
        // Snowy-grass side (24): white snow cap over dirt (bottom rows warm/brown).
        let cap = tile_pixel(&atlas, 24, 8, 0);
        assert!(cap[0] >= 200 && cap[1] >= 200, "snowy side cap {cap:?}");
        let base = tile_pixel(&atlas, 24, 8, 15);
        assert!(base[0] > base[2], "snowy side base must be dirt-like: {base:?}");
        // Cactus side (25) and top (26): green-dominant pixels exist.
        for tile in [25u32, 26] {
            let mut green = false;
            for y in 0..16 {
                for x in 0..16 {
                    let p = tile_pixel(&atlas, tile, x, y);
                    if p[1] > p[0] && p[1] > p[2] {
                        green = true;
                    }
                }
            }
            assert!(green, "cactus tile {tile} must have green-dominant pixels");
        }
        // Sandstone (22): warm light tan (r >= g >= b on average).
        let mut sum = [0u32; 3];
        for y in 0..16 {
            for x in 0..16 {
                let p = tile_pixel(&atlas, 22, x, y);
                for c in 0..3 {
                    sum[c] += p[c] as u32;
                }
            }
        }
        assert!(sum[0] >= sum[1] && sum[1] >= sum[2], "sandstone warm order {sum:?}");
        // Ores (28..=35) on stone: colorful speckles for most, dark for coal.
        for tile in 29..=35u32 {
            let mut colorful = false;
            for y in 0..16 {
                for x in 0..16 {
                    let p = tile_pixel(&atlas, tile, x, y);
                    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
                    if (r - g).abs() > 30 || (g - b).abs() > 30 || (r - b).abs() > 30 {
                        colorful = true;
                    }
                }
            }
            assert!(colorful, "ore tile {tile} must have non-gray speckles");
        }
        let mut dark = false;
        for y in 0..16 {
            for x in 0..16 {
                let p = tile_pixel(&atlas, 28, x, y);
                if p[0] < 70 && p[1] < 70 && p[2] < 70 {
                    dark = true;
                }
            }
        }
        assert!(dark, "coal ore tile 28 must have dark speckles");
    }

    #[test]
    fn generated_new_tiles_have_opaque_pixels_and_item_corners_transparent() {
        let atlas = generate_atlas(1337);
        for tile in 13..=21u32 {
            let mut any_opaque = false;
            for y in 0..16 {
                for x in 0..16 {
                    if tile_pixel(&atlas, tile, x, y)[3] == 255 {
                        any_opaque = true;
                    }
                }
            }
            assert!(any_opaque, "tile {tile} must have at least one opaque pixel");
        }
        // Item tiles: transparent background, corners included.
        for tile in [13u32, 14, 15, 19, 20, 21] {
            for (x, y) in [(0, 0), (15, 0), (0, 15), (15, 15)] {
                assert_eq!(
                    tile_pixel(&atlas, tile, x, y)[3],
                    0,
                    "item tile {tile} corner ({x},{y}) must be transparent"
                );
            }
        }
        // Crafting table tiles are solid blocks: fully opaque.
        for tile in [16u32, 17, 18] {
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        tile_pixel(&atlas, tile, x, y)[3],
                        255,
                        "crafting tile {tile} pixel ({x},{y}) must be opaque"
                    );
                }
            }
        }
    }

    #[test]
    fn generated_ore_item_tiles_36_to_43_transparent_corners_not_magenta() {
        let atlas = generate_atlas(1337);
        for tile in 36..=43u32 {
            let mut opaque = 0u32;
            for y in 0..16 {
                for x in 0..16 {
                    let p = tile_pixel(&atlas, tile, x, y);
                    if p[3] == 255 {
                        opaque += 1;
                    }
                    assert!(
                        !(p[0] == 255 && p[1] == 0 && p[2] == 255),
                        "ore item tile {tile} pixel ({x},{y}) is magenta filler: {p:?}"
                    );
                    assert_ne!(p, [255, 0, 255, 255], "ore item tile {tile} magenta");
                }
            }
            assert!(
                opaque >= 10,
                "ore item tile {tile} must have opaque pixels, got {opaque}"
            );
            for (x, y) in [(0, 0), (15, 0), (0, 15), (15, 15)] {
                assert_eq!(
                    tile_pixel(&atlas, tile, x, y)[3],
                    0,
                    "ore item tile {tile} corner ({x},{y}) must be transparent"
                );
            }
        }
    }

    #[test]
    fn compose_atlas_ore_item_pack_texture_lands_at_tile36() {
        // Pack path wiring: item/coal.png must land on tile 36 (coal icon).
        let mut map = std::collections::HashMap::new();
        map.insert(
            "item/coal.png".to_string(),
            solid_image(16, 16, [12, 34, 56, 255]),
        );
        let atlas = compose_atlas(1337, &map);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&atlas, 36, x, y),
                    [12, 34, 56, 255],
                    "packed coal icon must land at tile 36 pixel ({x},{y})"
                );
            }
        }
        // Neighbour tile 37 (raw iron) stays procedural without a pack entry.
        let procedural = generate_atlas(1337);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&atlas, 37, x, y),
                    tile_pixel(&procedural, 37, x, y),
                    "tile 37 must stay procedural"
                );
            }
        }
    }

    #[test]
    fn tile_paths_match_block_registry_tiles() {
        assert_eq!(TILE_PATHS[0], Some("block/grass_block_top.png"));
        let expected = [
            Some("block/grass_block_top.png"),
            Some("block/grass_block_side.png"),
            Some("block/dirt.png"),
            Some("block/stone.png"),
            Some("block/oak_planks.png"),
            Some("block/oak_log.png"),
            Some("block/oak_log_top.png"),
            Some("block/oak_leaves.png"),
            Some("block/sand.png"),
            Some("block/glass.png"),
            Some("block/water_still.png"),
            Some("block/bedrock.png"),
            Some("block/cobblestone.png"),
            Some("item/stick.png"),
            Some("item/wooden_pickaxe.png"),
            Some("item/stone_pickaxe.png"),
            Some("block/crafting_table_top.png"),
            Some("block/crafting_table_side.png"),
            Some("block/crafting_table_front.png"),
            Some("item/wooden_axe.png"),
            Some("item/stone_axe.png"),
            Some("item/apple.png"),
            Some("block/sandstone.png"),
            Some("block/snow.png"),
            Some("block/grass_block_snow.png"),
            Some("block/cactus_side.png"),
            Some("block/cactus_top.png"),
            Some("block/deepslate.png"),
            Some("block/coal_ore.png"),
            Some("block/iron_ore.png"),
            Some("block/copper_ore.png"),
            Some("block/gold_ore.png"),
            Some("block/redstone_ore.png"),
            Some("block/lapis_ore.png"),
            Some("block/diamond_ore.png"),
            Some("block/emerald_ore.png"),
            Some("item/coal.png"),
            Some("item/raw_iron.png"),
            Some("item/raw_copper.png"),
            Some("item/raw_gold.png"),
            Some("item/redstone.png"),
            Some("item/lapis_lazuli.png"),
            Some("item/diamond.png"),
            Some("item/emerald.png"),
            Some("block/deepslate_top.png"),
            Some("block/sandstone_top.png"),
            Some("block/sandstone_bottom.png"),
            Some("block/cactus_bottom.png"),
            Some("block/stone_bricks.png"),
            Some("block/pumpkin_side.png"),
            Some("block/pumpkin_top.png"),
            Some("block/melon_side.png"),
            Some("block/melon_top.png"),
            Some("block/bookshelf.png"),
            Some("block/hay_block_side.png"),
            Some("block/hay_block_top.png"),
            Some("block/terracotta.png"),
            Some("block/white_wool.png"),
            Some("block/red_wool.png"),
            Some("block/glowstone.png"),
            Some("block/quartz_block_side.png"),
            Some("block/quartz_block_top.png"),
            Some("block/quartz_block_bottom.png"),
            Some("block/purpur_block.png"),
            Some("block/end_stone.png"),
            Some("block/obsidian.png"),
            Some("block/netherrack.png"),
            Some("block/soul_sand.png"),
            Some("block/gravel.png"),
            Some("block/clay.png"),
            Some("block/tnt_side.png"),
            Some("block/tnt_top.png"),
            Some("block/tnt_bottom.png"),
            Some("block/birch_log.png"),
            Some("block/birch_log_top.png"),
            Some("block/birch_planks.png"),
            Some("block/spruce_log.png"),
            Some("block/spruce_log_top.png"),
            Some("block/spruce_planks.png"),
            Some("block/ice.png"),
            Some("item/wooden_sword.png"),
            Some("item/stone_sword.png"),
            Some("item/rotten_flesh.png"),
            Some("item/bone.png"),
            Some("item/arrow.png"),
            Some("item/bow.png"),
            Some("item/string.png"),
            Some("item/gunpowder.png"),
            Some("item/leather.png"),
            Some("item/feather.png"),
            Some("item/porkchop.png"),
            Some("item/beef.png"),
            Some("item/chicken.png"),
            Some("item/mutton.png"),
            Some("block/furnace_side.png"),
            Some("block/furnace_top.png"),
            Some("block/furnace_front.png"),
            Some("block/furnace_front_on.png"),
            Some("item/iron_ingot.png"),
            Some("item/iron_pickaxe.png"),
            Some("item/iron_axe.png"),
            Some("item/iron_sword.png"),
            Some("item/cooked_porkchop.png"),
            Some("item/cooked_beef.png"),
            Some("item/cooked_chicken.png"),
            Some("item/cooked_mutton.png"),
            Some("item/copper_ingot.png"),
            Some("item/gold_ingot.png"),
            Some("item/charcoal.png"),
            Some("block/oak_door_bottom.png"),
            Some("block/oak_door_top.png"),
            Some("item/honeycomb.png"),
            Some("block/piston_side.png"),
            Some("block/piston_front.png"),
            Some("block/piston_top.png"),
            Some("item/slime_ball.png"),
            Some("block/chest_top.png"),
            Some("block/chest_side.png"),
            Some("block/chest_front.png"),
            Some("block/chest_lid_front.png"),
            Some("block/redstone_lamp.png"),
            Some("block/redstone_lamp_on.png"),
            Some("block/comparator.png"),
            Some("block/comparator_on.png"),
            Some("item/quartz.png"),
            Some("block/redstone_dust.png"),
            Some("block/redstone_torch.png"),
            Some("block/redstone_torch_off.png"),
            Some("block/spruce_door_bottom.png"),
            Some("block/spruce_door_top.png"),
            Some("block/birch_door_bottom.png"),
            Some("block/birch_door_top.png"),
            Some("block/oak_trapdoor.png"),
            Some("block/spruce_trapdoor.png"),
            Some("block/birch_trapdoor.png"),
            Some("block/candle.png"),
            Some("block/candle_lit.png"),
            Some("block/white_candle.png"),
            Some("block/white_candle_lit.png"),
            Some("block/orange_candle.png"),
            Some("block/orange_candle_lit.png"),
            Some("block/lever.png"),
            Some("block/smooth_stone.png"),
            Some("block/repeater.png"),
            Some("block/repeater_on.png"),
            Some("block/piston_bottom.png"),
            Some("block/piston_top_sticky.png"),
                                    Some("block/piston_inner.png"),
            Some("block/barrel_side.png"),
            Some("block/barrel_top.png"),
            Some("block/barrel_bottom.png"),
            Some("item/flint.png"),
            Some("item/tripwire_hook.png"),
            Some("item/ender_pearl.png"),
            Some("item/blaze_rod.png"),
            Some("item/ghast_tear.png"),
            Some("item/phantom_membrane.png"),
            Some("item/spider_eye.png"),
            Some("item/prismarine_shard.png"),
            Some("item/pig_spawn_egg.png"),
            Some("item/cow_spawn_egg.png"),
            Some("item/sheep_spawn_egg.png"),
            Some("item/chicken_spawn_egg.png"),
            Some("item/zombie_spawn_egg.png"),
            Some("item/skeleton_spawn_egg.png"),
            Some("item/creeper_spawn_egg.png"),
            Some("item/spider_spawn_egg.png"),
            Some("item/husk_spawn_egg.png"),
            Some("item/drowned_spawn_egg.png"),
            Some("item/stray_spawn_egg.png"),
            Some("item/bogged_spawn_egg.png"),
            Some("item/wither_skeleton_spawn_egg.png"),
            Some("item/cave_spider_spawn_egg.png"),
            Some("item/enderman_spawn_egg.png"),
            Some("item/witch_spawn_egg.png"),
            Some("item/pillager_spawn_egg.png"),
            Some("item/vindicator_spawn_egg.png"),
            Some("item/evoker_spawn_egg.png"),
            Some("item/slime_spawn_egg.png"),
            Some("item/magma_cube_spawn_egg.png"),
            Some("item/phantom_spawn_egg.png"),
            Some("item/warden_spawn_egg.png"),
            Some("block/sculk.png"),
            Some("block/moss_block.png"),
            Some("block/dripstone_block.png"),
            Some("item/diamond_pickaxe.png"),
            Some("item/diamond_axe.png"),
            Some("item/diamond_sword.png"),
            Some("item/flint_and_steel.png"),
            Some("block/fire_0.png"),
            None,
            None,
            Some("block/jungle_log.png"),
            Some("block/jungle_log_top.png"),
            Some("block/jungle_planks.png"),
            Some("block/granite.png"),
            Some("block/diorite.png"),
            Some("block/andesite.png"),
            Some("block/polished_granite.png"),
            Some("block/polished_diorite.png"),
            Some("block/polished_andesite.png"),
            Some("block/tuff.png"),
            Some("block/calcite.png"),
            Some("block/red_sand.png"),
            Some("block/red_sandstone.png"),
            Some("block/cobbled_deepslate.png"),
            Some("block/polished_deepslate.png"),
            Some("block/deepslate_bricks.png"),
            Some("block/deepslate_tiles.png"),
            Some("block/smooth_stone.png"),
            Some("item/golden_pickaxe.png"),
            Some("item/golden_axe.png"),
            Some("item/golden_sword.png"),
            Some("item/wooden_shovel.png"),
            Some("item/stone_shovel.png"),
            Some("item/iron_shovel.png"),
            Some("item/golden_shovel.png"),
            Some("item/diamond_shovel.png"),
            Some("item/wooden_hoe.png"),
            Some("item/stone_hoe.png"),
            Some("item/iron_hoe.png"),
            Some("item/golden_hoe.png"),
            Some("item/diamond_hoe.png"),
            Some("block/lava_still.png"),
            Some("block/snow.png"),
            Some("block/coarse_dirt.png"),
            Some("block/packed_ice.png"),
            Some("block/powder_snow.png"),
            Some("block/ice.png"),
            Some("block/terracotta.png"),
            Some("block/white_terracotta.png"),
            Some("block/orange_terracotta.png"),
            Some("block/yellow_terracotta.png"),
            Some("block/red_terracotta.png"),
            Some("block/brown_terracotta.png"),
            Some("block/light_gray_terracotta.png"),
            Some("block/mud.png"),
            Some("block/podzol_side.png"),
            Some("block/mycelium_side.png"),
            Some("block/podzol_top.png"),
            Some("block/mycelium_top.png"),
            Some("item/snowball.png"),
            Some("block/deepslate_iron_ore.png"),
            Some("block/raw_iron_block.png"),
            Some("block/raw_copper_block.png"),
            Some("block/deepslate_coal_ore.png"),
            Some("block/deepslate_copper_ore.png"),
            Some("block/deepslate_gold_ore.png"),
            Some("block/deepslate_redstone_ore.png"),
            Some("block/deepslate_lapis_ore.png"),
            Some("block/deepslate_diamond_ore.png"),
            Some("block/deepslate_emerald_ore.png"),
            Some("block/infested_stone.png"),
            Some("block/infested_deepslate.png"),
            Some("block/dark_oak_planks.png"),
            Some("block/dark_oak_fence.png"),
            Some("block/rail.png"),
            Some("block/cobweb.png"),
            Some("block/glow_lichen.png"),
            Some("block/pointed_dripstone.png"),
            Some("block/amethyst_block.png"),
            Some("block/budding_amethyst.png"),
            Some("block/amethyst_cluster.png"),
            Some("block/small_amethyst_bud.png"),
            Some("block/medium_amethyst_bud.png"),
            Some("block/large_amethyst_bud.png"),
            Some("block/smooth_basalt.png"),
            Some("block/chiseled_sandstone.png"),
            Some("block/cut_sandstone.png"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(&TILE_PATHS[..expected.len()], &expected[..]);
        // Ore item icons (tiles 36..=43) pinned individually too.
        assert_eq!(TILE_PATHS[36], Some("item/coal.png"));
        assert_eq!(TILE_PATHS[37], Some("item/raw_iron.png"));
        assert_eq!(TILE_PATHS[38], Some("item/raw_copper.png"));
        assert_eq!(TILE_PATHS[39], Some("item/raw_gold.png"));
        assert_eq!(TILE_PATHS[40], Some("item/redstone.png"));
        assert_eq!(TILE_PATHS[41], Some("item/lapis_lazuli.png"));
        assert_eq!(TILE_PATHS[42], Some("item/diamond.png"));
        assert_eq!(TILE_PATHS[43], Some("item/emerald.png"));
        // v0.8 face tiles (tiles 44..=47).
        assert_eq!(TILE_PATHS[44], Some("block/deepslate_top.png"));
        assert_eq!(TILE_PATHS[45], Some("block/sandstone_top.png"));
        assert_eq!(TILE_PATHS[46], Some("block/sandstone_bottom.png"));
        assert_eq!(TILE_PATHS[47], Some("block/cactus_bottom.png"));
    }

    #[test]
    fn generated_tiles_44_to_47_opaque_distinct_and_not_magenta() {
        let atlas = generate_atlas(1337);
        for tile in 44..=47u32 {
            for y in 0..16 {
                for x in 0..16 {
                    let p = tile_pixel(&atlas, tile, x, y);
                    assert_eq!(p[3], 255, "tile {tile} pixel ({x},{y}) must be opaque");
                    assert_ne!(p, [255, 0, 255, 255], "tile {tile} must not be magenta filler");
                }
            }
        }
        // Each new tile differs from its neighbour(s) in at least one pixel.
        for (tile, neighbour) in [(44u32, 27u32), (45, 22), (46, 22), (47, 25), (47, 26)] {
            let mut differs = false;
            for y in 0..16 {
                for x in 0..16 {
                    if tile_pixel(&atlas, tile, x, y) != tile_pixel(&atlas, neighbour, x, y) {
                        differs = true;
                    }
                }
            }
            assert!(differs, "tile {tile} must differ from neighbour {neighbour} in >=1 pixel");
        }
    }

    #[test]
    fn load_atlas_override_roundtrip_resize_and_missing_dir() {
        let _lock = env_lock();
        let tmp = TempDir::new("override");

        // Save the generated atlas (256x48) and load it back via the env override.
        let atlas = generate_atlas(1337);
        let img = image::RgbaImage::from_raw(atlas.width, atlas.height, atlas.rgba.clone())
            .expect("valid rgba image");
        img.save(tmp.path().join("atlas.png"))
            .expect("save atlas.png");
        std::env::set_var("VOXEL_TEXTURE_DIR", tmp.path());
        let loaded = load_atlas_override();
        std::env::remove_var("VOXEL_TEXTURE_DIR");
        let loaded = loaded.expect("override atlas should load");
        assert_eq!(loaded.width, 256);
        assert_eq!(loaded.height, ATLAS_H);
        assert_eq!(loaded.rgba.len() as u32, ATLAS_W * ATLAS_H * 4);
        assert_eq!(loaded.rgba, atlas.rgba);

        // A smaller atlas.png is resized (nearest) to 256x48. An old
        // 256x32 (or 256x16) override likewise stretches to 256x48 on load:
        // load_atlas_override resizes by ATLAS_W/ATLAS_H constants.
        let small_dir = tmp.path().join("small");
        std::fs::create_dir_all(&small_dir).unwrap();
        let small = image::RgbaImage::from_pixel(32, 8, image::Rgba([10, 20, 30, 255]));
        small.save(small_dir.join("atlas.png")).unwrap();
        std::env::set_var("VOXEL_TEXTURE_DIR", &small_dir);
        let resized = load_atlas_override();
        std::env::remove_var("VOXEL_TEXTURE_DIR");
        let resized = resized.expect("small override should load and resize");
        assert_eq!((resized.width, resized.height), (ATLAS_W, ATLAS_H));

        // Nonexistent override dir => None, no panic (and no exe-side atlas in tests).
        std::env::set_var(
            "VOXEL_TEXTURE_DIR",
            tmp.path().join("does-not-exist"),
        );
        let missing = load_atlas_override();
        std::env::remove_var("VOXEL_TEXTURE_DIR");
        assert!(missing.is_none(), "missing override dir must yield None");
    }

    fn solid_image(w: u32, h: u32, rgba: [u8; 4]) -> DynamicImage {
        DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(w, h, image::Rgba(rgba)))
    }

    #[test]
    fn compose_atlas_crops_square_and_resizes_to_tile() {
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/dirt.png".to_string(),
            solid_image(32, 32, [255, 0, 0, 255]),
        );
        map.insert(
            "block/stone.png".to_string(),
            solid_image(16, 64, [0, 0, 255, 255]),
        );
        let atlas = compose_atlas(1337, &map);
        assert_eq!((atlas.width, atlas.height), (ATLAS_W, ATLAS_H));
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(tile_pixel(&atlas, 2, x, y), [255, 0, 0, 255], "dirt tile");
                assert_eq!(tile_pixel(&atlas, 3, x, y), [0, 0, 255, 255], "stone tile");
            }
        }
        // Tiles without a pack texture keep the procedural pattern.
        let procedural = generate_atlas(1337);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&atlas, 4, x, y),
                    tile_pixel(&procedural, 4, x, y),
                    "planks tile must stay procedural"
                );
            }
        }
    }

    #[test]
    fn compose_atlas_water_falls_back_to_water_png() {
        // Only block/water.png present (no water_still.png): tile 10 must
        // take that image (tinted by the biome water color, alpha kept).
        // (12*63+127)/255=3, (34*118+127)/255=16, (200*228+127)/255=179.
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/water.png".to_string(),
            solid_image(16, 16, [12, 34, 200, 180]),
        );
        let atlas = compose_atlas(1337, &map);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&atlas, 10, x, y),
                    [3, 16, 179, 180],
                    "water tile must fall back to block/water.png, biome-tinted"
                );
            }
        }
    }

    #[test]
    fn compose_atlas_tints_pack_water_tile10_preserving_alpha() {
        // Synthetic gray pack water (200,200,200,180) multiplied per
        // channel by Biome::water_color() [63,118,228] via tint_channel:
        // (200*63+127)/255=49, (200*118+127)/255=93, (200*228+127)/255=179;
        // alpha is exactly the pack pixel's alpha today (180).
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/water_still.png".to_string(),
            solid_image(16, 16, [200, 200, 200, 180]),
        );
        let atlas = compose_atlas(1337, &map);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&atlas, 10, x, y),
                    [49, 93, 179, 180],
                    "pack water tile 10 must be biome-tinted, alpha preserved"
                );
            }
        }
        // Procedural tile 10 is the final color already: untouched when
        // no pack water is present (empty map == procedural atlas).
        let procedural = generate_atlas(1337);
        let plain = compose_atlas(1337, &std::collections::HashMap::new());
        assert_eq!(plain.rgba, procedural.rgba);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&plain, 10, x, y),
                    tile_pixel(&procedural, 10, x, y),
                    "procedural water tile 10 must stay untinted"
                );
            }
        }
    }

    #[test]
    fn compose_atlas_tints_pack_grass_top_and_leaves() {
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/grass_block_top.png".to_string(),
            solid_image(16, 16, [200, 200, 200, 255]),
        );
        map.insert(
            "block/oak_leaves.png".to_string(),
            solid_image(16, 16, [160, 160, 160, 255]),
        );
        let atlas = compose_atlas(1337, &map);
        // (200*tint+127)/255 per channel with GRASS_TINT / FOLIAGE_TINT.
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(tile_pixel(&atlas, 0, x, y), [114, 148, 70, 255]);
                assert_eq!(tile_pixel(&atlas, 7, x, y), [45, 114, 15, 255]);
            }
        }
        // Procedural tiles are never tinted: empty map == procedural atlas.
        let procedural = generate_atlas(1337);
        let plain = compose_atlas(1337, &std::collections::HashMap::new());
        assert_eq!(plain.rgba, procedural.rgba);
    }

    #[test]
    fn compose_atlas_keeps_pack_grass_side_untinted() {
        // The side texture is already coloured in modern packs: only the
        // grayscale overlay layer is tinted, never the side itself (a
        // double tint darkened the green fringe into seams).
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/grass_block_side.png".to_string(),
            solid_image(16, 16, [200, 200, 200, 255]),
        );
        let atlas = compose_atlas(1337, &map);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(tile_pixel(&atlas, 1, x, y), [200, 200, 200, 255]);
            }
        }
    }

    #[test]
    fn compose_atlas_composites_grass_side_overlay() {
        // Overlay: solid gray (128,128,128) fully opaque in the top half,
        // fully transparent in the bottom half.
        let mut overlay = image::RgbaImage::new(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                let a = if y < 8 { 255 } else { 0 };
                overlay.put_pixel(x, y, image::Rgba([128, 128, 128, a]));
            }
        }
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/grass_block_side.png".to_string(),
            solid_image(16, 16, [200, 200, 200, 255]),
        );
        map.insert(
            "block/grass_block_side_overlay.png".to_string(),
            DynamicImage::ImageRgba8(overlay),
        );
        let atlas = compose_atlas(1337, &map);
        for x in 0..16 {
            // Top rows: the tinted overlay (128 * GRASS_TINT / 255 with
            // rounding = (73, 95, 45)) alpha-blended over the side at
            // alpha 255 => exactly the tinted overlay colour.
            let top = tile_pixel(&atlas, 1, x, 0);
            assert_eq!(top, [73, 95, 45, 255], "overlay-blended top row");
            // Bottom rows: overlay alpha 0 there => side tile unchanged.
            assert_eq!(tile_pixel(&atlas, 1, x, 8), [200, 200, 200, 255]);
            assert_eq!(tile_pixel(&atlas, 1, x, 15), [200, 200, 200, 255]);
        }
    }

    #[test]
    fn compose_atlas_pack_crafting_table_top_lands_at_row1_tile16() {
        // Tile 16 is the first tile of atlas row 1 (crafting_table_top):
        // a pack texture for it must land entirely at tile 16's pixels.
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/crafting_table_top.png".to_string(),
            solid_image(16, 16, [10, 20, 30, 255]),
        );
        let atlas = compose_atlas(1337, &map);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(tile_pixel(&atlas, 16, x, y), [10, 20, 30, 255]);
            }
        }
        // Neighbours (row-0 last tile 15, row-1 tile 17) stay procedural.
        let procedural = generate_atlas(1337);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tile_pixel(&atlas, 15, x, y),
                    tile_pixel(&procedural, 15, x, y),
                    "tile 15 must stay procedural"
                );
                assert_eq!(
                    tile_pixel(&atlas, 17, x, y),
                    tile_pixel(&procedural, 17, x, y),
                    "tile 17 must stay procedural"
                );
            }
        }
    }

    fn tex_pixel(img: &TexImage, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
    }

    #[test]
    fn aux_crack_strip_layout_is_ten_16px_stages_that_grow() {
        let atlas = generate_atlas(1337);
        assert_eq!(atlas.aux.crack.width, DESTROY_STAGES * DESTROY_TILE_PX);
        assert_eq!(atlas.aux.crack.height, DESTROY_TILE_PX);
        assert_eq!(atlas.aux.crack.rgba.len(), (160 * 16 * 4) as usize);
        let drawn = |stage: u32| {
            let mut count = 0;
            for y in 0..DESTROY_TILE_PX {
                for x in 0..DESTROY_TILE_PX {
                    if tex_pixel(&atlas.aux.crack, stage * DESTROY_TILE_PX + x, y)[3] > 0 {
                        count += 1;
                    }
                }
            }
            count
        };
        assert!(drawn(9) > drawn(0), "later stages cover more pixels");
    }

    #[test]
    fn compose_atlas_uses_pack_destroy_stages() {
        let mut map = std::collections::HashMap::new();
        for stage in 0..10u8 {
            map.insert(
                format!("block/destroy_stage_{stage}.png"),
                solid_image(16, 16, [stage, 0, 0, 255]),
            );
        }
        let atlas = compose_atlas(1337, &map);
        for stage in 0..10u32 {
            for y in 0..16 {
                for x in 0..16 {
                    assert_eq!(
                        tex_pixel(&atlas.aux.crack, stage * 16 + x, y),
                        [stage as u8, 0, 0, 255],
                        "stage {stage}"
                    );
                }
            }
        }
    }

    #[test]
    fn compose_atlas_keeps_procedural_crack_stage_when_pack_lacks_it() {
        let mut map = std::collections::HashMap::new();
        map.insert(
            "block/destroy_stage_3.png".to_string(),
            solid_image(16, 16, [1, 2, 3, 255]),
        );
        let atlas = compose_atlas(1337, &map);
        let procedural = generate_atlas(1337);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    tex_pixel(&atlas.aux.crack, x, y),
                    tex_pixel(&procedural.aux.crack, x, y),
                    "stage 0 must stay procedural"
                );
                assert_eq!(
                    tex_pixel(&atlas.aux.crack, 3 * 16 + x, y),
                    [1, 2, 3, 255],
                    "stage 3 from the pack"
                );
                assert_eq!(
                    tex_pixel(&atlas.aux.crack, 4 * 16 + x, y),
                    tex_pixel(&procedural.aux.crack, 4 * 16 + x, y),
                    "stage 4 must stay procedural"
                );
            }
        }
    }

    #[test]
    fn compose_atlas_takes_sun_moon_clouds_from_pack() {
        let mut sun = image::RgbaImage::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                let px = if (2..6).contains(&x) && (2..6).contains(&y) {
                    image::Rgba([255, 255, 255, 255])
                } else {
                    image::Rgba([0, 0, 0, 255])
                };
                sun.put_pixel(x, y, px);
            }
        }
        let mut map = std::collections::HashMap::new();
        map.insert(SUN_TEXTURE_PATH.to_string(), DynamicImage::ImageRgba8(sun));
        map.insert(
            MOON_TEXTURE_PATH.to_string(),
            solid_image(8, 8, [120, 120, 120, 255]),
        );
        map.insert(
            CLOUDS_TEXTURE_PATH.to_string(),
            solid_image(32, 16, [255, 255, 255, 100]),
        );
        let atlas = compose_atlas(1337, &map);
        assert_eq!((atlas.aux.sun.width, atlas.aux.sun.height), (8, 8));
        assert_eq!(
            tex_pixel(&atlas.aux.sun, 0, 0)[3],
            0,
            "opaque black surround must clear to transparent"
        );
        assert_eq!(tex_pixel(&atlas.aux.sun, 3, 3)[3], 255, "disc stays opaque");
        assert_eq!((atlas.aux.moon.width, atlas.aux.moon.height), (8, 8));
        assert_eq!(tex_pixel(&atlas.aux.moon, 0, 0), [120, 120, 120, 255]);
        assert_eq!((atlas.aux.clouds.width, atlas.aux.clouds.height), (32, 16));
        assert_eq!(tex_pixel(&atlas.aux.clouds, 5, 5), [255, 255, 255, 100]);
    }

    #[test]
    fn compose_atlas_without_pack_keeps_procedural_aux() {
        let plain = compose_atlas(1337, &std::collections::HashMap::new());
        let procedural = generate_atlas(1337);
        assert_eq!(plain.aux.crack, procedural.aux.crack);
        assert_eq!(plain.aux.sun, procedural.aux.sun);
        assert_eq!(plain.aux.moon, procedural.aux.moon);
        assert_eq!(plain.aux.clouds, procedural.aux.clouds);
    }

    #[test]
    fn aux_procedural_sky_art_is_deterministic_with_visible_pixels() {
        let a = AuxTextures::procedural();
        let b = AuxTextures::procedural();
        assert_eq!(a.crack, b.crack);
        assert_eq!(a.sun, b.sun);
        assert_eq!(a.moon, b.moon);
        assert_eq!(a.clouds, b.clouds);
        for img in [&a.sun, &a.moon, &a.clouds] {
            assert!(
                img.rgba.chunks_exact(4).any(|px| px[3] > 0),
                "procedural art must not be empty"
            );
        }
    }

    #[test]
    fn aux_texture_keys_cover_destroy_stages_and_sky() {
        assert_eq!(AUX_TEXTURE_KEYS.len(), 13);
        assert!(AUX_TEXTURE_KEYS.contains(&SUN_TEXTURE_PATH));
        assert!(AUX_TEXTURE_KEYS.contains(&MOON_TEXTURE_PATH));
        assert!(AUX_TEXTURE_KEYS.contains(&CLOUDS_TEXTURE_PATH));
        for path in DESTROY_STAGE_PATHS {
            assert!(AUX_TEXTURE_KEYS.contains(&path));
        }
    }

    #[test]
    fn load_startup_atlas_returns_full_atlas() {
        let _lock = env_lock();
        std::env::remove_var("VOXEL_TEXTURE_DIR");
        let atlas = load_startup_atlas();
        assert_eq!((atlas.width, atlas.height), (ATLAS_W, ATLAS_H));
        assert_eq!(atlas.rgba.len() as u32, ATLAS_W * ATLAS_H * 4);
    }
}
