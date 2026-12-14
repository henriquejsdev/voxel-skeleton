# F5 report (continued) — world textures (dirt side) and sky (crack, sun, moon, clouds)

Status: COMPLETE. This report was consolidated after a server restart cut the
first F5 agent off mid-reply. Its edits were already on disk
(`src/texture.rs` 17:33, `src/render.rs` 17:25) and a draft report existed;
this version re-verifies every claim against the real 26.4 pack and the
current tree, and records what actually happened.

## What the interrupted agent had done (verified on disk)

All of the F5 source work, in `src/texture.rs` + `src/render.rs` only:

- Dirt-side fix: tile 1 (grass-block side, the side that is mostly dirt) is
  no longer biome-tinted itself; the grayscale
  `block/grass_block_side_overlay.png` mask is tinted with `GRASS_TINT` and
  **alpha-blended** over the side (vanilla's second layer), instead of the
  old double-tint + multiply that produced the dark seams / brick-like
  lines along the grass-dirt fringe. Dirt block itself (tile 2,
  `Block::Dirt.tile == 2` for all faces) is a straight pack paste.
- Crack: `render.rs` no longer generates its own crack art. `texture.rs`
  composes a 160x16 strip (10 stages x 16 px) inside `AtlasImage.aux`
  (`AuxTextures`), taking each `block/destroy_stage_N.png` from the pack when
  present and keeping the procedural walk for any missing stage. The stage
  layout and half-texel-inset UVs (`crack_stage_uv`) are unchanged.
- Sky: new `fs_sky` fragment entry (`texture * shade`, no light curve, no
  fog), `pipeline_sky`, a REPEAT sampler, and per-billboard bind groups.
  Sun and moon are camera-facing quads orbiting with `time_of_day`
  (`celestial_dirs`, 24 000-tick day, tilted orbit), pack art converted from
  its opaque black background to alpha by luminance. Clouds are a flat
  8x8-grid layer at camera + 96, world-anchored UVs at 12 world units per
  texel, edge fade, dimmed by daylight.

## What I completed this round

No source edits were needed: nothing in the two files was broken, incomplete
or untested (I did not restart or revert anything). I verified instead of
trusting the draft report, then consolidated it here:

- Re-ran the full suite: `cargo test` green (counts below).
- Verified all pack entries in `..\resourcepacks-shared\
  minecraft-assets-26.4.zip` (read-only listing) and decoded the relevant
  PNGs to check the pixel-level assumptions the code makes:
  - `block/dirt.png` 16x16 fully opaque (nothing to seam).
  - `block/grass_block_side.png` already green on top (row 0 =
    126,190,84) -> the old tint was indeed the bug.
  - `block/grass_block_side_overlay.png` alpha 0..255 (a mask, 45 opaque /
    211 transparent texels) -> alpha blend is the right composite.
  - `environment/celestial/sun.png` 32x32 fully opaque, corner (0,0) black,
    centre (255,255,217) -> luminance-to-alpha is required and correct.
  - `environment/celestial/moon/full_moon.png` 32x32 fully opaque, black
    corners, centre (175,184,204).
  - `environment/clouds.png` 256x256 with real alpha (18 103 opaque /
    47 433 transparent) -> REPEAT + alpha blending works.
  - `block/grass_block_top.png`, `block/oak_leaves.png` grayscale (biome
    tint correct); `block/water_still.png` 16x512 animated strip (frame 0
    is used by the square crop).
- Confirmed the needed-keys wiring survived the current resourcepack.rs
  (`resourcepack.rs:185` still extends `texture::AUX_TEXTURE_KEYS`).

## Pack entries verified (26.4 zip, wrapper prefix `minecraft-assets-26.4/`)

- `assets/minecraft/textures/block/destroy_stage_0.png` .. `destroy_stage_9.png`
- `assets/minecraft/textures/environment/celestial/sun.png`
- `assets/minecraft/textures/environment/celestial/moon/full_moon.png`
  (the zip ships 8 phase files under `moon/`; there is no
  `moon_phases.png`, so the full moon is used for every phase)
- `assets/minecraft/textures/environment/clouds.png`
- `assets/minecraft/textures/block/dirt.png`,
  `grass_block_side.png`, `grass_block_side_overlay.png`

No Mojang asset is embedded: everything resolves at runtime from the user's
pack, and any missing key keeps the procedural fallback.

## Deferred to main.rs (owned by another agent)

None remaining. The previously deferred line has landed:
`main.rs:4516` calls `renderer.set_time_of_day(self.time_of_day);` right after
`set_sky_color`, and `main.rs:4842` calls `renderer.set_camera_pos(camera_pos);`
(both required for the sky). The projection far plane is 1000
(`main.rs:2177`), so the 100-unit celestial billboards are inside it. If
main.rs is refactored, keep those two calls.

## Tests

Full `cargo test` (CARGO_TARGET_DIR=C:\Users\atale\voxel-target): exit 0,
`304 passed` (lib) + `91 passed` (bin) + 0 doc tests, 0 failed.
Per module: `texture::` 29 tests, `render::` 11 tests (they include the
crack-strip layout/growth, pack destroy stages landing per column, missing
stage keeping procedural, pack sun/moon/clouds, black-surround clearing,
dirt-side untinted + overlay blend, crack stage UV insets, celestial
directions, camera basis, billboard extents, cloud plane).

## Concerns / notes

- No GPU in this environment: `fs_sky` and the sky pipelines are validated by
  naga only at runtime, not smoke-tested on hardware. It is four lines
  reusing existing bindings/varyings.
- Moon phase is always the full moon (no `moon_phases.png` in the pack; the 8
  individual phase files exist but phase cycling is not implemented).
- Clouds do not drift with time (world-anchored UVs); adding drift is a
  one-term UV offset in `cloud_plane_vertices` when the clock is available
  there.
- The cloud layer is camera-relative (camera + 96), a simplification of
  vanilla's fixed world height.
- Old packs with a grayscale `grass_block_side.png` and no overlay will show
  an untinted fringe; that matches vanilla layer semantics (the overlay is
  the tintable layer).
