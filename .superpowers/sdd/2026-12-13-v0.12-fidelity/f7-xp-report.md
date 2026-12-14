# F7 report — XP bar + XP state (v0.12)

Status: **done**. Files: `src/menu.rs`, `src/main.rs`, `src/save.rs` (XP field only).

## 1. XP curve (vanilla) and tests

`menu::xp_for_next_level(level) -> u32`:

| level L | XP needed | formula |
|---|---|---|
| 0..=15 | 2L+7 | `level * 2 + 7` |
| 16..=30 | 5L-38 | `level * 5 - 38` |
| >= 31 | 9L-158 | `level.saturating_mul(9).saturating_sub(158)` |

(Same piecewise values as vanilla `Player.getXpNeededForNextLevel`; the third
branch is saturating so an absurd level cannot overflow.)

`menu::level_from_total_xp(total) -> (level, progress_fraction)` walks the
curve (u32 total, loop bounded by the curve itself) and returns the fraction
into the current level: `remaining / xp_for_next_level(level)`, always in
`0.0..1.0` (0.0 exactly at a level boundary, never 1.0).

Tests (`menu::tests`, all passing):
- `xp_curve_matches_vanilla_formula_at_boundaries` — L = 0, 1, 7, 15, 16, 30,
  31, 100 plus `u32::MAX` (no overflow panic).
- `level_from_total_xp_walks_the_curve_exactly` — total 0, 3, 6, 7; level-15
  boundary 315 and one short (314 -> level 14, 34/35); level 16 at 352;
  level 30 at 1395 and one short (1394 -> level 29, 106/107); level 31 at
  1507; level 32 at 1628; `u32::MAX` consistency (level > 30, fraction in
  0..1, consumed sum <= MAX and remainder < next need).

Cumulative boundaries used: sum to 15 = 315, to 16 = 352, to 30 = 1395,
to 31 = 1507, to 32 = 1628.

## 2. XP sources

| source | XP | rule |
|---|---|---|
| CoalOre | 1 | correct pickaxe only |
| IronOre (raw iron drop) | 1 | correct pickaxe only |
| CopperOre | 1 | correct pickaxe only |
| GoldOre | 2 | correct pickaxe only |
| RedstoneOre | 2 | correct pickaxe only |
| LapisOre | 2 | correct pickaxe only |
| DiamondOre | 4 | correct pickaxe only |
| EmeraldOre | 4 | correct pickaxe only |
| Pig / Cow / Sheep kill | 1..=3 | `1 + mob_rand() % 3` |
| Chicken kill | 1 | fixed |

- `main::ore_break_xp(block, held)` uses `break_drops(block, held).is_empty()`
  as the "right pickaxe" oracle (single source of truth; an ore broken by
  hand grants 0). Granted in `update_breaking` only when the survival break
  actually completes (`set_block` succeeded), next to the durability and
  exhaustion bookkeeping. Creative breaks grant nothing.
- `main::mob_xp(kind, roll)`; `attack_mob` rolls one `mob_rand` step on the
  killing hit and adds the XP (`saturating_add`). Creative kills grant
  nothing (vanilla creative gives no XP).
- Documented simplifications vs vanilla: no XP orbs (XP is credited
  directly), no smelting XP (no furnace), no XP loss on death (see
  concerns), iron/copper/gold ores give XP (vanilla gives none for
  iron/copper/gold because they smelt) per the task's table.

Tests (`main::tests`): `ore_break_xp_table_requires_the_right_pickaxe` (full
table with pickaxe, 0 bare-handed, non-ores 0), `mob_xp_is_species_weighted_and_bounded`
(chicken always 1; pig/cow/sheep span exactly 1..=3).

## 3. HUD stacking math

Before: hearts/food icon row centre `y = A.top() - 16` where `A` is the hotbar
anchor rect (sprite frame when the hotbar sprite is active, else the
procedural 45%-wide / 9%-tall 3D hotbar rect). Icon size 18 -> icon bottom at
`A.top() - 7`.

