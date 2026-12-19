//! Vanilla placement rules and neighbor refreshes for generated blocks
//! (`Block::Other`): the state a block gets when placed, and the states
//! its neighbors recompute when a cell changes.
//!
//! Rules are transcribed from the 1.21.11 decompile: StairBlock,
//! SlabBlock, FenceBlock/CrossCollisionBlock, FenceGateBlock, WallBlock,
//! IronBarsBlock, DoorBlock, TrapDoorBlock, ButtonBlock,
//! FaceAttachedHorizontalDirectionalBlock, BedBlock, RotatedPillarBlock.
//!
//! Not modeled: redstone `powered`/`lit` at placement time (there is no
//! signal graph for generated blocks yet), and waterlogging (no fluid
//! state in generated tables) - both stay at their default value.

use crate::block::Block;
use crate::blockstate::{family, has_prop, state_of, state_prop, with_props, Family};
use crate::world::World;

pub use crate::blockstate::Family as BlockFamily;

/// Family of `block` (re-exported for the game crate).
pub fn family_of(block: Block) -> Family {
    family(block)
}

pub const NORTH: [i32; 3] = [0, 0, -1];
pub const SOUTH: [i32; 3] = [0, 0, 1];
pub const EAST: [i32; 3] = [1, 0, 0];
pub const WEST: [i32; 3] = [-1, 0, 0];
pub const UP: [i32; 3] = [0, 1, 0];
pub const DOWN: [i32; 3] = [0, -1, 0];

/// One cell write produced by a placement or a neighbor refresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Block written at the target (placements may swap, e.g. torch ->
    /// wall torch).
    pub block: Block,
    pub state: u8,
    /// Second cell of a two-cell block: door upper half, bed head.
    pub extra: Option<([i32; 3], Block, u8)>,
    /// The write lands on the clicked cell itself (slab merge, candle
    /// stack) instead of the cell in front of the clicked face.
    pub replaces: bool,
}

impl Placed {
    fn simple(state: u8) -> Self {
        Self { block: Block::Air, state, extra: None, replaces: false }
    }
}

/// Everything a placement rule reads about one click.
pub struct PlaceCtx {
    /// Cell the block will occupy (clicked cell + face normal, or the
    /// clicked cell itself when replacing).
    pub target: [i32; 3],
    /// Clicked face normal (points from the clicked block toward target).
    pub normal: [i32; 3],
    /// Click point in world coordinates.
    pub click: [f32; 3],
    /// Player look direction.
    pub look: [f32; 3],
    /// Block already in `target`.
    pub existing: Block,
    pub existing_state: u8,
    /// The clicked block itself was replaceable, so the write lands on the
    /// clicked cell (BlockPlaceContext.replacingClickedOnBlock).
    pub replacing: bool,
}

impl PlaceCtx {
    fn frac(&self) -> [f32; 3] {
        [
            self.click[0] - self.target[0] as f32,
            self.click[1] - self.target[1] as f32,
            self.click[2] - self.target[2] as f32,
        ]
    }
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn neg(a: [i32; 3]) -> [i32; 3] {
    [-a[0], -a[1], -a[2]]
}

/// Registry name for a generated block ("" otherwise).
pub fn gen_name(block: Block) -> &'static str {
    match block {
        Block::Other(n) => crate::block_data::GENERATED_BLOCK_NAMES
            .get(n as usize)
            .copied()
            .unwrap_or(""),
        _ => "",
    }
}

pub fn dir_name(d: [i32; 3]) -> &'static str {
    match d {
        NORTH => "north",
        SOUTH => "south",
        EAST => "east",
        WEST => "west",
        UP => "up",
        DOWN => "down",
        _ => "north",
    }
}

pub fn dir_vec(name: &str) -> [i32; 3] {
    match name {
        "north" => NORTH,
        "south" => SOUTH,
        "east" => EAST,
        "west" => WEST,
        "up" => UP,
        "down" => DOWN,
        _ => NORTH,
    }
}

pub fn opposite(name: &str) -> &'static str {
    match name {
        "north" => "south",
        "south" => "north",
        "east" => "west",
        "west" => "east",
        "up" => "down",
        "down" => "up",
        _ => "north",
    }
}

/// Clockwise seen from above: north -> east -> south -> west -> north.
pub fn cw(name: &str) -> &'static str {
    match name {
        "north" => "east",
        "east" => "south",
        "south" => "west",
        "west" => "north",
        _ => "north",
    }
}

pub fn ccw(name: &str) -> &'static str {
    match name {
        "north" => "west",
        "west" => "south",
        "south" => "east",
        "east" => "north",
        _ => "north",
    }
}

