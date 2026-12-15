//! Updater do jogo via GitHub Releases (repo privado).
//!
//! Fluxo: consulta `releases/latest` da API do GitHub, compara a tag com a
//! versão do snapshot selecionado, baixa `voxel-skeleton.exe` (+ verificação
//! SHA-256 pelo digest do asset ou pelo `SHA256SUMS.txt`), e só então troca o
//! exe no disco — com backup `.bak` do anterior. O download nunca substitui
//! nada sem checksum conferindo.
//!
//! Segurança: o token (PAT fine-grained, somente leitura) nunca vai no git —
//! vem de `VOXEL_GITHUB_TOKEN` ou do campo `github_token` do
//! `launcher-settings.json` (arquivo local, fora do repo). A rede usa o
//! `curl.exe` do próprio Windows, com o header de autorização passado pela
//! config via stdin (nunca na linha de comando/processo).

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sha2::{Digest, Sha256};

use crate::manifest::VersionEntry;

/// Repositório (dono/nome) que publica as releases do jogo.
pub const REPO: &str = "henriquejsdev/voxel-skeleton";
/// Nome do asset do exe do jogo em cada release.
pub const EXE_ASSET: &str = "voxel-skeleton.exe";
/// Nome do asset de somas SHA-256 em cada release.
pub const SUMS_ASSET: &str = "SHA256SUMS.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// A release mais nova não é mais nova que o snapshot local.
    UpToDate { version: String },
    /// Exe substituído (com backup `.bak` do anterior ao lado).
    Updated { from: String, to: String },
    /// Snapshot novo baixado do GitHub para `versions/<tag>/`.
    Downloaded { tag: String },
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    #[serde(default)]
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
    /// `sha256:<hex>` quando a API informa o digest do asset.
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

/// Parseia o JSON de `GET /repos/{repo}/releases` (lista, incl. prereleases).
pub fn parse_release_list_json(text: &str) -> Option<Vec<ReleaseInfo>> {
    serde_json::from_str(text).ok()
}

/// A release "mais nova" da lista: maior `version_key`, desempate
/// lexicográfico. Nossas releases são prereleases — por isso nada de
/// `/releases/latest` (que só enxerga estáveis).
pub fn newest_release(list: &[ReleaseInfo]) -> Option<&ReleaseInfo> {
    list.iter().max_by(|a, b| {
        version_key(&a.tag_name)
            .cmp(&version_key(&b.tag_name))
            .then_with(|| norm(&a.tag_name).cmp(norm(&b.tag_name)))
    })
}

/// Lista todas as releases do repo (página única, 100 itens basta aqui).
pub fn list_releases(token: &str) -> Result<Vec<ReleaseInfo>, String> {
    let api = format!("https://api.github.com/repos/{REPO}/releases?per_page=100");
    let body = run_curl(&api, token, None)?;
    let text = String::from_utf8(body).map_err(|_| "resposta da API não é UTF-8".to_string())?;
    parse_release_list_json(&text).ok_or_else(|| "resposta da API sem releases".to_string())
}

/// Extrai as tags de release do HTML público de `/releases`
/// (fallback sem API: IPs compartilhados esgotam o rate-limit de
/// 60/h sem token, mas a página HTML não tem esse teto).
pub fn scrape_release_tags(html: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    let needle = "/releases/tag/";
    let mut rest = html;
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        let end = after
            .find(|c: char| c == '"' || c == '<' || c == '/' || c == '?' || c.is_whitespace())
            .unwrap_or(after.len());
        let tag = &after[..end];
        if !tag.is_empty() && !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
            if tags.len() >= 30 {
                break;
            }
        }
        rest = &after[end..];
    }
    tags
}

/// GET simples sem a config da API (página HTML pública).
fn run_curl_plain(url: &str) -> Result<Vec<u8>, String> {
    let out = Command::new("curl.exe")
        .args(["-sS", "-f", "-L", "-m", "60"])
        .arg(url)
        .output()
        .map_err(|e| format!("curl indisponível ({e})"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("curl falhou ({err})"));
    }
    Ok(out.stdout)
}

