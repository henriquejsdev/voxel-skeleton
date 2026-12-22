//! Profile management for the launcher.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_PROFILE: &str = "default";
pub const SETTINGS_SCHEMA: u32 = 1;

fn default_schema_version() -> u32 {
    SETTINGS_SCHEMA
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProfileSettings {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub seed: Option<u64>,
    pub render_distance: Option<u32>,
    pub fov: Option<u32>,
}

impl Default for ProfileSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA,
            seed: None,
            render_distance: None,
            fov: None,
        }
    }
}

impl ProfileSettings {
    pub fn clamped(mut self) -> Self {
        if let Some(render_distance) = self.render_distance {
            self.render_distance = Some(render_distance.clamp(2, 16));
        }
        if let Some(fov) = self.fov {
            self.fov = Some(fov.clamp(50, 100));
        }
        self
    }
}

pub fn valid_profile_name(name: &str) -> bool {
    if name.chars().count() > 32 {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Root of the launcher profiles shared by every installed version:
/// the `profiles` folder next to the `versions` folder that holds the
/// version dirs. A skin, player name, pack set or per-profile setting
/// configured once therefore applies to all versions. Tests use a temp
/// version dir, so they get their own sibling `profiles` folder.
pub fn shared_profiles_root(version_dir: &Path) -> PathBuf {
    match version_dir.parent() {
        Some(parent) => parent.join("profiles"),
        None => version_dir.join("profiles"),
    }
}

/// Directory of one profile (shared across versions, see
/// [`shared_profiles_root`]).
pub fn profile_dir(version_dir: &Path, name: &str) -> Option<PathBuf> {
    if valid_profile_name(name) {
        Some(shared_profiles_root(version_dir).join(name))
    } else {
        None
    }
}

fn invalid_name_error(name: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("invalid profile name: {name:?}"),
    )
}

pub fn ensure_profile(version_dir: &Path, name: &str) -> io::Result<PathBuf> {
    let dir = profile_dir(version_dir, name).ok_or_else(|| invalid_name_error(name))?;
    fs::create_dir_all(dir.join("resourcepacks"))?;
    fs::create_dir_all(dir.join("saves"))?;
    let settings_path = dir.join("settings.json");
    if !settings_path.exists() {
        save_settings(&dir, &ProfileSettings::default())?;
    }
    Ok(dir)
}

pub fn list_profiles(version_dir: &Path) -> Vec<String> {
    let entries = match fs::read_dir(shared_profiles_root(version_dir)) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|s| s.to_owned()) else {
            continue;
        };
        if valid_profile_name(&name) {
            names.push(name);
        }
    }
    names.sort();
    names
}

pub fn load_settings(profile_dir: &Path) -> ProfileSettings {
    let text = match fs::read_to_string(profile_dir.join("settings.json")) {
        Ok(text) => text,
        Err(_) => return ProfileSettings::default(),
    };
    let parsed: ProfileSettings = match serde_json::from_str(&text) {
        Ok(parsed) => parsed,
        Err(_) => return ProfileSettings::default(),
    };
    if parsed.schema_version != SETTINGS_SCHEMA {
        return ProfileSettings::default();
    }
    parsed.clamped()
}

pub fn save_settings(profile_dir: &Path, settings: &ProfileSettings) -> io::Result<()> {
    fs::create_dir_all(profile_dir)?;
    let json = serde_json::to_string_pretty(&settings.clone().clamped())?;
    fs::write(profile_dir.join("settings.json"), json)
}

/// RAM mínima aceita nas configurações do launcher (MB).
pub const MEMORY_MB_MIN: u32 = 512;
/// RAM máxima aceita nas configurações do launcher (MB).
pub const MEMORY_MB_MAX: u32 = 8192;
/// RAM padrão das configurações do launcher (MB).
pub const MEMORY_MB_DEFAULT: u32 = 2048;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Pt,
    En,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum OnLaunch {
    #[default]
    Keep,
    Minimize,
    Close,
}

/// Adapter de GPU repassado ao jogo via `VOXEL_GPU`.
/// O jogo só entende `warp` (força o adaptador de software WARP primeiro);
/// sem a variável ele ranqueia os adaptadores reais e usa o melhor.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum GpuMode {
    /// Automático: GPU real primeiro (o jogo escolhe o melhor adaptador).
    #[default]
    Auto,
    /// Força o WARP (renderização por software da Microsoft).
    Warp,
}

