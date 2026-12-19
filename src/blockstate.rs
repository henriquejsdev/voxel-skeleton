//! State tables for generated blocks (`Block::Other(n)`), read from
//! [`crate::block_data::GENERATED_STATE_TABLES`].
//!
//! State encoding: the jar blockstate's properties sorted by name, each
//! property's values sorted, state index = mixed-radix number with
//! property 0 least significant. Every property domain is complete, so
//! every combination maps to exactly one state byte (0..state_count).
//! Variant blocks resolve one model per state via `state_model`; multipart
//! blocks resolve the subset of `parts` whose bit is set in the state's
//! `state_mask` (u64, up to 64 distinct parts).

use crate::block::Block;
use crate::block_data::{GenModelRef, GenStateTable, GENERATED_STATE_TABLES};

/// The generated state table for `block`, if it has more than one state.
pub fn gen_table(block: Block) -> Option<&'static GenStateTable> {
    match block {
        Block::Other(n) => GENERATED_STATE_TABLES.get(n as usize).and_then(|t| t.as_ref()),
        _ => None,
    }
}

/// Number of states of `block` (1 for blocks without a table).
pub fn state_count(block: Block) -> u16 {
    gen_table(block).map(|t| t.state_count).unwrap_or(1)
}

/// State index for a property assignment. Properties not listed keep
/// their first (alphabetically smallest) value. Returns `None` when a
/// listed property/value is not part of the block's domain.
pub fn state_index(block: Block, props: &[(&str, &str)]) -> Option<u8> {
    let table = gen_table(block)?;
    let mut idx: usize = 0;
    let mut stride: usize = 1;
    for (pname, domain) in table.props {
        let want = props
            .iter()
            .find(|(k, _)| k == pname)
            .map(|(_, v)| *v);
        let value_idx = match want {
            Some(v) => domain.iter().position(|d| *d == v)?,
            None => 0,
        };
        idx += value_idx * stride;
        stride *= domain.len();
    }
    for (k, v) in props {
        if !table
            .props
            .iter()
            .any(|(pn, dom)| pn == k && dom.contains(v))
        {
            return None;
        }
    }
    if idx < table.state_count as usize {
        Some(idx as u8)
    } else {
        None
    }
}

/// Like [`state_index`] but tolerant for the placement path: properties the
/// block does not have (or values outside their domain) are ignored, and a
/// missing table yields state 0.
pub fn state_of(block: Block, props: &[(&str, &str)]) -> u8 {
    let Some(table) = gen_table(block) else {
        return 0;
    };
    let known: Vec<(&str, &str)> = props
        .iter()
        .copied()
        .filter(|(k, v)| table.props.iter().any(|(pn, dom)| pn == k && dom.contains(v)))
        .collect();
    state_index(block, &known).unwrap_or(0)
}

/// Normalized `a=v,b=v` key for `state` (blockstate variant lookup).
pub fn state_key(block: Block, state: u8) -> Option<String> {
    let table = gen_table(block)?;
    if state as u16 >= table.state_count {
        return None;
    }
    let mut idx = state as usize;
    let mut out: Vec<String> = Vec::with_capacity(table.props.len());
    for (pname, domain) in table.props {
        let v = domain[idx % domain.len()];
        idx /= domain.len();
        out.push(format!("{pname}={v}"));
    }
    Some(out.join(","))
}

/// Value of one property in `state` (`None` when unknown property/state).
pub fn state_prop(block: Block, state: u8, prop: &str) -> Option<&'static str> {
    let table = gen_table(block)?;
    if state as u16 >= table.state_count {
        return None;
    }
    let mut idx = state as usize;
    for (pname, domain) in table.props {
        let v = domain[idx % domain.len()];
        idx /= domain.len();
        if *pname == prop {
            return Some(v);
        }
    }
    None
}

/// Model refs selected by `state`: the single variant model for variant
/// tables, or the parts whose mask bit is set for multipart tables.
/// Empty when the state has no model (caller falls back to base/fallback).
pub fn state_part_refs(block: Block, state: u8) -> Vec<GenModelRef> {
    let Some(table) = gen_table(block) else {
        return Vec::new();
    };
    if state as u16 >= table.state_count {
        return Vec::new();
    }
    if !table.parts.is_empty() {
        let mask = table.state_mask.get(state as usize).copied().unwrap_or(0);
        return table
            .parts
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < 64 && mask & (1u64 << i) != 0)
            .map(|(_, r)| *r)
            .collect();
    }
    if !table.models.is_empty() {
        let mi = table
            .state_model
            .get(state as usize)
            .copied()
            .unwrap_or(u16::MAX);
        if mi != u16::MAX {
            if let Some(m) = table.models.get(mi as usize) {
                return vec![*m];
            }
        }
    }
    Vec::new()
}

