# Task 10 report — Verificação final + snapshot v0.2.0-survival + READMEs

Status: **DONE_WITH_CONCERNS** (nenhum defeito de produto encontrado; as
preocupações são de evidência/ honestidade de smoke — ver "Concerns").

Escopo cumprido: nenhum arquivo de código-fonte foi alterado nesta tarefa
(o `src/*.rs` mais novo é `launcher/src/app.rs` 22:27, anterior a esta
tarefa; `Cargo.lock` do jogo 21:58, do launcher 20:45 — ambos pré-tarefa).
Mudanças: artefatos empacotados + `versions/v0.2.0-survival/` (exe +
manifesto) + os dois READMEs + este report + screenshots de smoke.

## Step 1 — Testes e builds release (contagens reais)

Env por crate conforme o brief (`PATH` com cargo+mingw; targets ASCII).

| Crate | `cargo test` | `cargo build --release` |
|---|---|---|
| jogo (`voxel-target`) | **130 lib + 6 bin + 0 doc = 136 passed, 0 failed** | OK (5m21s; exe 27.821.845 bytes) |
| launcher (`voxel-launcher-target`, workdir `launcher/`) | **45 lib + 0 bin + 0 doc = 45 passed, 0 failed** | OK (exe 13.648.584 bytes) |

Contagens conferidas em duas execuções do jogo (a primeira verbosa, com
os 136 nomes; a segunda `--quiet`, idêntica) e uma do launcher.

## Reempacotamento do launcher (antes dos smokes)

- `C:\Users\atale\voxel-launcher-target\release\voxel-launcher.exe` →
  `voxel-skeleton\launcher.exe` (sobrescreve o da v1): **13.648.584 bytes,
  SHA-256 `68493FBB962D8AF5168CA4D6C107748D6458585707347D99F371ED868D713AA0`**
  (idêntico ao hash da origem).
- O anterior era 13.592.754 bytes / `C7AD47E8…`.

## Step 3 (antecipado, conforme a ordem do brief para o smoke do launcher)

Criado `versions/v0.2.0-survival/` **antes** do smoke (c), para o launcher
listar as duas versões:

- `voxel-skeleton.exe`: **27.821.845 bytes, SHA-256
  `8D584E7B2277EC50D3DB07C93B40E321F2ECD5A10EB6B06FF5E8B40E42E2FE6B`**
  (idêntico ao release em `voxel-target`; conferido por `Get-FileHash`
  nas duas cópias).
- `manifest.json` no formato da v0.1 (mesmos campos):
  `version: "0.2.0-survival"`, `previous_version: "0.1.0-skeleton"`,
  `snapshot_date: "2026-12-12"`, `binary.sha256/bytes` acima,
  `tests: {lib:130, bin:6, total:136}` (contagens reais do Step 1),
  `mechanics` com save/autosave, sobrevivência, sprint+FOV, quebra
  segurando com rachaduras, inventário, menus egui
  título/pausa/opções/morte, dia/noite; limitações atualizadas (sem
  crafting/ferramentas/comida/mobs/entidades de item; morte mantém
  inventário; quebra à mão simplificada; RAM do launcher sem
  enforcement). Parse validado (`ConvertFrom-Json`) e hash/tamanho do
  exe conferidos contra o manifesto: **match**.

## Step 2 — Smokes (execução real, exe do snapshot p/ o jogo)

Harness PowerShell próprio em `%TEMP%\opencode\task10-*.ps1` (removido na
limpeza): `Start-Process` com env explícita, screenshot por `PrintWindow`
+ `CopyFromScreen` (janela movida p/ 0,−70 e `TOPMOST`, como na T8),
cliques reais (`SetCursorPos`+`mouse_event`, como na T8 — `PostMessage`
não dirige egui). Screenshots em
`.superpowers/sdd/2026-12-12-v0.2-survival/task10-smoke/` (26 PNGs:
par PrintWindow/screen de cada captura; os "`-screen.png`" podem ter o
overlay Lumi do usuário por cima — os `PrintWindow` estão limpos).

### (a) Título do jogo — PASS

`VOXEL_WORLDS_DIR=<temp>\task10-worlds`, sem `VOXEL_WORLD`, exe do
snapshot, cwd = raiz do projeto. Pid 10540 vivo/respondendo após 8 s,
stderr/stdout vazios, fechamento gracioso `CloseMainWindow` < 15 s,
processo confirmado morto. Screenshot (`a-title-screen.png`, 297.826 B;
`a-title-print.png`, 300.896 B): janela **VOXEL SKELETON** centralizada
sobre o mundo 3D (default ao fundo), **Continuar**, "Mundos salvos:
`default • seed 1337 • 2026-12-13 01:37:20`", **Novo mundo** com inputs
nome/seed, **Opções**, **Sair**. Ao fechar, só `<temp>/worlds/default/meta.json`
(840 B, seed 1337, `time_of_day=1000`, version 1) — nenhum `./saves` no
projeto.

### (b) Novo mundo + persistência (hard kill) — PASS com a ressalva dos chunks

Mesma temp + `VOXEL_WORLD=smoke-world`:

