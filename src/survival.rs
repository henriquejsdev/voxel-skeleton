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
        }
    }

    pub fn set_difficulty(&mut self, d: Difficulty) {
        self.difficulty = d;
        if d == Difficulty::Peaceful {
            self.food = 20;
            self.saturation = 20.0;
        }
    }

    pub fn can_sprint(&self) -> bool {
        self.food > 6
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }

    pub fn add_exhaustion(&mut self, amount: f32) {
        if amount > 0.0 {
            self.exhaustion += amount;
            while self.exhaustion >= 4.0 {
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

    pub fn damage(&mut self, amount: f32) -> bool {
        if amount > 0.0 {
            self.health = (self.health - amount).max(0.0);
            self.add_exhaustion(0.1);
        }
        self.is_dead()
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_dead() || dt <= 0.0 {
            return;
        }

        if self.difficulty == Difficulty::Peaceful {
            self.food = 20;
            self.saturation = 20.0;
            self.health = (self.health + 4.0 * dt).min(20.0);
            self.regen_timer = 0.0;
            self.starve_timer = 0.0;
            return;
        }

        if self.food == 20 && self.saturation > 0.0 && self.health < 20.0 {
            self.regen_timer += dt;
            while self.regen_timer >= 0.5 {
                self.regen_timer -= 0.5;
                let heal = (self.saturation / 1.5).min(1.0);
                self.health = (self.health + heal).min(20.0);
                self.saturation = (self.saturation - 1.5).max(0.0);
                if self.saturation <= 0.0 || self.health >= 20.0 {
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
        } else {
            self.regen_timer = 0.0;
        }

        if self.food == 0 {
            self.starve_timer += dt;
            while self.starve_timer >= 4.0 {
                self.starve_timer -= 4.0;
                self.health = (self.health - 1.0).max(self.difficulty.starve_floor());
            }
        } else {
            self.starve_timer = 0.0;
        }
    }
}

impl Default for Survival {
    fn default() -> Self {
        Self::new()
    }
}

pub fn fall_damage_for(distance: f32) -> f32 {
    (distance - 3.0).max(0.0).floor()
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
    fn add_exhaustion_drains_saturation_first() {
        let mut s = Survival::new();
        s.add_exhaustion(0.1 * 40.0);
        assert_eq!(s.saturation, 4.0);
        assert_eq!(s.food, 20);
        assert!(s.exhaustion.abs() < 1e-4, "exhaustion={}", s.exhaustion);
    }

    #[test]
    fn add_exhaustion_drains_food_after_saturation_empty() {
        let mut s = Survival::new();
        s.add_exhaustion(20.0);
        assert_eq!(s.saturation, 0.0);
        assert_eq!(s.food, 20);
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
        let mut s = Survival::new();
        s.health = 10.0;
        s.tick(0.5);
        assert_eq!(s.health, 11.0);
        assert_eq!(s.saturation, 3.5);
        assert_eq!(s.regen_timer, 0.0);
    }

    #[test]
    fn fast_regen_small_saturation_remainder() {
        let mut s = Survival::new();
        s.health = 10.0;
        s.saturation = 0.9;
        s.tick(0.5);
        assert!((s.health - 10.6).abs() < 1e-5, "health={}", s.health);
        assert_eq!(s.saturation, 0.0);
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
        // Um único dreno (a cura que atinge o teto); nada depois disso.
        assert_eq!(s.saturation, 3.5);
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
    fn peaceful_tick_refills_caps_and_zeroes_timers() {
        let mut s = Survival::new();
        s.set_difficulty(Difficulty::Peaceful);
        s.health = 5.0;
        s.food = 0;
        s.saturation = 0.0;
        s.exhaustion = 2.0;
        s.regen_timer = 3.0;
        s.starve_timer = 3.0;
        s.tick(10.0);
        assert_eq!(s.health, 20.0);
        assert_eq!(s.food, 20);
        assert_eq!(s.saturation, 20.0);
        assert_eq!(s.exhaustion, 2.0, "exhaustion must not rise in peaceful");
        assert_eq!(s.regen_timer, 0.0);
        assert_eq!(s.starve_timer, 0.0);
    }

    #[test]
    fn set_difficulty_peaceful_refills_immediately_and_normal_restores_starvation() {
        let mut s = Survival::new();
        s.food = 1;
        s.saturation = 0.5;
        s.set_difficulty(Difficulty::Peaceful);
        assert_eq!(s.difficulty, Difficulty::Peaceful);
        assert_eq!(s.food, 20);
        assert_eq!(s.saturation, 20.0);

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
