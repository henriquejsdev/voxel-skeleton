# Task 6 (menu/loader part) — player skin doll: report

Scope honored: `src/main.rs` was **not** touched (another agent's review is
reading it). Only `src/menu.rs` and `src/resourcepack.rs` changed. The
boot/reload wiring is the integrator follow-up snippet at the bottom.

## Summary

- `resourcepack.rs`: `needed_texture_keys` now also keeps 6 player-skin
  keys (`SKIN_TEXTURE_KEYS`), so folder/zip packs actually deliver a skin
  to the menu instead of the loader filtering it out.
- `menu.rs`: new skin API (`skin_from_pack`, `skin_texture_from_image`,
  `load_skin_file`, `find_skin_file`, `GameMenu::set_skin` + `skin` field),
  a pure skin-layout region→UV table (`SkinPart`/`SkinFace`,
  `skin_face_rect_px`, `skin_face_uv`), and a textured 3/4 doll mesh
  (`build_skin_doll_mesh`) painted by `paint_paper_doll` when a skin is
  present. Without a skin (`None`) the painted fallback doll is unchanged
  (same black model rect, same ground shadow, same part rects/colors —
  only the shadow fill moved above the skin branch, painter order kept).

## Which pack path was used

The research report §2 does **not** confirm a bare
`entity/player/steve.png` pack entry. §2.1 (line 53, jar) lists
`entity/player/wide/{steve,alex,…}.png` and the same 9 under `slim/`;
§2.2 (line 67, the clone pack `minecraft-assets-26.4.zip`) lists
`player/wide/steve.png` (+8 more skins) and `player/slim/steve.png`,
under the `textures/entity/` prefix. Keys in this loader are the path
after `textures/`, so the entry that actually resolves in the pack is
**`entity/player/wide/steve.png`** — that is the primary key used.
To also honor the brief's literal spelling and cover unnested packs,
the kept/tried key list is (priority order, both files):

1. `entity/player/wide/steve.png` (report §2.2 — real pack path)
2. `entity/player/steve.png` (brief literal)
3. `entity/player/wide/alex.png` (report §2.1/§2.2 — alex confirmed)
4. `entity/player/alex.png` (brief literal alex)
5. `entity/player/slim/steve.png`, 6. `entity/player/slim/alex.png`

`resourcepack.rs:133` (`SKIN_TEXTURE_KEYS`, wired into
`needed_texture_keys` at line 161) and `menu.rs:330`
(`pub const SKIN_TEXTURE_KEYS`, tried in order by `skin_from_pack`,
menu.rs:369) mirror each other — the lib loader cannot see the bin's
const and vice versa, both comments cross-reference.

## Region table source

All rects are from `entity-models-report.md` §5 (64×64, [jar-constants]):

- Face-rect formula: §1 lines 29–38 (front=NORTH, right=EAST 3rd
  segment, left=WEST 1st, top=UP).
- Wide face table: line 154 head, 156 body, 158 right_arm, 160
  left_arm, 162 right_leg, 164 left_leg. Implemented verbatim in
  `skin_face_rect_px` (menu.rs:447) for all 6 parts × 6 faces.
- Slim arm rows: lines 171–174 (used only for the decision below).
- Pivots/boxes: lines 131 (head pivot (0,0,0), box (−4,−8,−4)/(8,8,8)),
  133 (body (−4,0,−2)/(8,12,4)), 135 (right arm pivot (−5,2,0), wide
  box (−3,−2,−2)/(4,12,4)), 137 (left arm pivot (5,2,0), box
  (−1,−2,−2)/(4,12,4), mirror=false), 139 (right leg pivot
  (−1.9,12,0), box (−2,0,−2)/(4,12,4)), 141 (left leg pivot (1.9,12,0),
  mirror=false). Encoded in `SKIN_DOLL_PARTS` (menu.rs, after
  `skin_face_uv`): model x −8..8, y −8..24 (32 units tall) mapped onto
  the existing doll rect (texture 30,12,39,60 of the panel).

Doll rendering (`build_skin_doll_mesh`, menu.rs:556): documented 3/4
approximation — per part, front face (white tint) + right-side
parallelogram on the front's right edge (EAST segment, gray 204 =
×0.8, slant dz×0.45 right / dz×0.20 up), plus the head-top face above
the head front (white). Painter order: legs, torso, arms, head.
Overlay layers (hat/jacket/sleeves/pants) are not drawn. Face segments
are blitted as laid out in the texture; no per-face U flip (report:
left arm/leg mirror=false).

