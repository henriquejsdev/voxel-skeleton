# Task 2 report — Fiação de packs (v0.7 pack-gui)

## Summary
Implemented exactly the T2 brief in the four permitted files: filtered/ordered
pack loading (`order_and_filter_packs`, HUD needed-keys, filtered startup
loader with delegating wrappers), atlas reload at runtime
(`Renderer::reload_atlas` + `show_crosshair` draw parameter), and main wiring
(options-filtered boot atlas, `pack_infos` cache, `ResourcePacksChanged`
reload handler, `OpenResourcePacksFolder`, HUD 3D/sprite coordination).
No other source files were touched (`menu.rs` was only read to verify the
pinned T1 contracts).

## TDD evidence
- Step 1 (RED tests first): added four `order_and_filter_packs` tests to
  `src/resourcepack.rs` (disable removes only the named pack; explicit order
  reverses discovery; unlisted packs follow preserving relative order;
  duplicate name in `order` does not duplicate the pack).
- Step 2 (RED confirmed): `cargo test --lib resourcepack` failed to compile
  with `error[E0425]: cannot find function 'order_and_filter_packs'` ×4
  (exit 1), as expected before implementation.
- Retry / T1 landing protocol: at start, `menu.rs` had no T1 contracts yet.
  `resourcepack.rs`/`texture.rs`/`render.rs` were implemented against the
  pinned signatures. Before wiring `main.rs`, a re-grep showed T1 had landed
  with exactly the pinned signatures (`HudSprites`, `hud_sprites_from_pack`,
  `GameMenu::new(..., gui_buttons, hud_sprites)`, `set_hud_sprites`/
  `set_gui_buttons`/`hud_sprites()`, `ResourcePacksChanged{disabled,order}`,
  `OpenResourcePacksFolder`, `PackInfo{name,description,enabled}`,
  `MenuUiState.packs`, `GameOptions.disabled_packs/pack_order`), so no
  wait-and-retry cycles or `NEEDS_CONTEXT` were needed. The full test/build
  runs printed cargo's "Blocking waiting for file lock on build directory"
  (parallel agent) and then completed successfully on that same invocation.
- Step 6 (GREEN): `cargo test --lib resourcepack` → 18 passed (incl. the 4
  new tests). Full `cargo test` → 211 lib tests + 20 bin tests passed,
  0 failed. `cargo build` → exit 0 (only 2 pre-existing-style warnings in
  `src/menu.rs`, not in touched files).

## Files changed
- `src/resourcepack.rs` — `HUD_TEXTURE_KEYS` (9 keys: crosshair, hotbar,
  hotbar_selection, heart/container|full|half, food_empty|half|full) added to
  `needed_texture_keys()`; `pub fn order_and_filter_packs(Vec<PathBuf>,
  &[String], &[String]) -> Vec<PathBuf>` (filters by lossy `file_name`,
  explicit order first with duplicate order names ignored after first
  occurrence, remaining packs stable in discovery order); 4 new tests.
- `src/texture.rs` — `pub fn load_startup_atlas_and_packs_filtered(&[String],
  &[String]) -> (AtlasImage, HashMap<String, DynamicImage>)`: `atlas.png`
  override still short-circuits with an empty map; otherwise discover →
  `order_and_filter_packs` → load map → compose. `load_startup_atlas_and_packs()`
  delegates with empty lists; `load_startup_atlas()` delegates likewise.
- `src/render.rs` — `Renderer::draw` gained trailing `show_crosshair: bool`
  (crosshair quads only generated when true; hotbar still follows
  `show_hud`); `pub fn reload_atlas(&mut self, &Device, &Queue, &AtlasImage)`
  recreates the atlas texture and the atlas bind group reusing the stored
  bind-group layout/sampler/uniform buffer/pipelines (crack texture/bind
  group untouched). Atlas-texture creation factored into `make_atlas_view`
  shared by startup and reload; `bind_group_layout`/`atlas_sampler` stored
  on `Renderer`.