impl GpuMode {
    /// Valor de `VOXEL_GPU` para o jogo (`None` = não definir; o jogo usa o
    /// ranqueamento automático de adaptadores).
    pub fn env_value(self) -> Option<&'static str> {
        match self {
            GpuMode::Auto => None,
            GpuMode::Warp => Some("warp"),
        }
    }

    /// Todas as opções, na ordem de exibição na UI.
    pub const ALL: [GpuMode; 2] = [GpuMode::Auto, GpuMode::Warp];
}

fn default_true() -> bool {
    true
}

/// Configurações próprias do launcher (separadas das do jogo/perfil).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct LauncherSettings {
    pub lang: Lang,
    pub memory_mb: u32,
    pub on_launch: OnLaunch,
    /// Token somente-leitura pro updater (GitHub Releases privado).
    /// Fica só neste arquivo local (fora do git); vazio = sem token.
    #[serde(default)]
    pub github_token: String,
    /// Esconde da lista as versões da linha legada 0.x.
    #[serde(default)]
    pub hide_legacy: bool,
    /// Mostra separadores de grupo na lista de versões.
    #[serde(default = "default_true")]
    pub group_versions: bool,
    /// Adapter de GPU repassado ao jogo (`VOXEL_GPU`).
    #[serde(default)]
    pub gpu: GpuMode,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            lang: Lang::Pt,
            memory_mb: MEMORY_MB_DEFAULT,
            on_launch: OnLaunch::Keep,
            github_token: String::new(),
            hide_legacy: false,
            group_versions: true,
            gpu: GpuMode::Auto,
        }
    }
}

impl LauncherSettings {
    pub fn clamped(mut self) -> Self {
        self.memory_mb = self.memory_mb.clamp(MEMORY_MB_MIN, MEMORY_MB_MAX);
        self
    }
}

/// Lê `launcher-settings.json` em `path` (caminho do arquivo).
/// Ausente ou corrompido ⇒ default; retorno sempre clampado; nunca panic.
pub fn load_launcher_settings(path: &Path) -> LauncherSettings {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return LauncherSettings::default(),
    };
    let parsed: LauncherSettings = match serde_json::from_str(&text) {
        Ok(parsed) => parsed,
        Err(_) => return LauncherSettings::default(),
    };
    parsed.clamped()
}

/// Grava clampado (pretty) em `path` (caminho do arquivo), criando pastas-mãe.
pub fn save_launcher_settings(path: &Path, settings: &LauncherSettings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(&settings.clone().clamped())?;
    fs::write(path, json)
}

pub fn delete_profile(version_dir: &Path, name: &str) -> io::Result<()> {
    let dir = profile_dir(version_dir, name).ok_or_else(|| invalid_name_error(name))?;
    fs::remove_dir_all(dir)
}

/// Arquivo (no perfil) com o nome de jogador usado no jogo/LAN/servidores.
/// O jogo lê esse nome da env. `VOXEL_JAVA_NAME`; o launcher a define no
/// lançamento a partir deste arquivo.
pub const PLAYER_NAME_FILE: &str = "player-name.txt";
/// Tamanho máximo do nome (limite de username do protocolo Java).
pub const PLAYER_NAME_MAX: usize = 16;

pub fn player_name_path(profile_dir: &Path) -> PathBuf {
    profile_dir.join(PLAYER_NAME_FILE)
}

