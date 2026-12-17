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
    /// Testes do launcher, quando o snapshot os reporta (campo opcional).
    #[serde(default)]
    pub launcher_tests: TestsInfo,
    #[serde(default)]
    pub mechanics: Vec<String>,
    /// Entradas de changelog explícitas do manifesto (campo opcional;
    /// ausente ⇒ a aba Changelog cai nas `mechanics`).
    #[serde(default)]
    pub changelog: Vec<String>,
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

// ---------------------------------------------------------------------------
// Semver de verdade (semver 2.0.0) para ordenar/classificar versões.
// ---------------------------------------------------------------------------

/// Um identificador de pré-release: numérico (`beta.6.21` → `6`, `21`) ou
/// alfanumérico (`beta.4b-caveblocks` → `4b-caveblocks`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreIdent {
    Numeric(u64),
    Text(String),
}

impl Ord for PreIdent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use PreIdent::*;
        match (self, other) {
            (Numeric(a), Numeric(b)) => a.cmp(b),
            // Regra do semver: identificador numérico sempre tem precedência
            // menor que um alfanumérico.
            (Numeric(_), Text(_)) => std::cmp::Ordering::Less,
            (Text(_), Numeric(_)) => std::cmp::Ordering::Greater,
            (Text(a), Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreIdent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Versão semver parseada: `major.minor.patch` + identificadores de
/// pré-release. Build metadata (`+...`) é descartada (não ordena).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Semver {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Vec<PreIdent>,
}

impl Semver {
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl Ord for Semver {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // Sem pré-release = release: maior que qualquer pré-release.
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.pre.iter().zip(other.pre.iter()) {
                        let cmp = a.cmp(b);
                        if cmp != Ordering::Equal {
                            return cmp;
                        }
                    }
                    // Prefixo igual: o com menos identificadores é menor.
                    self.pre.len().cmp(&other.pre.len())
                }
            })
    }
}

impl PartialOrd for Semver {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Parseia `[v]major[.minor[.patch]][-pre][+build]` com tolerância:
/// aceita `v`/`V` inicial só antes de dígito, 1–3 componentes numéricos
/// (faltantes = 0), pré-release separado por ponto e build metadata descartada.
/// `None` para o que não começa com números válidos.
pub fn parse_semver(input: &str) -> Option<Semver> {
    let trimmed = input.trim();
    let s = match trimmed.strip_prefix(['v', 'V']) {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => rest,
        _ => trimmed,
    };
    let s = s.split('+').next().unwrap_or(s);
    let (core, pre) = match s.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (s, None),
    };

    let mut nums = [0u64; 3];
    let parts: Vec<&str> = core.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        nums[i] = part.parse().ok()?;
    }

    let pre = match pre {
        Some(pre) if !pre.is_empty() => pre
            .split('.')
            .map(|id| {
                if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                    match id.parse::<u64>() {
                        Ok(n) => PreIdent::Numeric(n),
                        Err(_) => PreIdent::Text(id.to_string()),
                    }
                } else {
                    PreIdent::Text(id.to_string())
                }
            })
            .collect(),
        _ => Vec::new(),
    };

    Some(Semver {
        major: nums[0],
        minor: nums[1],
        patch: nums[2],
        pre,
    })
}

/// Canal da versão, lido do primeiro identificador de pré-release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VersionChannel {
    /// Pré-release sem nome conhecido (`0.1.0-skeleton`).
    Other,
    Alpha,
    Beta,
    Rc,
    /// Versão final (sem pré-release).
    Release,
}

impl VersionChannel {
    pub fn from_pre(pre: &[PreIdent]) -> Self {
        let Some(first) = pre.first() else {
            return VersionChannel::Release;
        };
        match first {
            PreIdent::Text(text) => {
                let text = text.to_ascii_lowercase();
                if text == "alpha" {
                    VersionChannel::Alpha
                } else if text == "beta" {
                    VersionChannel::Beta
                } else if text == "rc" {
                    VersionChannel::Rc
                } else {
                    VersionChannel::Other
                }
            }
            PreIdent::Numeric(_) => VersionChannel::Other,
        }
    }
}

