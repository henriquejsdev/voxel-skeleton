//! Skin do perfil: arquivo `skin.png` + modelo (`wide`/`slim`) gravados em
//! `<perfil>/resourcepacks/` — o mesmo `resourcepacks/` que o launcher cria
//! em `ensure_profile` e que o jogo lançado encontra pelo cwd (o cwd do
//! processo do jogo é o diretório do perfil, ver `launch::build_launch_spec`).
//! O jogo lê pack → `skin.png` → Steve procedural; o T7 da v0.11 lê o
//! `skin-model.txt` ao lado do `skin.png` achado (exe-dir/resourcepacks,
//! depois cwd/resourcepacks — mesma ordem de descoberta dos packs).

use std::path::{Path, PathBuf};
use std::process::Command;

pub const SKIN_FILE: &str = "skin.png";
pub const SKIN_MODEL_FILE: &str = "skin-model.txt";

/// Modelo do boneco: wide (Clássico, braços 4px) ou slim (Linha, braços 3px).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SkinModel {
    #[default]
    Wide,
    Slim,
}

impl SkinModel {
    pub fn file_contents(&self) -> &'static str {
        match self {
            SkinModel::Wide => "wide",
            SkinModel::Slim => "slim",
        }
    }

    /// Conteúdo do `skin-model.txt` → modelo. Tolera caixa/espaços/newline;
    /// qualquer outra coisa (ou ausência, no chamador) ⇒ wide (default vanilla).
    pub fn parse(text: &str) -> Self {
        if text.trim().eq_ignore_ascii_case("slim") {
            SkinModel::Slim
        } else {
            SkinModel::Wide
        }
    }
}

pub fn skin_resourcepacks_dir(profile_dir: &Path) -> PathBuf {
    profile_dir.join("resourcepacks")
}

pub fn skin_png_path(profile_dir: &Path) -> PathBuf {
    skin_resourcepacks_dir(profile_dir).join(SKIN_FILE)
}

pub fn skin_model_path(profile_dir: &Path) -> PathBuf {
    skin_resourcepacks_dir(profile_dir).join(SKIN_MODEL_FILE)
}

/// Modelo persistido no perfil; arquivo ausente/ilegível ⇒ `Wide`.
pub fn load_skin_model(profile_dir: &Path) -> SkinModel {
    match std::fs::read_to_string(skin_model_path(profile_dir)) {
        Ok(text) => SkinModel::parse(&text),
        Err(_) => SkinModel::Wide,
    }
}

pub fn save_skin_model(profile_dir: &Path, model: SkinModel) -> Result<(), String> {
    let dir = skin_resourcepacks_dir(profile_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Não consegui criar {}: {e}", dir.display()))?;
    let path = skin_model_path(profile_dir);
    std::fs::write(&path, model.file_contents())
        .map_err(|e| format!("Não consegui gravar {}: {e}", path.display()))
}

/// Nome do arquivo de skin corrente no perfil (`skin.png`), se existir.
pub fn current_skin_file_name(profile_dir: &Path) -> Option<String> {
    if skin_png_path(profile_dir).is_file() {
        Some(SKIN_FILE.to_string())
    } else {
        None
    }
}

/// Valida bytes de uma skin: PNG decodificável, quadrado, múltiplo de 64
/// (64×64 clássico ou HD 128×128/256×256 — a geometria do jogo é 64×64 fixa
/// com UV proporcional; 64×32 legado não é aceito). Devolve `(width, height)`.
pub fn validate_skin_bytes(bytes: &[u8]) -> Result<(u32, u32), String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| format!("Não é um PNG válido: {e}"))?;
    let (width, height) = (img.width(), img.height());
    if width < 64 || width % 64 != 0 || height != width {
        return Err(format!(
            "Dimensões de skin inválidas: {width}×{height} — esperado PNG 64×64 (ou HD múltiplo de 64, quadrado)."
        ));
    }
    Ok((width, height))
}

/// Classificação das dimensões de uma skin, para a UI explicar o que é
/// aceito: layout moderno 64×64, HD quadrado múltiplo de 64, o layout
/// **legado 64×32** (o jogo decodifica, mas as UVs do layout 64×64 ficam
/// desalinhadas — não é aplicável pelo launcher) ou inválido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinDimensions {
    /// 64×64, o layout moderno.
    Modern,
    /// Quadrado múltiplo de 64 acima de 64 (128×128, 256×256, …).
    Hd(u32),
    /// 64×32, layout legado (braços/pernas antigos, sem segunda camada).
    Legacy64x32,
    Invalid { width: u32, height: u32 },
}

