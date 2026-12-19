use crate::block::Block;
use crate::world::World;

/// Result of a successful voxel raycast: the hit block cell, the face
/// normal (opposite of the step direction on the crossed axis, or
/// `[0, 0, 0]` for a hit in the origin cell), and the traversal
/// parameter `dist` at the hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub block: [i32; 3],
    pub normal: [i32; 3],
    pub dist: f32,
    /// Block type at `block` (selection-shape outline, v0.35.3).
    pub block_type: Block,
}

/// Ray/box intersection (slab method). Returns the entry distance and the
/// face normal, `(0, [0,0,0])` when the origin is inside the box.
fn ray_box(
    origin: [f32; 3],
    dir: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
    max_dist: f32,
) -> Option<(f32, [i32; 3])> {
    let mut tmin = f32::NEG_INFINITY;
    let mut tmax = f32::INFINITY;
    let mut axis_min = 0usize;
    for a in 0..3 {
        if dir[a].abs() < 1e-12 {
            if origin[a] < min[a] || origin[a] > max[a] {
                return None;
            }
            continue;
        }
        let inv = dir[a].recip();
        let mut t1 = (min[a] - origin[a]) * inv;
        let mut t2 = (max[a] - origin[a]) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        if t1 > tmin {
            tmin = t1;
            axis_min = a;
        }
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }
    if tmax < 0.0 {
        return None;
    }
    if tmin < 0.0 {
        return Some((0.0, [0, 0, 0]));
    }
    if tmin > max_dist {
        return None;
    }
    let mut normal = [0, 0, 0];
    normal[axis_min] = if dir[axis_min] > 0.0 { -1 } else { 1 };
    Some((tmin, normal))
}