/// Grupo de exibição da lista de versões: toda a linha 0.x colapsa em
/// `Legacy`; 1.x+ agrupa por `major.minor` + canal (alpha/beta/rc/release).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionGroup {
    Legacy,
    Line {
        major: u64,
        minor: u64,
        channel: VersionChannel,
    },
}

impl VersionGroup {
    pub fn of(version: &str) -> Option<VersionGroup> {
        let semver = parse_semver(version)?;
        if semver.major == 0 {
            return Some(VersionGroup::Legacy);
        }
        Some(VersionGroup::Line {
            major: semver.major,
            minor: semver.minor,
            channel: VersionChannel::from_pre(&semver.pre),
        })
    }

    /// Chave de ordenação: grupos mais novos primeiro, legado no fim.
    pub fn sort_key(&self) -> (u64, u64, u8) {
        match self {
            VersionGroup::Legacy => (0, 0, 0),
            VersionGroup::Line {
                major,
                minor,
                channel,
            } => (*major, *minor, *channel as u8),
        }
    }
}

/// Versão exibida/classificada de uma entrada: a do manifesto, ou o nome da
/// pasta quando o manifesto não traz `version`.
pub fn entry_version(entry: &VersionEntry) -> &str {
    match &entry.manifest.version {
        Some(version) if !version.trim().is_empty() => version.as_str(),
        _ => entry.dir_name.as_str(),
    }
}

/// Entrada é "legado"? Sim para versões semver 0.x (linha antiga).
pub fn is_legacy(entry: &VersionEntry) -> bool {
    VersionGroup::of(entry_version(entry)) == Some(VersionGroup::Legacy)
}

/// Compara duas versões em ordem decrescente (mais nova primeiro) usando
/// semver de verdade; versões não-parseáveis caem para comparação textual
/// (as parseáveis sempre vêm antes) e o desempate final é estável.
fn compare_versions_desc(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (parse_semver(a), parse_semver(b)) {
        (Some(x), Some(y)) => y.cmp(&x),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => b.cmp(a),
    }
}