pub fn classify_skin_dimensions(width: u32, height: u32) -> SkinDimensions {
    if width == 64 && height == 32 {
        return SkinDimensions::Legacy64x32;
    }
    if width == 64 && height == 64 {
        return SkinDimensions::Modern;
    }
    if width > 64 && width % 64 == 0 && height == width {
        return SkinDimensions::Hd(width);
    }
    SkinDimensions::Invalid { width, height }
}

/// Decodifica a skin para RGBA sem multiplicar (pré-visualização/detecção).
pub fn decode_skin_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| format!("Não é um PNG válido: {e}"))?;
    let (width, height) = (img.width(), img.height());
    Ok((width, height, img.into_rgba8().into_raw()))
}

fn remove_quiet(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Decisão de rollback por arquivo (pura, tabela-verdade testada):
/// com backup ⇒ restaura o anterior; sem backup mas commitado por esta
/// operação ⇒ remove o recém-colocado (volta à ausência anterior); sem
/// backup e sem commit ⇒ não toca (nunca existiu nesta operação).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RollbackAction {
    RestoreBackup,
    RemoveCommitted,
    Leave,
}

fn rollback_action(has_backup: bool, committed: bool) -> RollbackAction {
    if has_backup {
        RollbackAction::RestoreBackup
    } else if committed {
        RollbackAction::RemoveCommitted
    } else {
        RollbackAction::Leave
    }
}

/// Desfaz um commit parcial do par skin, simetricamente por arquivo:
/// backup ⇒ restaura; commitado sem backup (primeiro apply) ⇒ remove;
/// nem um nem outro ⇒ deixa. Temporários são sempre limpos.
#[allow(clippy::too_many_arguments)]
fn rollback_pair(
    png: &Path,
    png_bak: &Path,
    model_path: &Path,
    model_bak: &Path,
    png_tmp: &Path,
    model_tmp: &Path,
    png_committed: bool,
    model_committed: bool,
) {
    match rollback_action(png_bak.exists(), png_committed) {
        RollbackAction::RestoreBackup => {
            remove_quiet(png);
            let _ = std::fs::rename(png_bak, png);
        }
        RollbackAction::RemoveCommitted => remove_quiet(png),
        RollbackAction::Leave => {}
    }
    match rollback_action(model_bak.exists(), model_committed) {
        RollbackAction::RestoreBackup => {
            remove_quiet(model_path);
            let _ = std::fs::rename(model_bak, model_path);
        }
        RollbackAction::RemoveCommitted => remove_quiet(model_path),
        RollbackAction::Leave => {}
    }
    remove_quiet(png_tmp);
    remove_quiet(model_tmp);
}

