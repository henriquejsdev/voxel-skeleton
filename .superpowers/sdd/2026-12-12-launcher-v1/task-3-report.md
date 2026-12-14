# Task 3 — LaunchSpec, comando de lançamento e integridade SHA-256

## Resumo
Implementado `launcher/src/launch.rs` exatamente conforme o brief (assinaturas/syscalls pinadas),
consumindo `VersionEntry`/`Manifest`/`BinaryInfo` (T1) e `ProfileSettings::clamped` (T2) como escritos.
Nenhum arquivo fora de `launch.rs` foi tocado. Testes exercitam apenas o `LaunchSpec` puro e
`verify_integrity` — o exe fake NUNCA é executado.

## Evidência TDD
1. **Step 1 (testes que falham):** escrito `launch.rs` com 10 testes + stubs `todo!()`.
2. **Step 2 (FAIL):** `cargo test --lib launch` → `0 passed; 10 failed`, todos panicando em
   `not yet implemented: Task 3, Step 3`. Os arquivos irmãos (T1/T2) já haviam aterrissado,
   então compilou contra os tipos reais na primeira tentativa — **nenhum retry/sleep foi necessário**.
3. **Step 3:** implementadas `build_launch_spec`, `launch` e `verify_integrity` (stubs substituídos).
4. **Step 4 (PASS):** re-runs limpos (comando exato do brief, workdir `launcher`, target próprio):
   - `cargo test --lib launch` → `10 passed; 0 failed` (exit 0).
   - `cargo test --lib` (bônus, sanidade do crate inteiro) → `38 passed; 0 failed`
     (10 launch + 28 manifest/profile dos agentes irmãos).

   Nota: uma rodada intermediária com `2>&1 | Select-Object` mostrou exit code 1 por quirk do
   PowerShell (`NativeCommandError` sobre o stderr do cargo), mas o resultado do teste já era
   `10 passed`; as rodadas finais sem redirect confirmaram exit 0.

Testes (nomes reais):
- `spec_completa_tem_program_cwd_e_todas_as_envs` — version dir com espaço no nome; `program`/`cwd`
  exatos; envs PROFILE_DIR + SEED=42 + RENDER=8 + FOV=90.
- `spec_sem_opcionais_so_tem_voxel_profile_dir` — settings todo `None` ⇒ envs == só PROFILE_DIR.
- `render_fora_da_faixa_vira_16_via_clamp` — render 999 ⇒ `VOXEL_RENDER_DISTANCE=16`.
- `exe_inexistente_retorna_erro` / `profile_dir_inexistente_retorna_erro` — `Err` nos dois casos.
- `integridade_match_para_conteudo_abc` — `abc` vs `ba7816bf…20015ad` ⇒ `Match`.
- `integridade_compara_sem_distinguir_maiusculas` — sha esperado em maiúsculas ⇒ `Match` (extra além do brief).
- `integridade_mismatch_traz_esperado_e_atual` — `Mismatch { expected: "00…0", actual: "ba78…ad" }`.
- `integridade_sem_sha_no_manifesto_e_not_configured` / `integridade_exe_sumido_e_missing_exe`.

## Arquivos alterados
- `voxel-skeleton/launcher/src/launch.rs` (único arquivo do crate tocado; contém impl + `#[cfg(test)]`).

## Self-review vs. lista de interfaces do brief
- [x] `LaunchSpec { program: PathBuf, cwd: PathBuf, envs: Vec<(String,String)> }` — `pub`, derives `Debug + Clone` (extras inócuos, brief não pinava derives aqui).
- [x] `build_launch_spec(entry: &VersionEntry, profile_dir: &Path, settings: &ProfileSettings) -> Result<LaunchSpec, String>` — `Err` se `!entry.exe_exists`; `Err` se `profile_dir` não é diretório existente (`is_dir`); **não cria** o perfil.
- [x] Envs: `VOXEL_PROFILE_DIR` sempre; `VOXEL_SEED`/`VOXEL_RENDER_DISTANCE`/`VOXEL_FOV` só quando o settings **clampado** (cópia via `clone().clamped()`, UI não é mutada) tem `Some`.
- [x] `launch(spec: &LaunchSpec) -> Result<std::process::Child, String>` — `Command::new(&spec.program).current_dir(&spec.cwd).envs(spec.envs.iter().cloned()).spawn()`; erro de spawn ⇒ `Err` com caminho + erro do SO na mensagem.
- [x] `Integrity { MissingExe, NotConfigured, Match, Mismatch { expected, actual } }` com `Debug + PartialEq + Clone` (verbatim do brief).
- [x] `verify_integrity(entry: &VersionEntry) -> Integrity` — sem `binary.sha256` ⇒ `NotConfigured` (checado primeiro, conforme ordem do brief); exe ausente/ilegível (open ou read falha) ⇒ `MissingExe`; senão SHA-256 streaming em chunks de 8 KiB (`sha2::Digest`) comparado case-insensitive ⇒ `Match`/`Mismatch`.
- [x] Sem git; sem subagentes; só `launch.rs` editado.

## Concerns
- `launch` não é exercitado por teste (exigência do brief: nunca executar o exe fake) — fica para o smoke da T5.
- Decisões menores não pinadas pelo brief (todas reversíveis): mensagens de erro em PT-BR (UI-facing);
  `sha256` vazio/em branco tratado como `NotConfigured`; `Mismatch.expected` preserva o valor como
  configurado no manifesto (com trim), `actual` sempre hex minúsculo.
- `verify_integrity` chama erro de leitura de disco de `MissingExe` — é o mapeamento "ausente/ilegível ⇒ MissingExe" do brief; se a UI quiser distinguir erro de I/O, precisará de variante nova (fora desta fatia).

## Fix pós-review (controller): cwd = diretório do perfil

Desvio de spec encontrado pelo controller: a spec do launcher fixa `cwd` = diretório do perfil
(isolamento de resourcepacks por perfil), mas `build_launch_spec` usava `entry.dir`.

Diff (só `launch.rs`):
- `build_launch_spec`: `cwd: entry.dir.clone(),` → `cwd: profile_dir.to_path_buf(),`
- Teste `spec_completa_tem_program_cwd_e_todas_as_envs`: `assert_eq!(spec.cwd, version_dir);` →
  `assert_eq!(spec.cwd, profile_dir);` (no `setup`, `profile_dir` já é temp distinto de
  `entry.dir` — `base/perfil` vs `base/v0.1 com espaco` — então a asserção discrimina).

Nada mais mudou: assinaturas, envs, erros e integridade intactos.

Re-verificação (workdir `launcher/`, prefixo de env do brief):

```
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
cargo test --lib launch
```

Saída: `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out`.
