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
}

impl Block {
    pub fn from_id(id: u8) -> Block {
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
            _ => Block::Air,
        }
    }

    pub fn id(self) -> u8 {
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
        }
    }

    pub fn is_opaque(self) -> bool {
        !matches!(self, Block::Air | Block::Glass | Block::Water)
    }

    pub fn is_solid(self) -> bool {
        self.is_opaque() || matches!(self, Block::Glass | Block::Leaves)
    }

    pub fn is_transparent(self) -> bool {
        matches!(self, Block::Air | Block::Glass | Block::Water)
    }

    /// Minecraft hardness (minecraft.wiki): -1.0 means unbreakable.
    pub fn hardness(self) -> f32 {
        match self {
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
        }
    }
}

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

    const ALL: [Block; 25] = [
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
    ];

    #[test]
    fn block_ids_roundtrip() {
        for (i, &b) in ALL.iter().enumerate() {
            assert_eq!(b.id(), i as u8, "id of {:?}", b);
            assert_eq!(Block::from_id(b.id()), b);
        }
        assert_eq!(Block::from_id(25), Block::Air);
        assert_eq!(Block::from_id(255), Block::Air);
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
        let cases: [(Block, u8, &str, &str); 12] = [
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
}
