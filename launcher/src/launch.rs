//! Game launching for the launcher.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::manifest::VersionEntry;
use crate::profile::{ProfileSettings, MEMORY_MB_MAX, MEMORY_MB_MIN};

/// Especificação pura do lançamento: programa, diretório de trabalho e envs.
/// Construir isto NUNCA executa o jogo — quem executa é `launch`.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub cwd: PathBuf,
    pub envs: Vec<(String, String)>,
    pub remove_envs: Vec<String>,
}

pub fn build_launch_spec(
    entry: &VersionEntry,
    profile_dir: &Path,
    settings: &ProfileSettings,
    memory_mb: Option<u32>,
) -> Result<LaunchSpec, String> {
    if !entry.exe_exists {
        return Err(format!(
            "Executável não encontrado: {}",
            entry.exe_path.display()
        ));
    }
    if !profile_dir.is_dir() {
        return Err(format!(
            "Diretório do perfil não existe: {}",
            profile_dir.display()
        ));
    }

    // Clampa uma cópia: o settings exibido/editado pela UI não é alterado.
    let settings = settings.clone().clamped();

    let mut envs = Vec::with_capacity(4);
    envs.push((
        "VOXEL_PROFILE_DIR".to_string(),
        profile_dir.to_string_lossy().into_owned(),
    ));
    if let Some(seed) = settings.seed {
        envs.push(("VOXEL_SEED".to_string(), seed.to_string()));
    }
    if let Some(render_distance) = settings.render_distance {
        envs.push((
            "VOXEL_RENDER_DISTANCE".to_string(),
            render_distance.to_string(),
        ));
    }
    if let Some(fov) = settings.fov {
        envs.push(("VOXEL_FOV".to_string(), fov.to_string()));
    }
    if let Some(memory_mb) = memory_mb {
        envs.push((
            "VOXEL_MEMORY_MB".to_string(),
            memory_mb.clamp(MEMORY_MB_MIN, MEMORY_MB_MAX).to_string(),
        ));
    }

    // Envs herdadas do processo do launcher que não podem vazar para o jogo:
    // são removidas no spawn (ver `launch`) antes de aplicar `envs`.
    // VOXEL_TEXTURE_DIR fica fora de propósito: passa herdada intacta para o
    // jogo (decisão documentada — o launcher não a possui nem a sobrescreve).
    let remove_envs = vec![
        "VOXEL_PROFILE_DIR".to_string(),
        "VOXEL_WORLD".to_string(),
        "VOXEL_SEED".to_string(),
        "VOXEL_RENDER_DISTANCE".to_string(),
        "VOXEL_FOV".to_string(),
        "VOXEL_MEMORY_MB".to_string(),
        "VOXEL_WORLDS_DIR".to_string(),
    ];

    Ok(LaunchSpec {
        program: entry.exe_path.clone(),
        cwd: profile_dir.to_path_buf(),
        envs,
        remove_envs,
    })
}

pub fn launch(spec: &LaunchSpec) -> Result<std::process::Child, String> {
    let mut command = Command::new(&spec.program);
    command.current_dir(&spec.cwd);
    for key in &spec.remove_envs {
        command.env_remove(key);
    }
    command
        .envs(spec.envs.iter().cloned())
        .spawn()
        .map_err(|e| {
            format!(
                "Não foi possível iniciar {}: {e}",
                spec.program.display()
            )
        })
}

#[derive(Debug, PartialEq, Clone)]
pub enum Integrity {
    MissingExe,
    NotConfigured,
    Match,
    Mismatch { expected: String, actual: String },
}

