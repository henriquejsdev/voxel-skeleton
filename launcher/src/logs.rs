//! Logs de execução do jogo: formato em disco, parsing, classificação e
//! nomes de arquivo com timestamp.
//!
//! Cada execução do jogo ganha um `.txt` novo em `logs/` (na raiz descoberta)
//! com uma linha por linha de saída:
//!
//! ```text
//! [14:03:22] [out] adapter-candidate: AdapterInfo { ... }
//! [14:03:23] [err] wgpu uncaptured error: ...
//! ```
//!
//! O launcher captura stdout/stderr do processo (pipes) e mostra as mesmas
//! linhas na aba Logs, com cor por nível.

use std::path::{Path, PathBuf};

/// De qual stream do processo a linha veio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Out,
    Err,
}

impl LogStream {
    pub fn tag(self) -> &'static str {
        match self {
            LogStream::Out => "out",
            LogStream::Err => "err",
        }
    }

    pub fn parse(tag: &str) -> Option<Self> {
        match tag.trim() {
            "out" => Some(LogStream::Out),
            "err" => Some(LogStream::Err),
            _ => None,
        }
    }
}

/// Uma linha de log: horário, stream e texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub time: String,
    pub stream: LogStream,
    pub text: String,
}

/// Nível derivado do texto/stream, só para colorir a UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

/// Linha como gravada em disco: `[HH:MM:SS] [out|err] texto`.
pub fn format_entry(time: &str, stream: LogStream, text: &str) -> String {
    format!("[{time}] [{}] {text}", stream.tag())
}

/// Parse tolerante de uma linha gravada: reconhece o prefixo
/// `[time] [stream] ` e, se não reconhecer, devolve a linha inteira como
/// saída padrão sem horário (nunca perde texto).
pub fn parse_entry(line: &str) -> LogEntry {
    let whole_line = || LogEntry {
        time: String::new(),
        stream: LogStream::Out,
        text: line.to_string(),
    };
    let Some(rest) = line.strip_prefix('[') else {
        return whole_line();
    };
    let Some((time, rest)) = rest.split_once("] [") else {
        return whole_line();
    };
    let Some((tag, text)) = rest.split_once("] ") else {
        return whole_line();
    };
    let Some(stream) = LogStream::parse(tag) else {
        return whole_line();
    };
    LogEntry {
        time: time.to_string(),
        stream,
        text: text.to_string(),
    }
}

/// Texto completo de um log em memória → linhas parseadas.
pub fn parse_log_text(text: &str) -> Vec<LogEntry> {
    text.lines().map(parse_entry).collect()
}

/// Nível de exibição, decidido pelo texto (o jogo escreve diagnóstico normal
/// em stderr, então o stream sozinho não vira aviso): erro duro
/// (panic/error/failed/falhou/fatal/unable/…) vence; avisos explícitos viram
/// Warn; o resto é Info.
pub fn classify(entry: &LogEntry) -> LogLevel {
    let text = entry.text.to_lowercase();
    let hard = [
        "panic",
        "error",
        "failed",
        "falhou",
        "fatal",
        "unable",
        "could not",
        "couldn't",
        "não consegui",
        "nao consegui",
        "não foi possível",
        "nao foi possivel",
    ]
    .iter()
    .any(|needle| text.contains(needle));
    if hard {
        return LogLevel::Error;
    }
    if text.contains("warning") || text.contains("warn") || text.contains("aviso") {
        return LogLevel::Warn;
    }
    LogLevel::Info
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Dias desde 1970-01-01 → (ano, mês, dia). Algoritmo civil_from_days
/// (Howard Hinnant), o mesmo do updater.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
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
    (y, m as u32, d as u32)
}

