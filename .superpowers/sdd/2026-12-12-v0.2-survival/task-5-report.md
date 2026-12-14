# Task 5 Report — Jogador: sprint e eventos de movimento (`src/player.rs`)

## Summary
Implemented exactly the brief in `src/player.rs` (only file touched by this task):

- `InputState` gained `pub sprint: bool` (`Default` still all-false).
- `Player` gained `pub sprinting: bool` plus a private `peak_y: f32` fall-peak field (initialised to the spawn Y in `Player::new`).
- New `pub struct PlayerEvents` (`#[derive(Default)]`) with `sprinted_distance`, `swam_distance`, `jumped`, `sprint_jumped`, `landed_fall_distance`, all `pub`.
- `update(...)` now returns `PlayerEvents`:
  - Effective sprint = `input.sprint && input.forward && !input.back && !self.flying`; horizontal speed 5.61 (`SPRINT_SPEED`) when effective, else 4.3 walk (flight stays 10.0). The hunger gate stays with the caller via `input.sprint`, as the brief requires.
  - `self.sprinting` = effective sprint for the frame, except a horizontal clamp from `move_axis` (now returns `bool`) while `forward_amount > 0` cancels it (`sprinting = false`).
  - Events from real post-collision displacement (start-of-frame pos vs end-of-frame pos): `sprinted_distance` = horizontal distance while `sprinting` ends true; `swam_distance` = 3D displacement when the feet cell held water at frame start; `jumped` set only when the ground-jump impulse (`JUMP_SPEED` branch) fires, `sprint_jumped = jumped && effective_sprint`.
  - Fall peak: reset to current Y every frame while flying or feet-in-water, and re-anchored to ground Y on grounded frames; tracked with `max` while airborne (so a jump apex counts — jumping does not zero the peak until landing). On the airborne→grounded transition, `landed_fall_distance = peak_y - pos.y` (only if > 0, and suppressed when flying/in-water that frame), then the peak re-anchors.
- Existing physics (gravity, jump, flight, swim, axis-separated AABB collision) is unchanged apart from `move_axis` returning whether it clamped. Existing tests adapted to the new return with `let _ =`.
- 8 new tests: sprint displacement/distance over 1 s, sprint-without-forward (strafe) + back-gate + flying-gate, sprint into wall cancels and distance-after ≈ 0, ~8-block fall landing distance, fall into water = 0, fly mid-fall resets the peak, normal vs sprint jump events, 3D swam distance. `new_defaults...` also asserts `!sprinting` / `!input.sprint`.

## TDD evidence
Build env (all runs):
```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
```
Workdir: `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`

1. **RED** — tests added first (existing call sites adapted with `let _`): `cargo test --lib player` → FAIL (compile), 30 errors (E0560/E0609/E0689): no field `sprint` on `InputState`, no field `sprinting` on `Player`, no fields on `PlayerEvents` (update still returned `()`). Exit 1.
2. **GREEN (player filter)** — `cargo test --lib player` → `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 111 filtered out` (10 pre-existing player tests + 8 new).
3. **GREEN (full)** — `cargo test --lib` → `test result: ok. 129 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`.
4. **Binary check** — `cargo check` passes with no `main.rs` change: discarding the `PlayerEvents` return compiles fine (type is not `#[must_use]`), so the Step-4 minimal adjustment was not needed. The only warnings are T6's new unused `render.rs` setters/helpers (parallel agent's file, not touched here). No sibling mid-write failures were hit; cargo only reported waiting briefly on the shared build-dir lock.

## Files changed
- `src/player.rs` only: `SPRINT_SPEED` const, `InputState.sprint`, `PlayerEvents`, `Player.sprinting` + private `peak_y`, `update` returning events, `move_axis -> bool`, existing test call sites adapted with `let _`, 8 new tests. `main.rs` unchanged (see evidence 4). `render.rs`/`save.rs`/`survival.rs`/`inventory.rs`/`block.rs` untouched. No git operations.

## Self-review
- Re-read the full edited `update`: sprint gate matches the brief formula verbatim; speed selection keeps flight at 10.0 even with sprint held; vertical branches and their order (flying → water → ground jump → gravity) are byte-identical to before, with `jumped` set only in the ground-jump branch.
- Wall-cancel: any x/z clamp while `forward_amount > 0` cancels; against a head-on wall every subsequent frame re-collides and ends with `sprinting == false` and zero displacement (covered by test).
- Fall peak checked against every brief scenario: plain 8-block fall (peak = spawn Y), water landing (suppressed + reset), fly toggle mid-fall (reset to current Y, only post-toggle segment reported), jump-then-land (apex − ground ≈ 1.3 blocks, which `fall_damage_for` floors to 0 damage downstream).
- `cargo test --lib player` (18) and full `--lib` (129) both green in the final clean runs.

## Concerns
- **`sprint_jumped` is a subset of `jumped`** (a sprint jump sets both flags, per "impulso de pulo aplicado; `sprint_jumped` se sprint efetivo"). T7 must price exhaustion as `sprint_jumped ? 0.2 : jumped ? 0.05` (priority to `sprint_jumped`), not sum both.
- **`sprinted_distance` is gated by the final `sprinting` flag**, so the partial travel on the exact collision frame into a wall is not counted, and a diagonal slide along a wall (forward blocked, strafe moving) counts 0 for that frame since any horizontal clamp cancels while moving forward. Matches the brief's "distância ~0 depois" wall expectation.
- **Swim-up is not a jump event**: holding jump in water sets `SWIM_SPEED` but not `jumped` (only the ground-jump impulse counts), so T7 will not charge jump exhaustion per frame while swimming up.
- **Literal-gate overlaps**: sprint is not excluded in water and `swam_distance` is not excluded while flying, so sprinting in water reports both `sprinted_distance` and `swam_distance` (brief's gate formula has no water exclusion). T7 should be aware if it wants to avoid double-charging exhaustion there.
- **External teleports don't reset `peak_y`** (it is private, and `main.rs`'s `respawn_if_fallen` sets `pos` directly). If T7's death-respawn reuses the same `Player` after moving `pos`, a stale peak could emit a spurious fall on the next landing; recreating via `Player::new(spawn)` avoids it.
- `rustfmt` is not installed for this toolchain, so formatting was matched by hand to the surrounding style instead of `cargo fmt`.
