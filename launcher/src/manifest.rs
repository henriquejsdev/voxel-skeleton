//! Manifest parsing and hashing for the launcher.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct BinaryInfo {
    pub file: Option<String>,
    pub sha256: Option<String>,
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct TestsInfo {
    pub lib: Option<u64>,
    pub bin: Option<u64>,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub previous_version: Option<String>,
    pub snapshot_date: Option<String>,
    pub default_seed: Option<u64>,
    #[serde(default)]
    pub binary: BinaryInfo,
    #[serde(default)]
    pub tests: TestsInfo,
    #[serde(default)]
    pub mechanics: Vec<String>,
    #[serde(default)]
    pub scope_notes: Vec<String>,
    #[serde(default)]
    pub known_limitations: Vec<String>,
    #[serde(default)]
    pub roadmap: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VersionEntry {
    pub dir: PathBuf,
    pub dir_name: String,
    pub manifest: Manifest,
    pub exe_path: PathBuf,
    pub exe_exists: bool,
    pub exe_bytes: Option<u64>,
}

pub fn parse_manifest(text: &str) -> Option<Manifest> {
    serde_json::from_str(text).ok()
}

pub fn load_manifest(path: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(path).ok()?;
    parse_manifest(&text)
}

pub fn binary_file_name(m: &Manifest) -> String {
    match &m.binary.file {
        Some(file) if !file.is_empty() => file.clone(),
        _ => "voxel-skeleton.exe".to_string(),
    }
}

pub fn find_versions_root(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|c| c.join("versions").is_dir())
        .cloned()
}