/// Segundos desde a epoch → `YYYY-MM-DD HH:MM:SS` (UTC, determinístico).
pub fn timestamp_from_secs(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Segundos desde a epoch → `HH:MM:SS` (prefixo de cada linha).
pub fn time_hms_from_secs(secs: u64) -> String {
    let rem = secs % 86_400;
    format!("{:02}:{:02}:{:02}", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Nome do arquivo de log de uma execução:
/// `YYYY-MM-DD_HH-MM-SS_<versão>_<perfil>.txt`, com caracteres fora de
/// `[A-Za-z0-9._-]` trocados por `_` (nomes de pasta podem ter espaços etc.).
pub fn log_file_name(secs: u64, version: &str, profile: &str) -> String {
    fn sanitize(input: &str, max_len: usize) -> String {
        let mut out: String = input
            .chars()
            .take(max_len)
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if out.is_empty() {
            out.push_str("sem-nome");
        }
        out
    }
    let stamp = timestamp_from_secs(secs).replace(' ', "_").replace(':', "-");
    format!(
        "{stamp}_{}_{}.txt",
        sanitize(version, 48),
        sanitize(profile, 24)
    )
}

/// Arquivos `.txt` de log em `dir`, mais novo primeiro (o nome começa com o
/// timestamp, então ordem de nome decrescente = ordem cronológica).
pub fn list_log_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .map(|ext| ext.eq_ignore_ascii_case("txt"))
                .unwrap_or(false)
        })
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    files
}

/// Lê um log inteiro do disco como texto.
pub fn read_log(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("Não consegui ler {}: {e}", path.display()))
}

