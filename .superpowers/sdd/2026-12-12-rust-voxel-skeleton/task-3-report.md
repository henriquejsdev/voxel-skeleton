# Task 3 Report — Atlas de texturas + loader de resource packs (esquema Minecraft)

## Implementation summary

Created `src/texture.rs` and `src/resourcepack.rs`; added both `pub mod` lines to
`src/lib.rs`. `block.rs`, `world.rs`, `noise.rs` untouched. No image/zip assets in the
repo (verified by glob: no `*.png`/`*.zip` files); all test packs are synthetic
(solid-color PNGs / in-memory zips) generated under per-test temp dirs.

### `texture.rs`

- Constants: `ATLAS_TILES=16`, `TILE_PX=16`, `ATLAS_W=256`, `ATLAS_H=16`;
  `AtlasImage { width, height, rgba }` (RGBA8, top row first).
- `TILE_PATHS: [Option<&'static str>; 16]` exactly per brief (grass top/side, dirt,
  stone, oak planks, oak log, oak log top, oak leaves, sand, glass,
  `block/water_still.png`, bedrock, cobblestone; 13..16 `None`).
- `generate_atlas(seed)`: deterministic per-tile patterns driven by a
  xorshift/multiply avalanche hash per pixel (seed+tiled+x+y), no external RNG.
  Grass top varied green; grass side dirt with green strip at `y<4`; dirt brown with
  specks; stone gray with 4x4-cell blotches; planks with horizontal boards, dark seams
  and staggered joints; log side vertical veins; log top growth rings + bark rim;
  leaves dark green with darker holes but **alpha 255**; sand pale speckled; glass
  near-transparent interior (alpha 18) with bright border; water blue with **alpha 180
  on every pixel**; bedrock irregular 3x3-cell grays; cobblestone 4x4 cells with dark
  mortar. Unused tiles 13..16 filled magenta (unspecified by brief).
- `atlas_uv(tile)`: half-texel inset, `v=0` at image top
  (e.g. tile 1 → u in [16.5/256, 31.5/256], v in [0.5/16, 15.5/16]). Tiles >15 clamp to 15.
- `compose_atlas(seed, &map)`: starts from `generate_atlas(seed)`; for each tile with a
  `TILE_PATHS` key in the map, crops the top-left square (`min(w,h)`) of the pack image,
  resizes nearest to 16x16, pastes over the tile. Animated strips therefore use frame 1.
- `load_atlas_override()`: tries `$VOXEL_TEXTURE_DIR/atlas.png`, then `atlas.png` next
  to the executable; first that opens is resized nearest to 256x16; all failures ⇒ `None`.
- `load_startup_atlas()`: override if present, else
  `compose_atlas(DEFAULT_SEED, &load_pack_textures(&discover_resourcepacks()))`
  (consumes `crate::world::DEFAULT_SEED` as-is). This is the T7 entry point.

### `resourcepack.rs`

- `discover_resourcepacks()`: `<exe_dir>/resourcepacks` then `./resourcepacks` (cwd
  entries last ⇒ they win). Entries: `*.zip` files (extension case-insensitive) and
  folders not starting with `.`; sorted by file name (lowercased) within each directory;
  missing directories yield empty lists, no panic. Implemented via a private
  `discover_from_dirs(&[PathBuf])` helper (also directly unit-tested, avoiding polluting
  the real cwd/exe dirs in tests).
- `load_pack_textures(packs)`: per source in order (later sources overwrite earlier).
  Folders: recursive scan of `assets/<ns>/textures/**/*.png` via `std::fs`.
  Files: read bytes, `zip::ZipArchive` over `Cursor<Vec<u8>>`, entries decoded in memory
  via `image::load_from_memory`. Key = path after `textures/`, `/`-joined and lowercased
  (e.g. `block/dirt.png`); namespace/`assets`/`textures` matched case-insensitively.
  Within each pack a stable sort processes non-`minecraft` namespaces first and
  `minecraft` last (it wins). Undecodable PNGs are skipped with `eprintln!`; invalid
  zips/packs and missing sources are skipped whole, no panic.
