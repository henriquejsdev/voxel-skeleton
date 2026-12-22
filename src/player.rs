use crate::block::Block;
use crate::world::World;

// --- Fixed tick -----------------------------------------------------------
// Minecraft Java simulates players (and every living entity) at 20 ticks per
// second. Every physics constant below is the well-known vanilla per-tick
// value, expressed in blocks and ticks; `vel` is converted to blocks/second
// only at the public boundary.
pub const TICKS_PER_SECOND: f32 = 20.0;
const TICK: f32 = 1.0 / TICKS_PER_SECOND; // 0.05 s
/// Spiral-of-death guard: one frame never runs more than this many ticks.
/// After a long stall the world slows down instead of trying to catch up.
const MAX_TICKS_PER_UPDATE: u32 = 5;
const MAX_FRAME_DT: f32 = TICK * MAX_TICKS_PER_UPDATE as f32; // 0.25 s
/// Float slack so an accumulated remainder like 0.049999997 still fires a tick.
const TICK_EPSILON: f32 = 1e-6;

// --- Vanilla player physics (blocks, ticks) -------------------------------
// Every value below was read from the 1.21.11 jar (javap -c -p -l on the
// obfuscated classes, names resolved with Mojang's client.txt mapping for
// 1.21.11 whose SHA-1 matches the version JSON). Evidence per constant is
// cited inline as `obfuscated-class deobfuscated-name (source line)`.
//
// Gravity 0.08 blocks/tick^2 (`cis` Attributes.GRAVITY register, default
// 0.08d, line 28; `chl` LivingEntity.getDefaultGravity line 2422 reads
// that attribute), applied after the move, then vertical drag 0.98
// (`chl` LivingEntity.travelInAir line 2468: `ldc 0.98f`).
const GRAVITY_PER_TICK: f32 = 0.08;
const VERTICAL_DRAG: f32 = 0.98;
// Jump impulse 0.42: `cis` JUMP_STRENGTH default 0.41999998688697815d
// (line 29), read by `chl` LivingEntity.getJumpPower(float) line 2376.
// Apex ~1.2522 blocks with the gravity/drag above.
const JUMP_VELOCITY: f32 = 0.42;
// Sprint jump adds 0.2 blocks/tick along the facing direction
// (`chl` LivingEntity.jumpFromGround line 2385: `ldc2_w 0.2d` twice).
const SPRINT_JUMP_BOOST: f32 = 0.2;
// Block slipperiness default 0.6 (`eog$d` BlockBehaviour$Properties.<init>
// line 475: `ldc 0.6f` into field j/friction); ice overrides it with 0.98
// (`dzs` Blocks.<clinit>: ICE field eq, `eog$d.a(0.98f)` friction()).
const DEFAULT_SLIPPERINESS: f32 = 0.6;
const ICE_SLIPPERINESS: f32 = 0.98;
// Ground friction = slipperiness * 0.91; air friction is 0.91
// (`chl` LivingEntity.travelInAir line 2468: `fload_3 * 0.91f`).
const GROUND_FRICTION: f32 = DEFAULT_SLIPPERINESS * 0.91; // 0.546
const AIR_FRICTION: f32 = 0.91;
// Client input scale 0.98 (`hnh` LocalPlayer.modifyInput line 702:
// `ldc 0.98f`); folded into every acceleration below, exactly as the
// client folds it into the input vector before travelRelative.
const INPUT_SCALE: f32 = 0.98;
// Player movement-speed attribute: base 0.1 (`ddm` Player.createAttributes
// line 235: MOVEMENT_SPEED 0.10000000149011612d), sprint modifier +0.3
// MULTIPLY_TOTAL (`chl` LivingEntity.<clinit>: SPEED_MODIFIER_SPRINTING
// 0.30000001192092896d, operation ciq$a.c = ADD_MULTIPLIED_TOTAL) => 0.13.
const WALK_ATTR_SPEED: f32 = 0.1;
const SPRINT_ATTR_SPEED: f32 = 0.13;
// Ground acceleration argument of vanilla travelRelative:
// `chl` LivingEntity.getFrictionInfluencedSpeed line 2743:
// `getSpeed() * 0.21600002f / friction^3` where friction is the *block
// slipperiness* (travelInAir passes slot 3, the raw slipperiness, not the
// *0.91 factor). On default ground (0.6^3 = 0.216) this is attr * input
// scale: walk 0.098, sprint 0.1274, landing steady-state displacement
// a/(1-friction) on 4.317 / 5.612 m/s at 20 tps.
const WALK_ACCEL: f32 = WALK_ATTR_SPEED * 0.21600002 / (DEFAULT_SLIPPERINESS * DEFAULT_SLIPPERINESS * DEFAULT_SLIPPERINESS) * INPUT_SCALE;
const SPRINT_ACCEL: f32 = SPRINT_ATTR_SPEED * 0.21600002 / (DEFAULT_SLIPPERINESS * DEFAULT_SLIPPERINESS * DEFAULT_SLIPPERINESS) * INPUT_SCALE;
// Steady-state displacement per tick on default ground (see above).
const WALK_SPEED_PER_TICK: f32 = 0.21585;
const SPRINT_SPEED_PER_TICK: f32 = 0.2806;
// Air control: `ddm` Player.getFlyingSpeed line 2136 returns 0.02f when
// not sprinting and 0.025999999f when sprinting (the "flying speed" used
// as air acceleration by getFrictionInfluencedSpeed when airborne).
const AIR_ACCEL: f32 = 0.02 * INPUT_SCALE; // 0.0196
const SPRINT_AIR_ACCEL: f32 = 0.026 * INPUT_SCALE; // 0.02548
// Sneaking scales the input vector by the SNEAKING_SPEED attribute
// (`cis` default 0.3d, line 40; `hnh` LocalPlayer.modifyInput line 711).
// There is no velocity cap in vanilla: it only scales acceleration.
const SNEAKING_SPEED_ATTR: f32 = 0.3;
// Water (`chl` LivingEntity.travelInWater line 2507):
// - horizontal drag 0.8, or 0.9 while sprinting (`ldc 0.9f` branch);
// - vertical drag always 0.8 (`multiply(x, 0.800000011920929d, z)`);
// - horizontal acceleration argument 0.02f (times INPUT_SCALE);
// - after the move, vertical velocity loses gravity/16 = 0.08/16 = 0.005
//   (`chl` getFluidFallingAdjustedMovement line 2711: `dload / 16.0d`),
//   so water gravity is 0.005/tick applied *after* drag, not 0.02 before.
// Swim-up thrust 0.04/tick while jumping in liquid (`chl`
// LivingEntity.jumpInLiquid line 2409: `0.03999999910593033d`);
// sneaking in water sinks by the same 0.04 (`chl` goDownInWater line
// 2405: `-0.03999999910593033d`, called from LocalPlayer.aiStep).
const WATER_DRAG: f32 = 0.8;
const WATER_DRAG_SPRINT: f32 = 0.9;
const WATER_GRAVITY: f32 = 0.005;
const WATER_UP_ACCEL: f32 = 0.04;
const WATER_DOWN_ACCEL: f32 = 0.04;
const WATER_ACCEL: f32 = 0.02 * INPUT_SCALE;
// Block speed factor applied to horizontal velocity at the end of
// Entity.move (`cgk` Entity.move line ~785: `delta.multiply(sf, 1, sf)`;
// `cgk` getBlockSpeedFactor line 1151 reads the block below). Soul sand
// registers speedFactor 0.4 (`dzs` Blocks.<clinit> SOUL_SAND field ez:
// `eog$d.b(0.4f)`, b = Properties.speedFactor; no jumpFactor call, so its
// jump factor stays the default 1.0). Everything else is 1.0 (Properties
// <init> line 476: speedFactor 1.0f).
const SOUL_SAND_SPEED_FACTOR: f32 = 0.4;
// Creative flight: Abilities.flyingSpeed default 0.05 (`ddi`
// Abilities.<init> line 19: `ldc 0.05f`); Player.getFlyingSpeed doubles
// it while sprinting (`ddm` line 2137: `getFlyingSpeed() * 2`). Steady
// horizontal displacement with air friction 0.91 and input scale 0.98:
// 0.05 * 0.98 / (1 - 0.91) = 0.5444 blocks/tick = 10.8889 m/s (x2 sprint).
const FLY_SPEED: f32 = 0.05 * INPUT_SCALE / (1.0 - AIR_FRICTION) * TICKS_PER_SECOND;
// Air supply (`cgk` Entity.getMaxAirSupply line 3029: `sipush 300`;
// `chl` LivingEntity.increaseAirSupply line 618: `+4` up to max;
// drowning damage triggers at air <= -20, `chl`
// shouldTakeDrowningDamage line 515: `bipush -20`).
const MAX_AIR_SUPPLY: i32 = 300;
const AIR_REFILL_PER_TICK: i32 = 4;
const DROWN_DAMAGE_AIR: i32 = -20;
// Jump delay after jumpFromGround (`chl` noJumpDelay set to 10 in
// aiStep's jump branch, decremented at aiStep start, reset when the
// jump input is released).
const JUMP_DELAY_TICKS: u32 = 10;