/// Gravação atômica do par: escreve os dois arquivos em temporários no mesmo
/// diretório, faz backup dos destinos atuais, renomeia PNG e então txt
/// (txt por último = marcador de commit) e apaga os backups. Falha em
/// qualquer etapa limpa os temporários e restaura o par anterior intacto.
fn write_skin_bytes(profile_dir: &Path, bytes: &[u8], model: SkinModel) -> Result<(), String> {
    let dir = skin_resourcepacks_dir(profile_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Não consegui criar {}: {e}", dir.display()))?;
    let pid = std::process::id();
    let png = skin_png_path(profile_dir);
    let model_path = skin_model_path(profile_dir);
    let png_tmp = dir.join(format!("{SKIN_FILE}.tmp-{pid}"));
    let model_tmp = dir.join(format!("{SKIN_MODEL_FILE}.tmp-{pid}"));
    let png_bak = dir.join(format!("{SKIN_FILE}.bak-{pid}"));
    let model_bak = dir.join(format!("{SKIN_MODEL_FILE}.bak-{pid}"));

    // 1) Estágio: escreve os dois temporários (falha aqui não toca o par).
    if let Err(e) = std::fs::write(&png_tmp, bytes) {
        remove_quiet(&png_tmp);
        return Err(format!("Não consegui gravar {}: {e}", png.display()));
    }
    if let Err(e) = std::fs::write(&model_tmp, model.file_contents()) {
        remove_quiet(&png_tmp);
        remove_quiet(&model_tmp);
        return Err(format!(
            "Não consegui gravar {}: {e}",
            model_path.display()
        ));
    }

    // Flags de commit por arquivo: o rollback simétrico precisa saber o que
    // ESTA operação colocou, inclusive sem backup (primeiro apply).
    let mut png_committed = false;
    let mut model_committed = false;

    // 2) Backup dos destinos atuais (para rollback do commit).
    for (dest, bak) in [(&png, &png_bak), (&model_path, &model_bak)] {
        if dest.exists() {
            if let Err(e) = std::fs::rename(dest, bak) {
                rollback_pair(
                    &png,
                    &png_bak,
                    &model_path,
                    &model_bak,
                    &png_tmp,
                    &model_tmp,
                    png_committed,
                    model_committed,
                );
                return Err(format!("Não consegui gravar {}: {e}", dest.display()));
            }
        }
    }

    // 3) Commit: PNG primeiro, txt por último (marcador de commit). Falha
    //    em qualquer rename desfaz o par (restaura backups / remove o que
    //    foi commitado nesta operação) e limpa os temporários.
    if let Err(e) = std::fs::rename(&png_tmp, &png) {
        rollback_pair(
            &png,
            &png_bak,
            &model_path,
            &model_bak,
            &png_tmp,
            &model_tmp,
            png_committed,
            model_committed,
        );
        return Err(format!("Não consegui gravar {}: {e}", png.display()));
    }
    png_committed = true;
    if let Err(e) = std::fs::rename(&model_tmp, &model_path) {
        rollback_pair(
            &png,
            &png_bak,
            &model_path,
            &model_bak,
            &png_tmp,
            &model_tmp,
            png_committed,
            model_committed,
        );
        return Err(format!(
            "Não consegui gravar {}: {e}",
            model_path.display()
        ));
    }
    model_committed = true;
    // Ambos commitados: nenhum rollback a partir daqui.
    let _ = (png_committed, model_committed);

    // 4) Commit concluído: descarta os backups.
    remove_quiet(&png_bak);
    remove_quiet(&model_bak);
    Ok(())
}

/// Aplica um arquivo de skin do disco ao perfil (valida antes de escrever
/// qualquer coisa; falha ⇒ nada é gravado).
pub fn apply_skin_png(
    profile_dir: &Path,
    source_path: &Path,
    model: SkinModel,
) -> Result<(), String> {
    let bytes = std::fs::read(source_path)
        .map_err(|e| format!("Não consegui ler {}: {e}", source_path.display()))?;
    apply_skin_bytes(profile_dir, &bytes, model)
}

/// Aplica bytes de skin já baixados ao perfil (valida antes de escrever).
pub fn apply_skin_bytes(
    profile_dir: &Path,
    bytes: &[u8],
    model: SkinModel,
) -> Result<(), String> {
    validate_skin_bytes(bytes)?;
    write_skin_bytes(profile_dir, bytes, model)
}

/// Remove `skin.png` + `skin-model.txt` do perfil (ausência não é erro).
pub fn remove_skin(profile_dir: &Path) -> Result<(), String> {
    for path in [skin_png_path(profile_dir), skin_model_path(profile_dir)] {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Não consegui remover {}: {e}", path.display())),
        }
    }
    Ok(())
}

/// Fator inteiro de escala do layout 64×64 (1 = clássico, 2 = HD 128, …).
/// `None` se as dimensões não são múltiplos quadrados de 64 ou o buffer
/// não comporta a imagem.
fn layout_factor(rgba: &[u8], width: u32, height: u32) -> Option<u32> {
    if width < 64 || width % 64 != 0 || height != width {
        return None;
    }
    if rgba.len() < (width as usize) * (height as usize) * 4 {
        return None;
    }
    Some(width / 64)
}

/// Algum subpixel do bloco `factor×factor` em `(x64, y64)` tem alpha > 0?
fn block_has_opaque(rgba: &[u8], width: u32, x64: u32, y64: u32, factor: u32) -> bool {
    for dy in 0..factor {
        for dx in 0..factor {
            let x = x64 * factor + dx;
            let y = y64 * factor + dy;
            let i = ((y * width + x) * 4) as usize;
            if rgba.get(i + 3).copied().unwrap_or(0) > 0 {
                return true;
            }
        }
    }
    false
}

/// Regra de detecção slim (documentada): nos layouts wide/slim da pesquisa
/// (§5 entity-models-report), o braço slim ocupa só 3 das 4 colunas da face
/// frontal — a 4ª coluna é inutilizada (footprint termina em u=54/46 em vez
/// de 56/48). Slim ⇔ a 4ª coluna frontal dos DOIS braços está totalmente
/// transparente (alpha 0 em todas as linhas) E a 3ª coluna tem algum pixel
/// opaco (imagem toda transparente não é slim). Layout 64×64 escalado por
/// fator inteiro (HD); dimensões fora disso ⇒ wide.
pub fn is_slim_skin_rgba(rgba: &[u8], width: u32, height: u32) -> bool {
    let Some(factor) = layout_factor(rgba, width, height) else {
        return false;
    };
    // 4ª colunas frontais: braço direito x=44+3=47 (y 20..32),
    // braço esquerdo x=36+3=39 (y 52..64). 3ª colunas: x=46 e x=38.
    let right_fourth_clear = !(20..32).any(|y| block_has_opaque(rgba, width, 47, y, factor));
    let left_fourth_clear = !(52..64).any(|y| block_has_opaque(rgba, width, 39, y, factor));
    let third_has_opaque = (20..32).any(|y| block_has_opaque(rgba, width, 46, y, factor))
        || (52..64).any(|y| block_has_opaque(rgba, width, 38, y, factor));
    right_fourth_clear && left_fourth_clear && third_has_opaque
}

