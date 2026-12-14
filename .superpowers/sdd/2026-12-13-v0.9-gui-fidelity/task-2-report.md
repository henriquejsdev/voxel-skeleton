# Task 2 report — Sprint confiável + agachar (v0.9)

## Summary

Implemented exactly the brief in `src/player.rs` + sprint/sneak input wiring in
`src/main.rs` only. `menu.rs` untouched (parallel agent's file; only read
compile warnings from it, no edits).

- `InputState` gains `pub sneak: bool`.
- `Player` gains `pub sneaking: bool` (default false, driven from
  `InputState::sneak && !flying` on every `update`, never persisted — saves
  untouched, `save.rs` has no sneak field) and
  `pub fn current_height(&self) -> f32` = 1.5 sneaking / `height()` 1.8
  standing; `height()` kept for compatibility. `eye_pos()` = feet + 1.27
  sneaking / + 1.62 standing.
- Collision uses the current height everywhere: `aabb_bounds(pos, height)` /
  `solid_colliders(world, pos, height)` now take the height, `move_axis` snaps
  Y against `current_height()`, and `block_cell_intersects_player` uses
  `player.current_height()`.
- Sneaking (not flying): horizontal speed 1.31 m/s, sprint fully suppressed
  (also `sprinting` stays false, no sprinted distance charged).
- Sneak edge protection: in `move_axis` for horizontal axes while
  `sneaking && on_ground && !flying`, the destination feet cell is computed
  before applying the move; if `get_block(dest_x, feet_y-1, dest_z)` is not
  solid **and** the destination feet cell is not solid, that axis is cancelled
  (velocity zeroed, reported as collided) — the player does not cross the lip.
  `on_ground` at that point still holds last frame's grounded state (it is
  reset just before the Y axis), matching the jump decision's basis.
- Pure helper in the bin: `fn sprint_double_tap(last_press: Option<Instant>,
  now: Instant, w_held: bool) -> bool` — active iff `w_held` and the last W
  press was ≤ 350 ms ago (window constant `DOUBLE_TAP_SPRINT_WINDOW` raised
  300 → 350 ms). It is evaluated at each fresh (non-repeat) W press; the
  existing `w_double_tap_sprint` latch then holds sprint while W stays held
  and is cleared on W release / `reset_input`, so sprint does not expire
  350 ms after the second press.
- Effective sprint in `main.rs` `render_frame`:
  `(CtrlLeft held || CtrlRight held || double-tap latch) && forward && !back
  && !flying && !sneak`, hunger gate unchanged
  (`is_creative() || survival.can_sprint()`). `Player::update` re-checks
  forward/back/flying/sneak on `input.sprint` as before.
- Shift wiring: `ShiftLeft`/`ShiftRight` tracked as separate held flags
  (`shift_left_held`/`shift_right_held`); either sets `input.down` (fly
  descend) and `input.sneak` (gated `!flying` in both `main.rs` and `Player`).
  Releasing one Shift while the other is held no longer drops the state.
  `down`/`sneak` are recomputed each playing frame from the flags, so toggling
  flight (F) with Shift held switches descend↔sneak immediately.
  `reset_input` clears all new flags + `player.sneaking`.
- Flying: Shift still descends (`down`), sneak never applies flying
  (`self.sneaking = input.sneak && !self.flying`).

## TDD evidence

Step 1–2 (RED), tests added first, both targets failed to compile as expected:

- `cargo test --lib player` →
  `error[E0560]: struct player::InputState has no field named sneak`,
  `error[E0609]: no field sneaking on type Player`,
  `error[E0599]: no method named current_height` — 13 errors, exit compile fail.
- `cargo test --bin voxel-skeleton sprint_double_tap` →
  `error[E0425]: cannot find function sprint_double_tap in this scope` (×6).