- Run 1 (pid 12736): em jogo após 7 s; screenshot `b1-play-screen.png`
  (219.454 B): **10 corações vermelhos** à esquerda e **10 ícones de
  fome** à direita acima da hotbar, hotbar com slot 1 (tábuas ×16)
  selecionado. Poll até o autosave: `meta.json` com
  **`time_of_day=1262`, seed 1337** (novo mundo nasce em 1000; 20
  ticks/s ⇒ > 5 s de jogo), inventário = tábuas ×16 no slot 0.
  **Hard kill** (`Stop-Process -Force`): processo confirmado morto,
  `meta.json` pós-kill idêntico (1262). `chunks/`: diretório existe,
  **0 arquivos `.bin`** — nenhum bloco foi editado no smoke (quebrar/
  colocar por input sintético não é viável, ver honestidade abaixo), e
  por design só chunks sujos são gravados; chunks puros regeneram da
  seed. (A persistência de chunk *editado* tem teste unitário verde:
  `save::load_chunk_into_restores_edited_block_in_new_world_same_seed`.)
- Run 2 (pid 2996, mesmo mundo): sobe sem panic, vivo após 7 s;
  screenshot `b2-reopen-screen.png` (219.428 B) igual ao HUD anterior.
  Poll do disco: **1262 → continua de onde parou**: meta precoce 1334 e
  meta final **`time_of_day=1434` ≥ alvo 1362 (=1262+100)**, **seed
  idêntica (1337)** — um reset p/ 1000 não alcançaria o alvo em ≤ 14 s,
  então a continuidade está provada pelo disco. Fechamento gracioso OK,
  stderr vazio, 0 processos restantes.

### (c) Launcher da raiz — PASS (cliques sintéticos reais)

`launcher.exe` da raiz (novo empacotamento), cwd = projeto, envs
`VOXEL_*` removidas da sessão. Pid 8140.

