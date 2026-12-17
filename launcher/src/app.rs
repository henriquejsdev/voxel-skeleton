//! UI egui do Voxel Launcher (janela, tema escuro com acento verde).
//!
//! Páginas: **Versões** (lista agrupada + detalhes + perfil), **Jogador**
//! (nome, modelo e skin do perfil), **Changelog** (arquivo/seção ou notas dos
//! manifestos), **Logs** (captura de stdout/stderr por execução do jogo) e
//! **Configurações** (do próprio launcher).
//! Mundos e opções de jogo vivem no jogo — esta camada apenas repassa o
//! `ProfileSettings` do disco ao lançar.
//! Regra desta camada: erro de usuário/caminho vira texto em `status` — nunca panic.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use voxel_launcher::changelog::{self, ChangelogData};
use voxel_launcher::launch::{build_launch_spec_opts, launch_logged, verify_integrity, Integrity};
use voxel_launcher::logs::{self, LogEntry, LogLevel};
use voxel_launcher::manifest::{
    default_root_candidates, discover_versions, entry_version, filter_version_indices,
    find_versions_root, group_version_indices, is_legacy, TestsInfo, VersionChannel,
    VersionEntry, VersionGroup,
};
use voxel_launcher::profile::{
    delete_profile, ensure_profile, list_profiles, load_launcher_settings, load_player_name,
    load_settings, player_name_path, profile_dir, save_launcher_settings, save_player_name,
    valid_profile_name, validate_player_name, GpuMode, Lang, LauncherSettings, OnLaunch,
    DEFAULT_PROFILE, MEMORY_MB_MAX, MEMORY_MB_MIN, PLAYER_NAME_MAX,
};
use voxel_launcher::skin::{
    apply_skin_bytes, apply_skin_png, classify_skin_dimensions, compose_front_preview,
    current_skin_file_name, decode_skin_rgba, fetch_minotar_skin, is_slim_skin_rgba,
    load_skin_model, minotar_url, remove_skin, save_skin_model, skin_png_path,
    skin_resourcepacks_dir, SkinDimensions, SkinModel,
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

// -- paleta: tema escuro com acento verde ------------------------------------
const ACCENT: Color32 = Color32::from_rgb(0x4c, 0xaf, 0x50);
const ACCENT_DARK: Color32 = Color32::from_rgb(0x2e, 0x7d, 0x32);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(0x81, 0xc7, 0x84);
const SELECTED_BG: Color32 = Color32::from_rgb(0x21, 0x38, 0x24);
const PANEL_BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
const WINDOW_BG: Color32 = Color32::from_rgb(0x13, 0x13, 0x13);
const CARD_BG: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x1f);
const CARD_HOVER: Color32 = Color32::from_rgb(0x29, 0x29, 0x29);
const BORDER: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);
const TEXT_DIM: Color32 = Color32::from_rgb(0xc4, 0xc4, 0xc4);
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
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2a, 0x2a, 0x2a);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x2a, 0x2a, 0x2a);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x35, 0x35, 0x35);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x35, 0x35, 0x35);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_DARK);
    visuals.widgets.active.bg_fill = ACCENT_DARK;
    visuals.widgets.active.weak_bg_fill = ACCENT_DARK;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.bg_fill = Color32::from_rgb(0x35, 0x35, 0x35);

    let widgets = &mut visuals.widgets;
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.rounding = Rounding::same(6.0);
    }

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.visuals.menu_rounding = Rounding::same(8.0);
    style.visuals.window_rounding = Rounding::same(10.0);
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.window_margin = Margin::same(14.0);
    style.spacing.menu_margin = Margin::same(8.0);
    style.text_styles = [
        (egui::TextStyle::Heading, FontId::proportional(20.0)),
        (egui::TextStyle::Body, FontId::proportional(14.0)),
        (egui::TextStyle::Monospace, FontId::monospace(13.0)),
        (egui::TextStyle::Button, FontId::proportional(13.5)),
        (egui::TextStyle::Small, FontId::proportional(11.5)),
    ]
    .into();
    ctx.set_style(style);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Versoes,
    Jogador,
    Changelog,
    Logs,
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
    entry_version(entry).to_string()
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB ({bytes} bytes)", bytes as f64 / 1_000_000.0)
    } else {
        format!("{bytes} bytes")
    }
}

fn tests_text(tests: &TestsInfo) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(lib) = tests.lib {
        parts.push(format!("lib {lib}"));
    }
    if let Some(bin) = tests.bin {
        parts.push(format!("bin {bin}"));
    }
    if let Some(total) = tests.total {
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

// -- widgets/desenho ---------------------------------------------------------

/// Cartão padrão: fundo de card, borda fina, cantos arredondados, largura cheia.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::none()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(15.0).strong().color(TEXT));
    ui.add_space(2.0);
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.14))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.55)))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(6.0, 1.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text.to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(color),
            );
        });
}

/// Botão-pílula desenhado à mão: hover e seleção explícitos (o Button padrão
/// com `fill` fixo não reage ao hover).
fn pill_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let font = FontId::proportional(13.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, TEXT);
    let padding = Vec2::new(12.0, 6.0);
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + padding * 2.0, egui::Sense::click());
    let hovered = response.hovered();
    let (fill, text_color) = if selected {
        (ACCENT_DARK, Color32::WHITE)
    } else if hovered {
        (Color32::from_rgb(0x2c, 0x2c, 0x2c), TEXT)
    } else {
        (Color32::TRANSPARENT, MUTED)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(6.0), fill);
    if !selected && hovered {
        painter.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, ACCENT_DARK));
    }
    painter.galley(rect.min + padding, galley, text_color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn segmented(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let fill = if selected {
        ACCENT
    } else {
        Color32::from_rgb(0x2a, 0x2a, 0x2a)
    };
    let text_color = if selected { Color32::WHITE } else { TEXT };
    ui.add(
        egui::Button::new(RichText::new(label).color(text_color))
            .fill(fill)
            .rounding(Rounding::same(6.0))
            .min_size(Vec2::new(120.0, 28.0)),
    )
}

/// Rótulo de um grupo da lista de versões (None = versão não-parseável).
fn group_label(lang: Lang, group: Option<VersionGroup>) -> String {
    match group {
        Some(VersionGroup::Legacy) => format!("{} · 0.x", t(lang, "Legado", "Legacy")),
        Some(VersionGroup::Line {
            major,
            minor,
            channel,
        }) => {
            let suffix = match channel {
                VersionChannel::Release => String::new(),
                VersionChannel::Rc => " · rc".to_string(),
                VersionChannel::Beta => " · beta".to_string(),
                VersionChannel::Alpha => " · alpha".to_string(),
                VersionChannel::Other => format!(" · {}", t(lang, "pré-release", "pre-release")),
            };
            format!("{major}.{minor}{suffix}")
        }
        None => t(lang, "Sem versão", "No version").to_string(),
    }
}

fn group_header(ui: &mut egui::Ui, label: &str) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label.to_uppercase())
                .size(10.0)
                .strong()
                .color(ACCENT_LIGHT),
        );
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, Rounding::ZERO, BORDER);
    });
    ui.add_space(2.0);
}

