//! Fonte da aba Changelog: o que existir, nesta ordem de preferência —
//! `CHANGELOG.md` (raiz ou `docs/`), uma seção de changelog no `README.md`
//! da raiz, ou as notas por versão dos manifestos (`changelog` explícito ou
//! `mechanics`). A UI mostra o primeiro que existir e sempre pode listar as
//! notas por versão dos manifestos.

use std::path::{Path, PathBuf};

use crate::manifest::{entry_version, VersionEntry};

/// Notas de uma versão, derivadas do manifesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNotes {
    pub version: String,
    pub date: Option<String>,
    pub previous: Option<String>,
    pub items: Vec<String>,
}

/// Tudo que a aba Changelog pode mostrar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangelogData {
    /// Texto de um changelog próprio (CHANGELOG.md ou seção do README) e sua origem.
    pub file: Option<(PathBuf, String)>,
    /// Notas por versão dos manifestos, na ordem da lista (mais nova primeiro).
    pub releases: Vec<ReleaseNotes>,
}

/// Candidatos de arquivo de changelog, em ordem de preferência.
pub fn changelog_file_candidates(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("CHANGELOG.md"),
        root.join("docs").join("CHANGELOG.md"),
        root.join("CHANGELOG.txt"),
    ]
}

/// Primeiro candidato que existe e é legível.
pub fn read_first_file(candidates: &[PathBuf]) -> Option<(PathBuf, String)> {
    for path in candidates {
        if let Ok(text) = std::fs::read_to_string(path) {
            return Some((path.clone(), text));
        }
    }
    None
}

/// Extrai a seção de changelog de um README em markdown: o primeiro heading
/// cujo título contém "changelog" ou "mudan" (case-insensitive), do heading
/// até o próximo heading de nível igual ou menor. `None` se não houver.
pub fn readme_changelog_section(readme: &str) -> Option<String> {
    let lines: Vec<&str> = readme.lines().collect();
    let mut start: Option<(usize, usize)> = None; // (índice, nível)
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level == 0 || level > 6 {
            continue;
        }
        let title = trimmed[level..].trim().to_lowercase();
        if title.contains("changelog") || title.contains("mudan") {
            start = Some((index, level));
            break;
        }
    }
    let (start, level) = start?;
    let mut end = lines.len();
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        let trimmed = line.trim_start();
        let line_level = trimmed.chars().take_while(|c| *c == '#').count();
        if line_level > 0 && line_level <= level {
            end = index;
            break;
        }
    }
    let section = lines[start..end].join("\n").trim().to_string();
    if section.is_empty() {
        None
    } else {
        Some(section)
    }
}

/// Seção de changelog do README da raiz, se existir.
pub fn read_readme_changelog(root: &Path) -> Option<(PathBuf, String)> {
    let path = root.join("README.md");
    let text = std::fs::read_to_string(&path).ok()?;
    let section = readme_changelog_section(&text)?;
    Some((path, section))
}

/// Notas por versão dos manifestos: usa `changelog` explícito quando o
/// manifesto tem; senão `mechanics`. Versões sem nada são omitidas.
pub fn release_notes(versions: &[VersionEntry]) -> Vec<ReleaseNotes> {
    let mut releases = Vec::new();
    for entry in versions {
        let manifest = &entry.manifest;
        let items = if !manifest.changelog.is_empty() {
            manifest.changelog.clone()
        } else {
            manifest.mechanics.clone()
        };
        if items.is_empty() {
            continue;
        }
        releases.push(ReleaseNotes {
            version: entry_version(entry).to_string(),
            date: manifest.snapshot_date.clone(),
            previous: manifest.previous_version.clone(),
            items,
        });
    }
    releases
}

