//! Game launching for the launcher.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sha2::{Digest, Sha256};

use crate::logs::{self, LogEntry, LogStream};
use crate::manifest::VersionEntry;
use crate::profile::{GpuMode, ProfileSettings, MEMORY_MB_MAX, MEMORY_MB_MIN};

/// Especificação pura do lançamento: programa, argumentos, diretório de
/// trabalho e envs. Construir isto NUNCA executa o jogo — quem executa é
/// `launch`/`launch_logged`.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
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
        args: Vec::new(),
        cwd: profile_dir.to_path_buf(),
        envs,
        remove_envs,
    })
}

/// `build_launch_spec` + as escolhas da UI que viram env: adapter de GPU
/// (`VOXEL_GPU`, só `warp` existe) e nome do jogador (`VOXEL_JAVA_NAME`).
/// As duas chaves entram também em `remove_envs` para nunca herdar valor de
/// outro processo quando a opção está no padrão.
pub fn build_launch_spec_opts(
    entry: &VersionEntry,
    profile_dir: &Path,
    settings: &ProfileSettings,
    memory_mb: Option<u32>,
    gpu: GpuMode,
    player_name: Option<&str>,
) -> Result<LaunchSpec, String> {
    let mut spec = build_launch_spec(entry, profile_dir, settings, memory_mb)?;
    spec.remove_envs.push("VOXEL_GPU".to_string());
    if let Some(value) = gpu.env_value() {
        spec.envs.push(("VOXEL_GPU".to_string(), value.to_string()));
    }
    spec.remove_envs.push("VOXEL_JAVA_NAME".to_string());
    if let Some(name) = player_name.map(str::trim).filter(|name| !name.is_empty()) {
        spec.envs.push(("VOXEL_JAVA_NAME".to_string(), name.to_string()));
    }
    Ok(spec)
}