/// Valida e normaliza um nome de jogador: 1–16 caracteres, letras/números/_
/// (o charset que o protocolo Java aceita sem escape). Devolve o nome
/// aparado quando válido.
pub fn validate_player_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Nome de jogador vazio.".to_string());
    }
    if name.chars().count() > PLAYER_NAME_MAX {
        return Err(format!(
            "Nome de jogador longo demais: {} caracteres (máximo {PLAYER_NAME_MAX}).",
            name.chars().count()
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(
            "Nome de jogador inválido: use só letras, números e _ (sem espaços).".to_string(),
        );
    }
    Ok(name.to_string())
}

/// Nome salvo no perfil, se houver e for válido (arquivo ausente/inválido ⇒ None).
pub fn load_player_name(profile_dir: &Path) -> Option<String> {
    let text = fs::read_to_string(player_name_path(profile_dir)).ok()?;
    validate_player_name(&text).ok()
}

/// Grava o nome no perfil. Nome vazio remove o arquivo (volta ao padrão do
/// jogo: `VoxelPlayer`). Nome inválido é erro e não altera nada.
pub fn save_player_name(profile_dir: &Path, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return match fs::remove_file(player_name_path(profile_dir)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Não consegui limpar o nome do jogador: {e}")),
        };
    }
    let name = validate_player_name(name)?;
    fs::create_dir_all(profile_dir)
        .map_err(|e| format!("Não criei {}: {e}", profile_dir.display()))?;
    fs::write(player_name_path(profile_dir), name)
        .map_err(|e| format!("Não gravei o nome do jogador: {e}"))
}

#[derive(Clone, Debug)]
pub struct WorldEntry {
    pub name: String,
    pub path: PathBuf,
}

