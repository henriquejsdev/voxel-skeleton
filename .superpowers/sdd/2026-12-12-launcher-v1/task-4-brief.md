### Task 4: UI egui completa (integradora)

**Files:**
- Create: `voxel-skeleton/launcher/src/app.rs`
- Rewrite: `voxel-skeleton/launcher/src/main.rs` (`mod app;` + `fn main()` com `eframe::run_native`)
- Test: nenhum unitário novo; verificação por execução (T5)

**Interfaces:**
- Consumes (T1–T3, já implementados e revisados — não altere esses módulos):
  `manifest::{default_root_candidates, find_versions_root, discover_versions, VersionEntry, Manifest, Integrity?}` — integridade é de launch:
  `launch::{build_launch_spec, launch, verify_integrity, Integrity, LaunchSpec}`,
  `profile::{DEFAULT_PROFILE, ProfileSettings, ensure_profile, list_profiles, load_settings, save_settings, delete_profile, list_worlds, profile_dir}`.
- Produces: binário `voxel-launcher` — janela “Voxel Launcher” (tema escuro, acento verde, PT-BR):
  - Estado `LauncherApp`: raiz, `versions: Vec<VersionEntry>`, seleção (versão + perfil),
    rascunho de settings (`ProfileSettings` + texto da seed + toggles/valores dos sliders),
    cache de integridade da seleção, confirmação de exclusão em 2 cliques, `status: String`, página atual.
  - Páginas: **Versões** (lista lateral com selo de exe ausente; detalhes com
    `ScrollArea`: nome/versão/data/seed/binário/testes/mecânicas/limitações;
    botões Jogar, Verificar integridade, Abrir pasta, Atualizar), **Perfis**
    (lista do perfil selecionado, criar por input com slug, excluir com confirmação,
    abrir pasta), **Mundos** (lista de `saves/` do perfil, estado vazio honesto,
    abrir pasta), **Opções** (seed opcional, toggles+sliders render 2–16/FOV 50–100,
    Salvar/Restaurar). Rodapé com `status`.
  - Comportamentos: startup descobre versões (candidatos default) e seleciona a
    primeira; trocar de versão garante o perfil `default` (`ensure_profile`) e
    recarrega perfis+draft de settings; Jogar salva o draft (seed inválida ⇒ status
    de erro e não joga), monta o spec e lança (filho não é aguardado; `Child` pode ser
    descartado), erro vira `status` — **nunca panic**; abrir pasta usa
    `Command::new("explorer")` com o caminho como argumento separado.

- [ ] **Step 1:** Implementar `app.rs` + `main.rs` até `cargo build` verde (API eframe 0.29: `run_native(title, NativeOptions { viewport, ..Default::default() }, |cc| Box::new(...) -> Result<_, _>)`; `impl eframe::App for LauncherApp`).
- [ ] **Step 2:** `cargo test` (crate completo) continua verde (38 testes do núcleo intactos).
- [ ] **Step 3:** Reportar (compilação; smoke visual fica na T5 — não lance a janela nesta tarefa além de, no máximo, um smoke curto de abertura/fechamento se for seguro, relatando o que fez).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo build
cargo test
```

Escopo fechado: só `app.rs`/`main.rs`; nada nos módulos do núcleo nem no jogo.
Estética pedida pelo usuário (“bonitin”): tema escuro consistente, espaçamento,
botão Jogar destacado em verde, textos PT-BR curtos. Sem widgets exóticos além
do necessário para funcionar (listas, botões, sliders, inputs de texto).