/// Índice de releases para o boot/download: API primeiro (com token
/// o teto sobe para 5000/h); se ela falhar (rate-limit/rede), raspa
/// a página pública de releases e monta os assets por URL direta —
/// o download do exe em si nunca usa a API.
pub fn fetch_release_index(token: &str) -> Result<Vec<ReleaseInfo>, String> {
    match list_releases(token) {
        Ok(list) if !list.is_empty() => Ok(list),
        Ok(_) => scrape_release_index(),
        Err(_) => scrape_release_index(),
    }
}

fn scrape_release_index() -> Result<Vec<ReleaseInfo>, String> {
    let url = format!("https://github.com/{REPO}/releases");
    let body = run_curl_plain(&url)?;
    let html = String::from_utf8_lossy(&body).into_owned();
    let tags = scrape_release_tags(&html);
    if tags.is_empty() {
        return Err("não achei releases na página do GitHub".to_string());
    }
    Ok(tags
        .iter()
        .map(|tag| ReleaseInfo {
            tag_name: tag.clone(),
            prerelease: true,
            published_at: None,
            assets: vec![
                ReleaseAsset {
                    name: EXE_ASSET.to_string(),
                    browser_download_url: format!(
                        "https://github.com/{REPO}/releases/download/{tag}/{EXE_ASSET}"
                    ),
                    size: None,
                    digest: None,
                },
                ReleaseAsset {
                    name: SUMS_ASSET.to_string(),
                    browser_download_url: format!(
                        "https://github.com/{REPO}/releases/download/{tag}/{SUMS_ASSET}"
                    ),
                    size: None,
                    digest: None,
                },
            ],
        })
        .collect())
}

/// Data de hoje (AAA-MM-DD) a partir do relógio do sistema —
/// fallback quando a release não traz `published_at` (scrape).
pub fn today_ymd() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    // Algoritmo civil_from_days (Howard Hinnant).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Parseia o JSON de `GET /repos/{repo}/releases/latest`.
pub fn parse_release_json(text: &str) -> Option<ReleaseInfo> {
    serde_json::from_str(text).ok()
}

/// Escolhe o asset pelo nome exato.
pub fn pick_asset<'a>(rel: &'a ReleaseInfo, name: &str) -> Option<&'a ReleaseAsset> {
    rel.assets.iter().find(|a| a.name == name)
}

/// Normaliza para comparação: trim + remove o `v` inicial das tags.
fn norm(v: &str) -> &str {
    v.trim().trim_start_matches('v')
}

/// Chave numérica da versão: segmentos numéricos iniciais separados por `.`
/// (`v0.12.1-visual-parity` → `[0, 12, 1]`). Para no primeiro segmento sem
/// dígitos ou com sufixo não-numérico.
pub fn version_key(v: &str) -> Vec<u64> {
    let s = norm(v);
    let mut out = Vec::new();
    for part in s.split('.') {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            break;
        }
        match digits.parse::<u64>() {
            Ok(n) => out.push(n),
            Err(_) => break,
        }
        if digits.len() < part.len() {
            break; // sufixo não-numérico: fim da parte numérica
        }
    }
    out
}

/// `remote` é mais novo que `local`? Compara as chaves numéricas; empatando,
/// o desempate é lexicográfico sobre a string normalizada (determinístico).
pub fn is_newer(remote: &str, local: &str) -> bool {
    let a = version_key(remote);
    let b = version_key(local);
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    let (r, l) = (norm(remote), norm(local));
    r != l && r > l
}

/// Extrai o SHA-256 (hex minúsculo) de `filename` num texto de somas no
/// formato `<hash>  nome` / `<hash> *nome` (estilo `sha256sum`).
pub fn expected_sha_for(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let (hash, name) = (parts.next()?, parts.next()?);
        let name = name.strip_prefix('*').unwrap_or(name);
        if name == filename {
            return Some(hash.to_lowercase());
        }
    }
    None
}

/// SHA-256 em hex de um slice.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

