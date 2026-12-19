/// A face of a block cube. World convention: x = east, y = up, z = south.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Top,
    Bottom,
    North,
    South,
    East,
    West,
}

impl Face {
    pub fn normal(self) -> [i32; 3] {
        match self {
            Face::Top => [0, 1, 0],
            Face::Bottom => [0, -1, 0],
            Face::North => [0, 0, -1],
            Face::South => [0, 0, 1],
            Face::East => [1, 0, 0],
            Face::West => [-1, 0, 0],
        }
    }
}

/// Block kinds. Declaration order is fixed: it defines the ids 0..=24.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    Air,
    Grass,
    Dirt,
    Stone,
    Planks,
    Log,
    Leaves,
    Sand,
    Glass,
    Water,
    Bedrock,
    Cobblestone,
    CraftingTable,
    Sandstone,
    SnowyGrass,
    Cactus,
    Deepslate,
    CoalOre,
    IronOre,
    CopperOre,
    GoldOre,
    RedstoneOre,
    LapisOre,
    DiamondOre,
    EmeraldOre,
    // v0.13 batch (ids 25..=47, append-only for save compatibility).
    StoneBricks,
    Pumpkin,
    Melon,
    Bookshelf,
    HayBale,
    Terracotta,
    WhiteWool,
    RedWool,
    Glowstone,
    QuartzBlock,
    PurpurBlock,
    EndStone,
    Obsidian,
    Netherrack,
    SoulSand,
    Gravel,
    Clay,
    Tnt,
    BirchLog,
    BirchPlanks,
    SpruceLog,
    SprucePlanks,
    Ice,
    Furnace,
    // v0.20 stairs/slabs (facing encoded as variants; ids 49..=60).
    OakStairsNorth,
    OakStairsSouth,
    OakStairsWest,
    OakStairsEast,
    CobbleStairsNorth,
    CobbleStairsSouth,
    CobbleStairsWest,
    CobbleStairsEast,
    OakSlab,
    OakSlabTop,
    CobbleSlab,
    CobbleSlabTop,
    OakFence,
    BirchFence,
    SpruceFence,
    CobblestoneWall,
    // v0.22 doors/trapdoors/candles (ids 65..=79; doors carry lower/upper
    // halves, trapdoors bottom/top halves, like slabs).
    OakDoorLower,
    OakDoorUpper,
    SpruceDoorLower,
    SpruceDoorUpper,
    BirchDoorLower,
    BirchDoorUpper,
    OakTrapdoor,
    OakTrapdoorTop,
    SpruceTrapdoor,
    SpruceTrapdoorTop,
    BirchTrapdoor,
    BirchTrapdoorTop,
    Candle,
    WhiteCandle,
    OrangeCandle,
    // v0.23 open/lit states (ids 80..=94), toggled by right-click use.
    OakDoorLowerOpen,
    OakDoorUpperOpen,
    SpruceDoorLowerOpen,
    SpruceDoorUpperOpen,
    BirchDoorLowerOpen,
    BirchDoorUpperOpen,
    OakTrapdoorOpen,
    OakTrapdoorTopOpen,
    SpruceTrapdoorOpen,
    SpruceTrapdoorTopOpen,
    BirchTrapdoorOpen,
    BirchTrapdoorTopOpen,
    CandleLit,
    WhiteCandleLit,
    OrangeCandleLit,
    // v0.25 power basics (ids 95..=101): lever off/on, redstone torch,
    // stone/wooden buttons off/pressed. Sources power adjacent
    // doors/trapdoors open (see main::cell_powered).
    Lever,
    LeverOn,
    RedstoneTorch,
    StoneButton,
    StoneButtonPressed,
    WoodenButton,
    WoodenButtonPressed,
    // v0.26 redstone dust + pressure plates (ids 102..=106). Dust power
    // levels live in World::dust_power (recomputed from sources).
    RedstoneDust,
    StonePressurePlate,
    StonePressurePlatePressed,
    WoodenPressurePlate,
    WoodenPressurePlatePressed,
    // v0.28 pistons (ids 107..=124): base variants carry facing like
    // stairs (N/S/W/E/Up/Down); heads share one variant per facing
    // (sticky vs plain is the base's business).
    PistonNorth,
    PistonSouth,
    PistonWest,
    PistonEast,
    PistonUp,
    PistonDown,
    StickyPistonNorth,
    StickyPistonSouth,
    StickyPistonWest,
    StickyPistonEast,
    StickyPistonUp,
    StickyPistonDown,
    PistonHeadNorth,
    PistonHeadSouth,
    PistonHeadWest,
    PistonHeadEast,
    PistonHeadUp,
    PistonHeadDown,
    // v0.29 repeaters (ids 125..=132): Off/On pairs per facing;
    // facing = output direction, delay 1-4 stored in the World map.
    RepeaterNorth,
    RepeaterNorthOn,
    RepeaterSouth,
    RepeaterSouthOn,
    RepeaterWest,
    RepeaterWestOn,
    RepeaterEast,
    RepeaterEastOn,
    // v0.35 chests (ids 133..=136): variant = the direction the front
    // (latch side) faces, like stairs. Contents live in World chests
    // map (see world.rs), not in the block id.
    ChestNorth,
    ChestSouth,
    ChestWest,
    ChestEast,
    // v0.35.2 comparator (ids 137..=152): per facing groups of 4
    // (CompareOff, CompareOn, SubtractOff, SubtractOn); facing =
    // OUTPUT direction, mode toggled by right-click (like repeater
    // delay). Redstone lamp (ids 153..=154).
    ComparatorNorth,
    ComparatorNorthOn,
    ComparatorNorthSubtract,
    ComparatorNorthSubtractOn,
    ComparatorSouth,
    ComparatorSouthOn,
    ComparatorSouthSubtract,
    ComparatorSouthSubtractOn,
    ComparatorWest,
    ComparatorWestOn,
    ComparatorWestSubtract,
    ComparatorWestSubtractOn,
    ComparatorEast,
    ComparatorEastOn,
    ComparatorEastSubtract,
    ComparatorEastSubtractOn,
    RedstoneLamp,
    RedstoneLampOn,
    // v0.35.3 barrel (id 155): single variant (top always up);
    // contents reuse the chest storage map.
    Barrel,
    // v0.35.7 trapped chests (ids 172..=175): chest variants
    // that emit a comparator signal while open (never pair).
    TrappedChestNorth,
    TrappedChestSouth,
    TrappedChestWest,
    TrappedChestEast,
    // v0.35.4 beds (ids 156..=171): color x foot/head x facing.
    BedWhiteFootNorth,
    BedWhiteFootSouth,
    BedWhiteFootWest,
    BedWhiteFootEast,
    BedWhiteHeadNorth,
    BedWhiteHeadSouth,
    BedWhiteHeadWest,
    BedWhiteHeadEast,
    BedRedFootNorth,
    BedRedFootSouth,
    BedRedFootWest,
    BedRedFootEast,
    BedRedHeadNorth,
    BedRedHeadSouth,
    BedRedHeadWest,
    BedRedHeadEast,
    // beta.4b cave blocks (ids 176..=178, append-only): sculk in
    // deep dark, moss in lush caves, dripstone in dripstone caves.
    Sculk,
    MossBlock,
    DripstoneBlock,
    // beta.5.4 flint-and-steel fire (id 179): placed on solid
    // faces, emits light 15, no drop. Burnout/spread land later.
    Fire,
    JungleLog,
    JungleWood,
    JunglePlanks,
    JungleStairsNorth,
    JungleStairsSouth,
    JungleStairsWest,
    JungleStairsEast,
    JungleSlab,
    JungleSlabTop,
    JungleFence,
    JungleDoorLower,
    JungleDoorUpper,
    JungleTrapdoor,
    JungleTrapdoorTop,
    Granite,
    PolishedGranite,
    Diorite,
    PolishedDiorite,
    Andesite,
    PolishedAndesite,
    Tuff,
    Calcite,
    RedSand,
    RedSandstone,
    SmoothStone,
    CobbedDeepslate,
    PolishedDeepslate,
    DeepslateBricks,
    DeepslateTiles,
    Lava,
    SnowBlock,
    CoarseDirt,
    PackedIce,
    PowderSnow,
    WhiteTerracotta,
    OrangeTerracotta,
    YellowTerracotta,
    RedTerracotta,
    BrownTerracotta,
    LightGrayTerracotta,
    Mud,
    Podzol,
    Mycelium,
    DeepslateIronOre,
    RawIronBlock,
    RawCopperBlock,
    DeepslateCoalOre,
    DeepslateCopperOre,
    DeepslateGoldOre,
    DeepslateRedstoneOre,
    DeepslateLapisOre,
    DeepslateDiamondOre,
    DeepslateEmeraldOre,
    InfestedStone,
    InfestedDeepslate,
    DarkOakPlanks,
    DarkOakFence,
    Rail,
    Cobweb,
    GlowLichen,
    PointedDripstone,
    AmethystBlock,
    BuddingAmethyst,
    AmethystCluster,
    SmallAmethystBud,
    MediumAmethystBud,
    LargeAmethystBud,
    SmoothBasalt,
    ChiseledSandstone,
    CutSandstone,
    SandstoneStairsNorth,
    SandstoneStairsSouth,
    SandstoneStairsWest,
    SandstoneStairsEast,
    SandstoneSlab,
    SandstoneSlabTop,
    // v1.1.3: blocks generated from the 1.21.11 jar registry (see
    // `block_data`): the payload indexes the generated name/tile tables.
    Other(u16),
}

/// 1:1 render layer of a block (Java `BlockRenderLayer`): drives which
/// chunk buffer the mesher emits into and which pipeline draws it.
/// `Solid` writes depth and never blends; `Cutout` alpha-tests
/// (`fs_main_cutout` discards texels below 0.5) but still writes depth,
/// so a chest/torch/door occludes its own far faces like Java;
/// `Translucent` blends without depth writes (water, glass, ice only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderLayer {
    Solid,
    Cutout,
    Translucent,
}

impl Block {
    pub fn from_id(id: u16) -> Block {
        match id {
            0 => Block::Air,
            1 => Block::Grass,
            2 => Block::Dirt,
            3 => Block::Stone,
            4 => Block::Planks,
            5 => Block::Log,
            6 => Block::Leaves,
            7 => Block::Sand,
            8 => Block::Glass,
            9 => Block::Water,
            10 => Block::Bedrock,
            11 => Block::Cobblestone,
            12 => Block::CraftingTable,
            13 => Block::Sandstone,
            14 => Block::SnowyGrass,
            15 => Block::Cactus,
            16 => Block::Deepslate,
            17 => Block::CoalOre,
            18 => Block::IronOre,
            19 => Block::CopperOre,
            20 => Block::GoldOre,
            21 => Block::RedstoneOre,
            22 => Block::LapisOre,
            23 => Block::DiamondOre,
            24 => Block::EmeraldOre,
            25 => Block::StoneBricks,
            26 => Block::Pumpkin,
            27 => Block::Melon,
            28 => Block::Bookshelf,
            29 => Block::HayBale,
            30 => Block::Terracotta,
            31 => Block::WhiteWool,
            32 => Block::RedWool,
            33 => Block::Glowstone,
            34 => Block::QuartzBlock,
            35 => Block::PurpurBlock,
            36 => Block::EndStone,
            37 => Block::Obsidian,
            38 => Block::Netherrack,
            39 => Block::SoulSand,
            40 => Block::Gravel,
            41 => Block::Clay,
            42 => Block::Tnt,
            43 => Block::BirchLog,
            44 => Block::BirchPlanks,
            45 => Block::SpruceLog,
            46 => Block::SprucePlanks,
            47 => Block::Ice,
            48 => Block::Furnace,
            49 => Block::OakStairsNorth,
            50 => Block::OakStairsSouth,
            51 => Block::OakStairsWest,
            52 => Block::OakStairsEast,
            53 => Block::CobbleStairsNorth,
            54 => Block::CobbleStairsSouth,
            55 => Block::CobbleStairsWest,
            56 => Block::CobbleStairsEast,
            57 => Block::OakSlab,
            58 => Block::OakSlabTop,
            59 => Block::CobbleSlab,
            60 => Block::CobbleSlabTop,
            61 => Block::OakFence,
            62 => Block::BirchFence,
            63 => Block::SpruceFence,
            64 => Block::CobblestoneWall,
            65 => Block::OakDoorLower,
            66 => Block::OakDoorUpper,
            67 => Block::SpruceDoorLower,
            68 => Block::SpruceDoorUpper,
            69 => Block::BirchDoorLower,
            70 => Block::BirchDoorUpper,
            71 => Block::OakTrapdoor,
            72 => Block::OakTrapdoorTop,
            73 => Block::SpruceTrapdoor,
            74 => Block::SpruceTrapdoorTop,
            75 => Block::BirchTrapdoor,
            76 => Block::BirchTrapdoorTop,
            77 => Block::Candle,
            78 => Block::WhiteCandle,
            79 => Block::OrangeCandle,
            80 => Block::OakDoorLowerOpen,
            81 => Block::OakDoorUpperOpen,
            82 => Block::SpruceDoorLowerOpen,
            83 => Block::SpruceDoorUpperOpen,
            84 => Block::BirchDoorLowerOpen,
            85 => Block::BirchDoorUpperOpen,
            86 => Block::OakTrapdoorOpen,
            87 => Block::OakTrapdoorTopOpen,
            88 => Block::SpruceTrapdoorOpen,
            89 => Block::SpruceTrapdoorTopOpen,
            90 => Block::BirchTrapdoorOpen,
            91 => Block::BirchTrapdoorTopOpen,
            92 => Block::CandleLit,
            93 => Block::WhiteCandleLit,
            94 => Block::OrangeCandleLit,
            95 => Block::Lever,
            96 => Block::LeverOn,
            97 => Block::RedstoneTorch,
            98 => Block::StoneButton,
            99 => Block::StoneButtonPressed,
            100 => Block::WoodenButton,
            101 => Block::WoodenButtonPressed,
            102 => Block::RedstoneDust,
            103 => Block::StonePressurePlate,
            104 => Block::StonePressurePlatePressed,
            105 => Block::WoodenPressurePlate,
            106 => Block::WoodenPressurePlatePressed,
            107 => Block::PistonNorth,
            108 => Block::PistonSouth,
            109 => Block::PistonWest,
            110 => Block::PistonEast,
            111 => Block::PistonUp,
            112 => Block::PistonDown,
            113 => Block::StickyPistonNorth,
            114 => Block::StickyPistonSouth,
            115 => Block::StickyPistonWest,
            116 => Block::StickyPistonEast,
            117 => Block::StickyPistonUp,
            118 => Block::StickyPistonDown,
            119 => Block::PistonHeadNorth,
            120 => Block::PistonHeadSouth,
            121 => Block::PistonHeadWest,
            122 => Block::PistonHeadEast,
            123 => Block::PistonHeadUp,
            124 => Block::PistonHeadDown,
            125 => Block::RepeaterNorth,
            126 => Block::RepeaterNorthOn,
            127 => Block::RepeaterSouth,
            128 => Block::RepeaterSouthOn,
            129 => Block::RepeaterWest,
            130 => Block::RepeaterWestOn,
            131 => Block::RepeaterEast,
            132 => Block::RepeaterEastOn,
            133 => Block::ChestNorth,
            134 => Block::ChestSouth,
            135 => Block::ChestWest,
            136 => Block::ChestEast,
            137 => Block::ComparatorNorth,
            138 => Block::ComparatorNorthOn,
            139 => Block::ComparatorNorthSubtract,
            140 => Block::ComparatorNorthSubtractOn,
            141 => Block::ComparatorSouth,
            142 => Block::ComparatorSouthOn,
            143 => Block::ComparatorSouthSubtract,
            144 => Block::ComparatorSouthSubtractOn,
            145 => Block::ComparatorWest,
            146 => Block::ComparatorWestOn,
            147 => Block::ComparatorWestSubtract,
            148 => Block::ComparatorWestSubtractOn,
            149 => Block::ComparatorEast,
            150 => Block::ComparatorEastOn,
            151 => Block::ComparatorEastSubtract,
            152 => Block::ComparatorEastSubtractOn,
            153 => Block::RedstoneLamp,
            154 => Block::RedstoneLampOn,
            155 => Block::Barrel,
            172 => Block::TrappedChestNorth,
            173 => Block::TrappedChestSouth,
            174 => Block::TrappedChestWest,
            175 => Block::TrappedChestEast,
            156 => Block::BedWhiteFootNorth,
            157 => Block::BedWhiteFootSouth,
            158 => Block::BedWhiteFootWest,
            159 => Block::BedWhiteFootEast,
            160 => Block::BedWhiteHeadNorth,
            161 => Block::BedWhiteHeadSouth,
            162 => Block::BedWhiteHeadWest,
            163 => Block::BedWhiteHeadEast,
            164 => Block::BedRedFootNorth,
            165 => Block::BedRedFootSouth,
            166 => Block::BedRedFootWest,
            167 => Block::BedRedFootEast,
            168 => Block::BedRedHeadNorth,
            169 => Block::BedRedHeadSouth,
            170 => Block::BedRedHeadWest,
            171 => Block::BedRedHeadEast,
            176 => Block::Sculk,
            177 => Block::MossBlock,
            178 => Block::DripstoneBlock,
            179 => Block::Fire,
            180 => Block::JungleLog,
            181 => Block::JungleWood,
            182 => Block::JunglePlanks,
            183 => Block::JungleStairsNorth,
            184 => Block::JungleStairsSouth,
            185 => Block::JungleStairsWest,
            186 => Block::JungleStairsEast,
            187 => Block::JungleSlab,
            188 => Block::JungleSlabTop,
            189 => Block::JungleFence,
            190 => Block::JungleDoorLower,
            191 => Block::JungleDoorUpper,
            192 => Block::JungleTrapdoor,
            193 => Block::JungleTrapdoorTop,
            194 => Block::Granite,
            195 => Block::PolishedGranite,
            196 => Block::Diorite,
            197 => Block::PolishedDiorite,
            198 => Block::Andesite,
            199 => Block::PolishedAndesite,
            200 => Block::Tuff,
            201 => Block::Calcite,
            202 => Block::RedSand,
            203 => Block::RedSandstone,
            204 => Block::SmoothStone,
            205 => Block::CobbedDeepslate,
            206 => Block::PolishedDeepslate,
            207 => Block::DeepslateBricks,
            208 => Block::DeepslateTiles,
            209 => Block::Lava,
            210 => Block::SnowBlock,
            211 => Block::CoarseDirt,
            212 => Block::PackedIce,
            213 => Block::PowderSnow,
            214 => Block::WhiteTerracotta,
            215 => Block::OrangeTerracotta,
            216 => Block::YellowTerracotta,
            217 => Block::RedTerracotta,
            218 => Block::BrownTerracotta,
            219 => Block::LightGrayTerracotta,
            220 => Block::Mud,
            221 => Block::Podzol,
            222 => Block::Mycelium,
            223 => Block::DeepslateIronOre,
            224 => Block::RawIronBlock,
            225 => Block::RawCopperBlock,
            226 => Block::DeepslateCoalOre,
            227 => Block::DeepslateCopperOre,
            228 => Block::DeepslateGoldOre,
            229 => Block::DeepslateRedstoneOre,
            230 => Block::DeepslateLapisOre,
            231 => Block::DeepslateDiamondOre,
            232 => Block::DeepslateEmeraldOre,
            233 => Block::InfestedStone,
            234 => Block::InfestedDeepslate,
            235 => Block::DarkOakPlanks,
            236 => Block::DarkOakFence,
            237 => Block::Rail,
            238 => Block::Cobweb,
            239 => Block::GlowLichen,
            240 => Block::PointedDripstone,
            241 => Block::AmethystBlock,
            242 => Block::BuddingAmethyst,
            243 => Block::AmethystCluster,
            244 => Block::SmallAmethystBud,
            245 => Block::MediumAmethystBud,
            246 => Block::LargeAmethystBud,
            247 => Block::SmoothBasalt,
            248 => Block::ChiseledSandstone,
            249 => Block::CutSandstone,
            250 => Block::SandstoneStairsNorth,
            251 => Block::SandstoneStairsSouth,
            252 => Block::SandstoneStairsWest,
            253 => Block::SandstoneStairsEast,
            254 => Block::SandstoneSlab,
            255 => Block::SandstoneSlabTop,
            id if (id as usize) < 256 + crate::block_data::GENERATED_BLOCK_NAMES.len() => {
                Block::Other(id - 256)
            }
            _ => Block::Air,
        }
    }