/// Nearest hit of the ray against one voxel's shape. Generated blocks use
/// their state outline; blocks without generated shapes keep the full-cell
/// behaviour; Air/Water and empty outlines pass through.
fn voxel_hit(
    world: &World,
    origin: [f32; 3],
    dir: [f32; 3],
    voxel: [i32; 3],
    max_dist: f32,
) -> Option<(f32, [i32; 3])> {
    let (block, state) = world.get_block_state(voxel[0], voxel[1], voxel[2]);
    if block == Block::Air || block == Block::Water {
        return None;
    }
    let base = [voxel[0] as f32, voxel[1] as f32, voxel[2] as f32];
    let shapes: Vec<[f32; 6]> = match crate::shapes::outline_boxes(block, state) {
        Some(list) => list,
        None => vec![[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
    };
    let mut best: Option<(f32, [i32; 3])> = None;
    for s in shapes {
        let min = [base[0] + s[0], base[1] + s[1], base[2] + s[2]];
        let max = [base[0] + s[3], base[1] + s[4], base[2] + s[5]];
        if let Some((t, n)) = ray_box(origin, dir, min, max, max_dist) {
            if best.map_or(true, |(bt, _)| t < bt) {
                best = Some((t, n));
            }
        }
    }
    best
}

/// Amanatides & Woo voxel traversal. `dir` is assumed normalized by the
/// caller (so `dist` is Euclidean distance); a zero (or non-finite)
/// direction yields `None`. Air and Water are passed through; any other
/// block is tested against its outline shape (full cell for blocks
/// without generated shapes). Ties between axes resolve in x, then y,
/// then z order.
pub fn raycast(
    world: &World,
    origin: [f32; 3],
    dir: [f32; 3],
    max_dist: f32,
) -> Option<RayHit> {
    if dir == [0.0, 0.0, 0.0] || dir.iter().any(|d| !d.is_finite()) {
        return None;
    }
    if origin.iter().any(|o| !o.is_finite()) || max_dist < 0.0 {
        return None;
    }

    let mut voxel = [
        origin[0].floor() as i32,
        origin[1].floor() as i32,
        origin[2].floor() as i32,
    ];

    // Initial cell (where `origin` lies) is tested first.
    if let Some((dist, normal)) = voxel_hit(world, origin, dir, voxel, max_dist) {
        return Some(RayHit {
            block: voxel,
            normal,
            dist,
            block_type: world.get_block(voxel[0], voxel[1], voxel[2]),
        });
    }

    let step = [
        if dir[0] > 0.0 {
            1
        } else if dir[0] < 0.0 {
            -1
        } else {
            0
        },
        if dir[1] > 0.0 {
            1
        } else if dir[1] < 0.0 {
            -1
        } else {
            0
        },
        if dir[2] > 0.0 {
            1
        } else if dir[2] < 0.0 {
            -1
        } else {
            0
        },
    ];
    // Distance along the ray between two consecutive boundaries per axis
    // (infinite for a zero component, via floating-point division by 0).
    let delta = [dir[0].abs().recip(), dir[1].abs().recip(), dir[2].abs().recip()];
    // Ray parameter of the first boundary crossing per axis.
    let mut t_max = [f32::INFINITY; 3];
    for axis in 0..3 {
        if step[axis] > 0 {
            t_max[axis] = (voxel[axis] as f32 + 1.0 - origin[axis]) / dir[axis];
        } else if step[axis] < 0 {
            t_max[axis] = (voxel[axis] as f32 - origin[axis]) / dir[axis];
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
        if !(t <= max_dist) {
            return None;
        }
        voxel[axis] += step[axis];
        t_max[axis] += delta[axis];

        if let Some((dist, normal)) = voxel_hit(world, origin, dir, voxel, max_dist) {
            return Some(RayHit {
                block: voxel,
                normal,
                dist,
                block_type: world.get_block(voxel[0], voxel[1], voxel[2]),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{CHUNK_X, CHUNK_Y, CHUNK_Z};

    /// Synthetic world: chunk (0, 0) (plus chunk (-1, -1) when needed by
    /// a test) fully swept to Air, so terrain never interferes.
    fn empty_world() -> World {
        let mut world = World::new(1337);
        world.ensure_chunk(0, 0);
        for x in 0..CHUNK_X as i32 {
            for y in 0..CHUNK_Y as i32 {
                for z in 0..CHUNK_Z as i32 {
                    assert!(world.set_block(x, y, z, Block::Air));
                }
            }
        }
        world
    }

    fn empty_world_with_negative_chunk() -> World {
        let mut world = empty_world();
        world.ensure_chunk(-1, -1);
        for x in -16..0 {
            for y in 0..CHUNK_Y as i32 {
                for z in -16..0 {
                    assert!(world.set_block(x, y, z, Block::Air));
                }
            }
        }
        world
    }

    fn assert_dist(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "dist {actual} != expected {expected}"
        );
    }

    #[test]
    fn hits_block_along_positive_x_with_west_normal() {
        let mut world = empty_world();
        assert!(world.set_block(5, 10, 8, Block::Stone));

        // Target face at x = 5, origin at x = 2.5: distance 2.5 along +X.
        let hit = raycast(&world, [2.5, 10.5, 8.5], [1.0, 0.0, 0.0], 10.0)
            .expect("ray along +X must hit the stone at (5, 10, 8)");
        assert_eq!(hit.block, [5, 10, 8]);
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert_dist(hit.dist, 2.5);
    }

    #[test]
    fn misses_to_sky_when_no_block() {
        let world = empty_world();
        let hit = raycast(&world, [8.5, 10.5, 8.5], [0.0, 1.0, 0.0], 5.0);
        assert_eq!(hit, None);
    }

    #[test]
    fn target_beyond_max_dist_returns_none() {
        let mut world = empty_world();
        assert!(world.set_block(5, 10, 8, Block::Stone));

        // Face is 2.5 away; a reach of 2.0 must miss...
        let hit = raycast(&world, [2.5, 10.5, 8.5], [1.0, 0.0, 0.0], 2.0);
        assert_eq!(hit, None, "target beyond max_dist must not be hit");

        // ...while a reach of exactly 2.5 reaches the face.
        let hit = raycast(&world, [2.5, 10.5, 8.5], [1.0, 0.0, 0.0], 2.5)
            .expect("target at exactly max_dist must be hit");
        assert_eq!(hit.block, [5, 10, 8]);
        assert_dist(hit.dist, 2.5);
    }

    #[test]
    fn diagonal_ray_hits_expected_west_face() {
        let mut world = empty_world();
        assert!(world.set_block(4, 10, 4, Block::Stone));

        // 45-degree ray in the XZ plane from (2.5, 10.5, 2.8).
        // At the target's west face (x = 4) the ray parameter is
        // t = 1.5 * sqrt(2) ~= 2.121 and z = 2.8 + 1.5 = 4.3, inside the
        // target cell's z range [4, 5): so it must enter through the
        // west face, normal [-1, 0, 0].
        let d = 1.0 / (2.0_f32).sqrt();
        let hit = raycast(&world, [2.5, 10.5, 2.8], [d, 0.0, d], 10.0)
            .expect("diagonal ray must hit the stone at (4, 10, 4)");
        assert_eq!(hit.block, [4, 10, 4]);
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert_dist(hit.dist, 1.5 * (2.0_f32).sqrt());
    }

    #[test]
    fn water_in_path_does_not_block() {
        let mut world = empty_world();
        assert!(world.set_block(4, 10, 8, Block::Water));
        assert!(world.set_block(5, 10, 8, Block::Water));
        assert!(world.set_block(6, 10, 8, Block::Stone));

        let hit = raycast(&world, [2.5, 10.5, 8.5], [1.0, 0.0, 0.0], 10.0)
            .expect("ray must pass through water and hit the stone behind it");
        assert_eq!(hit.block, [6, 10, 8]);
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert_dist(hit.dist, 3.5);
    }

    #[test]
    fn zero_direction_returns_none() {
        let mut world = empty_world();
        assert!(world.set_block(5, 10, 8, Block::Stone));
        assert_eq!(
            raycast(&world, [2.5, 10.5, 8.5], [0.0, 0.0, 0.0], 10.0),
            None,
            "zero dir must return None"
        );

        // Even with the origin inside a solid block.
        assert!(world.set_block(2, 10, 8, Block::Stone));
        assert_eq!(
            raycast(&world, [2.5, 10.5, 8.5], [0.0, 0.0, 0.0], 10.0),
            None,
            "zero dir must return None even inside a block"
        );
    }

    #[test]
    fn initial_cell_hit_has_zero_normal_and_dist() {
        let mut world = empty_world();
        assert!(world.set_block(2, 10, 8, Block::Stone));

        let hit = raycast(&world, [2.5, 10.5, 8.5], [1.0, 0.0, 0.0], 10.0)
            .expect("origin inside a solid block must hit the initial cell");
        assert_eq!(hit.block, [2, 10, 8]);
        assert_eq!(hit.normal, [0, 0, 0]);
        assert_dist(hit.dist, 0.0);
    }

    #[test]
    fn initial_water_cell_is_ignored() {
        let mut world = empty_world();
        assert!(world.set_block(2, 10, 8, Block::Water));
        assert!(world.set_block(5, 10, 8, Block::Stone));

        let hit = raycast(&world, [2.5, 10.5, 8.5], [1.0, 0.0, 0.0], 10.0)
            .expect("ray starting in water must hit the stone ahead");
        assert_eq!(hit.block, [5, 10, 8]);
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert_dist(hit.dist, 2.5);
    }

    #[test]
    fn negative_x_ray_hits_east_face() {
        let mut world = empty_world();
        assert!(world.set_block(5, 10, 8, Block::Stone));

        // Target east face at x = 6, origin at x = 8.5: distance 2.5.
        let hit = raycast(&world, [8.5, 10.5, 8.5], [-1.0, 0.0, 0.0], 10.0)
            .expect("ray along -X must hit the stone at (5, 10, 8)");
        assert_eq!(hit.block, [5, 10, 8]);
        assert_eq!(hit.normal, [1, 0, 0]);
        assert_dist(hit.dist, 2.5);
    }

    #[test]
    fn downward_ray_hits_top_face() {
        let mut world = empty_world();
        assert!(world.set_block(8, 5, 8, Block::Stone));

        // Target top face at y = 6, origin at y = 10.5: distance 4.5.
        let hit = raycast(&world, [8.5, 10.5, 8.5], [0.0, -1.0, 0.0], 10.0)
            .expect("ray along -Y must hit the stone at (8, 5, 8)");
        assert_eq!(hit.block, [8, 5, 8]);
        assert_eq!(hit.normal, [0, 1, 0]);
        assert_dist(hit.dist, 4.5);
    }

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
    fn slab_halves_hit_or_pass_through() {
        let mut world = empty_world();
        let slab = other_by_name("acacia_slab");
        // State 0 = type=bottom (props sorted: type, waterlogged).
        assert!(world.set_block_state(5, 10, 8, slab, 0));
        assert!(world.set_block(7, 10, 8, Block::Stone));

        // Above the bottom slab: the ray passes over it.
        let hit = raycast(&world, [2.5, 10.8, 8.5], [1.0, 0.0, 0.0], 10.0)
            .expect("ray above the slab hits the stone behind");
        assert_eq!(hit.block, [7, 10, 8]);

        // Through the slab's lower half: hit on its west face.
        let hit = raycast(&world, [2.5, 10.2, 8.5], [1.0, 0.0, 0.0], 10.0)
            .expect("ray through the slab half hits the slab");
        assert_eq!(hit.block, [5, 10, 8]);
        assert_eq!(hit.block_type, slab);
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert_dist(hit.dist, 2.5);
    }

    #[test]
    fn hits_block_at_negative_coordinates() {
        let mut world = empty_world_with_negative_chunk();
        assert!(world.set_block(-3, 10, -8, Block::Stone));

        // Origin cell is floor((-5.5, 10.5, -7.5)) = (-6, 10, -8);
        // target west face at x = -3 is 2.5 away along +X.
        let hit = raycast(&world, [-5.5, 10.5, -7.5], [1.0, 0.0, 0.0], 10.0)
            .expect("ray at negative coords must hit the stone at (-3, 10, -8)");
        assert_eq!(hit.block, [-3, 10, -8]);
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert_dist(hit.dist, 2.5);
    }
}
