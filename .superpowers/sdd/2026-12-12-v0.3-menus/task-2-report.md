# Task 2 (v0.3) — Telas clássicas no menu.rs: relatório

## Resumo por tela (menu.rs, tudo via `t()` nos rótulos fixos)

- **Título clássico** (full-screen sobre o 3D, sem janela): logo "VOXEL SKELETON"
  com sombra deslocada (texto preto em +3,+3 sob o branco), splash amarelo
  inclinado (ver abaixo), **Um Jogador** → transição interna para `SelectWorld`
  (ou `CreateWorld` sem mundos), **Multijogador** desabilitado com tooltip
  "Chega na etapa de protocolo", fileira inferior **Idioma** (toggle rápido:
  devolve `OptionsChanged` com a outra língua), **Opções…**, **Sair do jogo**
  (`Quit`); rodapés "MineRust 0.3.0-menus" (esq.) e crédito de fã (dir.).
- **Selecionar Mundo**: busca por substring case-insensitive no nome; lista
  rolável com tile de grama do atlas, nome, `pasta • data` e
  `modo • dificuldade • seed` (+ `• Cheats`); clique seleciona (botão
  `selected`), duplo clique ou **Jogar Mundo Selecionado** devolve `LoadWorld`;
  **Criar Novo Mundo**, **Renomear…** (edição inline com Salvar/Cancelar →
  `RenameWorld{dir,new_name}`), **Excluir…** (sub-estado interno de confirmação
  "Você tem certeza que deseja excluir …?" com Excluir/Cancelar →
  `DeleteWorld`), **Cancelar** → Título (interno). Lista vazia ⇒ a própria
  tela redireciona para `CreateWorld`.
- **Criar Novo Mundo**: nome com default localizado ("Novo Mundo"/"New World")
  e preview da pasta slug abaixo (slugify + truncamento 32 + sufixos `-2`… em
  colisão com pastas existentes), seed em branco = `None` (aleatória no main),
  Modo cíclico Sobrevivência/Criativo, Dificuldade cíclica
  Pacífica/Fácil/Normal/Difícil desabilitada no Criativo, cheats (checkbox),
  Tipo de Mundo "Default" fixo desabilitado com tooltip; **Criar Novo Mundo**
  devolve `NewWorldData{name,seed,game_mode,difficulty,allow_cheats}`
  (strings canônicas), **Cancelar** volta à seleção (ou ao Título sem mundos,
  para não cair no redirect vazio→criar).
- **Carregando**: fundo de tiles de terra (tile 2 do atlas, grade 32px,
  tint cinza) escurecido por overlay preto alpha; status + `{pct}%` e barra
  com borda branca e preenchimento verde; sem botões. Sem `state.loading`,
  usa fallback (0, "Carregando…").
- **Pausa clássica**: Voltar ao jogo (`ContinueSelected`), Salvar e sair pro
  título (`ExitToTitle`, que já salva no main), Opções…, Conquistas e
  Estatísticas desabilitados (só referência visual).
- **Opções** (subpáginas internas Main/Video/Controls/Language/Accessibility;
  retorno configurável Título/Pausa via `options_return`; rascunho `opt` até
  o Concluído emitir `OptionsChanged(GameOptions)`):
  - Main: FOV 30–110 com rótulo "Normal (70)"/"Quake Pro (110)", Dificuldade
    cíclica desabilitada fora de jogo (`state.in_world`) emitindo
    `SetDifficulty` na hora, Inverter Mouse Y, Sensibilidade 0.5–2.5×,
    Tela Cheia, botões Vídeo…/Controles…/Idioma…/Acessibilidade…, Concluído.
  - Vídeo: Brilho 0–100% ↔ multiplicador 0.5–2.0, Renderização 3–8
    ("{n} chunks"), FPS Máximo cíclico 30/60/120/Ilimitado, VSync, Indicador
    de Autosalvamento, Balanço da Câmera.
  - Controles: lista somente-leitura dos bindings atuais (WASD, Espaço,
    Ctrl-duplo-W sprint, Shift descer, E, Esc, F voo, mouse quebra/coloca,
    1–9/rodinha), toggles Inverter X/Y, nota "rebind vem depois".
  - Idioma: rádios PT/EN — trocam na hora via rascunho (`effective_lang` usa
    o draft com opções abertas) e emitem `OptionsChanged` ao concluir a
    subpágina, voltando à Main.
  - Acessibilidade: Balanço da Câmera, Efeitos de FOV, Inverter Mouse Y
    (mesmos campos do rascunho).
