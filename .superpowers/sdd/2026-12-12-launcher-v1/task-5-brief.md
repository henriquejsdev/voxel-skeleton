### Task 5: Verificação, smoke visual, empacotamento e README

**Files:**
- Create: `voxel-skeleton/launcher/README.md`
- Modify: `voxel-skeleton/README.md` (seção Launcher curta apontando pro `launcher/README.md`)
- Create (artefato): `voxel-skeleton/launcher.exe` (cópia da build release)
- Test: suíte do crate + smokes por execução/screenshot

**Interfaces:**
- Consumes: T0–T4 completos (núcleo 38 testes verdes; UI compilando sem warnings) + snapshot `versions/v0.1.0-skeleton/` existente.
- Produces: `voxel-skeleton/launcher.exe` funcional a partir da raiz do projeto.

- [ ] **Step 1:** `cargo test` (crate launcher) verde; `cargo build --release` verde. Copiar o exe release para `voxel-skeleton/launcher.exe` (raiz, ao lado de `versions/`).
- [ ] **Step 2 (Smoke 1 — launcher):** rodar o `voxel-skeleton/launcher.exe` da raiz (descoberta exe-dir!), aguardar renderizar, screenshot (PrintWindow, como nos smokes do jogo se houver oclusão): deve listar `v0.1.0-skeleton` com detalhes do manifesto. Encerrar o processo e confirmar que não restou nenhum.
- [ ] **Step 3 (Smoke 2 — isolamento por perfil):** criar manualmente a pasta de perfil `versions/v0.1.0-skeleton/profiles/smoke-test/` com `resourcepacks/assets/minecraft/textures/block/grass_block_top.png` magenta sólido 16×16 (PNG gerado por script local) + `settings.json` default válido + `saves/`. Como clique sintético não é viável neste ambiente, exercite o mecanismo exato que o botão Jogar usa: lançar o exe do jogo com **cwd = pasta do perfil** (e stdout redirecionado p/ arquivo, p/ capturar o log `[resourcepack]`), screenshot com topo magenta, encerrar. Reporte com honestidade: o clique no Jogar foi verificado por inspeção+unit tests do `LaunchSpec`; a execução do mecanismo (cwd do perfil) foi executada de verdade. Depois **remover `profiles/smoke-test` inteiro** e confirmar ausência.
- [ ] **Step 4:** Escrever `launcher/README.md`: o que é; como rodar (exe na raiz / `cargo run` com snippet e target `voxel-launcher-target`); layout (`versions/<versão>/profiles/<perfil>/{resourcepacks,saves,settings.json}`); descoberta tolerante de manifestos; opções → envs e o aviso de que a v0.1 ainda as ignora; testes. Acrescentar seção curta no README do jogo apontando pra cá. Calcular SHA-256+bytes do `launcher.exe` empacotado e reportar.
- [ ] **Step 5:** Reportar evidências completas (resultados de teste/build, descrição dos screenshots, limpeza confirmada, zero processos órfãos, zero resíduo de smoke-test).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo test
cargo build --release
```

Escopo fechado: sem mudanças de código-fonte do launcher ou do jogo nesta tarefa
(só docs + artefato empacotado + smoke). Se um smoke revelar defeito, NÃO corrija
por conta própria: reporte `DONE_WITH_CONCERNS` com o defeito preciso.
