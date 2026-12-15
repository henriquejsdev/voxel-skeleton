//! UI egui do Voxel Launcher (janela, tema escuro com acento verde).
//!
//! Páginas: **Versões** (com seletor compacto de perfil), **Skin** e **Configurações**
//! (do próprio launcher). Mundos e opções de jogo vivem no jogo — esta camada
//! apenas repassa o `ProfileSettings` do disco ao lançar.
//! Regra desta camada: erro de usuário/caminho vira texto em `status` — nunca panic.

use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui::{self, Color32, RichText, Vec2};
use voxel_launcher::launch::{build_launch_spec, launch, verify_integrity, Integrity};
use voxel_launcher::manifest::{
    default_root_candidates, discover_versions, find_versions_root, Manifest, VersionEntry,
};
use voxel_launcher::profile::{
    delete_profile, ensure_profile, list_profiles, load_launcher_settings, load_settings,
    profile_dir, save_launcher_settings, valid_profile_name, LauncherSettings, Lang, OnLaunch,
    DEFAULT_PROFILE, MEMORY_MB_MAX, MEMORY_MB_MIN,
};
use voxel_launcher::skin::{
    apply_skin_bytes, apply_skin_png, compose_front_preview, current_skin_file_name,
    decode_skin_rgba, fetch_minotar_skin, is_slim_skin_rgba, load_skin_model, minotar_url,
    remove_skin, save_skin_model, skin_png_path, skin_resourcepacks_dir, SkinModel,
};
use voxel_launcher::updater::{
    check_and_update, download_snapshot, fetch_release_index, is_newer, newest_release,
    UpdateOutcome,
};

/// Mensagens da thread de boot (splash): estágios de progresso e o
/// resumo final (que também vira o status da janela principal).
enum BootMsg {
    Stage(String),
    Done(String),
}

const ACCENT: Color32 = Color32::from_rgb(0x4c, 0xaf, 0x50);
const ACCENT_DARK: Color32 = Color32::from_rgb(0x2e, 0x7d, 0x32);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(0x81, 0xc7, 0x84);
const PANEL_BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
const WINDOW_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
const WARN: Color32 = Color32::from_rgb(0xff, 0xb7, 0x4d);
const DANGER: Color32 = Color32::from_rgb(0xe5, 0x73, 0x73);
const MUTED: Color32 = Color32::from_rgb(0x9e, 0x9e, 0x9e);

/// Arquivo de configurações do próprio launcher (na raiz descoberta, ao lado de `versions/`).
const LAUNCHER_SETTINGS_FILE: &str = "launcher-settings.json";

/// Aplica o tema escuro consistente + acento verde do launcher.
pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = WINDOW_BG;
    visuals.extreme_bg_color = Color32::from_rgb(0x0d, 0x0d, 0x0d);
    visuals.faint_bg_color = Color32::from_rgb(0x24, 0x24, 0x24);
    visuals.hyperlink_color = ACCENT_LIGHT;
    visuals.selection.bg_fill = ACCENT_DARK;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2a, 0x2a, 0x2a);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x2a, 0x2a, 0x2a);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x35, 0x35, 0x35);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x35, 0x35, 0x35);
    visuals.widgets.active.bg_fill = ACCENT_DARK;
    visuals.widgets.active.weak_bg_fill = ACCENT_DARK;
    visuals.widgets.open.bg_fill = Color32::from_rgb(0x35, 0x35, 0x35);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Versoes,
    Skin,
    Configuracoes,
}

/// Rótulo fixo de UI no idioma corrente.
/// (Conteúdo vindo de manifesto é dado e não passa por aqui.)
fn t(lang: Lang, pt: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Pt => pt,
        Lang::En => en,
    }
}

/// Abre uma pasta no Explorer com o caminho como argumento separado.
fn open_folder(path: &Path) -> Result<(), String> {
    Command::new("explorer")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Não foi possível abrir {}: {e}", path.display()))
}

fn display_name(entry: &VersionEntry) -> String {
    match &entry.manifest.name {
        Some(name) if !name.trim().is_empty() => name.clone(),
        _ => entry.dir_name.clone(),
    }
}

fn display_version(entry: &VersionEntry) -> String {
    match &entry.manifest.version {
        Some(version) if !version.trim().is_empty() => version.clone(),
        _ => entry.dir_name.clone(),
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB ({bytes} bytes)", bytes as f64 / 1_000_000.0)
    } else {
        format!("{bytes} bytes")
    }
}

fn tests_text(manifest: &Manifest) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(lib) = manifest.tests.lib {
        parts.push(format!("lib {lib}"));
    }
    if let Some(bin) = manifest.tests.bin {
        parts.push(format!("bin {bin}"));
    }
    if let Some(total) = manifest.tests.total {
        parts.push(format!("total {total}"));
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(" · ")
    }
}

fn integrity_message(integrity: &Integrity) -> (String, Color32) {
    match integrity {
        Integrity::Match => (
            "✓ Integridade verificada: o SHA-256 do executável confere com o manifesto.".to_string(),
            ACCENT_LIGHT,
        ),
        Integrity::NotConfigured => (
            "SHA-256 não configurado neste manifesto — nada para comparar.".to_string(),
            WARN,
        ),
        Integrity::MissingExe => (
            "Executável não encontrado para verificar a integridade.".to_string(),
            DANGER,
        ),
        Integrity::Mismatch { expected, actual } => (
            format!(
                "✗ Integridade divergiu do manifesto.\nEsperado: {expected}\nAtual:     {actual}"
            ),
            DANGER,
        ),
    }
}

fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong());
        ui.add(egui::Label::new(value).wrap_mode(egui::TextWrapMode::Wrap));
    });
}

fn bullet_section(ui: &mut egui::Ui, title: &str, items: &[String], empty_text: &str) {
    ui.label(RichText::new(title).strong());
    if items.is_empty() {
        ui.label(RichText::new(empty_text).color(MUTED));
    } else {
        for item in items {
            ui.label(format!("• {item}"));
        }
    }
    ui.add_space(4.0);
}

pub struct LauncherApp {
    root: Option<PathBuf>,
    versions: Vec<VersionEntry>,
    selected_version: Option<usize>,
    profiles: Vec<String>,
    selected_profile: String,
    page: Page,
    launcher_settings: LauncherSettings,
    integrity_cache: Option<Integrity>,
    pending_delete: Option<String>,
    new_profile_name: String,
    status: String,
    skin_path_input: String,
    skin_player_name: String,
    skin_model: SkinModel,
    skin_preview: Option<egui::TextureHandle>,
    skin_preview_key: String,
    skin_state_profile: Option<String>,
    skin_download_rx: Option<std::sync::mpsc::Receiver<Result<SkinModel, String>>>,
    skin_download_profile: String,
    skin_download_dir: Option<PathBuf>,
    update_rx: Option<std::sync::mpsc::Receiver<Result<UpdateOutcome, String>>>,
    update_status: String,
    boot_rx: Option<std::sync::mpsc::Receiver<BootMsg>>,
    boot_done: bool,
    boot_skipped: bool,
    boot_main_shown: bool,
    boot_splash_closed: bool,
    boot_lines: Vec<String>,
}

