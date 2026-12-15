//! Crafting recipes and grid matcher (pure, no I/O, no state).

use crate::block::Block;
use crate::inventory::{Item, ItemStack};

/// Shaped recipes: (pattern rows, result item, result count).
/// Legend: `P` planks, `C` cobblestone, `S` stick, `_` empty.
const SHAPED: &[(&[&str], Item, u8)] = &[
    (&["P", "P"], Item::Stick, 4),
    (&["PP", "PP"], Item::Block(Block::CraftingTable), 1),
    (&["PPP", "_S_", "_S_"], Item::WoodenPickaxe, 1),
    (&["CCC", "_S_", "_S_"], Item::StonePickaxe, 1),
    (&["PP", "PS", "_S"], Item::WoodenAxe, 1),
    (&["CC", "CS", "_S"], Item::StoneAxe, 1),
    (&["P", "P", "S"], Item::WoodenSword, 1),
    (&["C", "C", "S"], Item::StoneSword, 1),
    (&["III", "_S_", "_S_"], Item::IronPickaxe, 1),
    (&["II", "IS", "_S"], Item::IronAxe, 1),
    (&["I", "I", "S"], Item::IronSword, 1),
    // beta.5.4 diamond tier + flint and steel (jar patterns).
    (&["DDD", "_S_", "_S_"], Item::DiamondPickaxe, 1),
    (&["DD", "DS", "_S"], Item::DiamondAxe, 1),
    (&["D", "D", "S"], Item::DiamondSword, 1),
    (&["_I", "IN"], Item::FlintAndSteel, 1),
    // beta.5.5 golden tier + shovels/hoes (jar patterns).
    (&["AAA", "_S_", "_S_"], Item::GoldenPickaxe, 1),
    (&["AA", "AS", "_S"], Item::GoldenAxe, 1),
    (&["A", "A", "S"], Item::GoldenSword, 1),
    (&["P", "S", "S"], Item::WoodenShovel, 1),
    (&["C", "S", "S"], Item::StoneShovel, 1),
    (&["I", "S", "S"], Item::IronShovel, 1),
    (&["A", "S", "S"], Item::GoldenShovel, 1),
    (&["D", "S", "S"], Item::DiamondShovel, 1),
    (&["PP", "_S", "_S"], Item::WoodenHoe, 1),
    (&["CC", "_S", "_S"], Item::StoneHoe, 1),
    (&["II", "_S", "_S"], Item::IronHoe, 1),
    (&["AA", "_S", "_S"], Item::GoldenHoe, 1),
    (&["DD", "_S", "_S"], Item::DiamondHoe, 1),
    (&["P__", "PP_", "PPP"], Item::Block(Block::OakStairsSouth), 4),
    (&["C__", "CC_", "CCC"], Item::Block(Block::CobbleStairsSouth), 4),
    (&["PPP"], Item::Block(Block::OakSlab), 6),
    (&["CCC"], Item::Block(Block::CobbleSlab), 6),
    (&["PSP", "PSP"], Item::Block(Block::OakFence), 3),
    (&["BSB", "BSB"], Item::Block(Block::BirchFence), 3),
    (&["FSF", "FSF"], Item::Block(Block::SpruceFence), 3),
    (&["CCC", "CCC"], Item::Block(Block::CobblestoneWall), 6),
    // v0.22 doors (6 planks -> 3), trapdoors (6 planks -> 2), candle.
    (&["PP", "PP", "PP"], Item::Block(Block::OakDoorLower), 3),
    (&["BB", "BB", "BB"], Item::Block(Block::BirchDoorLower), 3),
    (&["FF", "FF", "FF"], Item::Block(Block::SpruceDoorLower), 3),
    (&["PPP", "PPP"], Item::Block(Block::OakTrapdoor), 2),
    (&["BBB", "BBB"], Item::Block(Block::BirchTrapdoor), 2),
    (&["FFF", "FFF"], Item::Block(Block::SpruceTrapdoor), 2),
    (&["T", "H"], Item::Block(Block::Candle), 1),
    // v0.25 power basics (vanilla patterns).
    (&["C", "S"], Item::Block(Block::Lever), 1),
    (&["R", "S"], Item::Block(Block::RedstoneTorch), 1),
    (&["K"], Item::Block(Block::StoneButton), 1),
    (&["P"], Item::Block(Block::WoodenButton), 1),
    // v0.26: dust from redstone (vanilla is block->9; no redstone block
    // item yet, so 1 redstone item -> 4 dust), pressure plates 2->1.
    (&["R"], Item::Block(Block::RedstoneDust), 4),
    (&["KK"], Item::Block(Block::StonePressurePlate), 1),
    (&["PP"], Item::Block(Block::WoodenPressurePlate), 1),
    // v0.28 pistons (vanilla patterns; sticky needs a slime ball).
    (&["PPP", "CIC", "CRC"], Item::Block(Block::PistonNorth), 1),
    (&["Q", "X"], Item::Block(Block::StickyPistonNorth), 1),
    // v0.29 repeater (vanilla uses a STONE slab; we have cobble slab).
    (&["RGR", "_c_", "_S_"], Item::Block(Block::RepeaterNorth), 1),
    // v0.35.2 comparator (jar pattern: torch / quartz / stone) + lamp.
    (&["_G_", "GZG", "KKK"], Item::Block(Block::ComparatorNorth), 1),
    (&["_R_", "RWR", "_R_"], Item::Block(Block::RedstoneLamp), 1),
    // v0.35.3 barrel (jar: planks corners/edges + wooden slabs).
    (&["PVP", "P_P", "PVP"], Item::Block(Block::Barrel), 1),
    // v0.35.5: furnace ring, bow, arrows (jar patterns).
    (&["CCC", "C_C", "CCC"], Item::Block(Block::Furnace), 1),
    (&["_ST", "S_T", "_ST"], Item::Bow, 1),
    (&["N", "S", "Y"], Item::Arrow, 4),
    // v0.35.7 tripwire hook (jar: iron/stick/planks column x2).
    (&["I", "S", "P"], Item::TripWireHook, 2),
    // v0.35.4 beds (jar: 3 wool over 3 planks).
    (&["www", "PPP"], Item::Block(Block::BedWhiteFootNorth), 1),
    (&["rrr", "PPP"], Item::Block(Block::BedRedFootNorth), 1),
];

