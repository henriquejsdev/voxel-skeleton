# Task 3 — Integração no main.rs (v0.3) — Relatório

## Resumo por step do brief

### Step 1 — Boot efêmero + ações com loading
- `App.current_world_dir: Option<PathBuf>` substitui `world_dir`. Sem `VOXEL_WORLD` válido: `ephemeral_loaded()` = `World::new(1337)` + `ensure_area(0,0,load_radius)` em memória, jogador no `spawn_position`, `current_world_dir = None`; `save_all`, `save_doomed_dirty_before_ensure` e `load_missing_saved_chunks` são no-op nesse estado (nada é escrito em disco na tela de título).
- Com `VOXEL_WORLD` válido: mundo carregado pela tela de carregamento (`loading_center` no spawn, `Screen::Loading` no `resumed`).
- `start_loading(dir, seed_override, new_meta)` substitui `switch_to_world`: carrega via `load_world_from_inner` (meta + `GameMode`/`difficulty`/`allow_cheats` propagados em `LoadedWorld`), limpa meshes, grava meta de mundo novo, entra em `Screen::Loading`.
- Ações: `LoadWorld` (salva o atual se persistente via `save_all` no-op-safe; atalho quando é o mundo já carregado), `NewWorldData`/`NewWorld` via `create_new_world`, `DeleteWorld`, `RenameWorld`, `SetDifficulty`, `ContinueSelected` (Título: mais recente via `list_worlds`, via Loading; sem mundos + efêmero: fica no título; Pausa: retoma), `SaveWorld`, `ExitToTitle`, `Respawn`, `Quit` sobre os helpers existentes.
- `create_new_world`: slug único (`unique_world_slug`, sufixos `-2…`) sob `worlds_root()`; seed vazia ⇒ `random_seed()` (nanos de relógio ^ pid); meta com modo/dificuldade/cheats — **Criativo força difficulty `"normal"`** (também forçado no load de qualquer meta criativa); spawn calculado no mundo gerado; kit de tábuas só em Sobrevivência (`load_world_from_inner`); entra via Loading.
- `DeleteWorld`: valida `is_path_under_root(worlds_root(), dir)` (canônico com fallback lexical), `remove_dir_all`, e se era o carregado troca para o fundo efêmero **sem salvar antes** (`current_world_dir = None` antes de qualquer save) — nada ressuscita a pasta via autosave.
- `RenameWorld`: só `meta.name` (load+save do meta, pasta inalterada); atualiza `world_name` se for o mundo carregado.
- `SetDifficulty`: canonicaliza, atualiza `App.difficulty` + `survival.set_difficulty` e persiste o meta (`save_meta(current_meta())`).

### Step 2 — Loading progressivo por lotes
- `mesh_batch(center, radius, 8)`: malha no máximo 8 chunks faltantes por frame e retorna `(meshed, required)` reais dentro do raio de desenho; `% = meshed*100/required`, status `"Carregando blocos…"` enquanto `<100%` (`MenuUiState.loading`); ao completar ⇒ `Screen::None` e relógio de autosave reinicia (`last_autosave = Some(now)`).
- Centro do loading = chunk do spawn (`loading_center`); streaming normal em jogo usa o chunk do jogador, também em lote de 8/frame. `ensure_area` continua síncrono no load.

### Step 3 — Opções completas
- `App.options: menu::GameOptions` (o `GameOptions` local do main foi removido; `menu.rs` é a única fonte). Carga de `options.json` com defaults por campo (serde do menu) + **migração**: `clamped()` do menu converte sensibilidade legada `<0.1` rad/px dividindo por `0.0025` e clampa `0.5–2.5`. Persistida em todo `OptionsChanged`.
- Aplicação: `fov_base = options.fov`; raio de carga `render_distance+1`, mesh-scan/draw `render_distance` (`set_draw_radius`); sensibilidade efetiva `0.0025 × options.sensitivity` com sinais de `invert_x`/`invert_y` no `device_event`; brilho multiplica `daylight_at` antes de `set_daylight`; limitador de FPS no início de `render_frame` (sleep até o intervalo quando `max_fps > 0`); VSync troca o present mode (Fifo/Immediate com fallback Fifo via `desired_present_mode` + capacidades capturadas no `resumed`) ao aplicar e no boot; Tela Cheia via `window.set_fullscreen(Borderless/None)` ao aplicar e no boot; `lang` vai no `MenuUiState` todo frame (`options.clone()`); `fov_effects` desligado suprime o boost de FOV ao correr.

### Step 4 — Criativo, dificuldade, bobbing, toast, slug
- Criativo (`is_creative()` do meta carregado): quebra instantânea (progresso = 1.0 no primeiro frame segurando; bedrock continua inquebrável, sem drop nem exaustão no criativo), colocar sem consumir (pilha selecionada ou `HOTBAR[selected]` se o slot estiver vazio), `survival.tick`/dano de queda/exaustão de movimento ignorados (sem morte), gate de sprint liberado independente da fome, `MenuUiState.creative = true` (HUD sem corações/fome). Sobrevivência segue o loop da v0.2.
- Dificuldade no load: `survival.set_difficulty` a partir da string canônica do meta (também no respawn de jogador salvo-morto e nos `fresh_survival()`).
- Bobbing: campo `bob_phase`; em jogo, com `view_bobbing` e jogador no chão se movendo, `phase += deslocamento_horizontal × 1.8`; o olho ganha `sin(phase) × 0.045` em Y via `view_proj(..., bob_y)`.
- Toast: `last_autosave: Option<Instant>` atualizado em todo save bem-sucedido (`save_all` e `SetDifficulty`); `show_autosave_toast = salvou há < 2s` (o menu também respeita `options.autosave_indicator`).
- `MenuUiState.difficulty`: campo `String` canônico (`"normal"` no efêmero) alimentado do meta carregado todo frame; no `menu.rs`, `show()` sincroniza `current_difficulty` a partir dele a cada frame.
- Higiene do rename (`menu.rs`): `rename_target: Option<PathBuf>` capturado ao entrar no rename; clique simples durante o rename não troca o alvo, duplo clique sai do rename e joga; `has_selection` derivado da lista filtrada visível pela busca; mensagem de inválido `"O nome precisa de letras ou números"` (validade = ter ao menos um caractere alfanumérico; espaços/acentos slugificáveis são aceitos).