    pub fn id(self) -> u16 {
        match self {
            Block::Air => 0,
            Block::Grass => 1,
            Block::Dirt => 2,
            Block::Stone => 3,
            Block::Planks => 4,
            Block::Log => 5,
            Block::Leaves => 6,
            Block::Sand => 7,
            Block::Glass => 8,
            Block::Water => 9,
            Block::Bedrock => 10,
            Block::Cobblestone => 11,
            Block::CraftingTable => 12,
            Block::Sandstone => 13,
            Block::SnowyGrass => 14,
            Block::Cactus => 15,
            Block::Deepslate => 16,
            Block::CoalOre => 17,
            Block::IronOre => 18,
            Block::CopperOre => 19,
            Block::GoldOre => 20,
            Block::RedstoneOre => 21,
            Block::LapisOre => 22,
            Block::DiamondOre => 23,
            Block::EmeraldOre => 24,
            Block::StoneBricks => 25,
            Block::Pumpkin => 26,
            Block::Melon => 27,
            Block::Bookshelf => 28,
            Block::HayBale => 29,
            Block::Terracotta => 30,
            Block::WhiteWool => 31,
            Block::RedWool => 32,
            Block::Glowstone => 33,
            Block::QuartzBlock => 34,
            Block::PurpurBlock => 35,
            Block::EndStone => 36,
            Block::Obsidian => 37,
            Block::Netherrack => 38,
            Block::SoulSand => 39,
            Block::Gravel => 40,
            Block::Clay => 41,
            Block::Tnt => 42,
            Block::BirchLog => 43,
            Block::BirchPlanks => 44,
            Block::SpruceLog => 45,
            Block::SprucePlanks => 46,
            Block::Ice => 47,
            Block::Furnace => 48,
            Block::OakStairsNorth => 49,
            Block::OakStairsSouth => 50,
            Block::OakStairsWest => 51,
            Block::OakStairsEast => 52,
            Block::CobbleStairsNorth => 53,
            Block::CobbleStairsSouth => 54,
            Block::CobbleStairsWest => 55,
            Block::CobbleStairsEast => 56,
            Block::OakSlab => 57,
            Block::OakSlabTop => 58,
            Block::CobbleSlab => 59,
            Block::CobbleSlabTop => 60,
            Block::OakFence => 61,
            Block::BirchFence => 62,
            Block::SpruceFence => 63,
            Block::CobblestoneWall => 64,
            Block::OakDoorLower => 65,
            Block::OakDoorUpper => 66,
            Block::SpruceDoorLower => 67,
            Block::SpruceDoorUpper => 68,
            Block::BirchDoorLower => 69,
            Block::BirchDoorUpper => 70,
            Block::OakTrapdoor => 71,
            Block::OakTrapdoorTop => 72,
            Block::SpruceTrapdoor => 73,
            Block::SpruceTrapdoorTop => 74,
            Block::BirchTrapdoor => 75,
            Block::BirchTrapdoorTop => 76,
            Block::Candle => 77,
            Block::WhiteCandle => 78,
            Block::OrangeCandle => 79,
            Block::OakDoorLowerOpen => 80,
            Block::OakDoorUpperOpen => 81,
            Block::SpruceDoorLowerOpen => 82,
            Block::SpruceDoorUpperOpen => 83,
            Block::BirchDoorLowerOpen => 84,
            Block::BirchDoorUpperOpen => 85,
            Block::OakTrapdoorOpen => 86,
            Block::OakTrapdoorTopOpen => 87,
            Block::SpruceTrapdoorOpen => 88,
            Block::SpruceTrapdoorTopOpen => 89,
            Block::BirchTrapdoorOpen => 90,
            Block::BirchTrapdoorTopOpen => 91,
            Block::CandleLit => 92,
            Block::WhiteCandleLit => 93,
            Block::OrangeCandleLit => 94,
            Block::Lever => 95,
            Block::LeverOn => 96,
            Block::RedstoneTorch => 97,
            Block::StoneButton => 98,
            Block::StoneButtonPressed => 99,
            Block::WoodenButton => 100,
            Block::WoodenButtonPressed => 101,
            Block::RedstoneDust => 102,
            Block::StonePressurePlate => 103,
            Block::StonePressurePlatePressed => 104,
            Block::WoodenPressurePlate => 105,
            Block::WoodenPressurePlatePressed => 106,
            Block::PistonNorth => 107,
            Block::PistonSouth => 108,
            Block::PistonWest => 109,
            Block::PistonEast => 110,
            Block::PistonUp => 111,
            Block::PistonDown => 112,
            Block::StickyPistonNorth => 113,
            Block::StickyPistonSouth => 114,
            Block::StickyPistonWest => 115,
            Block::StickyPistonEast => 116,
            Block::StickyPistonUp => 117,
            Block::StickyPistonDown => 118,
            Block::PistonHeadNorth => 119,
            Block::PistonHeadSouth => 120,
            Block::PistonHeadWest => 121,
            Block::PistonHeadEast => 122,
            Block::PistonHeadUp => 123,
            Block::PistonHeadDown => 124,
            Block::RepeaterNorth => 125,
            Block::RepeaterNorthOn => 126,
            Block::RepeaterSouth => 127,
            Block::RepeaterSouthOn => 128,
            Block::RepeaterWest => 129,
            Block::RepeaterWestOn => 130,
            Block::RepeaterEast => 131,
            Block::RepeaterEastOn => 132,
            Block::ChestNorth => 133,
            Block::ChestSouth => 134,
            Block::ChestWest => 135,
            Block::ChestEast => 136,
            Block::ComparatorNorth => 137,
            Block::ComparatorNorthOn => 138,
            Block::ComparatorNorthSubtract => 139,
            Block::ComparatorNorthSubtractOn => 140,
            Block::ComparatorSouth => 141,
            Block::ComparatorSouthOn => 142,
            Block::ComparatorSouthSubtract => 143,
            Block::ComparatorSouthSubtractOn => 144,
            Block::ComparatorWest => 145,
            Block::ComparatorWestOn => 146,
            Block::ComparatorWestSubtract => 147,
            Block::ComparatorWestSubtractOn => 148,
            Block::ComparatorEast => 149,
            Block::ComparatorEastOn => 150,
            Block::ComparatorEastSubtract => 151,
            Block::ComparatorEastSubtractOn => 152,
            Block::RedstoneLamp => 153,
            Block::RedstoneLampOn => 154,
            Block::Barrel => 155,
            Block::TrappedChestNorth => 172,
            Block::TrappedChestSouth => 173,
            Block::TrappedChestWest => 174,
            Block::TrappedChestEast => 175,
            Block::BedWhiteFootNorth => 156,
            Block::BedWhiteFootSouth => 157,
            Block::BedWhiteFootWest => 158,
            Block::BedWhiteFootEast => 159,
            Block::BedWhiteHeadNorth => 160,
            Block::BedWhiteHeadSouth => 161,
            Block::BedWhiteHeadWest => 162,
            Block::BedWhiteHeadEast => 163,
            Block::BedRedFootNorth => 164,
            Block::BedRedFootSouth => 165,
            Block::BedRedFootWest => 166,
            Block::BedRedFootEast => 167,
            Block::BedRedHeadNorth => 168,
            Block::BedRedHeadSouth => 169,
            Block::BedRedHeadWest => 170,
            Block::BedRedHeadEast => 171,
            // beta.4b cave blocks (atlas spare tiles 182..=184).
            Block::Sculk => 176,
            Block::MossBlock => 177,
            Block::DripstoneBlock => 178,
            Block::Fire => 179,
            Block::JungleLog => 180,
            Block::JungleWood => 181,
            Block::JunglePlanks => 182,
            Block::JungleStairsNorth => 183,
            Block::JungleStairsSouth => 184,
            Block::JungleStairsWest => 185,
            Block::JungleStairsEast => 186,
            Block::JungleSlab => 187,
            Block::JungleSlabTop => 188,
            Block::JungleFence => 189,
            Block::JungleDoorLower => 190,
            Block::JungleDoorUpper => 191,
            Block::JungleTrapdoor => 192,
            Block::JungleTrapdoorTop => 193,
            Block::Granite => 194,
            Block::PolishedGranite => 195,
            Block::Diorite => 196,
            Block::PolishedDiorite => 197,
            Block::Andesite => 198,
            Block::PolishedAndesite => 199,
            Block::Tuff => 200,
            Block::Calcite => 201,
            Block::RedSand => 202,
            Block::RedSandstone => 203,
            Block::SmoothStone => 204,
            Block::CobbedDeepslate => 205,
            Block::PolishedDeepslate => 206,
            Block::DeepslateBricks => 207,
            Block::DeepslateTiles => 208,
            Block::Lava => 209,
            Block::SnowBlock => 210,
            Block::CoarseDirt => 211,
            Block::PackedIce => 212,
            Block::PowderSnow => 213,
            Block::WhiteTerracotta => 214,
            Block::OrangeTerracotta => 215,
            Block::YellowTerracotta => 216,
            Block::RedTerracotta => 217,
            Block::BrownTerracotta => 218,
            Block::LightGrayTerracotta => 219,
            Block::Mud => 220,
            Block::Podzol => 221,
            Block::Mycelium => 222,
            Block::DeepslateIronOre => 223,
            Block::RawIronBlock => 224,
            Block::RawCopperBlock => 225,
            Block::DeepslateCoalOre => 226,
            Block::DeepslateCopperOre => 227,
            Block::DeepslateGoldOre => 228,
            Block::DeepslateRedstoneOre => 229,
            Block::DeepslateLapisOre => 230,
            Block::DeepslateDiamondOre => 231,
            Block::DeepslateEmeraldOre => 232,
            Block::InfestedStone => 233,
            Block::InfestedDeepslate => 234,
            Block::DarkOakPlanks => 235,
            Block::DarkOakFence => 236,
            Block::Rail => 237,
            Block::Cobweb => 238,
            Block::GlowLichen => 239,
            Block::PointedDripstone => 240,
            Block::AmethystBlock => 241,
            Block::BuddingAmethyst => 242,
            Block::AmethystCluster => 243,
            Block::SmallAmethystBud => 244,
            Block::MediumAmethystBud => 245,
            Block::LargeAmethystBud => 246,
            Block::SmoothBasalt => 247,
            Block::ChiseledSandstone => 248,
            Block::CutSandstone => 249,
            Block::SandstoneStairsNorth => 250,
            Block::SandstoneStairsSouth => 251,
            Block::SandstoneStairsWest => 252,
            Block::SandstoneStairsEast => 253,
            Block::SandstoneSlab => 254,
            Block::SandstoneSlabTop => 255,
            Block::Other(n) => 256 + n,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Block::Air => "air",
            Block::Grass => "grass",
            Block::Dirt => "dirt",
            Block::Stone => "stone",
            Block::Planks => "planks",
            Block::Log => "log",
            Block::Leaves => "leaves",
            Block::Sand => "sand",
            Block::Glass => "glass",
            Block::Water => "water",
            Block::Bedrock => "bedrock",
            Block::Cobblestone => "cobblestone",
            Block::CraftingTable => "crafting_table",
            Block::Sandstone => "sandstone",
            Block::SnowyGrass => "snowy_grass",
            Block::Cactus => "cactus",
            Block::Deepslate => "deepslate",
            Block::CoalOre => "coal_ore",
            Block::IronOre => "iron_ore",
            Block::CopperOre => "copper_ore",
            Block::GoldOre => "gold_ore",
            Block::RedstoneOre => "redstone_ore",
            Block::LapisOre => "lapis_ore",
            Block::DiamondOre => "diamond_ore",
            Block::EmeraldOre => "emerald_ore",
            Block::StoneBricks => "stone_bricks",
            Block::Pumpkin => "pumpkin",
            Block::Melon => "melon",
            Block::Bookshelf => "bookshelf",
            Block::HayBale => "hay_block",
            Block::Terracotta => "terracotta",
            Block::WhiteWool => "white_wool",
            Block::RedWool => "red_wool",
            Block::Glowstone => "glowstone",
            Block::QuartzBlock => "quartz_block",
            Block::PurpurBlock => "purpur_block",
            Block::EndStone => "end_stone",
            Block::Obsidian => "obsidian",
            Block::Netherrack => "netherrack",
            Block::SoulSand => "soul_sand",
            Block::Gravel => "gravel",
            Block::Clay => "clay",
            Block::Tnt => "tnt",
            Block::BirchLog => "birch_log",
            Block::BirchPlanks => "birch_planks",
            Block::SpruceLog => "spruce_log",
            Block::SprucePlanks => "spruce_planks",
            Block::Ice => "ice",
            Block::Furnace => "furnace",
            Block::OakStairsNorth => "oak_stairs_north",
            Block::OakStairsSouth => "oak_stairs_south",
            Block::OakStairsWest => "oak_stairs_west",
            Block::OakStairsEast => "oak_stairs_east",
            Block::CobbleStairsNorth => "cobblestone_stairs_north",
            Block::CobbleStairsSouth => "cobblestone_stairs_south",
            Block::CobbleStairsWest => "cobblestone_stairs_west",
            Block::CobbleStairsEast => "cobblestone_stairs_east",
            Block::OakSlab => "oak_slab",
            Block::OakSlabTop => "oak_slab_top",
            Block::CobbleSlab => "cobblestone_slab",
            Block::CobbleSlabTop => "cobblestone_slab_top",
            Block::OakFence => "oak_fence",
            Block::BirchFence => "birch_fence",
            Block::SpruceFence => "spruce_fence",
            Block::CobblestoneWall => "cobblestone_wall",
            Block::OakDoorLower => "oak_door_lower",
            Block::OakDoorUpper => "oak_door_upper",
            Block::SpruceDoorLower => "spruce_door_lower",
            Block::SpruceDoorUpper => "spruce_door_upper",
            Block::BirchDoorLower => "birch_door_lower",
            Block::BirchDoorUpper => "birch_door_upper",
            Block::OakTrapdoor => "oak_trapdoor",
            Block::OakTrapdoorTop => "oak_trapdoor_top",
            Block::SpruceTrapdoor => "spruce_trapdoor",
            Block::SpruceTrapdoorTop => "spruce_trapdoor_top",
            Block::BirchTrapdoor => "birch_trapdoor",
            Block::BirchTrapdoorTop => "birch_trapdoor_top",
            Block::Candle => "candle",
            Block::WhiteCandle => "white_candle",
            Block::OrangeCandle => "orange_candle",
            Block::OakDoorLowerOpen => "oak_door_lower_open",
            Block::OakDoorUpperOpen => "oak_door_upper_open",
            Block::SpruceDoorLowerOpen => "spruce_door_lower_open",
            Block::SpruceDoorUpperOpen => "spruce_door_upper_open",
            Block::BirchDoorLowerOpen => "birch_door_lower_open",
            Block::BirchDoorUpperOpen => "birch_door_upper_open",
            Block::OakTrapdoorOpen => "oak_trapdoor_open",
            Block::OakTrapdoorTopOpen => "oak_trapdoor_top_open",
            Block::SpruceTrapdoorOpen => "spruce_trapdoor_open",
            Block::SpruceTrapdoorTopOpen => "spruce_trapdoor_top_open",
            Block::BirchTrapdoorOpen => "birch_trapdoor_open",
            Block::BirchTrapdoorTopOpen => "birch_trapdoor_top_open",
            Block::CandleLit => "candle_lit",
            Block::WhiteCandleLit => "white_candle_lit",
            Block::OrangeCandleLit => "orange_candle_lit",
            Block::Lever => "lever",
            Block::LeverOn => "lever_on",
            Block::RedstoneTorch => "redstone_torch",
            Block::StoneButton => "stone_button",
            Block::StoneButtonPressed => "stone_button_pressed",
            Block::WoodenButton => "wooden_button",
            Block::WoodenButtonPressed => "wooden_button_pressed",
            Block::RedstoneDust => "redstone_dust",
            Block::StonePressurePlate => "stone_pressure_plate",
            Block::StonePressurePlatePressed => "stone_pressure_plate_pressed",
            Block::WoodenPressurePlate => "wooden_pressure_plate",
            Block::WoodenPressurePlatePressed => "wooden_pressure_plate_pressed",
            Block::PistonNorth => "piston_north",
            Block::PistonSouth => "piston_south",
            Block::PistonWest => "piston_west",
            Block::PistonEast => "piston_east",
            Block::PistonUp => "piston_up",
            Block::PistonDown => "piston_down",
            Block::StickyPistonNorth => "sticky_piston_north",
            Block::StickyPistonSouth => "sticky_piston_south",
            Block::StickyPistonWest => "sticky_piston_west",
            Block::StickyPistonEast => "sticky_piston_east",
            Block::StickyPistonUp => "sticky_piston_up",
            Block::StickyPistonDown => "sticky_piston_down",
            Block::PistonHeadNorth => "piston_head_north",
            Block::PistonHeadSouth => "piston_head_south",
            Block::PistonHeadWest => "piston_head_west",
            Block::PistonHeadEast => "piston_head_east",
            Block::PistonHeadUp => "piston_head_up",
            Block::PistonHeadDown => "piston_head_down",
            Block::RepeaterNorth => "repeater_north",
            Block::RepeaterNorthOn => "repeater_north_on",
            Block::RepeaterSouth => "repeater_south",
            Block::RepeaterSouthOn => "repeater_south_on",
            Block::RepeaterWest => "repeater_west",
            Block::RepeaterWestOn => "repeater_west_on",
            Block::RepeaterEast => "repeater_east",
            Block::RepeaterEastOn => "repeater_east_on",
            Block::ChestNorth => "chest_north",
            Block::ChestSouth => "chest_south",
            Block::ChestWest => "chest_west",
            Block::ChestEast => "chest_east",
            Block::ComparatorNorth => "comparator_north",
            Block::ComparatorNorthOn => "comparator_north_on",
            Block::ComparatorNorthSubtract => "comparator_north_subtract",
            Block::ComparatorNorthSubtractOn => "comparator_north_subtract_on",
            Block::ComparatorSouth => "comparator_south",
            Block::ComparatorSouthOn => "comparator_south_on",
            Block::ComparatorSouthSubtract => "comparator_south_subtract",
            Block::ComparatorSouthSubtractOn => "comparator_south_subtract_on",
            Block::ComparatorWest => "comparator_west",
            Block::ComparatorWestOn => "comparator_west_on",
            Block::ComparatorWestSubtract => "comparator_west_subtract",
            Block::ComparatorWestSubtractOn => "comparator_west_subtract_on",
            Block::ComparatorEast => "comparator_east",
            Block::ComparatorEastOn => "comparator_east_on",
            Block::ComparatorEastSubtract => "comparator_east_subtract",
            Block::ComparatorEastSubtractOn => "comparator_east_subtract_on",
            Block::RedstoneLamp => "redstone_lamp",
            Block::RedstoneLampOn => "redstone_lamp_on",
            Block::Barrel => "barrel",
            Block::TrappedChestNorth => "trapped_chest_north",
            Block::TrappedChestSouth => "trapped_chest_south",
            Block::TrappedChestWest => "trapped_chest_west",
            Block::TrappedChestEast => "trapped_chest_east",
            Block::BedWhiteFootNorth => "bed_white_foot_north",
            Block::BedWhiteFootSouth => "bed_white_foot_south",
            Block::BedWhiteFootWest => "bed_white_foot_west",
            Block::BedWhiteFootEast => "bed_white_foot_east",
            Block::BedWhiteHeadNorth => "bed_white_head_north",
            Block::BedWhiteHeadSouth => "bed_white_head_south",
            Block::BedWhiteHeadWest => "bed_white_head_west",
            Block::BedWhiteHeadEast => "bed_white_head_east",
            Block::BedRedFootNorth => "bed_red_foot_north",
            Block::BedRedFootSouth => "bed_red_foot_south",
            Block::BedRedFootWest => "bed_red_foot_west",
            Block::BedRedFootEast => "bed_red_foot_east",
            Block::BedRedHeadNorth => "bed_red_head_north",
            Block::BedRedHeadSouth => "bed_red_head_south",
            Block::BedRedHeadWest => "bed_red_head_west",
            Block::BedRedHeadEast => "bed_red_head_east",
            // beta.4b cave blocks.
            Block::Sculk => "sculk",
            Block::MossBlock => "moss_block",
            Block::DripstoneBlock => "dripstone_block",
            Block::Fire => "fire",
            Block::JungleLog => "jungle_log",
            Block::JungleWood => "jungle_wood",
            Block::JunglePlanks => "jungle_planks",
            Block::JungleStairsNorth => "jungle_stairs_north",
            Block::JungleStairsSouth => "jungle_stairs_south",
            Block::JungleStairsWest => "jungle_stairs_west",
            Block::JungleStairsEast => "jungle_stairs_east",
            Block::JungleSlab => "jungle_slab",
            Block::JungleSlabTop => "jungle_slab_top",
            Block::JungleFence => "jungle_fence",
            Block::JungleDoorLower => "jungle_door_lower",
            Block::JungleDoorUpper => "jungle_door_upper",
            Block::JungleTrapdoor => "jungle_trapdoor",
            Block::JungleTrapdoorTop => "jungle_trapdoor_top",
            Block::Granite => "granite",
            Block::PolishedGranite => "polished_granite",
            Block::Diorite => "diorite",
            Block::PolishedDiorite => "polished_diorite",
            Block::Andesite => "andesite",
            Block::PolishedAndesite => "polished_andesite",
            Block::Tuff => "tuff",
            Block::Calcite => "calcite",
            Block::RedSand => "red_sand",
            Block::RedSandstone => "red_sandstone",
            Block::SmoothStone => "smooth_stone",
            Block::CobbedDeepslate => "cobbed_deepslate",
            Block::PolishedDeepslate => "polished_deepslate",
            Block::DeepslateBricks => "deepslate_bricks",
            Block::DeepslateTiles => "deepslate_tiles",
            Block::Lava => "lava",
            Block::SnowBlock => "snow_block",
            Block::CoarseDirt => "coarse_dirt",
            Block::PackedIce => "packed_ice",
            Block::PowderSnow => "powder_snow",
            Block::WhiteTerracotta => "white_terracotta",
            Block::OrangeTerracotta => "orange_terracotta",
            Block::YellowTerracotta => "yellow_terracotta",
            Block::RedTerracotta => "red_terracotta",
            Block::BrownTerracotta => "brown_terracotta",
            Block::LightGrayTerracotta => "light_gray_terracotta",
            Block::Mud => "mud",
            Block::Podzol => "podzol",
            Block::Mycelium => "mycelium",
            Block::DeepslateIronOre => "deepslate_iron_ore",
            Block::RawIronBlock => "raw_iron_block",
            Block::RawCopperBlock => "raw_copper_block",
            Block::DeepslateCoalOre => "deepslate_coal_ore",
            Block::DeepslateCopperOre => "deepslate_copper_ore",
            Block::DeepslateGoldOre => "deepslate_gold_ore",
            Block::DeepslateRedstoneOre => "deepslate_redstone_ore",
            Block::DeepslateLapisOre => "deepslate_lapis_ore",
            Block::DeepslateDiamondOre => "deepslate_diamond_ore",
            Block::DeepslateEmeraldOre => "deepslate_emerald_ore",
            Block::InfestedStone => "infested_stone",
            Block::InfestedDeepslate => "infested_deepslate",
            Block::DarkOakPlanks => "dark_oak_planks",
            Block::DarkOakFence => "dark_oak_fence",
            Block::Rail => "rail",
            Block::Cobweb => "cobweb",
            Block::GlowLichen => "glow_lichen",
            Block::PointedDripstone => "pointed_dripstone",
            Block::AmethystBlock => "amethyst_block",
            Block::BuddingAmethyst => "budding_amethyst",
            Block::AmethystCluster => "amethyst_cluster",
            Block::SmallAmethystBud => "small_amethyst_bud",
            Block::MediumAmethystBud => "medium_amethyst_bud",
            Block::LargeAmethystBud => "large_amethyst_bud",
            Block::SmoothBasalt => "smooth_basalt",
            Block::ChiseledSandstone => "chiseled_sandstone",
            Block::CutSandstone => "cut_sandstone",
            Block::SandstoneStairsNorth => "sandstone_stairs_north",
            Block::SandstoneStairsSouth => "sandstone_stairs_south",
            Block::SandstoneStairsWest => "sandstone_stairs_west",
            Block::SandstoneStairsEast => "sandstone_stairs_east",
            Block::SandstoneSlab => "sandstone_slab",
            Block::SandstoneSlabTop => "sandstone_slab_top",
            Block::Other(n) => crate::block_data::GENERATED_BLOCK_NAMES
                .get(n as usize)
                .copied()
                .unwrap_or("minecraft:air")
                .strip_prefix("minecraft:")
                .unwrap_or("air"),
        }
    }