/// Recorta o boneco frontal 2D (16×32) das faces frontais da camada base do
/// layout clássico 64×64 — as mesmas retas que a tabela do jogo usa
/// (`skin_face_rect_px`, wide): cabeça (8,8), torso (20,20), braço direito
/// (44,20), braço esquerdo (36,52), perna direita (4,20), perna esquerda
/// (20,52). Slim amostra só as 3 primeiras colunas do braço, encostadas no
/// torso. Camada de overlay (chapéu/jaqueta) não é composta — mesmo corte
/// da doll do jogo. Dimensões não-múltiplas de 64 ⇒ `None`.
pub fn compose_front_preview(
    rgba: &[u8],
    width: u32,
    height: u32,
    model: SkinModel,
) -> Option<(u32, u32, Vec<u8>)> {
    let factor = layout_factor(rgba, width, height)?;
    const PW: u32 = 16;
    const PH: u32 = 32;
    // (origem x, origem y, largura, altura no espaço 64×64, destino x, destino y)
    let arm_w = match model {
        SkinModel::Wide => 4,
        SkinModel::Slim => 3,
    };
    // Slim: braço de 3px encostado no torso — direito em dst x=1..4 (folga
    // transparente em x=0), esquerdo em dst x=12..15 (folga em x=15).
    let (right_arm_dst_x, left_arm_dst_x) = match model {
        SkinModel::Wide => (0, 12),
        SkinModel::Slim => (1, 12),
    };
    let regions: [(u32, u32, u32, u32, u32, u32); 6] = [
        (8, 8, 8, 8, 4, 0),                    // cabeça
        (20, 20, 8, 12, 4, 8),                 // torso
        (44, 20, arm_w, 12, right_arm_dst_x, 8), // braço direito
        (36, 52, arm_w, 12, left_arm_dst_x, 8),  // braço esquerdo
        (4, 20, 4, 12, 4, 20),                 // perna direita
        (20, 52, 4, 12, 8, 20),                // perna esquerda
    ];
    let mut out = vec![0u8; (PW * PH * 4) as usize];
    for (sx, sy, sw, sh, dx, dy) in regions {
        for row in 0..sh {
            for col in 0..sw {
                // Amostra o canto superior-esquerdo do bloco (nearest).
                let src_x = (sx + col) * factor;
                let src_y = (sy + row) * factor;
                let si = ((src_y * width + src_x) * 4) as usize;
                let di = (((dy + row) * PW + (dx + col)) * 4) as usize;
                out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
            }
        }
    }
    Some((PW, PH, out))
}

/// URL do Minotar para um nome de jogador, com validação estrita do nome
/// (1–32 caracteres `[A-Za-z0-9_]`; o charset restrito dispensa escape de URL).
pub fn minotar_url(name: &str) -> Result<String, String> {
    let name = name.trim();
    let valid = !name.is_empty()
        && name.chars().count() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        return Err(format!(
            "Nome de jogador inválido: \"{name}\". Use apenas letras, números e _ (até 32 caracteres)."
        ));
    }
    Ok(format!("https://minotar.net/skin/{name}"))
}

