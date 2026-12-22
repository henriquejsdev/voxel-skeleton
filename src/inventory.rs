//! Inventory model: 36 slots (9 hotbar + 27 backpack), pure logic, no I/O.

use crate::block::{Block, Face};
use crate::entity::EntityKind;

pub const MAX_STACK: u8 = 64;
pub const HOTBAR_SLOTS: usize = 9;
pub const INV_SLOTS: usize = 36;
/// Slots in a single chest (vanilla `ChestMenu` with 3 rows × 9).
pub const CHEST_SLOTS: usize = 27;

/// Anything that can sit in a slot: a block, or one of the non-block items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Block(Block),
    Stick,
    WoodenPickaxe,
    StonePickaxe,
    WoodenAxe,
    StoneAxe,
    Apple,
    Coal,
    RawIron,
    RawCopper,
    RawGold,
    Redstone,
    Lapis,
    Diamond,
    Emerald,
    // v0.16 combat/food/drops batch.
    WoodenSword,
    StoneSword,
    Bow,
    Arrow,
    RottenFlesh,
    Bone,
    StringItem,
    Gunpowder,
    Leather,
    Feather,
    RawPorkchop,
    RawBeef,
    RawChicken,
    RawMutton,
    // v0.19 furnace/iron batch.
    IronIngot,
    CopperIngot,
    GoldIngot,
    Charcoal,
    IronPickaxe,
    IronAxe,
    IronSword,
    // beta.5.4 diamond tier + flint and steel (tiles 185-188).
    DiamondPickaxe,
    DiamondAxe,
    DiamondSword,
    FlintAndSteel,
    WoodenShovel,
    WoodenHoe,
    StoneShovel,
    StoneHoe,
    IronShovel,
    IronHoe,
    GoldenShovel,
    GoldenHoe,
    DiamondShovel,
    DiamondHoe,
    GoldenPickaxe,
    GoldenAxe,
    GoldenSword,
    CookedPorkchop,
    CookedBeef,
    CookedChicken,
    CookedMutton,
    Honeycomb,
    SlimeBall,
    // v0.35.2 (comparator recipe; quartz ore arrives with the Nether).
    Quartz,
    // v0.35.5 (arrow recipe; gravel drops it ~10%, see main break path).
    Flint,
    // v0.35.7 (trapped chest recipe).
    TripWireHook,
    // v1.0.0-alpha.1 hostile-mob drops (tiles 153-158).
    EnderPearl,
    Snowball,
    BlazeRod,
    GhastTear,
    PhantomMembrane,
    SpiderEye,
    PrismarineShard,
    // v1.0.0-alpha.2 spawn eggs (tiles 159+): right-click spawns the mob.
    SpawnEgg(EntityKind),
}

/// Every species with a spawn egg, in atlas-tile order (tile = 159 + index).
pub const SPAWN_EGG_KINDS: [EntityKind; 36] = [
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

/// Atlas tile of a spawn egg (tiles 159.. in `SPAWN_EGG_KINDS` order).
pub fn spawn_egg_tile(kind: EntityKind) -> u16 {
    let idx = SPAWN_EGG_KINDS.iter().position(|k| *k == kind).unwrap_or(0);
    159 + idx as u16
}

fn spawn_egg_canonical_name(kind: EntityKind) -> &'static str {
    use EntityKind::*;
    match kind {
        Pig => "minecraft:pig_spawn_egg",
        Cow => "minecraft:cow_spawn_egg",
        Sheep => "minecraft:sheep_spawn_egg",
        Chicken => "minecraft:chicken_spawn_egg",
        Zombie => "minecraft:zombie_spawn_egg",
        Skeleton => "minecraft:skeleton_spawn_egg",
        Creeper => "minecraft:creeper_spawn_egg",
        Spider => "minecraft:spider_spawn_egg",
        Husk => "minecraft:husk_spawn_egg",
        Drowned => "minecraft:drowned_spawn_egg",
        Stray => "minecraft:stray_spawn_egg",
        Bogged => "minecraft:bogged_spawn_egg",
        WitherSkeleton => "minecraft:wither_skeleton_spawn_egg",
        CaveSpider => "minecraft:cave_spider_spawn_egg",
        Enderman => "minecraft:enderman_spawn_egg",
        Witch => "minecraft:witch_spawn_egg",
        Pillager => "minecraft:pillager_spawn_egg",
        Vindicator => "minecraft:vindicator_spawn_egg",
        Evoker => "minecraft:evoker_spawn_egg",
        Slime => "minecraft:slime_spawn_egg",
        MagmaCube => "minecraft:magma_cube_spawn_egg",
        Phantom => "minecraft:phantom_spawn_egg",
        Warden => "minecraft:warden_spawn_egg",
        Wolf => "minecraft:wolf_spawn_egg",
        Villager => "minecraft:villager_spawn_egg",
        IronGolem => "minecraft:iron_golem_spawn_egg",
        Fox => "minecraft:fox_spawn_egg",
        Rabbit => "minecraft:rabbit_spawn_egg",
        Bat => "minecraft:bat_spawn_egg",
        Bee => "minecraft:bee_spawn_egg",
        Squid => "minecraft:squid_spawn_egg",
        PolarBear => "minecraft:polar_bear_spawn_egg",
        Goat => "minecraft:goat_spawn_egg",
        Parrot => "minecraft:parrot_spawn_egg",
        Turtle => "minecraft:turtle_spawn_egg",
        Dolphin => "minecraft:dolphin_spawn_egg",
        PlayerWide => "minecraft:player_spawn_egg",
    }
}

fn spawn_egg_kind_from_base(base: &str) -> Option<EntityKind> {
    use EntityKind::*;
    Some(match base {
        "pig" => Pig,
        "cow" => Cow,
        "sheep" => Sheep,
        "chicken" => Chicken,
        "zombie" => Zombie,
        "skeleton" => Skeleton,
        "creeper" => Creeper,
        "spider" => Spider,
        "husk" => Husk,
        "drowned" => Drowned,
        "stray" => Stray,
        "bogged" => Bogged,
        "wither_skeleton" => WitherSkeleton,
        "cave_spider" => CaveSpider,
        "enderman" => Enderman,
        "witch" => Witch,
        "pillager" => Pillager,
        "vindicator" => Vindicator,
        "evoker" => Evoker,
        "slime" => Slime,
        "magma_cube" => MagmaCube,
        "phantom" => Phantom,
        "warden" => Warden,
        "wolf" => Wolf,
        "villager" => Villager,
        "iron_golem" => IronGolem,
        "fox" => Fox,
        "rabbit" => Rabbit,
        "bat" => Bat,
        "bee" => Bee,
        "squid" => Squid,
        "polar_bear" => PolarBear,
        "goat" => Goat,
        "parrot" => Parrot,
        "turtle" => Turtle,
        "dolphin" => Dolphin,
        _ => return None,
    })
}

