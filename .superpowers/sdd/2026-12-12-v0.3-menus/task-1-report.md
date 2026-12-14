# Task 1 Report — Meta modo/dificuldade + Survival por dificuldade

## Summary
Implemented exactly the brief in `src/save.rs` and `src/survival.rs` (only files touched):

- `save.rs`: `pub enum GameMode { Survival, Creative }` (serde `rename_all="lowercase"`, manual `Default = Survival`, derives Debug/Clone/Copy/PartialEq/Eq/Serialize/Deserialize).
  `WorldMeta` gained `game_mode: GameMode` (`#[serde(default)]`), `difficulty: String` (`#[serde(default = "default_difficulty")]` → `"normal"`), `allow_cheats: bool` (`#[serde(default)]`) — v1 metas without the fields still parse.
  `WorldSummary` gained `game_mode: String` (from meta via match → `"survival"`/`"creative"`), `difficulty: String`, `allow_cheats: bool`; `list_worlds` populates them from the loaded meta.
- `survival.rs`: `pub enum Difficulty { Peaceful, Easy, Normal, Hard }` (serde lowercase, manual `Default = Normal`, Copy/Clone/Debug/PartialEq/Eq) with `starve_floor()` (Peaceful 20.0, Easy 10.0, Normal 1.0, Hard 0.0).
  `Survival` gained `pub difficulty: Difficulty` (Normal in `new()`; the manual `Default` delegates to `new()`).
  `set_difficulty(d)` sets the field and, for Peaceful, immediately `food = 20`, `saturation = 20.0`.
  `tick()` Peaceful branch runs first (after the existing dead/`dt<=0` guard): `food = 20`, `saturation = 20.0`, `health = min(20.0, health + 4.0*dt)`, `regen_timer`/`starve_timer` zeroed, early return (no exhaustion/normal regen/starvation).
  Starvation now uses `.max(self.difficulty.starve_floor())` instead of the fixed 1.0 floor (Hard can reach 0 ⇒ `is_dead()`).

## TDD evidence
- RED: added 9 failing tests first (3 in save.rs, 6 in survival.rs), then ran
  `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"; cargo test --lib -- save survival`
  → FAILED to compile with 48 errors (undeclared `GameMode`/`Difficulty`, missing `difficulty` field, missing `set_difficulty`/`starve_floor`), as expected.
  (Note: `cargo test --lib save survival` without `--` is rejected by cargo; the `--` form is the working equivalent.)
- GREEN (filtered): same command → `40 passed; 0 failed` (save+survival modules plus name-matched inventory tests).
- GREEN (full lib): `cargo test --lib` → `139 passed; 0 failed; 0 ignored` (130 baseline + 9 new). Exit 0.

## Files changed
- `src/save.rs` — GameMode, WorldMeta fields + serde defaults, WorldSummary fields + `list_worlds` population, `sample_meta` updated, 3 new tests.
- `src/survival.rs` — Difficulty enum + `starve_floor`, `difficulty` field, `set_difficulty`, Peaceful tick branch, starve floor, 6 new tests.
- No other files edited (lib.rs/Cargo.toml/main.rs/menu.rs untouched; no git).

## Self-review vs interface list
- [x] `GameMode` serde lowercase / Default Survival / usual derives.
- [x] `WorldMeta.game_mode` default Survival, `difficulty` default `"normal"`, `allow_cheats` default false; old meta JSON without fields parses (test `old_meta_without_new_fields_parses_with_defaults`).
- [x] Roundtrip Creative/hard/cheats=true preserved (test asserts serialized `"creative"` too).
- [x] `WorldSummary.game_mode/difficulty/allow_cheats` from meta (`"survival"/"creative"` strings), for both default and fancy metas.
- [x] `Difficulty` serde lowercase / Default Normal / Copy/Clone/Debug/PartialEq/Eq; `starve_floor` values 20/10/1/0 asserted.
- [x] `Survival.difficulty` default Normal in `new()` and manual `Default`.
- [x] `set_difficulty(Peaceful)` refills food/saturation immediately; `set_difficulty(Normal)` restores starvation with floor 1.
- [x] Peaceful `tick(10.0)` from health 5/food 0 → health 20 (capped), food 20, saturation 20, exhaustion unchanged, timers zeroed.
- [x] Starvation: Easy stops at 10 HP over long ticks; Hard reaches 0 and `is_dead()`; Normal stops at 1 (existing + new tests).
- [x] Canonical difficulty strings (`peaceful|easy|normal|hard`) are transport-only in save.rs (String field); validation/conversion left to main, per brief.

## Concerns
- Bin (`main.rs`) will not compile until the integrator updates its two struct literals, which now lack the new fields: `Survival { ... }` at main.rs:386 (needs `difficulty`) and `WorldMeta { ... }` at main.rs:824 (needs `game_mode`/`difficulty`/`allow_cheats`). This is expected/out-of-scope per the brief (main.rs untouched); judged by `cargo test --lib` as instructed. The parallel `menu.rs` rewrite targets the pinned field names used here.
- `add_exhaustion`/`damage` are unchanged in Peaceful (brief only specified `tick` + `set_difficulty`); Peaceful tick refills food/saturation each tick, so transient drains between ticks are possible — flagging in case the integrator wants a guard.