UV normalization: `skin_face_uv` (menu.rs:501) scales the 64-space
rect by `size/64` then divides by the real texture size (from
`TextureHandle::size_vec2()`), so HD 128×128 skins yield identical
normalized UVs to 64×64 (regions are proportional). Size 0 falls back
to 64.

## Slim decision: wide-only (recorded)

Vanilla slim-ness is model metadata (`PlayerModelType`), not
recoverable from skin pixels or an egui `TextureHandle`, and
`set_skin(Option<TextureHandle>)` carries no slim flag — so there is
no documented pixel rule to detect a 3px arm from the handle alone.
Decision: **wide always**. A slim skin renders through the wide arm
rects (arms at wide 4-unit width, sampling the unused 4th column,
report §5 slim note line 144). `skin_from_pack` also prefers wide
steve over slim steve when a pack ships both. Documented in the
`skin_face_rect_px` doc comment.

## TDD evidence

Build env for every command:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`
(workdir `voxel-skeleton`).

1. RED (Step 1 test written first, in menu.rs tests):
   `cargo test --bin voxel-skeleton skin_face_rects_match_research_player_layout`
   → FAIL, 29 errors E0433/E0425 (`SkinPart`/`SkinFace`/`skin_face_uv`/
   `build_skin_doll_mesh` not found). Tests added:
   `skin_face_rects_match_research_player_layout` (head front/top/right,
   torso front, both arm fronts, both leg fronts vs §5),
   `skin_face_uv_normalizes_by_real_texture_size` (64 and HD 128),
   `skin_doll_mesh_has_front_side_and_head_top_quads` (13 quads,
   white front vs gray-204 side, UVs in [0,1]).
2. First GREEN attempt caught a real bug in my UV formula (dividing
   64-space px by the real 128 size halved HD UVs):
   `skin_face_uv_normalizes_by_real_texture_size` FAILED
   (`left: [[0.1 0.1]-[0.2 0.2]] right: [[0.1 0.1]-[0.1 0.1]]`)
   → fixed to scale-then-divide; test then passes.
3. The new resourcepack test initially missed `pixel()` x/y args
   (4× E0061) → fixed, reran.
4. GREEN:
   - `cargo test --bin voxel-skeleton` → **34 passed; 0 failed**
     (incl. the 3 new skin tests).
   - `cargo test --lib resourcepack` → **23 passed; 0 failed**
     (incl. new `folder_and_zip_pack_skin_textures_are_kept`:
     wide steve + flattened steve kept from folder pack, wide/flattened
     alex kept from zip pack, unlisted `wide/noor.png` excluded).
   - `cargo build` → **EXIT=0**, `Finished dev profile`. Warnings
     include the expected pre-wiring dead_code for `set_skin`/`skin`
     (menu.rs:1040/1044) — not suppressed, per instructions.
   - `cargo fmt` unavailable on this toolchain
     (`cargo-fmt.exe is not installed for the toolchain
     'stable-x86_64-pc-windows-gnu'`) — formatting matched by hand.

## Files changed

- `src/resourcepack.rs` — `SKIN_TEXTURE_KEYS` (line 133) + one
  `keys.extend(...)` in `needed_texture_keys` (line 161) + doc words +
  `folder_and_zip_pack_skin_textures_are_kept` test (line 1002).
- `src/menu.rs` — skin loaders/table/mesh after
  `container_sprites_from_pack` (`SKIN_TEXTURE_KEYS` :330,
  `skin_texture_from_image` :358, `skin_from_pack` :369,
  `load_skin_file` :386, `find_skin_file` :393, `SkinPart`/`SkinFace`,
  `skin_face_rect_px` :447, `skin_face_uv` :501, `SKIN_DOLL_PARTS`,
  `build_skin_doll_mesh` :556); `skin` field (:917) + init `None`
  (:986) + `set_skin`/`skin` (:1040/:1044); call site (:3070);
  `paint_paper_doll(..., Option<&TextureHandle>)` (:3818) with the
  textured branch after the shared shadow; 3 tests.
- `src/main.rs` — **untouched** (integrator snippet below).

## Exact integrator wiring (main.rs, boot + reload)

Add to the `use menu::{...}` import (main.rs:12–15):
`find_skin_file, load_skin_file, skin_from_pack, skin_texture_from_image,`

Boot — after the `container_sprites` line (~2825, next to
`gui_buttons_from_pack(&self.egui_ctx, &pack_textures)`), and
`menu.set_skin(skin);` right after `menu.set_block_models(...)`
(~2839):

```rust
let skin = skin_from_pack(&self.egui_ctx, &pack_textures).or_else(|| {
    find_skin_file()
        .and_then(|p| load_skin_file(&p))
        .and_then(|img| skin_texture_from_image(&self.egui_ctx, &img))
});
menu.set_skin(skin);
```

Reload — same `let skin = ...` after the `container_sprites` line in
`reload_resource_packs` (~1464), and `menu.set_skin(skin);` inside the
`if let Some(menu)` block after `menu.set_container_sprites(...)`
(~1469):

```rust
let skin = skin_from_pack(&self.egui_ctx, &pack_textures).or_else(|| {
    find_skin_file()
        .and_then(|p| load_skin_file(&p))
        .and_then(|img| skin_texture_from_image(&self.egui_ctx, &img))
});
menu.set_skin(skin);
```

Semantics: pack skin first (wide steve → flattened steve → alex →
slim…), else loose `skin.png` (exe dir first, then cwd — same order as
`open_resource_packs_folder`), else `None` → painted doll. NEAREST
upload in all paths; the skin file search lives in menu
(`find_skin_file`) so main stays at the 5 lines above per site.

## Concerns

- No in-game visual check (headless test env): mesh/UV tests are pure.
  The integrator should eyeball the inventory doll once with a real
  pack skin — especially front-face orientation (eyes segment) and
  whether any right-arm/leg mirroring is wanted (none applied; see
  report §5 mirror notes).
- Wide-only by decision (above): slim file skins (e.g. a user's slim
  `skin.png`) will show slightly stretched arms.
- Legacy 64×32 skins are not converted (report §5 line 178: the
  64×64 layout is hardcoded in vanilla); a 64×32 `skin.png` would map
  wrong through the 64-space table.
- The doll is a fixed-slant 3/4 approximation, not a projection:
  side faces may be partially covered by neighboring fronts (by
  design, painter order), and overlay layers (hat, jacket, sleeves,
  pants) are skipped — base skin only.
- `set_skin`/`skin` dead_code warnings are expected until the
  integrator snippet lands.
- Sibling mid-write noise was seen once during testing (a transient
  lib compile error in an unrelated file); reruns were green — worth
  a final full `cargo test` at integration time.

## Wiring (main.rs)

Applied per the snippet above (only `src/main.rs` touched in this
dispatch; `menu.rs`/`resourcepack.rs` read-only). Delta vs the plan:
line numbers drifted since the plan was written (sibling work landed
in main.rs), and `GameMenu::new` (menu.rs:955) does **not** take a
skin argument — its last parameter is `container_sprites` — so both
sites use the setter right after/inside the existing setter block,
matching `set_block_models`, exactly as the plan's fallback said.
At reload the setter sits after `set_block_models` (the plan said
after `set_container_sprites`; order among setters is inert).

Exact lines changed in `src/main.rs`:

- Import (lines 12–15): added `find_skin_file, load_skin_file,
  skin_from_pack, skin_texture_from_image` to `use menu::{...}`.
- Reload (`reload_resource_packs`, ResourcePacksChanged path):
  - lines 1466–1470: `let skin = skin_from_pack(&self.egui_ctx,
    &pack_textures).or_else(|| { find_skin_file()
    .and_then(|p| load_skin_file(&p))
    .and_then(|img| skin_texture_from_image(&self.egui_ctx, &img)) });`
    immediately after `container_sprites_from_pack` (line 1465).
  - line 1477: `menu.set_skin(skin);` inside the `if let Some(menu)`
    block, after `menu.set_block_models(...)`, alongside
    `set_atlas`/`set_gui_buttons`/`set_hud_sprites`/
    `set_container_sprites`.
- Boot (surface/device setup, after `load_startup_atlas_and_packs_filtered`):
  - lines 2871–2875: same `let skin = ...` expression after
    `container_sprites_from_pack` (line 2870).
  - line 2890: `menu.set_skin(skin);` immediately after
    `menu.set_block_models(self.block_models.clone());` following
    `GameMenu::new(...)` (line 2882).

skin.png search order implemented: pack first
(`skin_from_pack` over the freshly loaded `pack_textures` map — wide
steve → flattened steve → wide/flattened alex → slim steve/alex);
else the file fallback via menu's `find_skin_file` (menu.rs:393):
`<exe_dir>/skin.png` first, then `./skin.png` (cwd) — the same
exe-first-then-cwd root order as the "Abrir pasta" /
resourcepacks discovery (`open_resource_packs_folder`, exe-side
`resourcepacks` before `./resourcepacks`); decoded by
`load_skin_file` and uploaded NEAREST by `skin_texture_from_image`;
else `None` → painted fallback doll. No new path logic was written in
main.rs — the reusable helper already exists in menu.rs from part 1,
so main only calls it. (Note: the file is searched in the exe dir /
cwd themselves, not inside the `resourcepacks/` subfolder.)

Evidence (build env as above, workdir `voxel-skeleton`):

- `cargo test` (full crate) → **lib 263 passed, bin 34 passed,
  doc-tests 0; TEST_EXIT=0**.
- `cargo build` → **BUILD_EXIT=0**, `Finished dev profile`
  (4 warnings; `set_skin` is now used — remaining dead-code is the
  pre-existing `skin()` getter / `container_sprites()` getter pattern).
- No sibling mid-write failures on rerun.

Remaining concern: still no in-game visual check of the textured doll
(headless env) — worth one eyeball with a real pack/`skin.png`.

## Hardening pass

Review Minors only — tests/docs/dedup, no behavior change. Touched
only `src/menu.rs` and `src/resourcepack.rs`.

1. **Table-driven 36-rect test** (`src/menu.rs:4849`,
   `skin_face_rects_match_research_player_layout`): replaced the 8
   hand asserts with a 36-entry table (6 parts × top/bottom/front/
   back/left/right), transcribed from entity-models-report.md §5
   wide table lines 154 (head), 156 (body), 158 (right_arm), 160
   (left_arm), 162 (right_leg), 164 (left_leg); loop asserts each
   rect with a `Part/Face` message and the table length is pinned
   at 36. Values match the implementation table (no implementation
   change was needed — transcription agreed).
   Resourcepack retention test extended
   (`src/resourcepack.rs:1018`,
   `folder_and_zip_pack_skin_textures_are_kept`): folder pack now
   also writes+asserts `entity/player/slim/steve.png` (CYAN) and
   `entity/player/slim/alex.png` (BLUE); zip pack likewise
   (slim steve MAGENTA, slim alex RED).
2. **Dedup `SKIN_TEXTURE_KEYS`**: single definition now
   `pub const SKIN_TEXTURE_KEYS` in
   `src/resourcepack.rs:136` (was private; doc updated to state
   single-source + priority order). `src/menu.rs:328` replaces its
   own copy with
   `pub use voxel_skeleton::resourcepack::SKIN_TEXTURE_KEYS;` —
   the bin *can* import the lib const (`lib.rs:10 pub mod
   resourcepack`), so no structural blocker. The re-export (rather
   than a plain import) is required because `main.rs:17` imports
   `menu::SKIN_TEXTURE_KEYS` (used by `resolve_player_skin_image`,
   main.rs:288) — that path still resolves, with identical content
   and order. Note the established `CONTAINER_TEXTURE_KEYS` pattern
   (resourcepack.rs:121) is actually private const + literal strings
   duplicated in menu.rs, so SKIN now deliberately goes one step
   further (pub const + re-export); container was left untouched.
3. **64×32 doc** (`src/menu.rs:377`, on `load_skin_file`): one-line
   note — classic 64×32 skins are not converted: they decode and
   upload as-is, so the 64×64-layout UVs sample misaligned rows
   (no fallback triggered). That is the actual behavior
   (`skin_face_uv` normalizes proportionally; nothing rejects or
   converts a 64×32 image).

Evidence (same build env, workdir `voxel-skeleton`):

- `cargo test` (full game crate) → **lib 278 passed, bin 43 passed,
  doc-tests 0; TEST_EXIT=0** (counts moved since the wiring section
  due to sibling work; no failures, no rerun needed).