/// True when the block uses multipart parts (fences, walls, panes...).
pub fn is_multipart(block: Block) -> bool {
    gen_table(block).map(|t| !t.parts.is_empty()).unwrap_or(false)
}

/// Conservative state-blind collision flag for a generated block:
/// full cubes plus the structural families that always collide. Plants,
/// rails, dust, buttons, plates, torches and the like do not collide.
/// The state-aware shape tables supersede this where they exist.
pub fn generated_default_solid(block: Block) -> bool {
    let Block::Other(n) = block else {
        return false;
    };
    let n = n as usize;
    if crate::block_data::GENERATED_BLOCK_FULL_CUBE
        .get(n)
        .copied()
        .unwrap_or(false)
        && block.is_opaque()
    {
        return true;
    }
    let name = crate::block_data::GENERATED_BLOCK_NAMES
        .get(n)
        .copied()
        .unwrap_or("");
    let families = [
        "_stairs",
        "_slab",
        "_fence",
        "_wall",
        "_pane",
        "_door",
        "_trapdoor",
        "_sign",
        "iron_bars",
        "ladder",
        "chain",
        "lantern",
        "campfire",
        "hopper",
        "cauldron",
        "lectern",
        "bell",
        "grindstone",
        "stonecutter",
        "chest",
        "flower_pot",
        "decorated_pot",
        "candle",
        "anvil",
        "banner",
        "pointed_dripstone",
        "amethyst_cluster",
        "amethyst_bud",
    ];
    families.iter().any(|f| name.contains(f))
}

/// True when `block`'s state table has a property named `prop`.
pub fn has_prop(block: Block, prop: &str) -> bool {
    gen_table(block)
        .map(|t| t.props.iter().any(|(name, _)| *name == prop))
        .unwrap_or(false)
}

/// `state` with the listed properties replaced; unknown property names or
/// values are ignored. Returns `state` unchanged when the block has no
/// table.
pub fn with_props(block: Block, state: u8, changes: &[(&str, &str)]) -> u8 {
    let Some(table) = gen_table(block) else {
        return state;
    };
    if state as u16 >= table.state_count {
        return state;
    }
    let mut values: Vec<usize> = Vec::with_capacity(table.props.len());
    let mut idx = state as usize;
    for (_, domain) in table.props {
        values.push(idx % domain.len());
        idx /= domain.len();
    }
    for (name, value) in changes {
        if let Some(pi) = table.props.iter().position(|(pn, _)| pn == name) {
            if let Some(vi) = table.props[pi].1.iter().position(|d| d == value) {
                values[pi] = vi;
            }
        }
    }
    let mut stride = 1usize;
    let mut out = 0usize;
    for (i, (_, domain)) in table.props.iter().enumerate() {
        out += values[i] * stride;
        stride *= domain.len();
    }
    if out < table.state_count as usize {
        out as u8
    } else {
        state
    }
}

/// Structural family of a generated block, derived from its registry name.
/// Drives placement rules, neighbor refreshes and state-aware shapes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Stairs,
    Slab,
    Fence,
    FenceGate,
    Wall,
    Pane,
    Door,
    Trapdoor,
    Button,
    PressurePlate,
    Bed,
    Sign,
    WallSign,
    Torch,
    WallTorch,
    Axis,
    Rail,
    RedstoneWire,
    Candle,
    Other,
}

/// Family of `block` (hand-written blocks are always [`Family::Other`]).
pub fn family(block: Block) -> Family {
    let Block::Other(n) = block else {
        return Family::Other;
    };
    let name = crate::block_data::GENERATED_BLOCK_NAMES
        .get(n as usize)
        .copied()
        .unwrap_or("");
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if name.ends_with("_stairs") {
        return Family::Stairs;
    }
    if name.ends_with("_slab") {
        return Family::Slab;
    }
    if name.ends_with("_fence_gate") {
        return Family::FenceGate;
    }
    if name.ends_with("_fence") {
        return Family::Fence;
    }
    if name.ends_with("_wall") {
        return Family::Wall;
    }
    if name.ends_with("_wall_sign") || name.ends_with("_wall_hanging_sign") {
        return Family::WallSign;
    }
    if name.ends_with("_sign") {
        return Family::Sign;
    }
    if name.ends_with("_wall_torch") {
        return Family::WallTorch;
    }
    if name.ends_with("_torch") || name == "torch" {
        return Family::Torch;
    }
    if name.ends_with("_trapdoor") {
        return Family::Trapdoor;
    }
    if name.ends_with("_door") {
        return Family::Door;
    }
    if name.ends_with("_button") {
        return Family::Button;
    }
    if name.ends_with("_pressure_plate") {
        return Family::PressurePlate;
    }
    if name.ends_with("_bed") {
        return Family::Bed;
    }
    if name.ends_with("_pane") || name.ends_with("_bars") {
        return Family::Pane;
    }
    if name.ends_with("_rail") || name == "rail" {
        return Family::Rail;
    }
    if name == "redstone_wire" {
        return Family::RedstoneWire;
    }
    if name.ends_with("_candle") {
        return Family::Candle;
    }
    if has_prop(block, "axis") && !has_prop(block, "facing") {
        return Family::Axis;
    }
    Family::Other
}