pub fn launch(spec: &LaunchSpec) -> Result<std::process::Child, String> {
    let mut command = Command::new(&spec.program);
    command.args(&spec.args);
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

/// Execução do jogo com a saída capturada: o processo e o canal das linhas
/// de stdout/stderr (que também vão para o arquivo de log em disco).
pub struct GameRun {
    pub child: std::process::Child,
    pub log_path: PathBuf,
    pub log_rx: std::sync::mpsc::Receiver<LogEntry>,
}

/// Cabeçalho gravado no início de cada log de execução (determinístico,
/// sem segredos: só programa/cwd/envs da spec).
pub fn run_header(spec: &LaunchSpec, secs: u64) -> String {
    let mut header = format!(
        "=== Voxel Launcher · execução {} ===\n",
        logs::timestamp_from_secs(secs)
    );
    header.push_str(&format!("programa: {}\n", spec.program.display()));
    header.push_str(&format!("cwd: {}\n", spec.cwd.display()));
    for (key, value) in &spec.envs {
        header.push_str(&format!("env {key}={value}\n"));
    }
    header.push('\n');
    header
}

/// Lança o jogo com stdout/stderr em pipe (sem console abrindo junto),
/// grava cada linha em `log_path` (`[HH:MM:SS] [out|err] texto`) e devolve
/// as linhas por canal para a aba Logs. O processo roda por conta própria.
pub fn launch_logged(spec: &LaunchSpec, log_path: &Path) -> Result<GameRun, String> {
    if let Some(parent) = log_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Não criei {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(log_path, run_header(spec, logs::now_secs()))
        .map_err(|e| format!("Não gravei {}: {e}", log_path.display()))?;

    let mut command = Command::new(&spec.program);
    command.args(&spec.args);
    command.current_dir(&spec.cwd);
    for key in &spec.remove_envs {
        command.env_remove(key);
    }
    command.envs(spec.envs.iter().cloned());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Sem console junto do launcher: o pipe captura a saída e nenhuma janela
    // de terminal abre para o processo do jogo.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| {
        format!(
            "Não foi possível iniciar {}: {e}",
            spec.program.display()
        )
    })?;

    let (tx, rx) = std::sync::mpsc::channel::<LogEntry>();
    let pipes: [(LogStream, Option<Box<dyn Read + Send>>); 2] = [
        (
            LogStream::Out,
            child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
        ),
        (
            LogStream::Err,
            child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
        ),
    ];
    for (stream, pipe) in pipes {
        let Some(pipe) = pipe else { continue };
        let tx = tx.clone();
        let path = log_path.to_path_buf();
        std::thread::spawn(move || {
            let mut writer = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .ok();
            for line in BufReader::new(pipe).lines() {
                let Ok(line) = line else { break };
                let time = logs::time_hms_from_secs(logs::now_secs());
                if let Some(writer) = writer.as_mut() {
                    let _ = writeln!(writer, "{}", logs::format_entry(&time, stream, &line));
                    let _ = writer.flush();
                }
                if tx
                    .send(LogEntry {
                        time,
                        stream,
                        text: line,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
    }
    drop(tx);

    Ok(GameRun {
        child,
        log_path: log_path.to_path_buf(),
        log_rx: rx,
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
    fn opts_gpu_e_nome_viram_envs_e_remocoes() {
        let (base, version_dir, profile_dir) = setup("opts");
        let entry = fake_entry(&version_dir, None);
        let cfg = settings(None, None, None);

        let spec = build_launch_spec_opts(
            &entry,
            &profile_dir,
            &cfg,
            None,
            GpuMode::Warp,
            Some(" Steve_1 "),
        )
        .expect("spec válida");
        assert_eq!(env_value(&spec, "VOXEL_GPU"), Some("warp"));
        assert_eq!(env_value(&spec, "VOXEL_JAVA_NAME"), Some("Steve_1"));
        assert!(spec.remove_envs.iter().any(|key| key == "VOXEL_GPU"));
        assert!(spec.remove_envs.iter().any(|key| key == "VOXEL_JAVA_NAME"));

        // Padrão: nada é definido, mas as chaves herdadas são removidas.
        let spec =
            build_launch_spec_opts(&entry, &profile_dir, &cfg, None, GpuMode::Auto, None)
                .expect("spec válida");
        assert_eq!(env_value(&spec, "VOXEL_GPU"), None);
        assert_eq!(env_value(&spec, "VOXEL_JAVA_NAME"), None);
        assert!(spec.remove_envs.iter().any(|key| key == "VOXEL_GPU"));
        assert!(spec.remove_envs.iter().any(|key| key == "VOXEL_JAVA_NAME"));

        // Nome em branco não vira env.
        let spec = build_launch_spec_opts(
            &entry,
            &profile_dir,
            &cfg,
            None,
            GpuMode::Auto,
            Some("   "),
        )
        .expect("spec válida");
        assert_eq!(env_value(&spec, "VOXEL_JAVA_NAME"), None);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn run_header_lista_programa_cwd_e_envs() {
        let (base, version_dir, profile_dir) = setup("header");
        let entry = fake_entry(&version_dir, None);
        let spec = build_launch_spec_opts(
            &entry,
            &profile_dir,
            &settings(None, None, None),
            None,
            GpuMode::Warp,
            Some("abc"),
        )
        .expect("spec válida");
        let header = run_header(&spec, 0);
        assert!(header.starts_with("=== Voxel Launcher · execução 1970-01-01 00:00:00 ==="));
        assert!(header.contains(&format!("programa: {}", entry.exe_path.display())));
        assert!(header.contains(&format!("cwd: {}", profile_dir.display())));
        assert!(header.contains("env VOXEL_GPU=warp"));
        assert!(header.contains("env VOXEL_JAVA_NAME=abc"));
        assert!(header.ends_with("\n\n"));
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn launch_logged_captura_stdout_stderr_no_arquivo_e_no_canal() {
        let base = temp_dir("logged");
        let log_path = base.join("logs").join("run.txt");
        let spec = LaunchSpec {
            program: PathBuf::from("cmd.exe"),
            args: vec![
                "/C".to_string(),
                "echo linha-out & echo linha-err 1>&2".to_string(),
            ],
            cwd: base.clone(),
            envs: Vec::new(),
            remove_envs: Vec::new(),
        };
        let mut run = launch_logged(&spec, &log_path).expect("spawn cmd");

        let mut entries = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            match run
                .log_rx
                .recv_timeout(std::time::Duration::from_millis(200))
            {
                Ok(entry) => entries.push(entry),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let _ = run.child.wait();

        let text = fs::read_to_string(&log_path).expect("log gravado");
        assert!(text.contains("=== Voxel Launcher"), "{text}");
        assert!(text.contains("linha-out"), "{text}");
        assert!(text.contains("linha-err"), "{text}");
        assert!(entries
            .iter()
            .any(|e| e.text.contains("linha-out") && e.stream == LogStream::Out));
        assert!(entries
            .iter()
            .any(|e| e.text.contains("linha-err") && e.stream == LogStream::Err));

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
