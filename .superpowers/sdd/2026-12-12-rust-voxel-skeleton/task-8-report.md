# Task 8 Report — Verificação final e README (+ spawn fix)

Status: **DONE_WITH_CONCERNS** (all briefed items implemented and verified by execution;
one concern: the briefed spawn algorithm's resulting first-person view on this seed is
not fully "free view" — see Concerns. No deferred minors were touched.)

## Spawn fix summary (`src/main.rs` only)

- Added `fn spawn_position(world: &World) -> [f32; 3]`:
  - Deterministic expanding Chebyshev rings around column (8, 8): radius `0..=16`;
    within a ring, offsets ordered by `dz` ascending, then `dx` ascending (stable
    tie-break), skipping offsets whose Chebyshev distance != radius.
  - First column where `world.get_block(x, height_at(x,z), z) == Block::Grass` **and**
    cells `height+1 ..= height+4` are all `Block::Air` wins.
  - Spawn = `[x + 0.5, (height + 1) as f32, z + 0.5]` (column centre, feet on the
    surface block).
  - No column found → fallback to the original literal formula
    `[8.5, world.height_at(8, 8) as f32 + 2.0, 8.5]`.
- `App::new` now uses `let spawn = spawn_position(&world);` (world already ensured
  with radius 6 before the call, so the whole ≤16 search area is loaded).
- Added bin unit test `tests::spawn_is_on_grass_with_clear_air_above_head`:
  `World::new(DEFAULT_SEED)` + `ensure_area(0, 0, 2)`; asserts feet rest on a block
  boundary, the block under the feet is neither `Leaves` nor `Log` (it is `Grass`),
  and the feet cell, the cell above the feet, and two cells above the head
  (feet+2, feet+3; head top is feet+1.8) are all `Air`.
- Deterministic outcome on `DEFAULT_SEED` (diagnosed with a temporary example that
  replicated the search over the public lib API, then deleted; both dz-major and
  dx-major tie-breaks give the same first column): **column (7, 7), h = 37,
  feet y = 38**, spawn `[7.5, 38.0, 7.5]`. Column (8, 8) is rejected (canopy leaves
  at y40–41); trunk bases inside chunk (0,0) are at (5, 4) h=38 and (7, 10) h=37.

## Verification evidence