/// A matched recipe: the result stack plus the original grid indices of
/// the cells the pattern consumes (one unit each).
struct Matched {
    result: ItemStack,
    consumed: Vec<usize>,
}

/// The item occupying a cell, if any. A `Some` stack with `count == 0`
/// is empty for matching purposes.
fn cell_item(stack: &Option<ItemStack>) -> Option<Item> {
    stack.as_ref().filter(|s| s.count >= 1).map(|s| s.item)
}

fn legend(ch: char) -> Option<Item> {
    match ch {
        'P' => Some(Item::Block(Block::Planks)),
        'C' => Some(Item::Block(Block::Cobblestone)),
        'S' => Some(Item::Stick),
        'I' => Some(Item::IronIngot),
        'D' => Some(Item::Diamond),
        'A' => Some(Item::GoldIngot),
        'B' => Some(Item::Block(Block::BirchPlanks)),
        'F' => Some(Item::Block(Block::SprucePlanks)),
        'T' => Some(Item::StringItem),
        'H' => Some(Item::Honeycomb),
        'R' => Some(Item::Redstone),
        'K' => Some(Item::Block(Block::Stone)),
        'Q' => Some(Item::SlimeBall),
        'X' => Some(Item::Block(Block::PistonNorth)),
        'c' => Some(Item::Block(Block::CobbleSlab)),
        'G' => Some(Item::Block(Block::RedstoneTorch)),
        'V' => Some(Item::Block(Block::OakSlab)),
        'N' => Some(Item::Flint),
        'Y' => Some(Item::Feather),
        'w' => Some(Item::Block(Block::WhiteWool)),
        'r' => Some(Item::Block(Block::RedWool)),
        'Z' => Some(Item::Quartz),
        'W' => Some(Item::Block(Block::Glowstone)),
        _ => None,
    }
}

