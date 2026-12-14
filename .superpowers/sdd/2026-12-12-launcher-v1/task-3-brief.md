### Task 3: LaunchSpec, comando e integridade

**Files:**
- Modify: `voxel-skeleton/launcher/src/launch.rs` (preencher o arquivo pré-criado)
- Test: `#[cfg(test)]` no mesmo arquivo

**Interfaces:**
- Consumes (assinaturas EXATAS — os agentes das T1/T2 implementam em paralelo a partir do mesmo plano; se o arquivo deles ainda estiver vazio na sua primeira compilação, aguarde e rode de novo em vez de mudar as assinaturas):
  - T1: `crate::manifest::VersionEntry { dir, dir_name, manifest, exe_path, exe_exists, exe_bytes }`, `Manifest { binary: BinaryInfo { file, sha256, bytes }, .. }`.
  - T2: `crate::profile::ProfileSettings { schema_version, seed, render_distance, fov }` com `clamped(self) -> Self` (derive Clone).
- Produces (tudo `pub`):
  - `LaunchSpec { program: PathBuf, cwd: PathBuf, envs: Vec<(String, String)> }`.
  - `build_launch_spec(entry: &VersionEntry, profile_dir: &Path, settings: &ProfileSettings) -> Result<LaunchSpec, String>`
    — `Err` se `!entry.exe_exists` ou `profile_dir` não é diretório existente;
    envs: `("VOXEL_PROFILE_DIR", profile_dir)` sempre;
    `VOXEL_SEED`/`VOXEL_RENDER_DISTANCE`/`VOXEL_FOV` só quando o settings
    (`clamped()`) tem o campo `Some`. **Não** cria o perfil (isso é da UI via `ensure_profile`).
  - `launch(spec: &LaunchSpec) -> Result<std::process::Child, String>`
    (`Command::new(&spec.program).current_dir(&spec.cwd).envs(spec.envs.iter().cloned()).spawn()`, erro de spawn ⇒ `Err` com o erro do SO na mensagem).
  - `Integrity` enum `{ MissingExe, NotConfigured, Match, Mismatch { expected: String, actual: String } }` (`Debug + PartialEq + Clone`).
  - `verify_integrity(entry: &VersionEntry) -> Integrity` — sem `binary.sha256` ⇒ `NotConfigured`; exe ausente/ilegível ⇒ `MissingExe`; senão SHA-256 streaming (`sha2::Digest`, leitura em chunks) comparado case-insensitive com o esperado ⇒ `Match`/`Mismatch`.

- [ ] **Step 1: Testes que falham** (temp dirs únicos; NUNCA executar o exe de verdade nos testes — só o `LaunchSpec` puro) — spec com exe fake e perfil temp: `program`/`cwd` exatos (incl. um caminho com espaço no nome do temp), envs com seed/render/fov presentes e, num segundo caso, só `VOXEL_PROFILE_DIR`; settings com render 999 ⇒ env `VOXEL_RENDER_DISTANCE=16`; `exe_exists=false` ⇒ `Err`; `profile_dir` inexistente ⇒ `Err`; integridade: arquivo com conteúdo `abc` e sha256 esperado `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` ⇒ `Match`; sha errado ⇒ `Mismatch` com ambos os valores; manifesto sem sha ⇒ `NotConfigured`; exe sumido ⇒ `MissingExe`.
- [ ] **Step 2:** Rodar e confirmar FAIL (`cargo test --lib launch`).
- [ ] **Step 3:** Implementar `launch.rs`.
- [ ] **Step 4:** Rodar e confirmar PASS.

Build (obrigatório, target PRÓPRIO do launcher):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo test --lib launch
```

Paralelismo: T1 (`manifest.rs`) e T2 (`profile.rs`) estão sendo implementados
AGORA por outros agentes. Edite **somente** `launch.rs`; não toque em
`lib.rs`/`Cargo.toml`/`main.rs` nem nos arquivos deles. Se a compilação falhar
porque `VersionEntry`/`ProfileSettings` ainda não existem, aguarde ~30–60s
(`Start-Sleep`) e rode de novo, repetindo por até ~10 min; se ainda assim não
compilar, reporte `NEEDS_CONTEXT` com o erro exato. As assinaturas consumidas
acima são as do plano — não as renegocie.