pub fn default_root_candidates() -> Vec<PathBuf> {
    fn push_unique(out: &mut Vec<PathBuf>, candidate: Option<PathBuf>) {
        if let Some(path) = candidate {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }

    let mut out: Vec<PathBuf> = Vec::new();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let exe_parent = exe_dir
        .as_ref()
        .and_then(|dir| dir.parent().map(Path::to_path_buf));
    let cwd = std::env::current_dir().ok();
    let cwd_parent = cwd
        .as_ref()
        .and_then(|dir| dir.parent().map(Path::to_path_buf));
    push_unique(&mut out, exe_dir);
    push_unique(&mut out, exe_parent);
    push_unique(&mut out, cwd);
    push_unique(&mut out, cwd_parent);
    out
}

pub fn discover_versions(root: &Path) -> Vec<VersionEntry> {
    let versions_dir = root.join("versions");
    let read_dir = match std::fs::read_dir(&versions_dir) {
        Ok(rd) => rd,
        Err(_) => return Vec::new(),
    };

    let mut entries: Vec<VersionEntry> = Vec::new();
    for entry in read_dir.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest = match load_manifest(&dir.join("manifest.json")) {
            Some(m) => m,
            None => continue,
        };
        let exe_path = dir.join(binary_file_name(&manifest));
        let (exe_exists, exe_bytes) = match std::fs::metadata(&exe_path) {
            Ok(md) if md.is_file() => (true, Some(md.len())),
            _ => (false, None),
        };
        entries.push(VersionEntry {
            dir_name: entry.file_name().to_string_lossy().into_owned(),
            dir,
            manifest,
            exe_path,
            exe_exists,
            exe_bytes,
        });
    }

    entries.sort_by(|a, b| {
        b.manifest
            .snapshot_date
            .as_deref()
            .unwrap_or("")
            .cmp(a.manifest.snapshot_date.as_deref().unwrap_or(""))
            .then_with(|| {
                b.manifest
                    .version
                    .as_deref()
                    .unwrap_or("")
                    .cmp(a.manifest.version.as_deref().unwrap_or(""))
            })
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path = std::env::temp_dir().join(format!(
                "voxel-manifest-test-{label}-{}-{nanos}-{n}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            TempDir(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const FIXTURE_V01: &str = r#"{
      "name": "voxel-skeleton",
      "version": "0.1.0-skeleton",
      "previous_version": null,
      "snapshot_date": "2026-12-12",
      "binary": {
        "file": "voxel-skeleton.exe",
        "sha256": "DB7051536C93E379CC7BDE779274EA911C03C6B3A74BD88B92DC14FBCEAAAEFF",
        "bytes": 21739464,
        "built_from": "../../ (project root voxel-skeleton/)",
        "build_profile": "release",
        "toolchain": "stable-x86_64-pc-windows-gnu 1.100.1 (rustup) + MinGW-w64 portatil; ver README.md na raiz do projeto"
      },
      "default_seed": 1337,
      "mechanics": [
        "mundo infinito de chunks 16x64x16 com geracao procedural deterministica (ruido, camadas, agua/areia, arvores)"
      ],
      "tests": { "lib": 71, "bin": 2, "total": 73 },
      "entry_points": {
        "from_source": "cargo run (com o snippet de PATH/CARGO_TARGET_DIR do README.md)",
        "from_snapshot": "execute voxel-skeleton.exe nesta pasta; resourcepacks/ aqui ao lado ou no cwd do projeto"
      },
      "scope_notes": [
        "Clean-room: nenhum asset ou codigo da Mojang incluido; packs sao arquivos locais do usuario, lidos em runtime."
      ],
      "known_limitations": [
        "pacing observado ~25-38 fps em smoke nesta maquina (present mode/buffers por frame a investigar)"
      ],
      "roadmap": [
        "launcher de versoes (fatias proprias futuras leem estes manifestos)"
      ]
    }"#;

    #[test]
    fn parse_ok_minimal_fixture_v01_fields() {
        let m = parse_manifest(FIXTURE_V01).expect("v0.1 fixture must parse");
        assert_eq!(m.name.as_deref(), Some("voxel-skeleton"));
        assert_eq!(m.version.as_deref(), Some("0.1.0-skeleton"));
        assert_eq!(m.previous_version.as_deref(), None);
        assert_eq!(m.snapshot_date.as_deref(), Some("2026-12-12"));
        assert_eq!(m.default_seed, Some(1337));
        assert_eq!(m.binary.file.as_deref(), Some("voxel-skeleton.exe"));
        assert_eq!(
            m.binary.sha256.as_deref(),
            Some("DB7051536C93E379CC7BDE779274EA911C03C6B3A74BD88B92DC14FBCEAAAEFF")
        );
        assert_eq!(m.binary.bytes, Some(21739464));
        assert_eq!(m.tests.lib, Some(71));
        assert_eq!(m.tests.bin, Some(2));
        assert_eq!(m.tests.total, Some(73));
        assert_eq!(m.mechanics.len(), 1);
        assert_eq!(m.scope_notes.len(), 1);
        assert_eq!(m.known_limitations.len(), 1);
        assert_eq!(m.roadmap.len(), 1);
    }

    #[test]
    fn parse_tolerant_extra_unknown_field() {
        let text = r#"{"name":"x","version":"9.9","protocol_version":767,"unknown":{"a":1}}"#;
        let m = parse_manifest(text).expect("extra fields must be ignored");
        assert_eq!(m.name.as_deref(), Some("x"));
        assert_eq!(m.version.as_deref(), Some("9.9"));
        assert_eq!(m.binary.file, None);
        assert!(m.mechanics.is_empty());
    }

    #[test]
    fn parse_broken_json_is_none() {
        assert!(parse_manifest("{not json").is_none());
        assert!(parse_manifest("").is_none());
        assert!(parse_manifest("[1,2,3]").is_none());
    }

    #[test]
    fn binary_file_name_default_when_absent_or_empty() {
        let absent = parse_manifest(r#"{"name":"x"}"#).expect("parse");
        assert_eq!(binary_file_name(&absent), "voxel-skeleton.exe");

        let empty =
            parse_manifest(r#"{"binary":{"file":""}}"#).expect("parse empty file");
        assert_eq!(binary_file_name(&empty), "voxel-skeleton.exe");

        let custom =
            parse_manifest(r#"{"binary":{"file":"custom.exe"}}"#).expect("parse custom");
        assert_eq!(binary_file_name(&custom), "custom.exe");

        assert_eq!(binary_file_name(&Manifest::default()), "voxel-skeleton.exe");
    }

    #[test]
    fn load_manifest_missing_or_broken_is_none() {
        let tmp = TempDir::new("load");
        assert!(load_manifest(&tmp.path().join("nope.json")).is_none());
        let broken = tmp.path().join("broken.json");
        fs::write(&broken, "{oops").unwrap();
        assert!(load_manifest(&broken).is_none());
        let good = tmp.path().join("manifest.json");
        fs::write(&good, FIXTURE_V01).unwrap();
        let m = load_manifest(&good).expect("good manifest loads");
        assert_eq!(m.version.as_deref(), Some("0.1.0-skeleton"));
    }

    fn write_version(
        root: &Path,
        dir_name: &str,
        version: &str,
        date: Option<&str>,
        exe_bytes: Option<&[u8]>,
    ) -> PathBuf {
        let dir = root.join("versions").join(dir_name);
        fs::create_dir_all(&dir).unwrap();
        let date_field = match date {
            Some(d) => format!(r#""snapshot_date":"{d}","#),
            None => String::new(),
        };
        let json = format!(
            r#"{{"name":"voxel-skeleton","version":"{version}",{date_field}"binary":{{"file":"voxel-skeleton.exe"}}}}"#
        );
        fs::write(dir.join("manifest.json"), json).unwrap();
        if let Some(bytes) = exe_bytes {
            fs::write(dir.join("voxel-skeleton.exe"), bytes).unwrap();
        }
        dir
    }

    #[test]
    fn discover_versions_sorted_date_desc_and_exe_metadata() {
        let tmp = TempDir::new("discover");
        let root = tmp.path();
        // Older with fake exe present (5 bytes).
        write_version(root, "v0.1.0-old", "0.1.0", Some("2026-12-10"), Some(b"12345"));
        // Newer without exe.
        write_version(root, "v0.2.0-new", "0.2.0", Some("2026-12-12"), None);
        // Folder without manifest: ignored.
        fs::create_dir_all(root.join("versions").join("no-manifest")).unwrap();
        // A plain file inside versions/: ignored.
        fs::write(root.join("versions").join("README.txt"), "hi").unwrap();

        let entries = discover_versions(root);
        assert_eq!(entries.len(), 2, "entries: {:?}", entries.iter().map(|e| &e.dir_name).collect::<Vec<_>>());
        assert_eq!(entries[0].dir_name, "v0.2.0-new");
        assert_eq!(entries[0].manifest.version.as_deref(), Some("0.2.0"));
        assert!(!entries[0].exe_exists);
        assert_eq!(entries[0].exe_bytes, None);
        assert_eq!(
            entries[0].exe_path,
            root.join("versions").join("v0.2.0-new").join("voxel-skeleton.exe")
        );
        assert_eq!(entries[1].dir_name, "v0.1.0-old");
        assert!(entries[1].exe_exists);
        assert_eq!(entries[1].exe_bytes, Some(5));
    }

    #[test]
    fn discover_versions_tiebreak_version_desc_and_missing_date_last() {
        let tmp = TempDir::new("tiebreak");
        let root = tmp.path();
        write_version(root, "a", "0.1.0", Some("2026-12-12"), None);
        write_version(root, "b", "0.3.0", Some("2026-12-12"), None);
        write_version(root, "c", "9.9.9", None, None);
        let entries = discover_versions(root);
        let versions: Vec<Option<&str>> =
            entries.iter().map(|e| e.manifest.version.as_deref()).collect();
        assert_eq!(
            versions,
            vec![Some("0.3.0"), Some("0.1.0"), Some("9.9.9")],
            "same date => version desc; missing date (\"\") last"
        );
    }

    #[test]
    fn discover_versions_no_versions_dir_is_empty() {
        let tmp = TempDir::new("empty");
        assert!(discover_versions(tmp.path()).is_empty());
        assert!(discover_versions(&tmp.path().join("does-not-exist")).is_empty());
    }

    #[test]
    fn find_versions_root_picks_second_and_none_when_all_empty() {
        let tmp = TempDir::new("findroot");
        let empty = tmp.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        let with_versions = tmp.path().join("with");
        fs::create_dir_all(with_versions.join("versions")).unwrap();
        let missing = tmp.path().join("missing");

        let found = find_versions_root(&[empty.clone(), with_versions.clone(), missing.clone()]);
        assert_eq!(found, Some(with_versions.clone()));

        // First matching candidate wins.
        let also = tmp.path().join("also");
        fs::create_dir_all(also.join("versions")).unwrap();
        assert_eq!(
            find_versions_root(&[with_versions.clone(), also.clone()]),
            Some(with_versions)
        );

        assert_eq!(find_versions_root(&[empty, missing]), None);
        assert_eq!(find_versions_root(&[]), None);
    }

    #[test]
    fn default_root_candidates_no_duplicates() {
        let cands = default_root_candidates();
        // On any normal machine at least cwd exists.
        assert!(!cands.is_empty(), "expected at least one candidate");
        for i in 0..cands.len() {
            for j in (i + 1)..cands.len() {
                assert_ne!(cands[i], cands[j], "duplicates preserved: {cands:?}");
            }
        }
    }
}