/// SHA-256 em hex de um arquivo (leitura em blocos, sem carregar o binário).
pub fn sha256_of_file(path: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Config do curl via stdin. Com `api=true` manda os headers da API
/// do GitHub; downloads de asset (`browser_download_url`) NÃO podem
/// levar `Accept: application/vnd.github+json` — o GitHub responde
/// 404 em vez do redirect pro storage (verificado ao vivo).
fn curl_config(token: &str, api: bool) -> String {
    let mut cfg = String::new();
    if api {
        cfg.push_str(
            "header = \"Accept: application/vnd.github+json\"\n\
             header = \"X-GitHub-Api-Version: 2022-11-28\"\n",
        );
    }
    let token = token.trim();
    if !token.is_empty() {
        cfg.push_str(&format!("header = \"Authorization: Bearer {token}\"\n"));
    }
    cfg
}

fn spawn_curl(
    prog: &str,
    url: &str,
    dest: Option<&Path>,
) -> std::io::Result<std::process::Child> {
    let mut cmd = Command::new(prog);
    cmd.arg("-sS").arg("-f").arg("-L").arg("--config").arg("-");
    match dest {
        Some(d) => {
            cmd.arg("-o").arg(d);
        }
        None => {
            cmd.arg("-o").arg("-");
        }
    }
    cmd.arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.spawn()
}

/// GET via `curl.exe` (fallback `curl`). Com `dest`, grava no arquivo;
/// sem `dest`, devolve o corpo. A config (com o token) vai pela stdin.
/// `api=true` só para endpoints `api.github.com` (ver `curl_config`).
fn run_curl(url: &str, token: &str, dest: Option<&Path>) -> Result<Vec<u8>, String> {
    run_curl_mode(url, token, dest, url.contains("api.github.com"))
}

fn run_curl_mode(
    url: &str,
    token: &str,
    dest: Option<&Path>,
    api: bool,
) -> Result<Vec<u8>, String> {
    let mut child = match spawn_curl("curl.exe", url, dest).or_else(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            spawn_curl("curl", url, dest)
        } else {
            Err(e)
        }
    }) {
        Ok(c) => c,
        Err(e) => {
            return Err(format!(
                "curl indisponível ({e}) — o Windows 10+ inclui curl.exe"
            ));
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_config(token, api).as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl não terminou: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("curl falhou ({err})"));
    }
    Ok(out.stdout)
}

fn local_version(entry: &VersionEntry) -> String {
    entry
        .manifest
        .version
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| entry.dir_name.clone())
}

/// Verifica a release mais nova e, havendo versão maior, baixa o exe para o
/// snapshot `entry`, confere o SHA-256 e só então substitui (com backup).
/// Erros viram texto (nunca panic): a camada de UI só exibe.
pub fn check_and_update(token: &str, entry: &VersionEntry) -> Result<UpdateOutcome, String> {
    let local = local_version(entry);
    // Nossas releases são prereleases: `/releases/latest` as ignora,
    // então listamos tudo e escolhemos a maior pela chave numérica.
    let list = fetch_release_index(token).map_err(|e| {
        if token.trim().is_empty() {
            format!("{e} — repositório privado: defina o token nas Configurações do launcher")
        } else {
            e
        }
    })?;
    let rel = newest_release(&list)
        .ok_or_else(|| "nenhuma release encontrada no repo".to_string())?;
    if !is_newer(&rel.tag_name, &local) {
        return Ok(UpdateOutcome::UpToDate { version: local });
    }
    let exe_asset = pick_asset(rel, EXE_ASSET)
        .ok_or_else(|| format!("release {} sem {EXE_ASSET}", rel.tag_name))?;
    // SHA esperado: digest do asset, ou o SHA256SUMS.txt da release.
    let expected = match exe_asset.digest.as_deref() {
        Some(d) if d.strip_prefix("sha256:").is_some() => {
            d["sha256:".len()..].to_lowercase()
        }
        _ => {
            let sums = pick_asset(rel, SUMS_ASSET)
                .ok_or_else(|| format!("release {} sem digest nem {SUMS_ASSET}", rel.tag_name))?;
            let sums_body = run_curl(&sums.browser_download_url, token, None)?;
            let sums_text = String::from_utf8(sums_body)
                .map_err(|_| "SHA256SUMS.txt não é UTF-8".to_string())?;
            expected_sha_for(&sums_text, EXE_ASSET)
                .ok_or_else(|| format!("{SUMS_ASSET} sem linha para {EXE_ASSET}"))?
        }
    };
    let tmp: PathBuf = entry.dir.join(".update-download.tmp.exe");
    let _ = fs::remove_file(&tmp);
    run_curl(&exe_asset.browser_download_url, token, Some(&tmp))?;
    if let Some(sz) = exe_asset.size {
        if sz > 0 {
            let actual = fs::metadata(&tmp)
                .map(|m| m.len())
                .map_err(|e| format!("lendo download: {e}"))?;
            if actual != sz {
                let _ = fs::remove_file(&tmp);
                return Err(format!(
                    "tamanho confere mal ({actual} != {sz}) — download descartado"
                ));
            }
        }
    }
    let got = sha256_of_file(&tmp).map_err(|e| format!("lendo download: {e}"))?;
    if got != expected {
        let _ = fs::remove_file(&tmp);
        return Err("SHA-256 não confere — download descartado, exe atual intacto".to_string());
    }
    let dest = &entry.exe_path;
    let backup = PathBuf::from(format!("{}.bak", dest.display()));
    if dest.is_file() {
        fs::copy(dest, &backup).map_err(|e| format!("backup do exe atual falhou: {e}"))?;
    }
    match fs::rename(&tmp, dest) {
        Ok(()) => Ok(UpdateOutcome::Updated {
            from: local,
            to: rel.tag_name.clone(),
        }),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(format!(
                "falha ao instalar ({e}) — backup em {}",
                backup.display()
            ))
        }
    }
}