- Página **Versões** (`c-launcher-versions-screen.png`, 72.698 B):
  "2 encontrada(s)", `0.2.0-survival` selecionada e `0.1.0-skeleton`
  listada; detalhes do manifesto v0.2 (versão anterior, data, seed,
  caminho/tamanho do binário, SHA-256, "Testes: lib 130 · bin 6 ·
  total 136", mecânicas); botões Jogar/Verificar integridade/Abrir
  pasta/Atualizar; seletor de perfil `default` + criar/excluir perfil.
  (Imediatamente antes do clique de teste, a tela da Versões já era
  essa; o 1º clique sintético em Configurações só focou a janela —
  limitação do harness, não do app — e o 2º navegou.)
- Página **Configurações** (`c-launcher-settings2.png`, 41.902 B):
  Idioma PT/EN, Memória 2048 MB com o aviso amarelo de RAM sem
  enforcement, "Ao iniciar o jogo: Manter aberto/Minimizar/Fechar
  launcher", Salvar, caminho do `launcher-settings.json`.
- Clique **Inglês** → UI traduz na hora (`c-launcher-lang-en.png`);
  clique **Salvar** ⇒ raiz ganhou `launcher-settings.json` com
  **`{"lang": "en", "memory_mb": 2048, "on_launch": "keep"}`** e rodapé
  "Configurações do launcher salvas em …\launcher-settings.json"
  (`c-launcher-saved-en.png`).
- Clique **Português** + **Salvar** de novo ⇒ arquivo com **`"lang": "pt"`**
  (`c-launcher-saved-pt.png`) — estado restaurado antes da limpeza.

### (d) Jogar pelo launcher — PASS

Da página Versões (v0.2 selecionada), clique sintético em **Jogar**
(210,135): o jogo spawnou como filho do launcher (pid 2884, título
"Voxel Skeleton", respondendo) e o launcher **permaneceu aberto**
(`on_launch=keep`). Screenshot do jogo (`proc-2884-screen.png`,
331.070 B): abre na **tela de título** (centrada, `default • seed 1337 •
2026-12-13 01:40:08`, Novo mundo, Opções, Sair) — **não** direto no
mundo, porque o launcher remove `VOXEL_WORLD` do ambiente. Fechamento:
jogo por `CloseMainWindow` (exit < 15 s), launcher por
`CloseMainWindow` (exit < 15 s), **0 processos** voxel/launcher.

### (e) Limpeza — PASS (detalhes abaixo)

### Honestidade (o que NÃO foi exercitado ao vivo)

Quebrar/colocar bloco, sprint (Ctrl/double-W) e morte/respawn **não**
foram dirigidos por input sintético nesta tarefa — não alegamos esses
passes. A evidência deles é: suíte unitária verde (130+6, incl.
`block::tests::block_break_seconds_hand`, `player::tests::sprint_*`,
`survival::tests::*`, `save::tests::load_chunk_into_restores_*`,
`inventory::tests::*`) + inspeção de código (`main.rs:update_breaking`
hold-to-break com rachaduras e drop no inventário;
`Survival::can_sprint` fome > 6). Os smokes ao vivo provam: título,
HUD de jogo, autosave/meta, hard-kill + reabertura com continuidade de
`time_of_day`/seed, launcher (descoberta, Configurações persistindo,
Jogar → título), fechamentos gracefully e zero órfãos.

## Step 4 — READMEs atualizados

- `README.md` (jogo): controles novos (Ctrl/double-W sprint com salto de
  FOV, `E` inventário, `Esc` pausa, `F` voo já existia), seção de telas,
  loop de sobrevivência (exaustão→saturação→fome, regen, queda, morte
  mantém inventário, sem comida p/ comer), seção "Mundos salvos" (raiz
  `VOXEL_WORLDS_DIR`/`<cwd>/saves`, `meta.json` v1 + `chunks/<cx>_<cz>.bin`
  só sujos, autosave 5 s, `options.json` ao lado da raiz, `VOXEL_WORLD`
  pula o título), launcher com configurações separadas e envs
  scrubadas, escopo v0.2, limitações novas e roadmap atualizado.
  **Corrigida a contagem velha "70+1"** → 130 lib + 6 bin = 136 (grep
  "70" sem ocorrências no README).
- `launcher/README.md`: páginas Versões (+seletor compacto de perfil) e
  **Configurações do launcher** no lugar de Perfis/Mundos/Opções;
  `launcher-settings.json` (campos, defaults PT/2048/keep, clamp
  512–8192, tolerante); seção de lançamento reescrita (remoção exata das
  6 envs herdadas, `VOXEL_MEMORY_MB` sempre a partir das configurações
  do launcher, `VOXEL_TEXTURE_DIR` passa intacta de propósito, jogo
  v0.2 ainda ignora SEED/RENDER/FOV/MEMORY/PROFILE_DIR — isolamento
  real = cwd; por remover `VOXEL_WORLD`, Jogar sempre abre no título);
  testes 38 → **45**; hash/tamanho do `launcher.exe` atualizados
  (13.648.584 B / `68493FBB…`); árvore com `versions/v0.2.0-survival/`.

## Step 5 — Evidências finais e limpeza (confirmado por execução)

- `versions/v0.2.0-survival/` contém **só** `voxel-skeleton.exe` +
  `manifest.json` (parse OK; hash/bytes do exe = manifesto).
- `launcher.exe` (raiz): 13.648.584 B, SHA-256
  `68493FBB962D8AF5168CA4D6C107748D6458585707347D99F371ED868D713AA0`.
- Removidos: temp de mundos (`%TEMP%\opencode\task10-worlds`, com os
  `default/` e `smoke-world/` dos smokes), `task10-logs/`, `task10-state/`
  e os dois scripts `task10-*.ps1`; `launcher-settings.json` da raiz
  (não existia antes da tarefa — verificado no início); e
  `versions/v0.2.0-survival/profiles/` (criado pelo smoke do launcher
  nesta tarefa: `default` + `saves/default/meta.json` do título via
  Jogar), deixando o snapshot limpo.
- **Real `saves/` do projeto intocado**: inexistente antes e depois
  (`Test-Path .\saves` = False nas duas conferências); nenhum
  `options.json` na raiz. O perfil pré-existente
  `versions/v0.1.0-skeleton/profiles/default/settings.json` manteve o
  mtime de 21:36:29 (anterior a esta tarefa) — não foi tocado.
- **Zero processos** `voxel-skeleton`/`voxel-launcher` restantes
  (conferido após (b), após (d) e na limpeza final).
- Screenshots preservados em `task10-smoke/` (26 arquivos; pares
  PrintWindow/screen listados em (a)–(d)).

## Concerns

1. **`chunks/` vazio no smoke (b)** — o brief pedia conferir
   `meta.json` + arquivos em `chunks/`. Conferimos: o diretório existe,
   mas há **0 `.bin`** porque nenhum bloco foi editado (input sintético
   de quebra/colocação inviável) e só chunks sujos são gravados por
   design. Não é defeito de produto (teste unitário de roundtrip de
   chunk editado verde + meta/seed/tempo provados em disco após hard
   kill), mas o sub-check "arquivos em chunks/" **não** foi demonstrado
   ao vivo — fica registrado, sem alegação de passe.
2. **Data do título em UTC** (pré-existente, já documentado na T8):
   às ~22:40 locais (UTC−3) o título mostra `2026-12-13 …` nos
   screenshots (a) e (d). Cosmético; nenhuma correção nesta tarefa
   (escopo fechado).
3. **Rodapé de status do launcher em PT com idioma EN** (pré-existente,
   documentado na T9): com `lang=en`, o status "Configurações do
   launcher salvas em …" continuou em português (`c-launcher-saved-en.png`).
   Rótulos fixos traduzem; mensagens dinâmicas, não.
4. **Harness**: o 1º clique sintético na aba Configurações apenas focou
   a janela (o 2º funcionou — SetCursorPos/mouse_event reais); os
   `*-screen.png` do launcher/jogo podem ter o overlay Lumi do usuário
   (a `c-launcher-settings-screen.png` intermediária tem), mas os pares
   PrintWindow estão limpos e foram a evidência usada. Nada disso é
   comportamento do produto.