const EYE_HEIGHT: f32 = 1.62;
const SNEAK_HEIGHT: f32 = 1.5;
const SNEAK_EYE_HEIGHT: f32 = 1.27;

/// Vanilla ground acceleration for the given movement-speed attribute
/// value on a block with `slipperiness` (see WALK_ACCEL derivation).
fn ground_accel(attr_speed: f32, slipperiness: f32) -> f32 {
    attr_speed * 0.21600002 / (slipperiness * slipperiness * slipperiness) * INPUT_SCALE
}

fn slipperiness_of(block: Block) -> f32 {
    match block {
        Block::Ice => ICE_SLIPPERINESS,
        _ => DEFAULT_SLIPPERINESS,
    }
}

fn speed_factor_of(block: Block) -> f32 {
    match block {
        Block::SoulSand => SOUL_SAND_SPEED_FACTOR,
        _ => 1.0,
    }
}

/// Block below the feet cell (vanilla getBlockPosBelowThatAffectsMyMovement).
fn support_block(world: &World, pos: [f32; 3]) -> Block {
    world.get_block(
        pos[0].floor() as i32,
        pos[1].floor() as i32 - 1,
        pos[2].floor() as i32,
    )
}

#[derive(Default)]
pub struct InputState {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub down: bool,
    pub sprint: bool,
    pub sneak: bool,
}

/// Movement events measured over one `Player::update` frame (which may span
/// several physics ticks).
#[derive(Default)]
pub struct PlayerEvents {
    pub sprinted_distance: f32,
    pub swam_distance: f32,
    pub jumped: bool,
    pub sprint_jumped: bool,
    pub landed_fall_distance: f32,
    /// Drowning damage points triggered this frame (1.0 per vanilla
    /// drown hit: air supply exhausted to -20 ticks, then reset to 0).
    /// The caller applies it through survival (damage type `drown`,
    /// exhaustion 0.0 per data/minecraft/damage_type/drown.json).
    pub drowning_damage: f32,
}

/// Scale applied to the jar walk-bob terms: the vanilla amplitude reads
/// as nausea for the operator, so the camera swing is a quarter of it by
/// default (the Balanco da Camera option disables it entirely).
pub const BOB_SCALE: f32 = 0.25;

pub struct Player {
    pub pos: [f32; 3],
    /// Blocks/second. This is Minecraft's `deltaMovement` at the end of the
    /// last tick (after gravity and drag), scaled from per-tick units:
    /// the next tick moves horizontally by `vel / 20 + accel`, and
    /// vertically by `vel / 20` before its gravity is applied.
    pub vel: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    pub sprinting: bool,
    /// Sneaking (Shift) while not flying; driven by `InputState::sneak`
    /// on every `update`, never persisted in saves.
    pub sneaking: bool,
    /// Movement-speed multiplier (status effects, e.g. Slowness);
    /// 1.0 = unmodified. Set by the App every frame from its effect
    /// state; scales ground the air acceleration like the vanilla
    /// MOVEMENT_SPEED attribute modifier would.
    pub speed_factor: f32,
    /// Highest feet Y reached in the current airborne stretch (fall peak).
    peak_y: f32,
    /// Previous-tick snapshots for render interpolation (beta.5.4,
    /// jar `xo/yo/zo` + partial-tick camera): latched at tick start.
    prev_pos: [f32; 3],
    prev_yaw: f32,
    prev_pitch: f32,
    /// Smoothed eye height (jar `Camera.tick`: halve the gap to the
    /// pose target per tick — sneak dip takes ~5 ticks, no snap).
    eye_height: f32,
    eye_height_old: f32,
/// Walk-bob state (jar `walkDist`/`bob`): walk_dist advances
    /// 0.6× horizontal distance moved; bob lerps 0.4/tick toward
    /// grounded horizontal speed (cap 0.1).
    walk_dist: f64,
    walk_dist_old: f64,
    bob: f32,
    bob_old: f32,
    /// Leftover fraction of a physics tick carried between `update` calls.
    tick_accumulator: f32,
    /// Ticks until the next ground jump is allowed (vanilla
    /// `noJumpDelay`: set to 10 by a jump, decremented each tick,
    /// reset to 0 when the jump input is released).
    no_jump_delay: u32,
    /// Remaining air supply in ticks (vanilla Entity air supply:
    /// 300 max, refills +4/tick out of water, drown hit at <= -20).
    pub air_supply: i32,
}

impl Player {
    pub fn new(spawn: [f32; 3]) -> Self {
        Self {
            pos: spawn,
            vel: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            flying: false,
            sprinting: false,
            sneaking: false,
            speed_factor: 1.0,
            peak_y: spawn[1],
            prev_pos: spawn,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            eye_height: EYE_HEIGHT,
            eye_height_old: EYE_HEIGHT,
            walk_dist: 0.0,
            walk_dist_old: 0.0,
            bob: 0.0,
            bob_old: 0.0,
            tick_accumulator: 0.0,
            no_jump_delay: 0,
            air_supply: MAX_AIR_SUPPLY,
        }
    }

    /// Server teleport (beta.6.19): move + zero velocity + re-anchor
    /// the fall peak at the destination. Without the peak reset, the
    /// first grounded tick after a network teleport reports the whole
    /// height difference from the old position as a fall — lethal
    /// fall damage on join/respawn in Java/LAN sessions.
    pub fn teleport(&mut self, pos: [f32; 3], yaw: f32, pitch: f32) {
        self.pos = pos;
        self.prev_pos = pos;
        self.vel = [0.0, 0.0, 0.0];
        self.peak_y = pos[1];
        self.yaw = yaw;
        self.pitch = pitch;
        self.prev_yaw = yaw;
        self.prev_pitch = pitch;
        self.on_ground = false;
    }

    pub fn eye_pos(&self) -> [f32; 3] {
        let eye = if self.sneaking {
            SNEAK_EYE_HEIGHT
        } else {
            EYE_HEIGHT
        };
        [self.pos[0], self.pos[1] + eye, self.pos[2]]
    }

    pub fn look_dir(&self) -> [f32; 3] {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        [
            sin_yaw * cos_pitch,
            sin_pitch,
            cos_yaw * cos_pitch,
        ]
    }

    pub fn half_width() -> f32 {
        0.3
    }

    pub fn height() -> f32 {
        1.8
    }

    /// Collision height right now: 1.5 while sneaking, otherwise the
    /// standing `height()` (1.8). All AABB/eye/intersection math goes
    /// through this so a lowered player really fits a lowered gap.
    pub fn current_height(&self) -> f32 {
        if self.sneaking {
            SNEAK_HEIGHT
        } else {
            Self::height()
        }
    }

    /// Fraction of the next tick already elapsed (0.0..1.0). A renderer can
    /// interpolate between the previous and current position with it; the
    /// simulation itself never reads it back.
    pub fn tick_fraction(&self) -> f32 {
        (self.tick_accumulator / TICK).clamp(0.0, 1.0)
    }

    /// Render-interpolated feet position (jar partial-tick lerp).
    pub fn render_pos(&self, pt: f32) -> [f32; 3] {
        [
            self.prev_pos[0] + (self.pos[0] - self.prev_pos[0]) * pt,
            self.prev_pos[1] + (self.pos[1] - self.prev_pos[1]) * pt,
            self.prev_pos[2] + (self.pos[2] - self.prev_pos[2]) * pt,
        ]
    }

    /// Render-interpolated eye height (smoothed sneak dip).
    pub fn render_eye_height(&self, pt: f32) -> f32 {
        self.eye_height_old + (self.eye_height - self.eye_height_old) * pt
    }

    pub fn render_yaw(&self, pt: f32) -> f32 {
        let mut d = self.yaw - self.prev_yaw;
        d -= (d / (2.0 * std::f32::consts::PI)).round() * 2.0 * std::f32::consts::PI;
        self.prev_yaw + d * pt
    }

    pub fn render_pitch(&self, pt: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * pt
    }

    /// Walk-bob pose terms (jar `GameRenderer.bobView`):
    /// `(translate_x, translate_y, roll_z_deg, pitch_x_deg)` - vanilla
    /// rolls around Z (the sin term, 3x) then pitches around X (the
    /// |cos(a - 0.2)| term, 5x), all scaled by [`BOB_SCALE`] because the
    /// jar amplitude reads as nausea to the operator (the menu option
    /// turns it off completely).
    /// Trig runs in f64: walk_dist grows unbounded and casting to
    /// f32 first made the phase jitter badly after long walks
    /// (the "nausea" report, beta.5.5).
    pub fn bob_pose(&self, pt: f32) -> (f32, f32, f32, f32) {
        // Keep the exact jar phase but shrink every term.
        let w = -(self.walk_dist
            + (self.walk_dist - self.walk_dist_old) * pt as f64);
        let b = (self.bob_old + (self.bob - self.bob_old) * pt) * BOB_SCALE;
        let a = w * std::f64::consts::PI;
        (
            a.sin() as f32 * b * 0.5,
            -(a.cos().abs() as f32) * b,
            a.sin() as f32 * b * 3.0,
            ((a - 0.2).cos().abs() as f32) * b * 5.0,
        )
    }

