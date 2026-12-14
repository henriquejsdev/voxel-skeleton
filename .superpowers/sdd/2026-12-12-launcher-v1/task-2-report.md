# Task 2 Report — Perfis, settings e mundos (`src/profile.rs`)

## Summary
Implemented `voxel-skeleton/launcher/src/profile.rs` exactly per `task-2-brief.md`:
slug validation, profile dir resolution, ensure/list/delete profiles, settings
load/save with clamping and corrupt/schema tolerance, and `list_worlds`.
Only `src/profile.rs` was edited (implementation + `#[cfg(test)]` tests inside it).
No other files touched by this agent; no git used.

## TDD evidence
Workdir for all cargo commands:
`C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher`
Env (every run), verbatim:
```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
cargo test --lib profile
```

RED (tests written first, no implementation — compile failure as expected):
- Command: `cargo test --lib profile` (with env above).
- Result: exit 1, 67 compile errors (`DEFAULT_PROFILE`, `SETTINGS_SCHEMA`,
  `ProfileSettings`, `valid_profile_name`, `profile_dir`, `ensure_profile`,
  `list_profiles`, `load_settings`, `save_settings`, `delete_profile`,
  `list_worlds` not found). Confirmed FAIL before implementing.

GREEN:
- 1st run after implementation: 18/18 `profile::tests::*` passed; 2 failures in
  sibling WIP `launch::tests::*` (`profile_dir_inexistente_retorna_erro`,
  `spec_sem_opcionais_so_tem_voxel_profile_dir` panicked on
  `not yet implemented: Task 3, Step 3` at `src/launch.rs:23`) — matched by the
  `profile` filter substring, not this task's code.
- Waited 30s (`Start-Sleep -Seconds 30`) and reran the exact brief command.
- Result: `test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured;
  18 filtered out` (18 `profile::tests::*` + 2 sibling `launch::tests::*` now
  implemented by the parallel agent). PASS.

## Tests (18, temp dirs unique per test via tag+pid+nanos under std::env::temp_dir())
- slug valid: `default`, `perfil-1_x`, `a`, 32 chars, `ABC123`.
- slug invalid: `../x`, `a/b`, ``, ` nome`, 33 chars, `.hidden`,
  `-leading-dash`, `_leading_underscore`, `has space`, `has.dot`, `a\b`.
- constants/default: `DEFAULT_PROFILE="default"`, `SETTINGS_SCHEMA=1`,
  `ProfileSettings::default().schema_version==1`; serde missing `schema_version`
  defaults to 1.
- `profile_dir` valid path and `None` for `../x`/empty.
- `ensure_profile` creates `resourcepacks/`+`saves/`+`settings.json`; re-ensure
  does not overwrite edited settings (byte-identical file, seed preserved);
  invalid name ⇒ `Err`.
- save/load roundtrip preserves seed/render/fov (and creates parent dirs).
- clamp: render 999/FOV 5 ⇒ 16/50 (in-memory and via disk roundtrip);
  render 0/FOV 500 ⇒ 2/100; `None` stays `None`; in-range unchanged;
  seed/schema intact.
- `load_settings`: missing ⇒ default; corrupt JSON ⇒ default, no panic;
  `schema_version: 99` ⇒ default, no panic.
- `delete_profile("../x")` ⇒ `Err(InvalidInput)`, nothing deleted (sentinel kept);
  valid delete removes the profile dir.
- `list_profiles`: missing `profiles/` ⇒ empty; sorted, valid dir names only
  (`.hidden` dir and plain file excluded).
- `list_worlds`: no `saves/` ⇒ empty (also nonexistent profile dir);
  2 folders returned sorted (`alpha`, `zeta`) with correct paths, file excluded.

## Files changed
- `voxel-skeleton/launcher/src/profile.rs` (only file; ~160 lines impl + tests).

## Self-review vs brief interface list
- `DEFAULT_PROFILE: &str = "default"`, `SETTINGS_SCHEMA: u32 = 1` — pub consts. ✓
- `ProfileSettings { schema_version: u32, seed: Option<u64>,
  render_distance: Option<u32>, fov: Option<u32> }`, all pub;
  `Serialize + Deserialize + Clone + Debug`; `schema_version` serde-default =
  `SETTINGS_SCHEMA`; `clamped(self) -> Self` (render 2–16, FOV 50–100 when
  `Some`, everything else intact). ✓ (see Default note under Concerns)
- `valid_profile_name(&str) -> bool`: 1–32 chars, first `[A-Za-z0-9]`, rest
  `[A-Za-z0-9_-]`. ✓
- `profile_dir(&Path, &str) -> Option<PathBuf>`: `<version_dir>/profiles/<name>`,
  `None` if invalid. ✓
- `ensure_profile(version_dir, name) -> io::Result<PathBuf>`: creates
  `resourcepacks/` + `saves/`; writes default `settings.json` only if absent. ✓
- `list_profiles(version_dir) -> Vec<String>`: valid-named subdirs, sorted;
  missing ⇒ empty. ✓
- `load_settings(profile_dir) -> ProfileSettings`: missing/corrupt/
  `schema_version != 1` ⇒ default; always clamped; no panic (match-based, no
  unwrap in non-test code). ✓
- `save_settings(profile_dir, &ProfileSettings) -> io::Result<()>`: writes
  clamped pretty JSON; creates parent dirs. ✓
- `delete_profile(version_dir, name) -> io::Result<()>`: invalid ⇒
  `Err(InvalidInput)` before any disk access; valid ⇒ `remove_dir_all`. ✓
- `WorldEntry { name: String, path: PathBuf }` (pub fields) and
  `list_worlds(profile_dir) -> Vec<WorldEntry>`: subdirs of `saves/`, sorted by
  name; missing ⇒ empty. ✓

## Concerns
- Brief lists `Default` among derives for `ProfileSettings`; implemented as a
  manual `impl Default` setting `schema_version = SETTINGS_SCHEMA` (a derived
  `Default` would give `0`, contradicting the serde default and the
  "missing ⇒ default" semantics). The `Default` trait/behaviour matches the
  brief's intent; only the derive-vs-manual mechanism differs.
- `delete_profile` on a valid-but-nonexistent profile propagates
  `remove_dir_all`'s `NotFound` error (brief unspecified; reference-style).
- `WorldEntry` additionally derives `Clone + Debug` (brief unspecified, harmless).
- Parallel-run note: first GREEN run's 2 failures were the sibling agent's
  mid-implementation `launch.rs` (`todo!`); resolved on rerun after 30s wait —
  exact commands reported above.
