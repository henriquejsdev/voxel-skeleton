//! Estatísticas de sobrevivência: vida, fome, saturação e exaustão.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

impl Default for Difficulty {
    fn default() -> Self {
        Difficulty::Normal
    }
}

impl Difficulty {
    pub fn starve_floor(&self) -> f32 {
        match self {
            Difficulty::Peaceful => 20.0,
            Difficulty::Easy => 10.0,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Survival {
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub regen_timer: f32,
    pub starve_timer: f32,
    pub difficulty: Difficulty,
    /// Seconds of post-hit invulnerability left (vanilla
    /// `invulnerableTime` 20 ticks = 1.0 s; the excess-damage-only
    /// window is while more than 10 ticks = 0.5 s remain).
    pub invulnerable_time: f32,
    /// Damage amount of the last hit that landed (vanilla `lastHurt`).
    pub last_hurt: f32,
}

impl Survival {
    pub fn new() -> Self {
        Self {
            health: 20.0,
            food: 20,
            saturation: 5.0,
            exhaustion: 0.0,
            regen_timer: 0.0,
            starve_timer: 0.0,
            difficulty: Difficulty::Normal,
            invulnerable_time: 0.0,
            last_hurt: 0.0,
        }
    }

    pub fn set_difficulty(&mut self, d: Difficulty) {
        // Vanilla has no instant refill on switching to Peaceful: the
        // per-tick peaceful refill (ServerPlayer.tickPeaceful) tops
        // food/saturation/health up gradually instead.
        self.difficulty = d;
    }

    pub fn can_sprint(&self) -> bool {
        self.food > 6
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }

    pub fn add_exhaustion(&mut self, amount: f32) {
        if amount > 0.0 {
            // Vanilla FoodData.addExhaustion caps the pool at 40.0 and
            // FoodData.tick drains one saturation/food point per tick
            // while exhaustion is *strictly* greater than 4.0 (dhe
            // lines 38-44). Drain timing here is same-call rather than
            // next-tick (documented simplification); the cap and the
            // strict inequality are exact.
            self.exhaustion = (self.exhaustion + amount).min(40.0);
            while self.exhaustion > 4.0 {
                self.exhaustion -= 4.0;
                if self.saturation > 0.0 {
                    self.saturation = (self.saturation - 1.0).max(0.0);
                } else {
                    self.food = (self.food - 1).max(0);
                }
            }
        }
        self.saturation = self.saturation.min(self.food as f32);
    }

    /// Legacy mob-style hit: damage type with exhaustion 0.1 that
    /// scales with difficulty (mob_attack/mob_projectile in
    /// data/minecraft/damage_type/*.json: exhaustion 0.1,
    /// scaling when_caused_by_living_non_player).
    pub fn damage(&mut self, amount: f32) -> bool {
        self.damage_typed(amount, 0.1, true)
    }

    /// Vanilla hurt pipeline (Player.hurtServer + LivingEntity.hurtServer):
    /// difficulty scaling for scalable types (Peaceful -> 0, Easy ->
    /// min(amount/2 + 1, amount), Hard -> amount * 3/2), then the
    /// invulnerability window: while more than 10 ticks (0.5 s) of the
    /// 20-tick invulnerability remain, a hit at or below the last hit's
    /// amount is ignored and a stronger hit only deals the excess
    /// (without refreshing the timer). Exhaustion is charged only when
    /// damage actually lands (Player.actuallyHurt passes the damage
    /// type's exhaustion, e.g. fall/starve/drown = 0.0, mob/explosion
    /// = 0.1; callers pass the right per-type value).
    pub fn damage_typed(&mut self, amount: f32, exhaustion: f32, scales_with_difficulty: bool) -> bool {
        if amount <= 0.0 {
            return self.is_dead();
        }
        let mut amount = amount;
        if scales_with_difficulty {
            match self.difficulty {
                Difficulty::Peaceful => return self.is_dead(),
                Difficulty::Easy => amount = (amount / 2.0 + 1.0).min(amount),
                Difficulty::Hard => amount *= 1.5,
                Difficulty::Normal => {}
            }
        }
        // Vanilla window is invulnerableTime > 10 ticks (of 20 set per
        // landed hit); stored here in seconds (0.5 s threshold).
        let applied = if self.invulnerable_time > 0.5 {
            if amount <= self.last_hurt {
                return self.is_dead();
            }
            let excess = amount - self.last_hurt;
            self.last_hurt = amount;
            excess
        } else {
            self.last_hurt = amount;
            self.invulnerable_time = 1.0;
            amount
        };
        if std::env::var_os("VOXEL_DMG_LOG").is_some() {
            eprintln!(
                "DMG amount={amount} applied={applied} exhaustion={exhaustion} scales={scales_with_difficulty} food={} sat={:.1}",
                self.food, self.saturation
            );
        }
        self.health = (self.health - applied).max(0.0);
        if applied > 0.0 && exhaustion > 0.0 {
            self.add_exhaustion(exhaustion);
        }
        self.is_dead()
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_dead() || dt <= 0.0 {
            return;
        }
        if self.invulnerable_time > 0.0 {
            self.invulnerable_time = (self.invulnerable_time - dt).max(0.0);
        }

        if self.difficulty == Difficulty::Peaceful {
            // Vanilla ServerPlayer.tickPeaceful (axg lines 810-822):
            // every 20 ticks (1 s) heal 1 if hurt and saturation +1 if
            // below 20; every 10 ticks (0.5 s) food +1 if below 20.
            // regen_timer/starve_timer double as those two accumulators
            // in this branch only.
            self.regen_timer += dt;
            while self.regen_timer >= 1.0 {
                self.regen_timer -= 1.0;
                if self.health < 20.0 {
                    self.health = (self.health + 1.0).min(20.0);
                }
                if self.saturation < 20.0 {
                    self.saturation = (self.saturation + 1.0).min(20.0);
                }
            }
            self.starve_timer += dt;
            while self.starve_timer >= 0.5 {
                self.starve_timer -= 0.5;
                if self.food < 20 {
                    self.food += 1;
                }
            }
            return;
        }

        // Vanilla FoodData.tick (dhe lines 35-75) uses ONE shared tick
        // timer for fast regen, slow regen and starvation, reset when
        // none of the branches apply. regen_timer is that timer;
        // starve_timer mirrors it afterwards for compatibility.
        if self.food == 20 && self.saturation > 0.0 && self.health < 20.0 {
            self.regen_timer += dt;
            while self.regen_timer >= 0.5 {
                self.regen_timer -= 0.5;
                // Fast regen: heal = min(saturation, 6) / 6, paid for
                // with that many exhaustion points (dhe lines 52-55).
                let cost = self.saturation.min(6.0);
                self.health = (self.health + cost / 6.0).min(20.0);
                self.add_exhaustion(cost);
                if self.health >= 20.0 {
                    self.regen_timer = 0.0;
                    break;
                }
            }
        } else if self.food >= 18 && self.health < 20.0 {
            self.regen_timer += dt;
            while self.regen_timer >= 4.0 {
                self.regen_timer -= 4.0;
                self.health = (self.health + 1.0).min(20.0);
                self.add_exhaustion(6.0);
                if self.food < 18 || self.health >= 20.0 {
                    self.regen_timer = 0.0;
                    break;
                }
            }
        } else if self.food <= 0 {
            self.regen_timer += dt;
            while self.regen_timer >= 4.0 {
                self.regen_timer -= 4.0;
                // Vanilla starvation gate (dhe lines 67-68): damage
                // only when health > 10, or Hard, or Normal with
                // health > 1 (Easy stops at 10, Normal at 1, Hard to 0).
                if self.health > 10.0
                    || self.difficulty == Difficulty::Hard
                    || (self.health > 1.0 && self.difficulty == Difficulty::Normal)
                {
                    self.health = (self.health - 1.0).max(0.0);
                }
            }
        } else {
            self.regen_timer = 0.0;
        }
        self.starve_timer = self.regen_timer;
    }
}

impl Default for Survival {
    fn default() -> Self {
        Self::new()
    }
}

pub fn fall_damage_for(distance: f32) -> f32 {
    // Vanilla LivingEntity.calculateFallPower (chl line 1835):
    // fallPower = distance + 1e-6 - safeFallDistance (3.0, cis
    // SAFE_FALL_DISTANCE default); calculateFallDamage line 1827
    // floors fallPower * damageMultiplier * fallDamageMultiplier
    // attribute (both 1.0 here: no modifiers modelled).
    (distance + 1e-6 - 3.0).max(0.0).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults() {
        let s = Survival::new();
        assert_eq!(s.health, 20.0);
        assert_eq!(s.food, 20);
        assert_eq!(s.saturation, 5.0);
        assert_eq!(s.exhaustion, 0.0);
        assert_eq!(s.regen_timer, 0.0);
        assert_eq!(s.starve_timer, 0.0);
        assert_eq!(Survival::default(), s);
    }

    #[test]
    fn add_exhaustion_drains_above_four_not_at_four() {
        // Vanilla FoodData.tick drains only while exhaustion > 4.0
        // (dhe line 38), so exactly 4.0 sits undrained.
        let mut s = Survival::new();
        s.add_exhaustion(4.0);
        assert_eq!(s.saturation, 5.0);
        assert_eq!(s.food, 20);
        assert_eq!(s.exhaustion, 4.0);
        s.add_exhaustion(0.1);
        assert_eq!(s.saturation, 4.0);
        assert_eq!(s.food, 20);
        assert!((s.exhaustion - 0.1).abs() < 1e-6, "exhaustion={}", s.exhaustion);
    }

    #[test]
    fn add_exhaustion_drains_food_after_saturation_empty() {
        let mut s = Survival::new();
        // 20.0 drains saturation 5 -> 1 (four >4.0 steps), leaving 4.0.
        s.add_exhaustion(20.0);
        assert_eq!(s.saturation, 1.0);
        assert_eq!(s.food, 20);
        assert_eq!(s.exhaustion, 4.0);
        s.add_exhaustion(0.1);
        assert_eq!(s.saturation, 0.0);
        assert_eq!(s.food, 20);
        assert!((s.exhaustion - 0.1).abs() < 1e-6, "exhaustion={}", s.exhaustion);
        s.add_exhaustion(4.0);
        assert_eq!(s.saturation, 0.0);
        assert_eq!(s.food, 19);
    }

    #[test]
    fn saturation_clamped_to_food_and_food_floors_at_zero() {
        let mut s = Survival::new();
        s.food = 2;
        s.saturation = 5.0;
        s.add_exhaustion(0.0);
        assert_eq!(s.saturation, 2.0);

        let mut s = Survival::new();
        s.food = 1;
        s.saturation = 1.0;
        // Exactly 4.0 does not drain (strict > 4.0 in vanilla).
        s.add_exhaustion(4.0);
        assert_eq!(s.saturation, 1.0);
        assert_eq!(s.food, 1);
        s.add_exhaustion(4.0);
        assert_eq!(s.saturation, 0.0);
        assert_eq!(s.food, 1);
        s.add_exhaustion(4.0);
        assert_eq!(s.food, 0);
        s.add_exhaustion(4.0);
        assert_eq!(s.food, 0);
        assert_eq!(s.saturation, 0.0);
    }

    #[test]
    fn can_sprint_threshold() {
        let mut s = Survival::new();
        s.food = 6;
        assert!(!s.can_sprint());
        s.food = 7;
        assert!(s.can_sprint());
        s.food = 20;
        assert!(s.can_sprint());
        s.food = 0;
        assert!(!s.can_sprint());
    }

    #[test]
    fn fast_regen() {
        // Vanilla: heal = min(saturation, 6)/6 = 5/6, paid with 5.0
        // exhaustion, which immediately drains 1 saturation (5 -> 4,
        // exhaustion 1 left).
        let mut s = Survival::new();
        s.health = 10.0;
        s.tick(0.5);
        assert!((s.health - (10.0 + 5.0 / 6.0)).abs() < 1e-6, "health={}", s.health);
        assert_eq!(s.saturation, 4.0);
        assert_eq!(s.exhaustion, 1.0);
        assert_eq!(s.regen_timer, 0.0);
    }

    #[test]
    fn fast_regen_small_saturation_remainder() {
        let mut s = Survival::new();
        s.health = 10.0;
        s.saturation = 0.9;
        s.tick(0.5);
        // Heal 0.9/6 = 0.15, exhaustion 0.9 stays (no drain), so the
        // saturation itself is untouched this cycle.
        assert!((s.health - 10.15).abs() < 1e-5, "health={}", s.health);
        assert_eq!(s.saturation, 0.9);
        assert!((s.exhaustion - 0.9).abs() < 1e-6, "exhaustion={}", s.exhaustion);
    }

    #[test]
    fn slow_regen() {
        let mut s = Survival::new();
        s.health = 10.0;
        s.food = 18;
        s.saturation = 0.0;
        s.tick(2.0);
        assert_eq!(s.health, 10.0);
        s.tick(2.0);
        assert_eq!(s.health, 11.0);
        assert_eq!(s.exhaustion, 2.0);
        // 6.0 de exaustão drena 1 de fome (saturação já está em 0).
        assert_eq!(s.food, 17);
        assert_eq!(s.saturation, 0.0);
    }

    #[test]
    fn no_regen_below_18_food() {
        let mut s = Survival::new();
        s.health = 10.0;
        s.food = 17;
        s.saturation = 0.0;
        s.tick(10.0);
        assert_eq!(s.health, 10.0);
        assert_eq!(s.food, 17);
        assert_eq!(s.regen_timer, 0.0);
    }

    #[test]
    fn no_regen_drain_at_full_health_fast() {
        let mut s = Survival::new();
        s.tick(10.0);
        assert_eq!(s.health, 20.0);
        assert_eq!(s.food, 20);
        assert_eq!(s.saturation, 5.0);
        assert_eq!(s.exhaustion, 0.0);
        assert_eq!(s.regen_timer, 0.0);
        assert_eq!(s.starve_timer, 0.0);
    }

    #[test]
    fn no_regen_drain_at_full_health_slow() {
        let mut s = Survival::new();
        s.food = 18;
        s.saturation = 0.0;
        s.tick(10.0);
        assert_eq!(s.health, 20.0);
        assert_eq!(s.food, 18);
        assert_eq!(s.saturation, 0.0);
        assert_eq!(s.exhaustion, 0.0);
        assert_eq!(s.regen_timer, 0.0);
    }

    #[test]
    fn fast_regen_stops_draining_at_cap_mid_tick() {
        let mut s = Survival::new();
        s.health = 19.0;
        s.tick(10.0);
        assert_eq!(s.health, 20.0);
        // Two 0.5 s cycles: heal 5/6 (sat 5, exh 5 -> sat 4, exh 1),
        // then heal 4/6 reaching the cap (exh 1+4=5 -> sat 3, exh 1);
        // nothing after the cap.
        assert_eq!(s.saturation, 3.0);
        assert_eq!(s.exhaustion, 1.0);
        assert_eq!(s.food, 20);
        assert_eq!(s.regen_timer, 0.0);
    }

    #[test]
    fn slow_regen_stops_draining_at_cap_mid_tick() {
        let mut s = Survival::new();
        s.health = 19.0;
        s.food = 19;
        s.saturation = 0.0;
        s.tick(12.0);
        assert_eq!(s.health, 20.0);
        // Uma única exaustão de 6.0 (fome 19→18); sem drenos seguintes.
        assert_eq!(s.exhaustion, 2.0);
        assert_eq!(s.food, 18);
        assert_eq!(s.regen_timer, 0.0);
    }

    #[test]
    fn starvation_drains_to_floor_one() {
        let mut s = Survival::new();
        s.health = 3.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(4.0);
        assert_eq!(s.health, 2.0);
        s.tick(4.0);
        assert_eq!(s.health, 1.0);
        s.tick(4.0);
        assert_eq!(s.health, 1.0);
        assert!(!s.is_dead());
    }

    #[test]
    fn starvation_timer_resets_when_fed() {
        let mut s = Survival::new();
        s.health = 10.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(2.0);
        assert_eq!(s.starve_timer, 2.0);
        s.food = 5;
        s.tick(0.1);
        assert_eq!(s.starve_timer, 0.0);
        s.food = 0;
        s.tick(2.0);
        assert_eq!(s.health, 10.0);
    }

    #[test]
    fn fall_damage() {
        assert_eq!(fall_damage_for(0.0), 0.0);
        assert_eq!(fall_damage_for(3.0), 0.0);
        assert_eq!(fall_damage_for(3.9), 0.0);
        assert_eq!(fall_damage_for(4.9), 1.0);
        assert_eq!(fall_damage_for(23.0), 20.0);
    }

    #[test]
    fn damage_rules() {
        let mut s = Survival::new();
        assert!(!s.damage(0.0));
        assert_eq!(s.health, 20.0);
        assert_eq!(s.exhaustion, 0.0);
        assert_eq!(s.saturation, 5.0);
        assert!(!s.damage(1.0));
        assert_eq!(s.health, 19.0);
        assert!((s.exhaustion - 0.1).abs() < 1e-6, "exhaustion={}", s.exhaustion);
        assert!(s.damage(25.0));
        assert_eq!(s.health, 0.0);
        assert!(s.is_dead());
    }

    #[test]
    fn invulnerability_window_ignores_weaker_and_trims_stronger_hits() {
        // Vanilla: 20 ticks invulnerability after a landed hit; within
        // the first 10 ticks a hit <= last damage is ignored and a
        // stronger hit only deals the excess (timer not refreshed).
        let mut s = Survival::new();
        assert!(!s.damage(5.0));
        assert_eq!(s.health, 15.0);
        assert!(!s.damage(3.0));
        assert_eq!(s.health, 15.0, "weaker hit inside window must be ignored");
        assert!(!s.damage(8.0));
        assert_eq!(s.health, 12.0, "stronger hit deals only the excess");
        // After the window (1.0 s+) the next hit lands in full. Drop
        // food below 18 first so regen cannot heal during the tick.
        s.food = 10;
        s.tick(1.1);
        assert!(!s.damage(2.0));
        assert_eq!(s.health, 10.0);
    }

    #[test]
    fn difficulty_scaling_applies_only_to_scalable_damage() {
        // Easy: min(amount/2 + 1, amount); Hard: amount * 1.5;
        // Peaceful: scalable damage is negated entirely. Fall-style
        // (non-scalable) damage applies on every difficulty.
        let mut easy = Survival::new();
        easy.set_difficulty(Difficulty::Easy);
        assert!(!easy.damage_typed(4.0, 0.0, true));
        assert_eq!(easy.health, 17.0);

        let mut hard = Survival::new();
        hard.set_difficulty(Difficulty::Hard);
        assert!(!hard.damage_typed(4.0, 0.0, true));
        assert_eq!(hard.health, 14.0);

        let mut peaceful = Survival::new();
        peaceful.set_difficulty(Difficulty::Peaceful);
        assert!(!peaceful.damage_typed(4.0, 0.0, true));
        assert_eq!(peaceful.health, 20.0);
        assert!(!peaceful.damage_typed(4.0, 0.0, false));
        assert_eq!(peaceful.health, 16.0);
    }

    #[test]
    fn difficulty_defaults_and_starve_floors() {
        assert_eq!(Difficulty::default(), Difficulty::Normal);
        assert_eq!(Survival::new().difficulty, Difficulty::Normal);
        assert_eq!(Survival::default().difficulty, Difficulty::Normal);
        assert_eq!(Difficulty::Peaceful.starve_floor(), 20.0);
        assert_eq!(Difficulty::Easy.starve_floor(), 10.0);
        assert_eq!(Difficulty::Normal.starve_floor(), 1.0);
        assert_eq!(Difficulty::Hard.starve_floor(), 0.0);
    }

    #[test]
    fn starvation_easy_stops_at_ten_and_never_below() {
        let mut s = Survival::new();
        s.set_difficulty(Difficulty::Easy);
        s.health = 20.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(200.0);
        assert_eq!(s.health, 10.0);
        assert!(!s.is_dead());
    }

    #[test]
    fn starvation_hard_falls_to_zero_and_dies() {
        let mut s = Survival::new();
        s.set_difficulty(Difficulty::Hard);
        s.health = 3.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(20.0);
        assert_eq!(s.health, 0.0);
        assert!(s.is_dead());
    }

    #[test]
    fn starvation_normal_stops_at_one() {
        let mut s = Survival::new();
        s.health = 3.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(100.0);
        assert_eq!(s.health, 1.0);
        assert!(!s.is_dead());
    }

    #[test]
    fn peaceful_tick_refills_gradually_at_vanilla_rates() {
        // Vanilla tickPeaceful: +1 health and +1 saturation per second,
        // +1 food per 0.5 s (no instant refill). Timers carried in
        // (3.0 each) count toward those intervals.
        let mut s = Survival::new();
        s.set_difficulty(Difficulty::Peaceful);
        s.health = 5.0;
        s.food = 0;
        s.saturation = 0.0;
        s.exhaustion = 2.0;
        s.regen_timer = 3.0;
        s.starve_timer = 3.0;
        s.tick(10.0);
        // 13 one-second steps: health 5+13=18, saturation 0+13=13.
        assert_eq!(s.health, 18.0);
        // 26 half-second steps: food capped at 20.
        assert_eq!(s.food, 20);
        assert_eq!(s.saturation, 13.0);
        assert_eq!(s.exhaustion, 2.0, "exhaustion must not rise in peaceful");
        assert_eq!(s.regen_timer, 0.0);
        assert_eq!(s.starve_timer, 0.0);
    }

    #[test]
    fn set_difficulty_peaceful_does_not_refill_and_normal_restores_starvation() {
        let mut s = Survival::new();
        s.food = 1;
        s.saturation = 0.5;
        s.set_difficulty(Difficulty::Peaceful);
        assert_eq!(s.difficulty, Difficulty::Peaceful);
        // No instant refill in vanilla; tickPeaceful tops up gradually.
        assert_eq!(s.food, 1);
        assert_eq!(s.saturation, 0.5);

        s.set_difficulty(Difficulty::Normal);
        assert_eq!(s.difficulty, Difficulty::Normal);
        s.health = 3.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(8.0);
        assert_eq!(s.health, 1.0);
        assert!(!s.is_dead());
    }

    #[test]
    fn tick_when_dead_does_nothing() {
        let mut s = Survival::new();
        s.health = 0.0;
        s.food = 0;
        s.saturation = 0.0;
        s.tick(10.0);
        assert_eq!(s.health, 0.0);
        assert_eq!(s.regen_timer, 0.0);
        assert_eq!(s.starve_timer, 0.0);
        assert!(s.is_dead());
    }
}
