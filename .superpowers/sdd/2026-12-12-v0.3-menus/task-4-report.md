# Task 4 — Verificação final + snapshot v0.3.0-menus + READMEs — Relatório

Status: **DONE_WITH_CONCERNS** — todas as verificações funcionais passaram;
a preocupação é um defeito cosmético observado nos smokes (faixa da hotbar +
crosshair atrás das telas de menu), registrado com precisão abaixo e **não**
corrigido (escopo fechado desta tarefa: nenhum código-fonte foi alterado).

Escopo cumprido: nenhum `src/*.rs` tocado (mtimes mais recentes:
`main.rs` 23:31:40, `menu.rs` 23:29:33 — anteriores a esta tarefa);
mudanças = artefato do snapshot (`versions/v0.3.0-menus/`) + `README.md`
do jogo + screenshots de smoke + este relatório.

## Step 1 — Testes e build release (contagens reais)

Env por crate conforme o brief (`PATH` cargo+MinGW; targets ASCII
`voxel-target` / `voxel-launcher-target`):

| Crate | `cargo test` | `cargo build --release` |
|---|---|---|
| jogo | **139 lib + 11 bin + 0 doc = 150 passed, 0 failed** | OK (exe 27.950.965 bytes) |
| launcher | **45 lib + 0 bin + 0 doc = 45 passed, 0 failed** | n/a (não rebuildado; `launcher.exe` da raiz intocado) |

Warnings remanescentes (pré-existentes, aceitos nas T2/T3): variantes
`NewWorld`/`SaveWorld` nunca construídas e campos legados
`fov`/`render_distance`/`sensitivity` de `MenuUiState` nunca lidos.

## Step 2 — Snapshot v0.3.0-menus (antes do smoke do launcher) ✓

