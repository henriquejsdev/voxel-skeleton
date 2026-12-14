### Task 2: Perfis, settings e mundos (disco)

**Files:**
- Modify: `voxel-skeleton/launcher/src/profile.rs` (preencher o arquivo pré-criado)
- Test: `#[cfg(test)]` no mesmo arquivo

**Interfaces:**
- Consumes: nada dos outros módulos do launcher.
- Produces (tudo `pub`):
  - `DEFAULT_PROFILE: &str = "default"`, `SETTINGS_SCHEMA: u32 = 1`.
  - `ProfileSettings { schema_version: u32, seed: Option<u64>, render_distance: Option<u32>, fov: Option<u32> }`
    (`Serialize + Deserialize + Default + Clone + Debug`; `schema_version` com
    default serde = `SETTINGS_SCHEMA`) com `clamped(self) -> Self`
    (render 2–16, FOV 50–100 quando `Some`; demais valores intactos).
  - `valid_profile_name(name: &str) -> bool` (1–32 chars; 1º `[A-Za-z0-9]`; resto `[A-Za-z0-9_-]`).
  - `profile_dir(version_dir: &Path, name: &str) -> Option<PathBuf>`
    (`<version_dir>/profiles/<name>`; `None` se inválido).
  - `ensure_profile(version_dir, name) -> std::io::Result<PathBuf>`
    (cria `profiles/<nome>/resourcepacks` e `.../saves`; escreve `settings.json`
    default só se ausente — nunca sobrescreve existente).
  - `list_profiles(version_dir) -> Vec<String>` (subpastas de `profiles/` com nomes
    válidos, ordenadas; `profiles/` ausente ⇒ vazia).
  - `load_settings(profile_dir) -> ProfileSettings`
    (ausente/corrompido/`schema_version != 1` ⇒ default; retorno sempre clampado; nunca panic).
  - `save_settings(profile_dir, &ProfileSettings) -> std::io::Result<()>`
    (grava a versão clampada em JSON pretty; cria pastas-mãe se preciso).
  - `delete_profile(version_dir, name) -> std::io::Result<()>`
    (nome inválido ⇒ `Err(InvalidInput)` sem tocar no disco; válido ⇒ remove a pasta do perfil).
  - `WorldEntry { name: String, path: PathBuf }`,
    `list_worlds(profile_dir) -> Vec<WorldEntry>` (subpastas de `saves/`, ordenadas; ausente ⇒ vazia).

- [ ] **Step 1: Testes que falham** (temp dirs únicos por teste) — slug: `default` e `perfil-1_x` ok; `../x`, `a/b`, ``, ` nome`, 33 chars, `.hidden` ⇒ inválidos; roundtrip: `ensure_profile` cria `resourcepacks/`+`saves/`+`settings.json`, re-`ensure` não sobrescreve settings editado; save/load preserva seed/render/fov; clamp: render 999/FOV 5 salvos ⇒ lidos 16/50; `load_settings` de arquivo corrompido e de schema 99 ⇒ default sem panic; `delete_profile("../x")` ⇒ Err e nada apagado, `delete_profile` válido remove; `list_worlds` vazia (sem saves) e com 2 pastinhas ordenadas.
- [ ] **Step 2:** Rodar e confirmar FAIL (`cargo test --lib profile`).
- [ ] **Step 3:** Implementar `profile.rs`.
- [ ] **Step 4:** Rodar e confirmar PASS.

Build (obrigatório, target PRÓPRIO do launcher):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo test --lib profile
```

Paralelismo: outros dois agentes implementam `manifest.rs`/`launch.rs` agora.
Edite **somente** `profile.rs`; não toque em `lib.rs`/`Cargo.toml`/`main.rs`.
Falha transitória por arquivo alheio ⇒ aguardar ~30s e rodar de novo; relate
exatamente os comandos rodados.
