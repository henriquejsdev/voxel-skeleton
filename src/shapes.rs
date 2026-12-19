//! State-aware collision and outline boxes for generated blocks.
//!
//! Boxes are `[x0, y0, z0, x1, y1, z1]` in 0..1 block coordinates (block
//! local: +x east, +y up, +z south). Geometry is transcribed from the
//! 1.21.11 decompile of StairBlock/SlabBlock/FenceBlock(IronBars/Wall/
//! FenceGate)/DoorBlock/TrapDoorBlock/BedBlock and the shared
//! `Shapes.rotate` maps.
//!
//! `None` means "no generated shape information" - the caller falls back
//! to the legacy `Block::is_solid` full-cell behaviour. `Some(vec![])`
//! is an explicitly empty shape (torches, rails, dust have no collision).

use crate::block::Block;
use crate::blockstate::{family, state_prop, Family};

/// `[x0, y0, z0, x1, y1, z1]` in 0..1 block coordinates.
pub type Aabb = [f32; 6];

const FULL: Aabb = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

fn p(n: f32) -> f32 {
    n / 16.0
}

/// Rotate a box around Y for the 4 horizontal directions, matching
/// `fud.c`: north identity, east (x,z)->(1-z,x), south (1-x,1-z),
/// west (z,1-x).
pub fn rot_y(b: Aabb, facing: &str) -> Aabb {
    match facing {
        "east" => [1.0 - b[5], b[1], b[0], 1.0 - b[2], b[4], b[3]],
        "south" => [1.0 - b[3], b[1], 1.0 - b[5], 1.0 - b[0], b[4], 1.0 - b[2]],
        "west" => [b[2], b[1], 1.0 - b[3], b[5], b[4], 1.0 - b[0]],
        _ => b,
    }
}

/// Six-direction rotation matching `fud.d`: the horizontal map plus
/// UP (x,y,z)->(x,1-z,y) and DOWN (x,y,z)->(x,z,1-y).
pub fn rot_6(b: Aabb, facing: &str) -> Aabb {
    match facing {
        "up" => [b[0], 1.0 - b[5], b[1], b[3], 1.0 - b[2], b[4]],
        "down" => [b[0], b[2], 1.0 - b[4], b[3], b[5], 1.0 - b[1]],
        other => rot_y(b, other),
    }
}

fn mirror_y(b: Aabb) -> Aabb {
    [b[0], 1.0 - b[4], b[2], b[3], 1.0 - b[1], b[5]]
}

fn union(a: Aabb, b: Aabb) -> Aabb {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].min(b[2]),
        a[3].max(b[3]),
        a[4].max(b[4]),
        a[5].max(b[5]),
    ]
}

fn contains(outer: Aabb, inner: Aabb) -> bool {
    outer[0] <= inner[0] + 1e-6
        && outer[1] <= inner[1] + 1e-6
        && outer[2] <= inner[2] + 1e-6
        && outer[3] + 1e-6 >= inner[3]
        && outer[4] + 1e-6 >= inner[4]
        && outer[5] + 1e-6 >= inner[5]
}