/// Índices das versões visíveis: aplica "esconder legado" e a busca textual
/// (nome da pasta, versão e nome do manifesto; case-insensitive).
pub fn filter_version_indices(
    entries: &[VersionEntry],
    hide_legacy: bool,
    query: &str,
) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            if hide_legacy && is_legacy(entry) {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            let mut haystack = format!("{} {}", entry.dir_name, entry_version(entry));
            if let Some(name) = &entry.manifest.name {
                haystack.push(' ');
                haystack.push_str(name);
            }
            haystack.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Agrupa índices visíveis em seções ordenadas (linha mais nova primeiro,
/// legado por último). Índices de versões não-parseáveis ficam num grupo
/// `None` no fim. Preserva a ordem relativa dentro de cada grupo.
pub fn group_version_indices(
    entries: &[VersionEntry],
    visible: &[usize],
) -> Vec<(Option<VersionGroup>, Vec<usize>)> {
    let mut groups: Vec<(Option<VersionGroup>, Vec<usize>)> = Vec::new();
    for &index in visible {
        let key = VersionGroup::of(entry_version(&entries[index]));
        match groups.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, indices)) => indices.push(index),
            None => groups.push((key, vec![index])),
        }
    }
    groups.sort_by(|(a, _), (b, _)| match (a.map(|g| g.sort_key()), b.map(|g| g.sort_key())) {
        (Some(x), Some(y)) => y.cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    groups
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
            // Desempate por semver de verdade (numérico, pré-release antes do
            // release) em vez de comparação lexicográfica: é o que conserta
            // 1.0.0-beta.6.9 < ... < beta.6.21 < 1.0.0.
            .then_with(|| compare_versions_desc(entry_version(a), entry_version(b)))
            .then_with(|| a.dir_name.cmp(&b.dir_name))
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

    // -- semver / classificação ---------------------------------------------

    fn semver(s: &str) -> Semver {
        parse_semver(s).unwrap_or_else(|| panic!("esperava semver válido: {s}"))
    }

    #[test]
    fn parse_semver_tolerante() {
        assert_eq!(
            semver("v1.0.0-beta.6.21"),
            Semver {
                major: 1,
                minor: 0,
                patch: 0,
                pre: vec![
                    PreIdent::Text("beta".into()),
                    PreIdent::Numeric(6),
                    PreIdent::Numeric(21),
                ],
            }
        );
        assert_eq!(semver("0.1.0-skeleton").major, 0);
        assert_eq!(semver("1.2").minor, 2);
        assert_eq!(semver("1.2").patch, 0);
        // Build metadata é descartada.
        assert_eq!(semver("1.2.3+build.9"), semver("1.2.3"));
        // Prefixos e lixo.
        assert!(parse_semver("abc").is_none());
        assert!(parse_semver("").is_none());
        assert!(parse_semver("1.2.3.4").is_none());
        assert!(parse_semver("v").is_none());
        // "visual" começa com v mas não é versão: não come o v.
        assert!(parse_semver("visual-parity").is_none());
    }

    #[test]
    fn semver_ordering_prerelease_numeric_before_release() {
        // A cadeia que o operador citou.
        assert!(semver("1.0.0-beta.6.9") < semver("1.0.0-beta.6.21"));
        assert!(semver("1.0.0-beta.6.21") < semver("1.0.0"));
        // alpha < beta < rc < release.
        assert!(semver("1.0.0-alpha.3") < semver("1.0.0-beta.1"));
        assert!(semver("1.0.0-beta.99") < semver("1.0.0-rc.1"));
        assert!(semver("1.0.0-rc.1") < semver("1.0.0"));
        // Menos identificadores < com mais, quando é prefixo.
        assert!(semver("1.0.0-beta") < semver("1.0.0-beta.1"));
        // Numérico < alfanumérico no mesmo slot.
        assert!(semver("1.0.0-beta.2") < semver("1.0.0-beta.a"));
        // Núcleo numérico antes de qualquer pré-release.
        assert!(semver("1.0.0") < semver("1.0.1-alpha"));
        assert!(semver("0.35.10") < semver("1.0.0"));
        assert_eq!(semver("v1.0.0"), semver("1.0.0"));
    }

    #[test]
    fn version_channel_from_pre() {
        assert_eq!(
            VersionChannel::from_pre(&semver("1.0.0").pre),
            VersionChannel::Release
        );
        for (v, ch) in [
            ("1.0.0-alpha.1", VersionChannel::Alpha),
            ("1.0.0-beta.6.9", VersionChannel::Beta),
            ("1.0.0-rc.2", VersionChannel::Rc),
            ("0.1.0-skeleton", VersionChannel::Other),
            ("1.0.0-7", VersionChannel::Other),
        ] {
            assert_eq!(VersionChannel::from_pre(&semver(v).pre), ch, "{v}");
        }
    }

    #[test]
    fn version_group_classification() {
        assert_eq!(VersionGroup::of("0.35.0-chest"), Some(VersionGroup::Legacy));
        assert_eq!(VersionGroup::of("0.1.0"), Some(VersionGroup::Legacy));
        assert_eq!(
            VersionGroup::of("1.0.0-beta.6.21"),
            Some(VersionGroup::Line {
                major: 1,
                minor: 0,
                channel: VersionChannel::Beta
            })
        );
        assert_eq!(
            VersionGroup::of("1.1.0"),
            Some(VersionGroup::Line {
                major: 1,
                minor: 1,
                channel: VersionChannel::Release
            })
        );
        assert_eq!(VersionGroup::of("sem-versao"), None);
        // Linha 1.x ordena depois (mais nova) que legado 0.x.
        assert!(
            VersionGroup::Line {
                major: 1,
                minor: 0,
                channel: VersionChannel::Alpha
            }
            .sort_key()
                > VersionGroup::Legacy.sort_key()
        );
        assert!(
            VersionGroup::Line {
                major: 1,
                minor: 1,
                channel: VersionChannel::Release
            }
            .sort_key()
                > VersionGroup::Line {
                    major: 1,
                    minor: 0,
                    channel: VersionChannel::Beta
                }
                .sort_key()
        );
    }

    #[test]
    fn discover_versions_semver_tiebreak_fixes_beta_ordering() {
        let tmp = TempDir::new("semver-order");
        let root = tmp.path();
        let date = Some("2026-12-16");
        write_version(root, "b9", "1.0.0-beta.6.9", date, None);
        write_version(root, "b21", "1.0.0-beta.6.21", date, None);
        write_version(root, "b6", "1.0.0-beta.6", date, None);
        write_version(root, "rel", "1.0.0", date, None);
        let entries = discover_versions(root);
        let versions: Vec<String> = entries.iter().map(|e| entry_version(e).to_string()).collect();
        assert_eq!(
            versions,
            vec!["1.0.0", "1.0.0-beta.6.21", "1.0.0-beta.6.9", "1.0.0-beta.6"],
            "release antes de pré-release; beta.6.21 antes de beta.6.9"
        );
    }

    fn entry(dir_name: &str, version: Option<&str>, name: Option<&str>) -> VersionEntry {
        VersionEntry {
            dir: PathBuf::from(dir_name),
            dir_name: dir_name.to_string(),
            manifest: Manifest {
                version: version.map(str::to_string),
                name: name.map(str::to_string),
                ..Default::default()
            },
            exe_path: PathBuf::from(dir_name).join("voxel-skeleton.exe"),
            exe_exists: true,
            exe_bytes: None,
        }
    }

    #[test]
    fn filter_hides_legacy_and_matches_query() {
        let entries = vec![
            entry("v1.0.0-beta.6.21", Some("1.0.0-beta.6.21"), Some("voxel-skeleton")),
            entry("v0.35.0-chest", Some("0.35.0-chest"), Some("voxel-skeleton")),
            entry("v1.0.0-alpha.1-hostiles", Some("1.0.0-alpha.1-hostiles"), Some("voxel-skeleton")),
            entry("sem-version", None, None),
        ];
        // Sem filtro: tudo.
        assert_eq!(filter_version_indices(&entries, false, ""), vec![0, 1, 2, 3]);
        // Esconder legado: só o 0.x sai.
        assert_eq!(filter_version_indices(&entries, true, ""), vec![0, 2, 3]);
        // Busca textual casa versão/pasta/nome.
        assert_eq!(filter_version_indices(&entries, false, "beta"), vec![0]);
        assert_eq!(filter_version_indices(&entries, false, "ALPHA"), vec![2]);
        assert_eq!(filter_version_indices(&entries, false, "sem-version"), vec![3]);
        assert_eq!(filter_version_indices(&entries, false, "voxel"), vec![0, 1, 2]);
        assert!(filter_version_indices(&entries, false, "nao-existe").is_empty());
        // Busca + legado escondido combinam.
        assert_eq!(filter_version_indices(&entries, true, "1.0.0"), vec![0, 2]);
    }

    #[test]
    fn group_indices_orders_lines_and_collapses_legacy() {
        let entries = vec![
            entry("v0.34.0", Some("0.34.0"), None),
            entry("v1.0.0-beta.6.21", Some("1.0.0-beta.6.21"), None),
            entry("v0.35.0", Some("0.35.0"), None),
            entry("v1.0.0-alpha.1", Some("1.0.0-alpha.1"), None),
            entry("v1.1.0", Some("1.1.0"), None),
            entry("sem-versao", None, None),
        ];
        let visible: Vec<usize> = (0..entries.len()).collect();
        let groups = group_version_indices(&entries, &visible);
        let keys: Vec<Option<VersionGroup>> = groups.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            vec![
                Some(VersionGroup::Line { major: 1, minor: 1, channel: VersionChannel::Release }),
                Some(VersionGroup::Line { major: 1, minor: 0, channel: VersionChannel::Beta }),
                Some(VersionGroup::Line { major: 1, minor: 0, channel: VersionChannel::Alpha }),
                Some(VersionGroup::Legacy),
                None,
            ]
        );
        // Todos os 0.x num grupo só, na ordem original.
        assert_eq!(groups[3].1, vec![0, 2]);
        assert_eq!(groups[4].1, vec![5]);
    }
}