impl Item {
    pub fn canonical_name(&self) -> &'static str {
        match self {
            Item::Block(block) => block.canonical_name(),
            Item::Stick => "minecraft:stick",
            Item::WoodenPickaxe => "minecraft:wooden_pickaxe",
            Item::StonePickaxe => "minecraft:stone_pickaxe",
            Item::WoodenAxe => "minecraft:wooden_axe",
            Item::StoneAxe => "minecraft:stone_axe",
            Item::Apple => "minecraft:apple",
            Item::Coal => "minecraft:coal",
            Item::RawIron => "minecraft:raw_iron",
            Item::RawCopper => "minecraft:raw_copper",
            Item::RawGold => "minecraft:raw_gold",
            Item::Redstone => "minecraft:redstone",
            Item::Lapis => "minecraft:lapis_lazuli",
            Item::Diamond => "minecraft:diamond",
            Item::Emerald => "minecraft:emerald",
            Item::WoodenSword => "minecraft:wooden_sword",
            Item::StoneSword => "minecraft:stone_sword",
            Item::Bow => "minecraft:bow",
            Item::Arrow => "minecraft:arrow",
            Item::RottenFlesh => "minecraft:rotten_flesh",
            Item::Bone => "minecraft:bone",
            Item::StringItem => "minecraft:string",
            Item::Gunpowder => "minecraft:gunpowder",
            Item::Leather => "minecraft:leather",
            Item::Feather => "minecraft:feather",
            Item::RawPorkchop => "minecraft:porkchop",
            Item::RawBeef => "minecraft:beef",
            Item::RawChicken => "minecraft:chicken",
            Item::RawMutton => "minecraft:mutton",
            Item::IronIngot => "minecraft:iron_ingot",
            Item::CopperIngot => "minecraft:copper_ingot",
            Item::GoldIngot => "minecraft:gold_ingot",
            Item::Charcoal => "minecraft:charcoal",
            Item::IronPickaxe => "minecraft:iron_pickaxe",
            Item::DiamondPickaxe => "minecraft:diamond_pickaxe",
            Item::DiamondAxe => "minecraft:diamond_axe",
            Item::DiamondSword => "minecraft:diamond_sword",
            Item::FlintAndSteel => "minecraft:flint_and_steel",
            Item::WoodenShovel => "minecraft:wooden_shovel",
            Item::WoodenHoe => "minecraft:wooden_hoe",
            Item::StoneShovel => "minecraft:stone_shovel",
            Item::StoneHoe => "minecraft:stone_hoe",
            Item::IronShovel => "minecraft:iron_shovel",
            Item::IronHoe => "minecraft:iron_hoe",
            Item::GoldenShovel => "minecraft:golden_shovel",
            Item::GoldenHoe => "minecraft:golden_hoe",
            Item::DiamondShovel => "minecraft:diamond_shovel",
            Item::DiamondHoe => "minecraft:diamond_hoe",
            Item::GoldenPickaxe => "minecraft:golden_pickaxe",
            Item::GoldenAxe => "minecraft:golden_axe",
            Item::GoldenSword => "minecraft:golden_sword",
            Item::IronAxe => "minecraft:iron_axe",
            Item::IronSword => "minecraft:iron_sword",
            Item::CookedPorkchop => "minecraft:cooked_porkchop",
            Item::CookedBeef => "minecraft:cooked_beef",
            Item::CookedChicken => "minecraft:cooked_chicken",
            Item::CookedMutton => "minecraft:cooked_mutton",
            Item::Honeycomb => "minecraft:honeycomb",
            Item::SlimeBall => "minecraft:slime_ball",
            Item::Quartz => "minecraft:quartz",
            Item::Flint => "minecraft:flint",
            Item::TripWireHook => "minecraft:tripwire_hook",
            Item::EnderPearl => "minecraft:ender_pearl",
            Item::Snowball => "minecraft:snowball",
            Item::BlazeRod => "minecraft:blaze_rod",
            Item::GhastTear => "minecraft:ghast_tear",
            Item::PhantomMembrane => "minecraft:phantom_membrane",
            Item::SpiderEye => "minecraft:spider_eye",
            Item::PrismarineShard => "minecraft:prismarine_shard",
            Item::SpawnEgg(kind) => spawn_egg_canonical_name(*kind),
        }
    }

    /// Vanilla max stack size (beta.5.6 audit): tools, the bow and
    /// flint & steel stack to 1; ender pearls (+ snowballs/eggs when
    /// they exist) to 16; everything else 64.
    pub fn max_stack(self) -> u8 {
        if self.is_tool() || self == Item::FlintAndSteel {
            1
        } else if matches!(self, Item::EnderPearl) {
            16
        } else {
            64
        }
    }

    pub fn from_canonical_name(name: &str) -> Option<Item> {
        // Spawn eggs first: `minecraft:<mob>_spawn_egg`.
        if let Some(base) = name
            .strip_prefix("minecraft:")
            .and_then(|n| n.strip_suffix("_spawn_egg"))
        {
            if let Some(kind) = spawn_egg_kind_from_base(base) {
                return Some(Item::SpawnEgg(kind));
            }
        }
        match name {
            "minecraft:air" => Some(Item::Block(Block::Air)),
            "minecraft:grass_block" => Some(Item::Block(Block::Grass)),
            "minecraft:dirt" => Some(Item::Block(Block::Dirt)),
            "minecraft:stone" => Some(Item::Block(Block::Stone)),
            "minecraft:oak_planks" => Some(Item::Block(Block::Planks)),
            "minecraft:oak_log" => Some(Item::Block(Block::Log)),
            "minecraft:oak_leaves" => Some(Item::Block(Block::Leaves)),
            "minecraft:sand" => Some(Item::Block(Block::Sand)),
            "minecraft:glass" => Some(Item::Block(Block::Glass)),
            "minecraft:water" => Some(Item::Block(Block::Water)),
            "minecraft:bedrock" => Some(Item::Block(Block::Bedrock)),
            "minecraft:cobblestone" => Some(Item::Block(Block::Cobblestone)),
            "minecraft:crafting_table" => Some(Item::Block(Block::CraftingTable)),
            "minecraft:sandstone" => Some(Item::Block(Block::Sandstone)),
            "minecraft:snow_block" => Some(Item::Block(Block::SnowyGrass)),
            "minecraft:cactus" => Some(Item::Block(Block::Cactus)),
            "minecraft:deepslate" => Some(Item::Block(Block::Deepslate)),
            "minecraft:sculk" => Some(Item::Block(Block::Sculk)),
            "minecraft:moss_block" => Some(Item::Block(Block::MossBlock)),
            "minecraft:dripstone_block" => Some(Item::Block(Block::DripstoneBlock)),
            "minecraft:coal_ore" => Some(Item::Block(Block::CoalOre)),
            "minecraft:iron_ore" => Some(Item::Block(Block::IronOre)),
            "minecraft:deepslate_coal_ore" => Some(Item::Block(Block::DeepslateCoalOre)),
            "minecraft:deepslate_copper_ore" => Some(Item::Block(Block::DeepslateCopperOre)),
            "minecraft:deepslate_gold_ore" => Some(Item::Block(Block::DeepslateGoldOre)),
            "minecraft:deepslate_redstone_ore" => Some(Item::Block(Block::DeepslateRedstoneOre)),
            "minecraft:deepslate_lapis_ore" => Some(Item::Block(Block::DeepslateLapisOre)),
            "minecraft:deepslate_diamond_ore" => Some(Item::Block(Block::DeepslateDiamondOre)),
            "minecraft:deepslate_emerald_ore" => Some(Item::Block(Block::DeepslateEmeraldOre)),
            "minecraft:infested_stone" => Some(Item::Block(Block::InfestedStone)),
            "minecraft:infested_deepslate" => Some(Item::Block(Block::InfestedDeepslate)),
            "minecraft:dark_oak_planks" => Some(Item::Block(Block::DarkOakPlanks)),
            "minecraft:dark_oak_fence" => Some(Item::Block(Block::DarkOakFence)),
            "minecraft:rail" => Some(Item::Block(Block::Rail)),
            "minecraft:cobweb" => Some(Item::Block(Block::Cobweb)),
            "minecraft:glow_lichen" => Some(Item::Block(Block::GlowLichen)),
            "minecraft:pointed_dripstone" => Some(Item::Block(Block::PointedDripstone)),
            "minecraft:amethyst_block" => Some(Item::Block(Block::AmethystBlock)),
            "minecraft:budding_amethyst" => Some(Item::Block(Block::BuddingAmethyst)),
            "minecraft:amethyst_cluster" => Some(Item::Block(Block::AmethystCluster)),
            "minecraft:small_amethyst_bud" => Some(Item::Block(Block::SmallAmethystBud)),
            "minecraft:medium_amethyst_bud" => Some(Item::Block(Block::MediumAmethystBud)),
            "minecraft:large_amethyst_bud" => Some(Item::Block(Block::LargeAmethystBud)),
            "minecraft:smooth_basalt" => Some(Item::Block(Block::SmoothBasalt)),
            "minecraft:chiseled_sandstone" => Some(Item::Block(Block::ChiseledSandstone)),
            "minecraft:cut_sandstone" => Some(Item::Block(Block::CutSandstone)),
            "minecraft:sandstone_stairs_north" => Some(Item::Block(Block::SandstoneStairsNorth)),
            "minecraft:sandstone_stairs_south" => Some(Item::Block(Block::SandstoneStairsSouth)),
            "minecraft:sandstone_stairs_west" => Some(Item::Block(Block::SandstoneStairsWest)),
            "minecraft:sandstone_stairs_east" => Some(Item::Block(Block::SandstoneStairsEast)),
            "minecraft:sandstone_slab" => Some(Item::Block(Block::SandstoneSlab)),
            "minecraft:sandstone_slab_top" => Some(Item::Block(Block::SandstoneSlabTop)),
            "minecraft:deepslate_iron_ore" => Some(Item::Block(Block::DeepslateIronOre)),
            "minecraft:raw_iron_block" => Some(Item::Block(Block::RawIronBlock)),
            "minecraft:raw_copper_block" => Some(Item::Block(Block::RawCopperBlock)),
            "minecraft:copper_ore" => Some(Item::Block(Block::CopperOre)),
            "minecraft:gold_ore" => Some(Item::Block(Block::GoldOre)),
            "minecraft:redstone_ore" => Some(Item::Block(Block::RedstoneOre)),
            "minecraft:lapis_ore" => Some(Item::Block(Block::LapisOre)),
            "minecraft:diamond_ore" => Some(Item::Block(Block::DiamondOre)),
            "minecraft:emerald_ore" => Some(Item::Block(Block::EmeraldOre)),
            "minecraft:stick" => Some(Item::Stick),
            "minecraft:wooden_pickaxe" => Some(Item::WoodenPickaxe),
            "minecraft:stone_pickaxe" => Some(Item::StonePickaxe),
            "minecraft:wooden_axe" => Some(Item::WoodenAxe),
            "minecraft:stone_axe" => Some(Item::StoneAxe),
            "minecraft:apple" => Some(Item::Apple),
            "minecraft:coal" => Some(Item::Coal),
            "minecraft:raw_iron" => Some(Item::RawIron),
            "minecraft:raw_copper" => Some(Item::RawCopper),
            "minecraft:raw_gold" => Some(Item::RawGold),
            "minecraft:redstone" => Some(Item::Redstone),
            "minecraft:lapis_lazuli" => Some(Item::Lapis),
            "minecraft:diamond" => Some(Item::Diamond),
            "minecraft:emerald" => Some(Item::Emerald),
            "minecraft:stone_bricks" => Some(Item::Block(Block::StoneBricks)),
            "minecraft:pumpkin" => Some(Item::Block(Block::Pumpkin)),
            "minecraft:melon" => Some(Item::Block(Block::Melon)),
            "minecraft:bookshelf" => Some(Item::Block(Block::Bookshelf)),
            "minecraft:hay_block" => Some(Item::Block(Block::HayBale)),
            "minecraft:terracotta" => Some(Item::Block(Block::Terracotta)),
            "minecraft:white_wool" => Some(Item::Block(Block::WhiteWool)),
            "minecraft:red_wool" => Some(Item::Block(Block::RedWool)),
            "minecraft:glowstone" => Some(Item::Block(Block::Glowstone)),
            "minecraft:quartz_block" => Some(Item::Block(Block::QuartzBlock)),
            "minecraft:purpur_block" => Some(Item::Block(Block::PurpurBlock)),
            "minecraft:end_stone" => Some(Item::Block(Block::EndStone)),
            "minecraft:obsidian" => Some(Item::Block(Block::Obsidian)),
            "minecraft:netherrack" => Some(Item::Block(Block::Netherrack)),
            "minecraft:soul_sand" => Some(Item::Block(Block::SoulSand)),
            "minecraft:gravel" => Some(Item::Block(Block::Gravel)),
            "minecraft:clay" => Some(Item::Block(Block::Clay)),
            "minecraft:tnt" => Some(Item::Block(Block::Tnt)),
            "minecraft:birch_log" => Some(Item::Block(Block::BirchLog)),
            "minecraft:birch_planks" => Some(Item::Block(Block::BirchPlanks)),
            "minecraft:spruce_log" => Some(Item::Block(Block::SpruceLog)),
            "minecraft:spruce_planks" => Some(Item::Block(Block::SprucePlanks)),
            "minecraft:ice" => Some(Item::Block(Block::Ice)),
            "minecraft:wooden_sword" => Some(Item::WoodenSword),
            "minecraft:stone_sword" => Some(Item::StoneSword),
            "minecraft:bow" => Some(Item::Bow),
            "minecraft:arrow" => Some(Item::Arrow),
            "minecraft:rotten_flesh" => Some(Item::RottenFlesh),
            "minecraft:bone" => Some(Item::Bone),
            "minecraft:string" => Some(Item::StringItem),
            "minecraft:gunpowder" => Some(Item::Gunpowder),
            "minecraft:leather" => Some(Item::Leather),
            "minecraft:feather" => Some(Item::Feather),
            "minecraft:porkchop" => Some(Item::RawPorkchop),
            "minecraft:beef" => Some(Item::RawBeef),
            "minecraft:chicken" => Some(Item::RawChicken),
            "minecraft:mutton" => Some(Item::RawMutton),
            "minecraft:iron_ingot" => Some(Item::IronIngot),
            "minecraft:copper_ingot" => Some(Item::CopperIngot),
            "minecraft:gold_ingot" => Some(Item::GoldIngot),
            "minecraft:charcoal" => Some(Item::Charcoal),
            "minecraft:iron_pickaxe" => Some(Item::IronPickaxe),
            "minecraft:diamond_pickaxe" => Some(Item::DiamondPickaxe),
            "minecraft:diamond_axe" => Some(Item::DiamondAxe),
            "minecraft:diamond_sword" => Some(Item::DiamondSword),
            "minecraft:flint_and_steel" => Some(Item::FlintAndSteel),
            "minecraft:wooden_shovel" => Some(Item::WoodenShovel),
            "minecraft:wooden_hoe" => Some(Item::WoodenHoe),
            "minecraft:stone_shovel" => Some(Item::StoneShovel),
            "minecraft:stone_hoe" => Some(Item::StoneHoe),
            "minecraft:iron_shovel" => Some(Item::IronShovel),
            "minecraft:iron_hoe" => Some(Item::IronHoe),
            "minecraft:golden_shovel" => Some(Item::GoldenShovel),
            "minecraft:golden_hoe" => Some(Item::GoldenHoe),
            "minecraft:diamond_shovel" => Some(Item::DiamondShovel),
            "minecraft:diamond_hoe" => Some(Item::DiamondHoe),
            "minecraft:golden_pickaxe" => Some(Item::GoldenPickaxe),
            "minecraft:golden_axe" => Some(Item::GoldenAxe),
            "minecraft:golden_sword" => Some(Item::GoldenSword),
            "minecraft:iron_axe" => Some(Item::IronAxe),
            "minecraft:iron_sword" => Some(Item::IronSword),
            "minecraft:cooked_porkchop" => Some(Item::CookedPorkchop),
            "minecraft:cooked_beef" => Some(Item::CookedBeef),
            "minecraft:cooked_chicken" => Some(Item::CookedChicken),
            "minecraft:cooked_mutton" => Some(Item::CookedMutton),
            "minecraft:furnace" => Some(Item::Block(Block::Furnace)),
            "minecraft:oak_stairs" => Some(Item::Block(Block::OakStairsSouth)),
            "minecraft:cobblestone_stairs" => Some(Item::Block(Block::CobbleStairsSouth)),
            "minecraft:oak_slab" => Some(Item::Block(Block::OakSlab)),
            "minecraft:cobblestone_slab" => Some(Item::Block(Block::CobbleSlab)),
            "minecraft:oak_fence" => Some(Item::Block(Block::OakFence)),
            "minecraft:birch_fence" => Some(Item::Block(Block::BirchFence)),
            "minecraft:spruce_fence" => Some(Item::Block(Block::SpruceFence)),
            "minecraft:cobblestone_wall" => Some(Item::Block(Block::CobblestoneWall)),
            "minecraft:oak_door" => Some(Item::Block(Block::OakDoorLower)),
            "minecraft:spruce_door" => Some(Item::Block(Block::SpruceDoorLower)),
            "minecraft:birch_door" => Some(Item::Block(Block::BirchDoorLower)),
            "minecraft:oak_trapdoor" => Some(Item::Block(Block::OakTrapdoor)),
            "minecraft:spruce_trapdoor" => Some(Item::Block(Block::SpruceTrapdoor)),
            "minecraft:birch_trapdoor" => Some(Item::Block(Block::BirchTrapdoor)),
            "minecraft:candle" => Some(Item::Block(Block::Candle)),
            "minecraft:white_candle" => Some(Item::Block(Block::WhiteCandle)),
            "minecraft:orange_candle" => Some(Item::Block(Block::OrangeCandle)),
            "minecraft:honeycomb" => Some(Item::Honeycomb),
            "minecraft:lever" => Some(Item::Block(Block::Lever)),
            "minecraft:redstone_torch" => Some(Item::Block(Block::RedstoneTorch)),
            "minecraft:stone_button" => Some(Item::Block(Block::StoneButton)),
            "minecraft:oak_button" => Some(Item::Block(Block::WoodenButton)),
            "minecraft:redstone_wire" => Some(Item::Block(Block::RedstoneDust)),
            "minecraft:stone_pressure_plate" => Some(Item::Block(Block::StonePressurePlate)),
            "minecraft:oak_pressure_plate" => Some(Item::Block(Block::WoodenPressurePlate)),
            "minecraft:piston" => Some(Item::Block(Block::PistonNorth)),
            "minecraft:sticky_piston" => Some(Item::Block(Block::StickyPistonNorth)),
            "minecraft:slime_ball" => Some(Item::SlimeBall),
            "minecraft:repeater" => Some(Item::Block(Block::RepeaterNorth)),
            "minecraft:comparator" => Some(Item::Block(Block::ComparatorNorth)),
            "minecraft:redstone_lamp" => Some(Item::Block(Block::RedstoneLamp)),
            "minecraft:quartz" => Some(Item::Quartz),
            "minecraft:flint" => Some(Item::Flint),
            "minecraft:tripwire_hook" => Some(Item::TripWireHook),
            "minecraft:ender_pearl" => Some(Item::EnderPearl),
            "minecraft:snowball" => Some(Item::Snowball),
            "minecraft:blaze_rod" => Some(Item::BlazeRod),
            "minecraft:ghast_tear" => Some(Item::GhastTear),
            "minecraft:phantom_membrane" => Some(Item::PhantomMembrane),
            "minecraft:spider_eye" => Some(Item::SpiderEye),
            "minecraft:prismarine_shard" => Some(Item::PrismarineShard),
            "minecraft:trapped_chest" => Some(Item::Block(Block::TrappedChestSouth)),
            "minecraft:barrel" => Some(Item::Block(Block::Barrel)),
            "minecraft:white_bed" => Some(Item::Block(Block::BedWhiteFootNorth)),
            "minecraft:red_bed" => Some(Item::Block(Block::BedRedFootNorth)),
            "minecraft:chest" => Some(Item::Block(Block::ChestSouth)),
            _ => None,
        }
    }

    pub fn icon_tile(&self) -> u16 {
        match self {
            // Crafting table: the West face is its front (tile 18).
            Item::Block(Block::CraftingTable) => Block::CraftingTable.tile(Face::West),
            // Dust keeps the redstone-pile item icon (its block tile
            // is the ground-dust texture since v0.35.3).
            Item::Block(Block::RedstoneDust) => 40,
            Item::Block(block) => block.tile(Face::North),
            Item::Stick => 13,
            Item::WoodenPickaxe => 14,
            Item::StonePickaxe => 15,
            Item::WoodenAxe => 19,
            Item::StoneAxe => 20,
            Item::Apple => 21,
            Item::Coal => 36,
            Item::RawIron => 37,
            Item::RawCopper => 38,
            Item::RawGold => 39,
            Item::Redstone => 40,
            Item::Lapis => 41,
            Item::Diamond => 42,
            Item::Emerald => 43,
            Item::WoodenSword => 80,
            Item::StoneSword => 81,
            Item::RottenFlesh => 82,
            Item::Bone => 83,
            Item::Arrow => 84,
            Item::Bow => 85,
            Item::StringItem => 86,
            Item::Gunpowder => 87,
            Item::Leather => 88,
            Item::Feather => 89,
            Item::RawPorkchop => 90,
            Item::RawBeef => 91,
            Item::RawChicken => 92,
            Item::RawMutton => 93,
            Item::IronIngot => 98,
            Item::IronPickaxe => 99,
            Item::IronAxe => 100,
            Item::IronSword => 101,
            Item::DiamondPickaxe => 185,
            Item::DiamondAxe => 186,
            Item::DiamondSword => 187,
            Item::FlintAndSteel => 188,
            Item::GoldenPickaxe => 210,
            Item::GoldenAxe => 211,
            Item::GoldenSword => 212,
            Item::WoodenShovel => 213,
            Item::StoneShovel => 214,
            Item::IronShovel => 215,
            Item::GoldenShovel => 216,
            Item::DiamondShovel => 217,
            Item::WoodenHoe => 218,
            Item::StoneHoe => 219,
            Item::IronHoe => 220,
            Item::GoldenHoe => 221,
            Item::DiamondHoe => 222,
            Item::CookedPorkchop => 102,
            Item::CookedBeef => 103,
            Item::CookedChicken => 104,
            Item::CookedMutton => 105,
            Item::CopperIngot => 106,
            Item::GoldIngot => 107,
            Item::Charcoal => 108,
            Item::Honeycomb => 111,
            Item::SlimeBall => 115,
            Item::Quartz => 124,
            Item::Flint => 151,
            Item::TripWireHook => 152,
            Item::EnderPearl => 153,
            Item::Snowball => 241,
            Item::BlazeRod => 154,
            Item::GhastTear => 155,
            Item::PhantomMembrane => 156,
            Item::SpiderEye => 157,
            Item::PrismarineShard => 158,
            Item::SpawnEgg(kind) => spawn_egg_tile(*kind),
        }
    }

    pub fn max_durability(&self) -> Option<u16> {
        match self {
            Item::WoodenPickaxe | Item::WoodenAxe | Item::WoodenSword => Some(59),
            Item::StonePickaxe | Item::StoneAxe | Item::StoneSword => Some(131),
            Item::IronPickaxe | Item::IronAxe | Item::IronSword => Some(250),
            Item::DiamondPickaxe | Item::DiamondAxe | Item::DiamondSword => Some(1561),
            Item::FlintAndSteel => Some(64),
            Item::GoldenPickaxe | Item::GoldenAxe | Item::GoldenSword => Some(32),
            Item::WoodenShovel | Item::WoodenHoe => Some(59),
            Item::StoneShovel | Item::StoneHoe => Some(131),
            Item::IronShovel | Item::IronHoe => Some(250),
            Item::GoldenShovel | Item::GoldenHoe => Some(32),
            Item::DiamondShovel | Item::DiamondHoe => Some(1561),
            Item::Bow => Some(384),
            _ => None,
        }
    }

    pub fn is_tool(&self) -> bool {
        matches!(
            self,
            Item::WoodenPickaxe
                | Item::StonePickaxe
                | Item::WoodenAxe
                | Item::StoneAxe
                | Item::WoodenSword
                | Item::StoneSword
                | Item::IronPickaxe
                | Item::IronAxe
                | Item::IronSword
                | Item::DiamondPickaxe
                | Item::DiamondAxe
                | Item::DiamondSword
                | Item::WoodenShovel
                | Item::WoodenHoe
                | Item::StoneShovel
                | Item::StoneHoe
                | Item::IronShovel
                | Item::IronHoe
                | Item::GoldenShovel
                | Item::GoldenHoe
                | Item::DiamondShovel
                | Item::DiamondHoe
                | Item::GoldenPickaxe
                | Item::GoldenAxe
                | Item::GoldenSword
                | Item::Bow
        )
    }

    /// Melee damage when held (vanilla attack damage; bare fist = 1,
    /// applied by the caller).
    pub fn attack_damage(&self) -> f32 {
        match self {
            Item::WoodenSword => 4.0,
            Item::StoneSword => 5.0,
            Item::WoodenPickaxe => 2.0,
            Item::StonePickaxe => 3.0,
            Item::WoodenAxe => 7.0,
            Item::StoneAxe => 9.0,
            Item::IronSword => 6.0,
            Item::IronPickaxe => 4.0,
            Item::IronAxe => 9.0,
            // Jar attack damage: diamond sword 7, pickaxe 5, axe 9.
            Item::DiamondSword => 7.0,
            Item::DiamondPickaxe => 5.0,
            Item::DiamondAxe => 9.0,
            Item::GoldenSword => 4.0,
            Item::GoldenPickaxe => 2.0,
            Item::GoldenAxe => 7.0,
            Item::WoodenShovel => 2.0,
            Item::StoneShovel => 4.0,
            Item::IronShovel => 6.0,
            Item::GoldenShovel => 8.0,
            Item::DiamondShovel => 8.0,
            Item::WoodenHoe => 1.0,
            Item::StoneHoe => 1.0,
            Item::IronHoe => 2.0,
            Item::GoldenHoe => 1.0,
            Item::DiamondHoe => 3.0,
            _ => 1.0,
        }
    }

    /// `(hunger, saturation)` restored when eaten (vanilla values).
    pub fn food_value(&self) -> Option<(i32, f32)> {
        match self {
            Item::Apple => Some((4, 2.4)),
            Item::RawPorkchop => Some((3, 0.3)),
            Item::CookedPorkchop => Some((8, 12.8)),
            Item::RawBeef => Some((3, 0.3)),
            Item::CookedBeef => Some((8, 12.8)),
            Item::RawChicken => Some((2, 0.4)),
            Item::CookedChicken => Some((6, 7.2)),
            Item::RawMutton => Some((2, 0.4)),
            Item::CookedMutton => Some((6, 9.6)),
            Item::RottenFlesh => Some((4, 0.8)),
            _ => None,
        }
    }

    pub fn tool_speed_for(&self, block: Block) -> u32 {
        // Diamond tier (beta.5.4): mirrors iron coverage at speed
        // 8 (jar diamond mining speed), incl. obsidian.
        if matches!(self, Item::DiamondPickaxe) {
            return if block == Block::Obsidian || Item::IronPickaxe.tool_speed_for(block) > 1 {
                8
            } else {
                1
            };
        }
        if matches!(self, Item::DiamondAxe) {
            return if Item::IronAxe.tool_speed_for(block) > 1 {
                8
            } else {
                1
            };
        }
        // Beta.5.5 shovels/hoes + stone-variant pickaxe speeds.
        {
            let tier_speed = |item: &Item| -> u32 {
                match item {
                    Item::DiamondShovel | Item::DiamondHoe => 8,
                    Item::IronShovel | Item::IronHoe => 6,
                    Item::StoneShovel | Item::StoneHoe => 4,
                    Item::GoldenShovel | Item::GoldenHoe => 12,
                    _ => 2,
                }
            };
            let is_shovel = matches!(
                self,
                Item::WoodenShovel
                    | Item::StoneShovel
                    | Item::IronShovel
                    | Item::GoldenShovel
                    | Item::DiamondShovel
            );
            let is_hoe = matches!(
                self,
                Item::WoodenHoe
                    | Item::StoneHoe
                    | Item::IronHoe
                    | Item::GoldenHoe
                    | Item::DiamondHoe
            );
            if is_shovel {
                let shovel_block = matches!(
                    block,
                    Block::Dirt
                        | Block::Grass
                        | Block::Sand
                        | Block::RedSand
                        | Block::Gravel
                        | Block::Clay
                        | Block::SnowyGrass
                        | Block::CoarseDirt
                        | Block::Mud
                        | Block::Podzol
                        | Block::Mycelium
                        | Block::SnowBlock
                        | Block::PowderSnow
                );
                return if shovel_block { tier_speed(self) } else { 1 };
            }
            if is_hoe {
                let hoe_block = matches!(block, Block::Leaves);
                return if hoe_block { tier_speed(self) } else { 1 };
            }
            // Stone-variant blocks take pickaxe speeds by tier.
            let stone_variant = matches!(
                block,
                Block::DeepslateIronOre
                    | Block::RawIronBlock
                    | Block::RawCopperBlock
                | Block::DeepslateCoalOre
                | Block::DeepslateCopperOre
                | Block::DeepslateGoldOre
                | Block::DeepslateRedstoneOre
                | Block::DeepslateLapisOre
                | Block::DeepslateDiamondOre
                | Block::DeepslateEmeraldOre
                | Block::InfestedStone
                | Block::InfestedDeepslate
                    | Block::DeepslateCoalOre
                    | Block::DeepslateCopperOre
                    | Block::DeepslateGoldOre
                    | Block::DeepslateRedstoneOre
                    | Block::DeepslateLapisOre
                    | Block::DeepslateDiamondOre
                    | Block::DeepslateEmeraldOre
                    | Block::InfestedStone
                    | Block::InfestedDeepslate
                    | Block::PackedIce
                    | Block::Ice
                    | Block::Terracotta
                    | Block::WhiteTerracotta
                    | Block::OrangeTerracotta
                    | Block::YellowTerracotta
                    | Block::RedTerracotta
                    | Block::BrownTerracotta
                    | Block::LightGrayTerracotta
                    | Block::Granite
                    | Block::PolishedGranite
                    | Block::Diorite
                    | Block::PolishedDiorite
                    | Block::Andesite
                    | Block::PolishedAndesite
                    | Block::Tuff
                    | Block::Calcite
                    | Block::RedSandstone
                    | Block::SmoothStone
                    | Block::CobbedDeepslate
                    | Block::PolishedDeepslate
                    | Block::DeepslateBricks
                    | Block::DeepslateTiles
            );
            if stone_variant {
                return match self {
                    Item::WoodenPickaxe => 2,
                    Item::StonePickaxe => 4,
                    Item::IronPickaxe => 6,
                    _ => 1,
                };
            }
        }
        match (self, block) {
            (
                Item::WoodenPickaxe,
                Block::Stone
                | Block::Cobblestone
                | Block::Sandstone
                | Block::SandstoneStairsNorth
                | Block::SandstoneStairsSouth
                | Block::SandstoneStairsWest
                | Block::SandstoneStairsEast
                | Block::SandstoneSlab
                | Block::SandstoneSlabTop
                | Block::Deepslate
                | Block::CoalOre
                | Block::IronOre
                | Block::CopperOre
                | Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre
                | Block::StoneBricks
                | Block::EndStone
                | Block::QuartzBlock
                | Block::Furnace
                | Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
                | Block::CobbleSlab
                | Block::CobbleSlabTop
                | Block::CobblestoneWall,
            ) => 2,
            (
                Item::IronPickaxe,
                Block::Stone
                | Block::Cobblestone
                | Block::Sandstone
                | Block::SandstoneStairsNorth
                | Block::SandstoneStairsSouth
                | Block::SandstoneStairsWest
                | Block::SandstoneStairsEast
                | Block::SandstoneSlab
                | Block::SandstoneSlabTop
                | Block::Deepslate
                | Block::CoalOre
                | Block::IronOre
                | Block::CopperOre
                | Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre
                | Block::StoneBricks
                | Block::EndStone
                | Block::Obsidian
                | Block::QuartzBlock
                | Block::Furnace
                | Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
                | Block::CobbleSlab
                | Block::CobbleSlabTop
                | Block::CobblestoneWall,
            ) => 6,
            (
                Item::StonePickaxe,
                Block::Stone
                | Block::Cobblestone
                | Block::Sandstone
                | Block::SandstoneStairsNorth
                | Block::SandstoneStairsSouth
                | Block::SandstoneStairsWest
                | Block::SandstoneStairsEast
                | Block::SandstoneSlab
                | Block::SandstoneSlabTop
                | Block::Deepslate
                | Block::CoalOre
                | Block::IronOre
                | Block::CopperOre
                | Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre
                | Block::StoneBricks
                | Block::EndStone
                | Block::Obsidian
                | Block::QuartzBlock
                | Block::Furnace
                | Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
                | Block::CobbleSlab
                | Block::CobbleSlabTop
                | Block::CobblestoneWall,
            ) => 4,
            (
                Item::WoodenAxe,
                | Block::Log
                | Block::BirchLog
                | Block::SpruceLog
                | Block::Planks
                | Block::BirchPlanks
                | Block::SprucePlanks
                | Block::CraftingTable
                | Block::Bookshelf
                | Block::ChestNorth
                | Block::ChestSouth
                | Block::ChestWest
                | Block::ChestEast
                | Block::Barrel
                | Block::TrappedChestNorth
                | Block::TrappedChestSouth
                | Block::TrappedChestWest
                | Block::TrappedChestEast
                | Block::OakStairsNorth
                | Block::OakStairsSouth
                | Block::OakStairsWest
                | Block::OakStairsEast
                | Block::OakSlab
                | Block::OakSlabTop
                | Block::OakFence
                | Block::DarkOakFence
                | Block::BirchFence
                | Block::SpruceFence
                | Block::OakDoorLower
                | Block::OakDoorUpper
                | Block::SpruceDoorLower
                | Block::SpruceDoorUpper
                | Block::BirchDoorLower
                | Block::BirchDoorUpper
                | Block::OakTrapdoor
                | Block::OakTrapdoorTop
                | Block::SpruceTrapdoor
                | Block::SpruceTrapdoorTop
                | Block::BirchTrapdoor
                | Block::BirchTrapdoorTop
                | Block::OakDoorLowerOpen
                | Block::OakDoorUpperOpen
                | Block::SpruceDoorLowerOpen
                | Block::SpruceDoorUpperOpen
                | Block::BirchDoorLowerOpen
                | Block::BirchDoorUpperOpen
                | Block::OakTrapdoorOpen
                | Block::OakTrapdoorTopOpen
                | Block::SpruceTrapdoorOpen
                | Block::SpruceTrapdoorTopOpen
                | Block::BirchTrapdoorOpen
                | Block::BirchTrapdoorTopOpen,
            ) => 2,
            (
                Item::StoneAxe,
                | Block::Log
                | Block::BirchLog
                | Block::SpruceLog
                | Block::Planks
                | Block::BirchPlanks
                | Block::SprucePlanks
                | Block::CraftingTable
                | Block::Bookshelf
                | Block::ChestNorth
                | Block::ChestSouth
                | Block::ChestWest
                | Block::ChestEast
                | Block::Barrel
                | Block::TrappedChestNorth
                | Block::TrappedChestSouth
                | Block::TrappedChestWest
                | Block::TrappedChestEast
                | Block::OakStairsNorth
                | Block::OakStairsSouth
                | Block::OakStairsWest
                | Block::OakStairsEast
                | Block::OakSlab
                | Block::OakSlabTop
                | Block::OakFence
                | Block::DarkOakFence
                | Block::BirchFence
                | Block::SpruceFence
                | Block::OakDoorLower
                | Block::OakDoorUpper
                | Block::SpruceDoorLower
                | Block::SpruceDoorUpper
                | Block::BirchDoorLower
                | Block::BirchDoorUpper
                | Block::OakTrapdoor
                | Block::OakTrapdoorTop
                | Block::SpruceTrapdoor
                | Block::SpruceTrapdoorTop
                | Block::BirchTrapdoor
                | Block::BirchTrapdoorTop
                | Block::OakDoorLowerOpen
                | Block::OakDoorUpperOpen
                | Block::SpruceDoorLowerOpen
                | Block::SpruceDoorUpperOpen
                | Block::BirchDoorLowerOpen
                | Block::BirchDoorUpperOpen
                | Block::OakTrapdoorOpen
                | Block::OakTrapdoorTopOpen
                | Block::SpruceTrapdoorOpen
                | Block::SpruceTrapdoorTopOpen
                | Block::BirchTrapdoorOpen
                | Block::BirchTrapdoorTopOpen,
            ) => 4,
            (
                Item::IronAxe,
                | Block::Log
                | Block::BirchLog
                | Block::SpruceLog
                | Block::Planks
                | Block::BirchPlanks
                | Block::SprucePlanks
                | Block::CraftingTable
                | Block::Bookshelf
                | Block::ChestNorth
                | Block::ChestSouth
                | Block::ChestWest
                | Block::ChestEast
                | Block::Barrel
                | Block::TrappedChestNorth
                | Block::TrappedChestSouth
                | Block::TrappedChestWest
                | Block::TrappedChestEast
                | Block::OakStairsNorth
                | Block::OakStairsSouth
                | Block::OakStairsWest
                | Block::OakStairsEast
                | Block::OakSlab
                | Block::OakSlabTop
                | Block::OakFence
                | Block::DarkOakFence
                | Block::BirchFence
                | Block::SpruceFence
                | Block::OakDoorLower
                | Block::OakDoorUpper
                | Block::SpruceDoorLower
                | Block::SpruceDoorUpper
                | Block::BirchDoorLower
                | Block::BirchDoorUpper
                | Block::OakTrapdoor
                | Block::OakTrapdoorTop
                | Block::SpruceTrapdoor
                | Block::SpruceTrapdoorTop
                | Block::BirchTrapdoor
                | Block::BirchTrapdoorTop
                | Block::OakDoorLowerOpen
                | Block::OakDoorUpperOpen
                | Block::SpruceDoorLowerOpen
                | Block::SpruceDoorUpperOpen
                | Block::BirchDoorLowerOpen
                | Block::BirchDoorUpperOpen
                | Block::OakTrapdoorOpen
                | Block::OakTrapdoorTopOpen
                | Block::SpruceTrapdoorOpen
                | Block::SpruceTrapdoorTopOpen
                | Block::BirchTrapdoorOpen
                | Block::BirchTrapdoorTopOpen,
            ) => 6,
            _ => 1,
        }
    }

    pub fn is_correct_tool_for(&self, block: Block) -> bool {
        // Diamond tier delegates to iron coverage, plus obsidian
        // (needs diamond pickaxe in vanilla, beta.5.4).
        if matches!(self, Item::DiamondPickaxe) {
            return block == Block::Obsidian
                || Item::IronPickaxe.is_correct_tool_for(block);
        }
        if matches!(self, Item::DiamondAxe) {
            return Item::IronAxe.is_correct_tool_for(block);
        }
        if matches!(
            self,
            Item::WoodenShovel
                | Item::StoneShovel
                | Item::IronShovel
                | Item::GoldenShovel
                | Item::DiamondShovel
        ) {
            return matches!(
                block,
                Block::Dirt
                    | Block::Grass
                    | Block::Sand
                    | Block::RedSand
                    | Block::Gravel
                    | Block::Clay
                    | Block::SnowyGrass
                    | Block::CoarseDirt
                    | Block::Mud
                    | Block::Podzol
                    | Block::Mycelium
                    | Block::SnowBlock
                    | Block::PowderSnow
            );
        }
        if matches!(
            self,
            Item::WoodenHoe
                | Item::StoneHoe
                | Item::IronHoe
                | Item::GoldenHoe
                | Item::DiamondHoe
        ) {
            return block == Block::Leaves;
        }
        if matches!(
            block,
            Block::DeepslateIronOre
                | Block::RawIronBlock
                | Block::RawCopperBlock
                | Block::DeepslateCoalOre
                | Block::DeepslateCopperOre
                | Block::DeepslateGoldOre
                | Block::DeepslateRedstoneOre
                | Block::DeepslateLapisOre
                | Block::DeepslateDiamondOre
                | Block::DeepslateEmeraldOre
                | Block::InfestedStone
                | Block::InfestedDeepslate
                | Block::PackedIce
                | Block::Ice
                | Block::Terracotta
                | Block::WhiteTerracotta
                | Block::OrangeTerracotta
                | Block::YellowTerracotta
                | Block::RedTerracotta
                | Block::BrownTerracotta
                | Block::LightGrayTerracotta
                | Block::Granite
                | Block::PolishedGranite
                | Block::Diorite
                | Block::PolishedDiorite
                | Block::Andesite
                | Block::PolishedAndesite
                | Block::Tuff
                | Block::Calcite
                | Block::RedSandstone
                | Block::SmoothStone
                | Block::CobbedDeepslate
                | Block::PolishedDeepslate
                | Block::DeepslateBricks
                | Block::DeepslateTiles
        ) {
            return matches!(
                self,
                Item::WoodenPickaxe
                    | Item::StonePickaxe
                    | Item::IronPickaxe
                    | Item::DiamondPickaxe
            );
        }
        if matches!(
            self,
            Item::WoodenShovel
                | Item::StoneShovel
                | Item::IronShovel
                | Item::GoldenShovel
                | Item::DiamondShovel
        ) {
            return matches!(
                block,
                Block::Dirt
                    | Block::Grass
                    | Block::Sand
                    | Block::RedSand
                    | Block::Gravel
                    | Block::Clay
                    | Block::SnowyGrass
                    | Block::CoarseDirt
                    | Block::Mud
                    | Block::Podzol
                    | Block::Mycelium
                    | Block::SnowBlock
                    | Block::PowderSnow
            );
        }
        if matches!(
            self,
            Item::WoodenHoe
                | Item::StoneHoe
                | Item::IronHoe
                | Item::GoldenHoe
                | Item::DiamondHoe
        ) {
            return block == Block::Leaves;
        }
        if matches!(
            block,
            Block::DeepslateIronOre
                | Block::RawIronBlock
                | Block::RawCopperBlock
                | Block::DeepslateCoalOre
                | Block::DeepslateCopperOre
                | Block::DeepslateGoldOre
                | Block::DeepslateRedstoneOre
                | Block::DeepslateLapisOre
                | Block::DeepslateDiamondOre
                | Block::DeepslateEmeraldOre
                | Block::InfestedStone
                | Block::InfestedDeepslate
                | Block::PackedIce
                | Block::Ice
                | Block::Terracotta
                | Block::WhiteTerracotta
                | Block::OrangeTerracotta
                | Block::YellowTerracotta
                | Block::RedTerracotta
                | Block::BrownTerracotta
                | Block::LightGrayTerracotta
                | Block::Granite
                | Block::PolishedGranite
                | Block::Diorite
                | Block::PolishedDiorite
                | Block::Andesite
                | Block::PolishedAndesite
                | Block::Tuff
                | Block::Calcite
                | Block::RedSandstone
                | Block::SmoothStone
                | Block::CobbedDeepslate
                | Block::PolishedDeepslate
                | Block::DeepslateBricks
                | Block::DeepslateTiles
        ) {
            return matches!(
                self,
                Item::WoodenPickaxe
                    | Item::StonePickaxe
                    | Item::IronPickaxe
                    | Item::DiamondPickaxe
            );
        }
        match (self, block) {
            // Jar-audit harvest tiers (v0.27): wooden pick drops nothing
            // from iron-tier ores, stone pick nothing from iron-tier+.
            (
                Item::WoodenPickaxe,
                Block::IronOre
                | Block::CopperOre
                | Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre,
            ) => false,
            (
                Item::StonePickaxe,
                Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre,
            ) => false,
            // v0.35.6: obsidian needs a diamond pick (none exist
            // yet): current tiers break it but drop nothing (vanilla).
            (
                Item::WoodenPickaxe | Item::StonePickaxe | Item::IronPickaxe,
                Block::Obsidian,
            ) => false,
            (
                Item::WoodenPickaxe | Item::StonePickaxe | Item::IronPickaxe,
                Block::Stone
                | Block::Cobblestone
                | Block::Sandstone
                | Block::SandstoneStairsNorth
                | Block::SandstoneStairsSouth
                | Block::SandstoneStairsWest
                | Block::SandstoneStairsEast
                | Block::SandstoneSlab
                | Block::SandstoneSlabTop
                | Block::Deepslate
                | Block::CoalOre
                | Block::IronOre
                | Block::CopperOre
                | Block::GoldOre
                | Block::RedstoneOre
                | Block::LapisOre
                | Block::DiamondOre
                | Block::EmeraldOre
                | Block::StoneBricks
                | Block::EndStone
                | Block::QuartzBlock
                | Block::Furnace
                | Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
                | Block::CobbleSlab
                | Block::CobbleSlabTop
                | Block::CobblestoneWall
                | Block::DripstoneBlock
                | Block::Sculk,
            ) => true,
            (
                Item::WoodenAxe | Item::StoneAxe | Item::IronAxe,
                Block::Log
                | Block::Planks
                | Block::BirchLog
                | Block::SpruceLog
                | Block::BirchPlanks
                | Block::SprucePlanks
                | Block::CraftingTable
                | Block::Bookshelf
                | Block::ChestNorth
                | Block::ChestSouth
                | Block::ChestWest
                | Block::ChestEast
                | Block::Barrel
                | Block::OakStairsNorth
                | Block::OakStairsSouth
                | Block::OakStairsWest
                | Block::OakStairsEast
                | Block::OakSlab
                | Block::OakSlabTop
                | Block::OakFence
                | Block::DarkOakFence
                | Block::BirchFence
                | Block::SpruceFence
                | Block::OakDoorLower
                | Block::OakDoorUpper
                | Block::SpruceDoorLower
                | Block::SpruceDoorUpper
                | Block::BirchDoorLower
                | Block::BirchDoorUpper
                | Block::OakTrapdoor
                | Block::OakTrapdoorTop
                | Block::SpruceTrapdoor
                | Block::SpruceTrapdoorTop
                | Block::BirchTrapdoor
                | Block::BirchTrapdoorTop
                | Block::OakDoorLowerOpen
                | Block::OakDoorUpperOpen
                | Block::SpruceDoorLowerOpen
                | Block::SpruceDoorUpperOpen
                | Block::BirchDoorLowerOpen
                | Block::BirchDoorUpperOpen
                | Block::OakTrapdoorOpen
                | Block::OakTrapdoorTopOpen
                | Block::SpruceTrapdoorOpen
                | Block::SpruceTrapdoorTopOpen
                | Block::BirchTrapdoorOpen
                | Block::BirchTrapdoorTopOpen,
            ) => true,
            _ => false,
        }
    }
}