/// Collapse a box list: drop boxes contained in an earlier box.
fn tidy(mut boxes: Vec<Aabb>) -> Vec<Aabb> {
    boxes.sort_by(|a, b| {
        let va = (a[3] - a[0]) * (a[4] - a[1]) * (a[5] - a[2]);
        let vb = (b[3] - b[0]) * (b[4] - b[1]) * (b[5] - b[2]);
        vb.partial_cmp(&va).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out: Vec<Aabb> = Vec::new();
    for b in boxes {
        if !out.iter().any(|o| contains(*o, b)) {
            out.push(b);
        }
    }
    out
}

fn slab(type_: &str) -> Vec<Aabb> {
    match type_ {
        "top" => vec![[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]],
        "double" => vec![FULL],
        _ => vec![[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]],
    }
}

/// StairBlock shapes: bottom slab plus the upper quadrant(s), built for
/// facing north then rotated, and Y-mirrored for the top half.
fn stairs(facing: &str, half: &str, shape: &str) -> Vec<Aabb> {
    let slab_part: Aabb = [0.0, 0.0, 0.0, 1.0, 0.5, 1.0];
    let upper: Vec<Aabb> = match shape {
        "inner_left" => vec![
            [0.0, 0.5, 0.0, 1.0, 1.0, 0.5],
            [0.0, 0.5, 0.0, 0.5, 1.0, 1.0],
        ],
        "inner_right" => vec![
            [0.0, 0.5, 0.0, 1.0, 1.0, 0.5],
            [0.5, 0.5, 0.0, 1.0, 1.0, 1.0],
        ],
        "outer_left" => vec![[0.0, 0.5, 0.0, 0.5, 1.0, 0.5]],
        "outer_right" => vec![[0.5, 0.5, 0.0, 1.0, 1.0, 0.5]],
        _ => vec![[0.0, 0.5, 0.0, 1.0, 1.0, 0.5]],
    };
    let mut boxes = vec![slab_part];
    boxes.extend(upper);
    let mut boxes: Vec<Aabb> = boxes.into_iter().map(|b| rot_y(b, facing)).collect();
    if half == "top" {
        boxes = boxes.into_iter().map(mirror_y).collect();
    }
    tidy(boxes)
}

fn fence(state: u8, block: Block) -> Vec<Aabb> {
    let post: Aabb = [p(6.0), 0.0, p(6.0), p(10.0), 1.0, p(10.0)];
    let rail: Aabb = [p(6.0), 0.0, 0.0, p(10.0), 1.0, 0.5];
    let mut boxes = vec![post];
    for dir in ["north", "south", "east", "west"] {
        if state_prop(block, state, dir) == Some("true") {
            boxes.push(rot_y(rail, dir));
        }
    }
    tidy(boxes)
}

fn pane(state: u8, block: Block) -> Vec<Aabb> {
    let post: Aabb = [p(7.0), 0.0, p(7.0), p(9.0), 1.0, p(9.0)];
    let rail: Aabb = [p(7.0), 0.0, 0.0, p(9.0), 1.0, 0.5];
    let mut boxes = vec![post];
    for dir in ["north", "south", "east", "west"] {
        if state_prop(block, state, dir) == Some("true") {
            boxes.push(rot_y(rail, dir));
        }
    }
    tidy(boxes)
}

fn wall(state: u8, block: Block) -> Vec<Aabb> {
    let post: Aabb = [p(7.0), 0.0, p(7.0), p(9.0), 1.0, p(9.0)];
    let low: Aabb = [p(5.0), 0.0, 0.0, p(11.0), p(14.0), p(11.0)];
    let tall: Aabb = [p(5.0), 0.0, 0.0, p(11.0), 1.0, p(11.0)];
    let mut boxes = vec![post];
    for dir in ["north", "south", "east", "west"] {
        match state_prop(block, state, dir) {
            Some("tall") => boxes.push(rot_y(tall, dir)),
            Some("low") => boxes.push(rot_y(low, dir)),
            _ => {}
        }
    }
    tidy(boxes)
}

fn fence_gate(state: u8, block: Block, outline: bool) -> Vec<Aabb> {
    if state_prop(block, state, "open") == Some("true") {
        return Vec::new();
    }
    let facing = state_prop(block, state, "facing").unwrap_or("north");
    let axis_z = matches!(facing, "north" | "south");
    let base: Aabb = if axis_z {
        [0.0, 0.0, p(6.0), 1.0, 1.0, p(10.0)]
    } else {
        [p(6.0), 0.0, 0.0, p(10.0), 1.0, 1.0]
    };
    let mut boxes = vec![base];
    if outline && state_prop(block, state, "in_wall") == Some("true") {
        boxes.push([0.0, p(13.0), 0.0, 1.0, 1.0, 1.0]);
    }
    tidy(boxes)
}

fn door(state: u8, block: Block) -> Vec<Aabb> {
    let facing = state_prop(block, state, "facing").unwrap_or("north");
    let open = state_prop(block, state, "open") == Some("true");
    let hinge = state_prop(block, state, "hinge").unwrap_or("left");
    let effective = if open {
        if hinge == "right" {
            crate::placement::ccw(facing)
        } else {
            crate::placement::cw(facing)
        }
    } else {
        facing
    };
    vec![rot_y([0.0, 0.0, p(13.0), 1.0, 1.0, 1.0], effective)]
}

fn trapdoor(state: u8, block: Block) -> Vec<Aabb> {
    let facing = state_prop(block, state, "facing").unwrap_or("north");
    let open = state_prop(block, state, "open") == Some("true");
    let half = state_prop(block, state, "half").unwrap_or("bottom");
    let key = if open {
        facing
    } else if half == "top" {
        "down"
    } else {
        "up"
    };
    vec![rot_6([0.0, 0.0, p(13.0), 1.0, 1.0, 1.0], key)]
}

fn button(state: u8, block: Block) -> Vec<Aabb> {
    let face = state_prop(block, state, "face").unwrap_or("wall");
    let facing = state_prop(block, state, "facing").unwrap_or("north");
    match face {
        "floor" => vec![[p(6.0), 0.0, p(6.0), p(10.0), p(2.0), p(10.0)]],
        "ceiling" => vec![[p(6.0), p(14.0), p(6.0), p(10.0), 1.0, p(10.0)]],
        _ => vec![rot_y([p(5.0), p(6.0), 0.0, p(11.0), p(10.0), p(2.0)], facing)],
    }
}

fn candle(state: u8, block: Block) -> Vec<Aabb> {
    let n: f32 = state_prop(block, state, "candles")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let half = p(1.0) + n * p(1.5);
    vec![[
        p(8.0 - half),
        0.0,
        p(8.0 - half),
        p(8.0 + half),
        p(6.0),
        p(8.0 + half),
    ]]
}

fn sign(state: u8, block: Block, wall_sign: bool) -> Vec<Aabb> {
    if wall_sign {
        let facing = state_prop(block, state, "facing").unwrap_or("north");
        vec![rot_y([0.0, p(4.5), p(10.0), 1.0, p(12.5), p(14.0)], facing)]
    } else {
        vec![[p(7.0), 0.0, p(7.0), p(9.0), 1.0, p(9.0)]]
    }
}

fn bed() -> Vec<Aabb> {
    vec![[0.0, 0.0, 0.0, 1.0, p(9.0), 1.0]]
}

/// Collision boxes for `block`/`state`; `None` when the family has no
/// generated shape table (caller uses the legacy solid flag).
pub fn collision_boxes(block: Block, state: u8) -> Option<Vec<Aabb>> {
    // Hand-written flat blocks share a jar name with a generated twin:
    // a wire or rail has no collision in vanilla.
    if matches!(block, Block::RedstoneDust | Block::Rail) {
        return Some(Vec::new());
    }
    let fam = family(block);
    let boxes = match fam {
        Family::Stairs => stairs(
            state_prop(block, state, "facing").unwrap_or("north"),
            state_prop(block, state, "half").unwrap_or("bottom"),
            state_prop(block, state, "shape").unwrap_or("straight"),
        ),
        Family::Slab => slab(state_prop(block, state, "type").unwrap_or("bottom")),
        Family::Fence => fence(state, block),
        Family::Pane => pane(state, block),
        Family::Wall => wall(state, block),
        Family::FenceGate => fence_gate(state, block, false),
        Family::Door => door(state, block),
        Family::Trapdoor => trapdoor(state, block),
        Family::Button => button(state, block),
        Family::PressurePlate => vec![[0.0, 0.0, 0.0, 1.0, p(1.0), 1.0]],
        Family::Bed => bed(),
        Family::Sign => sign(state, block, false),
        Family::WallSign => sign(state, block, true),
        Family::Torch | Family::WallTorch | Family::Rail | Family::RedstoneWire => Vec::new(),
        Family::Candle => candle(state, block),
        Family::Axis => vec![FULL],
        Family::Other => return None,
    };
    Some(boxes)
}

/// Outline (raycast/selection) boxes; falls back to the collision shape,
/// with clickable shapes for blocks that have no collision (torches,
/// rails, dust).
pub fn outline_boxes(block: Block, state: u8) -> Option<Vec<Aabb>> {
    // Wire: the flat patch vanilla outlines. Rail: the flat plate.
    match block {
        Block::RedstoneDust => return Some(vec![[p(3.0), 0.0, p(3.0), p(13.0), p(1.0), p(13.0)]]),
        Block::Rail => return Some(vec![[0.0, 0.0, 0.0, 1.0, p(1.0), 1.0]]),
        _ => {}
    }
    let fam = family(block);
    match fam {
        Family::Torch | Family::WallTorch => {
            Some(vec![[p(6.0), 0.0, p(6.0), p(10.0), p(10.0), p(10.0)]])
        }
        Family::Rail | Family::RedstoneWire => {
            Some(vec![[0.0, 0.0, 0.0, 1.0, p(1.0), 1.0]])
        }
        Family::FenceGate => Some(fence_gate(state, block, true)),
        _ => collision_boxes(block, state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blockstate::state_of;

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

    fn total_volume(boxes: &[Aabb]) -> f32 {
        boxes
            .iter()
            .map(|b| (b[3] - b[0]) * (b[4] - b[1]) * (b[5] - b[2]))
            .sum()
    }

    #[test]
    fn slab_shapes_are_half_cubes() {
        let slab = other_by_name("acacia_slab");
        let bottom = collision_boxes(slab, state_of(slab, &[("type", "bottom")])).unwrap();
        assert_eq!(bottom, vec![[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]);
        let top = collision_boxes(slab, state_of(slab, &[("type", "top")])).unwrap();
        assert_eq!(top, vec![[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]]);
        let double = collision_boxes(slab, state_of(slab, &[("type", "double")])).unwrap();
        assert_eq!(double, vec![FULL]);
    }

    #[test]
    fn straight_stair_fills_three_quarters() {
        let stairs = other_by_name("acacia_stairs");
        let s = state_of(
            stairs,
            &[("facing", "north"), ("half", "bottom"), ("shape", "straight")],
        );
        let boxes = collision_boxes(stairs, s).unwrap();
        assert!((total_volume(&boxes) - 0.75).abs() < 1e-6, "{boxes:?}");
        // The upper step sits on the north (facing) half.
        assert!(boxes.iter().any(|b| b[1] >= 0.5 && b[5] <= 0.5 + 1e-6));
    }

    #[test]
    fn inner_stair_covers_three_upper_quadrants() {
        let stairs = other_by_name("acacia_stairs");
        let s = state_of(
            stairs,
            &[("facing", "north"), ("half", "bottom"), ("shape", "inner_left")],
        );
        let boxes = collision_boxes(stairs, s).unwrap();
        let covers = |pt: [f32; 3]| {
            boxes.iter().any(|b| {
                pt[0] > b[0] && pt[0] < b[3]
                    && pt[1] > b[1] && pt[1] < b[4]
                    && pt[2] > b[2] && pt[2] < b[5]
            })
        };
        // Upper half quadrants: inner_left facing north misses only SE.
        assert!(covers([0.25, 0.75, 0.25]), "NW covered");
        assert!(covers([0.75, 0.75, 0.25]), "NE covered");
        assert!(covers([0.25, 0.75, 0.75]), "SW covered");
        assert!(!covers([0.75, 0.75, 0.75]), "SE open");
        // The lower slab is always there.
        assert!(covers([0.75, 0.25, 0.75]));
    }

    #[test]
    fn top_stair_mirrors_y() {
        let stairs = other_by_name("acacia_stairs");
        let bottom = collision_boxes(
            stairs,
            state_of(stairs, &[("facing", "east"), ("half", "bottom"), ("shape", "straight")]),
        )
        .unwrap();
        let top = collision_boxes(
            stairs,
            state_of(stairs, &[("facing", "east"), ("half", "top"), ("shape", "straight")]),
        )
        .unwrap();
        let vb = total_volume(&bottom);
        let vt = total_volume(&top);
        assert!((vb - vt).abs() < 1e-6);
        // Bottom stairs have their thin slab at the bottom.
        assert!(bottom.iter().any(|b| b[1] == 0.0));
        assert!(top.iter().any(|b| b[4] == 1.0));
    }

    #[test]
    fn fence_post_only_when_isolated() {
        let fence = other_by_name("acacia_fence");
        let boxes = collision_boxes(fence, 0).unwrap();
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0], [p(6.0), 0.0, p(6.0), p(10.0), 1.0, p(10.0)]);
        let north = collision_boxes(fence, state_of(fence, &[("north", "true")])).unwrap();
        assert_eq!(north.len(), 2);
    }

    #[test]
    fn wall_sides_low_and_tall() {
        let wall = other_by_name("andesite_wall");
        // Every side is passed explicitly: omitted properties take the
        // alphabetically first domain value (here "low"), not the
        // vanilla default "none".
        let s = state_of(
            wall,
            &[
                ("north", "low"),
                ("east", "tall"),
                ("south", "none"),
                ("west", "none"),
                ("up", "true"),
            ],
        );
        let boxes = collision_boxes(wall, s).unwrap();
        assert!(
            boxes.iter().any(|b| b[3] >= 1.0 - 1e-6 && b[1] == 0.0),
            "east tall rail reaches x=1: {boxes:?}"
        );
        assert!(
            boxes.iter().any(|b| (b[4] - 14.0 / 16.0).abs() < 1e-6),
            "north low rail is 14/16 tall: {boxes:?}"
        );
    }

    #[test]
    fn trapdoor_closed_bottom_is_floor_plate() {
        let trap = other_by_name("acacia_trapdoor");
        let s = state_of(trap, &[("facing", "north"), ("half", "bottom"), ("open", "false")]);
        let boxes = collision_boxes(trap, s).unwrap();
        assert_eq!(boxes, vec![[0.0, 0.0, 0.0, 1.0, p(3.0), 1.0]]);
        let s = state_of(trap, &[("facing", "north"), ("half", "top"), ("open", "false")]);
        let boxes = collision_boxes(trap, s).unwrap();
        assert_eq!(boxes, vec![[0.0, p(13.0), 0.0, 1.0, 1.0, 1.0]]);
    }

    #[test]
    fn door_panel_rotates_with_facing() {
        let door = other_by_name("acacia_door");
        let north = state_of(
            door,
            &[("facing", "north"), ("half", "lower"), ("hinge", "left"), ("open", "false")],
        );
        let boxes = collision_boxes(door, north).unwrap();
        assert_eq!(boxes, vec![[0.0, 0.0, p(13.0), 1.0, 1.0, 1.0]]);
        let east = state_of(
            door,
            &[("facing", "east"), ("half", "lower"), ("hinge", "left"), ("open", "false")],
        );
        let boxes = collision_boxes(door, east).unwrap();
        assert_eq!(boxes, vec![[0.0, 0.0, 0.0, p(3.0), 1.0, 1.0]]);
    }

    #[test]
    fn torch_has_no_collision_but_is_clickable() {
        let torch = other_by_name("torch");
        assert_eq!(collision_boxes(torch, 0), Some(Vec::new()));
        assert!(!outline_boxes(torch, 0).unwrap().is_empty());
    }

    #[test]
    fn hand_written_blocks_fall_back() {
        assert_eq!(collision_boxes(Block::Stone, 0), None);
        assert_eq!(outline_boxes(Block::Stone, 0), None);
    }

    #[test]
    fn wire_and_rail_are_flat_and_non_solid() {
        for block in [Block::RedstoneDust, Block::Rail] {
            assert_eq!(collision_boxes(block, 0), Some(Vec::new()));
            let outline = outline_boxes(block, 0).unwrap();
            assert_eq!(outline.len(), 1);
            assert!(outline[0][4] <= p(1.0) + 1e-6, "flat outline: {outline:?}");
        }
    }
}