/// Nearest horizontal direction to `look`.
pub fn horizontal_facing(look: [f32; 3]) -> &'static str {
    if look[0].abs() > look[2].abs() {
        if look[0] > 0.0 {
            "east"
        } else {
            "west"
        }
    } else if look[2] > 0.0 {
        "south"
    } else {
        "north"
    }
}

fn axis_name(normal: [i32; 3]) -> &'static str {
    if normal[0] != 0 {
        "x"
    } else if normal[1] != 0 {
        "y"
    } else {
        "z"
    }
}

fn axis_of(name: &str) -> &'static str {
    match name {
        "north" | "south" => "z",
        "east" | "west" => "x",
        _ => "y",
    }
}

/// Full opaque cube at `pos` (vanilla `isSolidRender` / sturdy face).
fn full_cube_at(world: &World, pos: [i32; 3]) -> bool {
    let (b, _) = world.get_block_state(pos[0], pos[1], pos[2]);
    match b {
        Block::Air | Block::Water => false,
        Block::Other(n) => {
            crate::block_data::GENERATED_BLOCK_FULL_CUBE
                .get(n as usize)
                .copied()
                .unwrap_or(false)
                && b.is_opaque()
        }
        _ => b.is_solid(),
    }
}

fn replaceable_at(world: &World, pos: [i32; 3]) -> bool {
    matches!(
        world.get_block(pos[0], pos[1], pos[2]),
        Block::Air | Block::Water
    )
}

/// Stair-like neighbor: generated stairs read their state; the hand
/// written stair variants encode facing in the block name (bottom half).
fn stair_like(world: &World, pos: [i32; 3]) -> Option<(&'static str, &'static str)> {
    let (b, s) = world.get_block_state(pos[0], pos[1], pos[2]);
    if family(b) == Family::Stairs {
        return Some((
            state_prop(b, s, "facing")?,
            state_prop(b, s, "half")?,
        ));
    }
    if b.id() <= 255 {
        let name = b.name();
        if name.contains("stairs") {
            for d in ["north", "south", "east", "west"] {
                if name.ends_with(&format!("_{d}")) {
                    return Some((d, "bottom"));
                }
            }
        }
    }
    None
}

fn can_take_shape(
    world: &World,
    pos: [i32; 3],
    facing: &str,
    half: &str,
    check_dir: &str,
) -> bool {
    let np = add(pos, dir_vec(check_dir));
    match stair_like(world, np) {
        Some((nf, nh)) => !(nf == facing && nh == half),
        None => true,
    }
}

/// StairBlock.getStairsShape: corner detection from the front and back
/// stairs sharing the same half across a different axis.
fn stair_shape(world: &World, pos: [i32; 3], facing: &str, half: &str) -> &'static str {
    let front = add(pos, dir_vec(facing));
    if let Some((ff, fh)) = stair_like(world, front) {
        if fh == half
            && axis_of(ff) != axis_of(facing)
            && can_take_shape(world, pos, facing, half, opposite(ff))
        {
            return if ff == ccw(facing) {
                "outer_left"
            } else {
                "outer_right"
            };
        }
    }
    let back = add(pos, neg(dir_vec(facing)));
    if let Some((bf, bh)) = stair_like(world, back) {
        if bh == half
            && axis_of(bf) != axis_of(facing)
            && can_take_shape(world, pos, facing, half, bf)
        {
            return if bf == ccw(facing) {
                "inner_left"
            } else {
                "inner_right"
            };
        }
    }
    "straight"
}

/// Sturdy face approximation: a full opaque cube.
fn sturdy(world: &World, pos: [i32; 3]) -> bool {
    full_cube_at(world, pos)
}

fn is_leaves(block: Block) -> bool {
    gen_name(block).ends_with("_leaves") || block.canonical_name().contains("leaves")
}

fn fence_connects(world: &World, pos: [i32; 3], dir: [i32; 3], _base: Block) -> bool {
    let (nb, _) = world.get_block_state(pos[0], pos[1], pos[2]);
    if matches!(nb, Block::Air | Block::Water) || is_leaves(nb) {
        return false;
    }
    match family(nb) {
        Family::Fence => true,
        Family::FenceGate => {
            let (_, ns) = world.get_block_state(pos[0], pos[1], pos[2]);
            let gate_axis = state_prop(nb, ns, "facing").map(axis_of).unwrap_or("z");
            gate_axis == axis_of(dir_name(dir))
        }
        _ => sturdy(world, pos),
    }
}

fn wall_connects(world: &World, pos: [i32; 3], _dir: [i32; 3]) -> bool {
    let (nb, _) = world.get_block_state(pos[0], pos[1], pos[2]);
    if matches!(nb, Block::Air | Block::Water) {
        return false;
    }
    match family(nb) {
        Family::Wall | Family::Pane => true,
        Family::FenceGate => true,
        _ => sturdy(world, pos),
    }
}

