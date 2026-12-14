### Task 4: Verificação final + snapshot v0.3.0-menus + READMEs

**Files:**
- Create: `versions/v0.3.0-menus/voxel-skeleton.exe` + `versions/v0.3.0-menus/manifest.json`
- Modify: `README.md` (jogo)
- Test: suítes do jogo e do launcher + smokes por execução/screenshot

**Interfaces:**
- Consumes: T1–T3 completos; launcher v1.1 (sem mudança de código nesta tarefa).

- [ ] **Step 1:** `cargo test` (jogo lib+bin; launcher lib+bin) verdes; `cargo build --release` (jogo). Anotar contagens reais.
- [ ] **Step 2 (snapshot antes do smoke do launcher):** copiar o exe release do jogo para `versions/v0.3.0-menus/`; escrever `manifest.json` no mesmo schema (`previous_version: "0.2.0-survival"`, mechanics com título clássico/seleção/criação/carregamento/opções/criativo/dificuldades, contagens reais do Step 1, SHA-256+bytes).
- [ ] **Step 3 (smokes, tudo em temp com `VOXEL_WORLDS_DIR`, screenshots):**
  (a) **Título clássico:** boot sem env ⇒ screenshot (logo/splash/botões/rodapé); confirmar que a temp continua **vazia** após ~7 s (boot efêmero não persiste nada) e zero processos ao encerrar.
  (b) **Selecionar Mundo:** preparar um mundo mínimo na temp (pasta com `meta.json` válido mínimo — seed/modo/dificuldade — gerado por script, sem chunks), cliques sintéticos (mouse Win32, como na T8) em Um Jogador ⇒ screenshot da lista com o mundo; buscar por nome (screenshot do filtro digitado, se o clique/tecla sintética funcionar); Cancelar volta ao título.
  (c) **Criar Novo Mundo:** a partir da seleção (ou do atalho sem mundos), preencher nome `smoke-v03` e seed `4242` (sintético best-effort), confirmar Criar ⇒ screenshots do **Carregando** (tentar capturar durante o progresso; se passar rápido demais, capturar 2–3 frames sequenciais e dizer) e do jogo já em jogo com HUD; conferir `meta.json` da temp (seed 4242, modo survival).
  (d) **Opções:** abrir Opções pelo título, screenshot da principal e da subpágina Vídeo; alternar UM toggle real (ex.: Balanço da Câmera) e Concluir ⇒ conferir `options.json` na temp com o campo alterado; restaurar.
  (e) **Persistência:** reabrir `smoke-v03` via `VOXEL_WORLD`, aguardar autosave (>5 s), kill, conferir meta/chunks na temp; reabrir e screenshot sem panic.
  (f) **Launcher:** lançar o `launcher.exe` da raiz ⇒ screenshot listando **as três versões**; se cliques sintéticos funcionarem, Jogar na v0.3 ⇒ título do jogo (screenshot), senão reporte honestamente (código do launcher intocado garante a descoberta).
  Quebrar/colocar/sprint por input sintético de gameplay não são alegados — evidência é unit tests + inspeção, como nas fatias anteriores.
- [ ] **Step 4:** Atualizar `README.md` do jogo: fluxo clássico (título → Um Jogador → selecionar/criar → carregamento), controles novos (Esc pausa, E inventário, Ctrl/double-W sprint, F voo), Opções reais (lista), Criativo e dificuldades, saves/autosave com indicador, limitações restantes (sem rebind de teclas, sem sons, cheats ainda sem comandos, sem crafting/ferramentas/comida/mobs/entidades, mods e protocolo Java por último). Contagens de teste reais.
- [ ] **Step 5:** Limpeza total: remover temp de mundos/options de teste, `saves/` real do projeto intocado (ou inexistente), zero processos launcher/jogo; reportar evidências completas (resultados, screenshots, hashes, limpeza).

Builds (obrigatórios):

```powershell
# jogo (workdir raiz do projeto)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test; cargo build --release
# launcher (workdir launcher/): mesmo PATH, CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target
cargo test
```

Escopo fechado: nenhum código-fonte muda (só docs + artefatos do snapshot). Defeito achado em smoke ⇒ `DONE_WITH_CONCERNS` com o defeito preciso, nunca correção unilateral.