/// SHA-256 esperado do exe de uma release: digest do asset da API,
/// ou o `SHA256SUMS.txt` publicado (fallback).
pub fn release_exe_sha(token: &str, rel: &ReleaseInfo) -> Result<String, String> {
    let exe_asset = pick_asset(rel, EXE_ASSET)
        .ok_or_else(|| format!("release {} sem {EXE_ASSET}", rel.tag_name))?;
    if let Some(d) = exe_asset.digest.as_deref() {
        if let Some(hex) = d.strip_prefix("sha256:") {
            return Ok(hex.to_lowercase());
        }
    }
    let sums = pick_asset(rel, SUMS_ASSET)
        .ok_or_else(|| format!("release {} sem digest nem {SUMS_ASSET}", rel.tag_name))?;
    let body = run_curl(&sums.browser_download_url, token, None)?;
    let text = String::from_utf8(body).map_err(|_| "SHA256SUMS.txt não é UTF-8".to_string())?;
    expected_sha_for(&text, EXE_ASSET)
        .ok_or_else(|| format!("{SUMS_ASSET} sem linha para {EXE_ASSET}"))
}

/// Grava `manifest.json` mínimo de um snapshot baixado do GitHub —
/// o suficiente para o launcher listar a versão (o resto do
/// manifesto rico fica no repo; este é só o cartão de visita local).
pub fn write_snapshot_manifest(
    dir: &Path,
    rel: &ReleaseInfo,
    sha_hex_lower: &str,
    bytes: u64,
) -> Result<(), String> {
    let version = rel.tag_name.trim().trim_start_matches('v').to_string();
    let date = rel
        .published_at
        .as_deref()
        .and_then(|p| p.get(..10))
        .map(str::to_string)
        .unwrap_or_else(today_ymd);
    let manifest = serde_json::json!({
        "name": "voxel-skeleton",
        "version": version,
        "snapshot_date": date,
        "binary": {
            "file": EXE_ASSET,
            "sha256": sha_hex_lower.to_uppercase(),
            "bytes": bytes,
        },
        "default_seed": 1337,
        "mechanics": [
            format!("Baixado pelo launcher da release {} do GitHub.", rel.tag_name)
        ],
        "scope_notes": [
            "Manifesto mínimo gerado pelo launcher no download; o manifesto completo da versão está no repo."
        ],
    });
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(dir.join("manifest.json"), text).map_err(|e| format!("gravando manifest.json: {e}"))
}