fn find(grid: &[Option<ItemStack>], width: usize) -> Option<Matched> {
    if width == 0 || grid.len() < width * width {
        return None;
    }

    // Bounding box of the occupied cells: empty borders get trimmed.
    let mut bounds: Option<(usize, usize, usize, usize)> = None; // (min_r, max_r, min_c, max_c)
    for row in 0..width {
        for col in 0..width {
            if cell_item(&grid[row * width + col]).is_some() {
                bounds = Some(match bounds {
                    None => (row, row, col, col),
                    Some((min_r, max_r, min_c, max_c)) => {
                        (min_r.min(row), max_r.max(row), min_c.min(col), max_c.max(col))
                    }
                });
            }
        }
    }
    let (min_r, max_r, min_c, max_c) = bounds?;
    let height = max_r - min_r + 1;
    let trimmed_width = max_c - min_c + 1;

    let trimmed: Vec<Vec<Option<Item>>> = (min_r..=max_r)
        .map(|row| {
            (min_c..=max_c)
                .map(|col| cell_item(&grid[row * width + col]))
                .collect()
        })
        .collect();

    // Shapeless first: exactly one occupied cell holding a log.
    if height == 1 && trimmed_width == 1 && trimmed[0][0] == Some(Item::Block(Block::Log)) {
        return Some(Matched {
            result: ItemStack::new(Item::Block(Block::Planks), 4),
            consumed: vec![min_r * width + min_c],
        });
    }

    // Chest (jar recipe `chest.json`): the `###` / `# #` / `###` ring
    // over the `#minecraft:planks` TAG — any planks type, mixed, is
    // accepted, which the per-letter legend below cannot express.
    if height == 3 && trimmed_width == 3 {
        let is_planks = |item: Option<Item>| {
            matches!(
                item,
                Some(Item::Block(Block::Planks | Block::BirchPlanks | Block::SprucePlanks))
            )
        };
        let ring = trimmed.iter().enumerate().all(|(r, row)| {
            row.iter().enumerate().all(|(c, cell)| {
                if r == 1 && c == 1 {
                    cell.is_none()
                } else {
                    is_planks(*cell)
                }
            })
        });
        if ring {
            let mut consumed = Vec::new();
            for pr in 0..3 {
                for pc in 0..3 {
                    if pr == 1 && pc == 1 {
                        continue;
                    }
                    consumed.push((min_r + pr) * width + min_c + pc);
                }
            }
            return Some(Matched {
                result: ItemStack::new(Item::Block(Block::ChestSouth), 1),
                consumed,
            });
        }
    }

    // Trapped chest (jar shapeless: chest + tripwire hook anywhere).
    {
        let items: Vec<Item> = trimmed.iter().flatten().filter_map(|c| *c).collect();
        let has_chest = items
            .iter()
            .any(|i| matches!(i, Item::Block(b) if b.is_chest()));
        if items.len() == 2 && has_chest && items.contains(&Item::TripWireHook) {
            let mut consumed = Vec::new();
            for (r, row) in trimmed.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    if cell.is_some() {
                        consumed.push((min_r + r) * width + min_c + c);
                    }
                }
            }
            return Some(Matched {
                result: ItemStack::new(Item::Block(Block::TrappedChestSouth), 1),
                consumed,
            });
        }
    }

    // Shaped: exact trimmed-pattern comparison, plus horizontal mirror.
    for &(pattern, item, count) in SHAPED {
        let pattern_height = pattern.len();
        let pattern_width = pattern.first().map_or(0, |row| row.chars().count());
        if pattern_height != height || pattern_width != trimmed_width {
            continue;
        }
        for mirrored in [false, true] {
            let matches = pattern.iter().enumerate().all(|(pr, row)| {
                let mut chars: Vec<char> = row.chars().collect();
                if mirrored {
                    chars.reverse();
                }
                chars
                    .iter()
                    .enumerate()
                    .all(|(pc, ch)| legend(*ch) == trimmed[pr][pc])
            });
            if !matches {
                continue;
            }
            let mut consumed = Vec::new();
            for (pr, row) in pattern.iter().enumerate() {
                for (pc, ch) in row.chars().enumerate() {
                    if legend(ch).is_some() {
                        let col = if mirrored {
                            min_c + (pattern_width - 1 - pc)
                        } else {
                            min_c + pc
                        };
                        consumed.push((min_r + pr) * width + col);
                    }
                }
            }
            return Some(Matched {
                // ItemStack::new gives tools count 1 at full durability.
                result: ItemStack::new(item, count),
                consumed,
            });
        }
    }

    None
}