### save.rs (só display name)
- `list_worlds` preenche `WorldSummary.name` com `meta.name` (fallback: nome da pasta se vazio). Teste `list_worlds_skips_without_meta_and_orders_modified_desc` ajustado: meta do beta com `name = "Beta Display"` e expectativa `["Beta Display", "alpha"]` (os demais testes T1 usavam nome = pasta, seguem verdes).

## Testes
- Novos no binário (`src/main.rs`):
  - `legacy_options_sensitivity_rad_per_pixel_migrates_to_multiplier`: legado `{"fov":80,"render_distance":6,"sensitivity":0.0025}` ⇒ multiplier `1.0` (fov/rd preservados, defaults de vsync/fullscreen/lang); formato atual `1.5` passa intacto.
  - `unique_world_slug_suffixes_on_collision_and_slugifies_display_names`: `"Meu Mundo!" → "meu-mundo"`, colisões ⇒ `-2`, `-3`; slugificação de acentos/espaços.
  - `difficulty_canonical_roundtrips_and_falls_back_to_normal`.

## Evidência (comandos exatos)

Workdir `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`, env:
```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test
cargo build
```
- `cargo test` ⇒ **lib 139 passed; bin 11 passed** (8 anteriores + 3 novos); doc-tests 0. Rodado duas vezes, `EXIT=0` na segunda.
- `cargo build` ⇒ `Finished dev profile … EXIT=0`. Restam 2 warnings pré-existentes do contrato T2 (`NewWorld`/`SaveWorld` nunca construídas pelo menu; campos legados `fov`/`render_distance`/`sensitivity` de `MenuUiState` nunca lidos) — inofensivos.

### Smoke (só `VOXEL_WORLDS_DIR` em temp; `saves/` real intocado)
Executável `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe`, raiz temp `C:\Users\atale\AppData\Local\Temp\opencode\voxel-t3-smoke`:
1. Boot no título (sem `VOXEL_WORLD`), 7 s (> intervalo de autosave): `TITLE_SMOKE alive=True worlds_dir_exists=False options_exists=False files=0`; processo morto, `ORPHANS=0`, raiz temp nem foi criada — backdrop efêmero não persiste nada.
2. Extra: boot com `VOXEL_WORLD=smoke` na mesma raiz temp, 7 s: arquivo `worlds/smoke/meta.json` criado (mundo novo via Loading, seed padrão), processo vivo, `ORPHANS=0`; temp removido ao fim (`TEMP_CLEANED`).

## Arquivos alterados
- `src/main.rs` — integração completa (boot efêmero, loading por lotes, opções reais + migração, criativo, dificuldade, bobbing, toast, slug único, testes).
- `src/menu.rs` — só: campo `difficulty` no `MenuUiState` + sincronização em `show()`, `rename_target` + higiene do rename, `has_selection` filtrado, wording `"O nome precisa de letras ou números"`.
- `src/save.rs` — só: `WorldSummary.name` = display name do meta (+ ajuste do teste de listagem).

Nenhum outro arquivo tocado; nenhuma crate nova; assinaturas públicas dos demais módulos inalteradas.

## Self-review
- Efêmero nunca salva: todos os caminhos de escrita passam por `current_world_dir` (`save_all`, save-antes-de-eviction, reload de chunks) e retornam cedo com `None`; smoke do título por 7 s não criou sequer a raiz temp.
- Delete do mundo carregado: sem `save_all` antes do `remove_dir_all`, `current_world_dir = None` na troca para o efêmero; autosave/quit/close seguintes são no-op — sem ressurreição.
- Loading: percentual vem de contagem real de meshes do lote (centro = spawn); o streaming em jogo compartilha o mesmo lote de 8.
- Criativo: tick/dano/exaustão de movimento pulados por completo; `respawn_if_fallen` (void) mantido por segurança.
- Opções: migração coberta por teste com o JSON legado exato do brief; VSync tem fallback Fifo quando Immediate não é suportado.

## Concerns
- No término do loading, `last_autosave` é carimbado para reiniciar o relógio (pedido do brief); consequência: o toast "Salvando…" pode aparecer por até 2 s no início do jogo mesmo sem save real naquele instante. Se o revisor preferir só o relógio sem toast, separar âncora de autosave do timestamp do toast.
- Após falha de autosave com disco persistente, o relógio é rearmado mesmo sem sucesso (evita retry/log a cada frame); o toast pode acender por 2 s nesse caminho de falha — caso de borda, sem impacto em disco saudável.
- Bobbing: com `view_bobbing` ligado, o offset `sin(phase)` persiste parado ao parar de andar (a fase só avança em movimento); parar no pico do seno deixa o olho deslocado até o próximo passo. Segue a letra do brief; suavização/expiração pode refiná-lo depois.
- Warnings `dead_code` do contrato T2 (`NewWorld`/`SaveWorld`, campos legados de `MenuUiState`) permanecem — são contrato com o menu, fora do escopo T3 removê-los.