- `versions/v0.3.0-menus/voxel-skeleton.exe`: cópia do release,
  **27.950.965 bytes, SHA-256
  `37F0ACA8EA8F699F2F2CB363AF69072164F9D6791B624D353B08EC9276596F16`**
  (idêntico à origem em `voxel-target\release\`, conferido com
  `Get-FileHash` nas duas cópias e re-conferido na limpeza final).
- `manifest.json` no schema da v0.2: `version: "0.3.0-menus"`,
  `previous_version: "0.2.0-survival"`, `snapshot_date: "2026-12-12"`,
  `binary.{sha256,bytes}` acima, `tests: {lib:139, bin:11, total:150}`,
  `mechanics` (20 itens) cobrindo título clássico (logo/splash/botões/
  rodapé, fundo efêmero), selecionar mundo (busca/renomear/excluir),
  criar mundo (slug, seed, modo, dificuldade, cheats), carregamento
  progressivo em lotes, opções completas multipáginas persistidas,
  modo criativo, dificuldades, autosave com toast "Salvando…", packs.
  Parse validado (`ConvertFrom-Json`) e hash/bytes conferidos contra o
  manifesto: **match**.

## Step 3 — Smokes (tudo com `VOXEL_WORLDS_DIR` em temp; exe do snapshot)

Harness PowerShell próprio (script temporário em `%TEMP%\opencode`,
removido na limpeza): `Start-Process` com env explícita, screenshots por
`PrintWindow(PW_RENDERFULLCONTENT)` + par `CopyFromScreen` (janela movida
para 0,0 e `TOPMOST`), cliques **reais** via `SetCursorPos`+`mouse_event`
e digitação via `keybd_event` (como na T8/T10). Screenshots em
`.superpowers/sdd/2026-12-12-v0.3-menus/task-4-smoke/` (**110 PNGs**;
os pares `*-print.png` são a evidência limpa; `*-screen.png` podem ter o
overlay Lumi do usuário por cima). Raiz temp dos mundos:
`%TEMP%\opencode\voxel-t4-smoke` (`worlds/` + `options.json` ao lado dela);
cwd de todas as execuções do jogo = raiz do projeto; `saves/` real
inexistente antes e depois (ver Step 5).

### (a) Título clássico + boot efêmero — PASS

`VOXEL_WORLDS_DIR=<temp-a>\worlds` (pasta inexistente), sem
`VOXEL_WORLD`, pid 6728: vivo/respondendo após ~7 s de título, stderr 0.
Screenshot `a-title-classic-print.png`: logo **VOXEL SKELETON** com
sombra, splash amarelo inclinado ("100% Rust!"), **Um Jogador**,
**Multijogador** desabilitado, **Idioma: Português / Opções… / Sair do
jogo**, rodapés "MineRust 0.3.0-menus" (esq.) e crédito de fã (dir.),
sobre o mundo 3D ao fundo. **Temp vazia**: `files_under_tempA=0`,
`worldsA_exists=False`, `optionsA_exists=False` — tanto após os ~7 s
quanto após o fechamento gracioso (`CloseMainWindow`, exit OK);
**0 processos** restantes. O boot efêmero não persiste nada.

### (b) Selecionar Mundo (lista, busca, cancelar) — PASS

Mundo mínimo preparado por script em `worlds/busca-mundo/meta.json`
(sem chunks; `version 1`, nome "Mundo Busca Smoke", seed 777,
`game_mode "survival"`, `difficulty "normal"`, jogador mínimo) —
primeira tentativa falhou por BOM UTF-8 do harness (o jogo corretamente
ignorou o meta inválido na lista; corrigido gravando sem BOM, sem
nenhuma mudança de produto). Clique sintético em **Um Jogador** →
`b-select-list-print.png`: "Selecionar Mundo", busca vazia, item com
tile de grama, **Mundo Busca Smoke**, `busca-mundo • 2026-12-13
02:45:41`, `Sobrevivência • Normal • seed 777`; **Jogar Mundo
Selecionado**/**Renomear…**/**Excluir…** desabilitados sem seleção.
Clique no campo de busca + digitação sintética `busca` →
`b-select-search-print.png`: campo mostra **"busca"** digitado e a lista
filtrada continua mostrando o mundo (match case-insensitive). Clique
**Cancelar** → `b-back-title-print.png` (título; provado também pela
cadeia seguinte: o clique em **Opções…** do título funcionou logo
depois).

### (c) Criar Novo Mundo → Carregando → em jogo — PASS

Da seleção, clique em **Criar Novo Mundo** → formulário
(`c-create-form-print.png`, default "Novo Mundo"/pasta `novo-mundo`).
Nome: clique no campo, Ctrl+A, digitação sintética `smoke-v03`; Seed:
clique, digitação `4242` → `c-create-filled-print.png`: nome
**smoke-v03**, "Pasta: smoke-v03", Seed **4242**, Modo de Jogo:
Sobrevivência, Dificuldade: Normal, cheats desmarcado, Tipo de Mundo:
Default desabilitado. Clique **Criar Novo Mundo** + 16 frames rápidos
sequenciais (`c-loading-frame1..16`): o carregamento terminou antes do
frame 1 (< 1 s em release; restou o toast **"Salvando…"** no canto,
visível nos frames em jogo). Para registrar a tela de Carregando,
caçada separada via boot `VOXEL_WORLD=smoke-v03` com renderização 8 só
na options.json **temporária** (restaurada a 5 depois): frames
`c-loadhunt-frame2..34` mostram o fundo de terra com "Carregando
blocos…", barra verde e **16% → 22%** subindo (frame 35+ já em jogo;
tamanhos dos PNGs ~37,9 KB em loading vs ~211 KB em jogo confirmam a
transição). Em jogo (`c-ingame-hud-print.png`): 10 corações, 10 ícones
de fome, hotbar com tábuas ×16 no slot 1, crosshair. **Meta conferido em
disco**: `worlds/smoke-v03/meta.json` com `name "smoke-v03"`,
**`seed: 4242`**, **`game_mode: "survival"`**, `difficulty "normal"`,
`allow_cheats false`, `time_of_day 1297` (nasceu em 1000; avançou em
~15 s de jogo), inventário = tábuas ×16 no slot 0.

### (d) Opções (principal, vídeo, toggle persistido e restaurado) — PASS

Do título, **Opções…** → `d-options-main-print.png`: FOV "Normal (70)",
Dificuldade: Normal **desabilitada** (fora de jogo), Inverter Mouse Y:
Desligado, Sensibilidade 1.00×, Tela Cheia: Desligado, botões Vídeo…/
Controles…/Idioma…/Acessibilidade…, Concluído. **Vídeo…** →
`d-options-video-print.png`: Brilho 33%, Distância de Renderização:
5 chunks, FPS Máximo: Ilimitado, VSync/Indicador/Balanço todos "Ligado"
(azuis). Clique sintético em **Balanço da Câmera** →
`d-video-toggled-print.png`: botão vira **"Desligado"** (cinza).
**Concluído** (vídeo) + **Concluído** (principal) ⇒
`<temp>\options.json` criado com **`"view_bobbing": false`** (conferido
no log da execução e no arquivo). **Restauração**: reabrir Opções →
Vídeo → Balanço (religar) → Concluídos ⇒ `options.json` final com
**`"view_bobbing": true`** (arquivo conferido na íntegra: fov 70,
render 5, sensitivity 1.0, vsync true, fullscreen false, fov_effects
true, autosave_indicator true, lang "pt"). Nota: o `brightness` final
ficou `0.995` (slider 33% arredondado na ida-e-volta do draft —
comportamento do próprio app ao emitir as opções, numa temp descartada;
o campo exigido pelo brief, o toggle, foi restaurado).

### (e) Persistência (VOXEL_WORLD, autosave, hard kill, reabertura) — PASS

Reabrir `smoke-v03` via `VOXEL_WORLD=smoke-v03` (mesma temp): meta
pré-relaunch `time_of_day=1394, seed=4242`. Após ~11 s em jogo, meta em
disco `time_of_day=1592` (autosave de 5 s). **Hard kill**
(`Stop-Process -Force`): processo confirmado morto,
`PROCS-Persist-kill ZERO`; meta pós-kill **idêntico** (`1592`, seed
4242, survival/normal); `chunks/`: diretório existe, **0 arquivos
`.bin`** — nenhum bloco foi editado no smoke (input sintético de
quebrar/colocar não é alegado; só chunks sujos são gravados por
design; o roundtrip de chunk editado tem teste unitário verde
`save::load_chunk_into_restores_edited_block_in_new_world_same_seed`).
Reabrir de novo: sobe sem panic, vivo/respondendo, meta avança para
`time_of_day=1690` (continuidade provada em disco), screenshot
`e-reopen2-ingame-print.png` em jogo com HUD e toast "Salvando…",
stderr 0, fechamento gracioso, **0 processos**.

### (f) Launcher (3 versões + Jogar → título) — PASS (cliques reais)

Snapshot criado **antes** deste smoke (Step 2), conforme o brief.
`launcher.exe` da raiz (cwd = projeto, envs `VOXEL_*` removidas):
`f-launcher-versions-print.png` mostra **"3 encontrada(s)"** —
`0.3.0-menus` selecionada, `0.2.0-survival`, `0.1.0-skeleton` — e os
detalhes do manifesto novo (versão anterior 0.2.0-survival, data
2026-12-12, seed padrão 1337, caminho do exe em
`versions\v0.3.0-menus\`, tamanho 27950965 bytes = manifesto, SHA-256 do
manifesto `37F0ACA8…F16`, "Testes: lib 139 · bin 11 · total 150",
mecânicas). Clique sintético em **Jogar** (210,115 aprox. na janela
936×659): o jogo spawnou como filho (pid 9564, "Voxel Skeleton") e
`f-game-from-launcher-print.png` mostra a **tela de título clássica**
(logo/splash/botões/rodapé) — não direto num mundo, porque o launcher
remove `VOXEL_WORLD` do ambiente (e o fundo efêmero da v0.3 não grava
nada no perfil). Jogo fechado graciosamente, launcher fechado
graciosamente, stderr 0, **0 processos**; `launcher-settings.json`
**não** foi criado (pré/pós: inexistente).

**Honestidade:** quebrar/colocar bloco, sprint, voo e morte/respawn
**não** foram dirigidos por input sintético de gameplay — não alegamos
esses passes. A evidência deles é a suíte verde (150 testes, incluindo
`player::*, block::*, survival::*, save::*` da sobrevivência/criativo/
dificuldades) + inspeção de código, como nas fatias anteriores. Os
smokes ao vivo provam: título clássico e seu boot efêmero vazio,
seleção+busca+cancelar, criação completa pela UI (nome/seed
sintéticos) com meta em disco, tela de Carregando com % real, opções
multipágina com toggle persistido/restaurado, persistência entre
reaberturas com continuidade de `time_of_day`, e o launcher descobrindo
as 3 versões e lançando a v0.3 no título.

## Step 4 — README do jogo atualizado

`README.md` (somente o do jogo; `launcher/README.md` fora do escopo
deste passo — contagens dele, 45 testes, seguem corretas):
versão do snapshot `v0.3.0-menus`; seção de telas reescrita com o fluxo
clássico completo (título efêmero que não grava nada, selecionar com
busca/renomear/excluir, criar com slug/modo/dificuldade/cheats,
carregamento em lotes de 8/frame com %, pausa clássica) e a lista real
das Opções multipáginas (faixas e padrões); seção de dificuldades
(pisos de fome por dificuldade, Pacífica) e nova subseção do **Modo
Criativo** (quebra instantânea, colocar sem consumir, sem
sobrevivência, HUD sem corações/fome); seção de mundos atualizada
(`game_mode`/`difficulty`/`allow_cheats` no meta com defaults para
metas v1 antigos, pastas slug geradas, toast "Salvando…" do autosave,
`options.json` completa com migração da sensibilidade legada,
`VOXEL_WORLD` entrando via Carregando); controles conferidos (Esc
pausa, E inventário, Ctrl/double-W sprint, F voo já estavam); launcher
com o jogo v0.3 ainda ignorando SEED/RENDER/FOV/MEMORY; **contagens
reais 139+11=150** (corrigido o antigo 130+8=138); escopo v0.3,
limitações restantes (sem rebind de teclas, sem sons, cheats ainda sem
comandos, sem crafting/ferramentas/comida/mobs/entidades, mods e
protocolo Java por último) e roadmap atualizados.

## Step 5 — Limpeza total (confirmado por execução)

- Removidos: temps de mundos/options dos smokes
  (`%TEMP%\opencode\voxel-t4-smoke` e `voxel-t4-smoke-a`, recriados a
  cada fase; `Test-Path` = False ao final), harness
  `voxel-t4-smoke.ps1` e logs `voxel-t4-*.log` da temp, e
  `versions/v0.3.0-menus/profiles/` (criado pelo smoke do launcher —
  inexistente antes dele; continha só `default/settings.json` +
  pastas vazias do perfil), deixando o snapshot limpo.
- `versions/v0.3.0-menus/` contém **só** `voxel-skeleton.exe`
  (27.950.965 B) + `manifest.json`; hash re-conferido = manifesto
  (`match=True`).
- **`saves/` real do projeto intocado**: inexistente antes e depois
  (`Test-Path .\saves` = False nas duas conferências); nenhum
  `options.json` nem `launcher-settings.json` na raiz do projeto;
  nenhum `saves/` dentro do snapshot. Perfis pré-existentes de
  v0.1/v0.2 não foram tocados.
- `launcher.exe` da raiz intocado: 13.649.096 B, SHA-256
  `B7E8CC3AA774981429D4A48890F8FFA7333DCA3812A1026CD9A0BEF57D05FE63`
  (o mesmo documentado em `launcher/README.md`).
- **Zero processos** `voxel-skeleton`/`voxel-launcher` ao final de
  cada fase e na conferência final (`PROCS … ZERO`).
- Screenshots preservados em `task-4-smoke/` (110 arquivos; chaves:
  `a-title-classic-print`, `b-select-list/search-print`,
  `c-create-filled-print`, `c-loadhunt-frame3/6-print` (16%/22%),
  `c-ingame-hud-print`, `d-options-main/video-print`,
  `d-video-toggled-print`, `e-reopen2-ingame-print`,
  `f-launcher-versions-print`, `f-game-from-launcher-print`).

## Concerns

1. **Defeito cosmético (único defeito de produto achado): faixa da
   hotbar + crosshair atrás das telas de menu.** Nos screenshots do
   título clássico, da seleção e das opções aparece a faixa cinza da
   hotbar (canto inferior central) e o "+" da mira sobre o 3D, atrás
   dos menus. Causa por inspeção: o passe de HUD 3D não é gated por
   tela — `main.rs:1773-1776` monta `HudData` incondicionalmente e
   `renderer.draw(..., &hud)` (`main.rs:1812`) desenha o HUD pass
   (`render.rs:920-941`) também com `Screen` aberta (os corações/fome
   egui, ao contrário, só aparecem em jogo; a tela de Carregando é
   coberta pelo painel de terra opaco). Sem impacto funcional; não
   corrigido aqui (escopo fechado: docs + artefatos do snapshot).
   Registrado também como limitação no README.
2. **`chunks/` com 0 `.bin` nos smokes (c)/(e):** o brief pedia
   conferir meta/chunks; conferimos — o diretório existe, mas sem
   blocos editados (nenhum input sintético de quebra/colocação foi
   enviado) só chunks limpos existem em memória e nada é gravado, por
   design. Não é defeito (roundtrip de chunk editado coberto por
   teste unitário verde), mas o sub-check "arquivos em chunks/" não
   foi demonstrado ao vivo — fica sem alegação de passe.
3. **Primeira caçada ao Loading capturou a janela de console** em vez
   da janela do jogo (handle trocado do harness, corrigido poluindo
   pelo título "Voxel Skeleton"); e a primeira preparação do mundo
   mínimo usou BOM UTF-8 (meta corretamente ignorado pelo jogo).
   Falhas do harness de smoke, não do produto — ambas resolvidas e
   reexecutadas com evidência acima.
4. **Toast "Salvando…" pós-loading:** os frames em jogo logo após a
   criação mostram o toast (herdado da T3: a âncora de autosave é
   carimbada ao fim do loading, então o toast pode acender por ≤2 s
   sem save real naquele instante — concern já registrado na T3).
5. **Deriva de `brightness` (0.995) na options.json temporária** ao
   alternar/restaurar o toggle: o draft de Vídeo recalcula o
   multiplicador a partir do slider inteiro (33%), então emitir as
   opções regrava 0.995 em vez de 1.0. Comportamento do app ao
   persistir (temp descartada); o campo do brief (toggle) foi
   restaurado corretamente.