    pub fn canonical_name(self) -> &'static str {
        match self {
            Block::Air => "minecraft:air",
            Block::Grass => "minecraft:grass_block",
            Block::Dirt => "minecraft:dirt",
            Block::Stone => "minecraft:stone",
            Block::Planks => "minecraft:oak_planks",
            Block::Log => "minecraft:oak_log",
            Block::Leaves => "minecraft:oak_leaves",
            Block::Sand => "minecraft:sand",
            Block::Glass => "minecraft:glass",
            Block::Water => "minecraft:water",
            Block::Bedrock => "minecraft:bedrock",
            Block::Cobblestone => "minecraft:cobblestone",
            Block::CraftingTable => "minecraft:crafting_table",
            Block::Sandstone => "minecraft:sandstone",
            // SnowyGrass's top tile is the pack's snow.png (tile 23), hence
            // the canonical snow_block name rather than a grass variant.
            Block::SnowyGrass => "minecraft:snow_block",
            Block::Cactus => "minecraft:cactus",
            Block::Deepslate => "minecraft:deepslate",
            Block::CoalOre => "minecraft:coal_ore",
            Block::IronOre => "minecraft:iron_ore",
            Block::CopperOre => "minecraft:copper_ore",
            Block::GoldOre => "minecraft:gold_ore",
            Block::RedstoneOre => "minecraft:redstone_ore",
            Block::LapisOre => "minecraft:lapis_ore",
            Block::DiamondOre => "minecraft:diamond_ore",
            Block::EmeraldOre => "minecraft:emerald_ore",
            Block::StoneBricks => "minecraft:stone_bricks",
            Block::Pumpkin => "minecraft:pumpkin",
            Block::Melon => "minecraft:melon",
            Block::Bookshelf => "minecraft:bookshelf",
            Block::HayBale => "minecraft:hay_block",
            Block::Terracotta => "minecraft:terracotta",
            Block::WhiteWool => "minecraft:white_wool",
            Block::RedWool => "minecraft:red_wool",
            Block::Glowstone => "minecraft:glowstone",
            Block::QuartzBlock => "minecraft:quartz_block",
            Block::PurpurBlock => "minecraft:purpur_block",
            Block::EndStone => "minecraft:end_stone",
            Block::Obsidian => "minecraft:obsidian",
            Block::Netherrack => "minecraft:netherrack",
            Block::SoulSand => "minecraft:soul_sand",
            Block::Gravel => "minecraft:gravel",
            Block::Clay => "minecraft:clay",
            Block::Tnt => "minecraft:tnt",
            Block::BirchLog => "minecraft:birch_log",
            Block::BirchPlanks => "minecraft:birch_planks",
            Block::SpruceLog => "minecraft:spruce_log",
            Block::SprucePlanks => "minecraft:spruce_planks",
            Block::Ice => "minecraft:ice",
            Block::Furnace => "minecraft:furnace",
            Block::OakStairsNorth
            | Block::OakStairsSouth
            | Block::OakStairsWest
            | Block::OakStairsEast => "minecraft:oak_stairs",
            Block::CobbleStairsNorth
            | Block::CobbleStairsSouth
            | Block::CobbleStairsWest
            | Block::CobbleStairsEast => "minecraft:cobblestone_stairs",
            Block::OakSlab | Block::OakSlabTop => "minecraft:oak_slab",
            Block::CobbleSlab | Block::CobbleSlabTop => "minecraft:cobblestone_slab",
            Block::OakFence => "minecraft:oak_fence",
            Block::BirchFence => "minecraft:birch_fence",
            Block::SpruceFence => "minecraft:spruce_fence",
            Block::CobblestoneWall => "minecraft:cobblestone_wall",
            Block::OakDoorLower
            | Block::OakDoorUpper
            | Block::OakDoorLowerOpen
            | Block::OakDoorUpperOpen => "minecraft:oak_door",
            Block::SpruceDoorLower
            | Block::SpruceDoorUpper
            | Block::SpruceDoorLowerOpen
            | Block::SpruceDoorUpperOpen => "minecraft:spruce_door",
            Block::BirchDoorLower
            | Block::BirchDoorUpper
            | Block::BirchDoorLowerOpen
            | Block::BirchDoorUpperOpen => "minecraft:birch_door",
            Block::OakTrapdoor
            | Block::OakTrapdoorTop
            | Block::OakTrapdoorOpen
            | Block::OakTrapdoorTopOpen => "minecraft:oak_trapdoor",
            Block::SpruceTrapdoor
            | Block::SpruceTrapdoorTop
            | Block::SpruceTrapdoorOpen
            | Block::SpruceTrapdoorTopOpen => "minecraft:spruce_trapdoor",
            Block::BirchTrapdoor
            | Block::BirchTrapdoorTop
            | Block::BirchTrapdoorOpen
            | Block::BirchTrapdoorTopOpen => "minecraft:birch_trapdoor",
            Block::Candle | Block::CandleLit => "minecraft:candle",
            Block::WhiteCandle | Block::WhiteCandleLit => "minecraft:white_candle",
            Block::OrangeCandle | Block::OrangeCandleLit => "minecraft:orange_candle",
            Block::Lever | Block::LeverOn => "minecraft:lever",
            Block::RedstoneTorch => "minecraft:redstone_torch",
            Block::StoneButton | Block::StoneButtonPressed => "minecraft:stone_button",
            Block::WoodenButton | Block::WoodenButtonPressed => "minecraft:oak_button",
            Block::RedstoneDust => "minecraft:redstone_wire",
            Block::StonePressurePlate | Block::StonePressurePlatePressed => {
                "minecraft:stone_pressure_plate"
            }
            Block::WoodenPressurePlate | Block::WoodenPressurePlatePressed => {
                "minecraft:oak_pressure_plate"
            }
            Block::PistonNorth
            | Block::PistonSouth
            | Block::PistonWest
            | Block::PistonEast
            | Block::PistonUp
            | Block::PistonDown => "minecraft:piston",
            Block::StickyPistonNorth
            | Block::StickyPistonSouth
            | Block::StickyPistonWest
            | Block::StickyPistonEast
            | Block::StickyPistonUp
            | Block::StickyPistonDown => "minecraft:sticky_piston",
            Block::PistonHeadNorth
            | Block::PistonHeadSouth
            | Block::PistonHeadWest
            | Block::PistonHeadEast
            | Block::PistonHeadUp
            | Block::PistonHeadDown => "minecraft:piston_head",
            Block::RepeaterNorth
            | Block::RepeaterNorthOn
            | Block::RepeaterSouth
            | Block::RepeaterSouthOn
            | Block::RepeaterWest
            | Block::RepeaterWestOn
            | Block::RepeaterEast
            | Block::RepeaterEastOn => "minecraft:repeater",
            Block::ChestNorth | Block::ChestSouth | Block::ChestWest | Block::ChestEast => {
                "minecraft:chest"
            }
            Block::ComparatorNorth
            | Block::ComparatorNorthOn
            | Block::ComparatorNorthSubtract
            | Block::ComparatorNorthSubtractOn
            | Block::ComparatorSouth
            | Block::ComparatorSouthOn
            | Block::ComparatorSouthSubtract
            | Block::ComparatorSouthSubtractOn
            | Block::ComparatorWest
            | Block::ComparatorWestOn
            | Block::ComparatorWestSubtract
            | Block::ComparatorWestSubtractOn
            | Block::ComparatorEast
            | Block::ComparatorEastOn
            | Block::ComparatorEastSubtract
            | Block::ComparatorEastSubtractOn => "minecraft:comparator",
            Block::RedstoneLamp | Block::RedstoneLampOn => "minecraft:redstone_lamp",
            Block::Barrel => "minecraft:barrel",
            Block::TrappedChestNorth
            | Block::TrappedChestSouth
            | Block::TrappedChestWest
            | Block::TrappedChestEast => "minecraft:trapped_chest",
            Block::BedWhiteFootNorth
            | Block::BedWhiteFootSouth
            | Block::BedWhiteFootWest
            | Block::BedWhiteFootEast
            | Block::BedWhiteHeadNorth
            | Block::BedWhiteHeadSouth
            | Block::BedWhiteHeadWest
            | Block::BedWhiteHeadEast => "minecraft:white_bed",
            Block::BedRedFootNorth
            | Block::BedRedFootSouth
            | Block::BedRedFootWest
            | Block::BedRedFootEast
            | Block::BedRedHeadNorth
            | Block::BedRedHeadSouth
            | Block::BedRedHeadWest
            | Block::BedRedHeadEast => "minecraft:red_bed",
            // beta.4b cave blocks.
            Block::Sculk => "minecraft:sculk",
            Block::MossBlock => "minecraft:moss_block",
            Block::DripstoneBlock => "minecraft:dripstone_block",
            Block::Fire => "minecraft:fire",
            Block::JungleLog => "minecraft:jungle_log",
            Block::JungleWood => "minecraft:jungle_wood",
            Block::JunglePlanks => "minecraft:jungle_planks",
            Block::JungleStairsNorth => "minecraft:jungle_stairs",
            Block::JungleStairsSouth => "minecraft:jungle_stairs",
            Block::JungleStairsWest => "minecraft:jungle_stairs",
            Block::JungleStairsEast => "minecraft:jungle_stairs",
            Block::JungleSlab => "minecraft:jungle_slab",
            Block::JungleSlabTop => "minecraft:jungle_slab",
            Block::JungleFence => "minecraft:jungle_fence",
            Block::JungleDoorLower => "minecraft:jungle_door",
            Block::JungleDoorUpper => "minecraft:jungle_door",
            Block::JungleTrapdoor => "minecraft:jungle_trapdoor",
            Block::JungleTrapdoorTop => "minecraft:jungle_trapdoor",
            Block::Granite => "minecraft:granite",
            Block::PolishedGranite => "minecraft:polished_granite",
            Block::Diorite => "minecraft:diorite",
            Block::PolishedDiorite => "minecraft:polished_diorite",
            Block::Andesite => "minecraft:andesite",
            Block::PolishedAndesite => "minecraft:polished_andesite",
            Block::Tuff => "minecraft:tuff",
            Block::Calcite => "minecraft:calcite",
            Block::RedSand => "minecraft:red_sand",
            Block::RedSandstone => "minecraft:red_sandstone",
            Block::SmoothStone => "minecraft:smooth_stone",
            Block::CobbedDeepslate => "minecraft:cobbled_deepslate",
            Block::PolishedDeepslate => "minecraft:polished_deepslate",
            Block::DeepslateBricks => "minecraft:deepslate_bricks",
            Block::DeepslateTiles => "minecraft:deepslate_tiles",
            Block::Lava => "minecraft:lava",
            Block::SnowBlock => "minecraft:snow_block",
            Block::CoarseDirt => "minecraft:coarse_dirt",
            Block::PackedIce => "minecraft:packed_ice",
            Block::PowderSnow => "minecraft:powder_snow",
            Block::WhiteTerracotta => "minecraft:white_terracotta",
            Block::OrangeTerracotta => "minecraft:orange_terracotta",
            Block::YellowTerracotta => "minecraft:yellow_terracotta",
            Block::RedTerracotta => "minecraft:red_terracotta",
            Block::BrownTerracotta => "minecraft:brown_terracotta",
            Block::LightGrayTerracotta => "minecraft:light_gray_terracotta",
            Block::Mud => "minecraft:mud",
            Block::Podzol => "minecraft:podzol",
            Block::Mycelium => "minecraft:mycelium",
            Block::DeepslateIronOre => "minecraft:deepslate_iron_ore",
            Block::RawIronBlock => "minecraft:raw_iron_block",
            Block::RawCopperBlock => "minecraft:raw_copper_block",
            Block::DeepslateCoalOre => "minecraft:deepslate_coal_ore",
            Block::DeepslateCopperOre => "minecraft:deepslate_copper_ore",
            Block::DeepslateGoldOre => "minecraft:deepslate_gold_ore",
            Block::DeepslateRedstoneOre => "minecraft:deepslate_redstone_ore",
            Block::DeepslateLapisOre => "minecraft:deepslate_lapis_ore",
            Block::DeepslateDiamondOre => "minecraft:deepslate_diamond_ore",
            Block::DeepslateEmeraldOre => "minecraft:deepslate_emerald_ore",
            Block::InfestedStone => "minecraft:infested_stone",
            Block::InfestedDeepslate => "minecraft:infested_deepslate",
            Block::DarkOakPlanks => "minecraft:dark_oak_planks",
            Block::DarkOakFence => "minecraft:dark_oak_fence",
            Block::Rail => "minecraft:rail",
            Block::Cobweb => "minecraft:cobweb",
            Block::GlowLichen => "minecraft:glow_lichen",
            Block::PointedDripstone => "minecraft:pointed_dripstone",
            Block::AmethystBlock => "minecraft:amethyst_block",
            Block::BuddingAmethyst => "minecraft:budding_amethyst",
            Block::AmethystCluster => "minecraft:amethyst_cluster",
            Block::SmallAmethystBud => "minecraft:small_amethyst_bud",
            Block::MediumAmethystBud => "minecraft:medium_amethyst_bud",
            Block::LargeAmethystBud => "minecraft:large_amethyst_bud",
            Block::SmoothBasalt => "minecraft:smooth_basalt",
            Block::ChiseledSandstone => "minecraft:chiseled_sandstone",
            Block::CutSandstone => "minecraft:cut_sandstone",
            Block::SandstoneStairsNorth => "minecraft:sandstone_stairs_north",
            Block::SandstoneStairsSouth => "minecraft:sandstone_stairs_south",
            Block::SandstoneStairsWest => "minecraft:sandstone_stairs_west",
            Block::SandstoneStairsEast => "minecraft:sandstone_stairs_east",
            Block::SandstoneSlab => "minecraft:sandstone_slab",
            Block::SandstoneSlabTop => "minecraft:sandstone_slab_top",
            Block::Other(n) => crate::block_data::GENERATED_BLOCK_NAMES
                .get(n as usize)
                .copied()
                .unwrap_or("minecraft:air"),
        }
    }

    /// Java 1:1 render layer. Everything opaque is `Solid`; water,
    /// glass and ice are the only `Translucent` blocks in this set;
    /// every remaining non-opaque shape (chest, door, trapdoor, fence,
    /// torch, lever, button, dust, plate, piston head, repeater,
    /// comparator, bed, candle, wall) is `Cutout` — alpha-tested with
    /// depth writes, never blended.
    pub fn render_layer(self) -> RenderLayer {
        if self.is_opaque() {
            RenderLayer::Solid
        } else if matches!(self, Block::Water | Block::Glass | Block::Ice | Block::Lava) {
            RenderLayer::Translucent
        } else {
            RenderLayer::Cutout
        }
    }

    pub fn is_opaque(self) -> bool {
        if let Block::Other(n) = self {
            // Generated blocks: opaque only when the jar default model is a
            // full cube and the block is not see-through (glass/leaves/ice/
            // slime/honey render in cutout/translucent layers).
            let full = crate::block_data::GENERATED_BLOCK_FULL_CUBE
                .get(n as usize)
                .copied()
                .unwrap_or(false);
            if !full {
                return false;
            }
            let name = crate::block_data::GENERATED_BLOCK_NAMES
                .get(n as usize)
                .copied()
                .unwrap_or("");
            return !(name.contains("glass")
                || name.contains("leaves")
                || name.contains("ice")
                || name.contains("slime")
                || name.contains("honey"));
        }
        !matches!(
            self,
            Block::Air
                | Block::Fire
                | Block::JungleSlab
                | Block::JungleSlabTop
                | Block::JungleStairsNorth
                | Block::JungleStairsSouth
                | Block::JungleStairsWest
                | Block::JungleStairsEast
                | Block::JungleFence
                | Block::JungleDoorLower
                | Block::JungleDoorUpper
                | Block::JungleTrapdoor
                | Block::JungleTrapdoorTop
                | Block::Glass
                | Block::Water
                | Block::Lava
                | Block::Ice
                | Block::OakSlab
                | Block::SandstoneSlab
                | Block::OakSlabTop
                | Block::SandstoneSlabTop
                | Block::CobbleSlab
                | Block::CobbleSlabTop
                | Block::OakStairsNorth
                | Block::SandstoneStairsNorth
                | Block::OakStairsSouth
                | Block::SandstoneStairsSouth
                | Block::OakStairsWest
                | Block::SandstoneStairsWest
                | Block::OakStairsEast
                | Block::SandstoneStairsEast
                | Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
                | Block::OakFence
                | Block::BirchFence
                | Block::SpruceFence
                | Block::DarkOakFence
                | Block::Rail
                | Block::Cobweb
                | Block::GlowLichen
                | Block::PointedDripstone
                | Block::AmethystCluster
                | Block::SmallAmethystBud
                | Block::MediumAmethystBud
                | Block::LargeAmethystBud
                | Block::CobblestoneWall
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
                | Block::Candle
                | Block::WhiteCandle
                | Block::OrangeCandle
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
                | Block::BirchTrapdoorTopOpen
                | Block::CandleLit
                | Block::WhiteCandleLit
                | Block::OrangeCandleLit
                | Block::Lever
                | Block::LeverOn
                | Block::RedstoneTorch
                | Block::StoneButton
                | Block::StoneButtonPressed
                | Block::WoodenButton
                | Block::WoodenButtonPressed
                | Block::RedstoneDust
                | Block::StonePressurePlate
                | Block::StonePressurePlatePressed
                | Block::WoodenPressurePlate
                | Block::WoodenPressurePlatePressed
                | Block::PistonHeadNorth
                | Block::PistonHeadSouth
                | Block::PistonHeadWest
                | Block::PistonHeadEast
                | Block::PistonHeadUp
                | Block::PistonHeadDown
                | Block::RepeaterNorth
                | Block::RepeaterNorthOn
                | Block::RepeaterSouth
                | Block::RepeaterSouthOn
                | Block::RepeaterWest
                | Block::RepeaterWestOn
                | Block::RepeaterEast
                | Block::RepeaterEastOn
                | Block::ComparatorNorth
                | Block::ComparatorNorthOn
                | Block::ComparatorNorthSubtract
                | Block::ComparatorNorthSubtractOn
                | Block::ComparatorSouth
                | Block::ComparatorSouthOn
                | Block::ComparatorSouthSubtract
                | Block::ComparatorSouthSubtractOn
                | Block::ComparatorWest
                | Block::ComparatorWestOn
                | Block::ComparatorWestSubtract
                | Block::ComparatorWestSubtractOn
                | Block::ComparatorEast
                | Block::ComparatorEastOn
                | Block::ComparatorEastSubtract
                | Block::ComparatorEastSubtractOn
                | Block::BedWhiteFootNorth
                | Block::BedWhiteFootSouth
                | Block::BedWhiteFootWest
                | Block::BedWhiteFootEast
                | Block::BedWhiteHeadNorth
                | Block::BedWhiteHeadSouth
                | Block::BedWhiteHeadWest
                | Block::BedWhiteHeadEast
                | Block::BedRedFootNorth
                | Block::BedRedFootSouth
                | Block::BedRedFootWest
                | Block::BedRedFootEast
                | Block::BedRedHeadNorth
                | Block::BedRedHeadSouth
                | Block::BedRedHeadWest
                | Block::BedRedHeadEast
                | Block::TrappedChestNorth
                | Block::TrappedChestSouth
                | Block::TrappedChestWest
                | Block::TrappedChestEast
                // Vanilla chests are non-occluding (inset body).
                | Block::ChestNorth
                | Block::ChestSouth
                | Block::ChestWest
                | Block::ChestEast
        )
    }

    /// The other half of a door (lower <-> upper), same open state;
    /// `None` for non-doors.
    pub fn door_pair(self) -> Option<Block> {
        match self {
            Block::OakDoorLower => Some(Block::OakDoorUpper),
            Block::OakDoorUpper => Some(Block::OakDoorLower),
            Block::SpruceDoorLower => Some(Block::SpruceDoorUpper),
            Block::SpruceDoorUpper => Some(Block::SpruceDoorLower),
            Block::BirchDoorLower => Some(Block::BirchDoorUpper),
            Block::BirchDoorUpper => Some(Block::BirchDoorLower),
            Block::OakDoorLowerOpen => Some(Block::OakDoorUpperOpen),
            Block::OakDoorUpperOpen => Some(Block::OakDoorLowerOpen),
            Block::SpruceDoorLowerOpen => Some(Block::SpruceDoorUpperOpen),
            Block::SpruceDoorUpperOpen => Some(Block::SpruceDoorLowerOpen),
            Block::BirchDoorLowerOpen => Some(Block::BirchDoorUpperOpen),
            Block::BirchDoorUpperOpen => Some(Block::BirchDoorLowerOpen),
            _ => None,
        }
    }

    pub fn is_door_lower(self) -> bool {
        matches!(
            self,
            Block::OakDoorLower
                | Block::SpruceDoorLower
                | Block::BirchDoorLower
                | Block::OakDoorLowerOpen
                | Block::SpruceDoorLowerOpen
                | Block::BirchDoorLowerOpen
        )
    }

    /// Right-click use toggle for doors/trapdoors (v0.23): closed <->
    /// open counterpart of this exact half; `None` for non-toggleable.
    pub fn toggled_open(self) -> Option<Block> {
        match self {
            Block::OakDoorLower => Some(Block::OakDoorLowerOpen),
            Block::OakDoorLowerOpen => Some(Block::OakDoorLower),
            Block::OakDoorUpper => Some(Block::OakDoorUpperOpen),
            Block::OakDoorUpperOpen => Some(Block::OakDoorUpper),
            Block::SpruceDoorLower => Some(Block::SpruceDoorLowerOpen),
            Block::SpruceDoorLowerOpen => Some(Block::SpruceDoorLower),
            Block::SpruceDoorUpper => Some(Block::SpruceDoorUpperOpen),
            Block::SpruceDoorUpperOpen => Some(Block::SpruceDoorUpper),
            Block::BirchDoorLower => Some(Block::BirchDoorLowerOpen),
            Block::BirchDoorLowerOpen => Some(Block::BirchDoorLower),
            Block::BirchDoorUpper => Some(Block::BirchDoorUpperOpen),
            Block::BirchDoorUpperOpen => Some(Block::BirchDoorUpper),
            Block::OakTrapdoor => Some(Block::OakTrapdoorOpen),
            Block::OakTrapdoorOpen => Some(Block::OakTrapdoor),
            Block::OakTrapdoorTop => Some(Block::OakTrapdoorTopOpen),
            Block::OakTrapdoorTopOpen => Some(Block::OakTrapdoorTop),
            Block::SpruceTrapdoor => Some(Block::SpruceTrapdoorOpen),
            Block::SpruceTrapdoorOpen => Some(Block::SpruceTrapdoor),
            Block::SpruceTrapdoorTop => Some(Block::SpruceTrapdoorTopOpen),
            Block::SpruceTrapdoorTopOpen => Some(Block::SpruceTrapdoorTop),
            Block::BirchTrapdoor => Some(Block::BirchTrapdoorOpen),
            Block::BirchTrapdoorOpen => Some(Block::BirchTrapdoor),
            Block::BirchTrapdoorTop => Some(Block::BirchTrapdoorTopOpen),
            Block::BirchTrapdoorTopOpen => Some(Block::BirchTrapdoorTop),
            _ => None,
        }
    }

    /// Whether this is an open-state door/trapdoor variant (v0.23+).
    pub fn is_open_variant(self) -> bool {
        matches!(
            self,
            Block::OakDoorLowerOpen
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
                | Block::BirchTrapdoorTopOpen
        )
    }

    /// Power-source toggle (v0.25): lever off<->on, button
    /// unpressed<->pressed; `None` for non-sources. Redstone torch has
    /// no toggle (always on; burnout omitted this slice).
    pub fn power_toggled(self) -> Option<Block> {
        match self {
            Block::Lever => Some(Block::LeverOn),
            Block::LeverOn => Some(Block::Lever),
            Block::StoneButton => Some(Block::StoneButtonPressed),
            Block::StoneButtonPressed => Some(Block::StoneButton),
            Block::WoodenButton => Some(Block::WoodenButtonPressed),
            Block::WoodenButtonPressed => Some(Block::WoodenButton),
            _ => None,
        }
    }

    /// Whether this block emits power to adjacent doors/trapdoors.
    pub fn is_power_source_on(self) -> bool {
        matches!(
            self,
            Block::LeverOn
                | Block::RedstoneTorch
                | Block::StoneButtonPressed
                | Block::WoodenButtonPressed
                | Block::StonePressurePlatePressed
                | Block::WoodenPressurePlatePressed
        )
    }

    /// Pressure-plate pressed counterpart (v0.26, entity-driven).
    pub fn plate_toggled(self) -> Option<Block> {
        match self {
            Block::StonePressurePlate => Some(Block::StonePressurePlatePressed),
            Block::StonePressurePlatePressed => Some(Block::StonePressurePlate),
            Block::WoodenPressurePlate => Some(Block::WoodenPressurePlatePressed),
            Block::WoodenPressurePlatePressed => Some(Block::WoodenPressurePlate),
            _ => None,
        }
    }

    /// Extension direction for piston bases and heads (v0.28).
    pub fn piston_facing(self) -> Option<[i32; 3]> {
        match self {
            Block::PistonNorth | Block::StickyPistonNorth | Block::PistonHeadNorth => {
                Some([0, 0, -1])
            }
            Block::PistonSouth | Block::StickyPistonSouth | Block::PistonHeadSouth => {
                Some([0, 0, 1])
            }
            Block::PistonWest | Block::StickyPistonWest | Block::PistonHeadWest => {
                Some([-1, 0, 0])
            }
            Block::PistonEast | Block::StickyPistonEast | Block::PistonHeadEast => {
                Some([1, 0, 0])
            }
            Block::PistonUp | Block::StickyPistonUp | Block::PistonHeadUp => Some([0, 1, 0]),
            Block::PistonDown | Block::StickyPistonDown | Block::PistonHeadDown => {
                Some([0, -1, 0])
            }
            _ => None,
        }
    }

    pub fn is_piston_base(self) -> bool {
        matches!(
            self,
            Block::PistonNorth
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
                | Block::StickyPistonDown
        )
    }

    pub fn is_sticky_piston(self) -> bool {
        matches!(
            self,
            Block::StickyPistonNorth
                | Block::StickyPistonSouth
                | Block::StickyPistonWest
                | Block::StickyPistonEast
                | Block::StickyPistonUp
                | Block::StickyPistonDown
        )
    }

    pub fn is_piston_head(self) -> bool {
        matches!(
            self,
            Block::PistonHeadNorth
                | Block::PistonHeadSouth
                | Block::PistonHeadWest
                | Block::PistonHeadEast
                | Block::PistonHeadUp
                | Block::PistonHeadDown
        )
    }

    /// Piston base variant for a facing direction (placement).
    pub fn piston_variant(sticky: bool, dir: [i32; 3]) -> Block {
        match (sticky, dir) {
            (false, [0, 0, -1]) => Block::PistonNorth,
            (false, [0, 0, 1]) => Block::PistonSouth,
            (false, [-1, 0, 0]) => Block::PistonWest,
            (false, [1, 0, 0]) => Block::PistonEast,
            (false, [0, 1, 0]) => Block::PistonUp,
            (false, [0, -1, 0]) => Block::PistonDown,
            (true, [0, 0, -1]) => Block::StickyPistonNorth,
            (true, [0, 0, 1]) => Block::StickyPistonSouth,
            (true, [-1, 0, 0]) => Block::StickyPistonWest,
            (true, [1, 0, 0]) => Block::StickyPistonEast,
            (true, [0, 1, 0]) => Block::StickyPistonUp,
            (true, [0, -1, 0]) => Block::StickyPistonDown,
            _ => Block::PistonNorth,
        }
    }

    /// Piston head variant for an extension direction.
    pub fn piston_head_variant(dir: [i32; 3]) -> Block {
        match dir {
            [0, 0, -1] => Block::PistonHeadNorth,
            [0, 0, 1] => Block::PistonHeadSouth,
            [-1, 0, 0] => Block::PistonHeadWest,
            [1, 0, 0] => Block::PistonHeadEast,
            [0, 1, 0] => Block::PistonHeadUp,
            [0, -1, 0] => Block::PistonHeadDown,
            _ => Block::PistonHeadNorth,
        }
    }

    /// Output direction for repeaters (v0.29).
    pub fn repeater_facing(self) -> Option<[i32; 3]> {
        match self {
            Block::RepeaterNorth | Block::RepeaterNorthOn => Some([0, 0, -1]),
            Block::RepeaterSouth | Block::RepeaterSouthOn => Some([0, 0, 1]),
            Block::RepeaterWest | Block::RepeaterWestOn => Some([-1, 0, 0]),
            Block::RepeaterEast | Block::RepeaterEastOn => Some([1, 0, 0]),
            _ => None,
        }
    }

    pub fn is_repeater(self) -> bool {
        self.repeater_facing().is_some()
    }

    pub fn is_repeater_on(self) -> bool {
        matches!(
            self,
            Block::RepeaterNorthOn
                | Block::RepeaterSouthOn
                | Block::RepeaterWestOn
                | Block::RepeaterEastOn
        )
    }

    /// Repeater variant for an output direction + on/off state.
    pub fn repeater_variant(facing: [i32; 3], on: bool) -> Block {
        match (facing, on) {
            ([0, 0, -1], true) => Block::RepeaterNorthOn,
            ([0, 0, 1], true) => Block::RepeaterSouthOn,
            ([-1, 0, 0], true) => Block::RepeaterWestOn,
            ([1, 0, 0], true) => Block::RepeaterEastOn,
            ([0, 0, 1], false) => Block::RepeaterSouth,
            ([-1, 0, 0], false) => Block::RepeaterWest,
            ([1, 0, 0], false) => Block::RepeaterEast,
            _ => Block::RepeaterNorth,
        }
    }

    /// Comparator family (v0.35.2): facing = OUTPUT direction (like
    /// repeater); `On` variants carry signal > 0, `Subtract` variants
    /// are in subtract mode (front torch down in vanilla).
    pub fn comparator_facing(self) -> Option<[i32; 3]> {
        match self {
            Block::ComparatorNorth
            | Block::ComparatorNorthOn
            | Block::ComparatorNorthSubtract
            | Block::ComparatorNorthSubtractOn => Some([0, 0, -1]),
            Block::ComparatorSouth
            | Block::ComparatorSouthOn
            | Block::ComparatorSouthSubtract
            | Block::ComparatorSouthSubtractOn => Some([0, 0, 1]),
            Block::ComparatorWest
            | Block::ComparatorWestOn
            | Block::ComparatorWestSubtract
            | Block::ComparatorWestSubtractOn => Some([-1, 0, 0]),
            Block::ComparatorEast
            | Block::ComparatorEastOn
            | Block::ComparatorEastSubtract
            | Block::ComparatorEastSubtractOn => Some([1, 0, 0]),
            _ => None,
        }
    }

    pub fn is_comparator(self) -> bool {
        self.comparator_facing().is_some()
    }

    pub fn is_comparator_on(self) -> bool {
        matches!(
            self,
            Block::ComparatorNorthOn
                | Block::ComparatorNorthSubtractOn
                | Block::ComparatorSouthOn
                | Block::ComparatorSouthSubtractOn
                | Block::ComparatorWestOn
                | Block::ComparatorWestSubtractOn
                | Block::ComparatorEastOn
                | Block::ComparatorEastSubtractOn
        )
    }

    pub fn comparator_subtract(self) -> bool {
        matches!(
            self,
            Block::ComparatorNorthSubtract
                | Block::ComparatorNorthSubtractOn
                | Block::ComparatorSouthSubtract
                | Block::ComparatorSouthSubtractOn
                | Block::ComparatorWestSubtract
                | Block::ComparatorWestSubtractOn
                | Block::ComparatorEastSubtract
                | Block::ComparatorEastSubtractOn
        )
    }

    /// Comparator variant for an output direction + on/off + mode.
    pub fn comparator_variant(facing: [i32; 3], on: bool, subtract: bool) -> Block {
        match (facing, on, subtract) {
            ([0, 0, -1], true, true) => Block::ComparatorNorthSubtractOn,
            ([0, 0, -1], true, false) => Block::ComparatorNorthOn,
            ([0, 0, -1], false, true) => Block::ComparatorNorthSubtract,
            ([0, 0, -1], false, false) => Block::ComparatorNorth,
            ([0, 0, 1], true, true) => Block::ComparatorSouthSubtractOn,
            ([0, 0, 1], true, false) => Block::ComparatorSouthOn,
            ([0, 0, 1], false, true) => Block::ComparatorSouthSubtract,
            ([0, 0, 1], false, false) => Block::ComparatorSouth,
            ([-1, 0, 0], true, true) => Block::ComparatorWestSubtractOn,
            ([-1, 0, 0], true, false) => Block::ComparatorWestOn,
            ([-1, 0, 0], false, true) => Block::ComparatorWestSubtract,
            ([-1, 0, 0], false, false) => Block::ComparatorWest,
            ([1, 0, 0], true, true) => Block::ComparatorEastSubtractOn,
            ([1, 0, 0], true, false) => Block::ComparatorEastOn,
            ([1, 0, 0], false, true) => Block::ComparatorEastSubtract,
            ([1, 0, 0], false, false) => Block::ComparatorEast,
            _ => Block::ComparatorNorth,
        }
    }

    /// Same facing + mode, forced on/off (signal > 0 or == 0).
    pub fn comparator_with_on(self, on: bool) -> Option<Block> {
        let facing = self.comparator_facing()?;
        Some(Block::comparator_variant(facing, on, self.comparator_subtract()))
    }

    /// Same facing + on/off, flipped compare/subtract mode.
    pub fn comparator_toggled_mode(self) -> Option<Block> {
        let facing = self.comparator_facing()?;
        Some(Block::comparator_variant(
            facing,
            self.is_comparator_on(),
            !self.comparator_subtract(),
        ))
    }

    /// Redstone lamp (v0.35.2): lit variant while powered.
    pub fn is_lamp(self) -> bool {
        matches!(self, Block::RedstoneLamp | Block::RedstoneLampOn)
    }

    pub fn is_lamp_lit(self) -> bool {
        self == Block::RedstoneLampOn
    }

    pub fn lamp_variant(lit: bool) -> Block {
        if lit {
            Block::RedstoneLampOn
        } else {
            Block::RedstoneLamp
        }
    }

    /// Chest family (v0.35): single chests only for now (no double
    /// chest merging / trapped / ender variants yet).
    pub fn is_chest(self) -> bool {
        matches!(
            self,
            Block::ChestNorth | Block::ChestSouth | Block::ChestWest | Block::ChestEast
        )
    }

    /// Chest or barrel: both are 27-slot containers sharing the
    /// world chest-state map (spill/migrate/comparator/open rules).
    pub fn is_chest_like_container(self) -> bool {
        self.is_chest() || self == Block::Barrel || self.is_trapped_chest()
    }

    /// Direction the chest front (latch side) faces.
    pub fn chest_facing(self) -> Option<[i32; 3]> {
        match self {
            Block::ChestNorth => Some([0, 0, -1]),
            Block::TrappedChestNorth => Some([0, 0, -1]),
            Block::ChestSouth => Some([0, 0, 1]),
            Block::TrappedChestSouth => Some([0, 0, 1]),
            Block::ChestWest => Some([-1, 0, 0]),
            Block::TrappedChestWest => Some([-1, 0, 0]),
            Block::ChestEast => Some([1, 0, 0]),
            Block::TrappedChestEast => Some([1, 0, 0]),
            _ => None,
        }
    }

    /// Chest variant whose front faces `front` (placement: the front
    /// faces the player, i.e. opposite their look direction — vanilla
    /// `ChestBlock.getStateForPlacement` sets FACING to the player's
    /// horizontal direction's opposite).
    pub fn chest_variant(front: [i32; 3]) -> Block {
        match front {
            [0, 0, -1] => Block::ChestNorth,
            [0, 0, 1] => Block::ChestSouth,
            [-1, 0, 0] => Block::ChestWest,
            _ => Block::ChestEast,
        }
    }

    /// Canonical chest item representative (all facings are the same
    /// `minecraft:chest` item stack; crafting/drops/pick use this).
    pub fn chest_item(self) -> Option<Block> {
        if self.is_chest() {
            Some(Block::ChestSouth)
        } else {
            None
        }
    }

    /// Can a piston push this block? (Vanilla movability subset: no
    /// bedrock/obsidian, no piston parts; air/water handled by caller.
    /// Chests ARE pushable in vanilla and their contents travel with
    /// them — main migrates the chest state on piston moves.)
    pub fn is_pushable(self) -> bool {
        !matches!(
            self,
            Block::Air
                | Block::Water
                | Block::Bedrock
                | Block::Obsidian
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
                | Block::StickyPistonDown
                | Block::PistonHeadNorth
                | Block::PistonHeadSouth
                | Block::PistonHeadWest
                | Block::PistonHeadEast
                | Block::PistonHeadUp
                | Block::PistonHeadDown
                | Block::RepeaterNorth
                | Block::RepeaterNorthOn
                | Block::RepeaterSouth
                | Block::RepeaterSouthOn
                | Block::RepeaterWest
                | Block::RepeaterWestOn
                | Block::RepeaterEast
                | Block::RepeaterEastOn
                | Block::ComparatorNorth
                | Block::ComparatorNorthOn
                | Block::ComparatorNorthSubtract
                | Block::ComparatorNorthSubtractOn
                | Block::ComparatorSouth
                | Block::ComparatorSouthOn
                | Block::ComparatorSouthSubtract
                | Block::ComparatorSouthSubtractOn
                | Block::ComparatorWest
                | Block::ComparatorWestOn
                | Block::ComparatorWestSubtract
                | Block::ComparatorWestSubtractOn
                | Block::ComparatorEast
                | Block::ComparatorEastOn
                | Block::ComparatorEastSubtract
                | Block::ComparatorEastSubtractOn
        )
    }

    /// Candle lit toggle (v0.23): unlit <-> lit; `None` for non-candles.
    pub fn candle_toggled(self) -> Option<Block> {
        match self {
            Block::Candle => Some(Block::CandleLit),
            Block::CandleLit => Some(Block::Candle),
            Block::WhiteCandle => Some(Block::WhiteCandleLit),
            Block::WhiteCandleLit => Some(Block::WhiteCandle),
            Block::OrangeCandle => Some(Block::OrangeCandleLit),
            Block::OrangeCandleLit => Some(Block::OrangeCandle),
            _ => None,
        }
    }

    /// Fence/wall family (mesher connects their arms to neighbours).
    /// Selection-outline boxes in block-local 0..=1 space (Java
    /// outlines the targeted block's shape, not the full cube: dust
    /// outlines only its flat patch). Derived from the same
    /// fallback elements the mesher draws (pack models resolve only
    /// for low ids, so the outline matches what is rendered), with
    /// vanilla-shape overrides where the render element is coarser.
    pub fn selection_boxes(self) -> Vec<([f32; 3], [f32; 3])> {
        fn scaled(from: [f32; 3], to: [f32; 3]) -> ([f32; 3], [f32; 3]) {
            (
                [from[0] / 16.0, from[1] / 16.0, from[2] / 16.0],
                [to[0] / 16.0, to[1] / 16.0, to[2] / 16.0],
            )
        }
        match self {
            // Vanilla wire shape: a small flat patch on the floor.
            Block::RedstoneDust => vec![scaled([3.0, 0.0, 3.0], [13.0, 1.0, 13.0])],
            Block::Air | Block::Water => Vec::new(),
            _ => {
                let boxes: Vec<_> = crate::model::fallback_elements(self)
                    .iter()
                    .map(|e| scaled(e.from, e.to))
                    .collect();
                if boxes.is_empty() {
                    vec![([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])]
                } else {
                    boxes
                }
            }
        }
    }

    /// Bed family (v0.35.4): color x part (foot/head) x facing.
    /// Facing = direction from foot to head (vanilla FACING).
    pub fn bed_facing(self) -> Option<[i32; 3]> {
        match self {
            Block::BedWhiteFootNorth
            | Block::BedWhiteHeadNorth
            | Block::BedRedFootNorth
            | Block::BedRedHeadNorth => Some([0, 0, -1]),
            Block::BedWhiteFootSouth
            | Block::BedWhiteHeadSouth
            | Block::BedRedFootSouth
            | Block::BedRedHeadSouth => Some([0, 0, 1]),
            Block::BedWhiteFootWest
            | Block::BedWhiteHeadWest
            | Block::BedRedFootWest
            | Block::BedRedHeadWest => Some([-1, 0, 0]),
            Block::BedWhiteFootEast
            | Block::BedWhiteHeadEast
            | Block::BedRedFootEast
            | Block::BedRedHeadEast => Some([1, 0, 0]),
            _ => None,
        }
    }

    pub fn is_bed(self) -> bool {
        self.bed_facing().is_some()
    }

    pub fn is_bed_foot(self) -> bool {
        matches!(
            self,
            Block::BedWhiteFootNorth
                | Block::BedWhiteFootSouth
                | Block::BedWhiteFootWest
                | Block::BedWhiteFootEast
                | Block::BedRedFootNorth
                | Block::BedRedFootSouth
                | Block::BedRedFootWest
                | Block::BedRedFootEast
        )
    }

    /// The other half (head <-> foot, same color + facing).
    pub fn bed_other_half(self) -> Option<Block> {
        match self {
            Block::BedWhiteFootNorth => Some(Block::BedWhiteHeadNorth),
            Block::BedWhiteFootSouth => Some(Block::BedWhiteHeadSouth),
            Block::BedWhiteFootWest => Some(Block::BedWhiteHeadWest),
            Block::BedWhiteFootEast => Some(Block::BedWhiteHeadEast),
            Block::BedWhiteHeadNorth => Some(Block::BedWhiteFootNorth),
            Block::BedWhiteHeadSouth => Some(Block::BedWhiteFootSouth),
            Block::BedWhiteHeadWest => Some(Block::BedWhiteFootWest),
            Block::BedWhiteHeadEast => Some(Block::BedWhiteFootEast),
            Block::BedRedFootNorth => Some(Block::BedRedHeadNorth),
            Block::BedRedFootSouth => Some(Block::BedRedHeadSouth),
            Block::BedRedFootWest => Some(Block::BedRedFootWest),
            Block::BedRedFootEast => Some(Block::BedRedHeadEast),
            Block::BedRedHeadNorth => Some(Block::BedRedFootNorth),
            Block::BedRedHeadSouth => Some(Block::BedRedFootSouth),
            Block::BedRedHeadWest => Some(Block::BedRedFootWest),
            Block::BedRedHeadEast => Some(Block::BedRedFootEast),
            _ => None,
        }
    }

    /// Head variant for a foot item block (same color + facing).
    pub fn bed_head_variant(self) -> Option<Block> {
        if self.is_bed_foot() {
            self.bed_other_half()
        } else {
            None
        }
    }

    /// Foot variant for a bed item + output facing (placement).
    pub fn bed_foot_variant(item: Block, facing: [i32; 3]) -> Block {
        let white = matches!(
            item,
            Block::BedWhiteFootNorth
                | Block::BedWhiteFootSouth
                | Block::BedWhiteFootWest
                | Block::BedWhiteFootEast
                | Block::BedWhiteHeadNorth
                | Block::BedWhiteHeadSouth
                | Block::BedWhiteHeadWest
                | Block::BedWhiteHeadEast
        );
        match (white, facing) {
            (true, [0, 0, 1]) => Block::BedWhiteFootSouth,
            (true, [-1, 0, 0]) => Block::BedWhiteFootWest,
            (true, [1, 0, 0]) => Block::BedWhiteFootEast,
            (false, [0, 0, 1]) => Block::BedRedFootSouth,
            (false, [-1, 0, 0]) => Block::BedRedFootWest,
            (false, [1, 0, 0]) => Block::BedRedFootEast,
            (true, _) => Block::BedWhiteFootNorth,
            (false, _) => Block::BedRedFootNorth,
        }
    }

    /// Cell of the bed's other half relative to `pos`.
    pub fn bed_partner_pos(self, pos: [i32; 3]) -> Option<[i32; 3]> {
        let dir = self.bed_facing()?;
        if self.is_bed_foot() {
            Some([pos[0] + dir[0], pos[1], pos[2] + dir[2]])
        } else {
            Some([pos[0] - dir[0], pos[1], pos[2] - dir[2]])
        }
    }

    pub fn is_trapped_chest(self) -> bool {
        matches!(
            self,
            Block::TrappedChestNorth
                | Block::TrappedChestSouth
                | Block::TrappedChestWest
                | Block::TrappedChestEast
        )
    }

    /// Trapped chest variant for a front direction (placement).
    pub fn trapped_variant(front: [i32; 3]) -> Block {
        match front {
            [0, 0, -1] => Block::TrappedChestNorth,
            [0, 0, 1] => Block::TrappedChestSouth,
            [-1, 0, 0] => Block::TrappedChestWest,
            _ => Block::TrappedChestEast,
        }
    }

    /// Canonical trapped-chest item variant (pick-block normalisation).
    pub fn trapped_item(self) -> Option<Block> {
        if self.is_trapped_chest() {
            Some(Block::TrappedChestSouth)
        } else {
            None
        }
    }

    pub fn is_fence_like(self) -> bool {
        matches!(
            self,
            Block::OakFence | Block::BirchFence | Block::SpruceFence | Block::DarkOakFence
                | Block::CobblestoneWall
        )
    }

    pub fn is_solid(self) -> bool {
        if let Block::Other(_) = self {
            return crate::blockstate::generated_default_solid(self);
        }
        self.is_opaque()
            || matches!(
                self,
                Block::Glass
                    | Block::Ice
                    | Block::Leaves
                    | Block::OakSlab
                    | Block::SandstoneSlab
                    | Block::OakSlabTop
                    | Block::SandstoneSlabTop
                    | Block::CobbleSlab
                    | Block::CobbleSlabTop
                    | Block::OakStairsNorth
                    | Block::SandstoneStairsNorth
                    | Block::OakStairsSouth
                    | Block::SandstoneStairsSouth
                    | Block::OakStairsWest
                    | Block::SandstoneStairsWest
                    | Block::OakStairsEast
                    | Block::SandstoneStairsEast
                    | Block::CobbleStairsNorth
                    | Block::CobbleStairsSouth
                    | Block::CobbleStairsWest
                    | Block::CobbleStairsEast
                    | Block::OakFence
                    | Block::BirchFence
                    | Block::SpruceFence
                    | Block::DarkOakFence
                    | Block::CobblestoneWall
                | Block::JungleSlab
                | Block::JungleSlabTop
                | Block::JungleStairsNorth
                | Block::JungleStairsSouth
                | Block::JungleStairsWest
                | Block::JungleStairsEast
                | Block::JungleFence
                | Block::JungleDoorLower
                | Block::JungleDoorUpper
                | Block::JungleTrapdoor
                | Block::JungleTrapdoorTop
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
                    | Block::BirchTrapdoorTopOpen
                    | Block::PistonHeadNorth
                    | Block::PistonHeadSouth
                    | Block::PistonHeadWest
                    | Block::PistonHeadEast
                    | Block::PistonHeadUp
                    | Block::PistonHeadDown
                    | Block::ChestNorth
                    | Block::ChestSouth
                    | Block::ChestWest
                    | Block::ChestEast
            )
    }

    pub fn is_transparent(self) -> bool {
        matches!(
            self,
            Block::Air
                | Block::Glass
                | Block::Water
                | Block::Lava
                | Block::Ice
                | Block::OakSlab
                | Block::SandstoneSlab
                | Block::OakSlabTop
                | Block::SandstoneSlabTop
                | Block::CobbleSlab
                | Block::CobbleSlabTop
                | Block::OakStairsNorth
                | Block::SandstoneStairsNorth
                | Block::OakStairsSouth
                | Block::SandstoneStairsSouth
                | Block::OakStairsWest
                | Block::SandstoneStairsWest
                | Block::OakStairsEast
                | Block::SandstoneStairsEast
                | Block::CobbleStairsNorth
                | Block::CobbleStairsSouth
                | Block::CobbleStairsWest
                | Block::CobbleStairsEast
                | Block::OakFence
                | Block::BirchFence
                | Block::SpruceFence
                | Block::CobblestoneWall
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
                | Block::Candle
                | Block::WhiteCandle
                | Block::OrangeCandle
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
                | Block::BirchTrapdoorTopOpen
                | Block::CandleLit
                | Block::WhiteCandleLit
                | Block::OrangeCandleLit
                | Block::Lever
                | Block::LeverOn
                | Block::RedstoneTorch
                | Block::StoneButton
                | Block::StoneButtonPressed
                | Block::WoodenButton
                | Block::WoodenButtonPressed
                | Block::RedstoneDust
                | Block::StonePressurePlate
                | Block::StonePressurePlatePressed
                | Block::WoodenPressurePlate
                | Block::WoodenPressurePlatePressed
                | Block::PistonHeadNorth
                | Block::PistonHeadSouth
                | Block::PistonHeadWest
                | Block::PistonHeadEast
                | Block::PistonHeadUp
                | Block::PistonHeadDown
                | Block::RepeaterNorth
                | Block::RepeaterNorthOn
                | Block::RepeaterSouth
                | Block::RepeaterSouthOn
                | Block::RepeaterWest
                | Block::RepeaterWestOn
                | Block::RepeaterEast
                | Block::RepeaterEastOn
                | Block::ComparatorNorth
                | Block::ComparatorNorthOn
                | Block::ComparatorNorthSubtract
                | Block::ComparatorNorthSubtractOn
                | Block::ComparatorSouth
                | Block::ComparatorSouthOn
                | Block::ComparatorSouthSubtract
                | Block::ComparatorSouthSubtractOn
                | Block::ComparatorWest
                | Block::ComparatorWestOn
                | Block::ComparatorWestSubtract
                | Block::ComparatorWestSubtractOn
                | Block::ComparatorEast
                | Block::ComparatorEastOn
                | Block::ComparatorEastSubtract
                | Block::ComparatorEastSubtractOn
                | Block::ChestNorth
                | Block::ChestSouth
                | Block::ChestWest
                | Block::ChestEast
        )
    }

    /// Minecraft hardness (minecraft.wiki): -1.0 means unbreakable.
    pub fn hardness(self) -> f32 {
        match self {
            // Generated registry tail: per-block hardness is not extracted
            // yet, stone-like is the safe middle ground.
            Block::Other(_) => 1.5,
            Block::Air => 0.0,
            Block::Grass => 0.5,
            Block::Dirt => 0.5,
            Block::Stone => 1.5,
            Block::Planks => 2.0,
            Block::Log => 2.0,
            Block::Leaves => 0.2,
            Block::Sand => 0.5,
            Block::Glass => 0.3,
            Block::Water => 0.0,
            Block::Lava => 0.0,
            Block::SnowBlock => 0.2,
            Block::CoarseDirt => 0.5,
            Block::PackedIce => 0.5,
            Block::PowderSnow => 0.3,
            Block::Terracotta => 1.25,
            Block::WhiteTerracotta => 1.25,
            Block::OrangeTerracotta => 1.25,
            Block::YellowTerracotta => 1.25,
            Block::RedTerracotta => 1.25,
            Block::BrownTerracotta => 1.25,
            Block::LightGrayTerracotta => 1.25,
            Block::Mud => 0.5,
            Block::Podzol => 0.5,
            Block::Mycelium => 0.5,
            Block::DeepslateIronOre => 3.0,
            Block::RawIronBlock => 5.0,
            Block::RawCopperBlock => 5.0,
            Block::DeepslateCoalOre => 3.0,
            Block::DeepslateCopperOre => 3.0,
            Block::DeepslateGoldOre => 3.0,
            Block::DeepslateRedstoneOre => 3.0,
            Block::DeepslateLapisOre => 3.0,
            Block::DeepslateDiamondOre => 3.0,
            Block::DeepslateEmeraldOre => 3.0,
            Block::InfestedStone => 1.5,
            Block::InfestedDeepslate => 3.0,
            Block::DarkOakPlanks => 2.0,
            Block::DarkOakFence => 2.0,
            Block::Rail => 0.7,
            Block::Cobweb => 4.0,
            Block::GlowLichen => 0.2,
            Block::PointedDripstone => 0.0,
            Block::AmethystBlock => 1.5,
            Block::BuddingAmethyst => 1.5,
            Block::AmethystCluster => 0.0,
            Block::SmallAmethystBud => 0.0,
            Block::MediumAmethystBud => 0.0,
            Block::LargeAmethystBud => 0.0,
            Block::SmoothBasalt => 1.75,
            Block::ChiseledSandstone => 1.5,
            Block::CutSandstone => 1.5,
            Block::SandstoneStairsNorth => 1.5,
            Block::SandstoneStairsSouth => 1.5,
            Block::SandstoneStairsWest => 1.5,
            Block::SandstoneStairsEast => 1.5,
            Block::SandstoneSlab => 1.5,
            Block::SandstoneSlabTop => 1.5,
            Block::Bedrock => -1.0,
            Block::Cobblestone => 2.0,
            Block::CraftingTable => 2.5,
            Block::Sandstone => 1.5,
            Block::SnowyGrass => 0.5,
            Block::Cactus => 0.4,
            Block::Deepslate => 3.0,
            Block::CoalOre => 3.0,
            Block::IronOre => 3.0,
            Block::CopperOre => 3.0,
            Block::GoldOre => 3.0,
            Block::RedstoneOre => 3.0,
            Block::LapisOre => 3.0,
            Block::DiamondOre => 3.0,
            Block::EmeraldOre => 3.0,
            Block::StoneBricks => 1.5,
            Block::Pumpkin => 1.0,
            Block::Melon => 1.0,
            Block::Bookshelf => 1.5,
            Block::HayBale => 0.5,
            Block::Terracotta => 1.5,
            Block::WhiteWool => 0.4,
            Block::RedWool => 0.4,
            Block::Glowstone => 0.3,
            Block::QuartzBlock => 0.8,
            Block::PurpurBlock => 1.5,
            Block::EndStone => 3.0,
            Block::Obsidian => 50.0,
            Block::Netherrack => 0.4,
            Block::SoulSand => 0.5,
            Block::Gravel => 0.6,
            Block::Clay => 1.5,
            Block::Tnt => 0.0,
            Block::BedWhiteFootNorth
            | Block::BedWhiteFootSouth
            | Block::BedWhiteFootWest
            | Block::BedWhiteFootEast
            | Block::BedWhiteHeadNorth
            | Block::BedWhiteHeadSouth
            | Block::BedWhiteHeadWest
            | Block::BedWhiteHeadEast
            | Block::BedRedFootNorth
            | Block::BedRedFootSouth
            | Block::BedRedFootWest
            | Block::BedRedFootEast
            | Block::BedRedHeadNorth
            | Block::BedRedHeadSouth
            | Block::BedRedHeadWest
            | Block::BedRedHeadEast => 0.2,
            // Vanilla hardness: sculk 1.5, moss 0.4, dripstone 1.5.
            Block::Sculk => 1.5,
            Block::MossBlock => 0.4,
            Block::DripstoneBlock => 1.5,
            // Fire: instant break, no drop (jar).
            Block::Fire => 0.0,
            Block::JungleLog
            | Block::JungleWood
            | Block::JunglePlanks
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
            | Block::JungleTrapdoorTop => 2.0,
            Block::Granite
            | Block::PolishedGranite
            | Block::Diorite
            | Block::PolishedDiorite
            | Block::Andesite
            | Block::PolishedAndesite
            | Block::Tuff
            | Block::SmoothStone => 1.5,
            Block::Calcite => 0.75,
            Block::RedSand => 0.5,
            Block::RedSandstone => 0.8,
            Block::CobbedDeepslate
            | Block::PolishedDeepslate
            | Block::DeepslateBricks
            | Block::DeepslateTiles => 3.0,
            Block::BirchLog => 2.0,
            Block::BirchPlanks => 2.0,
            Block::SpruceLog => 2.0,
            Block::SprucePlanks => 2.0,
            Block::Ice => 0.5,
            Block::Furnace => 3.5,
            Block::OakStairsNorth
            | Block::SandstoneStairsNorth
            | Block::OakStairsSouth
            | Block::SandstoneStairsSouth
            | Block::OakStairsWest
            | Block::SandstoneStairsWest
            | Block::OakStairsEast
            | Block::SandstoneStairsEast
            | Block::OakSlab
            | Block::SandstoneSlab
            | Block::OakSlabTop => 2.0,
            Block::CobbleStairsNorth
            | Block::CobbleStairsSouth
            | Block::CobbleStairsWest
            | Block::CobbleStairsEast
            | Block::CobbleSlab
            | Block::CobbleSlabTop => 2.0,
            Block::OakFence => 2.0,
            Block::BirchFence => 2.0,
            Block::SpruceFence => 2.0,
            Block::CobblestoneWall => 2.0,
            // Vanilla: wooden doors/trapdoors 3.0, candles 0.1.
            Block::OakDoorLower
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
            | Block::BirchTrapdoorTopOpen => 3.0,
            Block::Candle
            | Block::WhiteCandle
            | Block::OrangeCandle
            | Block::CandleLit
            | Block::WhiteCandleLit
            | Block::OrangeCandleLit => 0.1,
            // Vanilla: lever/buttons 0.5, redstone torch 0.
            Block::Lever | Block::LeverOn | Block::StoneButton
            | Block::StoneButtonPressed | Block::WoodenButton
            | Block::WoodenButtonPressed => 0.5,
            Block::RedstoneTorch => 0.0,
            Block::RedstoneDust => 0.0,
            Block::StonePressurePlate
            | Block::StonePressurePlatePressed
            | Block::WoodenPressurePlate
            | Block::WoodenPressurePlatePressed => 0.5,
            Block::PistonNorth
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
            | Block::StickyPistonDown
            | Block::PistonHeadNorth
            | Block::PistonHeadSouth
            | Block::PistonHeadWest
            | Block::PistonHeadEast
            | Block::PistonHeadUp
            | Block::PistonHeadDown => 1.5,
            Block::RepeaterNorth
            | Block::RepeaterNorthOn
            | Block::RepeaterSouth
            | Block::RepeaterSouthOn
            | Block::RepeaterWest
            | Block::RepeaterWestOn
            | Block::RepeaterEast
            | Block::RepeaterEastOn => 0.5,
            // Vanilla chest hardness 2.5 (axe is the efficient tool).
            Block::ChestNorth | Block::ChestSouth | Block::ChestWest | Block::ChestEast | Block::Barrel | Block::TrappedChestNorth
            | Block::TrappedChestSouth
            | Block::TrappedChestWest
            | Block::TrappedChestEast => 2.5,
            // Vanilla comparator hardness 0 (instant), lamp 0.3.
            Block::ComparatorNorth
            | Block::ComparatorNorthOn
            | Block::ComparatorNorthSubtract
            | Block::ComparatorNorthSubtractOn
            | Block::ComparatorSouth
            | Block::ComparatorSouthOn
            | Block::ComparatorSouthSubtract
            | Block::ComparatorSouthSubtractOn
            | Block::ComparatorWest
            | Block::ComparatorWestOn
            | Block::ComparatorWestSubtract
            | Block::ComparatorWestSubtractOn
            | Block::ComparatorEast
            | Block::ComparatorEastOn
            | Block::ComparatorEastSubtract
            | Block::ComparatorEastSubtractOn => 0.0,
            Block::RedstoneLamp | Block::RedstoneLampOn => 0.3,
        }
    }

    /// Hand-break time in ticks (v0.2 formula: `ceil(hardness * 30.0)`).
    /// `None` for Air/Water/Bedrock.
    pub fn break_ticks_hand(self) -> Option<u32> {
        match self {
            Block::Air | Block::Water | Block::Bedrock => None,
            _ => Some((self.hardness() * 30.0).ceil() as u32),
        }
    }

    /// Hand-break time in seconds: `break_ticks_hand() / 20.0`.
    pub fn break_seconds_hand(self) -> Option<f32> {
        self.break_ticks_hand().map(|ticks| ticks as f32 / 20.0)
    }

    pub fn is_survival_breakable(self) -> bool {
        self.break_ticks_hand().is_some()
    }

    pub fn tile(self, face: Face) -> u16 {
        match self {
            Block::Air => 0,
            Block::Grass => match face {
                Face::Top => 0,
                Face::Bottom => 2,
                _ => 1,
            },
            Block::Dirt => 2,
            Block::Stone => 3,
            Block::Planks => 4,
            Block::Log => match face {
                Face::Top | Face::Bottom => 6,
                _ => 5,
            },
            Block::Leaves => 7,
            Block::Sand => 8,
            Block::Glass => 9,
            Block::Water => 10,
            Block::Lava => 223,
            Block::SnowBlock => 224,
            Block::CoarseDirt => 225,
            Block::PackedIce => 226,
            Block::PowderSnow => 227,
            Block::WhiteTerracotta => 230,
            Block::OrangeTerracotta => 231,
            Block::YellowTerracotta => 232,
            Block::RedTerracotta => 233,
            Block::BrownTerracotta => 234,
            Block::LightGrayTerracotta => 235,
            Block::Mud => 236,
            Block::Podzol => match face {
                Face::Top => 239,
                Face::Bottom => 2,
                _ => 237,
            },
            Block::Mycelium => match face {
                Face::Top => 240,
                Face::Bottom => 2,
                _ => 238,
            },
            Block::DeepslateIronOre => 242,
            Block::RawIronBlock => 243,
            Block::RawCopperBlock => 244,
            Block::DeepslateCoalOre => 245,
            Block::DeepslateCopperOre => 246,
            Block::DeepslateGoldOre => 247,
            Block::DeepslateRedstoneOre => 248,
            Block::DeepslateLapisOre => 249,
            Block::DeepslateDiamondOre => 250,
            Block::DeepslateEmeraldOre => 251,
            Block::InfestedStone => 252,
            Block::InfestedDeepslate => 253,
            Block::DarkOakPlanks => 254,
            Block::DarkOakFence => 255,
            Block::Rail => 256,
            Block::Cobweb => 257,
            Block::GlowLichen => 258,
            Block::PointedDripstone => 259,
            Block::AmethystBlock => 260,
            Block::BuddingAmethyst => 261,
            Block::AmethystCluster => 262,
            Block::SmallAmethystBud => 263,
            Block::MediumAmethystBud => 264,
            Block::LargeAmethystBud => 265,
            Block::SmoothBasalt => 266,
            Block::ChiseledSandstone => 267,
            Block::CutSandstone => 268,
            Block::SandstoneStairsNorth => 22,
            Block::SandstoneStairsSouth => 22,
            Block::SandstoneStairsWest => 22,
            Block::SandstoneStairsEast => 22,
            Block::SandstoneSlab => 22,
            Block::SandstoneSlabTop => 22,
            Block::Bedrock => 11,
            Block::Cobblestone => 12,
            Block::CraftingTable => match face {
                Face::Top => 16,
                Face::West => 18,
                Face::Bottom => 4,
                Face::North | Face::South | Face::East => 17,
            },
            Block::Sandstone => match face {
                Face::Top => 45,
                Face::Bottom => 46,
                _ => 22,
            },
            Block::SnowyGrass => match face {
                Face::Top => 23,
                Face::Bottom => 2,
                _ => 24,
            },
            Block::Cactus => match face {
                Face::Top => 26,
                Face::Bottom => 47,
                _ => 25,
            },
            Block::Deepslate => match face {
                Face::Top | Face::Bottom => 44,
                _ => 27,
            },
            Block::CoalOre => 28,
            Block::IronOre => 29,
            Block::CopperOre => 30,
            Block::GoldOre => 31,
            Block::RedstoneOre => 32,
            Block::LapisOre => 33,
            Block::DiamondOre => 34,
            Block::EmeraldOre => 35,
            Block::StoneBricks => 48,
            Block::Pumpkin => match face {
                Face::Top | Face::Bottom => 50,
                _ => 49,
            },
            Block::Melon => match face {
                Face::Top | Face::Bottom => 52,
                _ => 51,
            },
            Block::Bookshelf => match face {
                Face::Top | Face::Bottom => 4,
                _ => 53,
            },
            Block::HayBale => match face {
                Face::Top | Face::Bottom => 55,
                _ => 54,
            },
            Block::Terracotta => 56,
            Block::WhiteWool => 57,
            Block::RedWool => 58,
            Block::Glowstone => 59,
            Block::QuartzBlock => match face {
                Face::Top => 61,
                Face::Bottom => 62,
                _ => 60,
            },
            Block::PurpurBlock => 63,
            Block::EndStone => 64,
            Block::Obsidian => 65,
            Block::Netherrack => 66,
            Block::SoulSand => 67,
            Block::Gravel => 68,
            Block::Clay => 69,
            Block::Tnt => match face {
                Face::Top => 71,
                Face::Bottom => 72,
                _ => 70,
            },
            Block::BirchLog => match face {
                Face::Top | Face::Bottom => 74,
                _ => 73,
            },
            Block::BirchPlanks => 75,
            Block::SpruceLog => match face {
                Face::Top | Face::Bottom => 77,
                _ => 76,
            },
            Block::SprucePlanks => 78,
            Block::Ice => 79,
            Block::Furnace => match face {
                Face::Top | Face::Bottom => 95,
                Face::South => 96,
                _ => 94,
            },
            // Stairs/slabs reuse the parent material tiles (the pack
            // models carry the shapes; the cube fallback is full-size).
            Block::OakStairsNorth
            | Block::SandstoneStairsNorth
            | Block::OakStairsSouth
            | Block::SandstoneStairsSouth
            | Block::OakStairsWest
            | Block::SandstoneStairsWest
            | Block::OakStairsEast
            | Block::SandstoneStairsEast
            | Block::OakSlab
            | Block::SandstoneSlab
            | Block::OakSlabTop => 4,
            Block::CobbleStairsNorth
            | Block::CobbleStairsSouth
            | Block::CobbleStairsWest
            | Block::CobbleStairsEast
            | Block::CobbleSlab
            | Block::CobbleSlabTop => 12,
            Block::OakFence => 4,
            Block::BirchFence => 75,
            Block::SpruceFence => 78,
            Block::CobblestoneWall => 12,
            // Door/trapdoor tiles reuse the wood's planks tile (109/110 are
            // the oak door bottom/top pack tiles, used for oak halves).
            Block::OakDoorLower | Block::OakDoorLowerOpen => 109,
            Block::OakDoorUpper | Block::OakDoorUpperOpen => 110,
            Block::SpruceDoorLower | Block::SpruceDoorLowerOpen => 128,
            Block::SpruceDoorUpper | Block::SpruceDoorUpperOpen => 129,
            Block::BirchDoorLower | Block::BirchDoorLowerOpen => 130,
            Block::BirchDoorUpper | Block::BirchDoorUpperOpen => 131,
            Block::OakTrapdoor | Block::OakTrapdoorTop | Block::OakTrapdoorOpen | Block::OakTrapdoorTopOpen => 132,
            Block::SpruceTrapdoor | Block::SpruceTrapdoorTop | Block::SpruceTrapdoorOpen | Block::SpruceTrapdoorTopOpen => 133,
            Block::BirchTrapdoor | Block::BirchTrapdoorTop | Block::BirchTrapdoorOpen | Block::BirchTrapdoorTopOpen => 134,
            Block::Candle => 135,
            Block::CandleLit => 136,
            Block::WhiteCandle => 137,
            Block::WhiteCandleLit => 138,
            Block::OrangeCandle => 139,
            Block::OrangeCandleLit => 140,
            Block::Lever | Block::LeverOn => 141,
            Block::RedstoneTorch => 126,
            Block::StoneButton | Block::StoneButtonPressed => 3,
            Block::WoodenButton | Block::WoodenButtonPressed => 4,
            Block::RedstoneDust => 125,
            Block::StonePressurePlate | Block::StonePressurePlatePressed => 3,
            Block::WoodenPressurePlate | Block::WoodenPressurePlatePressed => 4,
            // v0.28 atlas row: 112 piston_side, 113 piston_front, 114 piston_top;
            // v0.35.3: 145 piston_bottom (back/bottom faces), 146 sticky face.
            Block::PistonNorth => match face {
                Face::North => 113,
                Face::Top => 114,
                Face::Bottom | Face::South => 145,
                _ => 112,
            },
            Block::StickyPistonNorth => match face {
                Face::North => 146,
                Face::Top => 114,
                Face::Bottom | Face::South => 145,
                _ => 112,
            },
            Block::PistonSouth => match face {
                Face::South => 113,
                Face::Top => 114,
                Face::Bottom | Face::North => 145,
                _ => 112,
            },
            Block::StickyPistonSouth => match face {
                Face::South => 146,
                Face::Top => 114,
                Face::Bottom | Face::North => 145,
                _ => 112,
            },
            Block::PistonWest => match face {
                Face::West => 113,
                Face::Top => 114,
                Face::Bottom | Face::East => 145,
                _ => 112,
            },
            Block::StickyPistonWest => match face {
                Face::West => 146,
                Face::Top => 114,
                Face::Bottom | Face::East => 145,
                _ => 112,
            },
            Block::PistonEast => match face {
                Face::East => 113,
                Face::Top => 114,
                Face::Bottom | Face::West => 145,
                _ => 112,
            },
            Block::StickyPistonEast => match face {
                Face::East => 146,
                Face::Top => 114,
                Face::Bottom | Face::West => 145,
                _ => 112,
            },
            Block::PistonUp => match face {
                Face::Top => 113,
                Face::Bottom => 145,
                _ => 112,
            },
            Block::StickyPistonUp => match face {
                Face::Top => 146,
                Face::Bottom => 145,
                _ => 112,
            },
            Block::PistonDown => match face {
                Face::Bottom => 113,
                Face::Top => 145,
                _ => 112,
            },
            Block::StickyPistonDown => match face {
                Face::Bottom => 146,
                Face::Top => 145,
                _ => 112,
            },
            Block::PistonHeadNorth
            | Block::PistonHeadSouth
            | Block::PistonHeadWest
            | Block::PistonHeadEast
            | Block::PistonHeadUp
            | Block::PistonHeadDown => 112,
            Block::RepeaterNorth
            | Block::RepeaterSouth
            | Block::RepeaterWest
            | Block::RepeaterEast => match face {
                Face::Top => 143,
                _ => 142,
            },
            Block::RepeaterNorthOn
            | Block::RepeaterSouthOn
            | Block::RepeaterWestOn
            | Block::RepeaterEastOn => match face {
                Face::Top => 144,
                _ => 142,
            },
            // v0.35.2 comparator top tiles (122 off / 123 on), lamp (120/121).
            Block::ComparatorNorthOn
            | Block::ComparatorNorthSubtractOn
            | Block::ComparatorSouthOn
            | Block::ComparatorSouthSubtractOn
            | Block::ComparatorWestOn
            | Block::ComparatorWestSubtractOn
            | Block::ComparatorEastOn
            | Block::ComparatorEastSubtractOn => 123,
            Block::ComparatorNorth
            | Block::ComparatorNorthSubtract
            | Block::ComparatorSouth
            | Block::ComparatorSouthSubtract
            | Block::ComparatorWest
            | Block::ComparatorWestSubtract
            | Block::ComparatorEast
            | Block::ComparatorEastSubtract => 122,
            Block::RedstoneLamp => 120,
            Block::RedstoneLampOn => 121,
            Block::BedWhiteFootNorth
            | Block::BedWhiteFootSouth
            | Block::BedWhiteFootWest
            | Block::BedWhiteFootEast
            | Block::BedWhiteHeadNorth
            | Block::BedWhiteHeadSouth
            | Block::BedWhiteHeadWest
            | Block::BedWhiteHeadEast => 57,
            Block::BedRedFootNorth
            | Block::BedRedFootSouth
            | Block::BedRedFootWest
            | Block::BedRedFootEast
            | Block::BedRedHeadNorth
            | Block::BedRedHeadSouth
            | Block::BedRedHeadWest
            | Block::BedRedHeadEast => 58,
            // beta.4b cave blocks: spare atlas tiles 182..=184.
            Block::Sculk => 182,
            Block::MossBlock => 183,
            Block::DripstoneBlock => 184,
            Block::Fire => 189,
            Block::JungleLog => match face {
                Face::Top | Face::Bottom => 193,
                _ => 192,
            },
            Block::JungleWood => match face {
                Face::Top | Face::Bottom => 193,
                _ => 192,
            },
            Block::JunglePlanks => 194,
            Block::JungleStairsNorth => 194,
            Block::JungleStairsSouth => 194,
            Block::JungleStairsWest => 194,
            Block::JungleStairsEast => 194,
            Block::JungleSlab => 194,
            Block::JungleSlabTop => 194,
            Block::JungleFence => 194,
            Block::JungleDoorLower => 194,
            Block::JungleDoorUpper => 194,
            Block::JungleTrapdoor => 194,
            Block::JungleTrapdoorTop => 194,
            Block::Granite => 195,
            Block::PolishedGranite => 198,
            Block::Diorite => 196,
            Block::PolishedDiorite => 199,
            Block::Andesite => 197,
            Block::PolishedAndesite => 200,
            Block::Tuff => 201,
            Block::Calcite => 202,
            Block::RedSand => 203,
            Block::RedSandstone => 204,
            Block::SmoothStone => 209,
            Block::CobbedDeepslate => 205,
            Block::PolishedDeepslate => 206,
            Block::DeepslateBricks => 207,
            Block::DeepslateTiles => 208,
            // v0.35.3 barrel tiles (148 side, 149 top, 150 bottom).
            Block::Barrel => match face {
                Face::Top => 149,
                Face::Bottom => 150,
                _ => 148,
            },
            // v0.35.7 trapped chest: same tiles as chest.
            Block::TrappedChestNorth => match face {
                Face::Top => 116,
                Face::North => 118,
                _ => 117,
            },
            Block::TrappedChestSouth => match face {
                Face::Top => 116,
                Face::South => 118,
                _ => 117,
            },
            Block::TrappedChestWest => match face {
                Face::Top => 116,
                Face::West => 118,
                _ => 117,
            },
            Block::TrappedChestEast => match face {
                Face::Top => 116,
                Face::East => 118,
                _ => 117,
            },
            // v0.35 chest tiles (116 top, 117 side, 118 front, 119 lid front).
            Block::ChestNorth => match face {
                Face::Top => 116,
                Face::North => 118,
                _ => 117,
            },
            Block::ChestSouth => match face {
                Face::Top => 116,
                Face::South => 118,
                _ => 117,
            },
            Block::ChestWest => match face {
                Face::Top => 116,
                Face::West => 118,
                _ => 117,
            },
            Block::ChestEast => match face {
                Face::Top => 116,
                Face::East => 118,
                _ => 117,
            },
            Block::Other(n) => {
                let index = match face {
                    Face::Top => 0,
                    Face::Bottom => 1,
                    Face::North => 2,
                    Face::South => 3,
                    Face::East => 4,
                    Face::West => 5,
                };
                crate::block_data::GENERATED_BLOCK_TILES
                    .get(n as usize)
                    .map(|tiles| tiles[index])
                    .unwrap_or(0)
            }
        }
    }

    /// Block-light emission level (0..=15), vanilla values.
    pub fn light_emission(self) -> u8 {
        match self {
            Block::Glowstone => 15,
            Block::RedstoneLampOn => 15,
            Block::Fire => 15,
            Block::Lava => 15,
            // Vanilla: one lit candle emits light level 3.
            Block::CandleLit | Block::WhiteCandleLit | Block::OrangeCandleLit => 3,
            Block::RedstoneTorch => 7,
            _ => 0,
        }
    }
}

