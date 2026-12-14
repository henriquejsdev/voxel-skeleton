# Task 11 report — F5 perspective cycle + third-person player model (v0.10)

## Summary

F5 now cycles `FirstPerson → ThirdPersonBack → ThirdPersonFront (selfie) → FirstPerson`
(Minecraft-Java-like), ephemeral per session (never saved). Third-person modes offset
the camera from the player eye (target 4.0, voxel-shortened), disable view bobbing,
and render the §5 wide player model in-world at the player's feet through the T8
entity texture cache, fed by a real skin image resolved with the T6 priority
(pack keys → loose `skin.png` → procedural Steve-tint skin). The three T8-review
riders landed in the same files.

## Camera math + shortening rule

- `Perspective` enum on `App` (`main.rs`), `#[default] FirstPerson`, with pure
  `next()` / `is_third_person()`. F5 arm in `handle_key` (`pressed && !event.repeat`),
  which by construction only runs with no screen open — the same guard as F3/F6.
- Pure helper `camera_distance(world, origin, dir, max_dist)`: normalizes `dir`,
  samples every 0.25 blocks up to `max_dist`, stops **one step before** the first
  sample point inside a solid cell (`Block::is_solid()` — glass/leaves shorten,
  water/air do not). Clear path ⇒ `max_dist`; wall face 2.5 ahead ⇒ 2.25 (last
  clear sample). Zero/non-finite `max_dist` ⇒ 0.
- Pure helper `perspective_camera(world, player, perspective) -> (eye, forward)`:
  - FirstPerson: `(eye_pos(), look_dir())` (frame code still uses the untouched
    `view_proj(player, …, bob_y)` path — byte-identical first-person behaviour).
  - ThirdPersonBack: `eye' = eye − look·camera_distance(world, eye, −look, 4.0)`, view forward unchanged.
  - ThirdPersonFront: `eye' = eye + look·camera_distance(world, eye, +look, 4.0)`, view forward = `−look` (yaw inverted 180°, pitch mirrored — camera looks back at the player's face).
  Frame code routes third-person through `perspective_camera` + existing
  `look_at_view_proj`; title panorama still wins first.
- Bob: phase advance **and** applied `bob_y` are both gated on
  `perspective == FirstPerson` (in addition to the existing options/ground gates),
  so third person is bob-free and re-entering first person resumes a frozen phase.

## Player model + skin-to-world-cache wiring

- `entity.rs`: new `EntityKind::PlayerWide` (§5 wide tables): 12 parts / 12 boxes —
  head, hat (deform +0.5), body, jacket (+0.25), wide right/left arms (4px) +
  sleeves (+0.25), legs at ±1.9 pivots + pants (+0.25); overlay children flattened
  onto parent pivots (ZERO poses, same rule as chicken beak). All unmirrored per
  §5. Texture 64×64. `EntityKind::ALL` deliberately stays the 4 passives (the
  player upload path is separate, below); `pack_texture_keys` documents the
  canonical `entity/player/wide/steve.png` descriptor.
- Skin resolution in `main.rs`: `resolve_player_skin_image(pack_textures)` clones
  the first non-empty image from menu's `SKIN_TEXTURE_KEYS` (wide steve → flat
  steve → wide alex → flat alex → slim steve → slim alex), else decodes
  `find_skin_file()`/`skin.png`. `upload_entity_textures` (already called at boot
  in `resumed` and on pack reload in `reload_resource_packs`) now additionally
  uploads that image via `renderer.set_entity_texture(PlayerWide, …)` and records
  its size under `(PlayerWide, false)`; with no image it uploads
  `procedural_player_skin_image()`, a coarse region-tinted 64×64 Steve skin
  (skin-tone base, hair top/back/hat, eyes at y=12, teal shirt/sleeves, blue
  pants — every sampled footprint filled opaque). The egui menu path is unchanged.
- Slim: renders through the **wide** geometry (documented) — the cached skin
  resolution carries no slim flag, matching the T6 menu decision.
- Render: per frame in third-person modes (hidden on Title/Select/Create/Loading
  backdrops; pause/inventory/death keep it), main builds
  `build_entity_layer_mesh(PlayerWide, player.pos /* feet */, player.yaw°, light, false, real_size)`
  with light sampled at the player cell and hands it to the new
  `Renderer::set_player_model`, drawn with the PlayerWide bind group on the world
  opaque pipeline. Static pose (no walk anim — 0.11). Not rendered in first person.

## Riders (T8 review)

