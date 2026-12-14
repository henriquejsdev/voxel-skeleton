### Task 1: Descoberta e parse de manifestos

**Files:**
- Modify: `voxel-skeleton/launcher/src/manifest.rs` (preencher o arquivo pré-criado)
- Test: `#[cfg(test)]` no mesmo arquivo

**Interfaces:**
- Consumes: nada (além de serde/std).
- Produces (tudo `pub`, derives `Debug + Clone + Default + serde::Deserialize` onde aplicável):
  - `BinaryInfo { file: Option<String>, sha256: Option<String>, bytes: Option<u64> }`,
    `TestsInfo { lib: Option<u64>, bin: Option<u64>, total: Option<u64> }`.
  - `Manifest { name, version, previous_version, snapshot_date: Option<String>, default_seed: Option<u64>, binary: BinaryInfo, tests: TestsInfo, mechanics, scope_notes, known_limitations, roadmap: Vec<String> }` (strings `Option`, listas `Vec` com default).
  - `VersionEntry { dir: PathBuf, dir_name: String, manifest: Manifest, exe_path: PathBuf, exe_exists: bool, exe_bytes: Option<u64> }`.
  - `parse_manifest(text: &str) -> Option<Manifest>`, `load_manifest(path: &Path) -> Option<Manifest>` (qualquer falha de leitura/parse ⇒ `None`, nunca panic).
  - `binary_file_name(m: &Manifest) -> String` (`binary.file` não-vazio, senão `"voxel-skeleton.exe"`).
  - `find_versions_root(candidates: &[PathBuf]) -> Option<PathBuf>` (primeiro candidato cujo `join("versions")` é diretório).
  - `default_root_candidates() -> Vec<PathBuf>` (dir do exe, pai dele, cwd, pai do cwd; deduplicado preservando a ordem; partes ausentes são ignoradas).
  - `discover_versions(root: &Path) -> Vec<VersionEntry>` (subpastas de `root/versions/` com manifesto legível; `exe_path = dir/binary_file_name(...)`, `exe_exists`/`exe_bytes` via metadata; ordena `snapshot_date` desc, depois `version` desc, strings ausentes como `""`).

- [ ] **Step 1: Testes que falham** — parse ok de fixture mínima com os campos da v0.1 real; parse tolerante (JSON com campo extra `"protocol_version": 767` ⇒ `Some`, campos desconhecidos ignorados); JSON quebrado ⇒ `None`; `binary_file_name` default quando `file` ausente/vazio; em temp dir único por teste: duas pastas de versão com datas distintas ⇒ ordem desc correta, pasta sem manifesto ignorada, `exe_exists`/`exe_bytes` corretos com exe fake presente e com ele ausente; `find_versions_root([vazio, comVersions])` ⇒ segundo; todos vazios ⇒ `None`.
- [ ] **Step 2:** Rodar e confirmar FAIL (`cargo test --lib manifest`).
- [ ] **Step 3:** Implementar `manifest.rs`.
- [ ] **Step 4:** Rodar e confirmar PASS.

Build (obrigatório, target PRÓPRIO do launcher):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo test --lib manifest
```

Paralelismo: outros dois agentes implementam `profile.rs`/`launch.rs` agora.
Edite **somente** `manifest.rs`; não toque em `lib.rs`/`Cargo.toml`/`main.rs`.
Se um `cargo test` falhar por arquivo alheio em estado intermediário, aguarde
(Total ~30s e rode de novo) antes de concluir que é a sua parte; no relatório
diga exatamente quais comandos rodou.