- `src/main.rs` — boot loads options in `App::new` (before the atlas in
  `resumed`), runs `load_startup_atlas_and_packs_filtered(&disabled_packs,
  &pack_order)`, builds both `gui_buttons` and `hud_sprites` from the same
  map, passes both to `GameMenu::new`; `App.pack_infos: Vec<PackInfo>` cache
  built at boot via `build_pack_infos` (name = lossy `file_name`, description
  via `read_pack_description`, `enabled` = not in `disabled_packs`, display
  order = pack order then discovery, disabled packs included), passed to
  `MenuUiState.packs` each frame as a clone with no disk reads;
  `ResourcePacksChanged` → `reload_resource_packs` (updates
  `options.disabled_packs/pack_order`, persists `options.json`, rebuilds
  cache, reloads filtered/ordered packs, recomposes atlas,
  `renderer.reload_atlas`, `set_gui_buttons`/`set_hud_sprites` from the new
  map, logs completion); `OpenResourcePacksFolder` →
  `open_resource_packs_folder` (first existing of `<exe_dir>/resourcepacks`,
  `./resourcepacks`, opened in Explorer; if none, logs and opens nothing,
  never panics); HUD coordination per brief (`hud_active =
  hud_sprites().hotbar.is_some()`, `show_hud_3d = screen().is_none() &&
  !hud_active`, `show_crosshair_3d = show_hud_3d &&
  hud_sprites().crosshair.is_none()`, both passed to `draw`, highlight still
  gated by screen only).

## Self-review
- Brief checklist mapped 1:1: needed-keys (9/9 exact strings), filter/order
  semantics incl. duplicate-order handling, filtered loader delegation and
  override short-circuit, `reload_atlas` signature, `show_crosshair` last
  draw parameter, boot-filtered atlas from pre-loaded options, same-map
  GUI+HUD sprite construction, cache built only at boot/`ResourcePacksChanged`
  and cloned into `MenuUiState` (no per-frame disk reads), reload handler
  order (options → persist → atlas reload → menu sprites → log), folder-open
  candidate order and no-create/no-panic behaviour, HUD flag formulas verbatim.
- No stale call sites: grep confirms no remaining 8-arg `draw` calls or
  unfiltered startup calls in touched files.
- Borrow/ownership: reload clones `Device`/`Queue` arcs before mutably
  borrowing the renderer; sprite rebuild happens regardless of renderer
  presence, so menu sprites stay consistent even if a reload fires early.

## Smoke test
Boot of `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` with
`VOXEL_WORLDS_DIR` set to a fresh temp dir, `VOXEL_WORLD`/`VOXEL_TEXTURE_DIR`
unset, cwd = temp root: process alive after 8 s at the title, clean exit via
`CloseMainWindow`, 0 `voxel-skeleton` processes afterwards, 0 files persisted
anywhere under the temp root (worlds dir empty, no `options.json`), and the
real saves locations (`voxel-skeleton\saves`, target `debug\saves`) unchanged
(absent before and after). Smoke temp root removed afterwards.

## Concerns
- egui-side atlas texture: `GameMenu` has no setter to refresh its internal
  atlas `TextureHandle` after a runtime reload (T1 pinned only
  `set_gui_buttons`/`set_hud_sprites`), so egui-drawn atlas icons (e.g. HUD
  sprite-hotbar slot icons) keep showing the boot-time composed atlas until
  restart, while the 3D renderer does reload. This matches the brief's pinned
  handler list exactly; flagged for the integrator/T3.
- Atlas reload via the filtered loader still honours the brief's
  short-circuit: with an `atlas.png` override present the override atlas is
  reloaded and the pack map is empty (sprites fall back procedurally).
- `cargo fmt --check` could not run (rustfmt component not installed for this
  toolchain); touched code was hand-formatted to the surrounding style and
  compiles warning-free in the four touched files (the 2 build warnings are
  in `menu.rs`).
- `OpenResourcePacksFolder` Explorer launch was not exercised interactively
  during smoke (would open a window); the candidate search is `is_dir`-
  guarded and both outcomes only log, so no panic path exists.