/// Matches `grid` (row-major `width`×`width`, width 2 or 3) against the
/// shapeless and shaped recipes. Occupied cell = `Some(stack)` with
/// `count >= 1`. Empty borders are trimmed before comparing; shaped
/// patterns also match mirrored horizontally.
pub fn match_recipe(grid: &[Option<ItemStack>], width: usize) -> Option<ItemStack> {
    find(grid, width).map(|matched| matched.result)
}

/// Like [`match_recipe`], but on a match decrements 1 from each cell the
/// pattern consumes (clearing cells that reach zero) and returns the
/// result stack. On no match returns `None` without mutating anything.
pub fn consume_recipe(grid: &mut [Option<ItemStack>], width: usize) -> Option<ItemStack> {
    let matched = find(grid, width)?;
    for index in &matched.consumed {
        if let Some(slot) = grid.get_mut(*index) {
            if let Some(stack) = slot {
                if stack.count > 1 {
                    stack.count -= 1;
                } else if stack.count == 1 {
                    *slot = None;
                }
            }
        }
    }
    Some(matched.result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use crate::inventory::Item;

    fn s(item: Item, count: u8) -> Option<ItemStack> {
        Some(ItemStack::new(item, count))
    }

    fn planks(count: u8) -> Option<ItemStack> {
        s(Item::Block(Block::Planks), count)
    }

    fn cobble(count: u8) -> Option<ItemStack> {
        s(Item::Block(Block::Cobblestone), count)
    }

    fn stick_item(count: u8) -> Option<ItemStack> {
        s(Item::Stick, count)
    }

    fn log(count: u8) -> Option<ItemStack> {
        s(Item::Block(Block::Log), count)
    }

    /// Stack built by hand through the public fields, count 0 — the
    /// matcher must treat it as an empty cell.
    fn zero(item: Item) -> Option<ItemStack> {
        Some(ItemStack {
            item,
            count: 0,
            durability: None,
        })
    }

    // --- shapeless -------------------------------------------------

    #[test]
    fn shapeless_single_log_in_2x2_gives_4_planks() {
        let grid = [None, None, None, log(1)];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::Planks), 4))
        );
    }

    #[test]
    fn shapeless_two_logs_is_none() {
        let grid = [log(1), log(2), None, None];
        assert_eq!(match_recipe(&grid, 2), None);
    }

    // --- stick -----------------------------------------------------

    #[test]
    fn stick_vertical_in_either_column_of_2x2() {
        let col0 = [planks(1), None, planks(1), None];
        let col1 = [None, planks(1), None, planks(1)];
        let expected = Some(ItemStack::new(Item::Stick, 4));
        assert_eq!(match_recipe(&col0, 2), expected);
        assert_eq!(match_recipe(&col1, 2), expected);
    }

    #[test]
    fn stick_offset_in_3x3_is_trimmed() {
        // Planks at (row1,col2) and (row2,col2): empty borders trimmed away.
        let grid = [
            None, None, None,
            None, None, planks(1),
            None, None, planks(1),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Stick, 4))
        );
    }

    #[test]
    fn stick_horizontal_is_none() {
        // Two horizontal planks are the v0.26 wooden pressure plate in
        // vanilla — rename: horizontal planks never make sticks.
        let grid = [planks(1), planks(1), None, None];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::WoodenPressurePlate), 1))
        );
        // Horizontal sticks match nothing at all.
        let grid = [stick_item(1), stick_item(1), None, None];
        assert_eq!(match_recipe(&grid, 2), None);
    }

    // --- crafting table ---------------------------------------------

    #[test]
    fn crafting_table_2x2_all_planks() {
        let grid = [planks(1), planks(1), planks(1), planks(1)];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::CraftingTable), 1))
        );
    }

    // --- pickaxes ----------------------------------------------------

    #[test]
    fn wooden_pickaxe_3x3_full_durability() {
        let grid = [
            planks(1), planks(1), planks(1),
            None, stick_item(1), None,
            None, stick_item(1), None,
        ];
        let result = match_recipe(&grid, 3).expect("wooden pickaxe matches");
        assert_eq!(result, ItemStack::new(Item::WoodenPickaxe, 1));
        assert_eq!(result.item, Item::WoodenPickaxe);
        assert_eq!(result.count, 1);
        assert_eq!(result.durability, Some(59));
    }

    #[test]
    fn wooden_pickaxe_pattern_does_not_fit_2x2() {
        // Top row of planks plus a stick beneath: a 2x2 excerpt of the
        // 3x3 pattern, which must not match anything.
        let grid = [planks(1), planks(1), stick_item(1), None];
        assert_eq!(match_recipe(&grid, 2), None);
    }

    #[test]
    fn stone_pickaxe_3x3_full_durability() {
        let grid = [
            cobble(1), cobble(1), cobble(1),
            None, stick_item(1), None,
            None, stick_item(1), None,
        ];
        let result = match_recipe(&grid, 3).expect("stone pickaxe matches");
        assert_eq!(result, ItemStack::new(Item::StonePickaxe, 1));
        assert_eq!(result.item, Item::StonePickaxe);
        assert_eq!(result.count, 1);
        assert_eq!(result.durability, Some(131));
    }

    #[test]
    fn pickaxe_with_cobble_instead_of_stick_is_none() {
        let grid = [
            planks(1), planks(1), planks(1),
            None, cobble(1), None,
            None, cobble(1), None,
        ];
        assert_eq!(match_recipe(&grid, 3), None);
    }

    // --- axes ---------------------------------------------------------

    #[test]
    fn wooden_axe_3x3() {
        let grid = [
            planks(1), planks(1), None,
            planks(1), stick_item(1), None,
            None, stick_item(1), None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::WoodenAxe, 1))
        );
    }

    #[test]
    fn stone_axe_3x3() {
        let grid = [
            cobble(1), cobble(1), None,
            cobble(1), stick_item(1), None,
            None, stick_item(1), None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::StoneAxe, 1))
        );
    }

    #[test]
    fn mirrored_axe_is_accepted() {
        // Horizontal mirror of ["PP","PS","_S"] is ["PP","SP","S_"].
        let wood = [
            None, planks(1), planks(1),
            None, stick_item(1), planks(1),
            None, stick_item(1), None,
        ];
        assert_eq!(
            match_recipe(&wood, 3),
            Some(ItemStack::new(Item::WoodenAxe, 1))
        );

        let stone = [
            None, cobble(1), cobble(1),
            None, stick_item(1), cobble(1),
            None, stick_item(1), None,
        ];
        assert_eq!(
            match_recipe(&stone, 3),
            Some(ItemStack::new(Item::StoneAxe, 1))
        );
    }

    #[test]
    fn consume_mirrored_axe_decrements_only_mirrored_pattern_cells() {
        // Mirrored ["PP","SP","S_"] in cols 1-2; the count-0 cobble sits
        // on the "_" cell (row2,col2): outside the pattern, so consume
        // must leave it (and every other cell) untouched.
        let ghost = zero(Item::Block(Block::Cobblestone));
        let mut grid = vec![
            None, planks(3), planks(3),
            None, stick_item(2), planks(4),
            None, stick_item(2), ghost,
        ];
        let result = consume_recipe(&mut grid, 3).expect("mirrored wooden axe consumes");
        assert_eq!(result, ItemStack::new(Item::WoodenAxe, 1));
        assert_eq!(result.durability, Some(59));
        assert_eq!(
            grid,
            vec![
                None, planks(2), planks(2),
                None, stick_item(1), planks(3),
                None, stick_item(1), ghost,
            ]
        );
    }

    #[test]
    fn axe_vertical_flip_is_none() {
        // Upside-down axe ["_S","PS","PP"]: trimming cannot rescue it.
        let grid = [
            None, stick_item(1), None,
            planks(1), stick_item(1), None,
            planks(1), planks(1), None,
        ];
        assert_eq!(match_recipe(&grid, 3), None);
    }

    // --- negatives / occupied definition ------------------------------

    #[test]
    fn empty_grids_are_none() {
        assert_eq!(match_recipe(&[None, None, None, None], 2), None);
        assert_eq!(match_recipe(&[None; 9], 3), None);
    }

    #[test]
    fn count_zero_slot_is_treated_as_empty() {
        // A lone count-0 log does not shapeless-craft.
        let lone = [None, None, None, zero(Item::Block(Block::Log))];
        assert_eq!(match_recipe(&lone, 2), None);

        // Plank over a count-0 plank: only one occupied cell — the
        // vertical stick pattern must not match. (A lone plank does
        // match the v0.25 wooden-button recipe, which is exactly the
        // "one occupied cell" proof: the count-0 cell stayed empty.)
        let half = [planks(1), None, zero(Item::Block(Block::Planks)), None];
        assert_eq!(
            match_recipe(&half, 2),
            Some(ItemStack::new(Item::Block(Block::WoodenButton), 1))
        );
    }

    // --- consume_recipe -----------------------------------------------

    #[test]
    fn consume_shapeless_decrements_log_by_one_only() {
        let mut grid = vec![None, None, log(3), None];
        assert_eq!(
            consume_recipe(&mut grid, 2),
            Some(ItemStack::new(Item::Block(Block::Planks), 4))
        );
        assert_eq!(grid, vec![None, None, log(2), None]);
    }

    #[test]
    fn consume_stick_decrements_only_pattern_cells() {
        // Stick pattern in column 1; the count-0 plank in column 0 is
        // outside the pattern and must stay untouched.
        let ghost = zero(Item::Block(Block::Planks));
        let mut grid = vec![ghost, planks(3), None, planks(2)];
        assert_eq!(
            consume_recipe(&mut grid, 2),
            Some(ItemStack::new(Item::Stick, 4))
        );
        assert_eq!(grid, vec![ghost, planks(2), None, planks(1)]);
    }

    #[test]
    fn consume_wooden_pickaxe_full_durability_and_pattern_cells_only() {
        // Count-0 cobble sits on a "_" pattern cell (row1,col0): the
        // pattern does not consume it, so it must survive untouched.
        let ghost = zero(Item::Block(Block::Cobblestone));
        let mut grid = vec![
            planks(1), planks(3), planks(1),
            ghost, stick_item(2), None,
            None, stick_item(1), None,
        ];
        let result = consume_recipe(&mut grid, 3).expect("wooden pickaxe consumes");
        assert_eq!(result.item, Item::WoodenPickaxe);
        assert_eq!(result.count, 1);
        assert_eq!(result.durability, Some(59));
        assert_eq!(
            grid,
            vec![
                None, planks(2), None,
                ghost, stick_item(1), None,
                None, None, None,
            ]
        );
    }

    #[test]
    fn consume_stone_pickaxe_full_durability_131() {
        let mut grid = vec![
            cobble(1), cobble(1), cobble(1),
            None, stick_item(1), None,
            None, stick_item(1), None,
        ];
        let result = consume_recipe(&mut grid, 3).expect("stone pickaxe consumes");
        assert_eq!(result, ItemStack::new(Item::StonePickaxe, 1));
        assert_eq!(result.durability, Some(131));
        // Every pattern cell was count 1, so all are cleared.
        assert!(grid.iter().all(|cell| cell.is_none()));
    }

    #[test]
    fn v022_door_trapdoor_candle_recipes() {
        let birch = |c: u8| s(Item::Block(Block::BirchPlanks), c);
        let spruce = |c: u8| s(Item::Block(Block::SprucePlanks), c);
        // Oak door: 2 wide x 3 tall planks in 3x3 -> 3 doors.
        let grid = [
            None, planks(1), planks(1),
            None, planks(1), planks(1),
            None, planks(1), planks(1),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::OakDoorLower), 3))
        );
        // Birch trapdoor: 3x2 birch planks -> 2.
        let grid = [
            birch(1), birch(1), birch(1),
            birch(1), birch(1), birch(1),
            None, None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::BirchTrapdoor), 2))
        );
        // Spruce door -> 3.
        let grid = [
            spruce(1), spruce(1), None,
            spruce(1), spruce(1), None,
            spruce(1), spruce(1), None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::SpruceDoorLower), 3))
        );
        // Candle: string over honeycomb -> 1.
        let grid = [
            s(Item::StringItem, 1), None,
            s(Item::Honeycomb, 1), None,
        ];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::Candle), 1))
        );
        // Wrong wood mix is none.
        let mut mixed = grid.clone();
        mixed[2] = planks(1);
        assert_eq!(match_recipe(&mixed, 2), None);
    }

    #[test]
    fn v025_power_recipes() {
        // Lever: cobblestone over stick.
        let grid = [
            cobble(1), None, None,
            stick_item(1), None, None,
            None, None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::Lever), 1))
        );
        // Redstone torch: redstone over stick.
        let grid = [
            None, s(Item::Redstone, 1), None,
            None, stick_item(1), None,
            None, None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::RedstoneTorch), 1))
        );
        // Stone button: single stone block.
        let grid = [s(Item::Block(Block::Stone), 1), None, None, None];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::StoneButton), 1))
        );
        // Wooden button: single planks.
        let grid = [planks(1), None, None, None];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::WoodenButton), 1))
        );
    }

    #[test]
    fn v026_dust_and_plate_recipes() {
        assert_eq!(
            match_recipe(&[s(Item::Redstone, 1), None, None, None], 2),
            Some(ItemStack::new(Item::Block(Block::RedstoneDust), 4))
        );
        let stone = |c: u8| s(Item::Block(Block::Stone), c);
        let grid = [stone(1), stone(1), None, None];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::StonePressurePlate), 1))
        );
        let grid = [planks(1), planks(1), None, None];
        assert_eq!(
            match_recipe(&grid, 2),
            Some(ItemStack::new(Item::Block(Block::WoodenPressurePlate), 1))
        );
    }

    #[test]
    fn v028_piston_recipes() {
        let iron = |c: u8| s(Item::IronIngot, c);
        let red = |c: u8| s(Item::Redstone, c);
        let grid = [
            s(Item::Block(Block::Planks), 1), s(Item::Block(Block::Planks), 1), s(Item::Block(Block::Planks), 1),
            cobble(1), iron(1), cobble(1),
            cobble(1), red(1), cobble(1),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::PistonNorth), 1))
        );
        let grid = [
            s(Item::SlimeBall, 1), None, None,
            s(Item::Block(Block::PistonNorth), 1), None, None,
            None, None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::StickyPistonNorth), 1))
        );
    }

    #[test]
    fn v029_repeater_recipe() {
        let red = |c: u8| s(Item::Redstone, c);
        let grid = [
            red(1), s(Item::Block(Block::RedstoneTorch), 1), red(1),
            None, s(Item::Block(Block::CobbleSlab), 1), None,
            None, stick_item(1), None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::RepeaterNorth), 1))
        );
    }

    #[test]
    fn v0352_comparator_and_lamp_recipes() {
        let torch = || s(Item::Block(Block::RedstoneTorch), 1);
        let grid = [
            None, torch(), None,
            torch(), s(Item::Quartz, 1), torch(),
            s(Item::Block(Block::Stone), 1), s(Item::Block(Block::Stone), 1), s(Item::Block(Block::Stone), 1),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::ComparatorNorth), 1))
        );
        let red = |c: u8| s(Item::Redstone, c);
        let grid = [
            None, red(1), None,
            red(1), s(Item::Block(Block::Glowstone), 1), red(1),
            None, red(1), None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::RedstoneLamp), 1))
        );
    }

    #[test]
    fn v0354_bed_recipes() {
        let w = || s(Item::Block(Block::WhiteWool), 1);
        let r = || s(Item::Block(Block::RedWool), 1);
        let p = || s(Item::Block(Block::Planks), 1);
        let grid = [w(), w(), w(), p(), p(), p(), None, None, None];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::BedWhiteFootNorth), 1))
        );
        let grid = [r(), r(), r(), p(), p(), p(), None, None, None];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::BedRedFootNorth), 1))
        );
    }

    #[test]
    fn v0355_furnace_bow_arrow_recipes() {
        let c = |n: u8| s(Item::Block(Block::Cobblestone), n);
        let grid = [
            c(1), c(1), c(1),
            c(1), None, c(1),
            c(1), c(1), c(1),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::Furnace), 1))
        );
        let stick = || s(Item::Stick, 1);
        let string = || s(Item::StringItem, 1);
        let grid = [
            None, stick(), string(),
            stick(), None, string(),
            None, stick(), string(),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Bow, 1))
        );
        let grid = [
            s(Item::Flint, 1), None, None,
            stick(), None, None,
            s(Item::Feather, 1), None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Arrow, 4))
        );
    }

    #[test]
    fn v0357_trapped_chest_and_tripwire_recipes() {
        // Tripwire hook: iron / stick / planks column -> 2.
        let grid = [
            s(Item::IronIngot, 1), None, None,
            s(Item::Stick, 1), None, None,
            s(Item::Block(Block::Planks), 1), None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::TripWireHook, 2))
        );
        // Trapped chest: chest + tripwire hook anywhere (shapeless).
        let grid = [
            s(Item::Block(Block::ChestSouth), 1), s(Item::TripWireHook, 1), None,
            None, None, None,
            None, None, None,
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::TrappedChestSouth), 1))
        );
    }

    #[test]
    fn v0353_barrel_recipe() {
        let p = || s(Item::Block(Block::Planks), 1);
        let v = || s(Item::Block(Block::OakSlab), 1);
        let grid = [
            p(), v(), p(),
            p(), None, p(),
            p(), v(), p(),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::Barrel), 1))
        );
    }

    #[test]
    fn chest_ring_any_planks_mixed() {
        let birch = |c: u8| s(Item::Block(Block::BirchPlanks), c);
        let spruce = |c: u8| s(Item::Block(Block::SprucePlanks), c);
        // Jar `chest.json`: ring of #minecraft:planks, mixed woods OK.
        let grid = [
            planks(1), birch(1), spruce(1),
            planks(1), None, birch(1),
            spruce(1), planks(1), birch(1),
        ];
        assert_eq!(
            match_recipe(&grid, 3),
            Some(ItemStack::new(Item::Block(Block::ChestSouth), 1))
        );
        // Center filled (solid 3x3) is not the chest pattern.
        let mut solid = grid.clone();
        solid[4] = planks(1);
        assert_eq!(match_recipe(&solid, 3), None);
        // A missing ring cell is not a chest either.
        let mut gap = grid.clone();
        gap[0] = None;
        assert_eq!(match_recipe(&gap, 3), None);
        // Consume decrements exactly the 8 ring cells.
        let mut grid = [
            planks(2), birch(2), spruce(2),
            planks(2), None, birch(2),
            spruce(2), planks(2), birch(2),
        ];
        let result = consume_recipe(&mut grid, 3).expect("mixed ring crafts a chest");
        assert_eq!(result.item, Item::Block(Block::ChestSouth));
        assert!(grid.iter().filter(|c| c.is_some()).all(|c| c.as_ref().unwrap().count == 1));
    }

    #[test]
    fn consume_no_match_mutates_nothing() {
        // Horizontal sticks: no recipe, grid must come back identical.
        let mut grid = vec![stick_item(2), stick_item(2), None, None];
        let before = grid.clone();
        assert_eq!(consume_recipe(&mut grid, 2), None);
        assert_eq!(grid, before);
    }
}
