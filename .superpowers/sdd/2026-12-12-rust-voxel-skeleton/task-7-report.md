# Task 7 Report — Renderer wgpu, janela e laço de jogo

Status: **DONE_WITH_CONCERNS** (brief fully implemented and verified; concerns below are observations, not deviations)

## Implementation summary

### `src/render.rs` (new, binary module — `mod render;` in `main.rs`, not in the lib)

- `HudData { selected: usize, tiles: [u16; 9] }` exactly as briefed.
- `Renderer::new(surface, device, queue, format, atlas)`:
  - One WGSL shader with two vertex entry points: `vs_main` (world/lines, applies the `view_proj` uniform) and `vs_hud` (passes `pos` straight through as clip space). Single fragment entry `fs_main`: `uv.x < 0` ⇒ `vec4(1,1,1,1) * shade` (sentinel for flat colour), else `textureSample(atlas) * shade`.
  - One bind-group layout/group shared by all pipelines: binding 0 = uniform `view_proj` (64 B), 1 = atlas texture, 2 = sampler (nearest filtering, clamp-to-edge on all axes, `lod` clamp 0 for the single mip).
  - Atlas texture uploaded with `Rgba8UnormSrgb`, `mip_level_count = 1`, **no flip-Y** (data is top-row-first, `atlas_uv` has v=0 at the top, and in wgpu v=0 is the first row) — per controller ruling.
  - Four pipelines built through one closure (hence a single `cull_mode: None` construction site, applied to every pipeline):
    - opaque: `TriangleList`, no blend, depth write on, `Less`, `Depth24Plus`;
    - transparent: alpha blend (`SrcAlpha`/`OneMinusSrcAlpha`), depth write off, `Less`;
    - lines: `LineList`, depth test on (`Less`, no depth write), for the selection box;
    - HUD: `vs_hud`, **no depth attachment** (`depth_stencil: None`).
  - The `Device` handle is cloned and stored so `set_chunk_mesh` (whose briefed signature takes no device) can create vertex buffers.
- `resize(w, h)`: ignores 0×0; otherwise recreates the `Depth24Plus` depth texture/view.
- `set_chunk_mesh(cx, cz, mesh)`: empty vertex lists become `None` buffers with count 0 — never a zero-sized GPU buffer — and the chunk is still registered, so it is not remeshed every frame. `remove_chunk`, `has_mesh`, `chunk_keys` as briefed.
- `draw(device, queue, view, view_proj, player_chunk, highlight, hud)`:
  - Uploads `view_proj` transposed (see camera math below).
  - Pass 1 (colour + depth, sky clear `(0.45, 0.65, 0.95, 1.0)`, depth clear `1.0`): chunks with Chebyshev distance ≤ 5 from `player_chunk` — all opaque first, then all transparent — then the selection box: the 12 edges of the targeted block's cube expanded by 0.002, `uv = (-1, -1)`, shade 1, via the line pipeline. Per-frame line/HUD vertex buffers are built client-side and dropped after submit (wgpu retains them for the submitted commands).
  - Pass 2 (colour only, `LoadOp::Load`): HUD in clip space — crosshair (2 sentinel quads, shade 1) and the 9-slot hotbar at the bottom (per-slot clip width 0.1 starting at x = −0.45, y ∈ [−1.0, −0.82]); background sentinel shade 0.4, or 0.9 on the selected slot; icon = inset quad sampled with `atlas_uv(hud.tiles[i])`, shade 1, with v0 on the quad's top edge (atlas v=0 is the image top).
  - Defensive early return if `resize` was never called with a non-zero size (no depth view); `main` always calls it right after configuring the surface.

### `src/main.rs` (rewritten)

- winit 0.30 `ApplicationHandler`; window 1280×720 created in `resumed`; wgpu surface from `Arc<Window>`; adapter/device requested through a hand-written `block_on` (waker + `thread::park`, no new crate); surface configured via `surface.get_default_config(adapter, w, h)` and its format handed to `Renderer::new` together with `load_startup_atlas()`.
- State: `World::new(DEFAULT_SEED)`; `ensure_area(0, 0, 6)`; spawn `(8.5, height_at(8,8) as f32 + 2.0, 8.5)`; `Player`, `InputState`, hotbar selection, captured-cursor flag, frame clock.
- Capture: left click while free grabs with `CursorGrabMode::Confined`, falling back to `Locked`, and hides the cursor. `DeviceEvent::MouseMotion` is applied only while captured: `yaw -= dx * 0.0025`, `pitch -= dy * 0.0025`, pitch clamped to ±1.553 rad (~89°). Esc releases the cursor (`CursorGrabMode::None` + visible).
- Physical keyboard: WASD → `InputState`, Space → jump, ShiftLeft → down, F on press without repeat toggles `flying`, Digit1–9 select the slot, mouse wheel up/down = previous/next slot modulo 9.
- Interaction (only while captured): left button breaks the raycast target (reach 6.0 from `eye_pos` along `look_dir`); right button places `HOTBAR[selected]` at `hit.block + hit.normal` only when the target cell is Air/Water and `!block_cell_intersects_player`. A hit with `normal == [0,0,0]` (eye inside the block) may be broken but never placed into that frame. Edits remesh `dirty_chunks_for_edit(x, z)` chunks that are loaded.
- Per frame (`RedrawRequested`, re-requested from `about_to_wait`): `dt` clamped to 0.05 → `ensure_area(player_chunk, 6)` → build meshes for loaded chunks without one → remove meshes of unloaded chunks → `player.update(world, &input, dt)` → raycast for the highlight → `view_proj` → acquire the surface texture, `renderer.draw(...)`, present. `HudData.tiles[i]` is recomputed each frame as `HOTBAR[i].tile(Face::North)`.
- Resize: 0×0 ignored; surface reconfigured and `renderer.resize` called with the new size. `SurfaceError::Outdated | Lost` reconfigures and skips the frame; other acquisition errors skip silently.