/// Baixa a skin do Minotar via `curl.exe` do sistema (o launcher já é
/// Windows-only — `explorer.exe` em `app.rs` — e `ureq`/`reqwest` não estão
/// na árvore; ver relatório da T6). Qualquer falha ⇒ `Err` e nenhum byte
/// é entregue ao chamador (nada é gravado).
pub fn fetch_minotar_skin(name: &str) -> Result<Vec<u8>, String> {
    let url = minotar_url(name)?;
    let output = Command::new("curl.exe")
        .args(["-fsSL", "--max-time", "20", "--max-filesize", "2097152", &url])
        .output()
        .map_err(|e| format!("Não consegui executar o curl para baixar a skin: {e}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            format!("Download da skin falhou (curl código {}).", output.status)
        } else {
            format!("Download da skin falhou: {detail}")
        });
    }
    if output.stdout.is_empty() {
        return Err("Resposta vazia do Minotar.".to_string());
    }
    validate_skin_bytes(&output.stdout)?;
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "voxel-launcher-skin-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    fn png_bytes(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(width, height, image::Rgba(color));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("encode png sintético");
        bytes
    }

    fn buffer(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
        let mut buf = vec![0u8; (w * h * 4) as usize];
        fill_rect(&mut buf, w, 0, 0, w, h, color);
        buf
    }

    fn fill_rect(buf: &mut [u8], stride: u32, x: u32, y: u32, w: u32, h: u32, c: [u8; 4]) {
        for row in y..y + h {
            for col in x..x + w {
                let i = ((row * stride + col) * 4) as usize;
                buf[i..i + 4].copy_from_slice(&c);
            }
        }
    }

    fn px(buf: &[u8], stride: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * stride + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn paths_ficam_em_resourcepacks_do_perfil() {
        let profile = Path::new("perfil");
        assert_eq!(
            skin_png_path(profile),
            profile.join("resourcepacks").join("skin.png")
        );
        assert_eq!(
            skin_model_path(profile),
            profile.join("resourcepacks").join("skin-model.txt")
        );
        assert_eq!(
            skin_resourcepacks_dir(profile),
            profile.join("resourcepacks")
        );
    }

    #[test]
    fn model_parse_tolera_caixa_espaco_e_newline() {
        assert_eq!(SkinModel::parse("slim"), SkinModel::Slim);
        assert_eq!(SkinModel::parse(" SLIM\n"), SkinModel::Slim);
        assert_eq!(SkinModel::parse("wide"), SkinModel::Wide);
        assert_eq!(SkinModel::parse("lixo"), SkinModel::Wide);
        assert_eq!(SkinModel::parse(""), SkinModel::Wide);
        assert_eq!(SkinModel::Wide.file_contents(), "wide");
        assert_eq!(SkinModel::Slim.file_contents(), "slim");
    }

    #[test]
    fn save_load_model_roundtrip_e_missing_e_wide() {
        let root = unique_temp("model");
        let profile = root.join("profiles").join("default");
        assert_eq!(load_skin_model(&profile), SkinModel::Wide);
        save_skin_model(&profile, SkinModel::Slim).expect("save slim");
        assert_eq!(load_skin_model(&profile), SkinModel::Slim);
        assert_eq!(
            std::fs::read_to_string(skin_model_path(&profile))
                .unwrap()
                .trim(),
            "slim"
        );
        save_skin_model(&profile, SkinModel::Wide).expect("save wide");
        assert_eq!(load_skin_model(&profile), SkinModel::Wide);
        cleanup(&root);
    }

    #[test]
    fn apply_remove_roundtrip_temp_profile() {
        let root = unique_temp("roundtrip");
        let profile = root.join("profiles").join("default");
        let src_dir = root.join("origem");
        std::fs::create_dir_all(&src_dir).unwrap();
        let bytes = png_bytes(64, 64, [9, 8, 7, 255]);
        let src = src_dir.join("minha-skin.png");
        std::fs::write(&src, &bytes).unwrap();

        assert_eq!(current_skin_file_name(&profile), None);
        apply_skin_png(&profile, &src, SkinModel::Slim).expect("apply slim");
        assert_eq!(std::fs::read(skin_png_path(&profile)).unwrap(), bytes);
        assert_eq!(
            std::fs::read_to_string(skin_model_path(&profile))
                .unwrap()
                .trim(),
            "slim"
        );
        assert_eq!(
            current_skin_file_name(&profile),
            Some("skin.png".to_string())
        );
        assert_eq!(load_skin_model(&profile), SkinModel::Slim);

        remove_skin(&profile).expect("remove");
        assert!(!skin_png_path(&profile).exists());
        assert!(!skin_model_path(&profile).exists());
        assert_eq!(current_skin_file_name(&profile), None);
        assert_eq!(load_skin_model(&profile), SkinModel::Wide);
        // Remover de novo não é erro.
        remove_skin(&profile).expect("remove idempotente");
        cleanup(&root);
    }

    #[test]
    fn apply_sobrescreve_par_via_temp_sem_residuos() {
        let root = unique_temp("atomic");
        let profile = root.join("profiles").join("default");
        let src_dir = root.join("origem");
        std::fs::create_dir_all(&src_dir).unwrap();

        let bytes1 = png_bytes(64, 64, [1, 1, 1, 255]);
        let src1 = src_dir.join("one.png");
        std::fs::write(&src1, &bytes1).unwrap();
        apply_skin_png(&profile, &src1, SkinModel::Wide).expect("apply wide");

        // Sobrescreve o par existente (temp + backup + rename, txt por último).
        let bytes2 = png_bytes(64, 64, [2, 2, 2, 255]);
        let src2 = src_dir.join("two.png");
        std::fs::write(&src2, &bytes2).unwrap();
        apply_skin_png(&profile, &src2, SkinModel::Slim).expect("apply slim por cima");

        assert_eq!(std::fs::read(skin_png_path(&profile)).unwrap(), bytes2);
        assert_eq!(
            std::fs::read_to_string(skin_model_path(&profile))
                .unwrap()
                .trim(),
            "slim"
        );
        // Nenhum temporário/backup sobrou em resourcepacks/.
        let dir = skin_resourcepacks_dir(&profile);
        for entry in std::fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            assert!(
                !name.contains(".tmp-") && !name.contains(".bak-"),
                "resíduo de gravação atômica: {name}"
            );
        }
        cleanup(&root);
    }

    #[test]
    fn rollback_action_tabela_verdade() {
        // (has_backup, committed) → ação
        assert_eq!(rollback_action(true, true), RollbackAction::RestoreBackup);
        assert_eq!(rollback_action(true, false), RollbackAction::RestoreBackup);
        assert_eq!(rollback_action(false, true), RollbackAction::RemoveCommitted);
        assert_eq!(rollback_action(false, false), RollbackAction::Leave);
    }

    #[test]
    fn rollback_pair_primeiro_apply_remove_png_commitado() {
        // Simula a borda: primeiro apply (sem .bak), PNG commitado e o rename
        // do txt falhou ⇒ o PNG recém-colocado sai, o par volta a ausente e
        // os temporários são limpos.
        let root = unique_temp("rollback");
        let dir = root.join("resourcepacks");
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join(SKIN_FILE);
        let model = dir.join(SKIN_MODEL_FILE);
        let png_bak = dir.join(format!("{SKIN_FILE}.bak-1"));
        let model_bak = dir.join(format!("{SKIN_MODEL_FILE}.bak-1"));
        let png_tmp = dir.join(format!("{SKIN_FILE}.tmp-1"));
        let model_tmp = dir.join(format!("{SKIN_MODEL_FILE}.tmp-1"));

        std::fs::write(&png, "png-novo").unwrap();
        std::fs::write(&png_tmp, "tmp").unwrap();
        std::fs::write(&model_tmp, "tmp").unwrap();
        rollback_pair(&png, &png_bak, &model, &model_bak, &png_tmp, &model_tmp, true, false);
        assert!(!png.exists(), "png commitado sem backup deve ser removido");
        assert!(!model.exists());
        assert!(!png_tmp.exists() && !model_tmp.exists());

        // Com backup, o rollback restaura o conteúdo anterior (par intacto).
        std::fs::write(&png, "png-novo2").unwrap();
        std::fs::write(&png_bak, "png-antigo").unwrap();
        std::fs::write(&model_tmp, "tmp").unwrap();
        rollback_pair(&png, &png_bak, &model, &model_bak, &png_tmp, &model_tmp, true, false);
        assert_eq!(std::fs::read_to_string(&png).unwrap(), "png-antigo");
        assert!(!png_bak.exists() && !model_tmp.exists());
        cleanup(&root);
    }

    #[test]
    fn apply_invalido_nao_escreve_nem_sobrescreve() {
        let root = unique_temp("invalid");
        let profile = root.join("profiles").join("default");
        let src_dir = root.join("origem");
        std::fs::create_dir_all(&src_dir).unwrap();

        // Arquivo que não é PNG: nada gravado.
        let bad = src_dir.join("bad.png");
        std::fs::write(&bad, b"isto nao e um png").unwrap();
        assert!(apply_skin_png(&profile, &bad, SkinModel::Slim).is_err());
        assert!(!skin_png_path(&profile).exists());
        assert!(!skin_model_path(&profile).exists());

        // PNG 32×32 (dimensão errada): nada gravado.
        let small = src_dir.join("small.png");
        std::fs::write(&small, png_bytes(32, 32, [1, 2, 3, 255])).unwrap();
        assert!(apply_skin_png(&profile, &small, SkinModel::Slim).is_err());
        assert!(!skin_png_path(&profile).exists());

        // Skin boa wide aplicada; tentativa corrompida slim preserva tudo.
        let good = src_dir.join("good.png");
        let good_bytes = png_bytes(64, 64, [5, 5, 5, 255]);
        std::fs::write(&good, &good_bytes).unwrap();
        apply_skin_png(&profile, &good, SkinModel::Wide).expect("apply wide");
        assert!(apply_skin_png(&profile, &bad, SkinModel::Slim).is_err());
        assert_eq!(std::fs::read(skin_png_path(&profile)).unwrap(), good_bytes);
        assert_eq!(
            std::fs::read_to_string(skin_model_path(&profile))
                .unwrap()
                .trim(),
            "wide"
        );

        // Arquivo de origem inexistente: erro, sem tocar no destino.
        let missing = src_dir.join("nao-existe.png");
        assert!(apply_skin_png(&profile, &missing, SkinModel::Slim).is_err());
        assert_eq!(std::fs::read(skin_png_path(&profile)).unwrap(), good_bytes);
        cleanup(&root);
    }

    #[test]
    fn validate_skin_bytes_aceita_64_e_hd_rejeita_legado_e_lixo() {
        assert_eq!(
            validate_skin_bytes(&png_bytes(64, 64, [0, 0, 0, 255])),
            Ok((64, 64))
        );
        assert_eq!(
            validate_skin_bytes(&png_bytes(128, 128, [0, 0, 0, 255])),
            Ok((128, 128))
        );
        assert!(validate_skin_bytes(&png_bytes(64, 32, [0, 0, 0, 255])).is_err());
        assert!(validate_skin_bytes(&png_bytes(32, 32, [0, 0, 0, 255])).is_err());
        assert!(validate_skin_bytes(b"junk").is_err());
        assert!(validate_skin_bytes(&[]).is_err());
    }

    #[test]
    fn classify_skin_dimensions_cobre_64_e_64x32() {
        assert_eq!(classify_skin_dimensions(64, 64), SkinDimensions::Modern);
        assert_eq!(classify_skin_dimensions(128, 128), SkinDimensions::Hd(128));
        assert_eq!(classify_skin_dimensions(256, 256), SkinDimensions::Hd(256));
        assert_eq!(
            classify_skin_dimensions(64, 32),
            SkinDimensions::Legacy64x32,
            "64×32 é o layout legado (não aplicável ao layout 64×64)"
        );
        for (w, h) in [(32, 32), (64, 16), (65, 65), (128, 64), (0, 0)] {
            assert_eq!(
                classify_skin_dimensions(w, h),
                SkinDimensions::Invalid { width: w, height: h },
                "{w}×{h}"
            );
        }
    }

    #[test]
    fn preview_recorta_regioes_frontais_wide() {
        let (w, h) = (64u32, 64u32);
        let mut buf = buffer(w, h, [10, 10, 10, 255]);
        // Segmentos vizinhos com cor distinta: se o recorte errar 1px, pega eles.
        fill_rect(&mut buf, w, 0, 8, 8, 8, [1, 1, 1, 255]); // cabeça: Left
        fill_rect(&mut buf, w, 8, 8, 8, 8, [200, 0, 0, 255]); // cabeça: Front
        fill_rect(&mut buf, w, 28, 20, 4, 12, [2, 2, 2, 255]); // torso: Right
        fill_rect(&mut buf, w, 20, 20, 8, 12, [0, 200, 0, 255]); // torso: Front
        // Braço direito frontal (44..48,20..32): uma cor por coluna.
        let arm_cols = [[11, 0, 0, 255], [22, 0, 0, 255], [33, 0, 0, 255], [44, 0, 0, 255]];
        for (i, c) in arm_cols.iter().enumerate() {
            fill_rect(&mut buf, w, 44 + i as u32, 20, 1, 12, *c);
        }
        // Braço esquerdo frontal (36..40,52..64).
        let larm_cols = [[55, 0, 0, 255], [66, 0, 0, 255], [77, 0, 0, 255], [88, 0, 0, 255]];
        for (i, c) in larm_cols.iter().enumerate() {
            fill_rect(&mut buf, w, 36 + i as u32, 52, 1, 12, *c);
        }
        fill_rect(&mut buf, w, 4, 20, 4, 12, [0, 0, 200, 255]); // perna dir.: Front
        fill_rect(&mut buf, w, 20, 52, 4, 12, [200, 200, 0, 255]); // perna esq.: Front

        let (pw, ph, out) =
            compose_front_preview(&buf, w, h, SkinModel::Wide).expect("preview wide");
        assert_eq!((pw, ph), (16, 32));
        assert_eq!(out.len(), 16 * 32 * 4);
        // Cabeça: dst (4..12, 0..8), cantos inclusos.
        assert_eq!(px(&out, pw, 4, 0), [200, 0, 0, 255]);
        assert_eq!(px(&out, pw, 11, 7), [200, 0, 0, 255]);
        // Torso: dst (4..12, 8..20).
        assert_eq!(px(&out, pw, 5, 10), [0, 200, 0, 255]);
        // Braços wide: 4 colunas, à esquerda (dir.) e à direita (esq.) do torso.
        assert_eq!(px(&out, pw, 0, 10), arm_cols[0]);
        assert_eq!(px(&out, pw, 3, 10), arm_cols[3]);
        assert_eq!(px(&out, pw, 12, 10), larm_cols[0]);
        assert_eq!(px(&out, pw, 15, 10), larm_cols[3]);
        // Pernas: dst (4..8 e 8..12, 20..32).
        assert_eq!(px(&out, pw, 4, 25), [0, 0, 200, 255]);
        assert_eq!(px(&out, pw, 8, 25), [200, 200, 0, 255]);
        assert_eq!(px(&out, pw, 11, 31), [200, 200, 0, 255]);
    }

    #[test]
    fn preview_slim_usa_3_colunas_encostadas_no_torso() {
        let (w, h) = (64u32, 64u32);
        let mut buf = buffer(w, h, [10, 10, 10, 255]);
        let arm_cols = [[11, 0, 0, 255], [22, 0, 0, 255], [33, 0, 0, 255], [44, 0, 0, 255]];
        for (i, c) in arm_cols.iter().enumerate() {
            fill_rect(&mut buf, w, 44 + i as u32, 20, 1, 12, *c);
        }
        let larm_cols = [[55, 0, 0, 255], [66, 0, 0, 255], [77, 0, 0, 255], [88, 0, 0, 255]];
        for (i, c) in larm_cols.iter().enumerate() {
            fill_rect(&mut buf, w, 36 + i as u32, 52, 1, 12, *c);
        }

        let (pw, _ph, out) =
            compose_front_preview(&buf, w, h, SkinModel::Slim).expect("preview slim");
        // Braço direito slim: dst x=0 transparente, x=1..4 = colunas 44..47 da fonte.
        assert_eq!(px(&out, pw, 0, 10), [0, 0, 0, 0]);
        assert_eq!(px(&out, pw, 1, 10), arm_cols[0]);
        assert_eq!(px(&out, pw, 2, 10), arm_cols[1]);
        assert_eq!(px(&out, pw, 3, 10), arm_cols[2]);
        // Braço esquerdo slim: dst x=12..15 = colunas 36..39 (3px encostado no torso).
        assert_eq!(px(&out, pw, 12, 10), larm_cols[0]);
        assert_eq!(px(&out, pw, 14, 10), larm_cols[2]);
        assert_eq!(px(&out, pw, 15, 10), [0, 0, 0, 0]);
    }

    #[test]
    fn preview_dimensoes_invalidas_e_none() {
        let buf = buffer(32, 32, [0, 0, 0, 255]);
        assert!(compose_front_preview(&buf, 32, 32, SkinModel::Wide).is_none());
        let buf = buffer(64, 32, [0, 0, 0, 255]);
        assert!(compose_front_preview(&buf, 64, 32, SkinModel::Wide).is_none());
        assert!(compose_front_preview(&[], 64, 64, SkinModel::Wide).is_none());
    }

    #[test]
    fn slim_detection_regra_das_duas_colunas() {
        let (w, h) = (64u32, 64u32);
        let opaque = [255, 255, 255, 255];
        let clear_alpha = [255, 255, 255, 0];

        // Wide: tudo opaco ⇒ não slim.
        let buf = buffer(w, h, opaque);
        assert!(!is_slim_skin_rgba(&buf, w, h));

        // Slim: 4ª coluna frontal dos dois braços transparente.
        let mut buf = buffer(w, h, opaque);
        fill_rect(&mut buf, w, 47, 20, 1, 12, clear_alpha); // braço dir.: x=47
        fill_rect(&mut buf, w, 39, 52, 1, 12, clear_alpha); // braço esq.: x=39
        assert!(is_slim_skin_rgba(&buf, w, h));

        // Só um braço limpo ⇒ wide (a regra exige os dois).
        let mut buf = buffer(w, h, opaque);
        fill_rect(&mut buf, w, 47, 20, 1, 12, clear_alpha);
        assert!(!is_slim_skin_rgba(&buf, w, h));

        // Tudo transparente ⇒ wide (sem pixel opaco na 3ª coluna).
        let buf = buffer(w, h, clear_alpha);
        assert!(!is_slim_skin_rgba(&buf, w, h));

        // Dimensões fora do layout ⇒ wide, sem panic.
        let buf = buffer(32, 32, opaque);
        assert!(!is_slim_skin_rgba(&buf, 32, 32));
        assert!(!is_slim_skin_rgba(&[], 64, 64));
    }

    #[test]
    fn minotar_url_valida_nome() {
        assert_eq!(
            minotar_url("Steve_1").expect("nome válido"),
            "https://minotar.net/skin/Steve_1"
        );
        assert_eq!(
            minotar_url("  abc123  ").expect("trim"),
            "https://minotar.net/skin/abc123"
        );
        for bad in ["", "   ", "a b", "../x", "a/b", "a\\b", "nome!", "é"] {
            assert!(minotar_url(bad).is_err(), "esperado erro para {bad:?}");
        }
        assert!(minotar_url(&"a".repeat(33)).is_err());
        assert!(minotar_url(&"a".repeat(32)).is_ok());
    }
}