fn pane_connects(world: &World, pos: [i32; 3]) -> bool {
    let (nb, _) = world.get_block_state(pos[0], pos[1], pos[2]);
    if matches!(nb, Block::Air | Block::Water) {
        return false;
    }
    match family(nb) {
        Family::Pane | Family::Wall => true,
        _ => sturdy(world, pos),
    }
}

/// WallBlock side value: none when disconnected, tall when the neighbor is
/// lower than the wall side (short block or wall without a post), low for a
/// full cube or a wall with its post raised.
fn wall_side(world: &World, pos: [i32; 3], dir: [i32; 3], connects: bool) -> &'static str {
    if !connects {
        return "none";
    }
    let (nb, ns) = world.get_block_state(pos[0], pos[1], pos[2]);
    if family(nb) == Family::Wall {
        if state_prop(nb, ns, "up") == Some("true") {
            return "tall";
        }
        return "tall";
    }
    if full_cube_at(world, pos) {
        "low"
    } else {
        "tall"
    }
}

/// WallBlock post rule: raise `up` when a post above continues, when the
/// sides are empty/mismatched, and never between two tall opposite arms.
fn wall_up(sides: [&str; 4], above: [i32; 3], world_ref: &World) -> bool {
    let (ab, as_) = world_ref.get_block_state(above[0], above[1], above[2]);
    let above_wall_up = family(ab) == Family::Wall
        && state_prop(ab, as_, "up") == Some("true");
    if above_wall_up {
        return true;
    }
    let [n, s, e, w] = sides;
    let n_none = n == "none";
    let s_none = s == "none";
    let e_none = e == "none";
    let w_none = w == "none";
    let all_none = n_none && s_none && e_none && w_none;
    let mismatch = n_none != s_none || e_none != w_none;
    if all_none || mismatch {
        return true;
    }
    let tall_pairs = (n == "tall" && s == "tall") || (e == "tall" && w == "tall");
    if tall_pairs {
        return false;
    }
    full_cube_at(world_ref, above)
}

/// Recompute every wall property from the world around `pos`.
pub fn wall_state(world: &World, pos: [i32; 3], block: Block, state: u8) -> u8 {
    let mut sides = [("none", NORTH), ("none", SOUTH), ("none", EAST), ("none", WEST)];
    let mut names = ["", "", "", ""];
    for (i, (dir, name)) in [NORTH, SOUTH, EAST, WEST]
        .iter()
        .zip(["north", "south", "east", "west"])
        .enumerate()
    {
        let np = add(pos, *dir);
        let connects = wall_connects(world, np, *dir);
        sides[i].0 = wall_side(world, np, *dir, connects);
        names[i] = name;
    }
    let up = wall_up([sides[0].0, sides[1].0, sides[2].0, sides[3].0], add(pos, UP), world);
    let mut props: Vec<(&str, &str)> = vec![("up", if up { "true" } else { "false" })];
    for i in 0..4 {
        props.push((names[i], sides[i].0));
    }
    let _ = state;
    state_of(block, &props)
}

/// Attach checks shared by buttons / torches / signs.
fn attach_solid(world: &World, pos: [i32; 3]) -> bool {
    sturdy(world, pos)
}

fn attach_ok(world: &World, target: [i32; 3], face: &str, facing: &str) -> bool {
    match face {
        "floor" => attach_solid(world, add(target, DOWN)),
        "ceiling" => attach_solid(world, add(target, UP)),
        _ => attach_solid(world, add(target, dir_vec(facing))),
    }
}

/// Door hinge (DoorBlock.getHinge): door neighbors on both sides plus the
/// click position decide which edge the hinge sits on.
fn door_hinge(world: &World, target: [i32; 3], facing: &str, click: [f32; 3]) -> &'static str {
    let left = ccw(facing);
    let right = cw(facing);
    let above = add(target, UP);
    let left_pos = add(target, dir_vec(left));
    let left_up = add(above, dir_vec(left));
    let right_pos = add(target, dir_vec(right));
    let right_up = add(above, dir_vec(right));
    let left_solid = full_cube_at(world, left_pos);
    let left_up_solid = full_cube_at(world, left_up);
    let right_solid = full_cube_at(world, right_pos);
    let right_up_solid = full_cube_at(world, right_up);
    let mut score = 0i32;
    if left_solid {
        score -= 1;
    }
    if left_up_solid {
        score -= 1;
    }
    if right_solid {
        score += 1;
    }
    if right_up_solid {
        score += 1;
    }
    let left_door = family(world.get_block(left_pos[0], left_pos[1], left_pos[2])) == Family::Door;
    let right_door =
        family(world.get_block(right_pos[0], right_pos[1], right_pos[2])) == Family::Door;
    if (left_door && !right_door) || score > 0 {
        return "right";
    }
    if (right_door && !left_door) || score < 0 {
        return "left";
    }
    let fx = dir_vec(facing);
    let frac_x = click[0] - target[0] as f32;
    let frac_z = click[2] - target[2] as f32;
    let cond = (fx[0] < 0 && frac_z < 0.5)
        || (fx[0] > 0 && frac_z > 0.5)
        || (fx[2] < 0 && frac_x > 0.5)
        || (fx[2] > 0 && frac_x < 0.5);
    if cond {
        "right"
    } else {
        "left"
    }
}

