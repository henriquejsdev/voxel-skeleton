# Fix: resource-pack loader tolerates wrapper folders (GitHub-zip packs)

Date: 2026-12-13. Scope: `src/resourcepack.rs` only (+ snapshot recopy/manifest, see below).

## Diagnosis

User placed `minecraft-assets-26.4.zip` (entries prefixed
`minecraft-assets-26.4/assets/minecraft/textures/...`) in
`versions/v0.3.0-menus/profiles/default/resourcepacks/` and textures did not load.

Root causes confirmed in `src/resourcepack.rs` (pre-fix):

- `parse_namespace_and_key` (~line 149) required `parts[0]=="assets"` and
  `parts[2]=="textures"`, so any wrapper folder prefix made every entry reject.
- `collect_folder_pack_textures` only walked `<root>/assets`, so folder packs
  with a wrapper subfolder were empty too.

## Changes

File: `voxel-skeleton/src/resourcepack.rs`

1. `parse_namespace_and_key` (line 146): segment search instead of fixed
   positions. Finds the first index `i` where `parts[i]=="assets"`
   (case-insensitive), `parts[i+2]=="textures"` (case-insensitive),
   `i+3 < len`, last part ends `.png`; namespace = `parts[i+1]` lowercased
   (non-empty required — empty candidate segments are skipped and the search
   continues), key = `parts[i+3..]` joined with `/` and lowercased. Returns
   `None` if no such segment. Tolerates a single wrapper folder and deeper
   nesting; still handles the existing `Assets/Minecraft/textures/Block/Dirt.PNG`
   case (case-insensitive segments, `.PNG` accepted, key normalized).
2. `collect_folder_pack_textures` (line 200): walks the whole pack root
   (`walk_png_files(root, ...)`) instead of only `<root>/assets`; missing root
   ⇒ empty. Decode-skip `eprintln!` behavior and deterministic ordering
   (sort by relative slash path) unchanged. Zip path goes through the same
   `parse_namespace_and_key`, so zips needed no other change.
3. Tests (existing style/helpers, `TempDir`/`make_zip`/`write_png`):
   - `zip_pack_with_wrapper_folder_loads_textures` (line 543): zip entry
     `minecraft-assets-26.4/assets/minecraft/textures/block/dirt.png` loads
     as key `block/dirt.png` (pixel asserted).
   - `folder_pack_with_wrapper_subfolder_loads_textures` (line 561): folder
     pack `pack/wrapper/assets/minecraft/textures/block/stone.png` loads as
     key `block/stone.png` (pixel asserted).

## Test evidence

Build env: `PATH` includes `%USERPROFILE%\.cargo\bin` and
`%USERPROFILE%\mingw64\bin`; `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`;
workdir `voxel-skeleton/`. No git in this crate.

- `cargo test --lib resourcepack` — 11 passed, 0 failed (9 pre-existing,
  including `texture_keys_are_normalized_lowercase_with_slashes` with
  `Assets/Minecraft/textures/Block/Dirt.PNG`, plus the 2 new wrapper tests).
  130 filtered out.
- `cargo test --lib` — 141 passed, 0 failed, 0 ignored
  (139 before + 2 new).
- `cargo build --release` — OK (2 pre-existing dead-code warnings in
  `src/menu.rs`, unrelated).

Note: first filtered run showed PowerShell `NativeCommandError`/exit 1 purely
from piping stderr (`2>&1 | Select-Object`); the test summary itself was
`11 passed`. Re-ran unpiped for the full suite (exit 0). No transient sibling
failures were observed.

## Live smoke (quick, tiny synthetic pack — user's zip untouched)

The user's zip in the profile is 434,193,817 bytes (~30k entries); it was not
moved or copied. Instead, a temp cwd
(`%TEMP%\opencode\voxel-wrapper-smoke`, since deleted) held
`resourcepacks/wrapper.zip` (461 bytes) with entries
`minecraft-assets-26.4/assets/minecraft/textures/block/dirt.png` and a root
`pack.mcmeta`. Launched the fresh release exe
(`C:\Users\atale\voxel-target\release\voxel-skeleton.exe`) with cwd = temp dir,
`VOXEL_WORLDS_DIR=<temp>\worlds`, `VOXEL_WORLD` unset:

- Process alive after 6 s (`alive_after_6s=True`), then stopped cleanly;
  no leftover `voxel-skeleton` process afterwards.
- stderr: `resource pack resourcepacks\wrapper.zip: Wrapper Smoke`
  (pack discovered/logged; no undecodable-texture skips).
- Nothing written into the temp cwd besides the pre-seeded zip and the
  captured stdout/stderr logs (no worlds dir, no options file created);
  profile saves untouched.

Texture-key correctness for the wrapper zip is proven by the unit test above
(pixel assertion through `load_pack_textures`); the smoke proves the built
binary starts and loads the pack without crashing. A smoke against the real
434 MB zip was not run (see Concerns).

## Snapshot recopy

