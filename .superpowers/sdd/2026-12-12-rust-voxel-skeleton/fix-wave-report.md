# Fix-wave report — whole-branch review findings 1–6

Date: 2026-12-12. Scope: exactly findings 1–6; no lib interface changes
(except the sanctioned `compose_atlas` internal fallback and
`load_startup_atlas` logging), no new crates, no git commits.

Files changed: `src/main.rs`, `src/texture.rs`, `README.md` (plus this report).

## Verification summary (executed)

- `cargo test` (full): **lib 71 passed; 0 failed** and **bin 2 passed; 0 failed**
  (doc-tests 0). New tests: `texture::tests::compose_atlas_water_falls_back_to_water_png`,
  `tests::respawn_if_fallen_resets_below_void_threshold_only`; spawn test extended.
- `cargo build --release`: `Finished release profile [optimized]` (55.12 s;
  PowerShell printed a NativeCommandError wrapper around cargo's stderr but the
  build finished and produced the exe used by all smokes below).
- Bounded smokes (release exe, `PrintWindow(PW_RENDERFULLCONTENT)` screenshots via
  the reused T8 smoke script; every process stopped, `NO LEFTOVER` confirmed after
  each run and at the end; all test packs removed afterwards):

  1. **Clean launch:** alive/responding at capture, stderr empty. Spawn frame:
     grass plain, distant trees, crosshair over open ground; a nearby trunk +
     canopy is in the right foreground and leaves clip the left edge — outside the
     guaranteed 3×3 airspace (proven by the extended spawn test), but visible
     neighbours beyond it remain, as the rewritten README limitation now states.
  2. **Water-only pack:** exe-side pack with ONLY `block/water.png` (solid orange
     255,128,0). First run's `pack.mcmeta` had a UTF-8 BOM (PowerShell 5.1
     `Set-Content -Encoding UTF8`), so the description correctly parsed as `None`
     and was skipped silently — texture still loaded. Rewritten without BOM and
     rerun: no panic, stderr = one startup line (see finding 6b). Water **is** in
     frame: the distant sea sliver at the right edge renders orange (sampled
     step-2 count: 57 orange hits ≈ 228 px at full res) — screenshot pixel proof
     of the fallback, in addition to the unit test.
  3. **Magenta regression:** pack with only solid-magenta `grass_block_top.png`
     rerun: all grass top faces magenta, grass sides/trunk/canopy procedural —
     per-tile swap still works; stderr shows its startup pack line.
  4. **Minimize (Win32 `ShowWindow(SW_MINIMIZE)`, CPU sampled via
     `TotalProcessorTime`):** baseline normal 9.125 s CPU over 3.55 s (≈256.9% of
     one core, multi-threaded) → minimized 0.000 s over 3.01 s (**0.0%**) →
     restored 4.266 s over 2.01 s (≈212.7%). `IsIconic=True` while minimized;
     `NO LEFTOVER`, stderr empty. This executes finding 4(b): winit delivers a
     zero-size `Resized`, `suspended` gates redraw/render, CPU drops to zero and
     resumes on restore.

## Per-finding

### 1. Bedrock void trap — DONE

- `src/main.rs:295-301` (`break_block`): refuses `Block::Bedrock` before any edit.
- `src/main.rs:99-105` (`respawn_if_fallen` helper, called per-frame at
  `src/main.rs:397` right after `player.update`): `pos.y < -10.0` ⇒
  `pos = spawn_position(world)`, `vel = [0,0,0]`, `flying = false`.
- Evidence: new bin test `respawn_if_fallen_resets_below_void_threshold_only`
  (`src/main.rs:669`) drives a player at y=-11 with velocity/flying and asserts
  reset to spawn/zero-vel/not-flying, and that y=-5 is untouched. Bedrock refusal
  itself is by inspection (grep-verifiable guard before `set_block`); reaching
  bedrock with synthetic input was not driven in smokes.

### 2. Spec'd water fallback — DONE

- `src/texture.rs:272-282` (`compose_atlas`): tile 10 falls back to
  `block/water.png` when `block/water_still.png` is absent (primary still wins
  when present).
- Evidence: unit test `compose_atlas_water_falls_back_to_water_png`
  (`src/texture.rs:519`) with a map containing ONLY `block/water.png`
  ([12,34,200,180]) asserts every tile-10 pixel equals that color — passed.
  Smoke 2 above also rendered the orange water sliver from a water.png-only pack.