/// Standing sign rotation from the look direction (Minecraft yaw formula
/// `floor(180 + yRot * 16 / 360 + 0.5) & 15`).
pub fn sign_rotation(look: [f32; 3]) -> u8 {
    let yaw = (-look[0]).atan2(look[2]).to_degrees();
    let r = ((yaw * 16.0 / 360.0 + 180.5).floor() as i32) & 15;
    r as u8
}

const ROTATIONS: [&str; 16] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15",
];

/// The wall counterpart of a standing sign (oak_sign -> oak_wall_sign,
/// oak_hanging_sign -> oak_wall_hanging_sign).
fn wall_sign_of(block: Block) -> Option<Block> {
    let name = gen_name(block);
    if name.ends_with("_wall_sign") || name.ends_with("_wall_hanging_sign") {
        return None;
    }
    let want = if let Some(base) = name.strip_suffix("_hanging_sign") {
        format!("{base}_wall_hanging_sign")
    } else if let Some(base) = name.strip_suffix("_sign") {
        format!("{base}_wall_sign")
    } else {
        return None;
    };
    (256..crate::block::BLOCK_COUNT)
        .map(Block::from_id)
        .find(|b| gen_name(*b) == want)
}

/// The wall counterpart of a torch block (torch -> wall_torch, ...).
fn wall_torch_of(block: Block) -> Option<Block> {
    let name = gen_name(block);
    if !name.ends_with("torch") || name.ends_with("wall_torch") {
        return None;
    }
    let want = format!("{}wall_torch", &name[..name.len() - "torch".len()]);
    (256..crate::block::BLOCK_COUNT)
        .map(Block::from_id)
        .find(|b| gen_name(*b) == want)
}