/// True when the block's fallback shape depends on the state byte
/// (generated beds: facing picks the pillow end, part picks head vs foot).
pub fn stateful_fallback(block: Block) -> bool {
    matches!(block, Block::Other(n)
        if crate::block_data::GENERATED_BLOCK_NAMES
            .get(n as usize)
            .map(|name| name.ends_with("_bed"))
            .unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;

    fn other_by_name(name: &str) -> Block {
        let canonical = format!("minecraft:{name}");
        for id in 256..crate::block::BLOCK_COUNT {
            let b = Block::from_id(id);
            if b.canonical_name() == canonical {
                return b;
            }
        }
        panic!("generated block {name} not found");
    }

    #[test]
    fn stairs_state_index_and_key_roundtrip() {
        let stairs = other_by_name("acacia_stairs");
        let table = gen_table(stairs).expect("acacia_stairs has a state table");
        assert_eq!(table.state_count, 4 * 2 * 5);
        // state 0 = east/bottom/inner_left
        assert_eq!(state_key(stairs, 0).as_deref(), Some("facing=east,half=bottom,shape=inner_left"));
        let idx = state_index(
            stairs,
            &[("facing", "west"), ("half", "top"), ("shape", "straight")],
        )
        .expect("valid props");
        assert_eq!(state_key(stairs, idx).as_deref(), Some("facing=west,half=top,shape=straight"));
        assert_eq!(state_prop(stairs, idx, "facing"), Some("west"));
        assert_eq!(state_prop(stairs, idx, "half"), Some("top"));
        assert!(state_index(stairs, &[("facing", "up")]).is_none());
        // Missing props default to their first value:
        // 0*1 (facing=east) + 1*4 (half=top) + 0*8 (shape=inner_left) = 4.
        assert_eq!(state_index(stairs, &[("half", "top")]), Some(4));
    }

    #[test]
    fn fence_state_is_connection_bitmask_order() {
        let fence = other_by_name("acacia_fence");
        let table = gen_table(fence).expect("acacia_fence has a state table");
        assert!(is_multipart(fence));
        // Sorted props: east, north, south, west; false=0, true=1.
        // north=true -> bit 1 (value 2)
        let north = state_index(fence, &[("north", "true")]).expect("north prop");
        assert_eq!(north, 2);
        let mask = table.state_mask[north as usize];
        assert_eq!(mask & 1, 1, "post part is always on");
        assert_eq!(mask.count_ones(), 2, "post + one side");
        let refs = state_part_refs(fence, north);
        assert_eq!(refs.len(), 2);
        // isolated fence: post only
        let single = state_part_refs(fence, 0);
        assert_eq!(single.len(), 1);
        assert!(single[0].model.ends_with("fence_post"));
    }

    #[test]
    fn multipart_domain_completion_covers_false_and_true() {
        let fence = other_by_name("acacia_fence");
        let table = gen_table(fence).unwrap();
        let east = table.props.iter().find(|(n, _)| *n == "east").unwrap();
        assert_eq!(east.1, &["false", "true"]);
        let wall = other_by_name("andesite_wall");
        let wtable = gen_table(wall).unwrap();
        let north = wtable.props.iter().find(|(n, _)| *n == "north").unwrap();
        assert_eq!(north.1, &["low", "none", "tall"]);
        let up = wtable.props.iter().find(|(n, _)| *n == "up").unwrap();
        assert_eq!(up.1, &["false", "true"]);
    }

    #[test]
    fn log_axis_states_map_to_keys() {
        let log = other_by_name("acacia_log");
        assert_eq!(state_count(log), 3);
        assert_eq!(state_key(log, 0).as_deref(), Some("axis=x"));
        let y = state_index(log, &[("axis", "y")]).unwrap();
        assert_eq!(state_key(log, y).as_deref(), Some("axis=y"));
        assert_eq!(state_index(log, &[("axis", "w")]), None);
    }

    #[test]
    fn hand_written_blocks_have_no_generated_table() {
        assert!(gen_table(Block::Stone).is_none());
        assert_eq!(state_count(Block::Stone), 1);
        assert!(state_part_refs(Block::Stone, 0).is_empty());
    }
}