/// Drops yielded by breaking `block` while holding `held` (`None` = bare hand).
/// A held item only counts as a tool when it is the correct tool for the block;
/// anything else behaves like the hand.
pub fn break_drops(block: Block, held: Option<Item>) -> Vec<Item> {
    let correct_tool = held.is_some_and(|item| item.is_correct_tool_for(block));
    match block {
        // Fire drops nothing (beta.5.4).
        Block::Fire | Block::Air | Block::Ice | Block::PowderSnow => Vec::new(),
        Block::SnowBlock => vec![Item::Snowball, Item::Snowball, Item::Snowball, Item::Snowball],
        Block::CoarseDirt
        | Block::PackedIce
        | Block::Terracotta
        | Block::WhiteTerracotta
        | Block::OrangeTerracotta
        | Block::YellowTerracotta
        | Block::RedTerracotta
        | Block::BrownTerracotta
        | Block::LightGrayTerracotta
        | Block::Mud
        | Block::Podzol
        | Block::Mycelium => vec![Item::Block(block)],
        Block::Grass | Block::Dirt => vec![Item::Block(Block::Dirt)],
        Block::Sand => vec![Item::Block(Block::Sand)],
        Block::Stone | Block::Cobblestone => {
            if correct_tool {
                vec![Item::Block(Block::Cobblestone)]
            } else {
                Vec::new()
            }
        }
        Block::Log => vec![Item::Block(Block::Log)],
        Block::Planks => vec![Item::Block(Block::Planks)],
        Block::CraftingTable => vec![Item::Block(Block::CraftingTable)],
        Block::SnowyGrass => vec![Item::Block(Block::Dirt)],
        Block::Cactus => vec![Item::Block(Block::Cactus)],
        Block::Sandstone => {
            if correct_tool {
                vec![Item::Block(Block::Sandstone)]
            } else {
                Vec::new()
            }
        }
        Block::Deepslate => {
            if correct_tool {
                vec![Item::Block(Block::Deepslate)]
            } else {
                Vec::new()
            }
        }
        Block::CoalOre => {
            if correct_tool {
                vec![Item::Coal]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateCoalOre => {
            if correct_tool {
                vec![Item::Coal]
            } else {
                Vec::new()
            }
        }
        Block::IronOre => {
            if correct_tool {
                vec![Item::RawIron]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateIronOre => {
            if correct_tool {
                vec![Item::RawIron]
            } else {
                Vec::new()
            }
        }
        Block::RawIronBlock => vec![Item::Block(Block::RawIronBlock)],
        Block::RawCopperBlock => vec![Item::Block(Block::RawCopperBlock)],
        // Fixed drop counts: CopperOre ×3.
        Block::CopperOre => {
            if correct_tool {
                vec![Item::RawCopper; 3]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateCopperOre => {
            if correct_tool {
                vec![Item::RawCopper; 3]
            } else {
                Vec::new()
            }
        }
        Block::GoldOre => {
            if correct_tool {
                vec![Item::RawGold]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateGoldOre => {
            if correct_tool {
                vec![Item::RawGold]
            } else {
                Vec::new()
            }
        }
        // Fixed drop counts: RedstoneOre ×4.
        Block::RedstoneOre => {
            if correct_tool {
                vec![Item::Redstone; 4]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateRedstoneOre => {
            if correct_tool {
                vec![Item::Redstone; 4]
            } else {
                Vec::new()
            }
        }
        // Fixed drop counts: LapisOre ×6.
        Block::LapisOre => {
            if correct_tool {
                vec![Item::Lapis; 6]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateLapisOre => {
            if correct_tool {
                vec![Item::Lapis; 6]
            } else {
                Vec::new()
            }
        }
        Block::DiamondOre => {
            if correct_tool {
                vec![Item::Diamond]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateDiamondOre => {
            if correct_tool {
                vec![Item::Diamond]
            } else {
                Vec::new()
            }
        }
        Block::EmeraldOre => {
            if correct_tool {
                vec![Item::Emerald]
            } else {
                Vec::new()
            }
        }
        Block::DeepslateEmeraldOre => {
            if correct_tool {
                vec![Item::Emerald]
            } else {
                Vec::new()
            }
        }
        Block::InfestedStone => vec![Item::Block(Block::InfestedStone)],
        Block::InfestedDeepslate => vec![Item::Block(Block::InfestedDeepslate)],
        Block::Rail => vec![Item::Block(Block::Rail)],
        Block::Cobweb => Vec::new(),
        Block::GlowLichen => Vec::new(),
        Block::PointedDripstone => vec![Item::Block(Block::PointedDripstone)],
        Block::AmethystBlock => vec![Item::Block(Block::AmethystBlock)],
        Block::BuddingAmethyst => vec![Item::Block(Block::BuddingAmethyst)],
        Block::AmethystCluster => Vec::new(),
        Block::SmallAmethystBud => Vec::new(),
        Block::MediumAmethystBud => Vec::new(),
        Block::LargeAmethystBud => Vec::new(),
        Block::SmoothBasalt => vec![Item::Block(Block::SmoothBasalt)],
        Block::ChiseledSandstone => vec![Item::Block(Block::ChiseledSandstone)],
        Block::CutSandstone => vec![Item::Block(Block::CutSandstone)],
        Block::SandstoneStairsNorth => vec![Item::Block(Block::SandstoneStairsNorth)],
        Block::SandstoneStairsSouth => vec![Item::Block(Block::SandstoneStairsSouth)],
        Block::SandstoneStairsWest => vec![Item::Block(Block::SandstoneStairsWest)],
        Block::SandstoneStairsEast => vec![Item::Block(Block::SandstoneStairsEast)],
        Block::SandstoneSlab => vec![Item::Block(Block::SandstoneSlab)],
        Block::SandstoneSlabTop => vec![Item::Block(Block::SandstoneSlabTop)],
        // v0.13 batch: stone-like blocks need the correct tool (pickaxe);
        // the rest drop themselves by hand. Glowstone dust / clay balls /
        // flint from gravel and ice->water are deferred (no such items yet).
        Block::StoneBricks
        | Block::EndStone
        | Block::Obsidian
        | Block::QuartzBlock
        | Block::Furnace
        | Block::CobbleStairsNorth
        | Block::CobbleStairsSouth
        | Block::CobbleStairsWest
        | Block::CobbleStairsEast
        | Block::CobbleSlab
        | Block::CobbleSlabTop
        | Block::CobblestoneWall
        | Block::Granite
        | Block::PolishedGranite
        | Block::Diorite
        | Block::PolishedDiorite
        | Block::Andesite
        | Block::PolishedAndesite
        | Block::Tuff
        | Block::Calcite
        | Block::RedSandstone
        | Block::SmoothStone
        | Block::CobbedDeepslate
        | Block::PolishedDeepslate
        | Block::DeepslateBricks
        | Block::DeepslateTiles
        | Block::DripstoneBlock => {
            if correct_tool {
                vec![Item::Block(block)]
            } else {
                Vec::new()
            }
        }
        // beta.4b: sculk and moss drop themselves by hand (vanilla).
        Block::Sculk | Block::MossBlock => vec![Item::Block(block)],
        // beta.5.5: jungle wood family + red sand drop by hand.
        Block::JungleLog
        | Block::JungleWood
        | Block::JunglePlanks
        | Block::DarkOakPlanks
        | Block::JungleStairsNorth
        | Block::JungleStairsSouth
        | Block::JungleStairsWest
        | Block::JungleStairsEast
        | Block::JungleSlab
        | Block::JungleSlabTop
        | Block::JungleFence
        | Block::JungleDoorLower
        | Block::JungleDoorUpper
        | Block::JungleTrapdoor
        | Block::JungleTrapdoorTop
        | Block::RedSand => vec![Item::Block(block)],
        Block::Pumpkin
        | Block::Melon
        | Block::Bookshelf
        | Block::HayBale
        | Block::Terracotta
        | Block::WhiteWool
        | Block::RedWool
        | Block::Glowstone
        | Block::PurpurBlock
        | Block::Netherrack
        | Block::SoulSand
        | Block::Gravel
        | Block::Clay
        | Block::Tnt
        | Block::BirchLog
        | Block::BirchPlanks
        | Block::SpruceLog
        | Block::SprucePlanks
        | Block::Ice
        | Block::OakStairsNorth
        | Block::OakStairsSouth
        | Block::OakStairsWest
        | Block::OakStairsEast
        | Block::OakSlab
        | Block::OakSlabTop
        | Block::OakFence
        | Block::DarkOakFence
        | Block::BirchFence
        | Block::SpruceFence
        | Block::OakDoorLower
        | Block::SpruceDoorLower
        | Block::BirchDoorLower
        | Block::OakTrapdoor
        | Block::SpruceTrapdoor
        | Block::BirchTrapdoor
        | Block::Candle
        | Block::WhiteCandle
        | Block::OrangeCandle
        | Block::Lever
        | Block::RedstoneTorch
        | Block::StoneButton
        | Block::WoodenButton
        | Block::RedstoneDust
        | Block::StonePressurePlate
        | Block::WoodenPressurePlate
        | Block::PistonNorth
        | Block::PistonSouth
        | Block::PistonWest
        | Block::PistonEast
        | Block::PistonUp
        | Block::PistonDown
        | Block::StickyPistonNorth
        | Block::StickyPistonSouth
        | Block::StickyPistonWest
        | Block::StickyPistonEast
        | Block::StickyPistonUp
        | Block::StickyPistonDown => vec![Item::Block(block)],
        // Chests drop the canonical item regardless of facing (the
        // contents spill separately in main, like the furnace's).
        Block::ChestNorth | Block::ChestSouth | Block::ChestWest | Block::ChestEast => {
            vec![Item::Block(Block::ChestSouth)]
        }
        Block::Barrel => vec![Item::Block(Block::Barrel)],
        Block::TrappedChestNorth | Block::TrappedChestSouth | Block::TrappedChestWest | Block::TrappedChestEast => {
            vec![Item::Block(Block::TrappedChestSouth)]
        }
        // Bed feet drop the bed item; heads drop nothing (the pair
        // is cleared together by the break path, like doors).
        Block::BedWhiteFootNorth | Block::BedWhiteFootSouth | Block::BedWhiteFootWest | Block::BedWhiteFootEast => {
            vec![Item::Block(Block::BedWhiteFootNorth)]
        }
        Block::BedRedFootNorth | Block::BedRedFootSouth | Block::BedRedFootWest | Block::BedRedFootEast => {
            vec![Item::Block(Block::BedRedFootNorth)]
        }
        // Repeaters drop their OFF variant (placement re-faces anyway).
        Block::RepeaterNorth | Block::RepeaterNorthOn => {
            vec![Item::Block(Block::RepeaterNorth)]
        }
        Block::RepeaterSouth | Block::RepeaterSouthOn => {
            vec![Item::Block(Block::RepeaterSouth)]
        }
        Block::RepeaterWest | Block::RepeaterWestOn => {
            vec![Item::Block(Block::RepeaterWest)]
        }
        Block::RepeaterEast | Block::RepeaterEastOn => {
            vec![Item::Block(Block::RepeaterEast)]
        }
        // Comparators drop the compare-mode OFF variant of their facing.
        Block::ComparatorNorth | Block::ComparatorNorthOn | Block::ComparatorNorthSubtract | Block::ComparatorNorthSubtractOn => {
            vec![Item::Block(Block::ComparatorNorth)]
        }
        Block::ComparatorSouth | Block::ComparatorSouthOn | Block::ComparatorSouthSubtract | Block::ComparatorSouthSubtractOn => {
            vec![Item::Block(Block::ComparatorSouth)]
        }
        Block::ComparatorWest | Block::ComparatorWestOn | Block::ComparatorWestSubtract | Block::ComparatorWestSubtractOn => {
            vec![Item::Block(Block::ComparatorWest)]
        }
        Block::ComparatorEast | Block::ComparatorEastOn | Block::ComparatorEastSubtract | Block::ComparatorEastSubtractOn => {
            vec![Item::Block(Block::ComparatorEast)]
        }
        Block::RedstoneLampOn => vec![Item::Block(Block::RedstoneLamp)],
        Block::RedstoneLamp => vec![Item::Block(Block::RedstoneLamp)],
        Block::StonePressurePlatePressed => vec![Item::Block(Block::StonePressurePlate)],
        Block::WoodenPressurePlatePressed => vec![Item::Block(Block::WoodenPressurePlate)],
        Block::LeverOn => vec![Item::Block(Block::Lever)],
        Block::StoneButtonPressed => vec![Item::Block(Block::StoneButton)],
        Block::WoodenButtonPressed => vec![Item::Block(Block::WoodenButton)],
        // Upper door half / top trapdoor half drop the base item; the
        // placer clears the other half directly (no second drop).
        Block::OakDoorUpper => vec![Item::Block(Block::OakDoorLower)],
        Block::SpruceDoorUpper => vec![Item::Block(Block::SpruceDoorLower)],
        Block::BirchDoorUpper => vec![Item::Block(Block::BirchDoorLower)],
        Block::OakTrapdoorTop => vec![Item::Block(Block::OakTrapdoor)],
        Block::SpruceTrapdoorTop => vec![Item::Block(Block::SpruceTrapdoor)],
        Block::BirchTrapdoorTop => vec![Item::Block(Block::BirchTrapdoor)],
        // v0.23 open/lit states drop the base (closed/unlit) item.
        Block::OakDoorLowerOpen => vec![Item::Block(Block::OakDoorLower)],
        Block::OakDoorUpperOpen => vec![Item::Block(Block::OakDoorLower)],
        Block::SpruceDoorLowerOpen => vec![Item::Block(Block::SpruceDoorLower)],
        Block::SpruceDoorUpperOpen => vec![Item::Block(Block::SpruceDoorLower)],
        Block::BirchDoorLowerOpen => vec![Item::Block(Block::BirchDoorLower)],
        Block::BirchDoorUpperOpen => vec![Item::Block(Block::BirchDoorLower)],
        Block::OakTrapdoorOpen | Block::OakTrapdoorTopOpen => {
            vec![Item::Block(Block::OakTrapdoor)]
        }
        Block::SpruceTrapdoorOpen | Block::SpruceTrapdoorTopOpen => {
            vec![Item::Block(Block::SpruceTrapdoor)]
        }
        Block::BirchTrapdoorOpen | Block::BirchTrapdoorTopOpen => {
            vec![Item::Block(Block::BirchTrapdoor)]
        }
        Block::CandleLit => vec![Item::Block(Block::Candle)],
        Block::WhiteCandleLit => vec![Item::Block(Block::WhiteCandle)],
        Block::OrangeCandleLit => vec![Item::Block(Block::OrangeCandle)],
        Block::PistonHeadNorth
        | Block::PistonHeadSouth
        | Block::PistonHeadWest
        | Block::PistonHeadEast
        | Block::PistonHeadUp
        | Block::PistonHeadDown
        | Block::Leaves
        | Block::Glass
        | Block::Bedrock
        | Block::BedWhiteHeadNorth
        | Block::BedWhiteHeadSouth
        | Block::BedWhiteHeadWest
        | Block::BedWhiteHeadEast
        | Block::BedRedHeadNorth
        | Block::BedRedHeadSouth
        | Block::BedRedHeadWest
        | Block::BedRedHeadEast
        | Block::Water
        | Block::Lava => Vec::new(),
        // Generated registry tail: every block drops itself until the
        // per-block loot tables are ported.
        Block::Other(_) => vec![Item::Block(block)],
    }
}

/// Furnace smelting result for an input item (vanilla recipes subset).
pub fn smelt_result(item: Item) -> Option<Item> {
    match item {
        Item::RawIron => Some(Item::IronIngot),
        Item::RawCopper => Some(Item::CopperIngot),
        Item::RawGold => Some(Item::GoldIngot),
        Item::Block(Block::IronOre) => Some(Item::IronIngot),
        Item::Block(Block::DeepslateGoldOre) => Some(Item::GoldIngot),
        Item::Block(Block::DeepslateCopperOre) => Some(Item::CopperIngot),
        Item::Block(Block::DeepslateIronOre) => Some(Item::IronIngot),
        Item::Block(Block::CopperOre) => Some(Item::CopperIngot),
        Item::Block(Block::GoldOre) => Some(Item::GoldIngot),
        Item::RawPorkchop => Some(Item::CookedPorkchop),
        Item::RawBeef => Some(Item::CookedBeef),
        Item::RawChicken => Some(Item::CookedChicken),
        Item::RawMutton => Some(Item::CookedMutton),
        Item::Block(Block::Cobblestone) => Some(Item::Block(Block::Stone)),
        Item::Block(Block::Sand) => Some(Item::Block(Block::Glass)),
        Item::Block(Block::Clay) => Some(Item::Block(Block::Terracotta)),
        Item::Block(Block::Log | Block::BirchLog | Block::SpruceLog) => Some(Item::Charcoal),
        _ => None,
    }
}

/// Furnace XP granted per smelted item (vanilla values: raw ores
/// 0.35, iron ore 0.7, gold ore 1.0). The caller accumulates the
/// fraction and grants whole points (our xp total is integral).
pub fn smelt_xp(item: Option<Item>) -> f32 {
    match item {
        Some(Item::Block(Block::IronOre)) => 0.7,
        Some(Item::Block(Block::GoldOre)) => 1.0,
        Some(Item::RawIron | Item::RawCopper | Item::RawGold) => 0.35,
        _ => 0.0,
    }
}

/// Furnace burn time in seconds for a fuel item (vanilla, subset).
pub fn fuel_seconds(item: Item) -> f32 {
    match item {
        Item::Coal | Item::Charcoal => 80.0,
        Item::Stick => 5.0,
        Item::WoodenPickaxe | Item::WoodenAxe | Item::WoodenSword => 10.0,
        Item::Block(
            Block::Planks
            | Block::Log
            | Block::BirchLog
            | Block::SpruceLog
            | Block::BirchPlanks
            | Block::SprucePlanks
            | Block::CraftingTable
            | Block::Bookshelf,
        ) => 15.0,
        _ => 0.0,
    }
}

/// A stack of one item kind. Invariant: `count >= 1` when present in a slot
/// (tools always `count == 1` with `durability` starting at their maximum).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStack {
    pub item: Item,
    pub count: u8,
    pub durability: Option<u16>,
}

impl ItemStack {
    pub fn new(item: Item, count: u8) -> Self {
        if item.is_tool() {
            Self {
                item,
                count: 1,
                durability: item.max_durability(),
            }
        } else {
            Self {
                item,
                count,
                durability: None,
            }
        }
    }

    pub fn is_tool_stack(&self) -> bool {
        self.item.is_tool()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub slots: [Option<ItemStack>; INV_SLOTS],
    pub selected: usize,
}

impl Inventory {
    pub fn new() -> Self {
        Self {
            slots: [None; INV_SLOTS],
            selected: 0,
        }
    }

    /// Adds `count` of `item`, topping up existing stacks of the same item
    /// first, then opening new stacks in empty slots. Returns the unplaced
    /// leftover. `count == 0` changes nothing and returns 0. Tools never
    /// stack: each one takes its own slot at full durability, and stacks
    /// carrying a durability value are never stacking targets.
    pub fn add_item(&mut self, item: Item, count: u32) -> u32 {
        let mut remaining = count;
        if item.is_tool() {
            for slot in self.slots.iter_mut() {
                if remaining == 0 {
                    break;
                }
                if slot.is_none() {
                    *slot = Some(ItemStack::new(item, 1));
                    remaining -= 1;
                }
            }
            return remaining;
        }
        let max_stack = item.max_stack();
        for slot in self.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if let Some(stack) = slot {
                if stack.item == item && stack.durability.is_none() && stack.count < max_stack {
                    let space = u32::from(max_stack - stack.count);
                    let added = space.min(remaining);
                    stack.count += added as u8;
                    remaining -= added;
                }
            }
        }
        for slot in self.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if slot.is_none() {
                let added = u32::from(max_stack).min(remaining);
                *slot = Some(ItemStack::new(item, added as u8));
                remaining -= added;
            }
        }
        remaining
    }

    pub fn count_of(&self, item: Item) -> u32 {
        self.slots
            .iter()
            .filter_map(|slot| *slot)
            .filter(|stack| stack.item == item)
            .map(|stack| u32::from(stack.count))
            .sum()
    }

    pub fn selected_stack(&self) -> Option<ItemStack> {
        self.slots.get(self.selected).copied().flatten()
    }

    /// Removes and returns the whole selected stack, emptying the slot.
    pub fn take_selected(&mut self) -> Option<ItemStack> {
        let slot = self.slots.get_mut(self.selected)?;
        let stack = slot.take()?;
        if stack.count == 0 {
            None
        } else {
            Some(stack)
        }
    }

    /// Consumes one unit from the selected stack (for placing): a tool leaves
    /// whole and empties the slot; any other stack decrements and empties at
    /// zero. Returns the item taken, or `None` on an empty slot.
    pub fn decrement_selected(&mut self) -> Option<Item> {
        let slot = self.slots.get_mut(self.selected)?;
        let stack = slot.as_mut()?;
        if stack.count == 0 {
            *slot = None;
            return None;
        }
        let item = stack.item;
        if item.is_tool() {
            *slot = None;
            return Some(item);
        }
        stack.count -= 1;
        if stack.count == 0 {
            *slot = None;
        }
        Some(item)
    }

    /// Wears the selected tool by one durability point. Returns `true` only
    /// when the tool breaks (durability reaches zero): the stack is removed.
    /// Non-tool or empty selections return `false` and change nothing.
    pub fn damage_selected_tool(&mut self) -> bool {
        let Some(slot) = self.slots.get_mut(self.selected) else {
            return false;
        };
        let Some(stack) = slot.as_mut() else {
            return false;
        };
        if !stack.item.is_tool() {
            return false;
        }
        let current = stack
            .durability
            .unwrap_or_else(|| stack.item.max_durability().unwrap_or(1));
        if current <= 1 {
            *slot = None;
            true
        } else {
            stack.durability = Some(current - 1);
            false
        }
    }

    pub fn set_selected(&mut self, idx: usize) {
        if idx < HOTBAR_SLOTS {
            self.selected = idx;
        }
    }

    pub fn swap_slots(&mut self, a: usize, b: usize) {
        if a >= INV_SLOTS || b >= INV_SLOTS {
            return;
        }
        self.slots.swap(a, b);
    }

    pub fn to_saved(&self) -> Vec<Option<(Item, u8, Option<u16>)>> {
        self.slots
            .iter()
            .map(|slot| slot.map(|stack| (stack.item, stack.count, stack.durability)))
            .collect()
    }

    pub fn from_saved(v: &[Option<(Item, u8, Option<u16>)>]) -> Inventory {
        let mut inv = Inventory::new();
        for (dst, src) in inv.slots.iter_mut().zip(v.iter().take(INV_SLOTS)) {
            *dst = src.and_then(|(item, count, durability)| {
                if count == 0 {
                    None
                } else if item.is_tool() {
                    let max = item.max_durability().unwrap_or(1);
                    Some(ItemStack {
                        item,
                        count: 1,
                        durability: Some(match durability {
                            Some(value) => value.clamp(1, max),
                            None => max,
                        }),
                    })
                } else {
                    Some(ItemStack {
                        item,
                        count: count.min(item.max_stack()),
                        durability: None,
                    })
                }
            });
        }
        inv
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Face;

    fn stack(item: Item, count: u8) -> Option<ItemStack> {
        Some(ItemStack::new(item, count))
    }

    fn blk(block: Block, count: u8) -> Option<ItemStack> {
        stack(Item::Block(block), count)
    }

    const ALL_BLOCKS: [Block; 31] = [
        Block::Air,
        Block::Grass,
        Block::Dirt,
        Block::Stone,
        Block::Planks,
        Block::Log,
        Block::Leaves,
        Block::Sand,
        Block::Glass,
        Block::Water,
        Block::Bedrock,
        Block::Cobblestone,
        Block::CraftingTable,
        Block::Sandstone,
        Block::SandstoneStairsNorth,
        Block::SandstoneStairsSouth,
        Block::SandstoneStairsWest,
        Block::SandstoneStairsEast,
        Block::SandstoneSlab,
        Block::SandstoneSlabTop,
        Block::SnowyGrass,
        Block::Cactus,
        Block::Deepslate,
        Block::CoalOre,
        Block::IronOre,
        Block::CopperOre,
        Block::GoldOre,
        Block::RedstoneOre,
        Block::LapisOre,
        Block::DiamondOre,
        Block::EmeraldOre,
    ];

    const NON_BLOCK_ITEMS: [Item; 14] = [
        Item::Stick,
        Item::WoodenPickaxe,
        Item::StonePickaxe,
        Item::WoodenAxe,
        Item::StoneAxe,
        Item::Apple,
        Item::Coal,
        Item::RawIron,
        Item::RawCopper,
        Item::RawGold,
        Item::Redstone,
        Item::Lapis,
        Item::Diamond,
        Item::Emerald,
    ];

    const ORE_BLOCKS: [Block; 8] = [
        Block::CoalOre,
        Block::IronOre,
        Block::CopperOre,
        Block::GoldOre,
        Block::RedstoneOre,
        Block::LapisOre,
        Block::DiamondOre,
        Block::EmeraldOre,
    ];

    const PICKAXE_BLOCKS: [Block; 18] = [
        Block::Stone,
        Block::Cobblestone,
        Block::Sandstone,
        Block::SandstoneStairsNorth,
        Block::SandstoneStairsSouth,
        Block::SandstoneStairsWest,
        Block::SandstoneStairsEast,
        Block::SandstoneSlab,
        Block::SandstoneSlabTop,
        Block::Deepslate,
        Block::CoalOre,
        Block::IronOre,
        Block::CopperOre,
        Block::GoldOre,
        Block::RedstoneOre,
        Block::LapisOre,
        Block::DiamondOre,
        Block::EmeraldOre,
    ];

    #[test]
    fn constants() {
        assert_eq!(MAX_STACK, 64);
        assert_eq!(HOTBAR_SLOTS, 9);
        assert_eq!(INV_SLOTS, 36);
    }

    #[test]
    fn canonical_names_of_non_block_items_are_exact() {
        assert_eq!(Item::Stick.canonical_name(), "minecraft:stick");
        assert_eq!(
            Item::WoodenPickaxe.canonical_name(),
            "minecraft:wooden_pickaxe"
        );
        assert_eq!(
            Item::StonePickaxe.canonical_name(),
            "minecraft:stone_pickaxe"
        );
        assert_eq!(Item::WoodenAxe.canonical_name(), "minecraft:wooden_axe");
        assert_eq!(Item::StoneAxe.canonical_name(), "minecraft:stone_axe");
        assert_eq!(Item::Apple.canonical_name(), "minecraft:apple");
        assert_eq!(Item::Coal.canonical_name(), "minecraft:coal");
        assert_eq!(Item::RawIron.canonical_name(), "minecraft:raw_iron");
        assert_eq!(Item::RawCopper.canonical_name(), "minecraft:raw_copper");
        assert_eq!(Item::RawGold.canonical_name(), "minecraft:raw_gold");
        assert_eq!(Item::Redstone.canonical_name(), "minecraft:redstone");
        assert_eq!(Item::Lapis.canonical_name(), "minecraft:lapis_lazuli");
        assert_eq!(Item::Diamond.canonical_name(), "minecraft:diamond");
        assert_eq!(Item::Emerald.canonical_name(), "minecraft:emerald");
    }

    #[test]
    fn canonical_roundtrip_for_all_items_and_all_blocks() {
        for &item in &NON_BLOCK_ITEMS {
            assert_eq!(
                Item::from_canonical_name(item.canonical_name()),
                Some(item),
                "roundtrip of {:?}",
                item
            );
        }
        for &block in &ALL_BLOCKS {
            let item = Item::Block(block);
            assert_eq!(item.canonical_name(), block.canonical_name());
            assert_eq!(
                Item::from_canonical_name(block.canonical_name()),
                Some(item),
                "roundtrip of {:?}",
                block
            );
        }
        // Crafting table (T2, id 12) maps by its canonical name.
        assert_eq!(
            Item::from_canonical_name("minecraft:crafting_table"),
            Some(Item::Block(Block::CraftingTable))
        );
        // New v0.6 blocks (T1, ids 13-24) map by their pinned canonical names.
        for (name, block) in [
            ("minecraft:sandstone", Block::Sandstone),
            ("minecraft:snow_block", Block::SnowyGrass),
            ("minecraft:cactus", Block::Cactus),
            ("minecraft:deepslate", Block::Deepslate),
            ("minecraft:coal_ore", Block::CoalOre),
            ("minecraft:iron_ore", Block::IronOre),
            ("minecraft:copper_ore", Block::CopperOre),
            ("minecraft:gold_ore", Block::GoldOre),
            ("minecraft:redstone_ore", Block::RedstoneOre),
            ("minecraft:lapis_ore", Block::LapisOre),
            ("minecraft:diamond_ore", Block::DiamondOre),
            ("minecraft:emerald_ore", Block::EmeraldOre),
        ] {
            assert_eq!(block.canonical_name(), name, "canonical of {block:?}");
            assert_eq!(
                Item::from_canonical_name(name),
                Some(Item::Block(block)),
                "from_canonical_name {name}"
            );
        }
        // New v0.6 ore items map by canonical name (lapis item ≠ lapis ore block).
        for (name, item) in [
            ("minecraft:coal", Item::Coal),
            ("minecraft:raw_iron", Item::RawIron),
            ("minecraft:raw_copper", Item::RawCopper),
            ("minecraft:raw_gold", Item::RawGold),
            ("minecraft:redstone", Item::Redstone),
            ("minecraft:lapis_lazuli", Item::Lapis),
            ("minecraft:diamond", Item::Diamond),
            ("minecraft:emerald", Item::Emerald),
        ] {
            assert_eq!(item.canonical_name(), name, "canonical of {item:?}");
            assert_eq!(
                Item::from_canonical_name(name),
                Some(item),
                "from_canonical_name {name}"
            );
        }
        assert_eq!(Item::from_canonical_name("minecraft:nope"), None);
        assert_eq!(Item::from_canonical_name(""), None);
        assert_eq!(Item::from_canonical_name("stick"), None);
    }

    #[test]
    fn icon_tile_block_uses_north_face_and_items_use_fixed_tiles() {
        for &block in &ALL_BLOCKS {
            // The crafting table icon is its West (front) face, pinned below.
            if block == Block::CraftingTable {
                continue;
            }
            assert_eq!(
                Item::Block(block).icon_tile(),
                block.tile(Face::North),
                "icon of {:?} must be the North tile",
                block
            );
        }
        // Crafting table: West/front tile 18, not the North side tile.
        assert_eq!(Item::Block(Block::CraftingTable).icon_tile(), 18);
        assert_eq!(
            Item::Block(Block::CraftingTable).icon_tile(),
            Block::CraftingTable.tile(Face::West)
        );
        assert_ne!(
            Item::Block(Block::CraftingTable).icon_tile(),
            Block::CraftingTable.tile(Face::North)
        );
        // North differs from Top/Bottom for grass and log: proves the face.
        assert_eq!(Item::Block(Block::Grass).icon_tile(), 1);
        assert_ne!(
            Item::Block(Block::Grass).icon_tile(),
            Block::Grass.tile(Face::Top)
        );
        assert_ne!(
            Item::Block(Block::Grass).icon_tile(),
            Block::Grass.tile(Face::Bottom)
        );
        assert_eq!(Item::Block(Block::Log).icon_tile(), 5);
        assert_eq!(Item::Stick.icon_tile(), 13);
        assert_eq!(Item::WoodenPickaxe.icon_tile(), 14);
        assert_eq!(Item::StonePickaxe.icon_tile(), 15);
        assert_eq!(Item::WoodenAxe.icon_tile(), 19);
        assert_eq!(Item::StoneAxe.icon_tile(), 20);
        assert_eq!(Item::Apple.icon_tile(), 21);
        assert_eq!(Item::Coal.icon_tile(), 36);
        assert_eq!(Item::RawIron.icon_tile(), 37);
        assert_eq!(Item::RawCopper.icon_tile(), 38);
        assert_eq!(Item::RawGold.icon_tile(), 39);
        assert_eq!(Item::Redstone.icon_tile(), 40);
        assert_eq!(Item::Lapis.icon_tile(), 41);
        assert_eq!(Item::Diamond.icon_tile(), 42);
        assert_eq!(Item::Emerald.icon_tile(), 43);
    }

    #[test]
    fn max_durability_and_is_tool_tables() {
        assert_eq!(Item::WoodenPickaxe.max_durability(), Some(59));
        assert_eq!(Item::WoodenAxe.max_durability(), Some(59));
        assert_eq!(Item::StonePickaxe.max_durability(), Some(131));
        assert_eq!(Item::StoneAxe.max_durability(), Some(131));
        assert_eq!(Item::Stick.max_durability(), None);
        assert_eq!(Item::Apple.max_durability(), None);
        for ore_item in [
            Item::Coal,
            Item::RawIron,
            Item::RawCopper,
            Item::RawGold,
            Item::Redstone,
            Item::Lapis,
            Item::Diamond,
            Item::Emerald,
        ] {
            assert_eq!(ore_item.max_durability(), None, "{ore_item:?}");
            assert!(!ore_item.is_tool(), "{ore_item:?} is not a tool");
        }
        assert_eq!(Item::Block(Block::Dirt).max_durability(), None);
        assert_eq!(Item::Block(Block::Stone).max_durability(), None);

        for tool in [
            Item::WoodenPickaxe,
            Item::StonePickaxe,
            Item::WoodenAxe,
            Item::StoneAxe,
        ] {
            assert!(tool.is_tool(), "{tool:?} is a tool");
        }
        for non_tool in [
            Item::Stick,
            Item::Apple,
            Item::Block(Block::Dirt),
            Item::Block(Block::Planks),
        ] {
            assert!(!non_tool.is_tool(), "{non_tool:?} is not a tool");
        }
    }

    #[test]
    fn tool_speed_and_correct_tool_tables() {
        // Pickaxes on stone-like blocks.
        assert_eq!(Item::WoodenPickaxe.tool_speed_for(Block::Stone), 2);
        assert_eq!(Item::WoodenPickaxe.tool_speed_for(Block::Cobblestone), 2);
        assert_eq!(Item::StonePickaxe.tool_speed_for(Block::Stone), 4);
        assert_eq!(Item::StonePickaxe.tool_speed_for(Block::Cobblestone), 4);
        assert!(Item::WoodenPickaxe.is_correct_tool_for(Block::Stone));
        assert!(Item::StonePickaxe.is_correct_tool_for(Block::Cobblestone));

        // Pickaxe speeds (wood 2 / stone 4) on Sandstone, Deepslate, all
        // ores; harvest correctness is tier-gated (v0.27 jar audit):
        // wooden pick is wrong-tool for iron-tier+, stone pick for
        // iron-tier above its own (gold/redstone/lapis/diamond/emerald).
        for block in PICKAXE_BLOCKS {
            assert_eq!(Item::WoodenPickaxe.tool_speed_for(block), 2, "{block:?}");
            assert_eq!(Item::StonePickaxe.tool_speed_for(block), 4, "{block:?}");
            let wood_ok = !matches!(
                block,
                Block::IronOre
                    | Block::CopperOre
                    | Block::GoldOre
                    | Block::RedstoneOre
                    | Block::LapisOre
                    | Block::DiamondOre
                    | Block::EmeraldOre
            );
            assert_eq!(
                Item::WoodenPickaxe.is_correct_tool_for(block),
                wood_ok,
                "{block:?} wooden tier"
            );
            let stone_ok = !matches!(
                block,
                Block::GoldOre
                    | Block::RedstoneOre
                    | Block::LapisOre
                    | Block::DiamondOre
                    | Block::EmeraldOre
            );
            assert_eq!(
                Item::StonePickaxe.is_correct_tool_for(block),
                stone_ok,
                "{block:?} stone tier"
            );
            assert!(Item::IronPickaxe.is_correct_tool_for(block), "{block:?}");
        }
        // Axe on ore: speed 1 and incorrect. Hand/non-tool on ore: incorrect.
        for block in ORE_BLOCKS {
            assert_eq!(Item::StoneAxe.tool_speed_for(block), 1, "{block:?}");
            assert!(!Item::StoneAxe.is_correct_tool_for(block), "{block:?}");
            assert_eq!(Item::WoodenAxe.tool_speed_for(block), 1, "{block:?}");
            assert!(!Item::WoodenAxe.is_correct_tool_for(block), "{block:?}");
            assert!(!Item::Stick.is_correct_tool_for(block), "{block:?}");
            assert_eq!(Item::Stick.tool_speed_for(block), 1, "{block:?}");
        }

        // Axes on wood-like blocks.
        for wood in [Block::Log, Block::Planks, Block::CraftingTable] {
            assert_eq!(Item::WoodenAxe.tool_speed_for(wood), 2, "{wood:?}");
            assert_eq!(Item::StoneAxe.tool_speed_for(wood), 4, "{wood:?}");
            assert!(Item::WoodenAxe.is_correct_tool_for(wood), "{wood:?}");
            assert!(Item::StoneAxe.is_correct_tool_for(wood), "{wood:?}");
        }

        // Wrong tool / wrong block ⇒ speed 1, not correct.
        assert_eq!(Item::WoodenPickaxe.tool_speed_for(Block::Log), 1);
        assert!(!Item::WoodenPickaxe.is_correct_tool_for(Block::Log));
        assert_eq!(Item::StonePickaxe.tool_speed_for(Block::Log), 1);
        assert!(!Item::StoneAxe.is_correct_tool_for(Block::Stone));
        assert_eq!(Item::StoneAxe.tool_speed_for(Block::Stone), 1);
        assert_eq!(Item::WoodenAxe.tool_speed_for(Block::Dirt), 1);
        assert!(!Item::WoodenAxe.is_correct_tool_for(Block::Dirt));
        assert_eq!(Item::WoodenPickaxe.tool_speed_for(Block::Planks), 1);
        assert!(!Item::WoodenPickaxe.is_correct_tool_for(Block::CraftingTable));

        // Non-tools are never correct and always speed 1.
        for item in [
            Item::Stick,
            Item::Apple,
            Item::Block(Block::Stone),
            Item::Block(Block::Log),
        ] {
            assert_eq!(item.tool_speed_for(Block::Stone), 1, "{item:?}");
            assert_eq!(item.tool_speed_for(Block::Log), 1, "{item:?}");
            assert!(!item.is_correct_tool_for(Block::Stone), "{item:?}");
            assert!(!item.is_correct_tool_for(Block::Log), "{item:?}");
        }
    }

    #[test]
    fn smelt_fuel_and_food_tables() {
        assert_eq!(smelt_result(Item::RawIron), Some(Item::IronIngot));
        assert_eq!(smelt_result(Item::RawCopper), Some(Item::CopperIngot));
        assert_eq!(smelt_result(Item::RawGold), Some(Item::GoldIngot));
        assert_eq!(
            smelt_result(Item::RawPorkchop),
            Some(Item::CookedPorkchop)
        );
        assert_eq!(
            smelt_result(Item::Block(Block::Cobblestone)),
            Some(Item::Block(Block::Stone))
        );
        assert_eq!(
            smelt_result(Item::Block(Block::Sand)),
            Some(Item::Block(Block::Glass))
        );
        assert_eq!(
            smelt_result(Item::Block(Block::Clay)),
            Some(Item::Block(Block::Terracotta))
        );
        assert_eq!(
            smelt_result(Item::Block(Block::BirchLog)),
            Some(Item::Charcoal)
        );
        assert_eq!(smelt_result(Item::Stick), None);
        assert_eq!(fuel_seconds(Item::Coal), 80.0);
        assert_eq!(fuel_seconds(Item::Charcoal), 80.0);
        assert_eq!(fuel_seconds(Item::Block(Block::Planks)), 15.0);
        assert_eq!(fuel_seconds(Item::Stick), 5.0);
        assert_eq!(fuel_seconds(Item::IronIngot), 0.0);
        assert_eq!(Item::CookedBeef.food_value(), Some((8, 12.8)));
        assert_eq!(Item::Apple.food_value(), Some((4, 2.4)));
        assert_eq!(Item::Stick.food_value(), None);
        assert_eq!(Item::IronSword.attack_damage(), 6.0);
        assert_eq!(Item::IronPickaxe.max_durability(), Some(250));
    }

    #[test]
    fn break_drops_table_complete() {
        let wp = Some(Item::WoodenPickaxe);
        let sp = Some(Item::StonePickaxe);
        let wa = Some(Item::WoodenAxe);
        let sa = Some(Item::StoneAxe);
        let stick = Some(Item::Stick);

        // Unconditional drops (hand or any tool).
        for held in [None, wp, stick] {
            assert_eq!(
                break_drops(Block::Grass, held),
                vec![Item::Block(Block::Dirt)]
            );
            assert_eq!(
                break_drops(Block::Dirt, held),
                vec![Item::Block(Block::Dirt)]
            );
            assert_eq!(
                break_drops(Block::Sand, held),
                vec![Item::Block(Block::Sand)]
            );
        }
        for held in [None, wp, wa, stick] {
            assert_eq!(
                break_drops(Block::Log, held),
                vec![Item::Block(Block::Log)]
            );
            assert_eq!(
                break_drops(Block::Planks, held),
                vec![Item::Block(Block::Planks)]
            );
            assert_eq!(
                break_drops(Block::CraftingTable, held),
                vec![Item::Block(Block::CraftingTable)]
            );
        }

        // Stone / Cobblestone need a correct pickaxe (hand and wrong tools drop nothing).
        for held in [None, wa, sa, stick, Some(Item::Block(Block::Stone))] {
            assert!(break_drops(Block::Stone, held).is_empty(), "{held:?}");
            assert!(
                break_drops(Block::Cobblestone, held).is_empty(),
                "{held:?}"
            );
        }
        for held in [wp, sp] {
            assert_eq!(
                break_drops(Block::Stone, held),
                vec![Item::Block(Block::Cobblestone)]
            );
            assert_eq!(
                break_drops(Block::Cobblestone, held),
                vec![Item::Block(Block::Cobblestone)]
            );
        }

        // Leaves drop nothing with any tool; glass drops nothing.
        for held in [None, wp, sp, wa, sa, stick] {
            assert!(break_drops(Block::Leaves, held).is_empty(), "{held:?}");
            assert!(break_drops(Block::Glass, held).is_empty(), "{held:?}");
        }

        // Sandstone / Deepslate need a correct pickaxe.
        for held in [None, wa, sa, stick] {
            assert!(break_drops(Block::Sandstone, held).is_empty(), "{held:?}");
            assert!(break_drops(Block::Deepslate, held).is_empty(), "{held:?}");
        }
        for held in [wp, sp] {
            assert_eq!(
                break_drops(Block::Sandstone, held),
                vec![Item::Block(Block::Sandstone)]
            );
            assert_eq!(
                break_drops(Block::Deepslate, held),
                vec![Item::Block(Block::Deepslate)]
            );
        }

        // SnowyGrass → Dirt and Cactus → Cactus with bare hand (and any held item).
        for held in [None, wp, wa, stick] {
            assert_eq!(
                break_drops(Block::SnowyGrass, held),
                vec![Item::Block(Block::Dirt)]
            );
            assert_eq!(
                break_drops(Block::Cactus, held),
                vec![Item::Block(Block::Cactus)]
            );
        }

        // Ores: hand/wrong-tool drop nothing; correct pickaxe drops fixed counts.
        let ore_drops: [(Block, Vec<Item>); 8] = [
            (Block::CoalOre, vec![Item::Coal]),
            (Block::IronOre, vec![Item::RawIron]),
            (
                Block::CopperOre,
                vec![Item::RawCopper, Item::RawCopper, Item::RawCopper],
            ),
            (Block::GoldOre, vec![Item::RawGold]),
            (
                Block::RedstoneOre,
                vec![Item::Redstone, Item::Redstone, Item::Redstone, Item::Redstone],
            ),
            (
                Block::LapisOre,
                vec![
                    Item::Lapis,
                    Item::Lapis,
                    Item::Lapis,
                    Item::Lapis,
                    Item::Lapis,
                    Item::Lapis,
                ],
            ),
            (Block::DiamondOre, vec![Item::Diamond]),
            (Block::EmeraldOre, vec![Item::Emerald]),
        ];
        for (ore, expected) in ore_drops {
            for held in [None, wa, sa, stick] {
                assert!(break_drops(ore, held).is_empty(), "{ore:?} held {held:?}");
            }
            // v0.27 harvest tiers: wooden pick only coal-tier and
            // below; stone pick below iron-tier+1; iron pick always.
            let wood_ok = ore == Block::CoalOre;
            let stone_ok = !matches!(
                ore,
                Block::GoldOre
                    | Block::RedstoneOre
                    | Block::LapisOre
                    | Block::DiamondOre
                    | Block::EmeraldOre
            );
            assert_eq!(
                break_drops(ore, wp),
                if wood_ok { expected.clone() } else { Vec::new() },
                "{ore:?} wooden pickaxe"
            );
            assert_eq!(
                break_drops(ore, sp),
                if stone_ok { expected.clone() } else { Vec::new() },
                "{ore:?} stone pickaxe"
            );
            assert_eq!(
                break_drops(ore, Some(Item::IronPickaxe)),
                expected,
                "{ore:?} iron pickaxe"
            );
        }

        // Unbreakable / non-blocks drop nothing.
        for block in [Block::Bedrock, Block::Air, Block::Water] {
            assert!(break_drops(block, None).is_empty(), "{block:?}");
            assert!(break_drops(block, sp).is_empty(), "{block:?}");
        }
    }

    #[test]
    fn piston_drops_bases_not_heads() {
        assert_eq!(
            break_drops(Block::PistonEast, None),
            vec![Item::Block(Block::PistonEast)]
        );
        assert_eq!(
            break_drops(Block::StickyPistonDown, None),
            vec![Item::Block(Block::StickyPistonDown)]
        );
        assert!(break_drops(Block::PistonHeadUp, None).is_empty());
        assert_eq!(
            Item::from_canonical_name("minecraft:piston"),
            Some(Item::Block(Block::PistonNorth))
        );
        assert_eq!(Item::SlimeBall.canonical_name(), "minecraft:slime_ball");
        assert_eq!(Item::SlimeBall.icon_tile(), 115);
    }

    #[test]
    fn item_stack_new_forces_tool_count_one_and_full_durability() {
        assert_eq!(
            ItemStack::new(Item::WoodenPickaxe, 5),
            ItemStack {
                item: Item::WoodenPickaxe,
                count: 1,
                durability: Some(59),
            }
        );
        // Tool with count 0 is treated as 1.
        assert_eq!(
            ItemStack::new(Item::StoneAxe, 0),
            ItemStack {
                item: Item::StoneAxe,
                count: 1,
                durability: Some(131),
            }
        );
        // Non-tools keep the given count and no durability.
        assert_eq!(
            ItemStack::new(Item::Block(Block::Dirt), 7),
            ItemStack {
                item: Item::Block(Block::Dirt),
                count: 7,
                durability: None,
            }
        );
        assert_eq!(ItemStack::new(Item::Stick, 0).count, 0);
        assert_eq!(ItemStack::new(Item::Stick, 0).durability, None);

        assert!(ItemStack::new(Item::StonePickaxe, 1).is_tool_stack());
        assert!(!ItemStack::new(Item::Apple, 3).is_tool_stack());
        assert!(!ItemStack::new(Item::Block(Block::Log), 3).is_tool_stack());
    }

    #[test]
    fn new_and_default_are_empty_with_selected_zero() {
        let inv = Inventory::new();
        assert_eq!(inv.selected, 0);
        assert!(inv.slots.iter().all(|s| s.is_none()));
        assert_eq!(Inventory::default(), inv);
    }

    #[test]
    fn add_item_70_dirt_to_empty_gives_64_and_6_no_leftover() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 70), 0);
        assert_eq!(inv.slots[0], blk(Block::Dirt, 64));
        assert_eq!(inv.slots[1], blk(Block::Dirt, 6));
        assert!(inv.slots[2..].iter().all(|s| s.is_none()));
    }

    #[test]
    fn add_item_zero_returns_zero_and_changes_nothing() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 0), 0);
        assert_eq!(inv.add_item(Item::WoodenPickaxe, 0), 0);
        assert!(inv.slots.iter().all(|s| s.is_none()));
    }

    #[test]
    fn add_item_tops_up_existing_partial_stack_first_then_new_slot() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 10), 0);
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 60), 0);
        assert_eq!(inv.slots[0], blk(Block::Dirt, 64));
        assert_eq!(inv.slots[1], blk(Block::Dirt, 6));
    }

    #[test]
    fn add_item_block_stacks_to_64_before_opening_new_slot() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 63), 0);
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 1), 0);
        assert_eq!(inv.slots[0], blk(Block::Stone, 64));
        assert_eq!(inv.slots[1], None);
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 1), 0);
        assert_eq!(inv.slots[1], blk(Block::Stone, 1));
    }

    #[test]
    fn add_item_tools_never_stack_each_takes_own_slot_at_full_durability() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::WoodenPickaxe, 2), 0);
        assert_eq!(inv.slots[0], stack(Item::WoodenPickaxe, 1));
        assert_eq!(inv.slots[1], stack(Item::WoodenPickaxe, 1));
        assert_eq!(
            inv.slots[0].unwrap().durability,
            Some(59),
            "tools enter at full durability"
        );
        assert_eq!(inv.slots[2], None);
        // Adding a third pickaxe does not top up an existing tool stack.
        assert_eq!(inv.add_item(Item::WoodenPickaxe, 1), 0);
        assert_eq!(inv.slots[2], stack(Item::WoodenPickaxe, 1));
    }

    #[test]
    fn add_item_never_stacks_onto_a_stack_with_durability() {
        let mut inv = Inventory::new();
        // Manually filed stack carrying a durability value: never a stacking target.
        inv.slots[1] = Some(ItemStack {
            item: Item::Block(Block::Dirt),
            count: 10,
            durability: Some(5),
        });
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 60), 0);
        assert_eq!(
            inv.slots[1],
            Some(ItemStack {
                item: Item::Block(Block::Dirt),
                count: 10,
                durability: Some(5),
            }),
            "durability-carrying stack must be untouched"
        );
        assert_eq!(inv.slots[0], blk(Block::Dirt, 60));
    }

    #[test]
    fn add_item_to_full_inventory_returns_leftover_and_changes_nothing() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 36 * 64), 0);
        assert!(inv.slots.iter().all(|s| *s == blk(Block::Stone, 64)));
        let before = inv.clone();
        assert_eq!(inv.add_item(Item::Block(Block::Stone), 1), 1);
        assert_eq!(inv, before);
        // Tools cannot enter a full inventory either.
        assert_eq!(inv.add_item(Item::WoodenPickaxe, 2), 2);
        assert_eq!(inv, before);
    }

    #[test]
    fn add_item_fills_existing_stacks_before_empty_slots_even_if_empty_comes_first() {
        let mut inv = Inventory::new();
        inv.slots[0] = None;
        inv.slots[1] = blk(Block::Dirt, 10);
        inv.slots[2] = blk(Block::Stone, 5);
        assert_eq!(inv.add_item(Item::Block(Block::Dirt), 60), 0);
        // Existing Dirt stack topped up to 64 first, remainder opens slot 0 (first empty).
        assert_eq!(inv.slots[1], blk(Block::Dirt, 64));
        assert_eq!(inv.slots[0], blk(Block::Dirt, 6));
        assert_eq!(inv.slots[2], blk(Block::Stone, 5));
    }

    #[test]
    fn count_of_sums_all_stacks_of_item() {
        let mut inv = Inventory::new();
        inv.slots[0] = blk(Block::Dirt, 64);
        inv.slots[5] = blk(Block::Dirt, 6);
        inv.slots[9] = blk(Block::Stone, 12);
        inv.slots[10] = stack(Item::WoodenPickaxe, 1);
        inv.slots[11] = stack(Item::WoodenPickaxe, 1);
        inv.slots[12] = stack(Item::Stick, 3);
        assert_eq!(inv.count_of(Item::Block(Block::Dirt)), 70);
        assert_eq!(inv.count_of(Item::Block(Block::Stone)), 12);
        assert_eq!(inv.count_of(Item::WoodenPickaxe), 2);
        assert_eq!(inv.count_of(Item::Stick), 3);
        assert_eq!(inv.count_of(Item::Apple), 0);
    }

    #[test]
    fn take_selected_returns_whole_stack_and_empties_slot() {
        let mut inv = Inventory::new();
        inv.slots[2] = blk(Block::Grass, 2);
        inv.set_selected(2);
        assert_eq!(inv.selected_stack(), blk(Block::Grass, 2));
        assert_eq!(inv.take_selected(), blk(Block::Grass, 2));
        assert_eq!(inv.slots[2], None);
        assert_eq!(inv.take_selected(), None);
    }

    #[test]
    fn take_selected_returns_whole_tool_stack_with_its_durability() {
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemStack {
            item: Item::StonePickaxe,
            count: 1,
            durability: Some(17),
        });
        assert_eq!(
            inv.take_selected(),
            Some(ItemStack {
                item: Item::StonePickaxe,
                count: 1,
                durability: Some(17),
            })
        );
        assert_eq!(inv.slots[0], None);
    }

    #[test]
    fn take_selected_on_empty_slot_returns_none() {
        let mut inv = Inventory::new();
        assert_eq!(inv.take_selected(), None);
        assert_eq!(inv.selected_stack(), None);
    }

    #[test]
    fn take_selected_on_zero_count_stack_returns_none_and_clears_slot() {
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemStack {
            item: Item::Block(Block::Dirt),
            count: 0,
            durability: None,
        });
        assert_eq!(inv.take_selected(), None);
        assert_eq!(inv.slots[0], None);
    }

    #[test]
    fn decrement_selected_decrements_block_and_empties_at_zero() {
        let mut inv = Inventory::new();
        inv.slots[2] = blk(Block::Grass, 2);
        inv.set_selected(2);
        assert_eq!(inv.decrement_selected(), Some(Item::Block(Block::Grass)));
        assert_eq!(inv.slots[2], blk(Block::Grass, 1));
        assert_eq!(inv.decrement_selected(), Some(Item::Block(Block::Grass)));
        assert_eq!(inv.slots[2], None);
        assert_eq!(inv.decrement_selected(), None);
    }

    #[test]
    fn decrement_selected_tool_exits_whole_and_empties_slot() {
        let mut inv = Inventory::new();
        inv.slots[1] = stack(Item::WoodenAxe, 1);
        inv.set_selected(1);
        assert_eq!(inv.decrement_selected(), Some(Item::WoodenAxe));
        assert_eq!(inv.slots[1], None);
        assert_eq!(inv.decrement_selected(), None);
    }

    #[test]
    fn decrement_selected_on_empty_and_zero_count() {
        let mut inv = Inventory::new();
        assert_eq!(inv.decrement_selected(), None);
        inv.slots[0] = Some(ItemStack {
            item: Item::Block(Block::Dirt),
            count: 0,
            durability: None,
        });
        assert_eq!(inv.decrement_selected(), None);
        assert_eq!(inv.slots[0], None);
    }

    #[test]
    fn decrement_selected_consumes_only_selected_hotbar_slot() {
        let mut inv = Inventory::new();
        inv.slots[0] = blk(Block::Dirt, 10);
        inv.slots[1] = blk(Block::Dirt, 10);
        inv.slots[20] = blk(Block::Dirt, 10);
        inv.set_selected(1);
        assert_eq!(
            inv.decrement_selected(),
            Some(Item::Block(Block::Dirt))
        );
        assert_eq!(inv.slots[0], blk(Block::Dirt, 10));
        assert_eq!(inv.slots[1], blk(Block::Dirt, 9));
        assert_eq!(inv.slots[20], blk(Block::Dirt, 10));
    }

    #[test]
    fn damage_selected_tool_59_hits_breaks_on_the_last_one() {
        let mut inv = Inventory::new();
        inv.slots[0] = stack(Item::WoodenPickaxe, 1);
        assert_eq!(inv.selected_stack().unwrap().durability, Some(59));
        for hit in 1..59u16 {
            assert!(!inv.damage_selected_tool(), "hit {hit} must not break yet");
            assert_eq!(
                inv.selected_stack().unwrap().durability,
                Some(59 - hit),
                "after hit {hit}"
            );
        }
        // 59th hit: durability reaches zero, stack is removed, returns true.
        assert!(inv.damage_selected_tool());
        assert_eq!(inv.slots[0], None);
        assert!(!inv.damage_selected_tool(), "empty slot stays false");
    }

    #[test]
    fn damage_selected_tool_on_non_tool_and_empty_is_false_and_changes_nothing() {
        let mut inv = Inventory::new();
        assert!(!inv.damage_selected_tool());
        inv.slots[3] = blk(Block::Dirt, 4);
        inv.slots[4] = stack(Item::Stick, 2);
        inv.set_selected(3);
        let before = inv.clone();
        assert!(!inv.damage_selected_tool());
        assert_eq!(inv, before);
        inv.set_selected(4);
        assert!(!inv.damage_selected_tool());
        assert_eq!(inv.slots[4], stack(Item::Stick, 2));
    }

    #[test]
    fn damage_selected_tool_with_one_durability_breaks_immediately() {
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemStack {
            item: Item::StoneAxe,
            count: 1,
            durability: Some(1),
        });
        assert!(inv.damage_selected_tool());
        assert_eq!(inv.slots[0], None);
    }

    #[test]
    fn set_selected_ignores_idx_at_or_above_hotbar_size() {
        let mut inv = Inventory::new();
        inv.set_selected(8);
        assert_eq!(inv.selected, 8);
        inv.set_selected(9);
        assert_eq!(inv.selected, 8);
        inv.set_selected(999);
        assert_eq!(inv.selected, 8);
        inv.set_selected(0);
        assert_eq!(inv.selected, 0);
    }

    #[test]
    fn swap_slots_swaps_hotbar_and_backpack_and_ignores_out_of_bounds() {
        let mut inv = Inventory::new();
        inv.slots[1] = blk(Block::Dirt, 3);
        inv.slots[20] = blk(Block::Stone, 7);
        inv.swap_slots(1, 20);
        assert_eq!(inv.slots[1], blk(Block::Stone, 7));
        assert_eq!(inv.slots[20], blk(Block::Dirt, 3));
        let before = inv.clone();
        inv.swap_slots(36, 1);
        inv.swap_slots(1, 36);
        inv.swap_slots(999, 1);
        inv.swap_slots(1, 999);
        inv.swap_slots(999, 1000);
        assert_eq!(inv, before);
    }

    #[test]
    fn from_saved_clamps_non_tool_counts_above_max_stack_and_drops_durability() {
        let inv = Inventory::from_saved(&[Some((Item::Block(Block::Dirt), 200, None))]);
        assert_eq!(inv.slots[0], blk(Block::Dirt, 64));
        assert_eq!(
            inv.to_saved()[0],
            Some((Item::Block(Block::Dirt), 64, None))
        );
        // A stray durability on a non-tool is normalized away.
        let inv = Inventory::from_saved(&[Some((Item::Block(Block::Dirt), 5, Some(7)))]);
        assert_eq!(inv.slots[0], blk(Block::Dirt, 5));
    }

    #[test]
    fn from_saved_tool_forces_count_one_and_clamps_durability() {
        // None durability ⇒ full.
        let inv = Inventory::from_saved(&[Some((Item::WoodenPickaxe, 9, None))]);
        assert_eq!(inv.slots[0], stack(Item::WoodenPickaxe, 1));
        // In-range durability preserved, count forced to 1.
        let inv = Inventory::from_saved(&[Some((Item::StoneAxe, 4, Some(42)))]);
        assert_eq!(
            inv.slots[0],
            Some(ItemStack {
                item: Item::StoneAxe,
                count: 1,
                durability: Some(42),
            })
        );
        // Above max clamps to max; zero clamps to 1.
        let inv = Inventory::from_saved(&[Some((Item::StonePickaxe, 1, Some(999)))]);
        assert_eq!(inv.slots[0].unwrap().durability, Some(131));
        let inv = Inventory::from_saved(&[Some((Item::WoodenAxe, 1, Some(0)))]);
        assert_eq!(inv.slots[0].unwrap().durability, Some(1));
    }

    #[test]
    fn to_saved_from_saved_roundtrip_preserves_stacks_and_durability() {
        let mut inv = Inventory::new();
        inv.slots[0] = blk(Block::Dirt, 64);
        inv.slots[3] = blk(Block::Stone, 6);
        inv.slots[4] = Some(ItemStack {
            item: Item::WoodenPickaxe,
            count: 1,
            durability: Some(17),
        });
        inv.slots[35] = blk(Block::Glass, 1);
        let saved = inv.to_saved();
        assert_eq!(saved.len(), 36);
        assert_eq!(saved[0], Some((Item::Block(Block::Dirt), 64, None)));
        assert_eq!(saved[4], Some((Item::WoodenPickaxe, 1, Some(17))));
        assert_eq!(saved[1], None);
        let restored = Inventory::from_saved(&saved);
        assert_eq!(restored.slots, inv.slots);
        assert_eq!(restored.selected, 0);
    }

    #[test]
    fn from_saved_pads_truncates_and_ignores_zero_counts() {
        // Padding: short input (old-save shape: block item, durability None).
        let short =
            Inventory::from_saved(&[Some((Item::Block(Block::Dirt), 5, None))]);
        assert_eq!(short.slots[0], blk(Block::Dirt, 5));
        assert!(short.slots[1..].iter().all(|s| s.is_none()));

        // Zero counts become empty slots, for blocks and tools alike.
        let zeroes = Inventory::from_saved(&[
            Some((Item::Block(Block::Dirt), 0, None)),
            Some((Item::WoodenPickaxe, 0, Some(59))),
            None,
        ]);
        assert_eq!(zeroes.slots[0], None);
        assert_eq!(zeroes.slots[1], None);
        assert_eq!(zeroes.slots[2], None);

        // Truncation: long input keeps first 36 only.
        let long: Vec<Option<(Item, u8, Option<u16>)>> =
            (0..40).map(|_| Some((Item::Block(Block::Dirt), 1, None))).collect();
        let truncated = Inventory::from_saved(&long);
        assert_eq!(truncated.slots.len(), 36);
        assert!(truncated.slots.iter().all(|s| *s == blk(Block::Dirt, 1)));
    }
}