    /// Advance the player by `dt` seconds of wall time.
    ///
    /// Physics run in fixed 1/20 s ticks (Minecraft Java's tick rate) driven
    /// by an accumulator: whole ticks execute one after another and the
    /// leftover fraction is carried to the next call. At most
    /// `MAX_TICKS_PER_UPDATE` ticks run per call.
    pub fn update(&mut self, world: &World, input: &InputState, dt: f32) -> PlayerEvents {
        let mut events = PlayerEvents::default();

        // Sneak is ground-only: flying Shift stays the descend key
        // (`input.down`), so it never lowers the player in flight.
        self.sneaking = input.sneak && !self.flying;

        self.tick_accumulator += dt.clamp(0.0, MAX_FRAME_DT);
        let mut ticks = 0;
        while self.tick_accumulator >= TICK - TICK_EPSILON && ticks < MAX_TICKS_PER_UPDATE {
            self.tick_accumulator -= TICK;
            self.tick(world, input, &mut events);
            ticks += 1;
        }
        self.tick_accumulator = self.tick_accumulator.max(0.0);

        events
    }

    /// One 1/20 s physics tick with the vanilla player constants.
    fn tick(&mut self, world: &World, input: &InputState, events: &mut PlayerEvents) {
        // Horizontal wish direction in the yaw basis (yaw 0 = +Z).
        // right = [-cos(yaw), 0, sin(yaw)] - the camera must use the same base.
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let forward_amount = input.forward as i32 as f32 - input.back as i32 as f32;
        let right_amount = input.right as i32 as f32 - input.left as i32 as f32;
        let mut wish_x = sin_yaw * forward_amount - cos_yaw * right_amount;
        let mut wish_z = cos_yaw * forward_amount + sin_yaw * right_amount;
        let wish_len = wish_x.hypot(wish_z);
        if wish_len > 0.0 {
            wish_x /= wish_len;
            wish_z /= wish_len;
        }

        // Sprint gate: held sprint + forward only (never back, never
        // flying, never while sneaking). A hunger gate, if any, is
        // applied by the caller on `input.sprint`.
        let effective_sprint = input.sprint
            && input.forward
            && !input.back
            && !self.flying
            && !self.sneaking;

        let was_on_ground = self.on_ground;
        // Render-interpolation latches + smoothed eye height
        // (halve the gap to the pose target per tick).
        self.prev_pos = self.pos;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.walk_dist_old = self.walk_dist;
        self.eye_height_old = self.eye_height;
        let eye_target = if self.sneaking {
            SNEAK_EYE_HEIGHT
        } else {
            EYE_HEIGHT
        };
        self.eye_height += (eye_target - self.eye_height) * 0.5;
        let feet_cell = cell_of(self.pos);
        let in_water =
            world.get_block(feet_cell[0], feet_cell[1], feet_cell[2]) == Block::Water;

        // Vanilla jump delay (`chl` aiStep): decremented at tick start,
        // reset when jump is released, set to 10 by jumpFromGround.
        if self.no_jump_delay > 0 {
            self.no_jump_delay -= 1;
        }
        if !input.jump {
            self.no_jump_delay = 0;
        }

        // Air supply (`chl` LivingEntity.baseTick air handling): -1 per
        // tick with the eye in water, +4 per tick otherwise (capped);
        // at <= -20 the player takes 1 drown damage and air resets to 0.
        let eye_cell = cell_of(self.eye_pos());
        if world.get_block(eye_cell[0], eye_cell[1], eye_cell[2]) == Block::Water {
            self.air_supply -= 1;
            if self.air_supply <= DROWN_DAMAGE_AIR {
                self.air_supply = 0;
                events.drowning_damage += 1.0;
            }
        } else {
            self.air_supply = (self.air_supply + AIR_REFILL_PER_TICK).min(MAX_AIR_SUPPLY);
        }

        // Per-tick velocity (blocks/tick); converted back to blocks/second
        // before every move so `vel` keeps its public per-second contract.
        let mut v = [
            self.vel[0] / TICKS_PER_SECOND,
            self.vel[1] / TICKS_PER_SECOND,
            self.vel[2] / TICKS_PER_SECOND,
        ];

        if self.flying {
            // Creative flight: instant velocity at the vanilla steady
            // state (see FLY_SPEED), no gravity or drag; Shift
            // (`input.down`) descends. Sprinting-fly doubles the
            // horizontal speed (`ddm` getFlyingSpeed: flyingSpeed * 2
            // while sprinting); the caller must pass sprint through
            // even while flying for this to engage.
            let vertical_amount = input.jump as i32 as f32 - input.down as i32 as f32;
            let horizontal_speed = if input.sprint {
                FLY_SPEED * 2.0
            } else {
                FLY_SPEED
            };
            v = [
                wish_x * (horizontal_speed / TICKS_PER_SECOND),
                vertical_amount * (FLY_SPEED / TICKS_PER_SECOND),
                wish_z * (horizontal_speed / TICKS_PER_SECOND),
            ];
        } else if in_water {
            // Water (vanilla order): jump-in-liquid thrust +0.04 and
            // sneak sink -0.04 are added before the move; gravity/16
            // (0.005) is subtracted after the move (see post-move drag).
            if input.jump {
                v[1] += WATER_UP_ACCEL;
            }
            if self.sneaking {
                v[1] -= WATER_DOWN_ACCEL;
            }
            v[0] += wish_x * WATER_ACCEL;
            v[2] += wish_z * WATER_ACCEL;
        } else {
            if input.jump && was_on_ground && self.no_jump_delay == 0 {
                v[1] = JUMP_VELOCITY;
                self.no_jump_delay = JUMP_DELAY_TICKS;
                events.jumped = true;
                if effective_sprint {
                    events.sprint_jumped = true;
                    v[0] += sin_yaw * SPRINT_JUMP_BOOST;
                    v[2] += cos_yaw * SPRINT_JUMP_BOOST;
                }
            }
            // Ground acceleration follows the supporting block's
            // slipperiness (ice is far more slippery); air acceleration
            // is stronger while sprinting. Sneaking scales the input by
            // 0.3 in both cases (no velocity cap).
            let support_slip = slipperiness_of(support_block(world, self.pos));
            let mut accel = if was_on_ground {
                if support_slip == DEFAULT_SLIPPERINESS {
                    if effective_sprint {
                        SPRINT_ACCEL
                    } else {
                        WALK_ACCEL
                    }
                } else if effective_sprint {
                    ground_accel(SPRINT_ATTR_SPEED, support_slip)
                } else {
                    ground_accel(WALK_ATTR_SPEED, support_slip)
                }
            } else if effective_sprint {
                SPRINT_AIR_ACCEL
            } else {
                AIR_ACCEL
            };
            if self.sneaking {
                accel *= SNEAKING_SPEED_ATTR;
            }
            accel *= self.speed_factor;
            v[0] += wish_x * accel;
            v[2] += wish_z * accel;
        }

        self.vel = [
            v[0] * TICKS_PER_SECOND,
            v[1] * TICKS_PER_SECOND,
            v[2] * TICKS_PER_SECOND,
        ];

        // Axis-separated movement: x, then z, then y.
        let pos_before = self.pos;
        let x_collided = self.move_axis(world, 0, TICK);
        let z_collided = self.move_axis(world, 2, TICK);
        // A horizontal clamp while moving forward ends the sprint.
        self.sprinting = effective_sprint
            && !(forward_amount > 0.0 && (x_collided || z_collided));
        self.on_ground = false;
        self.move_axis(world, 1, TICK);

        // Vanilla applies gravity and drag AFTER the move. That ordering is
        // what puts the jump apex at ~1.2522 blocks: the first airborne tick
        // moves the full 0.42 before gravity touches it.
        let mut v = [
            self.vel[0] / TICKS_PER_SECOND,
            self.vel[1] / TICKS_PER_SECOND,
            self.vel[2] / TICKS_PER_SECOND,
        ];
        if !self.flying {
            // Block speed factor (soul sand 0.4, everything else 1.0)
            // scales horizontal velocity after the move, in fluid too.
            let speed_factor = speed_factor_of(support_block(world, self.pos));
            if in_water {
                // Vanilla travelInWater post-move: horizontal drag 0.8
                // (0.9 sprinting), vertical drag 0.8, then vertical
                // velocity loses gravity/16 = 0.005.
                let horizontal_drag = if effective_sprint {
                    WATER_DRAG_SPRINT
                } else {
                    WATER_DRAG
                };
                v[0] *= horizontal_drag * speed_factor;
                v[1] = v[1] * WATER_DRAG - WATER_GRAVITY;
                v[2] *= horizontal_drag * speed_factor;
            } else {
                v[1] = (v[1] - GRAVITY_PER_TICK) * VERTICAL_DRAG;
                let friction = if self.on_ground {
                    let slip = slipperiness_of(support_block(world, self.pos));
                    if slip == DEFAULT_SLIPPERINESS {
                        GROUND_FRICTION
                    } else {
                        slip * AIR_FRICTION
                    }
                } else {
                    AIR_FRICTION
                };
                v[0] *= friction * speed_factor;
                v[2] *= friction * speed_factor;
            }
        }
        self.vel = [
            v[0] * TICKS_PER_SECOND,
            v[1] * TICKS_PER_SECOND,
            v[2] * TICKS_PER_SECOND,
        ];

        self.finish_move(was_on_ground, in_water, pos_before, events);
    }