/// Linha da lista de versões desenhada à mão (hover/seleção/status).
fn version_row(ui: &mut egui::Ui, entry: &VersionEntry, selected: bool, lang: Lang) -> bool {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, 50.0), egui::Sense::click());
    let hovered = response.hovered();
    let fill = if selected {
        SELECTED_BG
    } else if hovered {
        CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };

    let painter = ui.painter();
    painter.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), Rounding::same(6.0), fill);
    if selected {
        painter.rect_filled(
            egui::Rect::from_min_size(
                rect.min + Vec2::new(0.0, 7.0),
                Vec2::new(3.0, rect.height() - 14.0),
            ),
            Rounding::same(2.0),
            ACCENT_LIGHT,
        );
    }

    let title = display_version(entry);
    painter.text(
        rect.min + Vec2::new(12.0, 8.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(14.0),
        if selected { Color32::WHITE } else { TEXT },
    );
    let mut sub = entry
        .manifest
        .snapshot_date
        .clone()
        .unwrap_or_else(|| entry.dir_name.clone());
    if !entry.exe_exists {
        if !sub.is_empty() {
            sub.push_str(" · ");
        }
        sub.push_str(t(lang, "exe ausente", "exe missing"));
    }
    painter.text(
        rect.min + Vec2::new(12.0, 29.0),
        Align2::LEFT_TOP,
        sub,
        FontId::proportional(11.0),
        if entry.exe_exists { MUTED } else { WARN },
    );
    painter.circle_filled(
        rect.right_center() - Vec2::new(14.0, 0.0),
        4.0,
        if entry.exe_exists { ACCENT } else { WARN },
    );

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Boneco frontal com xadrez de transparência por baixo.
fn paint_skin_preview(ui: &mut egui::Ui, texture: Option<&egui::TextureHandle>) {
    let size = Vec2::new(112.0, 224.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(6.0), Color32::from_rgb(0x16, 0x16, 0x16));

    let cell = 8.0;
    let mut y = rect.top();
    let mut row = 0;
    while y < rect.bottom() {
        let mut x = rect.left();
        let mut col = 0;
        while x < rect.right() {
            if (row + col) % 2 == 0 {
                painter.rect_filled(
                    egui::Rect::from_min_size(egui::pos2(x, y), Vec2::splat(cell)),
                    Rounding::ZERO,
                    Color32::from_rgb(0x1d, 0x1d, 0x1d),
                );
            }
            x += cell;
            col += 1;
        }
        y += cell;
        row += 1;
    }

    match texture {
        Some(texture) => {
            painter.image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Steve",
                FontId::proportional(16.0),
                MUTED,
            );
        }
    }
}

/// Texto + cor da validação de dimensões de uma skin.
fn skin_dims_text(lang: Lang, dims: Option<(u32, u32)>) -> (String, Color32) {
    let Some((width, height)) = dims else {
        return (
            t(lang, "Nenhuma skin no perfil.", "No skin in the profile.").to_string(),
            MUTED,
        );
    };
    match classify_skin_dimensions(width, height) {
        SkinDimensions::Modern => (
            format!(
                "{width}×{height} · {}",
                t(lang, "layout moderno 64×64 ✓", "modern 64×64 layout ✓")
            ),
            ACCENT_LIGHT,
        ),
        SkinDimensions::Hd(n) => (
            format!(
                "{n}×{n} · {}",
                t(lang, "HD válido (quadrado múltiplo de 64) ✓", "valid HD (square multiple of 64) ✓")
            ),
            ACCENT_LIGHT,
        ),
        SkinDimensions::Legacy64x32 => (
            format!(
                "64×32 · {}",
                t(
                    lang,
                    "layout legado: o jogo aceita, mas as UVs do layout 64×64 ficam desalinhadas",
                    "legacy layout: the game accepts it, but 64×64 layout UVs get misaligned"
                )
            ),
            WARN,
        ),
        SkinDimensions::Invalid { width, height } => (
            format!(
                "{width}×{height} · {}",
                t(
                    lang,
                    "inválido: esperado 64×64 (ou HD quadrado múltiplo de 64)",
                    "invalid: expected 64×64 (or square HD multiple of 64)"
                )
            ),
            DANGER,
        ),
    }
}

fn gpu_label(lang: Lang, gpu: GpuMode) -> &'static str {
    match gpu {
        GpuMode::Auto => t(lang, "Automático (GPU real)", "Automatic (real GPU)"),
        GpuMode::Warp => t(lang, "WARP (software)", "WARP (software)"),
    }
}

/// Comando PowerShell do seletor de arquivo PNG (sem dependência nova).
/// `-STA` é obrigatório para o WinForms; aspas simples do script são
/// escapadas duplicando.
fn file_dialog_command(title: &str, filter: &str) -> (String, Vec<String>) {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms | Out-Null; \
         $d = New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title = '{}'; $d.Filter = '{}'; \
         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ [Console]::Out.Write($d.FileName) }}",
        title.replace('\'', "''"),
        filter.replace('\'', "''")
    );
    (
        "powershell".to_string(),
        vec![
            "-NoProfile".to_string(),
            "-STA".to_string(),
            "-Command".to_string(),
            script,
        ],
    )
}