### 3. Load-edge spurious faces — DONE

- `src/main.rs:26-30`: new `MESH_SCAN_RADIUS = 5` with comment coupling it to
  `render.rs`'s `DRAW_RADIUS` (5).
- `src/main.rs:326`: `ensure_area(pcx, pcz, LOAD_RADIUS)` (6) unchanged.
- `src/main.rs:361-365`: missing-mesh scan now spans `±MESH_SCAN_RADIUS` (≤5)
  instead of `±LOAD_RADIUS`; comment notes scan radius = draw radius.
- Evidence: code inspection + full test suite green + clean smoke renders with no
  visible edge seams at spawn. A visual load-edge seam test (walk to the ring
  boundary looking at water/glass) was NOT executed — only the radius change is
  claimed.

### 4. Window lifecycle — DONE (4b executed; 4a/4c inspection)

- (a) `src/main.rs:533-536`: `WindowEvent::Focused(false)` ⇒
  `input = InputState::default()` + `release_cursor()` (same path as Esc).
- (b) `src/main.rs:191,213` (`suspended` field, init false),
  `src/main.rs:537-542` (`Resized` 0×0 ⇒ `suspended=true`, nonzero ⇒ false),
  gated at `src/main.rs:349` (`render_frame` early-return) and
  `src/main.rs:607` (`about_to_wait` skips `request_redraw`).
- (c) `src/main.rs:418-430`: non-Outdated/Lost surface errors `eprintln!` only
  when the `Debug` string differs from `last_surface_error`
  (`src/main.rs:192,214`); Outdated/Lost keep reconfigure-and-skip.
- Evidence: minimize smoke (above) executes (b) end-to-end with numbers.
  (a) focus-loss input-clear/cursor-release and (c) error throttling were
  **inspection-only**: no synthetic keyboard/focus drive harness exists in this
  repo, and no non-Outdated/Lost surface error was induced. Not claimed as
  executed.

### 5. Spawn view — DONE

- `src/main.rs:62-89`: predicate now requires Grass at surface AND Air for all
  cells in the 3×3 footprint (dx,dz ∈ [-1,0,1]) at `h+1..=h+4`.
- Evidence: extended bin test asserts the full 3×3 airspace
  (`feet[1]..=feet[1]+3` × dx,dz ∈ [-1,0,1]) at the returned spawn — passed.
  Clean-smoke screenshot shows no trunk/leaves within that guaranteed volume
  (centre view open); neighbours beyond it are visible, honestly described in
  the README rewrite (finding 6c).

### 6. README batch — DONE

- (a) `README.md` atlas paragraph now uses `$env:VOXEL_TEXTURE_DIR`.
- (b) `src/texture.rs:308-313` (`load_startup_atlas`): one `eprintln!` per
  discovered pack with `read_pack_description`, skipped silently on `None`.
  README lines 89-91 ("lido para a descrição… ausência não impede") verified
  accurate as-is; left unchanged per instructions. Executed evidence: both
  pack smokes logged exactly `resource pack <path>: Fixwave … Pack` on stderr;
  the BOM'd mcmeta variant logged nothing (skip-on-None path).
- (c) Spawn limitation rewritten for the 3×3 rule; dangling "(ver roadmap)"
  removed (no new column named — the live column is seed-derived and the test,
  not prose, pins the guarantee).
- (d) Out-of-scope list now states edits are also lost when a chunk unloads
  after walking away (regenerates with original terrain on return).
- (e) Atlas-override paragraph now states the tolerant fallthrough explicitly:
  env-dir → exe-dir → packs/procedural.

## NOT verified by execution (honest list)

- Bedrock-unbreakable under real clicks (guard inspected; test covers the
  respawn half only).
- Load-edge seam absence when actually walking to the chunk-ring boundary
  (finding 3 is a one-constant radius change + green suite + clean render).
- Focus-loss (Alt-Tab) input clearing / cursor release and surface-error
  throttling output (finding 4a/4c) — code paths present and reviewed, no
  synthetic input/error harness run; minimize/restore for 4b WAS executed.
- No other deferred minors were touched (transparent sorting, pacing buffers,
  test pins, symlink walk, vertex offsets, etc.).