Step 3–4 (GREEN), after implementation (env per brief:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`;
`$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`; workdir
`voxel-skeleton`):

- `cargo test --bin voxel-skeleton sprint_double_tap` → 1 passed
  (`sprint_double_tap_350ms_window_and_w_held_gate`).
- `cargo test --lib player` → 21 passed, 0 failed (239 filtered out).
- `cargo test` (full suite) → lib 239 passed, bin 26 passed, doc-tests 0;
  0 failed. (3 pre-existing dead-code warnings from `menu.rs`, untouched.)
- `rustfmt --check` not run: rustfmt component is not installed for this
  toolchain (`error: 'rustfmt.exe' is not installed`), so formatting was
  matched by hand to the surrounding style.

New tests:

- `player::sneaking_lowers_height_eye_and_moves_at_1_31_without_sprinting` —
  60 steps sneaking+sprint held: `current_height() == 1.5`, eye = feet + 1.27,
  displacement ≈ 1.31 (±0.2), `vel.z == 1.31`, never `sprinting`, zero
  sprinted distance; standing height/eye unchanged; manual `sneaking = true`
  also verified for height/eye/`block_cell_intersects_player` (cell above
  sneaked head intersects, next does not).
- `player::sneaking_on_ground_stops_at_edge_while_standing_walks_off` — floor
  only x<8: sneaking toward +X for 120 steps stays x<8.0 at y=11 grounded;
  standing from the same start crosses x=8 and falls (y<10.5).
- `player::sneak_is_ignored_while_flying_and_down_still_descends` — flying
  with sneak+down+sprint: `sneaking == false`, height 1.8, eye +1.62,
  `vel.y == -10` (descend), `vel.z == 10` (fly speed).
- `tests::sprint_double_tap_350ms_window_and_w_held_gate` (bin) — no previous
  press ⇒ false; re-press at +300 ms and at the +350 ms boundary ⇒ true;
  +400 ms ⇒ false; W released (`w_held == false`) ⇒ false; future stamp ⇒ false.

## Sprint-cause investigation (why the old sprint could feel unresponsive)

Most probable cause (code-read, not live-reproduced in this environment —
no window/display session was driven here):

1. **300 ms press-to-press window, anchored on the previous *press*.**
   The old handler stamped `last_w_press` only on a fresh non-repeat press.
   A player who walks (holds W), releases, and re-presses quickly measures
   from the *original* press long ago, so almost every hold-release-repress
   attempt silently missed; even a deliberate tap-tap often exceeded 300 ms
   press-to-press. There was no feedback distinguishing "missed window" from
   "sprint broken".
2. **Ctrl binding was left-side only** (`ControlLeft` physical key, single
   `ctrl_left_held` flag). Right-Ctrl players (and some layouts/keyboards
   where left Ctrl is awkward with WASD) got nothing from the held-key path,
   leaving the flaky double-tap as the only route.
3. Secondary: any `reset_input` (focus loss, pause/inventory open, death,
   world switch) cleared the double-tap latch and `last_w_press` wholesale —
   necessary to avoid stuck keys, but it also meant a sprint armed just before
   a focus/screen transition vanished without explanation. Keyboard routing
   itself was sound: in `window_event`, gameplay keys reach `handle_key`
   whenever no screen is open (egui only receives events on resize/screen-open),
   and the hunger gate (`food > 6`) and forward-only player gate were already
   correct and unchanged.

What changed: window 300 → 350 ms and moved into the pure, unit-tested
`sprint_double_tap` helper (evaluated at each fresh W press, latched while W
held, cleared on release/reset as before); `ControlRight` added as a first-class
held-sprint source alongside `ControlLeft`; effective-sprint gate made explicit
in `main.rs` (`&& forward && !back && !flying && !sneak`, hunger gate
unchanged). Shift got the same either-side treatment for sneak.

## Files changed

- `src/player.rs` — sneak state/height/eye/speed, current-height collision,
  edge protection, 3 new tests (+1 assert in an existing defaults test).
- `src/main.rs` — `sprint_double_tap` helper + 350 ms window, CtrlRight and
  ShiftLeft/Right held flags (init/reset/handle_key), per-frame
  down/sneak/sprint computation in `render_frame`, 1 new bin test.
- `.superpowers/sdd/2026-12-13-v0.9-gui-fidelity/task-2-report.md` — this report.

No other files touched. Saves untouched (sneak/sprinting flags are runtime
only; `Player::new` defaults `sneaking: false`).

## Self-review

- Brief checklist re-read line by line: `InputState.sneak` ✓;
  `Player.sneaking` + `current_height()` 1.5/1.8 with `height()` kept ✓;
  eye +1.27/+1.62 ✓; collision via current height (AABB, Y snap, cell
  intersection — the only three height consumers in the crate) ✓;
  1.31 m/s and no sprint sneaking ✓; edge protection formula as written in
  the brief (both conditions) ✓; pure helper with 350 ms in bin tests ✓;
  effective sprint formula incl. CtrlRight and unchanged hunger gate ✓;
  flying Shift = descend, sneak ignored flying ✓; TDD RED→GREEN with full
  suite green ✓.
- Existing behavior preserved: all 18 pre-existing player tests pass
  unchanged (walk/sprint speeds, wall cancel, water, fall reporting); full
  lib+bin suites green (239 + 26).
- `InputState`/`Player` gained fields but every construction site goes
  through `..Default::default()` / `Player::new`, so no call site broke
  (verified by the full build+test run).

## Concerns

1. **Step-down while sneaking is blocked too.** The brief's edge formula
   cancels the axis whenever the cell below the destination is non-solid, so
   sneaking down a one-block step (destination below = air, step top one
   lower) also stops at the lip. That is the brief verbatim; if Minecraft-like
   sneak-down-stairs is wanted later, the check needs a one-block-lower
   allowance — flagged, not silently added.
2. **Sprint cause is a code-read diagnosis, not a live repro.** I could not
   drive the actual window/keyboard here; the 300 ms press-anchoring and
   CtrlLeft-only binding are concrete code facts, but their relative weight in
   the original complaint is unmeasured. A quick manual pass (tap-tap W,
   CtrlRight hold) in a real window would confirm.
3. **Jump while sneaking still works** (brief is silent; only speed, height,
   edge and sprint suppression were specified). Edge protection does not apply
   once airborne, as specified ("e no chão").
4. `rustfmt` unavailable in this toolchain (see TDD evidence); a later
   `cargo fmt` pass by the integrator may reflow a few long test/assert lines.
   No functional impact.