/// Baixa o exe de `rel` para `versions_dir/<tag>/` (snapshot novo,
/// sem tocar nos existentes), confere tamanho + SHA-256 e grava
/// `SHA256SUMS.txt` + `manifest.json` mínimos. Se o snapshot já
/// existe com exe, devolve o caminho sem baixar de novo.
pub fn download_snapshot(
    token: &str,
    versions_dir: &Path,
    rel: &ReleaseInfo,
) -> Result<PathBuf, String> {
    let tag = rel.tag_name.trim().to_string();
    let dir = versions_dir.join(&tag);
    let exe = dir.join(EXE_ASSET);
    if exe.is_file() {
        return Ok(dir);
    }
    let asset = pick_asset(rel, EXE_ASSET)
        .ok_or_else(|| format!("release {tag} sem {EXE_ASSET}"))?
        .clone();
    let expected = release_exe_sha(token, rel)?;
    fs::create_dir_all(&dir).map_err(|e| format!("criando {tag}: {e}"))?;
    let tmp = dir.join(".download.tmp.exe");
    let _ = fs::remove_file(&tmp);
    if let Err(e) = run_curl(&asset.browser_download_url, token, Some(&tmp)) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Some(sz) = asset.size {
        if sz > 0 {
            let actual = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
            if actual != sz {
                let _ = fs::remove_file(&tmp);
                return Err(format!(
                    "tamanho confere mal ({actual} != {sz}) — download descartado"
                ));
            }
        }
    }
    let got = sha256_of_file(&tmp).map_err(|e| format!("lendo download: {e}"))?;
    if got != expected {
        let _ = fs::remove_file(&tmp);
        return Err("SHA-256 não confere — download descartado".to_string());
    }
    fs::rename(&tmp, &exe).map_err(|e| format!("instalando exe: {e}"))?;
    let bytes = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    fs::write(
        dir.join("SHA256SUMS.txt"),
        format!("{}  {EXE_ASSET}\n", expected.to_uppercase()),
    )
    .map_err(|e| format!("gravando SHA256SUMS.txt: {e}"))?;
    write_snapshot_manifest(&dir, rel, &expected, bytes)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "tag_name": "v0.13.0",
        "assets": [
            {"name": "voxel-skeleton.exe", "browser_download_url": "https://x/exe",
             "size": 123, "digest": "sha256:AB12"},
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://x/sums", "size": 9}
        ]
    }"#;

    #[test]
    fn version_key_parses_numeric_prefix() {
        assert_eq!(version_key("v0.12.1-visual-parity"), vec![0, 12, 1]);
        assert_eq!(version_key("0.13.0"), vec![0, 13, 0]);
        assert_eq!(version_key("1"), vec![1]);
        assert!(version_key("abc").is_empty());
    }

    #[test]
    fn is_newer_compares_numerically_then_lexically() {
        assert!(is_newer("v0.13.0", "0.12.1-visual-parity"));
        assert!(!is_newer("0.12.1-visual-parity", "v0.13.0"));
        assert!(!is_newer("v0.12.1-visual-parity", "0.12.1-visual-parity"));
        assert!(!is_newer("0.12.1", "0.12.1"));
        assert!(is_newer("0.12.1-visual-parity", "0.12.1"));
        assert!(is_newer("v1", "0.99.99"));
    }

    #[test]
    fn parse_release_and_pick_assets() {
        let rel = parse_release_json(SAMPLE).expect("parse");
        assert_eq!(rel.tag_name, "v0.13.0");
        let exe = pick_asset(&rel, EXE_ASSET).expect("exe asset");
        assert_eq!(exe.size, Some(123));
        assert_eq!(exe.digest.as_deref(), Some("sha256:AB12"));
        assert!(pick_asset(&rel, SUMS_ASSET).is_some());
        assert!(pick_asset(&rel, "nada.exe").is_none());
        assert!(parse_release_json("not json").is_none());
    }

    #[test]
    fn expected_sha_for_handles_both_separators() {
        let sums = "AB12  voxel-skeleton.exe\ncd34 *outro.exe\n";
        assert_eq!(
            expected_sha_for(sums, "voxel-skeleton.exe").as_deref(),
            Some("ab12")
        );
        assert_eq!(expected_sha_for(sums, "outro.exe").as_deref(), Some("cd34"));
        assert!(expected_sha_for(sums, "falta.exe").is_none());
    }

    #[test]
    fn newest_release_picks_prerelease_by_version_key() {
        let list = parse_release_list_json(
            r#"[
                {"tag_name":"v1.0.0-beta.4b-caveblocks","prerelease":true,"published_at":"2026-12-15T00:00:00Z","assets":[]},
                {"tag_name":"v1.0.0-beta.5-caves","prerelease":true,"published_at":"2026-12-15T01:00:00Z","assets":[]},
                {"tag_name":"v1.0.0-beta.3-density","prerelease":true,"assets":[]}
            ]"#,
        )
        .expect("parse list");
        let newest = newest_release(&list).expect("newest");
        assert_eq!(newest.tag_name, "v1.0.0-beta.5-caves");
        assert!(newest_release(&[]).is_none());
        // Beta.5 é mais nova que a beta.4b local (chave [1,0,0] empata,
        // desempate lexicográfico decide).
        assert!(is_newer("v1.0.0-beta.5-caves", "1.0.0-beta.4b-caveblocks"));
        assert!(!is_newer("v1.0.0-beta.5-caves", "v1.0.0-beta.5-caves"));
    }

    #[test]
    fn scrape_release_tags_extracts_and_dedupes() {
        let html = r#"<a href="/henriquejsdev/voxel-skeleton/releases/tag/v1.0.0-beta.5-caves">x</a>
        <a href="/henriquejsdev/voxel-skeleton/releases/tag/v1.0.0-beta.4b-caveblocks">y</a>
        <a href="/henriquejsdev/voxel-skeleton/releases/tag/v1.0.0-beta.5-caves">dup</a>"#;
        assert_eq!(
            scrape_release_tags(html),
            vec!["v1.0.0-beta.5-caves", "v1.0.0-beta.4b-caveblocks"]
        );
        assert!(scrape_release_tags("<html>nada</html>").is_empty());
    }

    #[test]
    fn today_ymd_is_sane() {
        let t = today_ymd();
        assert_eq!(t.len(), 10, "today: {t}");
        assert!(t.starts_with("20"), "today: {t}");
    }

    #[test]
    fn snapshot_manifest_roundtrips_through_manifest_parser() {
        let tmp = std::env::temp_dir().join(format!(
            "voxel-snapshot-manifest-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&tmp).unwrap();
        let rel = ReleaseInfo {
            tag_name: "v9.9.9-test".to_string(),
            prerelease: true,
            published_at: Some("2026-12-15T10:00:00Z".to_string()),
            assets: Vec::new(),
        };
        write_snapshot_manifest(&tmp, &rel, "abcd1234", 42).unwrap();
        let text = fs::read_to_string(tmp.join("manifest.json")).unwrap();
        let m = crate::manifest::parse_manifest(&text).expect("manifest parses");
        assert_eq!(m.version.as_deref(), Some("9.9.9-test"));
        assert_eq!(m.snapshot_date.as_deref(), Some("2026-12-15"));
        assert_eq!(m.binary.sha256.as_deref(), Some("ABCD1234"));
        assert_eq!(m.binary.bytes, Some(42));
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Downloads a real snapshot from GitHub into a temp versions/
    /// dir (network + public repo). Ignored by default; run with
    /// `cargo test -- --ignored live_download`.
    #[test]
    #[ignore]
    fn live_download_newest_snapshot() {
        let token = std::env::var("VOXEL_GITHUB_TOKEN").unwrap_or_default();
        let tmp = std::env::temp_dir().join(format!(
            "voxel-live-download-test-{}",
            std::process::id()
        ));
        let versions_dir = tmp.join("versions");
        fs::create_dir_all(&versions_dir).unwrap();
        let list = fetch_release_index(&token).expect("list releases");
        let rel = newest_release(&list).expect("newest release").clone();
        let dir = download_snapshot(&token, &versions_dir, &rel).expect("download snapshot");
        let exe = dir.join(EXE_ASSET);
        assert!(exe.is_file(), "exe at {}", exe.display());
        let m = crate::manifest::load_manifest(&dir.join("manifest.json"))
            .expect("downloaded manifest parses");
        assert_eq!(
            m.version.as_deref(),
            Some(rel.tag_name.trim().trim_start_matches('v'))
        );
        assert_eq!(m.binary.bytes, Some(fs::metadata(&exe).unwrap().len()));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