/// Vanilla placement for one generated block. `None` refuses the placement
/// (door without room above, bed head blocked, button without support).
pub fn placement(block: Block, ctx: &PlaceCtx, world: &World) -> Option<Placed> {
    let fam = family(block);
    let face = dir_name(ctx.normal);
    let frac = ctx.frac();
    let horiz = horizontal_facing(ctx.look);
    let pos = ctx.target;

    let state = match fam {
        Family::Stairs => {
            let half = if ctx.normal == DOWN || (ctx.normal != UP && frac[1] > 0.5) {
                "top"
            } else {
                "bottom"
            };
            let shape = stair_shape(world, pos, horiz, half);
            state_of(block, &[("facing", horiz), ("half", half), ("shape", shape)])
        }
        Family::Slab => {
            let mut ty = "bottom";
            if ctx.normal == DOWN || (ctx.normal != UP && frac[1] > 0.5) {
                ty = "top";
            }
            if ctx.existing == block && ctx.replacing {
                let cur = state_prop(block, ctx.existing_state, "type").unwrap_or("bottom");
                if cur != "double" {
                    ty = "double";
                }
            }
            state_of(block, &[("type", ty)])
        }
        Family::Fence => {
            let mut props = Vec::new();
            for (dir, name) in [
                (NORTH, "north"),
                (SOUTH, "south"),
                (EAST, "east"),
                (WEST, "west"),
            ] {
                let np = add(pos, dir);
                let on = fence_connects(world, np, dir, block);
                props.push((name, if on { "true" } else { "false" }));
            }
            state_of(block, &props)
        }
        Family::FenceGate => {
            let axis = axis_of(horiz);
            let side_dirs: [[i32; 3]; 2] = if axis == "z" {
                [EAST, WEST]
            } else {
                [NORTH, SOUTH]
            };
            let in_wall = side_dirs.iter().any(|d| {
                let np = add(pos, *d);
                family(world.get_block(np[0], np[1], np[2])) == Family::Wall
            });
            state_of(
                block,
                &[
                    ("facing", horiz),
                    ("in_wall", if in_wall { "true" } else { "false" }),
                    ("open", "false"),
                    ("powered", "false"),
                ],
            )
        }
        Family::Wall => {
            let mut sides = [("none", NORTH), ("none", SOUTH), ("none", EAST), ("none", WEST)];
            let mut names = ["", "", "", ""];
            for (i, (dir, name)) in [NORTH, SOUTH, EAST, WEST]
                .iter()
                .zip(["north", "south", "east", "west"])
                .enumerate()
            {
                let np = add(pos, *dir);
                let connects = wall_connects(world, np, *dir);
                sides[i].0 = wall_side(world, np, *dir, connects);
                names[i] = name;
            }
            let up =
                wall_up([sides[0].0, sides[1].0, sides[2].0, sides[3].0], add(pos, UP), world);
            let mut props: Vec<(&str, &str)> = vec![("up", if up { "true" } else { "false" })];
            for i in 0..4 {
                props.push((names[i], sides[i].0));
            }
            state_of(block, &props)
        }
        Family::Pane => {
            let mut props = Vec::new();
            for (dir, name) in [
                (NORTH, "north"),
                (SOUTH, "south"),
                (EAST, "east"),
                (WEST, "west"),
            ] {
                let np = add(pos, dir);
                let on = pane_connects(world, np);
                props.push((name, if on { "true" } else { "false" }));
            }
            state_of(block, &props)
        }
        Family::Door => {
            let above = add(pos, UP);
            if !replaceable_at(world, above) {
                return None;
            }
            if !sturdy(world, add(pos, DOWN)) {
                return None;
            }
            let hinge = door_hinge(world, pos, horiz, ctx.click);
            let lower = state_of(
                block,
                &[
                    ("facing", horiz),
                    ("half", "lower"),
                    ("hinge", hinge),
                    ("open", "false"),
                ],
            );
            let upper = state_of(
                block,
                &[
                    ("facing", horiz),
                    ("half", "upper"),
                    ("hinge", hinge),
                    ("open", "false"),
                ],
            );
            return Some(Placed {
                block,
                state: lower,
                extra: Some((above, block, upper)),
                replaces: false,
            });
        }
        Family::Trapdoor => {
            let (facing, half) = if !ctx.replacing && ctx.normal[1] == 0 {
                (
                    face,
                    if frac[1] > 0.5 { "top" } else { "bottom" },
                )
            } else {
                (
                    opposite(horiz),
                    if ctx.normal == UP { "bottom" } else { "top" },
                )
            };
            state_of(
                block,
                &[
                    ("facing", facing),
                    ("half", half),
                    ("open", "false"),
                    ("powered", "false"),
                ],
            )
        }
        Family::Button => {
            let (face_v, facing) = if ctx.normal[1] != 0 {
                (
                    if ctx.normal[1] > 0 { "floor" } else { "ceiling" },
                    horiz,
                )
            } else {
                ("wall", opposite(face))
            };
            if !attach_ok(world, pos, face_v, facing) {
                return None;
            }
            state_of(
                block,
                &[("face", face_v), ("facing", facing), ("powered", "false")],
            )
        }
        Family::PressurePlate => state_of(block, &[("powered", "false")]),
        Family::Bed => {
            let head = add(pos, dir_vec(horiz));
            if !replaceable_at(world, head) {
                return None;
            }
            let foot = state_of(
                block,
                &[("facing", horiz), ("part", "foot"), ("occupied", "false")],
            );
            let head_state = state_of(
                block,
                &[("facing", horiz), ("part", "head"), ("occupied", "false")],
            );
            return Some(Placed {
                block,
                state: foot,
                extra: Some((head, block, head_state)),
                replaces: false,
            });
        }
        Family::Sign | Family::WallSign => {
            // A standing sign clicked on a wall becomes the wall sign
            // (vanilla swaps the block, not a property).
            if fam == Family::Sign && ctx.normal[1] == 0 {
                if let Some(wall) = wall_sign_of(block) {
                    return Some(Placed {
                        block: wall,
                        state: 0,
                        extra: None,
                        replaces: false,
                    });
                }
            }
            if fam == Family::Sign && ctx.normal == DOWN && !gen_name(block).contains("hanging") {
                return None;
            }
            if fam == Family::Sign && !sturdy(world, add(pos, DOWN)) {
                return None;
            }
            let mut props: Vec<(&str, &str)> = Vec::new();
            if has_prop(block, "rotation") {
                props.push(("rotation", ROTATIONS[sign_rotation(ctx.look) as usize]));
            }
            if has_prop(block, "facing") {
                let f = if fam == Family::WallSign {
                    face
                } else {
                    horiz
                };
                props.push(("facing", f));
            }
            state_of(block, &props)
        }
        Family::Torch => {
            if ctx.normal == DOWN {
                return None;
            }
            if ctx.normal[1] == 0 {
                if let Some(wall) = wall_torch_of(block) {
                    let mut props: Vec<(&str, &str)> = vec![("facing", face)];
                    if has_prop(wall, "lit") {
                        props.push(("lit", "true"));
                    }
                    return Some(Placed {
                        block: wall,
                        state: state_of(wall, &props),
                        extra: None,
                        replaces: false,
                    });
                }
            }
            if has_prop(block, "lit") {
                state_of(block, &[("lit", "true")])
            } else {
                0
            }
        }
        Family::WallTorch => {
            let mut props: Vec<(&str, &str)> = vec![("facing", opposite(face))];
            if has_prop(block, "lit") {
                props.push(("lit", "true"));
            }
            state_of(block, &props)
        }
        Family::Axis => state_of(block, &[("axis", axis_name(ctx.normal))]),
        Family::Rail => {
            let shape = match axis_name(ctx.normal) {
                "x" => "east_west",
                _ => "north_south",
            };
            if has_prop(block, "shape") {
                state_of(block, &[("shape", shape), ("powered", "false")])
            } else {
                0
            }
        }
        Family::RedstoneWire => state_of(block, &[("power", "0")]),
        Family::Candle => {
            if ctx.existing == block {
                let cur = state_prop(block, ctx.existing_state, "candles").unwrap_or("1");
                let n = cur.parse::<u8>().unwrap_or(1).saturating_add(1).min(4);
                let candles = ["1", "2", "3", "4"][(n - 1) as usize];
                with_props(block, ctx.existing_state, &[("candles", candles)])
            } else {
                state_of(block, &[("candles", "1"), ("lit", "false")])
            }
        }
        Family::Other => {
            if has_prop(block, "axis") {
                state_of(block, &[("axis", axis_name(ctx.normal))])
            } else {
                0
            }
        }
    };
    Some(Placed {
        block,
        state,
        extra: None,
        replaces: fam == Family::Slab && ctx.existing == block,
    })
}