Build env for every cargo command: `$env:PATH` prefixed with `.cargo\bin` +
`mingw64\bin`, `$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, PowerShell,
workdir `…\voxel-skeleton`.

### Tests and builds

- `cargo test --bin voxel-skeleton` (spawn test, run before and after the full suite):
  ```
  test tests::spawn_is_on_grass_with_clear_air_above_head ... ok
  test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  ```
- `cargo test` (full: lib + bin + doc), exit 0:
  ```
  test result: ok. 70 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.59s   (lib)
  test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s    (bin)
  test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s    (doc)
  ```
- `cargo build --release`: `Finished release profile … in 12.36s`, exit 0 (re-run on the
  final sources after a comment-only edit: 12.00s, exit 0;
  `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`).
- `cargo build` (debug, to refresh the debug exe referenced in the README):
  `Finished dev profile … in 55.75s`, exit 0
  (`C:\Users\atale\voxel-target\debug\voxel-skeleton.exe`).

### Smoke runs (execution + screenshots)

Method (PowerShell script kept outside the repo, `%TEMP%\opencode\task8-smoke*.ps1`):
`Start-Process` the release exe with stderr redirected to a temp file; poll for the
window title `Voxel Skeleton` (seen at 0.26–1.59 s), wait ~6 s more so chunks mesh and
the player settles; capture the window with `PrintWindow(PW_RENDERFULLCONTENT)` over
the `GetWindowRect` area (1296×759) — this renders the window's own content even when
another desktop window occludes it; then `Stop-Process -Force` and a
`Get-Process voxel-skeleton` leftover check. Every run below: process alive and
`Responding=True` at capture, stderr empty, `NO LEFTOVER` afterwards.

1. **Clean spawn (no packs):** screenshot shows the deterministic spawn view —
   player standing on grass (feet on the surface block), crosshair centred, white
   selection box around the targeted log block, hotbar with slot 1 (grass)
   selected, sky/terrain/trees rendered beyond. No panic or wgpu output on stderr.
   (View quality caveat below.)
2. **Magenta test pack, exe-side:** folder `task8-magenta` with `pack.mcmeta` and
   solid-magenta 16×16 `assets/minecraft/textures/block/grass_block_top.png` +
   `dirt.png`, placed in `C:\Users\atale\voxel-target\release\resourcepacks\`.
   Screenshot: all grass top faces solid magenta, hotbar dirt icon (slot 2)
   magenta, every other tile (grass side, trunk, leaves canopy, stone…) still
   procedural — per-tile fallback visible in the same frame. No recompile.
3. **Magenta test pack, cwd-side:** same pack in repo `resourcepacks/task8-magenta/`,
   exe-side copy removed, child process started with explicit working directory =
   repo root. Screenshot identical magenta result — cwd discovery also verified by
   execution (an earlier attempt without an explicit working directory did not pick
   the cwd pack up in this harness; with cwd forced to the repo it does, matching
   the code in `resourcepack.rs::discover_resourcepacks`).
4. **Pack removed → procedural restored:** both pack copies deleted (repo
   `resourcepacks/` and the exe-side `resourcepacks/` dir), re-run screenshot is
   back to green grass tops / brown dirt icon.

Quantitative pixel counts over the captured frames (magenta = R>200, G<90, B>160,
counted over the full 1296×759 frame with a temporary LockBits counter):

```
task8-clean-shot-print.png       magenta_px=0
task8-magenta3-shot-print.png    magenta_px=262288   (exe-side pack)
task8-magenta-cwd-shot-print.png magenta_px=262288   (cwd pack)
task8-restored-shot-print.png    magenta_px=0        (pack removed)
```

Screenshots and smoke scripts live outside the repo:
`%TEMP%\opencode\task8-clean-shot-print.png`, `task8-magenta3-shot-print.png`,
`task8-magenta-cwd-shot-print.png`, `task8-restored-shot-print.png` (+ `-shot.png`
CopyFromScreen variants), `task8-smoke.ps1`, `task8-smoke-cwd.ps1`, stderr captures.

### Honesty notes — execution vs inspection

- **Verified by execution in T8:** full test suite (70 lib + 1 bin); debug and
  release builds; window creation/title/responsiveness/no-stderr over ~6–10 s per
  run; deterministic spawn rendering (feet on grass, clear air in own column — by
  the unit test, and the rendered scene is coherent); resource-pack tile swap
  without recompiling from **both** discovery locations; procedural restore after
  pack removal; absence of leftover processes after every run.
- **Not exercised in T8 smokes (not claimed):** synthetic keyboard/mouse (cursor
  capture, mouse look, WASD, jump, fly toggle, break/place clicks, hotbar
  1–9/wheel, Esc) and programmatic resize/minimize/focus changes are not viable in
  this environment, so no pass is claimed for them here. Their logic is covered by
  the lib/bin unit tests (player physics incl. fly/swim/ground, raycast, mesher,
  hotbar/registry) and was incidentally exercised by the desktop user during T7's
  long smokes (T7 report). In T8 the player was never input-driven: every screenshot
  is the untouched spawn state (yaw/pitch 0).
- **Frame pacing:** not re-measured in T8 (no instrumentation added; screenshots at
  ~6 s show a fully meshed, stable scene). The ~25–38 fps observation carried into
  the README is T7's, labelled as observed in smoke.
- First clean-smoke capture attempt (CopyFromScreen only) photographed an occluding
  desktop window instead of the game — the live desktop has other windows in front.
  Switched to PrintWindow for the evidence shots; the CopyFromScreen variant with a
  brief topmost raise also captured the game. One early smoke-script launch failed
  before starting any process (hard-coded accented working-directory literal
  mojibaked under PowerShell 5.1 ANSI script reading); fixed by inheriting/passing
  the runtime path. No game process existed during that failure.

### Cleanup confirmations

- Magenta pack removed: repo `resourcepacks/` deleted (did not exist before T8),
  exe-side `C:\Users\atale\voxel-target\release\resourcepacks\` deleted.
- Temporary diagnostic `examples/diag_spawn.rs` deleted (`examples/` removed;
  it existed only for the spawn-column diagnosis above).
- No `atlas.png` or `textures/` in the repo root; no other temp artifacts in the repo.
- No `voxel-skeleton` process left running (checked after every smoke and at the end).
- Library sources byte-identical to the T7 record (SHA-256 prefixes verified):
  block `040662EF…`, lib `A06DCD55…`, mesher `634B35C9…`, noise `91F4A879…`,
  player `B042C7DA…`, raycast `8A3E070B…`, resourcepack `A54BC041…`,
  texture `5E922045…`, world `C844AAB1…`. `Cargo.toml`/`Cargo.lock` untouched;
  `src/render.rs` untouched.

## Files changed

- `src/main.rs` — `spawn_position` helper, `App::new` spawn line, bin test module
  (plus one doc-comment wording fix after the first test run; behaviour unchanged).
- `README.md` — created (project description/clean-room note; how to run on this
  machine with the PATH + ASCII `CARGO_TARGET_DIR` snippet and why; exe paths;
  controls; Minecraft-scheme resource packs incl. precedence, per-tile fallback,
  tile→file table, `pack.mcmeta`, and the `VOXEL_TEXTURE_DIR`/`atlas.png` override;
  tests; v0.1 scope/non-goals; known limitations incl. full-cube water, opaque
  leaves, observed ~25–38 fps pacing, and the spawn-view note; roadmap).
- `.gitignore` — verified, already contains exactly `/target`, `atlas.png`,
  `textures/`, `/resourcepacks/`; no change needed.

## Self-review

- Spawn test green (`cargo test --bin voxel-skeleton`, also within full `cargo test`) ✓
- No leftover processes, packs, examples, or repo temp artifacts ✓
- README commands are the exact env snippet used for every build/run in this task;
  exe paths verified to exist (debug refreshed by `cargo build`, release by
  `cargo build --release`) ✓
- Scope respected: only `src/main.rs` (spawn choice) + `README.md`; no lib modules,
  no deferred minors (focus loss, pacing, vertex offsets…) touched ✓

## Concerns

1. **Spawn view is not a fully free view on this seed (main concern).** The briefed
   algorithm was implemented exactly as ruled (Grass surface + `height+1..=height+4`
   Air, Chebyshev rings ≤16 from (8,8), dz/dx tie-break, original-formula fallback),
   and its unit test passes: the player no longer spawns embedded in/on a canopy.
   But the first accepted column, (7, 7) at h=37, sits 3 columns north of the trunk
   at (7, 10) whose canopy (z 8–12, from y40) starts half a metre ahead of the
   player's eyes. The clean-smoke screenshot shows the trunk face filling the
   centre of the frame (crosshair on the log at ~2.5 m) with canopy leaves forming
   the ceiling of the top of the frame — leaves are not in the player's own column
   or at eye level, but the brief's expected "vista livre, sem folhas na cara" is
   only partially met. Strengthening the rule (e.g. clear air up to h+8, and/or no
   Log/Leaves in the 3×3 footprint, and/or a clear forward ray) was **not** done:
   the spawn rule was specified exactly by the controller ruling, so any change is
   a controller call for the final branch review. The README's limitations section
   already notes the short vista at the fixed-seed spawn.
2. **Live-desktop interference during smokes** (same class as T7): other windows
   occlude the game; mitigated with PrintWindow capture. The desktop user did not
   interact with the game windows in T8's short runs (all shots show the untouched
   spawn state), but windows do open on the live desktop for ~10 s per run by design.
3. **Cwd pack discovery depends on the real cwd of the launched process** — inherent
   to the design (documented in the README). In this harness an inherited cwd was
   once the parent folder, which initially masked the cwd pack; with an explicit
   repo cwd both locations work. Not a code defect; noted for whoever scripts smokes.