- `read_pack_description(source)`: reads `pack.mcmeta` from folder (fs) or zip
  (`by_name("pack.mcmeta")`, falling back to any entry ending `/pack.mcmeta`), parses
  tolerantly with `serde_json`: string `pack.description` preferred, else
  `pack.pack_format` (number → its string form; a string value is also accepted);
  any error/absence ⇒ `None`. Intended for startup logging by the caller (T7/main);
  `load_startup_atlas` itself does not log, per the brief's exact formula.

## TDD evidence

All cargo commands used the mandatory prefix
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`
with workdir `voxel-skeleton`. (PowerShell sometimes reports `Exit code: 1` alongside
cargo's stderr noise via `NativeCommandError`; the cargo `test result:` lines below are
the authoritative outcomes.)

### Stage 1 — procedural tests RED

Wrote `texture.rs` tests only (dims/length, determinism, water alpha <255 and ==180,
stone alpha ==255, leaves alpha ==255, `atlas_uv` inset/range, full `TILE_PATHS` array,
override roundtrip/resize/missing-dir) and added `pub mod texture;`.

`cargo test --lib texture` → FAIL (compile), as expected:

```
error[E0425]: cannot find function `generate_atlas` in this scope
error[E0425]: cannot find function `atlas_uv` in this scope
error[E0425]: cannot find function `load_atlas_override` in this scope
... (19 previous errors)
error: could not compile `voxel_skeleton` (lib test) due to 19 previous errors
```

### Stage 2 — procedural implementation GREEN

Implemented `generate_atlas`, `atlas_uv`, `TILE_PATHS`, constants, `AtlasImage`,
`load_atlas_override` (plus temporary `compose_atlas`/`load_startup_atlas` stubs, replaced
in stage 4). One real iteration: `image 0.25` moved `FilterType` to
`image::imageops::FilterType` (initial `use image::FilterType` failed E0432; fixed).

`cargo test --lib texture` → PASS:

```
running 6 tests
test texture::tests::generated_atlas_has_expected_dimensions ... ok
test texture::tests::generated_atlas_is_deterministic ... ok
test texture::tests::atlas_uv_within_unit_range_with_half_texel_inset ... ok
test texture::tests::tile_paths_match_block_registry_tiles ... ok
test texture::tests::water_alpha_below_opaque_and_stone_fully_opaque ... ok
test texture::tests::load_atlas_override_roundtrip_resize_and_missing_dir ... ok
test result: ok. 6 passed; 0 failed
```

The override test saves the generated atlas PNG into a unique temp dir, points
`VOXEL_TEXTURE_DIR` at it (asserts byte-identical 256x16 roundtrip), also verifies a
32x8 atlas.png resizes to 256x16, and that a nonexistent dir yields `None`; the env var
is removed after each phase and env-touching tests share a static `Mutex` lock.

### Stage 3 — pack tests RED

Created `resourcepack.rs` with stub implementations (empty results) plus tests
(a) minecraft-namespace priority in a folder pack, (b) zip pack texture + `pack.mcmeta`
description via `zip::write`, (c) later pack overrides earlier, (d) `compose_atlas`
end-to-end (magenta on tile 2, procedural preserved on tile 3), (e) 32x32 square and
16x64 animated strip compose to a 256x16 atlas, (f) garbage zip + corrupt PNG + missing
source skipped without panic; plus extras: folder `pack.mcmeta` format-fallback /
non-string description / invalid JSON / absent, discover sorting+filtering+missing-dir
tolerance, and lowercase key normalization (`Block/Dirt.PNG` → `block/dirt.png`).
Also added pure-map `compose_atlas` tests and a `load_startup_atlas` dims test to
`texture.rs`, and `pub mod resourcepack;` to `lib.rs`.

`cargo test --lib resourcepack` → FAIL, 0 passed / 9 failed (functional, e.g.
"dirt texture must be loaded", `left: []` for discover, `None` vs `Some("15")`):

```
test result: FAILED. 0 passed; 9 failed; 0 ignored; 0 measured; 27 filtered out
```

### Stage 4 — resourcepack + compose/load_startup GREEN

Implemented `resourcepack.rs` for real and replaced the texture stubs with the real
`compose_atlas` (crop+nearest resize+paste) and `load_startup_atlas`.

`cargo test --lib` → PASS (also repeated a second time, same result, confirming
env-var test stability under parallel execution):

```
running 36 tests
... (all block/noise/world/texture/resourcepack tests ok)
test result: ok. 36 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

