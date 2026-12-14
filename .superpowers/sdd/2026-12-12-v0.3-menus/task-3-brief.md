### Task 3: Integração no main.rs (boot efêmero, loading progressivo, opções aplicadas, criativo)

**Files:**
- Modify: `src/main.rs` (principal), `src/menu.rs` (só: campo `difficulty` no `MenuUiState` + sincronização, higiene do rename), `src/save.rs` (só: `WorldSummary.name` = display name do meta)
- Test: `#[cfg(test)]` em `main.rs` (migração de options, slug único)

**Interfaces:**
- Consumes: T1 (`GameMode`/`Difficulty`/meta/summary), T2 (`menu` novo completo), v0.2 (eventos/setters/save).
- Produces (comportamento):
  - **Boot:** com `VOXEL_WORLD` válido ⇒ carrega aquele mundo pela tela de carregamento e entra em jogo. Sem env ⇒ **fundo efêmero**: `World::new(1337)` com área do spawn gerada em memória, jogador no spawn, `current_world_dir = None` — autosave/saves são **no-op** enquanto efêmero (nada é escrito em disco na tela de título).
  - **Loading progressivo:** `start_loading(dir, meta)`: mundo já preparado (via o caminho de load existente, com chunks do disco) entra em `Screen::Loading`; por frame, malhar no máximo **8** chunks faltantes dentro do raio de desenho ao redor do spawn; `% = malhados/exigidos×100` (status: <100% "Carregando blocos…"/progresso, ao completar ⇒ `Screen::None` e relógio de autosave reinicia). O streaming normal em jogo também malha em lote de 8/frame. A geração (`ensure_area`) continua síncrona no load do mundo (rápida); o progresso visível é o da malha.
  - **Ações do menu:** `LoadWorld` (salva o atual se persistente, carrega o destino via Loading), `NewWorldData` (slug único a partir do nome — sufixos `-2…`, pasta sob `worlds_root()`; seed vazia ⇒ aleatória por tempo+pid; meta com modo/dificuldade/cheats — **Criativo força difficulty `"normal"` persistida**; spawn calculado no mundo gerado; kit de tábuas só em Sobrevivência; entra via Loading), `DeleteWorld` (valida que está sob `worlds_root()`; apaga a pasta; se era o carregado, fundo volta ao efêmero), `RenameWorld` (só `meta.name` via load+save do meta; pasta inalterada; atualiza o mundo carregado se for ele), `SetDifficulty` (atualiza meta + `survival.set_difficulty` + salva meta), `OptionsChanged(GameOptions)` (aplica+persistir — ver abaixo), `ContinueSelected` (Título: mundo mais recente via `list_worlds`; Pausa: só retomar), `SaveWorld`, `ExitToTitle`, `Respawn`, `Quit` (como na v0.2, sobre os helpers existentes).
  - **Opções aplicadas de verdade:** estado do App passa a guardar `options: GameOptions` (de `menu.rs`) carregado no boot de `options.json` (serde com defaults por campo; **migração**: `sensitivity` numérica < 0.1 no arquivo antigo é rad/px ⇒ dividir por 0.0025 e clampar 0.5–2.5) e persistido em todo `OptionsChanged`. Aplicação: `fov_base = options.fov`; raio de carga = `render_distance+1`, mesh-scan/desenho = `render_distance` (`renderer.set_draw_radius`); sensibilidade efetiva `0.0025 × options.sensitivity` com sinais de `invert_x`/`invert_y`; brilho multiplica o `daylight_at` antes de `set_daylight`; limitador de FPS no início do frame (dorme até o intervalo quando `max_fps > 0`); VSync troca o present mode da superfície (Fifo/Immediate com fallback Fifo se não suportado) ao aplicar; Tela Cheia via `window.set_fullscreen(Borderless/None)`; `lang` vai no `MenuUiState` todo frame.
  - **Criativo** (meta do mundo carregado): quebra instantânea (progresso completa no primeiro frame segurando), colocar **sem consumir** (usa a pilha selecionada ou, se o slot estiver vazio, o bloco da paleta `HOTBAR[selected]`), `survival.tick`/dano de queda ignorados (sem morte), gate de sprint liberado independente da fome, `MenuUiState.creative = true` (HUD sem corações/fome). Sobrevivência segue o loop da v0.2.
  - **Dificuldade:** no load, `survival.set_difficulty` a partir do meta; `SetDifficulty` atualiza meta+survival+salva.
  - **Balanço da câmera:** campo `bob_phase`; em jogo, com `options.view_bobbing` e jogador no chão se movendo, `phase += deslocamento_horizontal_do_frame × 1.8` e o olho ganha `sin(phase) × 0.045` em Y.
  - **Toast de autosave:** `last_autosave: Option<Instant>` atualizado em todo save bem-sucedido; `MenuUiState.show_autosave_toast` = salvou há < 2 s (o menu também respeita `options.autosave_indicator`).
  - **MenuUiState.difficulty:** novo campo `String` canônico (`"normal"` no efêmero/título sem mundo) alimentado do meta carregado; no `menu.rs`, sincronizar `current_difficulty` a partir dele a cada `show` (boot direto sincroniza certo).
  - **Higiene do rename (menu.rs):** capturar `rename_target: Option<PathBuf>` ao entrar no modo rename; clique em outro mundo durante o rename não troca o alvo (ou sai do rename); `has_selection` derivado da lista **filtrada visível**; mensagem de nome inválido: "O nome precisa de letras ou números" (espaços/acentos são slugificados, não erro).
  - **save.rs:** `list_worlds` preenche `WorldSummary.name` com `meta.name` (fallback: nome da pasta se vazio), ajustando os testes da T1 que esperam o nome da pasta.

- [ ] **Step 1:** Boot efêmero + `current_world_dir: Option` (autosave/save no-op sem mundo) + fiação das ações (load/new/delete/rename/difficulty) com o caminho de loading.
- [ ] **Step 2:** Loading progressivo por lotes (malha 8/frame também no streaming) + status/% pro menu.
- [ ] **Step 3:** Opções completas: carga com migração (+ teste binário do legado `{"fov":80,"render_distance":6,"sensitivity":0.0025}` ⇒ multiplier 1.0), aplicação de tudo (fov/raios/sensibilidade/invert/brilho/FPS/VSync/fullscreen), persistência.
- [ ] **Step 4:** Criativo (loop + HUD flag), dificuldade aplicada, bobbing, toast de autosave; slug único de mundo novo com teste.
- [ ] **Step 5:** `cargo test` + `cargo build` verdes; smoke curto com `VOXEL_WORLDS_DIR` em temp (boot no título sem criar nada persistente, kill limpo, zero órfãos).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test
cargo build
```

Escopo: `main.rs` completo, `menu.rs` só nos pontos listados, `save.rs` só o `display_name`. Não altere assinaturas públicas dos demais módulos.