/// Total registered block types: the hand-written registry plus the
/// generated 1.21.11 tail (see `block_data`).
pub const BLOCK_COUNT: u16 = 256 + crate::block_data::GENERATED_BLOCK_NAMES.len() as u16;

/// Every block that has an item: the hand-written placeables first,
/// then the generated tail whose jar ships an item model - the creative
/// palette source.
pub fn item_blocks() -> impl Iterator<Item = Block> {
    ALL_PLACEABLE.iter().copied().chain(
        (0..crate::block_data::GENERATED_BLOCK_HAS_ITEM.len() as u16)
            .filter(|n| crate::block_data::GENERATED_BLOCK_HAS_ITEM[*n as usize])
            .map(Block::Other),
    )
}

/// Every placeable block (all variants except Air/Water), in id order:
/// the creative palette source list.
pub const ALL_PLACEABLE: [Block; 167] = [
    Block::Grass,
    Block::Dirt,
    Block::Stone,
    Block::Planks,
    Block::Log,
    Block::Leaves,
    Block::Sand,
    Block::Glass,
    Block::Bedrock,
    Block::Cobblestone,
    Block::CraftingTable,
    Block::Sandstone,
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
    Block::StoneBricks,
    Block::Pumpkin,
    Block::Melon,
    Block::Bookshelf,
    Block::HayBale,
    Block::Terracotta,
    Block::WhiteWool,
    Block::RedWool,
    Block::Glowstone,
    Block::QuartzBlock,
    Block::PurpurBlock,
    Block::EndStone,
    Block::Obsidian,
    Block::Netherrack,
    Block::SoulSand,
    Block::Gravel,
    Block::Clay,
    Block::Tnt,
    Block::BirchLog,
    Block::BirchPlanks,
    Block::SpruceLog,
    Block::SprucePlanks,
    Block::Ice,
    Block::Furnace,
    Block::OakStairsNorth,
    Block::OakStairsSouth,
    Block::OakStairsWest,
    Block::OakStairsEast,
    Block::CobbleStairsNorth,
    Block::CobbleStairsSouth,
    Block::CobbleStairsWest,
    Block::CobbleStairsEast,
    Block::OakSlab,
    Block::OakSlabTop,
    Block::CobbleSlab,
    Block::CobbleSlabTop,
    Block::OakFence,
    Block::BirchFence,
    Block::SpruceFence,
    Block::CobblestoneWall,
    Block::OakDoorLower,
    Block::SpruceDoorLower,
    Block::BirchDoorLower,
    Block::OakTrapdoor,
    Block::SpruceTrapdoor,
    Block::BirchTrapdoor,
    Block::Candle,
    Block::WhiteCandle,
    Block::OrangeCandle,
    Block::Lever,
    Block::RedstoneTorch,
    Block::StoneButton,
    Block::WoodenButton,
    Block::RedstoneDust,
    Block::StonePressurePlate,
    Block::WoodenPressurePlate,
    Block::PistonNorth,
    Block::StickyPistonNorth,
    Block::RepeaterNorth,
    Block::ChestSouth,
    Block::ComparatorNorth,
    Block::RedstoneLamp,
    Block::Barrel,
    Block::BedWhiteFootNorth,
    Block::BedRedFootNorth,
    Block::TrappedChestSouth,
    // beta.4b cave blocks.
    Block::Sculk,
    Block::MossBlock,
    Block::DripstoneBlock,
    Block::JungleLog,
    Block::JungleWood,
    Block::JunglePlanks,
    Block::JungleStairsNorth,
    Block::JungleStairsSouth,
    Block::JungleStairsWest,
    Block::JungleStairsEast,
    Block::JungleSlab,
    Block::JungleSlabTop,
    Block::JungleFence,
    Block::JungleDoorLower,
    Block::JungleDoorUpper,
    Block::JungleTrapdoor,
    Block::JungleTrapdoorTop,
    Block::Granite,
    Block::PolishedGranite,
    Block::Diorite,
    Block::PolishedDiorite,
    Block::Andesite,
    Block::PolishedAndesite,
    Block::Tuff,
    Block::Calcite,
    Block::RedSand,
    Block::RedSandstone,
    Block::SmoothStone,
    Block::CobbedDeepslate,
    Block::PolishedDeepslate,
    Block::DeepslateBricks,
    Block::DeepslateTiles,
    Block::SnowBlock,
    Block::CoarseDirt,
    Block::PackedIce,
    Block::PowderSnow,
    Block::WhiteTerracotta,
    Block::OrangeTerracotta,
    Block::YellowTerracotta,
    Block::RedTerracotta,
    Block::BrownTerracotta,
    Block::LightGrayTerracotta,
    Block::Mud,
    Block::Podzol,
    Block::Mycelium,
    Block::DeepslateIronOre,
    Block::RawIronBlock,
    Block::RawCopperBlock,
    Block::DeepslateCoalOre,
    Block::DeepslateCopperOre,
    Block::DeepslateGoldOre,
    Block::DeepslateRedstoneOre,
    Block::DeepslateLapisOre,
    Block::DeepslateDiamondOre,
    Block::DeepslateEmeraldOre,
    Block::InfestedStone,
    Block::InfestedDeepslate,
    Block::DarkOakPlanks,
    Block::DarkOakFence,
    Block::Rail,
    Block::Cobweb,
    Block::GlowLichen,
    Block::PointedDripstone,
    Block::AmethystBlock,
    Block::BuddingAmethyst,
    Block::AmethystCluster,
    Block::SmallAmethystBud,
    Block::MediumAmethystBud,
    Block::LargeAmethystBud,
    Block::SmoothBasalt,
    Block::ChiseledSandstone,
    Block::CutSandstone,
    Block::SandstoneStairsNorth,
    Block::SandstoneStairsSouth,
    Block::SandstoneStairsWest,
    Block::SandstoneStairsEast,
    Block::SandstoneSlab,
    Block::SandstoneSlabTop,
];