    /// Event + fall-peak bookkeeping from the real (post-collision)
    /// displacement of one tick.
    fn finish_move(
        &mut self,
        was_on_ground: bool,
        in_water: bool,
        pos_before: [f32; 3],
        events: &mut PlayerEvents,
    ) {
        let dx = self.pos[0] - pos_before[0];
        let dy = self.pos[1] - pos_before[1];
        let dz = self.pos[2] - pos_before[2];
        if self.sprinting {
            events.sprinted_distance += dx.hypot(dz);
        }
        if in_water {
            events.swam_distance += (dx * dx + dy * dy + dz * dz).sqrt();
        }

        // Walk bob (jar `updateBob`): distance advances 0.6x the
        // horizontal displacement; amplitude lerps 0.4/tick toward
        // grounded horizontal speed (cap 0.1), decaying in air.
        let horiz = (dx * dx + dz * dz).sqrt();
        self.walk_dist += horiz as f64 * 0.6;
        self.bob_old = self.bob;
        // Jar: `float f = min(0.1f, deltaMovement.horizontalDistance());
        //       bob += (f - bob) * 0.4f;` - no ground/water/flying gate.
        let bob_target = horiz.min(0.1);
        self.bob += (bob_target - self.bob) * 0.4;

        // Landing (airborne last tick, grounded now): report the fall from
        // the peak unless flight/water intervened, then re-anchor.
        if !was_on_ground && self.on_ground {
            if !self.flying && !in_water {
                let fall = self.peak_y - self.pos[1];
                if fall > 0.0 {
                    events.landed_fall_distance += fall;
                }
            }
            self.peak_y = self.pos[1];
        } else if self.flying || in_water || self.on_ground {
            self.peak_y = self.pos[1];
        } else {
            self.peak_y = self.peak_y.max(self.pos[1]);
        }
    }

    /// Advance along one axis, then snap against any solid cell the AABB
    /// now strictly overlaps and zero that axis' velocity. Returns true
    /// when the movement was clamped by a solid cell.
    ///
    /// Step-up (beta.5.3): grounded horizontal movement onto a
    /// single feet-level block lifts onto its top when the
    /// stepped-up AABB fits — vanilla auto-climbs 1-block steps,
    /// and without it every rise needed a jump (exhaustion +
    /// landing damage while simply walking terrain).
    fn move_axis(&mut self, world: &World, axis: usize, dt: f32) -> bool {
        // Sneak edge protection (horizontal axes, grounded, not flying):
        // `on_ground` still holds last tick's value here (it is reset just
        // before the Y axis), so this is the ground state the jump decision
        // used. If the destination feet cell has no solid block under it and
        // the feet cell itself is not solid ground, cancel this axis - the
        // player does not cross the lip.
        if axis != 1
            && self.sneaking
            && self.on_ground
            && !self.flying
            && self.vel[axis] != 0.0
        {
            let mut dest = self.pos;
            dest[axis] += self.vel[axis] * dt;
            let dest_x = dest[0].floor() as i32;
            let dest_z = dest[2].floor() as i32;
            let feet_y = self.pos[1].floor() as i32;
            let below_solid = cell_has_collision(world, [dest_x, feet_y - 1, dest_z]);
            let dest_feet_solid = cell_has_collision(world, [dest_x, feet_y, dest_z]);
            if !below_solid && !dest_feet_solid {
                self.vel[axis] = 0.0;
                return true;
            }
        }
        self.pos[axis] += self.vel[axis] * dt;
        if self.vel[axis] == 0.0 {
            return false;
        }
        let colliders = solid_colliders(world, self.pos, self.current_height());
        if colliders.is_empty() {
            return false;
        }
        // Step-up: every blocking cell sits at feet level (one
        // block rise) and the lifted AABB would be free — climb
        // instead of clamping. `on_ground` here is last tick's
        // state (reset only before the Y axis).
        if axis != 1 && self.on_ground && !self.flying {
            let step_top = colliders
                .iter()
                .map(|c| c[4])
                .fold(f32::NEG_INFINITY, f32::max);
            if step_top - self.pos[1] <= 1.0 + 1e-4 {
                let lifted = [self.pos[0], step_top + 1e-4, self.pos[2]];
                if solid_colliders(world, lifted, self.current_height()).is_empty() {
                    self.pos[1] = step_top;
                    return false;
                }
            }
        }
        if self.vel[axis] > 0.0 {
            let boundary = colliders
                .iter()
                .map(|c| c[axis])
                .fold(f32::INFINITY, f32::min);
            self.pos[axis] = if axis == 1 {
                boundary - self.current_height()
            } else {
                boundary - Self::half_width()
            };
        } else {
            let boundary = colliders
                .iter()
                .map(|c| c[axis + 3])
                .fold(f32::NEG_INFINITY, f32::max);
            self.pos[axis] = if axis == 1 {
                boundary
            } else {
                boundary + Self::half_width()
            };
            if axis == 1 {
                self.on_ground = true;
            }
        }
        self.vel[axis] = 0.0;
        true
    }
}

fn cell_of(pos: [f32; 3]) -> [i32; 3] {
    [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32]
}

/// Player AABB as (min, max): `pos` is the centre of the feet. The
/// caller passes the player's *current* height (1.5 sneaking / 1.8).
fn aabb_bounds(pos: [f32; 3], height: f32) -> ([f32; 3], [f32; 3]) {
    let hw = Player::half_width();
    (
        [pos[0] - hw, pos[1], pos[2] - hw],
        [pos[0] + hw, pos[1] + height, pos[2] + hw],
    )
}

fn ranges_overlap(a_min: f32, a_max: f32, b_min: f32, b_max: f32) -> bool {
    a_min < b_max && a_max > b_min
}

/// True when the cell holds anything the player collides with (state-aware
/// shapes for generated blocks, the legacy solid flag otherwise).
pub fn cell_has_collision(world: &World, cell: [i32; 3]) -> bool {
    let (block, state) = world.get_block_state(cell[0], cell[1], cell[2]);
    if block == Block::Air || block == Block::Water {
        return false;
    }
    match crate::shapes::collision_boxes(block, state) {
        Some(boxes) => !boxes.is_empty(),
        None => block.is_solid(),
    }
}