pub fn list_worlds(profile_dir: &Path) -> Vec<WorldEntry> {
    let entries = match fs::read_dir(profile_dir.join("saves")) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut worlds = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|s| s.to_owned()) else {
            continue;
        };
        worlds.push(WorldEntry {
            name,
            path: entry.path(),
        });
    }
    worlds.sort_by(|a, b| a.name.cmp(&b.name));
    worlds
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "voxel-launcher-profile-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn valid_profile_names() {
        assert!(valid_profile_name("default"));
        assert!(valid_profile_name("perfil-1_x"));
        assert!(valid_profile_name("a"));
        assert!(valid_profile_name(&"a".repeat(32)));
        assert!(valid_profile_name("ABC123"));
    }

    #[test]
    fn invalid_profile_names() {
        assert!(!valid_profile_name("../x"));
        assert!(!valid_profile_name("a/b"));
        assert!(!valid_profile_name(""));
        assert!(!valid_profile_name(" nome"));
        assert!(!valid_profile_name(&"a".repeat(33)));
        assert!(!valid_profile_name(".hidden"));
        assert!(!valid_profile_name("-leading-dash"));
        assert!(!valid_profile_name("_leading_underscore"));
        assert!(!valid_profile_name("has space"));
        assert!(!valid_profile_name("has.dot"));
        assert!(!valid_profile_name("a\\b"));
    }

    #[test]
    fn constants_and_default_schema() {
        assert_eq!(DEFAULT_PROFILE, "default");
        assert_eq!(SETTINGS_SCHEMA, 1);
        let d = ProfileSettings::default();
        assert_eq!(d.schema_version, SETTINGS_SCHEMA);
        assert_eq!(d.seed, None);
        assert_eq!(d.render_distance, None);
        assert_eq!(d.fov, None);
        // serde default for missing schema_version
        let parsed: ProfileSettings =
            serde_json::from_str(r#"{"seed": 7}"#).expect("parse partial settings");
        assert_eq!(parsed.schema_version, SETTINGS_SCHEMA);
        assert_eq!(parsed.seed, Some(7));
    }

    #[test]
    fn profile_dir_valid_and_invalid() {
        // Profiles are shared by every version: they live next to the
        // `versions` folder, not inside one version.
        let version = Path::new("install/versions/v1");
        assert_eq!(
            profile_dir(version, "default"),
            Some(Path::new("install/versions/profiles").join("default"))
        );
        assert_eq!(profile_dir(version, "../x"), None);
        assert_eq!(profile_dir(version, ""), None);
    }

    #[test]
    fn ensure_profile_creates_structure_and_settings() {
        let root = unique_temp("ensure");
        let version_dir = root.join("version");
        let dir = ensure_profile(&version_dir, "default").expect("ensure profile");
        assert_eq!(dir, root.join("profiles").join("default"));
        assert!(dir.join("resourcepacks").is_dir());
        assert!(dir.join("saves").is_dir());
        assert!(dir.join("settings.json").is_file());
        let loaded = load_settings(&dir);
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA);
        assert_eq!(loaded.seed, None);
        cleanup(&root);
    }

    #[test]
    fn ensure_profile_does_not_overwrite_edited_settings() {
        let root = unique_temp("ensure-keep");
        let version_dir = root.join("version");
        let dir = ensure_profile(&version_dir, "mine").expect("ensure profile");
        let edited = ProfileSettings {
            schema_version: SETTINGS_SCHEMA,
            seed: Some(42),
            render_distance: Some(10),
            fov: Some(80),
        };
        save_settings(&dir, &edited).expect("save edited");
        let before = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        ensure_profile(&version_dir, "mine").expect("re-ensure profile");
        let after = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        assert_eq!(before, after);
        assert_eq!(load_settings(&dir).seed, Some(42));
        cleanup(&root);
    }

    #[test]
    fn ensure_profile_invalid_name_is_err() {
        let root = unique_temp("ensure-invalid");
        let version_dir = root.join("version");
        let result = ensure_profile(&version_dir, "../x");
        assert!(result.is_err());
        cleanup(&root);
    }

    #[test]
    fn save_load_roundtrip_preserves_values() {
        let root = unique_temp("roundtrip");
        // profile dir does not exist yet: save must create parent folders
        let profile = root.join("version").join("profiles").join("p1");
        let settings = ProfileSettings {
            schema_version: SETTINGS_SCHEMA,
            seed: Some(12345),
            render_distance: Some(8),
            fov: Some(90),
        };
        save_settings(&profile, &settings).expect("save settings");
        let loaded = load_settings(&profile);
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA);
        assert_eq!(loaded.seed, Some(12345));
        assert_eq!(loaded.render_distance, Some(8));
        assert_eq!(loaded.fov, Some(90));
        cleanup(&root);
    }

    #[test]
    fn clamp_limits_render_and_fov() {
        let high = ProfileSettings {
            schema_version: SETTINGS_SCHEMA,
            seed: Some(9),
            render_distance: Some(999),
            fov: Some(5),
        }
        .clamped();
        assert_eq!(high.render_distance, Some(16));
        assert_eq!(high.fov, Some(50));
        assert_eq!(high.seed, Some(9));
        assert_eq!(high.schema_version, SETTINGS_SCHEMA);

        let low = ProfileSettings {
            schema_version: SETTINGS_SCHEMA,
            seed: None,
            render_distance: Some(0),
            fov: Some(500),
        }
        .clamped();
        assert_eq!(low.render_distance, Some(2));
        assert_eq!(low.fov, Some(100));

        let none = ProfileSettings::default().clamped();
        assert_eq!(none.render_distance, None);
        assert_eq!(none.fov, None);

        // in-range values unchanged
        let ok = ProfileSettings {
            schema_version: SETTINGS_SCHEMA,
            seed: Some(1),
            render_distance: Some(12),
            fov: Some(75),
        }
        .clamped();
        assert_eq!(ok.render_distance, Some(12));
        assert_eq!(ok.fov, Some(75));
    }

    #[test]
    fn saved_out_of_range_values_are_read_clamped() {
        let root = unique_temp("clamp-disk");
        let profile = root.join("profile");
        let settings = ProfileSettings {
            schema_version: SETTINGS_SCHEMA,
            seed: Some(3),
            render_distance: Some(999),
            fov: Some(5),
        };
        save_settings(&profile, &settings).expect("save settings");
        let loaded = load_settings(&profile);
        assert_eq!(loaded.render_distance, Some(16));
        assert_eq!(loaded.fov, Some(50));
        assert_eq!(loaded.seed, Some(3));
        cleanup(&root);
    }

    #[test]
    fn load_missing_settings_is_default() {
        let root = unique_temp("load-missing");
        let loaded = load_settings(&root);
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA);
        assert_eq!(loaded.seed, None);
        assert_eq!(loaded.render_distance, None);
        assert_eq!(loaded.fov, None);
        cleanup(&root);
    }

    #[test]
    fn load_corrupt_settings_is_default_without_panic() {
        let root = unique_temp("load-corrupt");
        std::fs::write(root.join("settings.json"), "this is {{{ not json").unwrap();
        let loaded = load_settings(&root);
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA);
        assert_eq!(loaded.seed, None);
        assert_eq!(loaded.render_distance, None);
        assert_eq!(loaded.fov, None);
        cleanup(&root);
    }

    #[test]
    fn load_wrong_schema_is_default_without_panic() {
        let root = unique_temp("load-schema99");
        std::fs::write(
            root.join("settings.json"),
            r#"{"schema_version": 99, "seed": 5, "render_distance": 8, "fov": 90}"#,
        )
        .unwrap();
        let loaded = load_settings(&root);
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA);
        assert_eq!(loaded.seed, None);
        assert_eq!(loaded.render_distance, None);
        assert_eq!(loaded.fov, None);
        cleanup(&root);
    }

    #[test]
    fn delete_invalid_profile_errs_and_deletes_nothing() {
        let root = unique_temp("delete-invalid");
        let version_dir = root.join("version");
        let dir = ensure_profile(&version_dir, "default").expect("ensure profile");
        let sentinel = dir.join("keep.txt");
        std::fs::write(&sentinel, "keep").unwrap();
        let result = delete_profile(&version_dir, "../x");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput
        );
        assert!(sentinel.is_file());
        assert!(dir.is_dir());
        cleanup(&root);
    }

    #[test]
    fn delete_valid_profile_removes_it() {
        let root = unique_temp("delete-valid");
        let version_dir = root.join("version");
        let dir = ensure_profile(&version_dir, "gone").expect("ensure profile");
        assert!(dir.is_dir());
        delete_profile(&version_dir, "gone").expect("delete profile");
        assert!(!dir.exists());
        cleanup(&root);
    }

    #[test]
    fn list_profiles_missing_is_empty_and_sorted_valid_only() {
        let root = unique_temp("list-profiles");
        let version_dir = root.join("version");
        assert!(list_profiles(&version_dir).is_empty());

        let profiles = root.join("profiles");
        for name in ["beta", "alpha", "default"] {
            std::fs::create_dir_all(profiles.join(name)).unwrap();
        }
        std::fs::create_dir_all(profiles.join(".hidden")).unwrap();
        std::fs::write(profiles.join("afile"), "x").unwrap();

        assert_eq!(
            list_profiles(&version_dir),
            vec![
                "alpha".to_string(),
                "beta".to_string(),
                "default".to_string()
            ]
        );
        cleanup(&root);
    }

    #[test]
    fn list_worlds_without_saves_is_empty() {
        let root = unique_temp("worlds-empty");
        let profile = root.join("profile");
        std::fs::create_dir_all(&profile).unwrap();
        assert!(list_worlds(&profile).is_empty());
        // also when the profile dir itself does not exist
        assert!(list_worlds(&root.join("nonexistent")).is_empty());
        cleanup(&root);
    }

    #[test]
    fn list_worlds_sorted_dirs_only() {
        let root = unique_temp("worlds-sorted");
        let profile = root.join("profile");
        let saves = profile.join("saves");
        for name in ["zeta", "alpha"] {
            std::fs::create_dir_all(saves.join(name)).unwrap();
        }
        std::fs::write(saves.join("afile"), "x").unwrap();

        let worlds = list_worlds(&profile);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "zeta"]);
        assert_eq!(worlds[0].path, saves.join("alpha"));
        assert_eq!(worlds[1].path, saves.join("zeta"));
        cleanup(&root);
    }

    #[test]
    fn launcher_settings_default_is_pt_2048_keep() {
        let d = LauncherSettings::default();
        assert_eq!(d.lang, Lang::Pt);
        assert_eq!(d.memory_mb, 2048);
        assert_eq!(d.on_launch, OnLaunch::Keep);
    }

    #[test]
    fn launcher_settings_roundtrip_en_8192_close() {
        let root = unique_temp("launcher-roundtrip");
        // parent folders do not exist yet: save must create them
        let path = root.join("sub").join("launcher-settings.json");
        let settings = LauncherSettings {
            lang: Lang::En,
            memory_mb: 8192,
            on_launch: OnLaunch::Close,
            github_token: "tok-de-teste".to_string(),
            hide_legacy: true,
            group_versions: false,
            gpu: GpuMode::Warp,
        };
        save_launcher_settings(&path, &settings).expect("save launcher settings");
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"en\""), "json deve ter lang en: {raw}");
        let loaded = load_launcher_settings(&path);
        assert_eq!(loaded, settings);
        cleanup(&root);
    }

    #[test]
    fn launcher_settings_clamp_on_read() {
        let root = unique_temp("launcher-clamp");
        let path = root.join("launcher-settings.json");
        std::fs::write(&path, r#"{"lang":"pt","memory_mb":100,"on_launch":"keep"}"#).unwrap();
        assert_eq!(load_launcher_settings(&path).memory_mb, 512);
        std::fs::write(
            &path,
            r#"{"lang":"en","memory_mb":99999,"on_launch":"minimize"}"#,
        )
        .unwrap();
        let loaded = load_launcher_settings(&path);
        assert_eq!(loaded.memory_mb, 8192);
        assert_eq!(loaded.lang, Lang::En);
        assert_eq!(loaded.on_launch, OnLaunch::Minimize);
        cleanup(&root);
    }

    #[test]
    fn launcher_settings_missing_or_corrupt_is_default() {
        let root = unique_temp("launcher-default");
        let missing = root.join("nao-existe.json");
        assert_eq!(
            load_launcher_settings(&missing),
            LauncherSettings::default()
        );
        let corrupt = root.join("corrompido.json");
        std::fs::write(&corrupt, "this is {{{ not json").unwrap();
        assert_eq!(
            load_launcher_settings(&corrupt),
            LauncherSettings::default()
        );
        cleanup(&root);
    }

    #[test]
    fn launcher_settings_new_fields_default_and_tolerant() {
        let d = LauncherSettings::default();
        assert!(!d.hide_legacy);
        assert!(d.group_versions, "separadores ligados por padrão");
        assert_eq!(d.gpu, GpuMode::Auto);

        // JSON antigo (sem os campos novos) continua carregando com os padrões.
        let root = unique_temp("launcher-old-json");
        let path = root.join("launcher-settings.json");
        std::fs::write(&path, r#"{"lang":"en","memory_mb":4096,"on_launch":"keep"}"#).unwrap();
        let loaded = load_launcher_settings(&path);
        assert_eq!(loaded.lang, Lang::En);
        assert_eq!(loaded.memory_mb, 4096);
        assert!(!loaded.hide_legacy);
        assert!(loaded.group_versions);
        assert_eq!(loaded.gpu, GpuMode::Auto);

        // Valores novos roundtripam.
        let edited = LauncherSettings {
            hide_legacy: true,
            group_versions: false,
            gpu: GpuMode::Warp,
            ..LauncherSettings::default()
        };
        save_launcher_settings(&path, &edited).expect("save");
        assert_eq!(load_launcher_settings(&path), edited);
        cleanup(&root);
    }

    #[test]
    fn gpu_mode_env_values() {
        assert_eq!(GpuMode::Auto.env_value(), None);
        assert_eq!(GpuMode::Warp.env_value(), Some("warp"));
        assert_eq!(GpuMode::ALL, [GpuMode::Auto, GpuMode::Warp]);
    }

    #[test]
    fn player_name_validation() {
        assert_eq!(validate_player_name("Steve_1").unwrap(), "Steve_1");
        assert_eq!(validate_player_name("  abc  ").unwrap(), "abc");
        assert_eq!(validate_player_name(&"a".repeat(16)).unwrap(), "a".repeat(16));
        assert!(validate_player_name("").is_err());
        assert!(validate_player_name("   ").is_err());
        assert!(validate_player_name("a b").is_err());
        assert!(validate_player_name("joão").is_err());
        assert!(validate_player_name("a/b").is_err());
        assert!(validate_player_name(&"a".repeat(17)).is_err());
    }

    #[test]
    fn player_name_roundtrip_and_clear() {
        let root = unique_temp("player-name");
        let profile = root.join("profiles").join("default");
        assert_eq!(load_player_name(&profile), None);
        save_player_name(&profile, "Notch_2").expect("save name");
        assert_eq!(load_player_name(&profile).as_deref(), Some("Notch_2"));
        assert_eq!(
            std::fs::read_to_string(player_name_path(&profile)).unwrap(),
            "Notch_2"
        );
        // Inválido não sobrescreve.
        assert!(save_player_name(&profile, "nome inválido").is_err());
        assert_eq!(load_player_name(&profile).as_deref(), Some("Notch_2"));
        // Vazio limpa (e limpar de novo não é erro).
        save_player_name(&profile, "").expect("clear");
        assert_eq!(load_player_name(&profile), None);
        save_player_name(&profile, "  ").expect("clear idempotente");
        cleanup(&root);
    }
}
