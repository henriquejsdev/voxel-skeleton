### Task 9: Launcher — separação launcher × jogo (configurações próprias)

**Files:**
- Modify: `launcher/src/app.rs` (remove abas Mundos/Opções de jogo; seletor de perfil compacto; página Configurações do launcher), `launcher/src/launch.rs` (remoção de envs herdadas + `VOXEL_MEMORY_MB`), `launcher/src/profile.rs` (`LauncherSettings` + load/save)
- Test: `launcher/src/profile.rs` (settings do launcher) e `launcher/src/launch.rs` (spec com remoções); suíte do crate segue verde

**Interfaces:**
- Consumes: launcher atual (núcleo T1–T3 + UI T4 aprovados). O jogo **não** muda nesta tarefa.
- Produces:
  - `launch.rs`:
    - `LaunchSpec` ganha `pub remove_envs: Vec<String>`; `build_launch_spec` o popula com exatamente `VOXEL_PROFILE_DIR`, `VOXEL_WORLD`, `VOXEL_SEED`, `VOXEL_RENDER_DISTANCE`, `VOXEL_FOV`, `VOXEL_MEMORY_MB` (nesta ordem).
    - `build_launch_spec(entry, profile_dir, settings, memory_mb: Option<u32>)` — assinatura ganha o parâmetro de RAM (atualize call sites/testes): quando `Some`, env `VOXEL_MEMORY_MB` com o valor clampado 512–8192 entra em `envs` (depois das de settings).
    - `launch()` aplica `Command::env_remove` para cada chave de `remove_envs` **antes** de `.envs(...)`. `VOXEL_TEXTURE_DIR` fora da lista (passa intacta — decisão documentada em comentário).
  - `profile.rs`:
    - `pub enum Lang { Pt, En }` (serde `pt`/`en`, `Default = Pt`, `Copy/Clone/Debug/PartialEq/serde`), `pub enum OnLaunch { Keep, Minimize, Close }` (serde `keep`/`minimize`/`close`, `Default = Keep`).
    - `pub struct LauncherSettings { lang: Lang, memory_mb: u32, on_launch: OnLaunch }` (`Default`: Pt / 2048 / Keep) com `clamped(self) -> Self` (RAM clamp 512–8192).
    - `pub fn load_launcher_settings(path: &Path) -> LauncherSettings` (ausente/corrompido ⇒ default; retorno clampado; nunca panic).
    - `pub fn save_launcher_settings(path: &Path, settings: &LauncherSettings) -> std::io::Result<()>` (grava clampado, pretty; cria pastas-mãe).
  - `app.rs`:
    - Páginas restantes: **Versões** e **Configurações** (remover `Worlds`/`Options` e seus campos de draft de jogo — seed/render/fov de jogo saem do launcher; o Jogar passa a ler o `ProfileSettings` do disco via `load_settings`).
    - Versões ganha seletor compacto de perfil (`ComboBox` com os perfis da versão + linha de criar perfil (input+botão) e excluir o selecionado (confirmação 2 cliques existente) reutilizando a lógica atual de perfis).
    - Configurações do launcher (arquivo `launcher-settings.json` na raiz descoberta, ao lado de `versions/`):
      idioma (radio PT/EN — aplica na hora aos rótulos fixos da UI via helper `t(lang, pt, en)`; conteúdo vindo de manifesto é dado e não traduz),
      RAM (slider 512–8192 MB passo 512, com o aviso visível de que o jogo nativo ainda não aplica limite),
      ao iniciar o jogo (radio Manter aberto / Minimizar / Fechar launcher).
      Botão Salvar persiste via `save_launcher_settings`; status no rodapé.
    - Jogar: após spawn OK, aplicar `on_launch` (Keep: só status; Minimize: `ViewportCommand::Minimized(true)`; Close: `ViewportCommand::Close`).
    - Estado vazio/sem raiz continua honesto (sem panic, Configurações desabilitada ou com status explicando).

- [ ] **Step 1: Testes que falham** — profile: roundtrip de `LauncherSettings` (Pt/2048/Keep default; En/8192/Close persistem), clamp na leitura (RAM 100⇒512, 99999⇒8192), arquivo corrompido ⇒ default; launch: `remove_envs` exato e sem `VOXEL_TEXTURE_DIR`, `VOXEL_MEMORY_MB` presente com clamp (100⇒"512") quando `Some` e ausente quando `None`, envs de settings seguem clampadas como antes.
- [ ] **Step 2:** Rodar e confirmar FAIL (`cargo test` no crate launcher).
- [ ] **Step 3:** Implementar settings do launcher + remoção de envs no lançamento (+ atualizar call sites/testes existentes à nova assinatura).
- [ ] **Step 4:** Refatorar a UI (remover Mundos/Opções, seletor de perfil na página de versões, página Configurações com idioma/RAM/comportamento pós-spawn).
- [ ] **Step 5:** `cargo test` (launcher) verde; smoke fica na T10.

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo test
```

Escopo: só `launcher/src/{app,launch,profile}.rs`. Não toque no jogo (`voxel-skeleton/src/`), nos manifestos das versões, nem em `manifest.rs` do launcher.