fn pick_png_file(title: &str, filter: &str) -> Result<Option<PathBuf>, String> {
    let (program, args) = file_dialog_command(title, filter);
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("Não consegui abrir o seletor de arquivos: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Seletor de arquivos falhou: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    })
}

/// Renderiza uma linha de log colorida pelo nível.
fn render_log_line(ui: &mut egui::Ui, entry: &LogEntry) {
    let color = match logs::classify(entry) {
        LogLevel::Info => TEXT_DIM,
        LogLevel::Warn => WARN,
        LogLevel::Error => DANGER,
    };
    let prefix = if entry.time.is_empty() {
        String::new()
    } else {
        format!("{} ", entry.time)
    };
    ui.label(
        RichText::new(format!("{prefix}{}", entry.text))
            .monospace()
            .color(color),
    );
}

pub struct LauncherApp {
    root: Option<PathBuf>,
    versions: Vec<VersionEntry>,
    selected_version: Option<usize>,
    version_filter: String,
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
    skin_dims: Option<(u32, u32)>,
    skin_download_rx: Option<std::sync::mpsc::Receiver<Result<SkinModel, String>>>,
    skin_download_profile: String,
    skin_download_dir: Option<PathBuf>,
    player_name_input: String,
    player_name_profile: Option<String>,
    update_rx: Option<std::sync::mpsc::Receiver<Result<UpdateOutcome, String>>>,
    update_status: String,
    game_log_rx: Option<std::sync::mpsc::Receiver<LogEntry>>,
    game_child: Option<std::process::Child>,
    active_log_path: Option<PathBuf>,
    live_entries: Vec<LogEntry>,
    viewed_file: Option<PathBuf>,
    viewed_entries: Vec<LogEntry>,
    log_files: Vec<PathBuf>,
    log_auto_scroll: bool,
    changelog: ChangelogData,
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
            version_filter: String::new(),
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
            skin_dims: None,
            skin_download_rx: None,
            skin_download_profile: String::new(),
            skin_download_dir: None,
            player_name_input: String::new(),
            player_name_profile: None,
            update_rx: None,
            update_status: String::new(),
            game_log_rx: None,
            game_child: None,
            active_log_path: None,
            live_entries: Vec::new(),
            viewed_file: None,
            viewed_entries: Vec::new(),
            log_files: Vec::new(),
            log_auto_scroll: true,
            changelog: ChangelogData::default(),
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

    // -- boot/atualizações ---------------------------------------------------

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
            .map(|entry| display_version(entry))
            .collect();
        let (tx, rx) = std::sync::mpsc::channel::<BootMsg>();
        self.boot_rx = Some(rx);
        self.boot_lines = vec!["Procurando versões instaladas…".to_string()];
        std::thread::spawn(move || {
            let stage = |s: String, tx: &std::sync::mpsc::Sender<BootMsg>| {
                let _ = tx.send(BootMsg::Stage(s));
            };
            stage("Verificando atualizações no GitHub…".to_string(), &tx);
            let finish = |msg: String, tx: &std::sync::mpsc::Sender<BootMsg>| {
                let _ = tx.send(BootMsg::Done(msg));
            };
            let list = match fetch_release_index(&token) {
                Ok(list) => list,
                Err(e) => {
                    finish(
                        format!("Não consegui verificar atualizações (segue offline): {e}"),
                        &tx,
                    );
                    return;
                }
            };
            let Some(release) = newest_release(&list).cloned() else {
                finish("Nenhuma release encontrada no GitHub.".to_string(), &tx);
                return;
            };
            let mut newest_local: Option<String> = None;
            for version in &local_versions {
                if newest_local
                    .as_deref()
                    .map_or(true, |current| is_newer(version, current))
                {
                    newest_local = Some(version.clone());
                }
            }
            let remote_is_newer = match &newest_local {
                Some(local) => is_newer(&release.tag_name, local),
                None => true,
            };
            if !remote_is_newer {
                finish(
                    format!("Você já está na versão mais nova ({}).", release.tag_name),
                    &tx,
                );
                return;
            }
            stage(
                format!("Nova versão {} encontrada — baixando…", release.tag_name),
                &tx,
            );
            match download_snapshot(&token, &versions_dir, &release) {
                Ok(_) => finish(
                    format!("Versão {} baixada do GitHub.", release.tag_name),
                    &tx,
                ),
                Err(e) => finish(format!("Download da {} falhou: {e}", release.tag_name), &tx),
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
                        if ui.button(t(lang, "Pular", "Skip")).clicked() {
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

    // -- seleção de versão/perfil ------------------------------------------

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

    /// Pasta de logs: `logs/` na raiz descoberta ou, sem raiz, no temp do sistema.
    fn logs_dir(&self) -> PathBuf {
        match &self.root {
            Some(root) => root.join("logs"),
            None => std::env::temp_dir().join("voxel-launcher-logs"),
        }
    }

    fn refresh_log_files(&mut self) {
        self.log_files = logs::list_log_files(&self.logs_dir());
    }

    fn load_viewed_log(&mut self) {
        self.viewed_entries.clear();
        let Some(path) = self.viewed_file.clone() else {
            return;
        };
        match logs::read_log(&path) {
            Ok(text) => self.viewed_entries = logs::parse_log_text(&text),
            Err(e) => self.status = e,
        }
    }

    /// (Re)lê as configurações do launcher da raiz descoberta (ausente ⇒ default).
    fn reload_launcher_settings(&mut self) {
        self.launcher_settings = match self.launcher_settings_path() {
            Some(path) => load_launcher_settings(&path),
            None => LauncherSettings::default(),
        };
    }

    fn refresh_changelog(&mut self) {
        self.changelog = changelog::gather(self.root.as_deref(), &self.versions);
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
        self.skin_state_profile = None;
        self.player_name_profile = None;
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
                self.status = format!(
                    "Versão {title} selecionada, mas não consegui preparar o perfil padrão: {e}"
                );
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
        self.refresh_changelog();
        self.refresh_log_files();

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

    // -- jogar/logs ---------------------------------------------------------

    fn try_play(&mut self, ctx: &egui::Context) {
        if self.game_child.is_some() {
            self.status = "Já há um jogo rodando por este launcher — feche-o antes de iniciar outro."
                .to_string();
            return;
        }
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
        let player_name = load_player_name(&dir);
        let spec = match build_launch_spec_opts(
            &entry,
            &dir,
            &settings,
            memory_mb,
            self.launcher_settings.gpu,
            player_name.as_deref(),
        ) {
            Ok(spec) => spec,
            Err(e) => {
                self.status = e;
                return;
            }
        };

        let logs_dir = self.logs_dir();
        let file_name = logs::log_file_name(
            logs::now_secs(),
            &display_version(&entry),
            &self.selected_profile,
        );
        let log_path = logs::unique_log_path(&logs_dir, &file_name);
        match launch_logged(&spec, &log_path) {
            Ok(run) => {
                self.game_child = Some(run.child);
                self.game_log_rx = Some(run.log_rx);
                self.active_log_path = Some(run.log_path.clone());
                self.live_entries.clear();
                self.viewed_file = None;
                self.viewed_entries.clear();
                self.log_auto_scroll = true;
                self.refresh_log_files();
                self.page = Page::Logs;
                self.status = format!(
                    "Voxel iniciado: {} · perfil \"{}\" · log em {}.",
                    display_version(&entry),
                    self.selected_profile,
                    run.log_path.display()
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
        }
    }

    /// Recolhe linhas de log do jogo da execução atual e detecta o fim.
    fn poll_game_log(&mut self, ctx: &egui::Context) {
        let mut disconnected = false;
        if let Some(rx) = &self.game_log_rx {
            let mut drained = 0;
            loop {
                match rx.try_recv() {
                    Ok(entry) => {
                        self.live_entries.push(entry);
                        drained += 1;
                        if drained >= 2000 {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.game_log_rx = None;
        }

        let mut exit = None;
        if let Some(child) = &mut self.game_child {
            match child.try_wait() {
                Ok(Some(status)) => exit = Some(status.to_string()),
                Ok(None) => {}
                Err(e) => {
                    exit = Some(format!("não consegui consultar o processo: {e}"));
                }
            }
        }
        if let Some(exit) = exit {
            self.game_child = None;
            let log_path = self
                .active_log_path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_default();
            self.status = format!("Voxel encerrado ({exit}). Log: {log_path}");
        }

        if self.game_child.is_some() || self.game_log_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    // -- skin -------------------------------------------------------------

    /// (Re)compõe a textura do preview frontal a partir do `skin.png` do perfil.
    fn reload_skin_preview(&mut self, ctx: &egui::Context) {
        self.skin_preview = None;
        self.skin_dims = None;
        let Some(dir) = self.selected_profile_dir() else {
            return;
        };
        let Ok(bytes) = std::fs::read(skin_png_path(&dir)) else {
            return;
        };
        let Ok((w, h, rgba)) = decode_skin_rgba(&bytes) else {
            return;
        };
        self.skin_dims = Some((w, h));
        let Some((pw, ph, preview)) = compose_front_preview(&rgba, w, h, self.skin_model) else {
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
                "Escolha o arquivo .png da skin (botão Procurar…) ou cole o caminho e clique em Aplicar."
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

    fn save_player_name_clicked(&mut self, clear: bool) {
        let Some(dir) = self.selected_profile_dir() else {
            self.status = "Escolha uma versão e um perfil antes de salvar o nome.".to_string();
            return;
        };
        let name = if clear {
            String::new()
        } else {
            self.player_name_input.clone()
        };
        match save_player_name(&dir, &name) {
            Ok(()) => {
                self.player_name_input = name;
                self.status = if self.player_name_input.trim().is_empty() {
                    format!(
                        "Nome limpo no perfil \"{}\" — o jogo usa o padrão VoxelPlayer.",
                        self.selected_profile
                    )
                } else {
                    format!(
                        "Nome \"{}\" salvo no perfil \"{}\" (vai como VOXEL_JAVA_NAME).",
                        self.player_name_input.trim(),
                        self.selected_profile
                    )
                };
            }
            Err(e) => self.status = e,
        }
    }

    // -- atualizações -------------------------------------------------------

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
        let token = self.github_token();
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
                let release = newest_release(&list)
                    .ok_or_else(|| "nenhuma release encontrada no repo".to_string())?
                    .clone();
                download_snapshot(&token, &versions_dir, &release)?;
                Ok(UpdateOutcome::Downloaded {
                    tag: release.tag_name.clone(),
                })
            })();
            let _ = tx.send(result);
        });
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

    // -- perfis -------------------------------------------------------------

    fn select_profile(&mut self, name: String) {
        if self.selected_profile == name {
            return;
        }
        self.selected_profile = name;
        self.pending_delete = None;
        self.skin_state_profile = None;
        self.player_name_profile = None;
        self.status = format!("Perfil \"{}\" selecionado.", self.selected_profile);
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
                    self.skin_state_profile = None;
                    self.player_name_profile = None;
                }
                self.status = format!("Perfil \"{name}\" excluído.");
            }
            Err(e) => {
                self.pending_delete = None;
                self.status = format!("Não consegui excluir o perfil \"{name}\": {e}");
            }
        }
    }

    // -- páginas ------------------------------------------------------------

    fn show_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("cabecalho")
            .frame(
                egui::Frame::none()
                    .fill(WINDOW_BG)
                    .inner_margin(Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                let lang = self.launcher_settings.lang;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("VOXEL").size(19.0).strong().color(ACCENT_LIGHT));
                    ui.label(RichText::new("Launcher").size(19.0).color(TEXT));
                    ui.add_space(26.0);
                    let tabs = [
                        (Page::Versoes, t(lang, "Versões", "Versions")),
                        (Page::Jogador, t(lang, "Jogador", "Player")),
                        (Page::Changelog, "Changelog"),
                        (Page::Logs, "Logs"),
                        (
                            Page::Configuracoes,
                            t(lang, "Configurações", "Settings"),
                        ),
                    ];
                    for (page, label) in tabs {
                        if pill_button(ui, label, self.page == page).clicked() {
                            self.page = page;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let running = self.game_child.is_some() || self.game_log_rx.is_some();
                        if running {
                            ui.label(RichText::new("●").color(ACCENT));
                            ui.label(
                                RichText::new(t(lang, "jogo rodando", "game running"))
                                    .color(MUTED)
                                    .small(),
                            );
                        }
                    });
                });
            });
    }

    fn show_footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("rodape")
            .frame(
                egui::Frame::none()
                    .fill(WINDOW_BG)
                    .inner_margin(Margin::symmetric(16.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(ACCENT));
                    let lang = self.launcher_settings.lang;
                    let text: &str = if self.status.is_empty() {
                        t(lang, "Pronto.", "Ready.")
                    } else {
                        self.status.as_str()
                    };
                    ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Wrap));
                });
            });
    }

    fn show_versions_sidebar(&mut self, ctx: &egui::Context) {
        let mut clicked: Option<usize> = None;
        {
            let lang = self.launcher_settings.lang;
            let hide_legacy = self.launcher_settings.hide_legacy;
            let group_versions = self.launcher_settings.group_versions;
            let selected = self.selected_version;
            let versions = &self.versions;
            let filter = &mut self.version_filter;
            let root = self.root.clone();
            egui::SidePanel::left("versoes_lateral")
                .default_width(272.0)
                .width_range(220.0..=380.0)
                .frame(
                    egui::Frame::none()
                        .fill(PANEL_BG)
                        .inner_margin(Margin::symmetric(12.0, 10.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t(lang, "Versões", "Versions")).size(17.0).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}", versions.len()))
                                    .color(MUTED)
                                    .small(),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(filter)
                            .hint_text(t(lang, "Buscar versão…", "Search version…"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);

                    if versions.is_empty() {
                        ui.label(t(lang, "Nenhuma versão encontrada.", "No version found."));
                        let hint = match root.as_deref() {
                            Some(root) => format!(
                                "Esperado algo como {} com manifest.json em cada versão.",
                                root.join("versions").display()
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

                    let visible = filter_version_indices(versions, hide_legacy, filter);
                    if visible.is_empty() {
                        ui.label(
                            RichText::new(t(
                                lang,
                                "Nada bate com o filtro.",
                                "Nothing matches the filter.",
                            ))
                            .color(MUTED),
                        );
                        return;
                    }
                    let groups = if group_versions {
                        group_version_indices(versions, &visible)
                    } else {
                        vec![(None, visible)]
                    };
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (group, indices) in &groups {
                                if group_versions {
                                    group_header(ui, &group_label(lang, *group));
                                }
                                for &index in indices {
                                    if version_row(ui, &versions[index], selected == Some(index), lang)
                                    {
                                        clicked = Some(index);
                                    }
                                }
                            }
                        });
                });
        }
        if let Some(index) = clicked {
            self.select_version(index);
        }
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
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let is_pending = pending.as_deref() == Some(selected.as_str());
                let delete_label = if is_pending {
                    t(lang, "Confirmar exclusão?", "Confirm delete?")
                } else {
                    t(lang, "Excluir perfil", "Delete profile")
                };
                if ui
                    .add(egui::Button::new(RichText::new(delete_label).color(DANGER)))
                    .clicked()
                {
                    delete_clicked = true;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(t(lang, "Novo perfil:", "New profile:"));
            ui.add(
                egui::TextEdit::singleline(&mut self.new_profile_name)
                    .hint_text(t(lang, "ex.: meu-perfil-1", "e.g. my-profile-1"))
                    .desired_width(220.0),
            );
            if ui.button(t(lang, "Criar perfil", "Create profile")).clicked() {
                create_clicked = true;
            }
            ui.label(
                RichText::new(t(
                    lang,
                    "Slug: até 32 caracteres, letras/números, _ ou -.",
                    "Slug: up to 32 characters, letters/numbers, _ or -.",
                ))
                .color(MUTED)
                .small(),
            );
        });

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
        let lang = self.launcher_settings.lang;
        let gpu = self.launcher_settings.gpu;
        let entry = self.selected_entry().cloned();
        let integrity = self.integrity_cache.clone();
        let mut play_clicked = false;
        let mut verify_clicked = false;
        let mut open_clicked = false;
        let mut refresh_clicked = false;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(WINDOW_BG)
                    .inner_margin(Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                let Some(entry) = entry else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(
                            RichText::new(t(lang, "Nenhuma versão encontrada", "No version found"))
                                .size(20.0)
                                .strong(),
                        );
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
                        ui.add_space(8.0);
                        if ui.button(t(lang, "Atualizar", "Refresh")).clicked() {
                            refresh_clicked = true;
                        }
                    });
                    return;
                };

                // Cabeçalho da versão.
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(display_name(&entry)).size(24.0).strong());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(display_version(&entry))
                                    .size(15.0)
                                    .strong()
                                    .color(ACCENT_LIGHT),
                            );
                            if let Some(date) = &entry.manifest.snapshot_date {
                                ui.label(RichText::new(format!("· {date}")).color(MUTED));
                            }
                            if is_legacy(&entry) {
                                badge(ui, t(lang, "legado", "legacy"), MUTED);
                            }
                            if !entry.exe_exists {
                                badge(ui, t(lang, "exe ausente", "exe missing"), WARN);
                            }
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(t(lang, "Atualizar", "Refresh")).clicked() {
                            refresh_clicked = true;
                        }
                        if ui.button(t(lang, "Abrir pasta", "Open folder")).clicked() {
                            open_clicked = true;
                        }
                        if ui
                            .button(t(lang, "Verificar integridade", "Verify integrity"))
                            .clicked()
                        {
                            verify_clicked = true;
                        }
                    });
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let play = egui::Button::new(
                        RichText::new(t(lang, "▶ Jogar", "▶ Play"))
                            .strong()
                            .color(Color32::WHITE)
                            .size(16.0),
                    )
                    .fill(ACCENT)
                    .rounding(Rounding::same(8.0))
                    .min_size(Vec2::new(170.0, 40.0));
                    let response = ui.add_enabled(entry.exe_exists, play);
                    if response.clicked() {
                        play_clicked = true;
                    }
                    if !entry.exe_exists {
                        response.on_hover_text(t(
                            lang,
                            "Executável ausente nesta versão.",
                            "Executable missing in this version.",
                        ));
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            t(lang, "Renderização", "Rendering"),
                            gpu_label(lang, gpu)
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });

                if let Some(integrity) = &integrity {
                    let (message, color) = integrity_message(integrity);
                    ui.add_space(4.0);
                    ui.label(RichText::new(message).color(color));
                }

                ui.add_space(8.0);
                card(ui, |ui| self.show_profile_selector(ui));

                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let manifest = &entry.manifest;
                        card(ui, |ui| {
                            section_title(ui, t(lang, "Detalhes do manifesto", "Manifest details"));
                            let mut rows: Vec<(&str, String)> = vec![
                                (t(lang, "Nome:", "Name:"), display_name(&entry)),
                                (t(lang, "Versão:", "Version:"), display_version(&entry)),
                            ];
                            if let Some(previous) = &manifest.previous_version {
                                rows.push((
                                    t(lang, "Versão anterior:", "Previous version:"),
                                    previous.clone(),
                                ));
                            }
                            rows.push((
                                t(lang, "Data do snapshot:", "Snapshot date:"),
                                manifest.snapshot_date.clone().unwrap_or_else(|| "—".into()),
                            ));
                            rows.push((
                                t(lang, "Seed padrão do manifesto:", "Manifest default seed:"),
                                match manifest.default_seed {
                                    Some(seed) => seed.to_string(),
                                    None => t(
                                        lang,
                                        "— (sem seed padrão no manifesto)",
                                        "— (no default seed in the manifest)",
                                    )
                                    .to_string(),
                                },
                            ));
                            rows.push((
                                t(lang, "Binário:", "Binary:"),
                                entry.exe_path.display().to_string(),
                            ));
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
                            rows.push((t(lang, "Tamanho do exe:", "Exe size:"), size_text));
                            rows.push((
                                t(lang, "Status do exe:", "Exe status:"),
                                if entry.exe_exists {
                                    t(lang, "encontrado", "found").to_string()
                                } else {
                                    t(lang, "ausente", "missing").to_string()
                                },
                            ));
                            if let Some(sha) = &manifest.binary.sha256 {
                                rows.push((
                                    t(lang, "SHA-256 do manifesto:", "Manifest SHA-256:"),
                                    sha.clone(),
                                ));
                            }
                            rows.push((t(lang, "Testes do jogo:", "Game tests:"), tests_text(&manifest.tests)));
                            if manifest.launcher_tests.lib.is_some()
                                || manifest.launcher_tests.bin.is_some()
                                || manifest.launcher_tests.total.is_some()
                            {
                                rows.push((
                                    t(lang, "Testes do launcher:", "Launcher tests:"),
                                    tests_text(&manifest.launcher_tests),
                                ));
                            }
                            egui::Grid::new("detalhes-manifesto")
                                .num_columns(2)
                                .spacing([18.0, 6.0])
                                .show(ui, |ui| {
                                    for (label, value) in rows {
                                        ui.label(RichText::new(label).color(MUTED).strong());
                                        ui.add(
                                            egui::Label::new(value)
                                                .wrap_mode(egui::TextWrapMode::Wrap),
                                        );
                                        ui.end_row();
                                    }
                                });
                        });

                        ui.add_space(8.0);
                        card(ui, |ui| {
                            section_title(ui, t(lang, "Notas da versão", "Version notes"));
                            notes_section(
                                ui,
                                t(lang, "Mecânicas", "Mechanics"),
                                &manifest.mechanics,
                                t(
                                    lang,
                                    "Nenhuma mecânica listada no manifesto.",
                                    "No mechanics listed in the manifest.",
                                ),
                            );
                            notes_section(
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
                                notes_section(
                                    ui,
                                    t(lang, "Notas de escopo", "Scope notes"),
                                    &manifest.scope_notes,
                                    "",
                                );
                            }
                            if !manifest.roadmap.is_empty() {
                                notes_section(
                                    ui,
                                    t(lang, "Roteiro", "Roadmap"),
                                    &manifest.roadmap,
                                    "",
                                );
                            }
                        });
                    });
            });

        if play_clicked {
            self.try_play(ctx);
        }
        if verify_clicked {
            self.verify_selected();
        }
        if open_clicked {
            if let Some(entry) = self.selected_entry() {
                let path = entry.dir.clone();
                self.open_and_status(&path);
            }
        }
        if refresh_clicked {
            self.refresh_versions();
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

    fn show_player_page(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        ui.label(RichText::new(t(lang, "Jogador", "Player")).size(22.0).strong());
        ui.label(
            RichText::new(t(
                lang,
                "Identidade usada no jogo: nome em LAN/servidores Java e skin do boneco. Fica salva no perfil selecionado.",
                "Identity used in game: name on LAN/Java servers and the player's skin. Saved in the selected profile.",
            ))
            .color(MUTED),
        );
        ui.add_space(10.0);

        let Some(profile_dir) = self.selected_profile_dir() else {
            card(ui, |ui| {
                ui.label(
                    RichText::new(t(
                        lang,
                        "Nenhuma versão/perfil selecionado — escolha na página Versões.",
                        "No version/profile selected — pick one on the Versions page.",
                    ))
                    .color(WARN),
                );
            });
            return;
        };

        // Sincroniza o estado por perfil: nome do disco e modelo da skin.
        let profile_key = profile_dir.to_string_lossy().into_owned();
        if self.player_name_profile.as_deref() != Some(profile_key.as_str()) {
            self.player_name_profile = Some(profile_key.clone());
            self.player_name_input = load_player_name(&profile_dir).unwrap_or_default();
        }
        if self.skin_state_profile.as_deref() != Some(profile_key.as_str()) {
            self.skin_state_profile = Some(profile_key.clone());
            self.skin_model = load_skin_model(&profile_dir);
            self.skin_preview_key.clear();
        }

        // Preview preguiçoso por chave (perfil|modelo|tamanho|mtime do skin.png):
        // recarrega na troca de perfil/modelo e após aplicar/remover/baixar.
        let png_path = skin_png_path(&profile_dir);
        let meta_key = {
            let (len, mtime) = match std::fs::metadata(&png_path) {
                Ok(meta) => {
                    let mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    (meta.len(), mtime)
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
        let model_disk = load_skin_model(&profile_dir);
        let skin_dims = self.skin_dims;
        let name_file = player_name_path(&profile_dir);
        let downloading = self.skin_download_rx.is_some();

        let mut save_name_clicked = false;
        let mut clear_name_clicked = false;
        let mut model_changed = false;
        let mut apply_clicked = false;
        let mut remove_clicked = false;
        let mut browse_clicked = false;
        let mut open_packs_clicked = false;
        let mut download_clicked = false;
        let old_model = self.skin_model;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                card(ui, |ui| {
                    section_title(ui, t(lang, "Nome do jogador", "Player name"));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.player_name_input)
                                .hint_text("Steve")
                                .char_limit(PLAYER_NAME_MAX)
                                .desired_width(220.0),
                        );
                        let save = egui::Button::new(
                            RichText::new(t(lang, "Salvar nome", "Save name"))
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT);
                        if ui.add(save).clicked() {
                            save_name_clicked = true;
                        }
                        if ui.button(t(lang, "Limpar", "Clear")).clicked() {
                            clear_name_clicked = true;
                        }
                    });
                    let trimmed = self.player_name_input.trim();
                    if trimmed.is_empty() {
                        ui.label(
                            RichText::new(t(
                                lang,
                                "Vazio: o jogo usa o padrão \"VoxelPlayer\".",
                                "Empty: the game uses the default \"VoxelPlayer\".",
                            ))
                            .color(MUTED)
                            .small(),
                        );
                    } else {
                        match validate_player_name(trimmed) {
                            Ok(name) => ui.label(
                                RichText::new(format!(
                                    "✓ \"{name}\" {}",
                                    t(lang, "válido", "valid")
                                ))
                                .color(ACCENT_LIGHT)
                                .small(),
                            ),
                            Err(e) => ui.label(RichText::new(e).color(DANGER).small()),
                        };
                    }
                    ui.label(
                        RichText::new(format!(
                            "{}: VOXEL_JAVA_NAME · {}",
                            t(lang, "Enviado ao jogo como", "Sent to the game as"),
                            name_file.display()
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(ui, t(lang, "Modelo do boneco", "Player model"));
                    ui.horizontal(|ui| {
                        if segmented(
                            ui,
                            self.skin_model == SkinModel::Wide,
                            t(lang, "Clássico (wide)", "Classic (wide)"),
                        )
                        .clicked()
                        {
                            self.skin_model = SkinModel::Wide;
                        }
                        if segmented(
                            ui,
                            self.skin_model == SkinModel::Slim,
                            t(lang, "Linha (slim)", "Slim"),
                        )
                        .clicked()
                        {
                            self.skin_model = SkinModel::Slim;
                        }
                    });
                    ui.label(
                        RichText::new(t(
                            lang,
                            "Salvo no perfil como resourcepacks/skin-model.txt.",
                            "Saved in the profile as resourcepacks/skin-model.txt.",
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(ui, t(lang, "Skin", "Skin"));
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            paint_skin_preview(ui, self.skin_preview.as_ref());
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(match self.skin_model {
                                    SkinModel::Wide => t(lang, "Clássico (wide)", "Classic (wide)"),
                                    SkinModel::Slim => t(lang, "Linha (slim)", "Slim"),
                                })
                                .color(MUTED)
                                .small(),
                            );
                        });
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(t(lang, "Arquivo de skin", "Skin file")).strong());
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.skin_path_input)
                                        .hint_text(t(
                                            lang,
                                            "Caminho do PNG, ex.: C:\\skins\\minha.png",
                                            "PNG path, e.g. C:\\skins\\mine.png",
                                        ))
                                        .desired_width(340.0),
                                );
                                if ui.button(t(lang, "Procurar…", "Browse…")).clicked() {
                                    browse_clicked = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                let apply = egui::Button::new(
                                    RichText::new(t(lang, "Aplicar", "Apply"))
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(ACCENT);
                                if ui.add(apply).clicked() {
                                    apply_clicked = true;
                                }
                                if ui.button(t(lang, "Remover skin", "Remove skin")).clicked() {
                                    remove_clicked = true;
                                }
                                if ui
                                    .button(t(
                                        lang,
                                        "Abrir pasta de resourcepacks",
                                        "Open resourcepacks folder",
                                    ))
                                    .clicked()
                                {
                                    open_packs_clicked = true;
                                }
                            });
                            let (dims_text, dims_color) = skin_dims_text(lang, skin_dims);
                            ui.label(RichText::new(dims_text).color(dims_color).small());
                            ui.label(
                                RichText::new(format!(
                                    "{}: {} · {}: {}",
                                    t(lang, "Arquivo atual", "Current file"),
                                    current_skin_file_name(&profile_dir)
                                        .unwrap_or_else(|| t(
                                            lang,
                                            "nenhum (Steve padrão)",
                                            "none (default Steve)"
                                        )
                                        .to_string()),
                                    t(lang, "Modelo em disco", "On-disk model"),
                                    match model_disk {
                                        SkinModel::Wide => t(lang, "Clássico (wide)", "Classic (wide)"),
                                        SkinModel::Slim => t(lang, "Linha (slim)", "Slim"),
                                    }
                                ))
                                .color(MUTED)
                                .small(),
                            );
                            ui.label(
                                RichText::new(png_path.display().to_string())
                                    .color(MUTED)
                                    .small(),
                            );
                            ui.label(
                                RichText::new(t(
                                    lang,
                                    "Validação: 64×64 (ou HD quadrado múltiplo de 64). O layout legado 64×32 é reconhecido mas não aplicado. Arquivo inválido não altera nada.",
                                    "Validation: 64×64 (or square HD multiple of 64). The legacy 64×32 layout is recognized but not applied. Invalid input changes nothing.",
                                ))
                                .color(MUTED)
                                .small(),
                            );
                        });
                    });
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(
                        ui,
                        t(lang, "Baixar skin por nome (opcional)", "Download skin by name (optional)"),
                    );
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.skin_player_name)
                                .hint_text(t(
                                    lang,
                                    "Nome do jogador, ex.: Steve",
                                    "Player name, e.g. Steve",
                                ))
                                .desired_width(220.0),
                        );
                        let label = if downloading {
                            t(lang, "Baixando…", "Downloading…")
                        } else {
                            t(lang, "Baixar", "Download")
                        };
                        if ui.button(label).clicked() {
                            download_clicked = true;
                        }
                    });
                    ui.label(
                        RichText::new(t(
                            lang,
                            "Fonte: https://minotar.net/skin/<nome>. Sem rede, nada é alterado. O modelo da skin baixada é detectado pela regra documentada (4ª coluna dos braços) e o seletor acima é atualizado.",
                            "Source: https://minotar.net/skin/<name>. Offline, nothing changes. The downloaded skin's model is detected by the documented rule (arm 4th columns) and the selector above is updated.",
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });
                ui.add_space(8.0);
                if has_skin {
                    ui.label(
                        RichText::new(t(
                            lang,
                            "Dica: Remover skin volta ao Steve padrão; o preview mostra o boneco frontal (sem a camada de overlay).",
                            "Tip: Remove skin goes back to the default Steve; the preview shows the front doll (without the overlay layer).",
                        ))
                        .color(MUTED)
                        .small(),
                    );
                }
            });

        if self.skin_model != old_model {
            model_changed = true;
        }
        if save_name_clicked {
            self.save_player_name_clicked(false);
        }
        if clear_name_clicked {
            self.save_player_name_clicked(true);
        }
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
        if browse_clicked {
            match pick_png_file(
                t(lang, "Escolher skin PNG", "Pick a skin PNG"),
                "Skin PNG (*.png)|*.png|Todos os arquivos (*.*)|*.*",
            ) {
                Ok(Some(path)) => {
                    self.skin_path_input = path.display().to_string();
                    // Valida na hora só para informar (não grava nada ainda).
                    match std::fs::read(&path) {
                        Ok(bytes) => match decode_skin_rgba(&bytes) {
                            Ok((w, h, _)) => {
                                let (text, _) = skin_dims_text(lang, Some((w, h)));
                                self.status = format!("{}: {text}", path.display());
                            }
                            Err(e) => self.status = format!("{}: {e}", path.display()),
                        },
                        Err(e) => {
                            self.status = format!("Não consegui ler {}: {e}", path.display())
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => self.status = e,
            }
        }
        if apply_clicked {
            self.apply_skin_clicked();
        }
        if remove_clicked {
            self.remove_skin_clicked();
        }
        if open_packs_clicked {
            self.open_and_status(&skin_resourcepacks_dir(&profile_dir));
        }
        if download_clicked {
            let ctx = ui.ctx().clone();
            self.start_skin_download(&ctx);
        }
    }

    fn show_changelog_page(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        let mut refresh_clicked = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Changelog").size(22.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(t(lang, "Atualizar", "Refresh"))
                    .clicked()
                {
                    refresh_clicked = true;
                }
                ui.label(
                    RichText::new(t(
                        lang,
                        "Arquivo próprio › README da raiz › manifestos",
                        "Own file › root README › manifests",
                    ))
                    .color(MUTED)
                    .small(),
                );
            });
        });
        ui.add_space(8.0);

        let has_file = self.changelog.file.is_some();
        let releases = self.changelog.releases.len();
        if !has_file && releases == 0 {
            ui.label(
                RichText::new(t(
                    lang,
                    "Nada para mostrar: sem CHANGELOG.md, seção de changelog no README ou notas nos manifestos.",
                    "Nothing to show: no CHANGELOG.md, no changelog section in the README, no notes in the manifests.",
                ))
                .color(MUTED),
            );
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some((path, text)) = &self.changelog.file {
                    card(ui, |ui| {
                        ui.label(
                            RichText::new(path.display().to_string())
                                .color(MUTED)
                                .small(),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(RichText::new(text).monospace().color(TEXT_DIM))
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
                    ui.add_space(8.0);
                }
                if !self.changelog.releases.is_empty() {
                    let title = format!(
                        "{} ({releases})",
                        t(lang, "Notas por versão (manifestos)", "Per-version notes (manifests)")
                    );
                    egui::CollapsingHeader::new(
                        RichText::new(title).strong(),
                    )
                    .default_open(!has_file)
                    .show(ui, |ui| {
                        for (index, release) in self.changelog.releases.iter().enumerate() {
                            let date = release
                                .date
                                .as_deref()
                                .map(|date| format!(" · {date}"))
                                .unwrap_or_default();
                            let previous = release
                                .previous
                                .as_deref()
                                .map(|prev| format!(" (← {prev})"))
                                .unwrap_or_default();
                            egui::CollapsingHeader::new(format!(
                                "{}{date}{previous}",
                                release.version
                            ))
                            .id_salt(format!("release-{}", release.version))
                            .default_open(index == 0)
                            .show(ui, |ui| {
                                for item in &release.items {
                                    ui.label(format!("• {item}"));
                                }
                            });
                        }
                    });
                }
            });

        if refresh_clicked {
            self.refresh_versions();
            self.refresh_changelog();
            self.status = "Changelog recarregado.".to_string();
        }
    }

    fn show_logs_page(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        let live_running = self.game_child.is_some() || self.game_log_rx.is_some();
        if !live_running {
            self.refresh_log_files();
        }

        let mut copy_clicked = false;
        let mut open_clicked = false;
        let mut refresh_clicked = false;
        let mut reload_clicked = false;

        ui.horizontal(|ui| {
            ui.label(RichText::new("Logs").size(22.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.checkbox(&mut self.log_auto_scroll, t(lang, "Auto-scroll", "Auto-scroll"));
                if ui.button(t(lang, "Copiar", "Copy")).clicked() {
                    copy_clicked = true;
                }
                if ui.button(t(lang, "Abrir pasta", "Open folder")).clicked() {
                    open_clicked = true;
                }
                if ui.button(t(lang, "Atualizar lista", "Refresh list")).clicked() {
                    refresh_clicked = true;
                }
            });
        });
        ui.add_space(4.0);

        // Seletor: execução ao vivo ou um arquivo de log do disco.
        ui.horizontal(|ui| {
            let mut chosen = self.viewed_file.clone();
            egui::ComboBox::from_id_salt("seletor-log")
                .selected_text(match &self.viewed_file {
                    Some(path) => path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string()),
                    None => t(lang, "Ao vivo (execução atual)", "Live (current run)").to_string(),
                })
                .width(360.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut chosen,
                        None,
                        t(lang, "Ao vivo (execução atual)", "Live (current run)"),
                    );
                    for path in &self.log_files {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string());
                        ui.selectable_value(&mut chosen, Some(path.clone()), name);
                    }
                });
            if chosen != self.viewed_file {
                self.viewed_file = chosen;
                reload_clicked = true;
            }
            let (chip, color) = if live_running {
                (t(lang, "● ao vivo", "● live"), ACCENT_LIGHT)
            } else {
                (t(lang, "parado", "idle"), MUTED)
            };
            ui.label(RichText::new(chip).color(color).small());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(path) = &self.active_log_path {
                    ui.label(RichText::new(path.display().to_string()).color(MUTED).small());
                }
            });
        });
        ui.add_space(4.0);

        if reload_clicked {
            self.load_viewed_log();
        }
        if refresh_clicked {
            self.refresh_log_files();
            self.status = "Lista de logs atualizada.".to_string();
        }
        if open_clicked {
            let dir = self.logs_dir();
            self.open_and_status(&dir);
        }

        let viewing_file = self.viewed_file.is_some();
        let entries: &[LogEntry] = if viewing_file {
            &self.viewed_entries
        } else {
            &self.live_entries
        };

        egui::Frame::none()
            .fill(Color32::from_rgb(0x0f, 0x0f, 0x0f))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(!viewing_file && self.log_auto_scroll)
                    .show(ui, |ui| {
                        if entries.is_empty() {
                            ui.label(
                                RichText::new(t(
                                    lang,
                                    "Nada aqui ainda: jogue uma versão para capturar a saída do jogo, ou escolha um log acima.",
                                    "Nothing here yet: play a version to capture the game output, or pick a log above.",
                                ))
                                .color(MUTED),
                            );
                        }
                        for entry in entries {
                            render_log_line(ui, entry);
                        }
                    });
            });

        if copy_clicked {
            let text = entries
                .iter()
                .map(|entry| entry.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let count = entries.len();
            ui.ctx().output_mut(|output| output.copied_text = text);
            self.status = format!(
                "{} {count} {}",
                t(lang, "Copiadas", "Copied"),
                t(lang, "linhas de log.", "log lines.")
            );
        }
    }

    fn show_config_page(&mut self, ui: &mut egui::Ui) {
        let lang = self.launcher_settings.lang;
        ui.label(
            RichText::new(t(lang, "Configurações do launcher", "Launcher settings"))
                .size(22.0)
                .strong(),
        );
        ui.label(
            RichText::new(t(
                lang,
                "Estas são as configurações do próprio launcher. As opções do jogo e dos mundos ficam no próprio jogo.",
                "These are the launcher's own settings. Game and world options live in the game itself.",
            ))
            .color(MUTED),
        );
        ui.add_space(10.0);

        let Some(path) = self.launcher_settings_path() else {
            card(ui, |ui| {
                ui.label(
                    RichText::new(t(
                        lang,
                        "Nenhuma pasta versions/ encontrada nos caminhos padrão — sem raiz para guardar launcher-settings.json. Rode o launcher a partir da pasta do projeto e clique em Atualizar na página Versões.",
                        "No versions/ folder found in the default locations — nowhere to store launcher-settings.json. Run the launcher from the project folder and click Refresh on the Versions page.",
                    ))
                    .color(WARN),
                );
            });
            return;
        };

        let busy = self.update_rx.is_some();
        let mut update_clicked = false;
        let mut download_clicked = false;
        let mut save_clicked = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                card(ui, |ui| {
                    section_title(ui, t(lang, "Idioma", "Language"));
                    ui.horizontal(|ui| {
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
                    });
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(ui, t(lang, "Lista de versões", "Version list"));
                    ui.checkbox(
                        &mut self.launcher_settings.hide_legacy,
                        t(
                            lang,
                            "Esconder versões legado (linha 0.x)",
                            "Hide legacy versions (0.x line)",
                        ),
                    );
                    ui.checkbox(
                        &mut self.launcher_settings.group_versions,
                        t(
                            lang,
                            "Mostrar separadores por linha/canal (1.0, betas, legado…)",
                            "Show separators by line/channel (1.0, betas, legacy…)",
                        ),
                    );
                    ui.label(
                        RichText::new(t(
                            lang,
                            "A lista reage na hora; Salvar persiste em launcher-settings.json.",
                            "The list reacts immediately; Save persists it to launcher-settings.json.",
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(ui, t(lang, "Gráficos (renderização)", "Graphics (rendering)"));
                    for mode in GpuMode::ALL {
                        ui.radio_value(&mut self.launcher_settings.gpu, mode, gpu_label(lang, mode));
                    }
                    ui.label(
                        RichText::new(t(
                            lang,
                            "O jogo só entende VOXEL_GPU=warp (força o WARP, renderização por software). No automático ele escolhe o melhor adaptador real sozinho.",
                            "The game only understands VOXEL_GPU=warp (forces WARP, software rendering). On automatic it picks the best real adapter itself.",
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(ui, t(lang, "Memória", "Memory"));
                    ui.horizontal(|ui| {
                        ui.label(t(lang, "RAM (MB):", "RAM (MB):"));
                        let response = ui.add(egui::Slider::new(
                            &mut self.launcher_settings.memory_mb,
                            MEMORY_MB_MIN..=MEMORY_MB_MAX,
                        ));
                        if response.changed() {
                            // Passo de 512 MB: arredonda para o múltiplo de 512 mais próximo.
                            let snapped = ((self.launcher_settings.memory_mb + 256) / 512 * 512)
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
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(ui, t(lang, "Ao iniciar o jogo", "When launching the game"));
                    ui.horizontal(|ui| {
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
                    });
                });

                ui.add_space(8.0);
                card(ui, |ui| {
                    section_title(
                        ui,
                        t(lang, "Atualizações do jogo (GitHub)", "Game updates (GitHub)"),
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
                        egui::TextEdit::singleline(&mut self.launcher_settings.github_token)
                            .password(true),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(t(
                                    lang,
                                    "Verificar e atualizar",
                                    "Check and update",
                                )),
                            )
                            .clicked()
                        {
                            update_clicked = true;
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
                            download_clicked = true;
                        }
                    });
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
                        ui.label(RichText::new(&self.update_status).color(TEXT_DIM));
                    }
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let save = egui::Button::new(
                        RichText::new(t(lang, "Salvar", "Save"))
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .min_size(Vec2::new(110.0, 32.0));
                    if ui.add(save).clicked() {
                        save_clicked = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            t(lang, "Arquivo", "File"),
                            path.display()
                        ))
                        .color(MUTED)
                        .small(),
                    );
                });
            });

        if update_clicked {
            self.start_update();
        }
        if download_clicked {
            self.start_download_newest();
        }
        if save_clicked {
            self.save_launcher_settings_clicked();
        }
    }
}

/// Seção de notas em bullets (título + itens ou texto vazio).
fn notes_section(ui: &mut egui::Ui, title: &str, items: &[String], empty_text: &str) {
    egui::CollapsingHeader::new(RichText::new(format!("{title} ({})", items.len())).strong())
        .default_open(true)
        .show(ui, |ui| {
            if items.is_empty() {
                if !empty_text.is_empty() {
                    ui.label(RichText::new(empty_text).color(MUTED));
                }
            } else {
                for item in items {
                    ui.label(format!("• {item}"));
                }
            }
        });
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
        self.poll_game_log(ctx);
        if self.update_rx.is_some() {
            ctx.request_repaint();
        }
        self.show_footer(ctx);

        match self.page {
            Page::Versoes => {
                self.show_versions_sidebar(ctx);
                self.show_versions_page(ctx);
            }
            Page::Jogador => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(WINDOW_BG)
                            .inner_margin(Margin::same(16.0)),
                    )
                    .show(ctx, |ui| self.show_player_page(ui));
            }
            Page::Changelog => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(WINDOW_BG)
                            .inner_margin(Margin::same(16.0)),
                    )
                    .show(ctx, |ui| self.show_changelog_page(ui));
            }
            Page::Logs => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(WINDOW_BG)
                            .inner_margin(Margin::same(16.0)),
                    )
                    .show(ctx, |ui| self.show_logs_page(ui));
            }
            Page::Configuracoes => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(WINDOW_BG)
                            .inner_margin(Margin::same(16.0)),
                    )
                    .show(ctx, |ui| self.show_config_page(ui));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_label_formats_lines_and_channels() {
        assert_eq!(
            group_label(Lang::Pt, Some(VersionGroup::Legacy)),
            "Legado · 0.x"
        );
        assert_eq!(
            group_label(Lang::En, Some(VersionGroup::Legacy)),
            "Legacy · 0.x"
        );
        assert_eq!(
            group_label(
                Lang::Pt,
                Some(VersionGroup::Line {
                    major: 1,
                    minor: 0,
                    channel: VersionChannel::Beta
                })
            ),
            "1.0 · beta"
        );
        assert_eq!(
            group_label(
                Lang::En,
                Some(VersionGroup::Line {
                    major: 1,
                    minor: 1,
                    channel: VersionChannel::Release
                })
            ),
            "1.1"
        );
        assert_eq!(
            group_label(
                Lang::Pt,
                Some(VersionGroup::Line {
                    major: 2,
                    minor: 0,
                    channel: VersionChannel::Other
                })
            ),
            "2.0 · pré-release"
        );
        assert_eq!(group_label(Lang::Pt, None), "Sem versão");
    }

    #[test]
    fn file_dialog_command_is_sta_powershell_with_escaped_quotes() {
        let (program, args) = file_dialog_command("Escolha 'a' skin", "PNG|*.png");
        assert_eq!(program, "powershell");
        assert!(args.contains(&"-STA".to_string()), "WinForms exige STA");
        assert!(args.contains(&"-NoProfile".to_string()));
        let script = args.last().expect("script");
        assert!(script.contains("OpenFileDialog"));
        assert!(script.contains("Escolha ''a'' skin"), "{script}");
        assert!(script.contains("PNG|*.png"));
    }

    #[test]
    fn skin_dims_text_covers_64_and_64x32() {
        assert_eq!(skin_dims_text(Lang::Pt, None).0, "Nenhuma skin no perfil.");
        let (modern, color) = skin_dims_text(Lang::Pt, Some((64, 64)));
        assert!(modern.contains("64×64"), "{modern}");
        assert_eq!(color, ACCENT_LIGHT);
        let (legacy, color) = skin_dims_text(Lang::Pt, Some((64, 32)));
        assert!(legacy.starts_with("64×32"), "{legacy}");
        assert_eq!(color, WARN);
        let (invalid, color) = skin_dims_text(Lang::Pt, Some((32, 32)));
        assert!(invalid.starts_with("32×32"), "{invalid}");
        assert_eq!(color, DANGER);
    }
}