New tests in this task: 8 in `texture.rs`, 9 in `resourcepack.rs` (36 total in lib).

## Files changed

- Created: `src/texture.rs` (implementation + 8 tests)
- Created: `src/resourcepack.rs` (implementation + 9 tests)
- Modified: `src/lib.rs` (added `pub mod resourcepack; pub mod texture;`)
- Created: this report. No other files modified; `block.rs`/`world.rs`/`noise.rs` untouched.

## Self-review vs the interface list

- **Tile index ↔ path alignment with T1** — verified tile by tile against
  `Block::tile()`: 0 grass top, 1 grass side, 2 dirt (also grass bottom), 3 stone,
  4 planks, 5 log side, 6 log top, 7 leaves, 8 sand, 9 glass, 10 water, 11 bedrock,
  12 cobblestone; `TILE_PATHS` matches exactly (`water_still.png` per brief), 13..16 `None`.
  A full-array equality test guards this.
- **Override precedence** — `load_atlas_override` beats packs in `load_startup_atlas`;
  env-dir candidate beats exe-dir candidate; cwd packs beat exe packs (order);
  later packs beat earlier packs; within a pack, `minecraft` namespace beats others.
  Cross-pack, pack order dominates namespace (a later pack's non-minecraft texture
  overwrites an earlier pack's minecraft one) — the literal reading of the brief.
- **Compose semantics** — top-left square crop + nearest resize to 16x16; verified for
  32x32 squares and 16x64 strips (first frame), atlas stays 256x16.
- **Key normalization** — path after `textures/`, `/` separators, lowercased; tested
  with mixed-case folder/zip-style names; matches `TILE_PATHS` keys exactly.
- **Corrupt-input tolerance** — garbage zip, corrupt PNG, missing pack path, missing
  `pack.mcmeta`, invalid JSON, missing discover dirs: all skipped/`None`, no panics.
- **Determinism** — same seed ⇒ identical bytes (tested); different seed ⇒ different grain.
- **No Mojang assets** — repo contains no PNG/ZIP files; tests synthesize solid colors.

## Concerns / judgment calls on unspecified points (flagged, not silent)

1. `atlas_uv` clamps tile indices >15 to tile 15 (brief only defines in-atlas tiles);
   valid tiles 0..15 follow the half-texel formula exactly.
2. `load_atlas_override`: if the env-dir candidate exists but fails to open, it falls
   through to the exe-dir candidate before returning `None` (brief: "procura X e depois Y").
3. `read_pack_description` also accepts a *string* `pack_format` (brief specifies number);
   string `description` still preferred; non-string descriptions fall back to format.
4. Unused tiles 13..15 are filled solid magenta in the procedural atlas (unspecified).
5. `load_startup_atlas` does not itself log pack descriptions; `read_pack_description`
   is provided for the caller (T7/main) to log at startup, per the brief's exact formula.
6. If exe dir == cwd, `discover_resourcepacks` lists both copies (idempotent overwrite).
7. Discover sorting is by lowercased file name within each directory (brief: "por nome").

None of these affect the binding contract (`TILE_PATHS`, signatures, key normalization,
compose semantics, `load_startup_atlas()`); items 1–3 are the only behavior extensions
beyond the letter of the brief, each strictly more tolerant than specified.