/// World-space collision boxes strictly overlapped by the player AABB at
/// `pos`. Generated blocks contribute their exact state shape; everything
/// else contributes the full cell when `is_solid`.
fn solid_colliders(world: &World, pos: [f32; 3], height: f32) -> Vec<[f32; 6]> {
    let (min, max) = aabb_bounds(pos, height);
    let lo = cell_of(min);
    let hi = cell_of(max);
    let mut boxes = Vec::new();
    for cx in lo[0]..=hi[0] {
        for cy in lo[1]..=hi[1] {
            for cz in lo[2]..=hi[2] {
                let (block, state) = world.get_block_state(cx, cy, cz);
                if block == Block::Air || block == Block::Water {
                    continue;
                }
                let cell = [cx as f32, cy as f32, cz as f32];
                let shapes: Vec<[f32; 6]> = match crate::shapes::collision_boxes(block, state) {
                    Some(list) => list,
                    None => {
                        if block.is_solid() {
                            vec![[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
                        } else {
                            Vec::new()
                        }
                    }
                };
                for s in shapes {
                    let b = [
                        cell[0] + s[0],
                        cell[1] + s[1],
                        cell[2] + s[2],
                        cell[0] + s[3],
                        cell[1] + s[4],
                        cell[2] + s[5],
                    ];
                    if ranges_overlap(min[0], max[0], b[0], b[3])
                        && ranges_overlap(min[1], max[1], b[1], b[4])
                        && ranges_overlap(min[2], max[2], b[2], b[5])
                    {
                        boxes.push(b);
                    }
                }
            }
        }
    }
    boxes
}

pub fn block_cell_intersects_player(player: &Player, cell: [i32; 3]) -> bool {
    let (min, max) = aabb_bounds(player.pos, player.current_height());
    let cell_min = [cell[0] as f32, cell[1] as f32, cell[2] as f32];
    let cell_max = [cell_min[0] + 1.0, cell_min[1] + 1.0, cell_min[2] + 1.0];
    ranges_overlap(min[0], max[0], cell_min[0], cell_max[0])
        && ranges_overlap(min[1], max[1], cell_min[1], cell_max[1])
        && ranges_overlap(min[2], max[2], cell_min[2], cell_max[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use crate::world::DEFAULT_SEED;
    use std::f32::consts::FRAC_PI_2;

    const DT: f32 = 1.0 / 60.0;

    fn empty_world() -> World {
        let mut w = World::new(DEFAULT_SEED);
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

    /// Floor of stone at y = 10, so its walkable top is y = 11.
    fn floor_world() -> World {
        let mut w = empty_world();
        for x in 0..16 {
            for z in 0..16 {
                assert!(w.set_block(x, 10, z, Block::Stone));
            }
        }
        w
    }

    fn pool_world() -> World {
        let mut w = floor_world();
        for x in 0..16 {
            for z in 0..16 {
                for y in 11..21 {
                    assert!(w.set_block(x, y, z, Block::Water));
                }
            }
        }
        w
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// Frame-time stepping (exercises the accumulator).
    fn step(p: &mut Player, w: &World, input: &InputState, n: usize) {
        for _ in 0..n {
            let _ = p.update(w, input, DT);
        }
    }

    /// Exactly one physics tick per call.
    fn step_ticks(p: &mut Player, w: &World, input: &InputState, n: usize) {
        for _ in 0..n {
            let _ = p.update(w, input, TICK);
        }
    }

    fn tick_once(p: &mut Player, w: &World, input: &InputState) -> PlayerEvents {
        p.update(w, input, TICK)
    }

    fn settle(p: &mut Player, w: &World) {
        step(p, w, &InputState::default(), 180);
        assert!(p.on_ground, "player should settle on the floor");
    }

    /// Settle into steady state under `input`, then return the horizontal
    /// speed in m/s measured over the next 10 ticks (0.5 s).
    fn steady_horizontal_speed(p: &mut Player, w: &World, input: &InputState) -> f32 {
        step_ticks(p, w, input, 40);
        let start = p.pos;
        step_ticks(p, w, input, 10);
        2.0 * (p.pos[0] - start[0]).hypot(p.pos[2] - start[2])
    }

    #[test]
    fn new_defaults_eye_look_and_dimensions() {
        let p = Player::new([1.0, 2.0, 3.0]);
        assert_eq!(p.pos, [1.0, 2.0, 3.0]);
        assert_eq!(p.vel, [0.0, 0.0, 0.0]);
        assert_eq!(p.yaw, 0.0);
        assert_eq!(p.pitch, 0.0);
        assert!(!p.on_ground);
        assert!(!p.flying);
        assert!(!p.sprinting);
        assert!(approx(Player::half_width(), 0.3));
        assert!(approx(Player::height(), 1.8));
        assert_eq!(p.eye_pos(), [1.0, 2.0 + 1.62, 3.0]);
        assert!(approx(p.tick_fraction(), 0.0));

        // yaw 0 = +Z, pitch 0 = horizontal.
        let d = p.look_dir();
        assert!(approx(d[0], 0.0) && approx(d[1], 0.0) && approx(d[2], 1.0), "{d:?}");
        let mut p2 = Player::new([0.0, 0.0, 0.0]);
        p2.yaw = FRAC_PI_2;
        let d = p2.look_dir();
        assert!(approx(d[0], 1.0) && approx(d[1], 0.0) && approx(d[2], 0.0), "{d:?}");
        p2.yaw = 0.0;
        p2.pitch = FRAC_PI_2;
        let d = p2.look_dir();
        assert!(approx(d[0], 0.0) && approx(d[1], 1.0) && approx(d[2], 0.0), "{d:?}");

        let input = InputState::default();
        assert!(!input.forward && !input.back && !input.left);
        assert!(!input.right && !input.jump && !input.down && !input.sprint && !input.sneak);
    }

    #[test]
    fn falling_lands_on_floor_top_and_on_ground() {
        let w = floor_world();
        let mut p = Player::new([8.5, 15.0, 8.5]);
        step(&mut p, &w, &InputState::default(), 180);
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
        assert!(p.on_ground);
        // Grounded ticks end with gravity's residual delta, not zero:
        // the downward move was clamped, then gravity re-applied.
        assert!(
            approx(p.vel[1], -GRAVITY_PER_TICK * VERTICAL_DRAG * TICKS_PER_SECOND),
            "vel.y = {}",
            p.vel[1]
        );
    }

    #[test]
    fn jump_leaves_ground_and_returns() {
        let w = floor_world();
        let mut p = Player::new([8.5, 12.0, 8.5]);
        settle(&mut p, &w);
        assert!(approx(p.pos[1], 11.0));

        let jump = InputState {
            jump: true,
            ..Default::default()
        };
        let _ = p.update(&w, &jump, TICK);
        assert!(!p.on_ground);
        assert!(p.pos[1] > 11.0, "pos.y = {}", p.pos[1]);
        // The jump tick moves the full 0.42, then gravity and drag apply.
        let expected = (JUMP_VELOCITY - GRAVITY_PER_TICK) * VERTICAL_DRAG * TICKS_PER_SECOND;
        assert!(approx(p.vel[1], expected), "vel.y = {}", p.vel[1]);

        let mut peak = p.pos[1];
        for _ in 0..120 {
            let _ = p.update(&w, &InputState::default(), DT);
            peak = peak.max(p.pos[1]);
        }
        assert!(peak > 12.0, "peak = {peak}");
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
        assert!(p.on_ground);
    }

    #[test]
    fn falling_without_blocks_approaches_drag_terminal_velocity() {
        let w = empty_world();
        let mut p = Player::new([8.5, 50.0, 8.5]);
        let start_y = p.pos[1];
        step_ticks(&mut p, &w, &InputState::default(), 200);
        assert!(p.pos[1] < start_y);
        // Drag caps the fall at gravity * drag / (1 - drag) = 3.92 blocks/tick
        // = 78.4 blocks/s; after 200 ticks it is still approaching that cap.
        let terminal =
            -(GRAVITY_PER_TICK * VERTICAL_DRAG / (1.0 - VERTICAL_DRAG)) * TICKS_PER_SECOND;
        assert!(p.vel[1] > terminal - 0.01, "vel.y = {} terminal = {terminal}", p.vel[1]);
        assert!(p.vel[1] < terminal + 2.0, "vel.y = {}", p.vel[1]);
    }

    #[test]
    fn flying_jump_rises_and_down_descends_without_gravity() {
        let w = empty_world();
        let mut p = Player::new([8.5, 20.0, 8.5]);
        p.flying = true;

        let jump = InputState {
            jump: true,
            ..Default::default()
        };
        step(&mut p, &w, &jump, 30);
        // Vanilla steady fly speed 0.05*0.98/(1-0.91)*20 = 10.889 m/s.
        assert!(approx(p.vel[1], FLY_SPEED), "vel.y = {}", p.vel[1]);
        assert!(approx(p.pos[1], 20.0 + FLY_SPEED * 0.5), "pos.y = {}", p.pos[1]);

        // Released: no gravity in flight, so it hovers.
        step(&mut p, &w, &InputState::default(), 30);
        assert!(approx(p.vel[1], 0.0), "vel.y = {}", p.vel[1]);
        assert!(approx(p.pos[1], 20.0 + FLY_SPEED * 0.5), "pos.y = {}", p.pos[1]);

        let down = InputState {
            down: true,
            ..Default::default()
        };
        step(&mut p, &w, &down, 30);
        assert!(approx(p.vel[1], -FLY_SPEED), "vel.y = {}", p.vel[1]);
        assert!(approx(p.pos[1], 20.0), "pos.y = {}", p.pos[1]);
    }

    #[test]
    fn block_cell_intersects_player_feet_and_above_head() {
        // Feet at y = 10 exactly: feet cell is y=10, head top is 11.8,
        // so the cell above the head is y=12.
        let p = Player::new([8.5, 10.0, 8.5]);
        assert!(block_cell_intersects_player(&p, [8, 10, 8]));
        assert!(!block_cell_intersects_player(&p, [8, 12, 8]));
        // The supporting cell directly below only touches the feet plane.
        assert!(!block_cell_intersects_player(&p, [8, 9, 8]));
    }

    #[test]
    fn bob_pose_matches_jar_bob_view_terms() {
        let mut p = Player::new([0.0, 0.0, 0.0]);
        p.walk_dist = 1.0;
        p.walk_dist_old = 1.0;
        p.bob = 0.1;
        p.bob_old = 0.1;
        let (tx, ty, roll, pitch) = p.bob_pose(0.0);
        let a = -(1.0f64) * std::f64::consts::PI;
        let s = a.sin() as f32;
        let c = a.cos() as f32;
        assert!((tx - s * 0.1 * 0.5 * BOB_SCALE).abs() < 1e-6, "tx {tx}");
        assert!((ty - (-c.abs() * 0.1) * BOB_SCALE).abs() < 1e-6, "ty {ty}");
        // Roll uses the sin term (Z), pitch the |cos(a-0.2)| term (X).
        assert!((roll - s * 0.1 * 3.0 * BOB_SCALE).abs() < 1e-6, "roll {roll}");
        let want_pitch = ((a - 0.2).cos().abs() as f32) * 0.1 * 5.0 * BOB_SCALE;
        assert!((pitch - want_pitch).abs() < 1e-6, "pitch {pitch}");
    }

    #[test]
    fn cell_collision_reads_generated_shapes() {
        let mut w = empty_world();
        let find = |name: &str| {
            let canonical = format!("minecraft:{name}");
            (256..crate::block::BLOCK_COUNT)
                .map(Block::from_id)
                .find(|b| b.canonical_name() == canonical)
                .unwrap_or_else(|| panic!("generated block {name} not found"))
        };
        let slab = find("acacia_slab");
        assert!(w.set_block_state(2, 10, 2, slab, 0));
        assert!(cell_has_collision(&w, [2, 10, 2]), "slab collides");
        let torch = find("torch");
        assert!(w.set_block_state(3, 10, 2, torch, 0));
        assert!(!cell_has_collision(&w, [3, 10, 2]), "torch has no collision");
        assert!(!cell_has_collision(&w, [4, 10, 2]), "air");
    }

    #[test]
    fn wall_ahead_blocks_horizontal_axis() {
        let mut w = floor_world();
        for z in 0..16 {
            for y in 11..13 {
                assert!(w.set_block(10, y, z, Block::Stone));
            }
        }
        let mut p = Player::new([8.5, 11.0, 8.5]);
        settle(&mut p, &w);
        p.yaw = FRAC_PI_2; // forward = +X
        let fwd = InputState {
            forward: true,
            ..Default::default()
        };
        step(&mut p, &w, &fwd, 120);
        // Wall face is x = 10; player half-width stops the centre at 9.7.
        assert!(approx(p.pos[0], 9.7), "pos.x = {}", p.pos[0]);
        assert!(approx(p.vel[0], 0.0), "vel.x = {}", p.vel[0]);
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
        assert!(p.on_ground);
    }

    #[test]
    fn forward_and_right_match_yaw_basis() {
        let w = floor_world();
        // yaw 0: forward = +Z. Steady state stores the post-drag delta.
        let mut p = Player::new([8.5, 11.0, 1.5]);
        let fwd = InputState {
            forward: true,
            ..Default::default()
        };
        step_ticks(&mut p, &w, &fwd, 40);
        assert!(
            approx(p.vel[2], WALK_SPEED_PER_TICK * GROUND_FRICTION * TICKS_PER_SECOND),
            "vel.z = {}",
            p.vel[2]
        );
        assert!(approx(p.vel[0], 0.0), "vel.x = {}", p.vel[0]);

        // yaw 0: right = [-cos(yaw), 0, sin(yaw)] = -X.
        let mut p = Player::new([8.5, 11.0, 1.5]);
        let right = InputState {
            right: true,
            ..Default::default()
        };
        step_ticks(&mut p, &w, &right, 40);
        assert!(
            approx(p.vel[0], -WALK_SPEED_PER_TICK * GROUND_FRICTION * TICKS_PER_SECOND),
            "vel.x = {}",
            p.vel[0]
        );
    }

    #[test]
    fn fixed_tick_walk_speed_matches_minecraft_4_317() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 0.5]);
        settle(&mut p, &w);
        let input = InputState {
            forward: true,
            ..Default::default()
        };
        let speed = steady_horizontal_speed(&mut p, &w, &input);
        assert!((speed - 4.317).abs() <= 0.02, "walk speed = {speed}");
    }

    #[test]
    fn fixed_tick_sprint_speed_matches_minecraft_5_612() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 0.5]);
        settle(&mut p, &w);
        let input = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        let speed = steady_horizontal_speed(&mut p, &w, &input);
        assert!((speed - 5.612).abs() <= 0.02, "sprint speed = {speed}");
    }

    #[test]
    fn jump_apex_is_about_1_25_blocks() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 8.5]);
        settle(&mut p, &w);
        let ground = p.pos[1];
        let jump = InputState {
            jump: true,
            ..Default::default()
        };
        let _ = p.update(&w, &jump, TICK);
        let mut peak = p.pos[1];
        for _ in 0..100 {
            let _ = p.update(&w, &InputState::default(), TICK);
            peak = peak.max(p.pos[1]);
            if p.on_ground {
                break;
            }
        }
        // Vanilla apex: 0.42 impulse, 0.08 gravity, 0.98 drag -> 1.2522.
        assert!((peak - ground - 1.2522).abs() <= 0.01, "apex = {}", peak - ground);
        assert!(p.on_ground);
        assert!(approx(p.pos[1], ground));
    }

    #[test]
    fn fixed_tick_is_deterministic_across_call_patterns() {
        let w = floor_world();
        let input = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        // 0.2 s in one call...
        let mut one = Player::new([8.5, 11.0, 1.5]);
        let _ = one.update(&w, &input, 0.2);
        // ...vs 0.2 s split into ten 60 Hz-ish frames.
        let mut many = Player::new([8.5, 11.0, 1.5]);
        for _ in 0..10 {
            let _ = many.update(&w, &input, 0.02);
        }
        for axis in 0..3 {
            assert!(
                (one.pos[axis] - many.pos[axis]).abs() <= 1e-3,
                "axis {axis}: one = {} many = {}",
                one.pos[axis],
                many.pos[axis]
            );
        }
        assert!((one.vel[2] - many.vel[2]).abs() <= 1e-3);
    }

    #[test]
    fn accumulator_runs_one_tick_per_twentieth_of_a_second() {
        let w = empty_world();
        let mut p = Player::new([8.5, 30.0, 8.5]);
        // Three 60 Hz frames add up to exactly one 20 Hz tick.
        for _ in 0..3 {
            let _ = p.update(&w, &InputState::default(), DT);
        }
        let mut q = Player::new([8.5, 30.0, 8.5]);
        let _ = q.update(&w, &InputState::default(), TICK);
        assert!((p.pos[1] - q.pos[1]).abs() <= 1e-3, "p = {} q = {}", p.pos[1], q.pos[1]);
        assert!((p.vel[1] - q.vel[1]).abs() <= 1e-3);
    }

    #[test]
    fn frame_dt_is_clamped_to_five_ticks() {
        let w = empty_world();
        let mut a = Player::new([8.5, 30.0, 8.5]);
        let mut b = Player::new([8.5, 30.0, 8.5]);
        let _ = a.update(&w, &InputState::default(), MAX_FRAME_DT);
        let _ = b.update(&w, &InputState::default(), 10.0); // clamped
        assert!(approx(a.pos[1], b.pos[1]));
        assert!(approx(a.vel[1], b.vel[1]));
        // Five ticks of vanilla fall from rest.
        let terminal = GRAVITY_PER_TICK * VERTICAL_DRAG / (1.0 - VERTICAL_DRAG);
        let expected_v = -terminal * (1.0 - VERTICAL_DRAG.powi(5));
        assert!(approx(b.vel[1], expected_v * TICKS_PER_SECOND), "vel.y = {}", b.vel[1]);
    }

    #[test]
    fn water_swim_up_and_reduced_gravity() {
        let w = pool_world();
        let mut p = Player::new([8.5, 12.5, 8.5]);
        let jump = InputState {
            jump: true,
            ..Default::default()
        };
        // Vanilla swim-up: +0.04 thrust before the move, then vertical
        // drag 0.8 and gravity/16 (0.005) after it. Stored-velocity
        // fixed point: v = (v + 0.04) * 0.8 - 0.005 => v = 0.135/tick.
        step_ticks(&mut p, &w, &jump, 30);
        let up_terminal =
            (WATER_UP_ACCEL * WATER_DRAG - WATER_GRAVITY) / (1.0 - WATER_DRAG);
        assert!(
            (p.vel[1] - up_terminal * TICKS_PER_SECOND).abs() < 0.01,
            "vel.y = {} terminal = {}",
            p.vel[1],
            up_terminal * TICKS_PER_SECOND
        );
        assert!(p.pos[1] > 13.5 && p.pos[1] < 20.0, "pos.y = {}", p.pos[1]);
        let risen = p.pos[1];

        // Released in water: drag 0.8 minus gravity/16 sinks at the
        // vanilla terminal: stored v = 0.8v - 0.005 => v = -0.025/tick
        // = -0.5 m/s.
        step_ticks(&mut p, &w, &InputState::default(), 60);
        let sink_terminal = -WATER_GRAVITY / (1.0 - WATER_DRAG);
        assert!(
            (p.vel[1] - sink_terminal * TICKS_PER_SECOND).abs() < 0.05,
            "vel.y = {} sink = {}",
            p.vel[1],
            sink_terminal * TICKS_PER_SECOND
        );
        assert!(p.pos[1] < risen, "pos.y = {} risen = {risen}", p.pos[1]);
    }

    #[test]
    fn sprint_forward_one_second_ramps_up_and_reports_real_distance() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 0.5]);
        settle(&mut p, &w);
        let start_z = p.pos[2];
        let input = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        let mut sprinted = 0.0;
        for _ in 0..60 {
            let events = p.update(&w, &input, DT);
            sprinted += events.sprinted_distance;
        }
        // At 20 Hz the flag only changes on ticks, so it holds by the end.
        assert!(p.sprinting);
        // One second from rest: ramp-up, so a bit under the 5.612 m/s
        // steady state (steady state itself is asserted in its own test).
        let displacement = p.pos[2] - start_z;
        assert!(
            (5.0..=5.62).contains(&displacement),
            "displacement = {displacement}"
        );
        assert!(
            (sprinted - displacement).abs() <= 0.05,
            "sprinted = {sprinted} displacement = {displacement}"
        );
    }

    #[test]
    fn sprint_without_forward_moves_at_walk_speed_and_is_not_sprinting() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 8.5]);
        settle(&mut p, &w);
        let start_x = p.pos[0];
        // Right only (yaw 0 => -X): sprint input alone must not engage.
        let input = InputState {
            right: true,
            sprint: true,
            ..Default::default()
        };
        for _ in 0..60 {
            let events = p.update(&w, &input, DT);
            assert!(!p.sprinting);
            assert!(approx(events.sprinted_distance, 0.0));
        }
        let displacement = start_x - p.pos[0];
        assert!(
            (displacement - 4.3).abs() <= 0.3,
            "displacement = {displacement}"
        );
        assert!(
            approx(p.vel[0], -WALK_SPEED_PER_TICK * GROUND_FRICTION * TICKS_PER_SECOND),
            "vel.x = {}",
            p.vel[0]
        );

        // Forward+back with sprint also cannot engage sprinting.
        let both = InputState {
            forward: true,
            back: true,
            sprint: true,
            ..Default::default()
        };
        let _ = p.update(&w, &both, DT);
        assert!(!p.sprinting);

        // Flying also cannot engage (ground) sprinting, but sprint-fly
        // doubles the horizontal fly speed (vanilla getFlyingSpeed x2).
        let mut flyer = Player::new([8.5, 30.0, 8.5]);
        flyer.flying = true;
        let fly_input = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        tick_once(&mut flyer, &w, &fly_input);
        assert!(!flyer.sprinting);
        assert!(approx(flyer.vel[2], FLY_SPEED * 2.0), "vel.z = {}", flyer.vel[2]);
    }

    #[test]
    fn sprint_into_wall_cancels_sprinting_and_distance_after_is_zero() {
        let mut w = floor_world();
        for z in 0..16 {
            for y in 11..13 {
                assert!(w.set_block(10, y, z, Block::Stone));
            }
        }
        let mut p = Player::new([8.5, 11.0, 8.5]);
        settle(&mut p, &w);
        p.yaw = FRAC_PI_2; // forward = +X, wall face at x = 10
        let input = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        let mut hit_wall = false;
        for _ in 0..120 {
            let _ = p.update(&w, &input, DT);
            if approx(p.pos[0], 9.7) {
                hit_wall = true;
                break;
            }
        }
        assert!(hit_wall, "player never reached the wall, pos = {:?}", p.pos);
        assert!(!p.sprinting, "collision must cancel sprinting");
        assert!(approx(p.pos[0], 9.7), "pos.x = {}", p.pos[0]);

        let mut distance_after = 0.0;
        for _ in 0..30 {
            let events = p.update(&w, &input, DT);
            distance_after += events.sprinted_distance;
            assert!(!p.sprinting);
        }
        assert!(
            distance_after.abs() <= 0.05,
            "distance after wall = {distance_after}"
        );
        assert!(approx(p.pos[0], 9.7), "pos.x = {}", p.pos[0]);
    }

    #[test]
    fn falling_about_eight_blocks_reports_landed_fall_distance() {
        let w = floor_world();
        // Floor top is y = 11, so spawning at y = 19 is an 8-block fall.
        let mut p = Player::new([8.5, 19.0, 8.5]);
        let mut landed = 0.0;
        for _ in 0..300 {
            let events = p.update(&w, &InputState::default(), DT);
            if events.landed_fall_distance > 0.0 {
                landed = events.landed_fall_distance;
                break;
            }
        }
        assert!(
            (7.0..=9.0).contains(&landed),
            "landed_fall_distance = {landed}"
        );
        assert!(p.on_ground);
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
    }

    #[test]
    fn teleport_reanchors_fall_peak_so_landing_reports_no_fall() {
        // Regression (beta.6.19 instant death on Java join): a player
        // created at a high spawn, teleported to low ground, must not
        // report the spawn->teleport height drop as fall damage.
        let w = floor_world();
        let mut p = Player::new([8.5, 150.0, 8.5]);
        p.teleport([8.5, 11.0, 8.5], 0.0, 0.0);
        let mut max_landed = 0.0f32;
        for _ in 0..120 {
            let events = p.update(&w, &InputState::default(), DT);
            max_landed = max_landed.max(events.landed_fall_distance);
        }
        assert!(p.on_ground, "player should be grounded on the floor");
        assert!(
            approx(max_landed, 0.0),
            "teleport must not report fall damage, got {max_landed}"
        );
    }

    #[test]
    fn falling_into_water_reports_no_landed_fall_distance() {
        let w = pool_world();
        // Vanilla sink terminal is only 0.5 m/s, so start closer to
        // the floor (4 blocks) and give the loop more simulated time.
        let mut p = Player::new([8.5, 15.0, 8.5]);
        let mut max_landed = 0.0f32;
        for _ in 0..2000 {
            let events = p.update(&w, &InputState::default(), DT);
            max_landed = max_landed.max(events.landed_fall_distance);
            if p.on_ground && approx(p.pos[1], 11.0) {
                break;
            }
        }
        assert!(p.on_ground, "player should sink to the floor under water");
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
        assert!(
            approx(max_landed, 0.0),
            "max landed_fall_distance = {max_landed}"
        );
    }

    #[test]
    fn enabling_fly_mid_fall_resets_peak_so_old_fall_is_not_reported() {
        let w = floor_world();
        let mut p = Player::new([8.5, 19.0, 8.5]);
        step(&mut p, &w, &InputState::default(), 30);
        assert!(!p.on_ground);
        assert!(
            p.pos[1] < 16.5 && p.pos[1] > 14.0,
            "mid-fall pos.y = {}",
            p.pos[1]
        );

        p.flying = true;
        step(&mut p, &w, &InputState::default(), 30);
        assert!(approx(p.vel[1], 0.0), "vel.y = {}", p.vel[1]);
        let fly_y = p.pos[1];

        p.flying = false;
        let mut landed = 0.0;
        for _ in 0..300 {
            let events = p.update(&w, &InputState::default(), DT);
            if events.landed_fall_distance > 0.0 {
                landed = events.landed_fall_distance;
                break;
            }
        }
        // Only the fall after flight was switched off may be reported
        // (~fly_y - 11), never the original 8-block fall from y = 19.
        assert!(landed > 0.0, "expected a post-flight fall, got {landed}");
        assert!(
            landed < 7.0,
            "old fall leaked through: landed = {landed} fly_y = {fly_y}"
        );
        assert!(
            landed <= (fly_y - 11.0) + 0.3,
            "landed = {landed} fly_y = {fly_y}"
        );
        assert!(p.on_ground);
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
    }

    #[test]
    fn jump_reports_jumped_and_sprint_jump_reports_sprint_jumped() {
        let w = floor_world();
        let expected = (JUMP_VELOCITY - GRAVITY_PER_TICK) * VERTICAL_DRAG * TICKS_PER_SECOND;

        let mut p = Player::new([8.5, 11.0, 8.5]);
        settle(&mut p, &w);
        let jump = InputState {
            jump: true,
            ..Default::default()
        };
        let events = tick_once(&mut p, &w, &jump);
        assert!(events.jumped);
        assert!(!events.sprint_jumped);
        assert!(!p.sprinting);
        assert!(approx(p.vel[1], expected), "vel.y = {}", p.vel[1]);

        let mut p = Player::new([8.5, 11.0, 8.5]);
        settle(&mut p, &w);
        let sprint_jump = InputState {
            forward: true,
            sprint: true,
            jump: true,
            ..Default::default()
        };
        let events = tick_once(&mut p, &w, &sprint_jump);
        assert!(events.jumped);
        assert!(events.sprint_jumped);
        assert!(p.sprinting);
        assert!(approx(p.vel[1], expected), "vel.y = {}", p.vel[1]);
    }

    #[test]
    fn sprint_jump_adds_vanilla_0_2_boost() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 0.5]);
        settle(&mut p, &w);
        let sprint = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        step_ticks(&mut p, &w, &sprint, 40); // steady sprint
        let z0 = p.pos[2];
        let sprint_jump = InputState {
            forward: true,
            sprint: true,
            jump: true,
            ..Default::default()
        };
        let events = tick_once(&mut p, &w, &sprint_jump);
        assert!(events.sprint_jumped);
        let jump_delta = p.pos[2] - z0;
        assert!(
            approx(jump_delta, SPRINT_SPEED_PER_TICK + SPRINT_JUMP_BOOST),
            "jump delta = {jump_delta}"
        );
    }

    #[test]
    fn swimming_reports_3d_swam_distance() {
        let w = pool_world();
        let mut p = Player::new([8.5, 12.5, 8.5]);
        let input = InputState {
            forward: true,
            jump: true,
            ..Default::default()
        };
        let start = p.pos;
        let mut swam = 0.0;
        for _ in 0..30 {
            let events = p.update(&w, &input, DT);
            swam += events.swam_distance;
        }
        // In water both axes share the same acceleration and drag, so the
        // path is a straight diagonal and its length equals net displacement.
        let net = (p.pos[0] - start[0])
            .hypot(p.pos[1] - start[1])
            .hypot(p.pos[2] - start[2]);
        assert!(net > 0.5, "net = {net}");
        assert!((swam - net).abs() <= 0.01, "swam = {swam} net = {net}");
    }

    #[test]
    fn sneaking_lowers_height_eye_and_moves_at_1_295_without_sprinting() {
        let w = floor_world();
        let mut p = Player::new([8.5, 11.0, 0.5]);
        settle(&mut p, &w);
        assert!(approx(p.current_height(), 1.8));
        assert!(approx(p.eye_pos()[1], p.pos[1] + 1.62));
        // Sprint held too: sneaking must win (input scaled by the 0.3
        // sneaking-speed attribute: walk 4.317 * 0.3 = 1.295 m/s).
        let input = InputState {
            forward: true,
            sneak: true,
            sprint: true,
            ..Default::default()
        };
        let speed = steady_horizontal_speed(&mut p, &w, &input);
        assert!(p.sneaking);
        assert!(!p.sprinting);
        assert!((speed - 1.2951).abs() <= 0.02, "sneak speed = {speed}");
        assert!(approx(p.current_height(), 1.5), "height = {}", p.current_height());
        assert!(approx(Player::height(), 1.8));
        assert!(approx(p.eye_pos()[1], p.pos[1] + 1.27), "eye = {:?}", p.eye_pos());

        // The flag alone (before any update) drives height/eye/AABB.
        let mut q = Player::new([8.5, 10.0, 8.5]);
        q.sneaking = true;
        assert!(approx(q.current_height(), 1.5));
        assert!(approx(q.eye_pos()[1], 11.27), "eye = {:?}", q.eye_pos());
        assert!(block_cell_intersects_player(&q, [8, 11, 8]));
        assert!(!block_cell_intersects_player(&q, [8, 12, 8]));
    }

    #[test]
    fn sneaking_on_ground_stops_at_edge_while_standing_walks_off() {
        // Floor only for x < 8 (stone at y = 10); the cliff face is x = 8.
        let mut w = empty_world();
        for x in 0..8 {
            for z in 0..16 {
                assert!(w.set_block(x, 10, z, Block::Stone));
            }
        }

        let mut p = Player::new([7.5, 11.0, 8.5]);
        settle(&mut p, &w);
        p.yaw = FRAC_PI_2; // forward = +X, toward the edge
        let sneak = InputState {
            forward: true,
            sneak: true,
            ..Default::default()
        };
        step(&mut p, &w, &sneak, 120);
        assert!(p.sneaking);
        assert!(p.pos[0] < 8.0, "sneaking player crossed the edge: {:?}", p.pos);
        assert!(approx(p.pos[1], 11.0), "pos.y = {}", p.pos[1]);
        assert!(p.on_ground);

        // Same start, standing: walks off and falls.
        let mut q = Player::new([7.5, 11.0, 8.5]);
        settle(&mut q, &w);
        q.yaw = FRAC_PI_2;
        let fwd = InputState {
            forward: true,
            ..Default::default()
        };
        step(&mut q, &w, &fwd, 120);
        assert!(!q.sneaking);
        assert!(q.pos[0] > 8.0, "standing player never crossed: {:?}", q.pos);
        assert!(q.pos[1] < 10.5, "standing player should fall off the edge, y = {}", q.pos[1]);
    }

    #[test]
    fn sneak_is_ignored_while_flying_and_down_still_descends() {
        let w = empty_world();
        let mut p = Player::new([8.5, 20.0, 8.5]);
        p.flying = true;
        let input = InputState {
            forward: true,
            sneak: true,
            down: true,
            sprint: true,
            ..Default::default()
        };
        tick_once(&mut p, &w, &input);
        assert!(!p.sneaking);
        assert!(approx(p.current_height(), 1.8));
        assert!(approx(p.eye_pos()[1], p.pos[1] + 1.62), "eye = {:?}", p.eye_pos());
        // Fly speed + Shift descend; sneak does not lower the player,
        // sprint doubles horizontal fly speed (vertical stays base).
        assert!(approx(p.vel[1], -FLY_SPEED), "vel.y = {}", p.vel[1]);
        assert!(approx(p.vel[2], FLY_SPEED * 2.0), "vel.z = {}", p.vel[2]);
        assert!(!p.sprinting);
    }

    fn floor_world_with(block: Block) -> World {
        let mut w = empty_world();
        for x in 0..16 {
            for z in 0..16 {
                assert!(w.set_block(x, 10, z, block));
            }
        }
        w
    }

    #[test]
    fn ice_slipperiness_and_ground_accel_match_vanilla() {
        // Ice slipperiness 0.98 (`dzs` ICE friction 0.98): ground accel
        // = 0.1*0.216/0.98^3*0.98, friction 0.98*0.91 = 0.8918, steady
        // walk = accel/(1-friction) = 0.2078 blocks/tick = 4.157 m/s.
        // NOTE: Block::Ice is currently missing from Block::is_solid in
        // block.rs, so a full ice-floor integration test would fall
        // through the ice; this asserts the physics-side mapping and
        // formula until that collision bug is fixed by its owner.
        assert_eq!(slipperiness_of(Block::Ice), ICE_SLIPPERINESS);
        assert_eq!(slipperiness_of(Block::Stone), DEFAULT_SLIPPERINESS);
        assert_eq!(speed_factor_of(Block::SoulSand), SOUL_SAND_SPEED_FACTOR);
        assert_eq!(speed_factor_of(Block::Ice), 1.0);
        let accel = ground_accel(WALK_ATTR_SPEED, ICE_SLIPPERINESS);
        let steady = accel / (1.0 - ICE_SLIPPERINESS * AIR_FRICTION) * TICKS_PER_SECOND;
        assert!((steady - 4.157).abs() <= 0.01, "ice steady walk = {steady}");
    }

    #[test]
    fn soul_sand_floor_applies_speed_factor_0_4() {
        // Soul sand slipperiness stays 0.6, speed factor 0.4 applied
        // after the move: steady walk = 0.098/(1 - 0.4*0.546)
        // = 0.1254 blocks/tick = 2.508 m/s.
        let w = floor_world_with(Block::SoulSand);
        let mut p = Player::new([8.5, 11.0, 0.5]);
        settle(&mut p, &w);
        let input = InputState {
            forward: true,
            ..Default::default()
        };
        let speed = steady_horizontal_speed(&mut p, &w, &input);
        assert!((speed - 2.508).abs() <= 0.05, "soul sand walk speed = {speed}");
    }

    #[test]
    fn sprint_air_accel_is_stronger_than_walk_air_accel() {
        // Airborne acceleration: walk 0.02*0.98, sprint 0.026*0.98
        // (Player.getFlyingSpeed). One tick from rest in empty air:
        // displacement equals the acceleration added before the move.
        let w = empty_world();
        let mut walk = Player::new([8.5, 30.0, 8.5]);
        let walk_input = InputState {
            forward: true,
            ..Default::default()
        };
        let _ = tick_once(&mut walk, &w, &walk_input);
        assert!(
            approx(walk.pos[2] - 8.5, AIR_ACCEL),
            "walk air delta = {}",
            walk.pos[2] - 8.5
        );

        let mut sprint = Player::new([8.5, 30.0, 8.5]);
        let sprint_input = InputState {
            forward: true,
            sprint: true,
            ..Default::default()
        };
        let _ = tick_once(&mut sprint, &w, &sprint_input);
        assert!(
            approx(sprint.pos[2] - 8.5, SPRINT_AIR_ACCEL),
            "sprint air delta = {}",
            sprint.pos[2] - 8.5
        );
    }

    #[test]
    fn drowning_damage_after_air_runs_out_and_refills_out_of_water() {
        let w = pool_world();
        let mut p = Player::new([8.5, 12.5, 8.5]);
        // Eye under water: air 300 -> -20 over 320 ticks, then one
        // damage point and air resets to 0 (vanilla cycle).
        let mut total = 0.0f32;
        for _ in 0..319 {
            total += tick_once(&mut p, &w, &InputState::default()).drowning_damage;
        }
        assert_eq!(total, 0.0);
        assert_eq!(p.air_supply, -19);
        total += tick_once(&mut p, &w, &InputState::default()).drowning_damage;
        assert_eq!(total, 1.0);
        assert_eq!(p.air_supply, 0);

        // Out of water air refills +4/tick up to 300.
        let dry = empty_world();
        let mut q = Player::new([8.5, 30.0, 8.5]);
        q.air_supply = 0;
        let _ = tick_once(&mut q, &dry, &InputState::default());
        assert_eq!(q.air_supply, AIR_REFILL_PER_TICK);
    }
}
