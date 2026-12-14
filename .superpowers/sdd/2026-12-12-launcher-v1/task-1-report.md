# Task 1 — Descoberta e parse de manifestos (`manifest.rs`) — Report

## Summary

Implemented `voxel-skeleton/launcher/src/manifest.rs` exactly per brief: tolerant serde
`BinaryInfo`/`TestsInfo`/`Manifest` (unknown fields ignored, all fields optional/defaulted),
`VersionEntry`, `parse_manifest`/`load_manifest` (any failure ⇒ `None`, never panic),
`binary_file_name` (non-empty `binary.file`, else `"voxel-skeleton.exe"`),
`find_versions_root`, `default_root_candidates` (exe dir, its parent, cwd, cwd's parent;
deduped preserving order; missing parts skipped), and `discover_versions`
(subdirs of `root/versions/` with readable `manifest.json`; `exe_path`/`exe_exists`/`exe_bytes`
via metadata, files only; sorted `snapshot_date` desc, then `version` desc, missing strings as `""`).
Only `src/manifest.rs` was edited (implementation + its `#[cfg(test)]` tests); no other
file touched. No git used. No subagents/reviewers dispatched.

Build env used for every cargo command:
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`;
`$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"`;
workdir `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher`.

## TDD

### RED — Step 1/2

Tests were written first against stub implementations (`parse_manifest`/`load_manifest`/
`find_versions_root` returning `None`, `binary_file_name` returning `""`,
`default_root_candidates`/`discover_versions` returning empty), then:

Command: `cargo test --lib manifest`

- Run 1: FAILED to compile — but **only** due to sibling `src/profile.rs` mid-write
  (its agent had written tests referencing not-yet-implemented items: 67 errors,
  all in `profile.rs`, none in `manifest.rs`). Per brief, waited ~30 s
  (`Start-Sleep -Seconds 30`, also confirmed `profile.rs`/`launch.rs` had grown to
  full implementations) and reran.
- Run 2 (RED captured): `test result: FAILED. 2 passed; 9 failed; 0 ignored; 27 filtered out`
  — 8 manifest failures from the stubs:
  `parse_ok_minimal_fixture_v01_fields` ("v0.1 fixture must parse"),
  `parse_tolerant_extra_unknown_field`, `binary_file_name_default_when_absent_or_empty`,
  `load_manifest_missing_or_broken_is_none`, `discover_versions_sorted_date_desc_and_exe_metadata`
  (left: 0, right: 2),
  `discover_versions_tiebreak_version_desc_and_missing_date_last`,
  `find_versions_root_picks_second_and_none_when_all_empty`,
  `default_root_candidates_no_duplicates` ("expected at least one candidate").
  The 9th failure was sibling `launch::tests::integridade_sem_sha_no_manifesto_e_not_configured`
  (`todo!()` stub in `launch.rs` at that moment; its name matches the `manifest` filter).
  The 2 passes were stub-coincidences (`parse_broken_json_is_none`,
  `discover_versions_no_versions_dir_is_empty`).

### GREEN — Step 3/4

Real implementations replaced the stubs (tests unchanged). Commands:

1. `cargo test --lib manifest` →
   `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out`
   (10 manifest tests + 1 launch test whose name contains "manifest").
   Only warning was sibling-owned (`unused import: Child` in `src/launch.rs`).
2. Clean rerun `cargo test --lib manifest::tests` → exit code 0:
   `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out`
   - `parse_ok_minimal_fixture_v01_fields` — fixture mirrors the real
     `versions/v0.1.0-skeleton/manifest.json` fields (name/version/previous_version=null/
     snapshot_date/default_seed/binary{file,sha256,bytes}/tests{lib,bin,total}/lists;
     extra `binary.built_from` etc. and `entry_points` present and ignored).
   - `parse_tolerant_extra_unknown_field` — `"protocol_version": 767` + unknown object ⇒ `Some`.
   - `parse_broken_json_is_none` — invalid/empty/array JSON ⇒ `None`.
   - `binary_file_name_default_when_absent_or_empty` — absent, `""`, custom name.
   - `load_manifest_missing_or_broken_is_none` — missing file, broken JSON, good file.
   - `discover_versions_sorted_date_desc_and_exe_metadata` — unique temp dir per test:
     two version dirs with distinct dates ⇒ desc order; dir without manifest and a plain
     file in `versions/` ignored; fake 5-byte exe ⇒ `exe_exists=true, exe_bytes=Some(5)`;
     absent exe ⇒ `false`/`None`; `exe_path` checked exactly.
   - `discover_versions_tiebreak_version_desc_and_missing_date_last` — same date ⇒ version desc;
     missing date sorts last as `""`.
   - `discover_versions_no_versions_dir_is_empty`.
   - `find_versions_root_picks_second_and_none_when_all_empty` — `[vazio, comVersions]` ⇒ segundo;
     first-match wins; all-empty and `[]` ⇒ `None`.
   - `default_root_candidates_no_duplicates` — non-empty on this machine, no duplicates.