/// Slab merge: clicking a slab with the same slab item fills it into a
/// double slab when the click lands on its exposed half (SlabBlock
/// canBeReplaced).
pub fn slab_merge_target(
    world: &World,
    hit: [i32; 3],
    held: Block,
    normal: [i32; 3],
    click: [f32; 3],
) -> Option<[i32; 3]> {
    if family(held) != Family::Slab {
        return None;
    }
    let (b, s) = world.get_block_state(hit[0], hit[1], hit[2]);
    if b != held {
        return None;
    }
    let ty = state_prop(b, s, "type")?;
    if ty == "double" {
        return None;
    }
    let high = click[1] - hit[1] as f32 > 0.5;
    let horizontal = normal[1] == 0;
    let ok = (ty == "bottom" && (normal == UP || (high && horizontal)))
        || (ty == "top" && (normal == DOWN || (!high && horizontal)));
    if ok {
        Some(hit)
    } else {
        None
    }
}

/// Recompute the state of the six neighbors of a cell that just changed
/// (placed or broken). Returns only cells whose state actually changed.
pub fn neighbor_updates(world: &World, x: i32, y: i32, z: i32) -> Vec<([i32; 3], Block, u8)> {
    let mut out = Vec::new();
    let center = [x, y, z];
    for dir in [NORTH, SOUTH, EAST, WEST, UP, DOWN] {
        let np = add(center, dir);
        let (nb, ns) = world.get_block_state(np[0], np[1], np[2]);
        if nb == Block::Air || nb == Block::Water {
            continue;
        }
        // Direction from the neighbor toward the changed cell.
        let toward = neg(dir);
        let next = match family(nb) {
            Family::Stairs => {
                if dir[1] != 0 {
                    continue;
                }
                let Some(facing) = state_prop(nb, ns, "facing") else {
                    continue;
                };
                let Some(half) = state_prop(nb, ns, "half") else {
                    continue;
                };
                let shape = stair_shape(world, np, facing, half);
                with_props(nb, ns, &[("shape", shape)])
            }
            Family::Fence => {
                if dir[1] != 0 {
                    continue;
                }
                let on = fence_connects(world, center, toward, nb);
                with_props(nb, ns, &[(dir_name(toward), if on { "true" } else { "false" })])
            }
            Family::Pane => {
                if dir[1] != 0 {
                    continue;
                }
                let on = pane_connects(world, center);
                with_props(nb, ns, &[(dir_name(toward), if on { "true" } else { "false" })])
            }
            Family::Wall => wall_state(world, np, nb, ns),
            Family::FenceGate => {
                let Some(facing) = state_prop(nb, ns, "facing") else {
                    continue;
                };
                let axis = axis_of(facing);
                let side = (axis == "z" && dir[0] != 0) || (axis == "x" && dir[2] != 0);
                if !side {
                    continue;
                }
                let opp = add(np, dir_vec(opposite(dir_name(toward))));
                let in_wall = family(world.get_block(center[0], center[1], center[2]))
                    == Family::Wall
                    || family(world.get_block(opp[0], opp[1], opp[2])) == Family::Wall;
                with_props(
                    nb,
                    ns,
                    &[("in_wall", if in_wall { "true" } else { "false" })],
                )
            }
            Family::Torch
            | Family::WallTorch
            | Family::Button
            | Family::PressurePlate
            | Family::Sign
            | Family::WallSign => {
                // Unsupported attachments pop off (TorchBlock canSurvive).
                let support_dir = match family(nb) {
                    Family::Torch => DOWN,
                    Family::WallTorch => dir_vec(
                        state_prop(nb, ns, "facing")
                            .map(opposite)
                            .unwrap_or("north"),
                    ),
                    Family::Button => match state_prop(nb, ns, "face") {
                        Some("floor") => DOWN,
                        Some("ceiling") => UP,
                        _ => dir_vec(
                            state_prop(nb, ns, "facing")
                                .map(opposite)
                                .unwrap_or("north"),
                        ),
                    },
                    Family::PressurePlate => DOWN,
                    _ => DOWN,
                };
                if toward != support_dir {
                    continue;
                }
                if sturdy(world, add(np, support_dir)) {
                    continue;
                }
                out.push((np, Block::Air, 0));
                continue;
            }
            _ => continue,
        };
        if next != ns {
            out.push((np, nb, next));
        }
    }
    out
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

    fn empty_world() -> World {
        let mut w = World::new(1234);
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

    fn ctx(target: [i32; 3], normal: [i32; 3], click: [f32; 3], look: [f32; 3]) -> PlaceCtx {
        PlaceCtx {
            target,
            normal,
            click,
            look,
            existing: Block::Air,
            existing_state: 0,
            replacing: false,
        }
    }

    #[test]
    fn stairs_face_look_and_top_half_on_bottom_click() {
        let w = empty_world();
        let stairs = other_by_name("acacia_stairs");
        // Looking north, clicking the top face of the floor block below.
        let c = ctx([4, 10, 4], UP, [4.5, 10.0, 4.5], [0.0, 0.0, -1.0]);
        let p = placement(stairs, &c, &w).expect("stairs place");
        assert_eq!(state_prop(stairs, p.state, "facing"), Some("north"));
        assert_eq!(state_prop(stairs, p.state, "half"), Some("bottom"));
        assert_eq!(state_prop(stairs, p.state, "shape"), Some("straight"));
        // Clicking the bottom face of the ceiling block above.
        let c = ctx([4, 10, 4], DOWN, [4.5, 11.0, 4.5], [0.0, 0.0, -1.0]);
        let p = placement(stairs, &c, &w).unwrap();
        assert_eq!(state_prop(stairs, p.state, "half"), Some("top"));
    }

    #[test]
    fn stairs_corner_shape_from_neighbor() {
        let mut w = empty_world();
        let stairs = other_by_name("acacia_stairs");
        // Existing stair in FRONT (north of the target) facing east:
        // placing facing north across a different axis makes an outer
        // corner (front.facing east == cw(north) -> outer_right).
        let front = [4, 10, 3];
        let nstate = state_of(
            stairs,
            &[("facing", "east"), ("half", "bottom"), ("shape", "straight")],
        );
        assert!(w.set_block_state(front[0], front[1], front[2], stairs, nstate));
        let c = ctx([4, 10, 4], UP, [4.5, 10.0, 4.5], [0.0, 0.0, -1.0]);
        let p = placement(stairs, &c, &w).unwrap();
        assert_eq!(state_prop(stairs, p.state, "shape"), Some("outer_right"));
    }

    #[test]
    fn slab_top_bottom_and_double() {
        let w = empty_world();
        let slab = other_by_name("acacia_slab");
        let c = ctx([4, 10, 4], UP, [4.5, 10.4, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(slab, &c, &w).unwrap();
        assert_eq!(state_prop(slab, p.state, "type"), Some("bottom"));
        let c = ctx([4, 10, 4], DOWN, [4.5, 10.6, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(slab, &c, &w).unwrap();
        assert_eq!(state_prop(slab, p.state, "type"), Some("top"));
        // Same slab already in the cell -> double, written on the cell.
        let mut c = ctx([4, 10, 4], UP, [4.5, 10.0, 4.5], [0.0, 0.0, 1.0]);
        c.existing = slab;
        c.existing_state = state_of(slab, &[("type", "bottom")]);
        c.replacing = true;
        let p = placement(slab, &c, &w).unwrap();
        assert_eq!(state_prop(slab, p.state, "type"), Some("double"));
        assert!(p.replaces);
    }

    #[test]
    fn fence_connects_to_solid_neighbor() {
        let mut w = empty_world();
        let fence = other_by_name("acacia_fence");
        assert!(w.set_block(5, 10, 4, Block::Stone));
        let c = ctx([4, 10, 4], UP, [4.5, 10.0, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(fence, &c, &w).unwrap();
        assert_eq!(state_prop(fence, p.state, "east"), Some("true"));
        assert_eq!(state_prop(fence, p.state, "north"), Some("false"));
    }

    #[test]
    fn door_needs_support_and_places_upper() {
        let mut w = empty_world();
        let door = other_by_name("acacia_door");
        let c = ctx([4, 11, 4], UP, [4.5, 11.0, 4.5], [0.0, 0.0, 1.0]);
        assert!(placement(door, &c, &w).is_none(), "no support below");
        assert!(w.set_block(4, 10, 4, Block::Stone));
        let p = placement(door, &c, &w).expect("door places with support");
        assert_eq!(state_prop(door, p.state, "half"), Some("lower"));
        let (epos, eblock, estate) = p.extra.expect("upper half");
        assert_eq!(epos, [4, 12, 4]);
        assert_eq!(eblock, door);
        assert_eq!(state_prop(door, estate, "half"), Some("upper"));
    }

    #[test]
    fn trapdoor_open_face_and_half() {
        let w = empty_world();
        let trap = other_by_name("acacia_trapdoor");
        // Side click on a wall (not replacing): facing = clicked face.
        let c = ctx([4, 10, 4], EAST, [4.0, 10.5, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(trap, &c, &w).unwrap();
        assert_eq!(state_prop(trap, p.state, "facing"), Some("east"));
        assert_eq!(state_prop(trap, p.state, "half"), Some("bottom"));
        // Top-face click: facing opposite the look, half bottom.
        let c = ctx([4, 10, 4], UP, [4.5, 10.0, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(trap, &c, &w).unwrap();
        assert_eq!(state_prop(trap, p.state, "facing"), Some("north"));
        assert_eq!(state_prop(trap, p.state, "half"), Some("bottom"));
    }

    #[test]
    fn sign_swaps_to_wall_variant_on_side_click() {
        let w = empty_world();
        let sign = other_by_name("oak_sign");
        let c = ctx([4, 10, 4], EAST, [4.0, 10.5, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(sign, &c, &w).expect("wall sign places");
        assert_eq!(gen_name(p.block), "minecraft:oak_wall_sign");
        // Floor click keeps the standing sign, with support below.
        let mut w2 = empty_world();
        assert!(w2.set_block(4, 9, 4, Block::Stone));
        let c = ctx([4, 10, 4], UP, [4.5, 10.0, 4.5], [0.0, 0.0, 1.0]);
        let p = placement(sign, &c, &w2).expect("standing sign places");
        assert_eq!(gen_name(p.block), "minecraft:oak_sign");
        // No support under the standing sign: refused.
        assert!(placement(sign, &c, &w).is_none());
    }

    #[test]
    fn axis_follows_clicked_face() {
        let w = empty_world();
        let log = other_by_name("acacia_log");
        for (normal, want) in [(UP, "y"), (EAST, "x"), (SOUTH, "z")] {
            let c = ctx([4, 10, 4], normal, [4.5, 10.5, 4.5], [1.0, 0.0, 0.0]);
            let p = placement(log, &c, &w).unwrap();
            assert_eq!(state_prop(log, p.state, "axis"), Some(want));
        }
    }

    #[test]
    fn neighbor_refresh_updates_fence_side() {
        let mut w = empty_world();
        let fence = other_by_name("acacia_fence");
        assert!(w.set_block_state(5, 10, 4, fence, 0));
        // Place stone at the fence's west neighbor.
        assert!(w.set_block(4, 10, 4, Block::Stone));
        let updates = neighbor_updates(&w, 4, 10, 4);
        let hit = updates
            .iter()
            .find(|(p, b, _)| *p == [5, 10, 4] && *b == fence)
            .expect("fence at the east neighbor updates");
        assert_eq!(state_prop(fence, hit.2, "west"), Some("true"));
    }

    #[test]
    fn neighbor_refresh_pops_unsupported_torch() {
        let mut w = empty_world();
        let torch = other_by_name("torch");
        assert!(w.set_block_state(4, 10, 4, torch, 0));
        assert!(w.set_block(4, 9, 4, Block::Stone));
        assert!(w.set_block(4, 9, 4, Block::Air));
        let updates = neighbor_updates(&w, 4, 9, 4);
        assert!(updates
            .iter()
            .any(|(p, b, _)| *p == [4, 10, 4] && *b == Block::Air));
    }
}