pub fn verify_integrity(entry: &VersionEntry) -> Integrity {
    let Some(expected) = entry
        .manifest
        .binary
        .sha256
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Integrity::NotConfigured;
    };

    let Ok(mut file) = File::open(&entry.exe_path) else {
        return Integrity::MissingExe;
    };
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buffer[..n]),
            Err(_) => return Integrity::MissingExe,
        }
    }
    let actual = format!("{:x}", hasher.finalize());

    if actual.eq_ignore_ascii_case(expected) {
        Integrity::Match
    } else {
        Integrity::Mismatch {
            expected: expected.to_string(),
            actual,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{BinaryInfo, Manifest};
    use crate::profile::ProfileSettings;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// SHA-256 conhecido do conteúdo `abc` (sem newline).
    const ABC_SHA256: &str =
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "voxel-launcher-launch-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("criar temp dir do teste");
        dir
    }

    /// `(base, version_dir, profile_dir)` com exe fake (arquivo vazio).
    /// O nome da versão contém espaço de propósito (brief Step 1).
    fn setup(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = temp_dir(tag);
        let version_dir = base.join("v0.1 com espaco");
        let profile_dir = base.join("perfil");
        fs::create_dir_all(&version_dir).expect("criar version dir");
        fs::create_dir_all(&profile_dir).expect("criar profile dir");
        fs::write(version_dir.join("voxel-skeleton.exe"), b"").expect("criar exe fake");
        (base, version_dir, profile_dir)
    }

    fn fake_entry(version_dir: &Path, sha256: Option<&str>) -> VersionEntry {
        VersionEntry {
            dir: version_dir.to_path_buf(),
            dir_name: "v0.1 com espaco".to_string(),
            manifest: Manifest {
                binary: BinaryInfo {
                    file: Some("voxel-skeleton.exe".to_string()),
                    sha256: sha256.map(str::to_string),
                    bytes: None,
                },
                ..Default::default()
            },
            exe_path: version_dir.join("voxel-skeleton.exe"),
            exe_exists: true,
            exe_bytes: None,
        }
    }

    fn settings(seed: Option<u64>, render: Option<u32>, fov: Option<u32>) -> ProfileSettings {
        ProfileSettings {
            schema_version: 1,
            seed,
            render_distance: render,
            fov,
        }
    }

    fn env_value<'a>(spec: &'a LaunchSpec, name: &str) -> Option<&'a str> {
        spec.envs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn spec_completa_tem_program_cwd_e_todas_as_envs() {
        let (base, version_dir, profile_dir) = setup("completa");
        let entry = fake_entry(&version_dir, None);
        let cfg = settings(Some(42), Some(8), Some(90));

        let spec = build_launch_spec(&entry, &profile_dir, &cfg, None).expect("spec válida");

        assert_eq!(spec.program, entry.exe_path);
        assert_eq!(spec.cwd, profile_dir);
        let profile_str = profile_dir.to_string_lossy().into_owned();
        assert_eq!(
            env_value(&spec, "VOXEL_PROFILE_DIR"),
            Some(profile_str.as_str())
        );
        assert_eq!(env_value(&spec, "VOXEL_SEED"), Some("42"));
        assert_eq!(env_value(&spec, "VOXEL_RENDER_DISTANCE"), Some("8"));
        assert_eq!(env_value(&spec, "VOXEL_FOV"), Some("90"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn spec_sem_opcionais_so_tem_voxel_profile_dir() {
        let (base, version_dir, profile_dir) = setup("minima");
        let entry = fake_entry(&version_dir, None);
        let cfg = settings(None, None, None);

        let spec = build_launch_spec(&entry, &profile_dir, &cfg, None).expect("spec válida");

        assert_eq!(
            spec.envs,
            vec![(
                "VOXEL_PROFILE_DIR".to_string(),
                profile_dir.to_string_lossy().into_owned()
            )]
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn render_fora_da_faixa_vira_16_via_clamp() {
        let (base, version_dir, profile_dir) = setup("clamp");
        let entry = fake_entry(&version_dir, None);
        let cfg = settings(None, Some(999), None);

        let spec = build_launch_spec(&entry, &profile_dir, &cfg, None).expect("spec válida");

        assert_eq!(env_value(&spec, "VOXEL_RENDER_DISTANCE"), Some("16"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn exe_inexistente_retorna_erro() {
        let (base, version_dir, profile_dir) = setup("sem-exe");
        let mut entry = fake_entry(&version_dir, None);
        entry.exe_exists = false;

        let result = build_launch_spec(&entry, &profile_dir, &settings(None, None, None), None);

        assert!(result.is_err(), "esperado Err, obtido {result:?}");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn profile_dir_inexistente_retorna_erro() {
        let (base, version_dir, _profile_dir) = setup("sem-perfil");
        let entry = fake_entry(&version_dir, None);
        let missing = base.join("perfil-que-nao-existe");

        let result =
            build_launch_spec(&entry, &missing, &settings(None, None, None), None);

        assert!(result.is_err(), "esperado Err, obtido {result:?}");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn integridade_match_para_conteudo_abc() {
        let (base, version_dir, _profile_dir) = setup("match");
        fs::write(version_dir.join("voxel-skeleton.exe"), b"abc").expect("escrever exe fake");
        let entry = fake_entry(&version_dir, Some(ABC_SHA256));

        assert_eq!(verify_integrity(&entry), Integrity::Match);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn integridade_compara_sem_distinguir_maiusculas() {
        let (base, version_dir, _profile_dir) = setup("match-maiusculo");
        fs::write(version_dir.join("voxel-skeleton.exe"), b"abc").expect("escrever exe fake");
        let entry = fake_entry(&version_dir, Some(&ABC_SHA256.to_uppercase()));

        assert_eq!(verify_integrity(&entry), Integrity::Match);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn integridade_mismatch_traz_esperado_e_atual() {
        let (base, version_dir, _profile_dir) = setup("mismatch");
        fs::write(version_dir.join("voxel-skeleton.exe"), b"abc").expect("escrever exe fake");
        let wrong = "0".repeat(64);
        let entry = fake_entry(&version_dir, Some(&wrong));

        assert_eq!(
            verify_integrity(&entry),
            Integrity::Mismatch {
                expected: wrong,
                actual: ABC_SHA256.to_string(),
            }
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn integridade_sem_sha_no_manifesto_e_not_configured() {
        let (base, version_dir, _profile_dir) = setup("sem-sha");
        fs::write(version_dir.join("voxel-skeleton.exe"), b"abc").expect("escrever exe fake");
        let entry = fake_entry(&version_dir, None);

        assert_eq!(verify_integrity(&entry), Integrity::NotConfigured);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn integridade_exe_sumido_e_missing_exe() {
        let base = temp_dir("missing");
        let version_dir = base.join("v0.1");
        fs::create_dir_all(&version_dir).expect("criar version dir");
        // exe NÃO criado de propósito.
        let entry = fake_entry(&version_dir, Some(ABC_SHA256));

        assert_eq!(verify_integrity(&entry), Integrity::MissingExe);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn remove_envs_exato_e_sem_texture_dir() {
        let (base, version_dir, profile_dir) = setup("remove-envs");
        let entry = fake_entry(&version_dir, None);

        let spec = build_launch_spec(&entry, &profile_dir, &settings(None, None, None), None)
            .expect("spec válida");

        assert_eq!(
            spec.remove_envs,
            vec![
                "VOXEL_PROFILE_DIR".to_string(),
                "VOXEL_WORLD".to_string(),
                "VOXEL_SEED".to_string(),
                "VOXEL_RENDER_DISTANCE".to_string(),
                "VOXEL_FOV".to_string(),
                "VOXEL_MEMORY_MB".to_string(),
                "VOXEL_WORLDS_DIR".to_string(),
            ]
        );
        assert!(
            !spec
                .remove_envs
                .iter()
                .any(|key| key == "VOXEL_TEXTURE_DIR"),
            "VOXEL_TEXTURE_DIR fica fora de propósito (herdada intacta)"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn memory_mb_some_entra_clampado_depois_das_envs_de_settings() {
        let (base, version_dir, profile_dir) = setup("memory-some");
        let entry = fake_entry(&version_dir, None);
        let cfg = settings(Some(42), Some(8), Some(90));

        let spec = build_launch_spec(&entry, &profile_dir, &cfg, Some(100)).expect("spec válida");

        assert_eq!(env_value(&spec, "VOXEL_MEMORY_MB"), Some("512"));
        let pos_fov = spec
            .envs
            .iter()
            .position(|(key, _)| key == "VOXEL_FOV")
            .expect("env de FOV presente");
        let pos_memory = spec
            .envs
            .iter()
            .position(|(key, _)| key == "VOXEL_MEMORY_MB")
            .expect("env de memória presente");
        assert!(
            pos_memory > pos_fov,
            "VOXEL_MEMORY_MB entra depois das envs de settings"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn memory_mb_none_ausente_e_topo_clampa_8192() {
        let (base, version_dir, profile_dir) = setup("memory-none-topo");
        let entry = fake_entry(&version_dir, None);
        let cfg = settings(None, None, None);

        let sem_memoria =
            build_launch_spec(&entry, &profile_dir, &cfg, None).expect("spec válida");
        assert_eq!(env_value(&sem_memoria, "VOXEL_MEMORY_MB"), None);

        let topo =
            build_launch_spec(&entry, &profile_dir, &cfg, Some(99999)).expect("spec válida");
        assert_eq!(env_value(&topo, "VOXEL_MEMORY_MB"), Some("8192"));

        let meio =
            build_launch_spec(&entry, &profile_dir, &cfg, Some(4096)).expect("spec válida");
        assert_eq!(env_value(&meio, "VOXEL_MEMORY_MB"), Some("4096"));

        let _ = fs::remove_dir_all(&base);
    }
}