### Camera math

- Forward = normalized `player.look_dir()` = `[sin(yaw)·cos(pitch), sin(pitch), cos(yaw)·cos(pitch)]`.
- Right = `normalize(cross(forward, up))` — at pitch 0 this is `[-cos(yaw), 0, sin(yaw)]`, exactly the right vector `player.rs` uses for strafing (verified against its tests: yaw 0 ⇒ right = −X, and pressing D moves the player −X, matching the rendered screen-right).
- Back = −forward; camera up = `cross(back, right)` (right-handed look-at; view space looks down −Z).
- Perspective: vertical FOV 75°, near 0.1, far 1000, wgpu clip depth [0, 1] (`far/(near−far)`, `near·far/(near−far)` terms).
- Matrices are built row-major as `[[f32; 4]; 4]` (`[row][col]`) in `main.rs` and transposed to WGSL's column-major `mat4x4<f32>` layout on upload in `render.rs`.
- Mouse signs: mouse right (dx > 0) decreases yaw, rotating forward toward the player-right vector; mouse up (dy < 0) increases pitch, looking up. Both match the brief verbatim.

## Verification evidence

Build environment (every cargo command): `$env:PATH` prefixed with `.cargo\bin` + `mingw64\bin`, `$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, PowerShell, workdir `…\voxel-skeleton`.

- First `cargo build` surfaced only wgpu-24/winit-0.30 drift, fixed inside `render.rs`/`main.rs` without touching the briefed interfaces: missing `occlusion_query_set: None` in both render-pass descriptors, `create_window` returning `Window` (wrapped in `Arc::new`), and the deprecated `ImageCopyTexture`/`ImageDataLayout` aliases replaced with `TexelCopyTextureInfo`/`TexelCopyBufferLayout`.
- Final `cargo build` (clean code, debug profile) tail:

  ```
  Compiling voxel_skeleton v0.1.0 (C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton)
  Finished `dev` profile [unoptimized + debuginfo] target(s) in 39.20s
  ```

  A `cargo build --release` also succeeded earlier on code identical to the final except for temporary smoke-debug `eprintln!` instrumentation (added for diagnosis, then fully removed; the final debug build above and the final smoke below are on the exact shipped sources). Release took ~10m50s of dependency compilation on this machine.
- `cargo test --lib` (run on the final code):

  ```
  test result: ok. 70 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
  ```

- **Bounded smoke (Step 3), final binary**: PowerShell `Start-Process` on `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` with stdout/stderr redirected to temp files; polled every second for 25 s (window title + `HasExited`), then `Stop-Process -Force`, then a `Get-Process voxel-skeleton` leftover check. Observed (same result on the repeat run after instrumentation removal):

  ```
  PID=7232
  TITLE at t=1s: Voxel Skeleton
  ALIVE after wait: HasExited=False Responding=True CPU=55.109375 Title=Voxel Skeleton
  Stop-Process sent
  NO LEFTOVER voxel-skeleton PROCESS
  ---STDOUT---        (empty)
  ---STDERR---        (empty)
  ```

  I.e. the window opens, no panic and no wgpu validation output on stderr over 25 s of continuous rendering, and the process only exits via the kill. No game process was left running after any smoke (checked after every run).

- **Diagnostic smokes (temporary instrumentation, since removed)** — used to confirm what the player actually sees, because the long debug smokes produced surprising screenshots:
  - A temporary example (created, run, then deleted) simulating the spawn showed `height_at(8,8) = 37` with `Leaves` at y40–41 in the spawn column (a deterministic tree canopy overlaps the spawn point); the player settles standing on top of the canopy at feet y=42, eye y=43.62, with a leaves block 0.5 m directly ahead — exactly the view in the clean screenshot below.
  - A temporary per-frame debug print in `main.rs` (frames 1/10/100/1000/10000: pos, yaw, pitch, eye cell/block, highlight) added for one run and then removed confirmed: frames 1–100 stable at the canopy settle state with highlight `block [8,43,9], dist 0.5`; by frame 1000 in that long run the player had rotated (`yaw=-3.138`), walked north and descended to the ground — i.e. the desktop user interacted with the foreground window during the extended smokes (click-to-capture, mouse look, WASD, and digging, which also explains a stone slot appearing selected and a dug-through hillside in two earlier screenshots). Those screenshots are human play, not rendering defects; notably they also exercised capture/look/walk/break paths for ~40 s with zero stderr output.
  - A final release-build run with the debug print still in place screenshot at frame 1000 (33.6 s elapsed, state unchanged from spawn-settle: `pos=[8.5, 42.0, 8.5] yaw=0.000 pitch=0.000`) showed the expected deterministic spawn view: leaves face 0.5 m ahead filling the view, white selection-box edges of that block, crosshair centred on it, sky and distant grassy terrain with trees visible past the canopy edge, and the hotbar with slot 1 (grass) correctly highlighted. Screenshot kept outside the repo (`%TEMP%\opencode\smoke4-shot.png`).

## Files changed

- Created: `src/render.rs`.
- Rewritten: `src/main.rs`.
- No other repo files changed: `Cargo.toml`/`Cargo.lock` untouched (no new crates), and every library source is byte-identical to its pre-task SHA-256 (verified): block.rs `040662EF…`, lib.rs `A06DCD55…`, mesher.rs `634B35C9…`, noise.rs `91F4A879…`, player.rs `B042C7DA…`, raycast.rs `8A3E070B…`, resourcepack.rs `A54BC041…`, texture.rs `5E922045…`, world.rs `C844AAB1…` (full hashes match the pre-work run exactly).
- Temporary, fully removed before finishing: `examples/check_spawn.rs` (diagnostic example) and the `eprintln!` block + `frame_no` field in `main.rs`. Smoke scripts/screenshots live only under `%TEMP%\opencode\`.

## Self-review against the brief

- Signs: `yaw -= dx * 0.0025`, `pitch -= dy * 0.0025` clamped to ±1.553 ✓; wheel up = previous (`(selected + 8) % 9`), down = next ✓; digits select 0–8 ✓.
- Camera basis matches `player.rs`: right = `normalize(cross(forward, up))` ≡ `[-cos(yaw), 0, sin(yaw)]` at pitch 0, the same vector the physics uses for strafing ✓; RH look-at with back = −forward and up = `cross(back, right)` ✓ (validated visually in the clean spawn screenshot and by the user's own mouse-look during diagnostic smokes behaving coherently).
- Sentinel usage: fragment branch on `uv.x < 0`; selection lines and HUD quads use `uv = [-1, -1]`; hotbar backgrounds shade 0.4 / 0.9 selected; icons sample `atlas_uv(tiles[i])` at shade 1 ✓. `HudData.tiles[i] = HOTBAR[i].tile(Face::North)` computed in `main` ✓.
- Radii/values: load radius 6 (`ensure_area`), draw radius 5 (Chebyshev), reach 6.0, FOV 75°, near 0.1, far 1000, sky `(0.45, 0.65, 0.95, 1.0)`, selection expansion 0.002, window 1280×720 — all verbatim ✓.
- Zero-normal guard: breaking allowed, placing forbidden on `normal == [0,0,0]` ✓; placement also requires Air/Water and `!block_cell_intersects_player` ✓.
- Per-frame order follows the brief (dt → ensure_area → mesh missing → remove unloaded → update → raycast → view_proj → draw) ✓. Resize 0×0 ignored in both `main` and `Renderer::resize` ✓.
- No library files modified (checksums above) ✓; `render.rs` is declared only in the binary (`mod render;` in `main.rs`), `lib.rs` untouched ✓.

## Concerns

1. **Spawn lands on a tree canopy.** The briefed spawn formula is followed literally, but with `DEFAULT_SEED` a deterministic tree's leaves occupy the spawn column: the player settles on top of the canopy at feet y=42 (surface grass at y37) facing a leaves block 0.5 m ahead, so the first view is mostly leaves until the player walks/jumps off. This is a property of the fixed formula + worldgen (both outside Task 7's editable surface), flagged for the Task 8 manual pass to confirm it feels acceptable.
2. **Observed frame pacing.** Debug-print runs showed inter-frame `dt` of roughly 26–40 ms (~25–38 fps) in both debug and release on this desktop/adapter, even after chunk meshing completed. Likely present-mode/frame-latency behaviour of the default surface config and/or integrated-GPU submission cost; not isolated, and outside this task's scope — worth a quick sanity look in Task 8's release smoke. Frame *correctness* was unaffected (no validation errors, coherent rendering and input throughout).
3. **Smoke environment interaction.** During multi-second smokes the window is foreground on the user's live desktop, and the user did interact with it in the long diagnostic runs (documented above). The deterministic verification (clean spawn screenshot at a known unchanged state, plus the final 25 s no-input smoke) was obtained despite that. All smoke processes were killed and verified gone afterwards.