- (a) Entity draw block moved between the opaque-chunk loop end and the
  transparent-chunk loop (`render.rs`), so foreground water/glass (no depth write,
  `Less` test) correctly blends over / occludes entities and the player model.
  Crack overlay and selection lines unchanged after transparents.
- (b) Doc warning added on `build_entity_mesh`: sheep callers must use
  `build_entity_layer_mesh` per layer (the full builder includes wool parts that
  sample the wool texture).
- (c) `yaw_ninety_rotates_front_to_east` test rewritten to actually build at
  yaw=90° and assert the pig snout/front extent (+0.9375) lands on +X (rear −0.5625
  on −X), plus the yaw-0 +Z baseline.

## TDD evidence

- Step 1 (RED): added `f5_perspective_cycle_order_and_wrap`,
  `camera_distance_free_is_max_and_wall_shortens` (free ⇒ 4.0; wall cell x=11 from
  eye x=8.5 ⇒ 2.25 ∈ [2.0, 2.5]; water cell ahead ⇒ still 4.0), and
  `perspective_front_camera_inverts_offset_and_view` (front eye +4 along look,
  view −look; back eye −4, view unchanged). Ran before implementation:
  compile failure, 20 errors (missing `Perspective`/`camera_distance`/`perspective_camera`) — RED confirmed.
- Step 2 (GREEN, after implementation): `cargo test` exit 0 —
  lib **278 passed**, bin **43 passed**, doc-tests 0 (includes new
  `player_wide_geometry_matches_section5`, procedural-skin pixel test, fixed
  yaw-90 test). `cargo build` exit 0; only pre-existing warnings (menu f32
  fallback ×3, dead variants/fields from earlier tasks).
- Two test-fixture fixes mid-run (implementation unchanged): player feet min is
  −0.015625 due to the pants +0.25 deform overshooting model y=24 (vanilla), and
  the camera-test world needed its generated terrain cleared to air.
- Smoke (best-effort): launched the debug binary, alive after 8 s, empty stderr,
  killed — boot without panic. F5 was not exercised interactively (no input
  injection); third-person rendering is covered by the pure-helper + geometry
  tests and by construction from the F6/entity paths.

## Files changed

- `src/main.rs` — `Perspective` enum/cycle, `camera_distance`, `perspective_camera`,
  `THIRD_PERSON_DISTANCE`; `resolve_player_skin_image`, `procedural_player_skin_image`,
  `fill_skin_rect`; player upload inside `upload_entity_textures`; `App.perspective`
  field (default, unpersisted); F5 handler; bob gates (advance + apply); third-person
  camera selection; per-frame player-model build + `set_player_model`; F6 preview
  match arm for `PlayerWide`; 4 new tests.
- `src/entity.rs` — `EntityKind::PlayerWide` (texture size, pack-key descriptor,
  fallback tint, `player_wide_model()` §5 tables); rider (b) doc line; rider (c)
  yaw test fix; new player geometry test; module-doc §5 note.
- `src/render.rs` — `player_model` slot + `set_player_model`
  (`EntityKind::PlayerWide` texture label); rider (a) entity-block move + player
  draw between opaque and transparent passes.
- No other files touched (`player.rs` unchanged; helpers live in `main.rs`).

## Self-review

- First-person path: `view_proj` call, bob math, and eye/fog position are the
  pre-existing code with an added `perspective == FirstPerson` conjunct that is
  true by default — behaviour unchanged in first person.
- F5 can only fire with no screen open (same routing as F3/F6), fresh press only.
- Player model, F6 preview, crack, selection, HUD all compose: preview and player
  draw sequentially in the moved block; bind group reset to the atlas group after
  each (the transparent loop re-sets its own pipeline afterwards).
- `set_player_model` is called every frame with `Some`/`None`, so no stale model
  can survive a mode/world change the way a one-shot setter could.
- Skin upload happens exactly where entity textures already refresh (boot +
  pack reload), so a pack/file change updates the third-person model live.

## Concerns

1. **Adjacent-wall camera**: if the first 0.25 step behind/ahead is solid,
   `camera_distance` returns 0 and the camera sits at the eye (model may clip
   into view). Vanilla behaves similarly (camera inside the player); accepted.
2. **Diagonal grazing**: 0.25-step point sampling can skip a corner cell grazed
   exactly between samples. This is the brief-specified stepping rule.
3. **Slim skins** render with wide arms (T6 decision, documented above); legacy
   64×32 skins keep the entity builder's documented "uniform-scale only" mapping
   (bottom-half UVs clamp at the image edge) — no conversion added.