After (`menu::xp_bar_rect`, `menu::hud_row_center_y`):
- XP bar: `h = A.width() * 5 / 182` (vanilla 5 logical px of the 182-px hotbar
  width), rect `[A.left, A.top - h] .. [A.right, A.top]` — same width, same
  left edge, directly on top of the hotbar.
- Hearts/food row centre: `y = xp.top() - 16` -> icon bottom keeps its 7 px
  gap, now above the XP bar. The row moved up by exactly `h`.

Example, 1000x800 screen, procedural mode: `A` = 450 wide, 72 tall
(top 728); `h` = 12.36; XP bar top 715.64; row centre 712 -> 699.64. Sprite
mode: `A` = 450 x 54.4 (top 745.6); `h` = 12.36; row centre 729.6 -> 717.2.

Test: `xp_bar_stacks_above_hotbar_and_rows_above_it_in_both_modes` runs both
anchor modes and asserts left/width/bottom alignment, the 5/182 height, icon
bottom <= bar top, and that the row moved up vs. the old layout. The existing
`hud_anchor_rect_matches_both_hotbar_modes` is unchanged and still passes.

Painting, both modes, only in survival (hidden with hearts in creative, as in
vanilla):
- Sprite mode: `HudSprites::xp_bar` (pair, all-or-none) drawn as the
  background plus the progress sprite with its UV clipped to the fraction
  (`Rect::from_min_max((0,0),(frac,1))`).
- Procedural: dark border `#080808`, track `#1c1c1c`, fill `#80ff20` width
  `inner.width * frac`.
- Level number: yellow-green `#80ff20` with a 1 px black shadow, font height
  `clamp(0.9, 20)` of `bar_height * 1.6`. Layout is the **classic centred
  above the bar** (modern Java right-aligns it over the bar's right end);
  drawn only from level 1 (vanilla hides it at level 0).

## 4. Pack sprite keys needed (resourcepack.rs is owned by another agent)

The HUD loader now probes (all-or-none pair):
- `gui/sprites/hud/experience_bar_background.png`
- `gui/sprites/hud/experience_bar_progress.png`

If the needed-keys list in `resourcepack.rs` does not include them, the pack
loader never delivers them and the procedural bar paints instead (current
default). Adding those two keys to the loader list is the only change needed
on the pack side; `hud_sprites_from_pack` already consumes them.

## 5. Save compatibility

`SavedPlayer` gains `#[serde(default)] pub xp: u32`; level is never stored
(derived from total XP). `SAVE_FORMAT_VERSION` stays 1, so old metas remain
valid.
- Old JSON without `xp` loads with xp 0 (`saved_player_xp_defaults_for_old_json_and_roundtrips`,
  plus `old_meta_without_new_fields_parses_with_defaults` now asserts it).
- New saves write it; JSON roundtrip and meta roundtrip preserve it
  (tests assert `"xp":1234` on the wire and xp 17 through `save_meta`/`load_meta`).
- main.rs loads `meta.player.xp` into `LoadedWorld` -> `App::xp`, resets it on
  world switch / ephemeral backdrop, and writes it back in `current_meta`.
  `MenuUiState` receives `xp_level`/`xp_progress` each frame.

## 6. Test counts

Baseline: lib 309, bin 103. After: **lib 310, bin 108** (418 total, all
passing, `cargo test` exit 0). New: 1 lib (save), 3 menu, 2 main.

## 7. Concerns

- XP is kept on death/respawn (`respawn_if_dead`): vanilla drops XP and
  there are no XP orbs here to recover it, so keeping it avoids a
  permanent, unrecoverable loss. Documented simplification.
- XP is credited on the killing hit, while the mob plays its death
  animation (~0.4 s); no double-count because the kill branch runs once.
- Iron/copper/gold ore XP differs from vanilla (per the task table).
- Sprite progress fill uses a UV fraction; it assumes the progress texture
  is a full-width bar with transparent remainder (vanilla shape). If a pack
  ships a cropped progress sprite, the fill would look wrong - the
  procedural fallback is unaffected.
- Level-number font scales with bar height (clamped 9..20 pt); on very wide
  screens it caps at 20 pt while the bar keeps growing.