- **Inventário/Morte/HUD** mantidos da T8 com rótulos via `t()` (nomes de
  bloco PT/EN em `block_name`); corações/fome somem quando `state.creative`;
  toast "Salvando…" no canto superior direito quando
  `state.show_autosave_toast && options.autosave_indicator`.

## Contratos produzidos

- `Lang { Pt, En }` (serde lowercase, `Default = Pt`, Copy/Clone/Debug/
  PartialEq/Eq) + `pub fn t(lang, pt, en)`.
- `GameOptions` completo em `menu.rs` (serde com default por campo:
  70/5/1.0/false/false/1.0/0/true/false/true/true/true/Pt; `sensitivity` é
  multiplicador 0.5–2.5) + `clamped()` (faixas da UI; legado rad/px < 0.1
  convertido ÷0.0025).
- `Screen::{SelectWorld, CreateWorld, Loading}`; DeleteConfirm é sub-estado
  interno (`delete_confirm`/`delete_target`), não variante.
- `MenuAction` ganha `NewWorldData{..}`, `DeleteWorld(PathBuf)`,
  `RenameWorld{dir,new_name}`, `SetDifficulty(String)`,
  `OptionsChanged(GameOptions)`. Ações legadas da T8 mantidas
  (`NewWorld{name,seed}` continua existindo ao lado de `NewWorldData`), exceto
  a antiga `OptionsChanged{fov,render_distance,sensitivity}`, substituída
  pela tupla — impossível manter as duas com o mesmo nome.
- `MenuUiState` ganha `options`, `loading: Option<(u8,String)>`, `creative`,
  `show_autosave_toast`, `in_world` (campos legados fov/render/sensitivity
  mantidos, hoje não lidos — `options` é a fonte).

## Splash

A **frase é sorteada na construção** do `GameMenu` (índice via nanos do relógio
misturado ao pid, sem crate rand) de listas paralelas PT/EN de 6 frases curtas;
a renderização escolhe PT/EN pela língua *atual*, então o toggle rápido de
idioma também troca o splash. Rotação real via
`egui::epaint::TextShape::with_angle(-0.35)` (~-20°): como o pivô é o canto
superior esquerdo, compenso com `Rot2::from_angle` × meia-size do galley para
manter o bloco centrado onde quero (canto direito do logo), amarelo, com pulso
senoidal de tamanho (±8%) como no Java.

## main.rs — ajuste mínimo de compilação (NÃO é a T3)

- Handler `OptionsChanged(GameOptions)` mapeia fov/render +
  sensitivity×0.0025 para o `apply_options` existente (persistência continua
  a de 3 campos até a T3).
- `NewWorldData{name,seed,..}` delega ao handler legado `NewWorld`
  (modo/dificuldade/cheats ignorados até a T3).
- `DeleteWorld/RenameWorld/SetDifficulty` → ramo vazio (`None` equivalente).
- Construção de `MenuUiState` ganha os campos novos derivados do estado atual
  (options montado de fov_base/render/sensitivity÷base + defaults,
  loading=None, creative=false, toast=false, in_world por tela).
- Lista de mundos agora é lida também em SelectWorld/CreateWorld (antes só
  Title) — sem isso seleção/criação ficariam vazias no interino.