impl LauncherApp {
    pub fn new() -> Self {
        let mut app = Self {
            root: None,
            versions: Vec::new(),
            selected_version: None,
            profiles: Vec::new(),
            selected_profile: DEFAULT_PROFILE.to_string(),
            page: Page::Versoes,
            launcher_settings: LauncherSettings::default(),
            integrity_cache: None,
            pending_delete: None,
            new_profile_name: String::new(),
            status: String::new(),
            skin_path_input: String::new(),
            skin_player_name: String::new(),
            skin_model: SkinModel::Wide,
            skin_preview: None,
            skin_preview_key: String::new(),
            skin_state_profile: None,
            skin_download_rx: None,
            skin_download_profile: String::new(),
            skin_download_dir: None,
            update_rx: None,
            update_status: String::new(),
            boot_rx: None,
            boot_done: false,
            boot_skipped: false,
            boot_main_shown: false,
            boot_splash_closed: false,
            boot_lines: Vec::new(),
        };
        // Startup: descobre versões nos candidatos padrão e seleciona a primeira.
        // (Se a raiz for descoberta, refresh_versions também lê launcher-settings.json.)
        app.refresh_versions();
        app.start_boot_check();
        app
    }

    /// Token do GitHub: env tem prioridade; senão o campo local.
    fn github_token(&self) -> String {
        let env_tok = std::env::var("VOXEL_GITHUB_TOKEN").unwrap_or_default();
        if !env_tok.trim().is_empty() {
            env_tok
        } else {
            self.launcher_settings.github_token.clone()
        }
    }

    /// Boot da splash: em thread, verifica atualizações no GitHub e
    /// baixa o snapshot mais novo se faltar localmente. A thread só
    /// manda estágios/resumo pelo canal — nunca toca na UI.
    fn start_boot_check(&mut self) {
        let Some(root) = self.root.clone() else {
            self.boot_done = true;
            return;
        };
        let versions_dir = root.join("versions");
        let token = self.github_token();
        let local_versions: Vec<String> = self
            .versions
            .iter()
            .map(|e| display_version(e))
            .collect();
        let (tx, rx) = std::sync::mpsc::channel::<BootMsg>();
        self.boot_rx = Some(rx);
        self.boot_lines =
            vec!["Procurando versões instaladas…".to_string()];
        std::thread::spawn(move || {
            let stage = |s: String, tx: &std::sync::mpsc::Sender<BootMsg>| {
                let _ = tx.send(BootMsg::Stage(s));
            };
            stage("Verificando atualizações no GitHub…".to_string(), &tx);
            let finish = |msg: String, tx: &std::sync::mpsc::Sender<BootMsg>| {
                let _ = tx.send(BootMsg::Done(msg));
            };
            let list = match fetch_release_index(&token) {
                Ok(l) => l,
                Err(e) => {
                    finish(
                        format!("Não consegui verificar atualizações (segue offline): {e}"),
                        &tx,
                    );
                    return;
                }
            };
            let Some(rel) = newest_release(&list).cloned() else {
                finish("Nenhuma release encontrada no GitHub.".to_string(), &tx);
                return;
            };
            let mut newest_local: Option<String> = None;
            for v in &local_versions {
                if newest_local
                    .as_deref()
                    .map_or(true, |cur| is_newer(v, cur))
                {
                    newest_local = Some(v.clone());
                }
            }
            let remote_is_newer = match &newest_local {
                Some(local) => is_newer(&rel.tag_name, local),
                None => true,
            };
            if !remote_is_newer {
                finish(
                    format!("Você já está na versão mais nova ({}).", rel.tag_name),
                    &tx,
                );
                return;
            }
            stage(
                format!("Nova versão {} encontrada — baixando…", rel.tag_name),
                &tx,
            );
            match download_snapshot(&token, &versions_dir, &rel) {
                Ok(_) => finish(
                    format!("Versão {} baixada do GitHub.", rel.tag_name),
                    &tx,
                ),
                Err(e) => finish(format!("Download da {} falhou: {e}", rel.tag_name), &tx),
            }
        });
    }

    fn poll_boot(&mut self) {
        let Some(rx) = &self.boot_rx else { return };
        match rx.try_recv() {
            Ok(BootMsg::Stage(line)) => {
                self.boot_lines.push(line);
                if self.boot_lines.len() > 5 {
                    self.boot_lines.remove(0);
                }
            }
            Ok(BootMsg::Done(summary)) => {
                self.boot_rx = None;
                self.boot_done = true;
                self.update_status = summary;
                self.refresh_versions();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.boot_rx = None;
                self.boot_done = true;
            }
        }
    }