- `versions/v0.3.0-menus/voxel-skeleton.exe` already existed at finish time
  (inside the crate dir), so the fresh release exe was recopied there
  (no `voxel-skeleton` process was running; copy succeeded first try).
- `versions/v0.3.0-menus/manifest.json`: only `binary.sha256` and
  `binary.bytes` updated (all other fields/formatting preserved; manifest was
  read before editing). Verified afterwards by re-parsing JSON and recomputing:
  - sha256: `CD272B75E26E0B684ABC9A3AD42D9B1C8F82CA45C15A61CCE457133D01C30E50`
  - bytes: `27961026`
  - matches the copied exe exactly; manifest name/version unchanged
    (`voxel-skeleton` / `0.3.0-menus`).

## Concerns / limits

- First-match semantics: if a path contained multiple `assets/.../textures/...`
  segments, the first valid one wins (per spec). Real packs have one.
- Folder packs now walk the entire root: non-PNG files are still filtered by
  `parse_namespace_and_key`, but a huge folder pack costs a full-tree walk
  (same traversal shape as before, just rooted higher). Undecodable files that
  match the texture pattern still log-and-skip as before.
- The name `walk_png_files` is pre-existing and actually collects all files;
  unchanged.
- No visual/in-game check with the user's real 434 MB zip was performed here;
  recommend T4/user confirm in-game. Parser-level proof is the two new tests
  plus the tiny-zip live smoke.
- `tests` counts in `manifest.json` (`lib: 139, total: 153`) were intentionally
  not updated — instruction was sha256/bytes only.

---

## Follow-up (2026-12-13): needed-key filter — skip decoding unconsumed textures

Motivation: the user's actual pack zip has ~30k entries (full game assets);
`load_pack_textures` decoded every PNG before `compose_atlas` picked its
13 tiles. Startup with that zip would decode ~30k images unnecessarily.

### Changes (`src/resourcepack.rs` only)

- `GUI_BUTTON_TEXTURE_KEYS` (line 61): the 3 GUI button sprite keys consumed
  by `menu.rs` (`button.png`, `button_highlighted.png`, `button_disabled.png`
  under `gui/sprites/widget/`).
- `needed_texture_keys()` (line 70): `HashSet<&'static str>` built at runtime
  from `crate::texture::TILE_PATHS` (flattened, non-`None`) ∪ the GUI keys.
  No duplicated tile literals.
- `collect_folder_pack_textures` (filter at line 238) and
  `collect_zip_pack_textures` (filter at line 274): after
  `parse_namespace_and_key`, entries whose normalized key is not in the
  needed set are skipped **before** any decode (zip path also skips the
  `read_to_end`/decompress). The needed set is computed once per pack.
  Consumers verified by grep before the change: `compose_atlas` uses exactly
  the `TILE_PATHS` keys; `menu.rs` uses exactly the 3 GUI keys — nothing else
  reads `load_pack_textures` output.
- `load_pack_textures` doc comment updated: returns only consumed keys
  (tiles + GUI button sprites); other textures skipped without decoding.

### Tests added

- `folder_pack_unrelated_texture_is_excluded` (line 610): folder pack with
  `block/dirt.png` + `block/unrelated_thing.png` → dirt loaded (pixel
  asserted), unrelated key absent from the map.
- `zip_pack_unrelated_texture_is_excluded_but_gui_button_kept` (line 632):
  zip with dirt + unrelated + `gui/sprites/widget/button.png` → dirt and
  button loaded, unrelated absent.

### Evidence

- `cargo test --lib` (full, env per instructions): **143 passed, 0 failed**
  (141 before + 2 new). Existing compose tests
  (`compose_uses_pack_texture_and_keeps_procedural_elsewhere`,
  `compose_handles_32x32_square_and_animated_strip`) and all
  wrapper/normalize/corrupt tests still pass. No transient sibling failures.
- `cargo build --release`: OK (same 2 pre-existing `menu.rs` dead-code
  warnings).

### Snapshot recopy (follow-up)

- `versions/v0.3.0-menus/voxel-skeleton.exe` existed, so the fresh release
  exe was recopied (a running process at copy time belonged to
  `versions/v0.4.0-classic-ui/`, not this snapshot; copy succeeded first try).
- `manifest.json`: only `binary.sha256`/`binary.bytes` updated (read first,
  other fields preserved), verified by re-parse + rehash:
  - sha256: `28F42FF4474573282D160E2CEFAFAD305684CEF2AF5FE3D1E56A326BDFFD132D`
  - bytes: `27979980`

### Concerns (follow-up)

- Zip path still iterates all ~30k entry names and walks folder trees, but
  no longer reads/decompresses/decodes unconsumed entries — the expensive
  part. `load_pack_textures` now returns at most 16 keys (13 tiles + 3 GUI).
- If a future consumer needs a new texture key, it must be added to
  `TILE_PATHS` (automatic) or `GUI_BUTTON_TEXTURE_KEYS` (manual) — the doc
  comment on `needed_texture_keys` states this.