pub const HOTBAR: [Block; 9] = [
    Block::Grass,
    Block::Dirt,
    Block::Stone,
    Block::Cobblestone,
    Block::Planks,
    Block::Log,
    Block::Leaves,
    Block::Glass,
    Block::Sand,
];

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Block; 256] = [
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
        Block::StoneBricks,
        Block::Pumpkin,
        Block::Melon,
        Block::Bookshelf,
        Block::HayBale,
        Block::Terracotta,
        Block::WhiteWool,
        Block::RedWool,
        Block::Glowstone,
        Block::QuartzBlock,
        Block::PurpurBlock,
        Block::EndStone,
        Block::Obsidian,
        Block::Netherrack,
        Block::SoulSand,
        Block::Gravel,
        Block::Clay,
        Block::Tnt,
        Block::BirchLog,
        Block::BirchPlanks,
        Block::SpruceLog,
        Block::SprucePlanks,
        Block::Ice,
        Block::Furnace,
        Block::OakStairsNorth,
        Block::OakStairsSouth,
        Block::OakStairsWest,
        Block::OakStairsEast,
        Block::CobbleStairsNorth,
        Block::CobbleStairsSouth,
        Block::CobbleStairsWest,
        Block::CobbleStairsEast,
        Block::OakSlab,
        Block::OakSlabTop,
        Block::CobbleSlab,
        Block::CobbleSlabTop,
        Block::OakFence,
        Block::BirchFence,
        Block::SpruceFence,
        Block::CobblestoneWall,
        Block::OakDoorLower,
        Block::OakDoorUpper,
        Block::SpruceDoorLower,
        Block::SpruceDoorUpper,
        Block::BirchDoorLower,
        Block::BirchDoorUpper,
        Block::OakTrapdoor,
        Block::OakTrapdoorTop,
        Block::SpruceTrapdoor,
        Block::SpruceTrapdoorTop,
        Block::BirchTrapdoor,
        Block::BirchTrapdoorTop,
        Block::Candle,
        Block::WhiteCandle,
        Block::OrangeCandle,
        Block::OakDoorLowerOpen,
        Block::OakDoorUpperOpen,
        Block::SpruceDoorLowerOpen,
        Block::SpruceDoorUpperOpen,
        Block::BirchDoorLowerOpen,
        Block::BirchDoorUpperOpen,
        Block::OakTrapdoorOpen,
        Block::OakTrapdoorTopOpen,
        Block::SpruceTrapdoorOpen,
        Block::SpruceTrapdoorTopOpen,
        Block::BirchTrapdoorOpen,
        Block::BirchTrapdoorTopOpen,
        Block::CandleLit,
        Block::WhiteCandleLit,
        Block::OrangeCandleLit,
        Block::Lever,
        Block::LeverOn,
        Block::RedstoneTorch,
        Block::StoneButton,
        Block::StoneButtonPressed,
        Block::WoodenButton,
        Block::WoodenButtonPressed,
        Block::RedstoneDust,
        Block::StonePressurePlate,
        Block::StonePressurePlatePressed,
        Block::WoodenPressurePlate,
        Block::WoodenPressurePlatePressed,
        Block::PistonNorth,
        Block::PistonSouth,
        Block::PistonWest,
        Block::PistonEast,
        Block::PistonUp,
        Block::PistonDown,
        Block::StickyPistonNorth,
        Block::StickyPistonSouth,
        Block::StickyPistonWest,
        Block::StickyPistonEast,
        Block::StickyPistonUp,
        Block::StickyPistonDown,
        Block::PistonHeadNorth,
        Block::PistonHeadSouth,
        Block::PistonHeadWest,
        Block::PistonHeadEast,
        Block::PistonHeadUp,
        Block::PistonHeadDown,
        Block::RepeaterNorth,
        Block::RepeaterNorthOn,
        Block::RepeaterSouth,
        Block::RepeaterSouthOn,
        Block::RepeaterWest,
        Block::RepeaterWestOn,
        Block::RepeaterEast,
        Block::RepeaterEastOn,
        Block::ChestNorth,
        Block::ChestSouth,
        Block::ChestWest,
        Block::ChestEast,
        Block::ComparatorNorth,
        Block::ComparatorNorthOn,
        Block::ComparatorNorthSubtract,
        Block::ComparatorNorthSubtractOn,
        Block::ComparatorSouth,
        Block::ComparatorSouthOn,
        Block::ComparatorSouthSubtract,
        Block::ComparatorSouthSubtractOn,
        Block::ComparatorWest,
        Block::ComparatorWestOn,
        Block::ComparatorWestSubtract,
        Block::ComparatorWestSubtractOn,
        Block::ComparatorEast,
        Block::ComparatorEastOn,
        Block::ComparatorEastSubtract,
        Block::ComparatorEastSubtractOn,
        Block::RedstoneLamp,
        Block::RedstoneLampOn,
        Block::Barrel,
        Block::BedWhiteFootNorth,
        Block::BedWhiteFootSouth,
        Block::BedWhiteFootWest,
        Block::BedWhiteFootEast,
        Block::BedWhiteHeadNorth,
        Block::BedWhiteHeadSouth,
        Block::BedWhiteHeadWest,
        Block::BedWhiteHeadEast,
        Block::BedRedFootNorth,
        Block::BedRedFootSouth,
        Block::BedRedFootWest,
        Block::BedRedFootEast,
        Block::BedRedHeadNorth,
        Block::BedRedHeadSouth,
        Block::BedRedHeadWest,
        Block::BedRedHeadEast,
        Block::TrappedChestNorth,
        Block::TrappedChestSouth,
        Block::TrappedChestWest,
        Block::TrappedChestEast,
        Block::Sculk,
        Block::MossBlock,
        Block::DripstoneBlock,
        Block::Fire,
        Block::JungleLog,
        Block::JungleWood,
        Block::JunglePlanks,
        Block::JungleStairsNorth,
        Block::JungleStairsSouth,
        Block::JungleStairsWest,
        Block::JungleStairsEast,
        Block::JungleSlab,
        Block::JungleSlabTop,
        Block::JungleFence,
        Block::JungleDoorLower,
        Block::JungleDoorUpper,
        Block::JungleTrapdoor,
        Block::JungleTrapdoorTop,
        Block::Granite,
        Block::PolishedGranite,
        Block::Diorite,
        Block::PolishedDiorite,
        Block::Andesite,
        Block::PolishedAndesite,
        Block::Tuff,
        Block::Calcite,
        Block::RedSand,
        Block::RedSandstone,
        Block::SmoothStone,
        Block::CobbedDeepslate,
        Block::PolishedDeepslate,
        Block::DeepslateBricks,
        Block::DeepslateTiles,
        Block::Lava,
        Block::SnowBlock,
        Block::CoarseDirt,
        Block::PackedIce,
        Block::PowderSnow,
        Block::WhiteTerracotta,
        Block::OrangeTerracotta,
        Block::YellowTerracotta,
        Block::RedTerracotta,
        Block::BrownTerracotta,
        Block::LightGrayTerracotta,
        Block::Mud,
        Block::Podzol,
        Block::Mycelium,
        Block::DeepslateIronOre,
        Block::RawIronBlock,
        Block::RawCopperBlock,
        Block::DeepslateCoalOre,
        Block::DeepslateCopperOre,
        Block::DeepslateGoldOre,
        Block::DeepslateRedstoneOre,
        Block::DeepslateLapisOre,
        Block::DeepslateDiamondOre,
        Block::DeepslateEmeraldOre,
        Block::InfestedStone,
        Block::InfestedDeepslate,
        Block::DarkOakPlanks,
        Block::DarkOakFence,
        Block::Rail,
        Block::Cobweb,
        Block::GlowLichen,
        Block::PointedDripstone,
        Block::AmethystBlock,
        Block::BuddingAmethyst,
        Block::AmethystCluster,
        Block::SmallAmethystBud,
        Block::MediumAmethystBud,
        Block::LargeAmethystBud,
        Block::SmoothBasalt,
        Block::ChiseledSandstone,
        Block::CutSandstone,
        Block::SandstoneStairsNorth,
        Block::SandstoneStairsSouth,
        Block::SandstoneStairsWest,
        Block::SandstoneStairsEast,
        Block::SandstoneSlab,
        Block::SandstoneSlabTop,
    ];

    #[test]
    fn block_ids_roundtrip() {
        for (i, &b) in ALL.iter().enumerate() {
            assert_eq!(b.id(), i as u16, "id of {:?}", b);
            assert_eq!(Block::from_id(b.id()), b);
        }
        assert_eq!(Block::from_id(BLOCK_COUNT), Block::Air);
    }

    #[test]
    fn chest_family_facing_tiles_and_flags() {
        // Vanilla: hardness 2.5, solid cube collision, front = FACING.
        for (block, front) in [
            (Block::ChestNorth, Face::North),
            (Block::ChestSouth, Face::South),
            (Block::ChestWest, Face::West),
            (Block::ChestEast, Face::East),
        ] {
            assert!(block.is_chest());
            assert_eq!(block.hardness(), 2.5);
            assert!(block.is_solid());
            assert!(!block.is_opaque());
            assert!(block.is_transparent());
            assert_eq!(block.tile(Face::Top), 116);
            assert_eq!(block.tile(front), 118);
            assert_eq!(block.chest_item(), Some(Block::ChestSouth));
            assert_eq!(block.canonical_name(), "minecraft:chest");
            assert_eq!(Block::chest_variant(block.chest_facing().unwrap()), block);
        }
        assert!(!Block::Furnace.is_chest());
        assert_eq!(Block::chest_variant([9, 9, 9]), Block::ChestEast);
    }

    #[test]
    fn block_water_and_glass_flags() {
        assert!(!Block::Water.is_opaque());
        assert!(!Block::Water.is_solid());
        assert!(Block::Water.is_transparent());

        assert!(!Block::Glass.is_opaque());
        assert!(Block::Glass.is_solid());
        assert!(Block::Glass.is_transparent());

        assert!(!Block::Air.is_opaque());
        assert!(!Block::Air.is_solid());
        assert!(Block::Air.is_transparent());

        // Leaves: opaque (full alpha) and solid, not transparent.
        assert!(Block::Leaves.is_opaque());
        assert!(Block::Leaves.is_solid());
        assert!(!Block::Leaves.is_transparent());

        assert!(Block::Grass.is_opaque());
        assert!(Block::Grass.is_solid());
        assert!(!Block::Grass.is_transparent());
    }

    #[test]
    fn block_grass_tiles_by_face() {
        assert_eq!(Block::Grass.tile(Face::Top), 0);
        assert_eq!(Block::Grass.tile(Face::Bottom), 2);
        for face in [Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::Grass.tile(face), 1, "grass side {:?}", face);
        }
    }

    #[test]
    fn block_tiles() {
        for face in [Face::Top, Face::Bottom, Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::Dirt.tile(face), 2);
            assert_eq!(Block::Stone.tile(face), 3);
            assert_eq!(Block::Planks.tile(face), 4);
            assert_eq!(Block::Leaves.tile(face), 7);
            assert_eq!(Block::Sand.tile(face), 8);
            assert_eq!(Block::Glass.tile(face), 9);
            assert_eq!(Block::Water.tile(face), 10);
            assert_eq!(Block::Bedrock.tile(face), 11);
            assert_eq!(Block::Cobblestone.tile(face), 12);
        }
        assert_eq!(Block::Log.tile(Face::Top), 6);
        assert_eq!(Block::Log.tile(Face::Bottom), 6);
        for face in [Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::Log.tile(face), 5, "log side {:?}", face);
        }
    }

    #[test]
    fn block_canonical_names() {
        assert_eq!(Block::Grass.canonical_name(), "minecraft:grass_block");
        assert_eq!(Block::Log.canonical_name(), "minecraft:oak_log");
        let expected = [
            "minecraft:air",
            "minecraft:grass_block",
            "minecraft:dirt",
            "minecraft:stone",
            "minecraft:oak_planks",
            "minecraft:oak_log",
            "minecraft:oak_leaves",
            "minecraft:sand",
            "minecraft:glass",
            "minecraft:water",
            "minecraft:bedrock",
            "minecraft:cobblestone",
            "minecraft:crafting_table",
            "minecraft:sandstone",
            "minecraft:snow_block",
            "minecraft:cactus",
            "minecraft:deepslate",
            "minecraft:coal_ore",
            "minecraft:iron_ore",
            "minecraft:copper_ore",
            "minecraft:gold_ore",
            "minecraft:redstone_ore",
            "minecraft:lapis_ore",
            "minecraft:diamond_ore",
            "minecraft:emerald_ore",
        ];
        for (&b, &name) in ALL.iter().zip(expected.iter()) {
            assert_eq!(b.canonical_name(), name, "canonical name of {:?}", b);
        }
    }

    #[test]
    fn block_face_normals() {
        assert_eq!(Face::Top.normal(), [0, 1, 0]);
        assert_eq!(Face::Bottom.normal(), [0, -1, 0]);
        assert_eq!(Face::North.normal(), [0, 0, -1]);
        assert_eq!(Face::South.normal(), [0, 0, 1]);
        assert_eq!(Face::East.normal(), [1, 0, 0]);
        assert_eq!(Face::West.normal(), [-1, 0, 0]);
    }

    #[test]
    fn block_hardness() {
        assert_eq!(Block::Grass.hardness(), 0.5);
        assert_eq!(Block::Dirt.hardness(), 0.5);
        assert_eq!(Block::Sand.hardness(), 0.5);
        assert_eq!(Block::Stone.hardness(), 1.5);
        assert_eq!(Block::Cobblestone.hardness(), 2.0);
        assert_eq!(Block::Planks.hardness(), 2.0);
        assert_eq!(Block::Log.hardness(), 2.0);
        assert_eq!(Block::Leaves.hardness(), 0.2);
        assert_eq!(Block::Glass.hardness(), 0.3);
        assert_eq!(Block::Bedrock.hardness(), -1.0);
        assert_eq!(Block::Air.hardness(), 0.0);
        assert_eq!(Block::Water.hardness(), 0.0);
    }

    #[test]
    fn block_break_ticks_hand() {
        assert_eq!(Block::Dirt.break_ticks_hand(), Some(15));
        assert_eq!(Block::Grass.break_ticks_hand(), Some(15));
        assert_eq!(Block::Sand.break_ticks_hand(), Some(15));
        assert_eq!(Block::Stone.break_ticks_hand(), Some(45));
        assert_eq!(Block::Cobblestone.break_ticks_hand(), Some(60));
        assert_eq!(Block::Planks.break_ticks_hand(), Some(60));
        assert_eq!(Block::Log.break_ticks_hand(), Some(60));
        assert_eq!(Block::Leaves.break_ticks_hand(), Some(6));
        assert_eq!(Block::Glass.break_ticks_hand(), Some(9));
        assert_eq!(Block::Bedrock.break_ticks_hand(), None);
        assert_eq!(Block::Air.break_ticks_hand(), None);
        assert_eq!(Block::Water.break_ticks_hand(), None);
    }

    #[test]
    fn block_break_seconds_hand() {
        let cases: [(Block, f32); 9] = [
            (Block::Dirt, 0.75),
            (Block::Grass, 0.75),
            (Block::Sand, 0.75),
            (Block::Stone, 2.25),
            (Block::Cobblestone, 3.0),
            (Block::Planks, 3.0),
            (Block::Log, 3.0),
            (Block::Leaves, 0.3),
            (Block::Glass, 0.45),
        ];
        for (b, expected) in cases {
            let got = b.break_seconds_hand().unwrap();
            assert!(
                (got - expected).abs() < 1e-6,
                "break seconds of {:?}: got {}, expected {}",
                b,
                got,
                expected
            );
        }
        assert_eq!(Block::Bedrock.break_seconds_hand(), None);
        assert_eq!(Block::Air.break_seconds_hand(), None);
        assert_eq!(Block::Water.break_seconds_hand(), None);
    }

    #[test]
    fn block_is_survival_breakable() {
        for b in [
            Block::Grass,
            Block::Dirt,
            Block::Sand,
            Block::Stone,
            Block::Cobblestone,
            Block::Planks,
            Block::Log,
            Block::Leaves,
            Block::Glass,
        ] {
            assert!(b.is_survival_breakable(), "{:?} should be breakable", b);
            assert_eq!(
                b.is_survival_breakable(),
                b.break_ticks_hand().is_some(),
                "{:?} breakable iff ticks is Some",
                b
            );
        }
        for b in [Block::Bedrock, Block::Air, Block::Water] {
            assert!(!b.is_survival_breakable(), "{:?} should not be breakable", b);
        }
    }

    #[test]
    fn block_crafting_table_properties() {
        let b = Block::CraftingTable;
        assert_eq!(b.id(), 12);
        assert_eq!(Block::from_id(12), b);
        assert_eq!(b.name(), "crafting_table");
        assert_eq!(b.canonical_name(), "minecraft:crafting_table");
        assert!(b.is_opaque());
        assert!(b.is_solid());
        assert!(!b.is_transparent());
        assert_eq!(b.hardness(), 2.5);
        assert_eq!(b.break_ticks_hand(), Some(75));
        assert_eq!(b.break_seconds_hand(), Some(3.75));
        assert!(b.is_survival_breakable());
        assert_eq!(b.tile(Face::Top), 16);
        assert_eq!(b.tile(Face::North), 17);
        assert_eq!(b.tile(Face::South), 17);
        assert_eq!(b.tile(Face::East), 17);
        assert_eq!(b.tile(Face::West), 18);
        assert_eq!(b.tile(Face::Bottom), 4);
    }

    #[test]
    fn block_v06_ids_names_and_flags() {
        let cases: [(Block, u16, &str, &str); 12] = [
            (Block::Sandstone, 13, "sandstone", "minecraft:sandstone"),
            (Block::SnowyGrass, 14, "snowy_grass", "minecraft:snow_block"),
            (Block::Cactus, 15, "cactus", "minecraft:cactus"),
            (Block::Deepslate, 16, "deepslate", "minecraft:deepslate"),
            (Block::CoalOre, 17, "coal_ore", "minecraft:coal_ore"),
            (Block::IronOre, 18, "iron_ore", "minecraft:iron_ore"),
            (Block::CopperOre, 19, "copper_ore", "minecraft:copper_ore"),
            (Block::GoldOre, 20, "gold_ore", "minecraft:gold_ore"),
            (Block::RedstoneOre, 21, "redstone_ore", "minecraft:redstone_ore"),
            (Block::LapisOre, 22, "lapis_ore", "minecraft:lapis_ore"),
            (Block::DiamondOre, 23, "diamond_ore", "minecraft:diamond_ore"),
            (Block::EmeraldOre, 24, "emerald_ore", "minecraft:emerald_ore"),
        ];
        for (b, id, name, canonical) in cases {
            assert_eq!(b.id(), id, "id of {:?}", b);
            assert_eq!(Block::from_id(id), b, "from_id({}) roundtrip", id);
            assert_eq!(b.name(), name, "name of {:?}", b);
            assert_eq!(b.canonical_name(), canonical, "canonical of {:?}", b);
            assert!(b.is_opaque(), "{:?} must be opaque", b);
            assert!(b.is_solid(), "{:?} must be solid", b);
            assert!(!b.is_transparent(), "{:?} must not be transparent", b);
        }
    }

    #[test]
    fn block_v06_hardness_table() {
        assert_eq!(Block::Sandstone.hardness(), 1.5);
        assert_eq!(Block::SnowyGrass.hardness(), 0.5);
        assert_eq!(Block::Cactus.hardness(), 0.4);
        assert_eq!(Block::Deepslate.hardness(), 3.0);
        for ore in [
            Block::CoalOre,
            Block::IronOre,
            Block::CopperOre,
            Block::GoldOre,
            Block::RedstoneOre,
            Block::LapisOre,
            Block::DiamondOre,
            Block::EmeraldOre,
        ] {
            assert_eq!(ore.hardness(), 3.0, "hardness of {:?}", ore);
            assert_eq!(ore.break_ticks_hand(), Some(90), "ticks of {:?}", ore);
        }
        assert_eq!(Block::Sandstone.break_ticks_hand(), Some(45));
        assert_eq!(Block::SnowyGrass.break_ticks_hand(), Some(15));
        assert_eq!(Block::Cactus.break_ticks_hand(), Some(12));
        assert_eq!(Block::Deepslate.break_ticks_hand(), Some(90));
    }

    #[test]
    fn block_v06_tiles_by_face() {
        let all_faces = [
            Face::Top,
            Face::Bottom,
            Face::North,
            Face::South,
            Face::East,
            Face::West,
        ];
        for face in all_faces {
            assert_eq!(Block::CoalOre.tile(face), 28, "coal {:?}", face);
            assert_eq!(Block::IronOre.tile(face), 29, "iron {:?}", face);
            assert_eq!(Block::CopperOre.tile(face), 30, "copper {:?}", face);
            assert_eq!(Block::GoldOre.tile(face), 31, "gold {:?}", face);
            assert_eq!(Block::RedstoneOre.tile(face), 32, "redstone {:?}", face);
            assert_eq!(Block::LapisOre.tile(face), 33, "lapis {:?}", face);
            assert_eq!(Block::DiamondOre.tile(face), 34, "diamond {:?}", face);
            assert_eq!(Block::EmeraldOre.tile(face), 35, "emerald {:?}", face);
        }
        // Sandstone: top 45, bottom 46, sides 22.
        assert_eq!(Block::Sandstone.tile(Face::Top), 45);
        assert_eq!(Block::Sandstone.tile(Face::Bottom), 46);
        for face in [Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::Sandstone.tile(face), 22, "sandstone side {:?}", face);
        }
        // Deepslate: top/bottom 44, sides 27.
        assert_eq!(Block::Deepslate.tile(Face::Top), 44);
        assert_eq!(Block::Deepslate.tile(Face::Bottom), 44);
        for face in [Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::Deepslate.tile(face), 27, "deepslate side {:?}", face);
        }
        // SnowyGrass: snow top, dirt bottom, snowy-grass sides.
        assert_eq!(Block::SnowyGrass.tile(Face::Top), 23);
        assert_eq!(Block::SnowyGrass.tile(Face::Bottom), 2);
        for face in [Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::SnowyGrass.tile(face), 24, "snowy side {:?}", face);
        }
        // Cactus: side 25, top 26, bottom 47.
        assert_eq!(Block::Cactus.tile(Face::Top), 26);
        assert_eq!(Block::Cactus.tile(Face::Bottom), 47);
        for face in [Face::North, Face::South, Face::East, Face::West] {
            assert_eq!(Block::Cactus.tile(face), 25, "cactus side {:?}", face);
        }
    }

    #[test]
    fn block_hotbar() {
        assert_eq!(
            HOTBAR,
            [
                Block::Grass,
                Block::Dirt,
                Block::Stone,
                Block::Cobblestone,
                Block::Planks,
                Block::Log,
                Block::Leaves,
                Block::Glass,
                Block::Sand,
            ]
        );
    }

    #[test]
    fn block_v022_doors_trapdoors_candles() {
        // ids 65..=79 roundtrip + door pairing.
        assert_eq!(Block::OakDoorLower.id(), 65);
        assert_eq!(Block::OakDoorUpper.id(), 66);
        assert_eq!(Block::SpruceDoorLower.id(), 67);
        assert_eq!(Block::BirchDoorUpper.id(), 70);
        assert_eq!(Block::OakTrapdoor.id(), 71);
        assert_eq!(Block::BirchTrapdoorTop.id(), 76);
        assert_eq!(Block::Candle.id(), 77);
        assert_eq!(Block::WhiteCandle.id(), 78);
        assert_eq!(Block::OrangeCandle.id(), 79);
        assert_eq!(Block::OakDoorLower.door_pair(), Some(Block::OakDoorUpper));
        assert_eq!(Block::OakDoorUpper.door_pair(), Some(Block::OakDoorLower));
        assert_eq!(Block::SpruceDoorLower.door_pair(), Some(Block::SpruceDoorUpper));
        assert_eq!(Block::BirchDoorUpper.door_pair(), Some(Block::BirchDoorLower));
        assert_eq!(Block::Stone.door_pair(), None);
        assert!(Block::OakDoorLower.is_door_lower());
        assert!(!Block::OakDoorUpper.is_door_lower());
        assert_eq!(Block::OakDoorLower.canonical_name(), "minecraft:oak_door");
        assert_eq!(Block::OakDoorUpper.canonical_name(), "minecraft:oak_door");
        assert_eq!(Block::SpruceTrapdoorTop.canonical_name(), "minecraft:spruce_trapdoor");
        assert_eq!(Block::Candle.canonical_name(), "minecraft:candle");
        assert_eq!(Block::WhiteCandle.canonical_name(), "minecraft:white_candle");
        assert_eq!(Block::OrangeCandle.canonical_name(), "minecraft:orange_candle");
        // Doors/trapdoors solid but non-opaque; candles non-solid.
        for b in [Block::OakDoorLower, Block::SpruceTrapdoorTop, Block::BirchTrapdoor] {
            assert!(b.is_solid(), "{b:?}");
            assert!(!b.is_opaque(), "{b:?}");
            assert!(b.is_transparent(), "{b:?}");
        }
        for b in [Block::Candle, Block::WhiteCandle, Block::OrangeCandle] {
            assert!(!b.is_solid(), "{b:?}");
            assert!(!b.is_opaque(), "{b:?}");
        }
        assert_eq!(Block::OakDoorLower.hardness(), 3.0);
        assert_eq!(Block::OakTrapdoor.hardness(), 3.0);
        assert_eq!(Block::Candle.hardness(), 0.1);
        assert_eq!(Block::OakDoorLower.tile(Face::North), 109);
        assert_eq!(Block::OakDoorUpper.tile(Face::North), 110);
        assert_eq!(Block::SpruceTrapdoor.tile(Face::North), 133);
        assert_eq!(Block::OrangeCandle.tile(Face::North), 139);
    }

    #[test]
    fn block_v023_open_and_lit_toggles() {
        assert_eq!(Block::OakDoorLowerOpen.id(), 80);
        assert_eq!(Block::BirchDoorUpperOpen.id(), 85);
        assert_eq!(Block::OakTrapdoorOpen.id(), 86);
        assert_eq!(Block::BirchTrapdoorTopOpen.id(), 91);
        assert_eq!(Block::CandleLit.id(), 92);
        assert_eq!(Block::OrangeCandleLit.id(), 94);
        // Door toggle maps each half to its own open counterpart and back.
        assert_eq!(Block::OakDoorLower.toggled_open(), Some(Block::OakDoorLowerOpen));
        assert_eq!(Block::OakDoorLowerOpen.toggled_open(), Some(Block::OakDoorLower));
        assert_eq!(Block::SpruceDoorUpper.toggled_open(), Some(Block::SpruceDoorUpperOpen));
        // Open halves pair with open halves.
        assert_eq!(Block::OakDoorLowerOpen.door_pair(), Some(Block::OakDoorUpperOpen));
        assert_eq!(Block::BirchDoorUpperOpen.door_pair(), Some(Block::BirchDoorLowerOpen));
        assert!(Block::BirchDoorLowerOpen.is_door_lower());
        assert!(!Block::BirchDoorUpperOpen.is_door_lower());
        // Trapdoor toggle.
        assert_eq!(Block::OakTrapdoor.toggled_open(), Some(Block::OakTrapdoorOpen));
        assert_eq!(Block::SpruceTrapdoorTopOpen.toggled_open(), Some(Block::SpruceTrapdoorTop));
        assert_eq!(Block::Stone.toggled_open(), None);
        // Candle lit toggle + emission.
        assert_eq!(Block::Candle.candle_toggled(), Some(Block::CandleLit));
        assert_eq!(Block::WhiteCandleLit.candle_toggled(), Some(Block::WhiteCandle));
        assert_eq!(Block::CandleLit.light_emission(), 3);
        assert_eq!(Block::Candle.light_emission(), 0);
        assert_eq!(Block::Stone.candle_toggled(), None);
        // Canonical names collapse to the base block.
        assert_eq!(Block::OakDoorUpperOpen.canonical_name(), "minecraft:oak_door");
        assert_eq!(Block::BirchTrapdoorTopOpen.canonical_name(), "minecraft:birch_trapdoor");
        assert_eq!(Block::WhiteCandleLit.canonical_name(), "minecraft:white_candle");
        // Open doors/trapdoors are solid; lit candles are not.
        assert!(Block::OakDoorLowerOpen.is_solid());
        assert!(Block::SpruceTrapdoorOpen.is_solid());
        assert!(!Block::OrangeCandleLit.is_solid());
    }

    #[test]
    fn block_v025_power_sources() {
        assert_eq!(Block::Lever.id(), 95);
        assert_eq!(Block::LeverOn.id(), 96);
        assert_eq!(Block::RedstoneTorch.id(), 97);
        assert_eq!(Block::StoneButton.id(), 98);
        assert_eq!(Block::WoodenButtonPressed.id(), 101);
        assert_eq!(Block::Lever.power_toggled(), Some(Block::LeverOn));
        assert_eq!(Block::LeverOn.power_toggled(), Some(Block::Lever));
        assert_eq!(Block::StoneButton.power_toggled(), Some(Block::StoneButtonPressed));
        assert_eq!(Block::WoodenButtonPressed.power_toggled(), Some(Block::WoodenButton));
        assert_eq!(Block::RedstoneTorch.power_toggled(), None);
        assert!(Block::LeverOn.is_power_source_on());
        assert!(Block::RedstoneTorch.is_power_source_on());
        assert!(Block::StoneButtonPressed.is_power_source_on());
        assert!(!Block::Lever.is_power_source_on());
        assert!(!Block::WoodenButton.is_power_source_on());
        assert_eq!(Block::RedstoneTorch.light_emission(), 7);
        assert_eq!(Block::Lever.canonical_name(), "minecraft:lever");
        assert_eq!(Block::LeverOn.canonical_name(), "minecraft:lever");
        assert_eq!(Block::StoneButtonPressed.canonical_name(), "minecraft:stone_button");
        assert_eq!(Block::WoodenButton.canonical_name(), "minecraft:oak_button");
        for b in [Block::Lever, Block::RedstoneTorch, Block::StoneButtonPressed] {
            assert!(!b.is_solid(), "{b:?}");
            assert!(!b.is_opaque(), "{b:?}");
            assert!(b.is_transparent(), "{b:?}");
        }
        assert_eq!(Block::Lever.hardness(), 0.5);
        assert_eq!(Block::RedstoneTorch.hardness(), 0.0);
    }

    #[test]
    fn block_v026_dust_and_plates() {
        assert_eq!(Block::RedstoneDust.id(), 102);
        assert_eq!(Block::StonePressurePlate.id(), 103);
        assert_eq!(Block::WoodenPressurePlatePressed.id(), 106);
        assert_eq!(
            Block::StonePressurePlate.plate_toggled(),
            Some(Block::StonePressurePlatePressed)
        );
        assert_eq!(
            Block::WoodenPressurePlatePressed.plate_toggled(),
            Some(Block::WoodenPressurePlate)
        );
        assert_eq!(Block::Lever.plate_toggled(), None);
        assert!(Block::StonePressurePlatePressed.is_power_source_on());
        assert!(Block::WoodenPressurePlatePressed.is_power_source_on());
        assert!(!Block::RedstoneDust.is_power_source_on(), "dust level lives in the world map");
        assert_eq!(Block::RedstoneDust.canonical_name(), "minecraft:redstone_wire");
        assert_eq!(
            Block::WoodenPressurePlatePressed.canonical_name(),
            "minecraft:oak_pressure_plate"
        );
        assert_eq!(Block::RedstoneDust.hardness(), 0.0);
        assert_eq!(Block::StonePressurePlate.hardness(), 0.5);
    }

    #[test]
    fn block_v028_pistons() {
        assert_eq!(Block::PistonNorth.id(), 107);
        assert_eq!(Block::StickyPistonDown.id(), 118);
        assert_eq!(Block::PistonHeadUp.id(), 123);
        assert_eq!(Block::PistonEast.piston_facing(), Some([1, 0, 0]));
        assert_eq!(Block::StickyPistonDown.piston_facing(), Some([0, -1, 0]));
        assert_eq!(Block::Stone.piston_facing(), None);
        assert!(Block::PistonNorth.is_piston_base());
        assert!(Block::StickyPistonWest.is_sticky_piston());
        assert!(Block::PistonHeadEast.is_piston_head());
        assert_eq!(Block::piston_variant(true, [0, 0, 1]), Block::StickyPistonSouth);
        assert_eq!(Block::piston_variant(false, [0, 1, 0]), Block::PistonUp);
        assert_eq!(Block::piston_head_variant([-1, 0, 0]), Block::PistonHeadWest);
        assert_eq!(Block::PistonDown.canonical_name(), "minecraft:piston");
        assert_eq!(Block::StickyPistonUp.canonical_name(), "minecraft:sticky_piston");
        assert_eq!(Block::PistonHeadSouth.canonical_name(), "minecraft:piston_head");
        assert!(Block::Stone.is_pushable());
        assert!(!Block::Bedrock.is_pushable());
        assert!(!Block::Obsidian.is_pushable());
        assert!(!Block::PistonNorth.is_pushable());
        assert!(!Block::PistonHeadEast.is_pushable());
        assert!(!Block::Air.is_pushable());
        assert_eq!(Block::PistonEast.tile(Face::East), 113);
        assert_eq!(Block::PistonEast.tile(Face::North), 112);
        assert_eq!(Block::PistonUp.tile(Face::Top), 113);
        assert_eq!(Block::PistonHeadNorth.tile(Face::North), 112);
        assert_eq!(Block::PistonNorth.hardness(), 1.5);
    }

    #[test]
    fn block_v029_repeaters() {
        assert_eq!(Block::RepeaterNorth.id(), 125);
        assert_eq!(Block::RepeaterEastOn.id(), 132);
        assert_eq!(Block::RepeaterSouth.repeater_facing(), Some([0, 0, 1]));
        assert_eq!(Block::RepeaterWestOn.repeater_facing(), Some([-1, 0, 0]));
        assert!(Block::RepeaterNorthOn.is_repeater_on());
        assert!(!Block::RepeaterNorth.is_repeater_on());
        assert!(!Block::RepeaterNorth.is_power_source_on(), "diode: direction matters");
        assert!(!Block::PistonHeadEast.is_power_source_on(), "heads never emit power");
        assert!(!Block::PistonHeadEast.is_piston_head() == false);
        assert_eq!(
            Block::repeater_variant([1, 0, 0], true),
            Block::RepeaterEastOn
        );
        assert_eq!(
            Block::repeater_variant([0, 0, -1], false),
            Block::RepeaterNorth
        );
        assert_eq!(Block::RepeaterNorthOn.canonical_name(), "minecraft:repeater");
        assert!(!Block::RepeaterNorth.is_solid());
        assert!(Block::PistonHeadEast.is_solid(), "heads are standable");
        assert!(!Block::RepeaterNorth.is_pushable());
        assert_eq!(Block::RepeaterSouth.hardness(), 0.5);
    }

    #[test]
    fn v0354_bed_ids_and_helpers() {
        assert_eq!(Block::BedWhiteFootNorth.id(), 156);
        assert_eq!(Block::BedRedHeadEast.id(), 171);
        for b in [Block::BedWhiteFootNorth, Block::BedWhiteHeadSouth, Block::BedRedFootEast, Block::BedRedHeadWest] {
            assert_eq!(Block::from_id(b.id()), b);
        }
        let foot = Block::BedRedFootEast;
        assert!(foot.is_bed() && foot.is_bed_foot());
        assert_eq!(foot.bed_facing(), Some([1, 0, 0]));
        assert_eq!(foot.bed_head_variant(), Some(Block::BedRedHeadEast));
        assert_eq!(foot.bed_partner_pos([10, 64, 10]), Some([11, 64, 10]));
        assert_eq!(Block::BedRedHeadEast.bed_partner_pos([11, 64, 10]), Some([10, 64, 10]));
        assert_eq!(Block::bed_foot_variant(Block::BedWhiteFootNorth, [0, 0, -1]), Block::BedWhiteFootNorth);
        assert_eq!(Block::bed_foot_variant(Block::BedRedFootNorth, [0, 0, 1]), Block::BedRedFootSouth);
        assert_eq!(foot.hardness(), 0.2);
        assert_eq!(Block::BedWhiteFootNorth.canonical_name(), "minecraft:white_bed");
        assert_eq!(Block::BedRedHeadEast.canonical_name(), "minecraft:red_bed");
        assert!(!foot.is_solid(), "beds are walked over, not solid cubes");
        assert!(!foot.is_opaque());
    }

    #[test]
    fn v0352_comparator_and_lamp_ids_and_helpers() {
        assert_eq!(Block::ComparatorNorth.id(), 137);
        assert_eq!(Block::ComparatorEastSubtractOn.id(), 152);
        assert_eq!(Block::RedstoneLamp.id(), 153);
        assert_eq!(Block::RedstoneLampOn.id(), 154);
        for b in [
            Block::ComparatorNorth,
            Block::ComparatorSouthOn,
            Block::ComparatorWestSubtract,
            Block::ComparatorEastSubtractOn,
            Block::RedstoneLamp,
            Block::RedstoneLampOn,
        ] {
            assert_eq!(Block::from_id(b.id()), b);
        }
        let c = Block::ComparatorSouthSubtractOn;
        assert!(c.is_comparator() && c.is_comparator_on() && c.comparator_subtract());
        assert_eq!(c.comparator_facing(), Some([0, 0, 1]));
        assert_eq!(c.comparator_with_on(false), Some(Block::ComparatorSouthSubtract));
        assert_eq!(c.comparator_toggled_mode(), Some(Block::ComparatorSouthOn));
        assert_eq!(Block::comparator_variant([1, 0, 0], true, false), Block::ComparatorEastOn);
        assert!(!Block::ComparatorNorthOn.is_power_source_on(), "diode: front cell only");
        assert_eq!(Block::ComparatorNorthOn.canonical_name(), "minecraft:comparator");
        assert_eq!(Block::ComparatorNorth.hardness(), 0.0);
        assert!(Block::RedstoneLampOn.is_lamp_lit());
        assert_eq!(Block::lamp_variant(true), Block::RedstoneLampOn);
        assert_eq!(Block::RedstoneLampOn.light_emission(), 15);
    }

    #[test]
    fn generated_registry_tail_roundtrips_and_has_tiles() {
        // Ids: the generated tail starts right after the hand-written
        // registry and stays inside `BLOCK_COUNT`.
        let first = Block::Other(0);
        assert_eq!(first.id(), 256);
        assert_eq!(Block::from_id(256), first);
        let last_id = BLOCK_COUNT - 1;
        let last = Block::from_id(last_id);
        assert_eq!(last.id(), last_id);
        assert!(matches!(last, Block::Other(_)));
        // Out-of-registry ids decode as air, never panic.
        assert_eq!(Block::from_id(BLOCK_COUNT), Block::Air);
        // Every generated block resolves a canonical name and a tile.
        for n in 0..crate::block_data::GENERATED_BLOCK_NAMES.len() as u16 {
            let b = Block::Other(n);
            assert!(b.canonical_name().starts_with("minecraft:"));
            for face in [Face::Top, Face::Bottom, Face::North, Face::South, Face::East, Face::West] {
                assert!(b.tile(face) < crate::texture::ATLAS_TILES as u16, "tile for {n} {face:?}");
            }
        }
        // The creative source list only carries blocks with an item.
        assert_eq!(
            item_blocks().filter(|b| matches!(b, Block::Other(_))).count(),
            crate::block_data::GENERATED_BLOCK_HAS_ITEM
                .iter()
                .filter(|has| **has)
                .count()
        );
    }
}