4. **Aim unchanged**: crosshair `aim_hit` still raycasts from the player eye in
   third person (vanilla-like); the highlight may sit off the camera ray in front mode.
5. **Pants overshoot**: player mesh extends 1/64 block below feet (deform) —
   vanilla-accurate, noted in the test.
6. Double skin resolution at boot/reload (egui handle path + world-cache clone)
   — negligible one-shot cost, keeps the menu behaviour byte-identical.
7. Interactive F5/visual check not performed (headless smoke only); recommend a
   quick in-game F5 pass in a future session (especially front/selfie framing and
   skin appearance).

---

## Fix round 1 (post-review)

### Critical � real skins rendered black overlay shells

Root cause confirmed as reviewed: hat/jacket/sleeve/pants overlays are separate
inflated boxes sampling alpha-0 black texels of real skins through the blended-out
opaque pipeline (`fs_main` has no alpha discard), producing a black mannequin.

Fix (`src/render.rs` only for the draw path):
- New WGSL fragment entry `fs_main_cutout` (render.rs:145): identical sentinel
  guard, day-factor light curve and fog as `fs_main`, but samples the texture
  first and `discard`s texels with `alpha < 0.5` (vanilla cutout semantics).
- New cached pipeline `pipeline_entity_cutout` (field render.rs:218, created
  render.rs:759 via the existing `make_pipeline` helper): `vs_main` +
  `fs_main_cutout`, blend `None`, depth-write `Less` � same bind-group layout as
  the world pipelines, so all per-kind entity bind groups work unchanged.
- Both entity draws now use it: F6 preview (render.rs:1224) and third-person
  player model (render.rs:1239). Position unchanged � still between the opaque
  chunk loop and the transparent loop (rider (a) holds: foreground water/glass
  blends over entities). Chunk draws remain on `pipeline_opaque` untouched.

### Minor 1 � skin-resolve pack-branch test (main.rs:3789)

New `resolve_player_skin_image_pack_priority_and_zero_skip`: synthetic in-memory
pack map proving (a) non-empty wide/steve beats flattened steve and slim steve,
(b) a zero-size wide/steve is skipped and flattened steve then beats slim �
i.e. priority follows `SKIN_TEXTURE_KEYS` order with the zero-size guard.

### Minor 2 � PlayerWide geometry test completion (entity.rs:1082)

`player_wide_geometry_matches_section5` extended with index-based asserts for
all 12 parts (overlays share parent pivots, so pivot lookup is ambiguous):
hat/jacket pivots + jacket deform 0.25, right_sleeve (pivot/box/UV/deform),
left_arm/left_sleeve unmirrored, leg pivots �1.9 with UVs, pants deforms,
and a blanket no-mirror assertion. Test-only; the tables already matched �5.

### Minor 3 � camera/model screen-gating alignment (main.rs:3080)

The third-person camera branch now applies the same backdrop exclusion as the
player-model gate: `Title | SelectWorld | CreateWorld | Loading` keep
first-person framing (Title still takes the panorama branch first), so the
framed view no longer shifts to the third-person offset on select/create/loading
backdrops while the model was hidden there.

### Evidence

- `cargo test` exit 0: lib 278 passed, bin 44 passed (+1 new skin-priority test;
  entity geometry assertions extended inside the existing test), doc-tests 0.
- `cargo build` exit 0 (pre-existing warnings only). Boot smoke is subsumed by
  the visual run below (new pipeline creation exercised at startup, no panic,
  empty stderr).
- **Visual check � PASS (real screenshot obtained).** Ran the debug binary in a
  temp cwd (`...Temp\opencode\t11-visual`) with a `resourcepacks` junction to
  `versions\v0.3.0-menus\profiles\default\resourcepacks` (the 26.4 pack) and
  `VOXEL_WORLD=t11visual`. First attempt (30 s wait) caught the loading screen
  (6%?59%); second attempt (75 s wait, centre-click to enter play, then two
  synthetic `{F5}` SendKeys) reached gameplay and pressed F5 twice into front
  (selfie) mode. `shot-front2.png` shows the player from the front with the real
  pack Steve skin: face clearly visible (eyes/mouth, hair), teal shirt, skin-tone
  arms, blue pants � **no black shells anywhere**. `shot-play.png` (before F5)
  shows normal first-person play. Screenshots live in the temp visual dir (not
  committed); the process was killed after capture.
- Files touched this round: `src/render.rs` (cutout shader + pipeline + draw
  switch), `src/main.rs` (camera gate + skin-priority test), `src/entity.rs`
  (geometry test completion only). No other files.