    /// Janelinha de carregamento (viewport separada) enquanto o boot
    /// verifica/baixa atualizações. Some sozinha ao terminar.
    fn show_boot_splash(&mut self, ctx: &egui::Context) {
        if self.boot_splash_closed {
            return;
        }
        let closing = self.boot_done || self.boot_skipped;
        let lines = self.boot_lines.clone();
        let lang = self.launcher_settings.lang;
        let mut skip_clicked = false;
        let viewport_id = egui::ViewportId::from_hash_of("voxel-boot-splash");
        ctx.show_viewport_immediate(
            viewport_id,
            egui::ViewportBuilder::default()
                .with_title("Voxel Launcher")
                .with_inner_size([420.0, 210.0])
                .with_resizable(false)
                .with_decorations(false),
            |ctx, _info| {
                if closing {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("Voxel Launcher")
                                .size(22.0)
                                .strong()
                                .color(ACCENT_LIGHT),
                        );
                        ui.add_space(8.0);
                        ui.spinner();
                        ui.add_space(6.0);
                        let time = ctx.input(|i| i.time);
                        let frac = (time % 1.0) as f32;
                        ui.add(egui::ProgressBar::new(frac).desired_width(300.0));
                        ui.add_space(8.0);
                        for line in &lines {
                            ui.label(RichText::new(line).color(MUTED).small());
                        }
                        ui.add_space(10.0);
                        if ui
                            .button(t(lang, "Pular", "Skip"))
                            .clicked()
                        {
                            skip_clicked = true;
                        }
                    });
                });
            },
        );
        if skip_clicked {
            self.boot_skipped = true;
        }
        if closing {
            self.boot_splash_closed = true;
        }
    }

    fn selected_entry(&self) -> Option<&VersionEntry> {
        self.selected_version
            .and_then(|index| self.versions.get(index))
    }

    fn selected_version_dir(&self) -> Option<PathBuf> {
        self.selected_entry().map(|entry| entry.dir.clone())
    }

    fn selected_profile_dir(&self) -> Option<PathBuf> {
        let version_dir = self.selected_version_dir()?;
        profile_dir(&version_dir, &self.selected_profile)
    }

    fn launcher_settings_path(&self) -> Option<PathBuf> {
        self.root
            .as_ref()
            .map(|root| root.join(LAUNCHER_SETTINGS_FILE))
    }

    /// (Re)lê as configurações do launcher da raiz descoberta (ausente ⇒ default).
    fn reload_launcher_settings(&mut self) {
        self.launcher_settings = match self.launcher_settings_path() {
            Some(path) => load_launcher_settings(&path),
            None => LauncherSettings::default(),
        };
    }

    fn refresh_profiles(&mut self) {
        self.profiles = match self.selected_version_dir() {
            Some(version_dir) => list_profiles(&version_dir),
            None => Vec::new(),
        };
        if self.profiles.iter().any(|p| p == &self.selected_profile) {
            return;
        }
        if let Some(default_name) = self
            .profiles
            .iter()
            .find(|p| p.as_str() == DEFAULT_PROFILE)
            .cloned()
        {
            self.selected_profile = default_name;
            return;
        }
        if let Some(first) = self.profiles.first().cloned() {
            self.selected_profile = first;
            return;
        }
        self.selected_profile = DEFAULT_PROFILE.to_string();
    }

    /// Ao trocar de versão: garante o perfil `default` e recarrega os perfis.
    fn on_version_changed(&mut self) {
        self.integrity_cache = None;
        self.pending_delete = None;
        let Some(entry) = self.selected_entry().cloned() else {
            self.profiles.clear();
            self.selected_profile = DEFAULT_PROFILE.to_string();
            self.status = "Nenhuma versão selecionada.".to_string();
            return;
        };
        let title = display_name(&entry);
        match ensure_profile(&entry.dir, DEFAULT_PROFILE) {
            Ok(_) => {}
            Err(e) => {
                self.status =
                    format!("Versão {title} selecionada, mas não consegui preparar o perfil padrão: {e}");
                self.refresh_profiles();
                return;
            }
        }
        self.selected_profile = DEFAULT_PROFILE.to_string();
        self.refresh_profiles();
        self.status = format!(
            "Versão {title} selecionada · perfil \"{}\" pronto.",
            self.selected_profile
        );
    }

    fn select_version(&mut self, index: usize) {
        if self.selected_version == Some(index) {
            return;
        }
        if index >= self.versions.len() {
            return;
        }
        self.selected_version = Some(index);
        self.on_version_changed();
    }

    /// (Re)descobre versões a partir da raiz; preserva a seleção por nome de pasta quando possível.
    fn refresh_versions(&mut self) {
        let old_dir_name = self.selected_entry().map(|entry| entry.dir_name.clone());
        let old_index = self.selected_version;
        let root = find_versions_root(&default_root_candidates()).or_else(|| self.root.clone());
        let root_changed = root != self.root;
        self.root = root.clone();
        if root_changed {
            self.reload_launcher_settings();
        }
        self.versions = match root.as_deref() {
            Some(r) => discover_versions(r),
            None => Vec::new(),
        };
        self.integrity_cache = None;

        if self.versions.is_empty() {
            self.selected_version = None;
            self.profiles.clear();
            self.selected_profile = DEFAULT_PROFILE.to_string();
            self.pending_delete = None;
            self.status = match root.as_deref() {
                Some(r) => format!(
                    "Nenhuma versão com manifest.json válida encontrada em {}.",
                    r.display()
                ),
                None => "Nenhuma pasta versions/ encontrada nos caminhos padrão. Rode o launcher a partir da pasta do projeto.".to_string(),
            };
            return;
        }

        if let Some(index) = old_dir_name
            .as_deref()
            .and_then(|name| self.versions.iter().position(|e| e.dir_name == name))
        {
            // Mesma versão: mantém seleção e perfis (só a lista atualiza).
            self.selected_version = Some(index);
            self.refresh_profiles();
            self.status = format!(
                "Lista atualizada: {} versão(ões) encontrada(s).",
                self.versions.len()
            );
            return;
        }

        let index = old_index
            .filter(|i| *i < self.versions.len())
            .unwrap_or(0);
        self.selected_version = None;
        self.select_version(index);
    }

    fn open_and_status(&mut self, path: &Path) {
        match open_folder(path) {
            Ok(()) => self.status = format!("Pasta aberta: {}", path.display()),
            Err(e) => self.status = e,
        }
    }

    fn try_play(&mut self, ctx: &egui::Context) {
        let Some(entry) = self.selected_entry().cloned() else {
            self.status = "Nenhuma versão selecionada para jogar.".to_string();
            return;
        };
        let Some(dir) = self.selected_profile_dir() else {
            self.status = "Não joguei: nenhum perfil selecionado.".to_string();
            return;
        };
        // O jogo é dono das próprias opções (mundos/seed/render/FOV): o launcher
        // apenas repassa o ProfileSettings lido do disco — sem rascunho próprio.
        let settings = load_settings(&dir);
        let memory_mb = Some(self.launcher_settings.memory_mb);
        match build_launch_spec(&entry, &dir, &settings, memory_mb) {
            Err(e) => self.status = e,
            Ok(spec) => match launch(&spec) {
                Ok(child) => {
                    drop(child); // filho não é aguardado: o jogo roda por conta própria
                    self.status = format!(
                        "Voxel iniciado: {} · perfil \"{}\".",
                        display_version(&entry),
                        self.selected_profile
                    );
                    match self.launcher_settings.on_launch {
                        OnLaunch::Keep => {}
                        OnLaunch::Minimize => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        OnLaunch::Close => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
                Err(e) => self.status = e,
            },
        }
    }

    fn verify_selected(&mut self) {
        let Some(entry) = self.selected_entry().cloned() else {
            self.status = "Nenhuma versão selecionada para verificar.".to_string();
            return;
        };
        let result = verify_integrity(&entry);
        let (message, _) = integrity_message(&result);
        self.integrity_cache = Some(result);
        self.status = format!("{} ({})", message.replace('\n', " "), display_name(&entry));
    }

    fn save_launcher_settings_clicked(&mut self) {
        let Some(path) = self.launcher_settings_path() else {
            self.status =
                "Não salvou: nenhuma pasta versions/ encontrada — sem raiz para guardar launcher-settings.json."
                    .to_string();
            return;
        };
        // Garante o passo de 512 MB também se o valor veio do teclado/leitura.
        self.launcher_settings.memory_mb =
            ((self.launcher_settings.memory_mb + 256) / 512 * 512)
                .clamp(MEMORY_MB_MIN, MEMORY_MB_MAX);
        match save_launcher_settings(&path, &self.launcher_settings) {
            Ok(()) => {
                let clamped = self.launcher_settings.clone().clamped();
                self.launcher_settings = clamped;
                self.status = format!("Configurações do launcher salvas em {}.", path.display());
            }
            Err(e) => self.status = format!("Não salvou as configurações do launcher: {e}"),
        }
    }

    fn select_profile(&mut self, name: String) {
        if self.selected_profile == name {
            return;
        }
        self.selected_profile = name.clone();
        self.pending_delete = None;
        self.status = format!("Perfil \"{name}\" selecionado.");
    }

    fn create_profile(&mut self) {
        let name = self.new_profile_name.trim().to_string();
        let Some(version_dir) = self.selected_version_dir() else {
            self.status = "Escolha uma versão antes de criar um perfil.".to_string();
            return;
        };
        if name.is_empty() {
            self.status = "Digite um nome (slug) para o novo perfil.".to_string();
            return;
        }
        if !valid_profile_name(&name) {
            self.status = format!(
                "Nome de perfil inválido: \"{name}\". Use até 32 caracteres — letras, números, _ ou -, começando com letra ou número."
            );
            return;
        }
        match ensure_profile(&version_dir, &name) {
            Ok(_) => {
                self.new_profile_name.clear();
                self.selected_profile = name.clone();
                self.pending_delete = None;
                self.profiles = list_profiles(&version_dir);
                self.status = format!("Perfil \"{name}\" pronto e selecionado.");
            }
            Err(e) => self.status = format!("Não consegui criar o perfil \"{name}\": {e}"),
        }
    }

    /// Exclusão em 2 cliques: o primeiro arma a confirmação, o segundo apaga.
    fn delete_profile_clicked(&mut self, name: &str) {
        if self.pending_delete.as_deref() != Some(name) {
            self.pending_delete = Some(name.to_string());
            self.status =
                format!("Clique novamente em Excluir para apagar o perfil \"{name}\".");
            return;
        }
        let Some(version_dir) = self.selected_version_dir() else {
            self.pending_delete = None;
            self.status = "Nenhuma versão selecionada.".to_string();
            return;
        };
        match delete_profile(&version_dir, name) {
            Ok(()) => {
                let was_selected = self.selected_profile == name;
                self.pending_delete = None;
                self.profiles = list_profiles(&version_dir);
                if was_selected {
                    if self.profiles.iter().any(|p| p.as_str() == DEFAULT_PROFILE) {
                        self.selected_profile = DEFAULT_PROFILE.to_string();
                    } else if let Some(first) = self.profiles.first().cloned() {
                        self.selected_profile = first;
                    } else {
                        match ensure_profile(&version_dir, DEFAULT_PROFILE) {
                            Ok(_) => {
                                self.selected_profile = DEFAULT_PROFILE.to_string();
                                self.profiles = list_profiles(&version_dir);
                            }
                            Err(e) => {
                                self.status = format!(
                                    "Perfil \"{name}\" excluído, mas não consegui recriar o perfil padrão: {e}"
                                );
                                return;
                            }
                        }
                    }
                }
                self.status = format!("Perfil \"{name}\" excluído.");
            }
            Err(e) => {
                self.pending_delete = None;
                self.status = format!("Não consegui excluir o perfil \"{name}\": {e}");
            }
        }
    }

    fn show_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("cabecalho").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Voxel Launcher")
                        .size(18.0)
                        .strong()
                        .color(ACCENT_LIGHT),
                );
                ui.separator();
                let lang = self.launcher_settings.lang;
                ui.selectable_value(&mut self.page, Page::Versoes, t(lang, "Versões", "Versions"));
                ui.selectable_value(&mut self.page, Page::Skin, t(lang, "Skin", "Skin"));
                ui.selectable_value(
                    &mut self.page,
                    Page::Configuracoes,
                    t(lang, "Configurações", "Settings"),
                );
            });
            ui.add_space(3.0);
        });
    }

    fn show_footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("rodape").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("●").color(ACCENT));
                let lang = self.launcher_settings.lang;
                let text: &str = if self.status.is_empty() {
                    t(lang, "Pronto.", "Ready.")
                } else {
                    self.status.as_str()
                };
                ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Wrap));
            });
            ui.add_space(3.0);
        });
    }

    fn show_versions_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("versoes_lateral")
            .default_width(240.0)
            .resizable(true)
            .show(ctx, |ui| {
                let lang = self.launcher_settings.lang;
                ui.add_space(4.0);
                ui.heading(t(lang, "Versões", "Versions"));
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        self.versions.len(),
                        t(lang, "encontrada(s)", "found")
                    ))
                    .color(MUTED)
                    .small(),
                );
                if self.versions.is_empty() {
                    ui.add_space(8.0);
                    ui.label(t(lang, "Nenhuma versão encontrada.", "No version found."));
                    let hint = match self.root.as_deref() {
                        Some(r) => format!(
                            "Esperado algo como {} com manifest.json em cada versão.",
                            r.join("versions").display()
                        ),
                        None => t(
                            lang,
                            "Nenhuma pasta versions/ encontrada nos caminhos padrão.",
                            "No versions/ folder found in the default locations.",
                        )
                        .to_string(),
                    };
                    ui.label(RichText::new(hint).color(MUTED).small());
                    return;
                }

                // Snapshot para a lista (sem segurar borrow de `self` durante o clique).
                let rows: Vec<(String, String, bool)> = self
                    .versions
                    .iter()
                    .map(|entry| {
                        (
                            display_name(entry),
                            display_version(entry),
                            entry.exe_exists,
                        )
                    })
                    .collect();
                let selected = self.selected_version;
                let mut clicked: Option<usize> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (index, (name, version, exe_exists)) in rows.iter().enumerate() {
                        let label = format!("{name}\n{version}");
                        if ui
                            .selectable_label(selected == Some(index), label)
                            .clicked()
                        {
                            clicked = Some(index);
                        }
                        if !exe_exists {
                            ui.label(
                                RichText::new(t(lang, "  exe ausente", "  exe missing"))
                                    .color(WARN)
                                    .small()
                                    .strong(),
                            );
                        }
                    }
                });
                if let Some(index) = clicked {
                    self.select_version(index);
                }
            });
    }

    /// Seletor compacto de perfil na página Versões: ComboBox com os perfis da
    /// versão, linha de criar perfil e exclusão do selecionado (2 cliques).
    fn show_profile_selector(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        if self.selected_entry().is_none() {
            return;
        }
        let profiles = self.profiles.clone();
        let selected = self.selected_profile.clone();
        let pending = self.pending_delete.clone();
        let mut chosen = selected.clone();
        let mut create_clicked = false;
        let mut delete_clicked = false;
        let mut open_clicked = false;

        ui.horizontal(|ui| {
            ui.label(RichText::new(t(lang, "Perfil:", "Profile:")).strong());
            egui::ComboBox::from_id_salt("seletor-perfil")
                .selected_text(selected.as_str())
                .show_ui(ui, |ui| {
                    for name in &profiles {
                        ui.selectable_value(&mut chosen, name.clone(), name.as_str());
                    }
                });
            if ui
                .button(t(lang, "Abrir pasta do perfil", "Open profile folder"))
                .clicked()
            {
                open_clicked = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label(t(lang, "Novo perfil:", "New profile:"));
            ui.add(
                egui::TextEdit::singleline(&mut self.new_profile_name)
                    .hint_text("ex.: meu-perfil-1")
                    .desired_width(220.0),
            );
            if ui.button(t(lang, "Criar perfil", "Create profile")).clicked() {
                create_clicked = true;
            }
        });
        ui.label(
            RichText::new(t(
                lang,
                "Slug: até 32 caracteres, só letras/números, _ ou -, começando com letra ou número.",
                "Slug: up to 32 characters, letters/numbers, _ or -, starting with a letter or number.",
            ))
            .color(MUTED)
            .small(),
        );
        let is_pending = pending.as_deref() == Some(selected.as_str());
        let delete_label = if is_pending {
            t(lang, "Confirmar exclusão?", "Confirm delete?")
        } else {
            t(lang, "Excluir perfil selecionado", "Delete selected profile")
        };
        if ui.button(delete_label).clicked() {
            delete_clicked = true;
        }

        if chosen != selected {
            self.select_profile(chosen);
        }
        if create_clicked {
            self.create_profile();
        }
        if delete_clicked {
            let name = self.selected_profile.clone();
            self.delete_profile_clicked(&name);
        }
        if open_clicked {
            if let Some(dir) = self.selected_profile_dir() {
                self.open_and_status(&dir);
            }
        }
    }

    fn show_versions_page(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let lang = self.launcher_settings.lang;
            let Some(entry) = self.selected_entry().cloned() else {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.heading(t(lang, "Nenhuma versão encontrada", "No version found"));
                    ui.label(t(
                        lang,
                        "Nenhuma pasta com manifest.json válido foi descoberta.",
                        "No folder with a valid manifest.json was discovered.",
                    ));
                    ui.label(
                        RichText::new(t(
                            lang,
                            "Coloque as versões em versions/<versão>/ ao lado do launcher ou na pasta do projeto e clique em Atualizar.",
                            "Put versions in versions/<version>/ next to the launcher or in the project folder and click Refresh.",
                        ))
                        .color(MUTED),
                    );
                });
                if ui.button(t(lang, "Atualizar", "Refresh")).clicked() {
                    self.refresh_versions();
                }
                return;
            };

            ui.heading(display_name(&entry));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let play = egui::Button::new(
                    RichText::new(t(lang, "▶ Jogar", "▶ Play"))
                        .strong()
                        .color(Color32::WHITE)
                        .size(16.0),
                )
                .fill(ACCENT)
                .min_size(Vec2::new(150.0, 38.0));
                if ui.add(play).clicked() {
                    self.try_play(ctx);
                }
                if ui
                    .button(t(lang, "Verificar integridade", "Verify integrity"))
                    .clicked()
                {
                    self.verify_selected();
                }
                if ui.button(t(lang, "Abrir pasta", "Open folder")).clicked() {
                    let path = entry.dir.clone();
                    self.open_and_status(&path);
                }
                if ui.button(t(lang, "Atualizar", "Refresh")).clicked() {
                    self.refresh_versions();
                }
            });

            if let Some(integrity) = &self.integrity_cache {
                let (message, color) = integrity_message(integrity);
                ui.add_space(4.0);
                ui.label(RichText::new(message).color(color));
            }

            ui.separator();
            self.show_profile_selector(ui);
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let manifest = &entry.manifest;
                detail_row(ui, t(lang, "Nome:", "Name:"), &display_name(&entry));
                detail_row(ui, t(lang, "Versão:", "Version:"), &display_version(&entry));
                if let Some(previous) = &manifest.previous_version {
                    detail_row(ui, t(lang, "Versão anterior:", "Previous version:"), previous);
                }
                detail_row(
                    ui,
                    t(lang, "Data do snapshot:", "Snapshot date:"),
                    manifest.snapshot_date.as_deref().unwrap_or("—"),
                );
                detail_row(
                    ui,
                    t(lang, "Seed padrão do manifesto:", "Manifest default seed:"),
                    &match manifest.default_seed {
                        Some(seed) => seed.to_string(),
                        None => t(
                            lang,
                            "— (sem seed padrão no manifesto)",
                            "— (no default seed in the manifest)",
                        )
                        .to_string(),
                    },
                );
                detail_row(
                    ui,
                    t(lang, "Binário:", "Binary:"),
                    &entry.exe_path.display().to_string(),
                );
                let size_text = match entry.exe_bytes {
                    Some(bytes) => {
                        let mut text = format_bytes(bytes);
                        if let Some(expected) = manifest.binary.bytes {
                            text.push_str(&format!(
                                " · {}: {}",
                                t(lang, "manifesto", "manifest"),
                                format_bytes(expected)
                            ));
                        }
                        text
                    }
                    None => t(lang, "— (exe ausente)", "— (exe missing)").to_string(),
                };
                detail_row(ui, t(lang, "Tamanho do exe:", "Exe size:"), &size_text);
                detail_row(
                    ui,
                    t(lang, "Status do exe:", "Exe status:"),
                    if entry.exe_exists {
                        t(lang, "encontrado", "found")
                    } else {
                        t(lang, "ausente", "missing")
                    },
                );
                if let Some(sha) = &manifest.binary.sha256 {
                    detail_row(ui, t(lang, "SHA-256 do manifesto:", "Manifest SHA-256:"), sha);
                }
                detail_row(ui, t(lang, "Testes:", "Tests:"), &tests_text(manifest));

                ui.add_space(8.0);
                bullet_section(
                    ui,
                    t(lang, "Mecânicas", "Mechanics"),
                    &manifest.mechanics,
                    t(
                        lang,
                        "Nenhuma mecânica listada no manifesto.",
                        "No mechanics listed in the manifest.",
                    ),
                );
                bullet_section(
                    ui,
                    t(lang, "Limitações conhecidas", "Known limitations"),
                    &manifest.known_limitations,
                    t(
                        lang,
                        "Nenhuma limitação listada no manifesto.",
                        "No limitations listed in the manifest.",
                    ),
                );
                if !manifest.scope_notes.is_empty() {
                    bullet_section(ui, t(lang, "Notas de escopo", "Scope notes"), &manifest.scope_notes, "");
                }
                if !manifest.roadmap.is_empty() {
                    bullet_section(ui, t(lang, "Roteiro", "Roadmap"), &manifest.roadmap, "");
                }
            });
        });
    }

    /// (Re)compõe a textura do preview frontal a partir do `skin.png` do perfil.
    fn reload_skin_preview(&mut self, ctx: &egui::Context) {
        self.skin_preview = None;
        let Some(dir) = self.selected_profile_dir() else {
            return;
        };
        let Ok(bytes) = std::fs::read(skin_png_path(&dir)) else {
            return;
        };
        let Ok((w, h, rgba)) = decode_skin_rgba(&bytes) else {
            return;
        };
        let Some((pw, ph, preview)) = compose_front_preview(&rgba, w, h, self.skin_model)
        else {
            return;
        };
        let image =
            egui::ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &preview);
        self.skin_preview =
            Some(ctx.load_texture("skin/perfil", image, egui::TextureOptions::NEAREST));
    }

    /// Recolhe o resultado de um download de skin concluído (thread do curl).
    fn poll_skin_download(&mut self) {
        let done = match &self.skin_download_rx {
            Some(rx) => match rx.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Download encerrado sem resposta.".to_string()))
                }
            },
            None => None,
        };
        let Some(result) = done else {
            return;
        };
        self.skin_download_rx = None;
        let profile = self.skin_download_profile.clone();
        match result {
            Ok(model) => {
                // Só mexe no seletor/preview se o perfil corrente ainda é o
                // do download; trocou no meio, a skin foi para aquele perfil
                // (nomeado no status) e este fica intacto.
                let is_current = self.skin_download_dir.is_some()
                    && self.selected_profile_dir() == self.skin_download_dir;
                self.skin_download_dir = None;
                if is_current {
                    self.skin_model = model;
                    self.skin_preview_key.clear();
                }
                let label = match model {
                    SkinModel::Wide => "Clássico (wide)",
                    SkinModel::Slim => "Linha (slim)",
                };
                self.status = format!(
                    "Skin baixada do Minotar e aplicada no perfil \"{profile}\" (modelo {label})."
                );
            }
            Err(e) => {
                self.skin_download_dir = None;
                self.status = format!("Download da skin falhou — nada foi alterado: {e}");
            }
        }
    }

    fn apply_skin_clicked(&mut self) {
        let Some(dir) = self.selected_profile_dir() else {
            self.status =
                "Escolha uma versão e um perfil antes de aplicar a skin.".to_string();
            return;
        };
        let src_text = self.skin_path_input.trim().to_string();
        if src_text.is_empty() {
            self.status =
                "Cole o caminho completo do arquivo .png da skin (64×64) e clique em Aplicar."
                    .to_string();
            return;
        }
        let src = Path::new(&src_text);
        match apply_skin_png(&dir, src, self.skin_model) {
            Ok(()) => {
                self.skin_preview_key.clear();
                self.status = format!(
                    "Skin aplicada: {} → {} (perfil \"{}\").",
                    src.display(),
                    skin_png_path(&dir).display(),
                    self.selected_profile
                );
            }
            Err(e) => self.status = format!("Não apliquei a skin: {e}"),
        }
    }

    fn remove_skin_clicked(&mut self) {
        let Some(dir) = self.selected_profile_dir() else {
            self.status = "Escolha uma versão e um perfil antes de remover a skin.".to_string();
            return;
        };
        match remove_skin(&dir) {
            Ok(()) => {
                self.skin_model = load_skin_model(&dir);
                self.skin_preview_key.clear();
                self.status = format!(
                    "Skin removida do perfil \"{}\" — o jogo volta ao Steve padrão.",
                    self.selected_profile
                );
            }
            Err(e) => self.status = format!("Não consegui remover a skin: {e}"),
        }
    }

    /// Dispara o download do Minotar em thread (a UI não congela); o resultado
    /// volta por canal e é recolhido em `poll_skin_download`.
    fn start_skin_download(&mut self, ctx: &egui::Context) {
        if self.skin_download_rx.is_some() {
            return;
        }
        let Some(dir) = self.selected_profile_dir() else {
            self.status =
                "Escolha uma versão e um perfil antes de baixar a skin.".to_string();
            return;
        };
        let name = self.skin_player_name.trim().to_string();
        if let Err(e) = minotar_url(&name) {
            self.status = format!("Não baixei: {e}");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.skin_download_rx = Some(rx);
        self.skin_download_profile = self.selected_profile.clone();
        self.skin_download_dir = Some(dir.clone());
        self.status = format!("Baixando skin de \"{name}\" do Minotar…");
        let ctx_thread = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<SkinModel, String> {
                let bytes = fetch_minotar_skin(&name)?;
                let (w, h, rgba) = decode_skin_rgba(&bytes)?;
                let model = if is_slim_skin_rgba(&rgba, w, h) {
                    SkinModel::Slim
                } else {
                    SkinModel::Wide
                };
                apply_skin_bytes(&dir, &bytes, model)?;
                Ok(model)
            })();
            let _ = tx.send(result);
            ctx_thread.request_repaint();
        });
    }

    fn show_skin_page(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        ui.heading(t(lang, "Skin", "Skin"));
        ui.label(
            RichText::new(t(
                lang,
                "A skin fica em <perfil>/resourcepacks/skin.png (+ skin-model.txt) — o jogo lançado com este perfil lê dali (o cwd do jogo é o perfil).",
                "The skin lives in <profile>/resourcepacks/skin.png (+ skin-model.txt) — the game launched with this profile reads it from there (the game's cwd is the profile).",
            ))
            .color(MUTED),
        );
        ui.add_space(8.0);

        let Some(profile_dir) = self.selected_profile_dir() else {
            ui.label(
                RichText::new(t(
                    lang,
                    "Nenhuma versão/perfil selecionado — escolha na página Versões.",
                    "No version/profile selected — pick one on the Versions page.",
                ))
                .color(WARN),
            );
            return;
        };

        // Ao trocar de perfil/versão: o modelo volta a ser o persistido no perfil
        // e o preview é recomposto (chave abaixo cobre o resto dos caminhos).
        let profile_key = profile_dir.to_string_lossy().into_owned();
        if self.skin_state_profile.as_deref() != Some(profile_key.as_str()) {
            self.skin_state_profile = Some(profile_key.clone());
            self.skin_model = load_skin_model(&profile_dir);
            self.skin_preview_key.clear();
        }

        ui.label(
            RichText::new(format!(
                "{}: \"{}\" · {}",
                t(lang, "Perfil", "Profile"),
                self.selected_profile,
                profile_dir.display()
            ))
            .color(MUTED)
            .small(),
        );
        ui.add_space(8.0);

        // Preview preguiçoso por chave (perfil|modelo|tamanho|mtime do skin.png):
        // recarrega na troca de perfil/modelo e após aplicar/remover/baixar.
        let png_path = skin_png_path(&profile_dir);
        let meta_key = {
            let (len, mtime) = match std::fs::metadata(&png_path) {
                Ok(m) => {
                    let mtime = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    (m.len(), mtime)
                }
                Err(_) => (0, 0),
            };
            format!("{profile_key}|{:?}|{len}|{mtime}", self.skin_model)
        };
        if self.skin_preview_key != meta_key {
            self.skin_preview_key = meta_key;
            let ctx = ui.ctx().clone();
            self.reload_skin_preview(&ctx);
        }

        let has_skin = current_skin_file_name(&profile_dir).is_some();
        if let Some(tex) = &self.skin_preview {
            let size = Vec2::new(128.0, 256.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, PANEL_BG);
            painter.image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else if has_skin {
            ui.label(
                RichText::new(t(
                    lang,
                    "skin.png presente, mas não deu para pré-visualizar (esperado PNG 64×64 ou HD múltiplo de 64).",
                    "skin.png present, but it could not be previewed (expected a 64×64 PNG or an HD multiple of 64).",
                ))
                .color(WARN),
            );
        } else {
            ui.label(t(
                lang,
                "Nenhuma skin neste perfil — o jogo usa o Steve padrão.",
                "No skin in this profile — the game uses the default Steve.",
            ));
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(128.0, 256.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, PANEL_BG);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Steve",
                egui::FontId::proportional(14.0),
                MUTED,
            );
        }

        ui.add_space(8.0);
        let file_label = current_skin_file_name(&profile_dir)
            .unwrap_or_else(|| t(lang, "nenhum (Steve padrão)", "none (default Steve)").to_string());
        detail_row(ui, t(lang, "Arquivo atual:", "Current file:"), &file_label);
        let model_disk = load_skin_model(&profile_dir);
        let model_label = match model_disk {
            SkinModel::Wide => t(lang, "Clássico (wide)", "Classic (wide)"),
            SkinModel::Slim => t(lang, "Linha (slim)", "Slim"),
        };
        detail_row(ui, t(lang, "Modelo atual:", "Current model:"), model_label);
        ui.label(
            RichText::new(png_path.display().to_string())
                .color(MUTED)
                .small(),
        );

        ui.add_space(10.0);
        ui.label(RichText::new(t(lang, "Modelo", "Model")).strong());
        let mut model_changed = false;
        model_changed |= ui
            .radio_value(
                &mut self.skin_model,
                SkinModel::Wide,
                t(lang, "Clássico (wide)", "Classic (wide)"),
            )
            .changed();
        model_changed |= ui
            .radio_value(
                &mut self.skin_model,
                SkinModel::Slim,
                t(lang, "Linha (slim)", "Slim"),
            )
            .changed();
        if model_changed {
            match save_skin_model(&profile_dir, self.skin_model) {
                Ok(()) => {
                    self.skin_preview_key.clear();
                    self.status = format!(
                        "Modelo salvo no perfil \"{}\".",
                        self.selected_profile
                    );
                }
                Err(e) => self.status = format!("Não salvei o modelo: {e}"),
            }
        }

        ui.add_space(10.0);
        ui.label(RichText::new(t(lang, "Arquivo de skin", "Skin file")).strong());
        let mut apply_clicked = false;
        let mut open_clicked = false;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.skin_path_input)
                    .hint_text(t(
                        lang,
                        "Caminho completo do PNG (64×64), ex.: C:\\skins\\minha.png",
                        "Full PNG path (64×64), e.g. C:\\skins\\mine.png",
                    ))
                    .desired_width(420.0),
            );
            let apply_btn = egui::Button::new(
                RichText::new(t(lang, "Aplicar", "Apply"))
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(ACCENT);
            if ui.add(apply_btn).clicked() {
                apply_clicked = true;
            }
            if ui
                .button(t(
                    lang,
                    "Abrir pasta de resourcepacks",
                    "Open resourcepacks folder",
                ))
                .clicked()
            {
                open_clicked = true;
            }
        });
        if apply_clicked {
            self.apply_skin_clicked();
        }
        if open_clicked {
            self.open_and_status(&skin_resourcepacks_dir(&profile_dir));
        }
        ui.label(
            RichText::new(t(
                lang,
                "Sem seletor de arquivos: cole o caminho completo do PNG e clique em Aplicar. O arquivo é validado (64×64 ou HD múltiplo de 64) antes de gravar — inválido não altera nada.",
                "No file picker: paste the full PNG path and click Apply. The file is validated (64×64 or an HD multiple of 64) before writing — invalid input changes nothing.",
            ))
            .color(MUTED)
            .small(),
        );

        ui.add_space(10.0);
        if ui
            .button(t(lang, "Remover skin", "Remove skin"))
            .clicked()
        {
            self.remove_skin_clicked();
        }

        ui.add_space(14.0);
        ui.label(
            RichText::new(t(lang, "Baixar skin por nome (opcional)", "Download skin by name (optional)"))
                .strong(),
        );
        let mut download_clicked = false;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.skin_player_name)
                    .hint_text(t(lang, "Nome do jogador, ex.: Steve", "Player name, e.g. Steve"))
                    .desired_width(220.0),
            );
            let downloading = self.skin_download_rx.is_some();
            let label = if downloading {
                t(lang, "Baixando…", "Downloading…")
            } else {
                t(lang, "Baixar", "Download")
            };
            if ui.button(label).clicked() {
                download_clicked = true;
            }
        });
        if download_clicked {
            let ctx = ui.ctx().clone();
            self.start_skin_download(&ctx);
        }
        ui.label(
            RichText::new(t(
                lang,
                "Fonte: https://minotar.net/skin/<nome>. Sem rede, nada é alterado. O modelo da skin baixada é detectado pela regra documentada (4ª coluna dos braços) e o seletor acima é atualizado.",
                "Source: https://minotar.net/skin/<name>. Offline, nothing changes. The downloaded skin's model is detected by the documented rule (arm 4th columns) and the selector above is updated.",
            ))
            .color(MUTED)
            .small(),
        );
    }

    fn poll_update(&mut self) {
        let done = match &self.update_rx {
            Some(rx) => match rx.try_recv() {
                Ok(r) => Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Atualização encerrada sem resposta.".to_string()))
                }
            },
            None => None,
        };
        let Some(result) = done else { return };
        self.update_rx = None;
        let lang = self.launcher_settings.lang;
        self.update_status = match result {
            Ok(UpdateOutcome::UpToDate { version }) => match lang {
                Lang::Pt => format!("Já está na versão mais nova: {version}."),
                Lang::En => format!("Already on the latest version: {version}."),
            },
            Ok(UpdateOutcome::Updated { from, to }) => match lang {
                Lang::Pt => format!("Atualizado: {from} → {to} (exe anterior salvo como .bak)."),
                Lang::En => format!("Updated: {from} → {to} (previous exe saved as .bak)."),
            },
            Ok(UpdateOutcome::Downloaded { tag }) => match lang {
                Lang::Pt => format!("Versão {tag} baixada do GitHub para versions/."),
                Lang::En => format!("Version {tag} downloaded from GitHub into versions/."),
            },
            Err(e) => match lang {
                Lang::Pt => format!("Falha ao atualizar: {e}"),
                Lang::En => format!("Update failed: {e}"),
            },
        };
        self.refresh_versions();
    }

    fn start_update(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        let lang = self.launcher_settings.lang;
        let Some(entry) = self.selected_entry().cloned() else {
            self.update_status = match lang {
                Lang::Pt => "Selecione uma versão na aba Versões antes de atualizar.".into(),
                Lang::En => "Select a version on the Versions tab before updating.".into(),
            };
            return;
        };
        // Token: env tem prioridade; senão o campo local (launcher-settings.json).
        let env_tok = std::env::var("VOXEL_GITHUB_TOKEN").unwrap_or_default();
        let token = if !env_tok.trim().is_empty() {
            env_tok
        } else {
            self.launcher_settings.github_token.clone()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        self.update_status = match lang {
            Lang::Pt => "Verificando atualizações…".into(),
            Lang::En => "Checking for updates…".into(),
        };
        std::thread::spawn(move || {
            let _ = tx.send(check_and_update(&token, &entry));
        });
    }

    /// Baixa a release mais nova do GitHub como snapshot novo em
    /// `versions/<tag>/` (sem tocar nas versões existentes).
    fn start_download_newest(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        let lang = self.launcher_settings.lang;
        let Some(root) = self.root.clone() else {
            self.update_status = match lang {
                Lang::Pt => "Sem pasta versions/ descoberta — nada para baixar.".into(),
                Lang::En => "No versions/ folder found — nothing to download into.".into(),
            };
            return;
        };
        let token = self.github_token();
        let versions_dir = root.join("versions");
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        self.update_status = match lang {
            Lang::Pt => "Buscando a release mais recente no GitHub…".into(),
            Lang::En => "Looking up the latest release on GitHub…".into(),
        };
        std::thread::spawn(move || {
            let result = (|| -> Result<UpdateOutcome, String> {
                let list = fetch_release_index(&token)?;
                let rel = newest_release(&list)
                    .ok_or_else(|| "nenhuma release encontrada no repo".to_string())?
                    .clone();
                download_snapshot(&token, &versions_dir, &rel)?;
                Ok(UpdateOutcome::Downloaded {
                    tag: rel.tag_name.clone(),
                })
            })();
            let _ = tx.send(result);
        });
    }

    fn show_config_page(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        ui.heading(t(lang, "Configurações do launcher", "Launcher settings"));
        ui.label(
            RichText::new(t(
                lang,
                "Estas são as configurações do próprio launcher. As opções do jogo e dos mundos ficam no próprio jogo.",
                "These are the launcher's own settings. Game and world options live in the game itself.",
            ))
            .color(MUTED),
        );
        ui.add_space(8.0);

        let Some(path) = self.launcher_settings_path() else {
            ui.label(
                RichText::new(t(
                    lang,
                    "Nenhuma pasta versions/ encontrada nos caminhos padrão — sem raiz para guardar launcher-settings.json. Rode o launcher a partir da pasta do projeto e clique em Atualizar na página Versões.",
                    "No versions/ folder found in the default locations — nowhere to store launcher-settings.json. Run the launcher from the project folder and click Refresh on the Versions page.",
                ))
                .color(WARN),
            );
            return;
        };
        ui.label(
            RichText::new(format!(
                "{}: {}",
                t(lang, "Arquivo", "File"),
                path.display()
            ))
            .color(MUTED)
            .small(),
        );

        ui.add_space(10.0);
        ui.label(RichText::new(t(lang, "Idioma", "Language")).strong());
        ui.radio_value(
            &mut self.launcher_settings.lang,
            Lang::Pt,
            t(lang, "Português", "Portuguese"),
        );
        ui.radio_value(
            &mut self.launcher_settings.lang,
            Lang::En,
            t(lang, "Inglês", "English"),
        );

        ui.add_space(10.0);
        ui.label(RichText::new(t(lang, "Memória", "Memory")).strong());
        ui.horizontal(|ui| {
            ui.label("RAM (MB):");
            let response = ui.add(egui::Slider::new(
                &mut self.launcher_settings.memory_mb,
                MEMORY_MB_MIN..=MEMORY_MB_MAX,
            ));
            if response.changed() {
                // Passo de 512 MB: arredonda para o múltiplo de 512 mais próximo.
                let snapped =
                    ((self.launcher_settings.memory_mb + 256) / 512 * 512)
                        .clamp(MEMORY_MB_MIN, MEMORY_MB_MAX);
                self.launcher_settings.memory_mb = snapped;
            }
            ui.label(format!("{} MB", self.launcher_settings.memory_mb));
        });
        ui.label(
            RichText::new(t(
                lang,
                "Aviso: o jogo nativo ainda não aplica limite de RAM — este valor é apenas repassado via VOXEL_MEMORY_MB.",
                "Warning: the native game does not enforce a RAM limit yet — this value is only passed via VOXEL_MEMORY_MB.",
            ))
            .color(WARN),
        );

        ui.add_space(10.0);
        ui.label(
            RichText::new(t(lang, "Ao iniciar o jogo", "When launching the game")).strong(),
        );
        ui.radio_value(
            &mut self.launcher_settings.on_launch,
            OnLaunch::Keep,
            t(lang, "Manter aberto", "Keep open"),
        );
        ui.radio_value(
            &mut self.launcher_settings.on_launch,
            OnLaunch::Minimize,
            t(lang, "Minimizar", "Minimize"),
        );
        ui.radio_value(
            &mut self.launcher_settings.on_launch,
            OnLaunch::Close,
            t(lang, "Fechar launcher", "Close launcher"),
        );

        ui.add_space(14.0);
        ui.label(
            RichText::new(t(lang, "Atualizações do jogo (GitHub)", "Game updates (GitHub)"))
                .strong(),
        );
        ui.label(
            RichText::new(t(
                lang,
                "Baixa a release mais nova do repo privado, confere o SHA-256 e atualiza o exe da versão selecionada (com backup .bak).",
                "Downloads the latest release from the private repo, verifies the SHA-256 and updates the selected version's exe (with .bak backup).",
            ))
            .color(MUTED),
        );
        ui.label(t(
            lang,
            "Token (somente leitura; fica só neste PC, nunca sobe pro git):",
            "Token (read-only; stays on this PC, never committed):",
        ));
        ui.add(
            egui::TextEdit::singleline(&mut self.launcher_settings.github_token).password(true),
        );
        let busy = self.update_rx.is_some();
        if ui
            .add_enabled(
                !busy,
                egui::Button::new(t(lang, "Verificar e atualizar", "Check and update")),
            )
            .clicked()
        {
            self.start_update();
        }
        if ui
            .add_enabled(
                !busy,
                egui::Button::new(t(
                    lang,
                    "Baixar a versão mais recente",
                    "Download the latest version",
                )),
            )
            .clicked()
        {
            self.start_download_newest();
        }
        ui.label(
            RichText::new(t(
                lang,
                "Baixar cria versions/<tag>/ com exe + manifesto mínimo (não mexe nas versões que você já tem).",
                "Download creates versions/<tag>/ with exe + minimal manifest (your existing versions are untouched).",
            ))
            .color(MUTED)
            .small(),
        );
        if !self.update_status.is_empty() {
            ui.label(&self.update_status);
        }

        ui.add_space(14.0);
        let save = egui::Button::new(
            RichText::new(t(lang, "Salvar", "Save"))
                .strong()
                .color(Color32::WHITE),
        )
        .fill(ACCENT);
        if ui.add(save).clicked() {
            self.save_launcher_settings_clicked();
        }
        ui.label(
            RichText::new(t(
                lang,
                "Salvar grava em launcher-settings.json, ao lado de versions/.",
                "Save writes launcher-settings.json next to versions/.",
            ))
            .color(MUTED)
            .small(),
        );
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_boot();
        if !self.boot_main_shown && (self.boot_done || self.boot_skipped) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.boot_main_shown = true;
        }
        if self.boot_rx.is_some() {
            ctx.request_repaint();
        }
        self.show_boot_splash(ctx);
        self.show_header(ctx);
        self.poll_skin_download();
        self.poll_update();
        if self.update_rx.is_some() {
            ctx.request_repaint();
        }
        self.show_footer(ctx);
        match self.page {
            Page::Versoes => {
                self.show_versions_sidebar(ctx);
                self.show_versions_page(ctx);
            }
            Page::Skin => {
                egui::CentralPanel::default().show(ctx, |ui| self.show_skin_page(ui));
            }
            Page::Configuracoes => {
                egui::CentralPanel::default().show(ctx, |ui| self.show_config_page(ui));
            }
        }
    }
}