Also ran `rustfmt --edition 2021 --check src\manifest.rs`: could not run —
`rustfmt.exe is not installed for the toolchain 'stable-x86_64-pc-windows-gnu'`
(component not installed; not installed by me to avoid environment changes).
Style was kept consistent manually; compiler reported no warnings in `manifest.rs`.

## Files changed

- Modified: `voxel-skeleton/launcher/src/manifest.rs` (sole file edited; scaffold doc comment kept).
- Created: this report (`task-1-report.md`).
- Untouched: `lib.rs`, `Cargo.toml`, `main.rs`, `profile.rs`, `launch.rs`, game in `../src`.

## Self-review vs interface list (brief)

- [x] `BinaryInfo { file, sha256: Option<String>, bytes: Option<u64> }` — `pub`, `Debug+Clone+Default+Deserialize`.
- [x] `TestsInfo { lib, bin, total: Option<u64> }` — same derives, `pub`.
- [x] `Manifest` — `name/version/previous_version/snapshot_date: Option<String>`,
      `default_seed: Option<u64>`, `binary: BinaryInfo` (`#[serde(default)]`),
      `tests: TestsInfo` (`#[serde(default)]`),
      `mechanics/scope_notes/known_limitations/roadmap: Vec<String>` (`#[serde(default)]`);
      `pub`, derives as above. Unknown JSON fields ignored (serde default behavior).
- [x] `VersionEntry { dir: PathBuf, dir_name: String, manifest: Manifest, exe_path: PathBuf, exe_exists: bool, exe_bytes: Option<u64> }`
      — `pub`, `Debug+Clone+Default` (no `Deserialize`: it is a discovered runtime entry, not parsed JSON).
- [x] `parse_manifest(&str) -> Option<Manifest>`, `load_manifest(&Path) -> Option<Manifest>` — never panic.
- [x] `binary_file_name(&Manifest) -> String` — non-empty `binary.file`, else `"voxel-skeleton.exe"`.
- [x] `find_versions_root(&[PathBuf]) -> Option<PathBuf>` — first candidate whose `join("versions")` is a dir.
- [x] `default_root_candidates() -> Vec<PathBuf>` — exe dir, its parent, cwd, its parent; deduped in order; missing skipped.
- [x] `discover_versions(&Path) -> Vec<VersionEntry>` — only subdirs of `root/versions/` with readable
      manifest; files/no-manifest dirs skipped; sort date desc → version desc, missing = `""`.

Re-read the final `manifest.rs` implementation section after edits to confirm no accidental
changes to structs/tests during the stub→real replacement.

## Concerns

- `binary_file_name`: brief says "não-vazio" — implemented as `!file.is_empty()`. A
  whitespace-only `file` would be returned as-is (not trimmed/defaulted); flag if the
  plan wants trim semantics.
- `exe_exists`: defined via metadata + `is_file()` (a directory at `exe_path` counts as
  not existing, `exe_bytes=None`). Brief's fake-exe present/absent cases are covered either way.
- `VersionEntry` has no `Deserialize` derive (not applicable — not JSON-parsed); all other
  listed types derive `Debug+Clone+Default+Deserialize`.
- `default_root_candidates` cannot be fully deterministic-tested (depends on exe location/cwd);
  test asserts non-empty + dedup. Order follows the brief literally.
- `rustfmt` component missing for the gnu toolchain, so no fmt check was possible (see above).
- Sibling agents were mid-write during RED (profile.rs compile errors, launch.rs `todo!()`);
  final GREEN run compiled the whole lib cleanly with only a sibling warning in `launch.rs`.
