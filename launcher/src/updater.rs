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
    pub assets: Vec<ReleaseAsset>,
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

fn curl_config(token: &str) -> String {
    let mut cfg = String::from(
        "header = \"Accept: application/vnd.github+json\"\n\
         header = \"X-GitHub-Api-Version: 2022-11-28\"\n",
    );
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
fn run_curl(url: &str, token: &str, dest: Option<&Path>) -> Result<Vec<u8>, String> {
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
        let _ = stdin.write_all(curl_config(token).as_bytes());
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
    let api = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let body = run_curl(&api, token, None).map_err(|e| {
        if token.trim().is_empty() {
            format!("{e} — repositório privado: defina o token nas Configurações do launcher")
        } else {
            e
        }
    })?;
    let text =
        String::from_utf8(body).map_err(|_| "resposta da API não é UTF-8".to_string())?;
    let rel = parse_release_json(&text)
        .ok_or_else(|| "resposta da API sem tag/assets".to_string())?;
    if !is_newer(&rel.tag_name, &local) {
        return Ok(UpdateOutcome::UpToDate { version: local });
    }
    let exe_asset = pick_asset(&rel, EXE_ASSET)
        .ok_or_else(|| format!("release {} sem {EXE_ASSET}", rel.tag_name))?;
    // SHA esperado: digest do asset, ou o SHA256SUMS.txt da release.
    let expected = match exe_asset.digest.as_deref() {
        Some(d) if d.strip_prefix("sha256:").is_some() => {
            d["sha256:".len()..].to_lowercase()
        }
        _ => {
            let sums = pick_asset(&rel, SUMS_ASSET)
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
            to: rel.tag_name,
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