- Conserto de compilação por causa da T1 já aterrissada em paralelo:
  `current_meta` escreve os campos novos com defaults
  (Survival/"normal"/false) e o literal `Survival{..}` ganha
  `Difficulty::Normal` — valores provisórios, a fiação real é da T3.

Limitações do interino (todas da T3): EN inalcançável (options montado sempre
com lang default), nome de exibição com espaço ("Novo Mundo") é recusado pelo
handler legado `valid_world_name`, delete/rename/dificuldade sem efeito,
opções novas não persistem/aplicam.

## Evidência de build/teste

Comandos exatos (PowerShell, workdir `voxel-skeleton`):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo build   # BUILD_EXIT=0 — Finished dev profile
cargo test    # TEST_EXIT=0
```

Resultado: lib 139 passed / 0 failed (inclui os 9 testes novos da T1; o
brief esperava 130+8 pré-T1), bin 8 passed / 0 failed, doc-tests 0.
Warnings restantes (aceitos pelo brief): variante `SaveWorld` nunca
construída (pausa clássica não tem botão Salvar isolado; `ExitToTitle`
salva) e campos legados de `MenuUiState` nunca lidos.

## Arquivos alterados

- `src/menu.rs` (reescrita das telas/contratos; fiação 3D/HUD da T8 mantida)
- `src/main.rs` (somente o ajuste mínimo de compilação acima)
- Este relatório. `save.rs`/`survival.rs`/`Cargo.toml`/lib intocados por mim.

## Self-review

- Conferi item a item contra o brief: contratos (`Lang`/`t`/`GameOptions`
  defaults/`Screen`/`MenuAction`/`MenuUiState`), cada tela e cada controle de
  Opções, tooltips literais ("Chega na etapa de protocolo", "Único tipo por
  enquanto"), barra de loading (tile 2, borda + verde), FOV 70/110, dificuldade
  desabilitada fora de jogo e no Criativo, brilho ↔ %, FPS cíclico, toast
  condicionado aos dois flags, HUD oculto no criativo.
- Textos **fora** do `t()` (intencionais): "VOXEL SKELETON" (nome próprio),
  "MineRust 0.3.0-menus" (versão literal do brief), "Default"/"Seed"/"VSync"/
  "seed" (iguais nas duas línguas), endônimos dos rádios ("Português"/"English"),
  status dinâmico do loading (vem do main, localizado lá na T3) e strings
  canônicas cruas de modo/dificuldade quando desconhecidas (fallback nos
  helpers de rótulo).
- Pendentes de menu: nenhum item do brief ficou na tela sem implementar; o
  que falta é a integração da T3 (efeito/persistência), listada acima.

## Concerns para a T3/coordenação

1. **Dificuldade atual nas Opções**: o contrato não traz a dificuldade do mundo
   no `MenuUiState`; o menu rastreia internamente (sync ao carregar mundo pela
   lista/criar). Boot direto num mundo não-Normal (ex.: VOXEL_WORLD) mostraria
   "Normal" até a T3 sincronizar — avaliar adicionar campo ao state na T3.
2. **Nome na lista**: `list_worlds` hoje expõe `name` = pasta; o rename grava
   só `meta.name`. Para o nome renomeado aparecer no título do item, a T3
   precisa expor `meta.name` no `WorldSummary` (a tela já mostra pasta e nome
   em linhas separadas).
3. **Contrato de entrada do main**: `worlds` precisa vir preenchido em
   Title/SelectWorld/CreateWorld (lista vazia em SelectWorld dispara o
   redirect para CreateWorld por design) e `loading` precisa casar com
   `Screen::Loading`.
4. Esc com Opções abertas dentro da Pausa fecha a pausa inteira (comportamento
   herdado da T8 no `handle_screen_key`); voltar uma página seria refinamento
   da T3.
5. O slug preview do menu espelha a regra esperada (slugify + `-2`…); a regra
   real de criação é da T3 — manter as duas alinhadas.