/// Junta as fontes: arquivo próprio primeiro; senão seção do README; notas
/// dos manifestos sempre disponíveis.
pub fn gather(root: Option<&Path>, versions: &[VersionEntry]) -> ChangelogData {
    let file = root.and_then(|root| {
        read_first_file(&changelog_file_candidates(root)).or_else(|| read_readme_changelog(root))
    });
    ChangelogData {
        file,
        releases: release_notes(versions),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "voxel-launcher-changelog-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn entry(dir_name: &str, manifest: Manifest) -> VersionEntry {
        VersionEntry {
            dir: PathBuf::from(dir_name),
            dir_name: dir_name.to_string(),
            manifest,
            exe_path: PathBuf::from(dir_name).join("voxel-skeleton.exe"),
            exe_exists: true,
            exe_bytes: None,
        }
    }

    #[test]
    fn readme_section_extracted_until_next_heading() {
        let readme = "# Projeto\n\nintro\n\n## Changelog\n\n- v1.0: coisa\n- v0.9: outra\n\n### detalhe\n\n- sub\n\n## Outra seção\n\nnada\n";
        let section = readme_changelog_section(readme).expect("seção");
        assert!(section.starts_with("## Changelog"));
        assert!(section.contains("- v1.0: coisa"));
        assert!(section.contains("### detalhe"), "subseção mais funda entra");
        assert!(!section.contains("## Outra seção"));
        assert_eq!(
            readme_changelog_section("## Mudanças\n\n- x\n"),
            Some("## Mudanças\n\n- x".to_string())
        );
        assert!(readme_changelog_section("# Só intro\n\ntexto").is_none());
        assert!(readme_changelog_section("").is_none());
    }

    #[test]
    fn release_notes_prefers_explicit_changelog_then_mechanics() {
        let versions = vec![
            entry(
                "v1.0.0",
                Manifest {
                    version: Some("1.0.0".into()),
                    snapshot_date: Some("2026-12-16".into()),
                    previous_version: Some("0.9.0".into()),
                    changelog: vec!["mudança explícita".into()],
                    mechanics: vec!["mecânica ignorada".into()],
                    ..Default::default()
                },
            ),
            entry(
                "v0.9.0",
                Manifest {
                    version: Some("0.9.0".into()),
                    mechanics: vec!["m1".into(), "m2".into()],
                    ..Default::default()
                },
            ),
            entry(
                "v0.8.0",
                Manifest {
                    version: Some("0.8.0".into()),
                    ..Default::default()
                },
            ),
        ];
        let releases = release_notes(&versions);
        assert_eq!(releases.len(), 2, "versão sem notas é omitida");
        assert_eq!(releases[0].version, "1.0.0");
        assert_eq!(releases[0].items, vec!["mudança explícita"]);
        assert_eq!(releases[0].date.as_deref(), Some("2026-12-16"));
        assert_eq!(releases[0].previous.as_deref(), Some("0.9.0"));
        assert_eq!(releases[1].items, vec!["m1", "m2"]);
    }

    #[test]
    fn gather_prefers_changelog_file_then_readme_then_none() {
        let root = unique_temp("gather");
        let versions = vec![entry(
            "v1.0.0",
            Manifest {
                version: Some("1.0.0".into()),
                mechanics: vec!["m".into()],
                ..Default::default()
            },
        )];
        // Sem arquivo nem README: só as notas dos manifestos.
        let data = gather(Some(&root), &versions);
        assert!(data.file.is_none());
        assert_eq!(data.releases.len(), 1);
        // README com seção entra como fallback.
        std::fs::write(
            root.join("README.md"),
            "# x\n\n## Changelog\n\n- do readme\n\n## fim\n",
        )
        .unwrap();
        let data = gather(Some(&root), &versions);
        let (path, text) = data.file.expect("readme section");
        assert!(path.ends_with("README.md"));
        assert!(text.contains("- do readme"));
        // CHANGELOG.md tem precedência sobre o README.
        std::fs::write(root.join("CHANGELOG.md"), "# changelog próprio\n").unwrap();
        let (path, text) = gather(Some(&root), &versions).file.expect("arquivo próprio");
        assert!(path.ends_with("CHANGELOG.md"));
        assert_eq!(text, "# changelog próprio\n");
        // Sem raiz: nada de arquivo, sem panic.
        assert!(gather(None, &versions).file.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