/// Caminho livre para um log novo: se `dir/file_name` já existe (duas
/// execuções no mesmo segundo), tenta `-2`, `-3`, … Nunca sobrescreve.
pub fn unique_log_path(dir: &Path, file_name: &str) -> PathBuf {
    let first = dir.join(file_name);
    if !first.exists() {
        return first;
    }
    let stem = file_name.strip_suffix(".txt").unwrap_or(file_name);
    for n in 2..1000 {
        let candidate = dir.join(format!("{stem}-{n}.txt"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-{}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "voxel-launcher-logs-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    #[test]
    fn format_and_parse_roundtrip() {
        let line = format_entry("14:03:22", LogStream::Err, "wgpu uncaptured error: boom");
        assert_eq!(line, "[14:03:22] [err] wgpu uncaptured error: boom");
        assert_eq!(
            parse_entry(&line),
            LogEntry {
                time: "14:03:22".into(),
                stream: LogStream::Err,
                text: "wgpu uncaptured error: boom".into(),
            }
        );
        let out = format_entry("00:00:01", LogStream::Out, "adapter-info: WARP");
        assert_eq!(parse_entry(&out).stream, LogStream::Out);
    }

    #[test]
    fn parse_entry_tolerante_sem_prefixo() {
        for raw in ["linha crua do jogo", "[sem stream] x", "[12:00:00] [??] y", ""] {
            let entry = parse_entry(raw);
            assert_eq!(entry.text, raw);
            assert_eq!(entry.stream, LogStream::Out);
            assert_eq!(entry.time, "");
        }
        // Texto com colchetes depois do prefixo não confunde o parse.
        let entry = parse_entry("[10:11:12] [out] vetor [1, 2, 3] ok");
        assert_eq!(entry.text, "vetor [1, 2, 3] ok");
        assert_eq!(entry.time, "10:11:12");
    }

    #[test]
    fn parse_log_text_preserva_todas_as_linhas() {
        let text = "[10:00:00] [out] a\nsem prefixo\n[10:00:01] [err] b\n";
        let entries = parse_log_text(text);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].text, "a");
        assert_eq!(entries[1].text, "sem prefixo");
        assert_eq!(entries[2].stream, LogStream::Err);
        assert!(parse_log_text("").is_empty());
    }

    fn entry(stream: LogStream, text: &str) -> LogEntry {
        LogEntry {
            time: "00:00:00".into(),
            stream,
            text: text.into(),
        }
    }

    #[test]
    fn classify_levels() {
        assert_eq!(classify(&entry(LogStream::Out, "adapter-info: ok")), LogLevel::Info);
        assert_eq!(classify(&entry(LogStream::Out, "warning: slow")), LogLevel::Warn);
        // stderr com diagnóstico normal não vira aviso por si só.
        assert_eq!(classify(&entry(LogStream::Err, "algo estranho")), LogLevel::Info);
        assert_eq!(
            classify(&entry(LogStream::Err, "thread panicked at ...")),
            LogLevel::Error
        );
        assert_eq!(
            classify(&entry(LogStream::Out, "could not initialize adapter")),
            LogLevel::Error
        );
        assert_eq!(
            classify(&entry(LogStream::Out, "download FAILED")),
            LogLevel::Error
        );
        assert_eq!(classify(&entry(LogStream::Out, "falhou o bind")), LogLevel::Error);
        assert!(LogLevel::Error > LogLevel::Warn);
        assert!(LogLevel::Warn > LogLevel::Info);
    }

    #[test]
    fn timestamps_deterministicos() {
        assert_eq!(timestamp_from_secs(0), "1970-01-01 00:00:00");
        assert_eq!(timestamp_from_secs(90_061), "1970-01-02 01:01:01");
        assert_eq!(time_hms_from_secs(0), "00:00:00");
        assert_eq!(time_hms_from_secs(3661), "01:01:01");
        assert_eq!(time_hms_from_secs(86_400 + 59), "00:00:59");
        // Data de hoje não pode estar vazia nem no passado remoto.
        let now = timestamp_from_secs(now_secs());
        assert!(now.starts_with("20"), "agora: {now}");
        assert_eq!(now.len(), 19);
    }

    #[test]
    fn log_file_name_sanitiza_e_ordena() {
        let name = log_file_name(0, "1.0.0-beta.6.21", "default");
        assert_eq!(name, "1970-01-01_00-00-00_1.0.0-beta.6.21_default.txt");
        let name = log_file_name(90_061, "v0.1 com espaco", "meu perfil");
        assert_eq!(name, "1970-01-02_01-01-01_v0.1_com_espaco_meu_perfil.txt");
        assert!(name.ends_with(".txt"));
        assert!(!name.contains(' '));
        // Timestamp maior ⇒ nome lexicograficamente maior (lista ordena por nome).
        assert!(
            log_file_name(100, "a", "b") > log_file_name(99, "a", "b"),
            "nome carrega o timestamp de forma ordenável"
        );
        // Entradas vazias não geram nome quebrado.
        assert!(log_file_name(0, "", "").contains("sem-nome"));
    }

    #[test]
    fn list_log_files_newest_first_and_read() {
        let dir = unique_temp("list");
        std::fs::write(dir.join("2026-01-01_00-00-00_a.txt"), "old").unwrap();
        std::fs::write(dir.join("2026-12-31_23-59-59_b.txt"), "new").unwrap();
        std::fs::write(dir.join("nota.md"), "ignore").unwrap();
        std::fs::create_dir_all(dir.join("sub.txt")).unwrap();
        let files = list_log_files(&dir);
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                "2026-12-31_23-59-59_b.txt".to_string(),
                "2026-01-01_00-00-00_a.txt".to_string(),
            ]
        );
        assert_eq!(read_log(&files[0]).unwrap(), "new");
        assert!(read_log(&dir.join("nao-existe.txt")).is_err());
        // Pasta ausente ⇒ lista vazia, sem panic.
        assert!(list_log_files(&dir.join("nao-existe")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unique_log_path_nunca_sobrescreve() {
        let dir = unique_temp("unique");
        let name = "2026-12-17_10-00-00_v1.0.0_default.txt";
        let first = unique_log_path(&dir, name);
        assert_eq!(first, dir.join(name));
        std::fs::write(&first, "run 1").unwrap();
        let second = unique_log_path(&dir, name);
        assert_eq!(
            second,
            dir.join("2026-12-17_10-00-00_v1.0.0_default-2.txt")
        );
        std::fs::write(&second, "run 2").unwrap();
        let third = unique_log_path(&dir, name);
        assert_eq!(third, dir.join("2026-12-17_10-00-00_v1.0.0_default-3.txt"));
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "run 1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
