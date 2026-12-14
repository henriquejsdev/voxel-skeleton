# Task 5 Report — Verificação final + snapshot v0.6.0-generation + README

Status: **DONE_WITH_CONCERNS** (snapshot, testes e smokes do jogo verdes;
o clique sintético em "Jogar" do launcher não foi alcançado — ver
honestidade abaixo — e os ícones dos itens de minério são tiles filler
magenta no atlas procedural, limitação pré-sinalizada registrada no
ledger da v0.6 e agora documentada no README/manifesto. Nenhum código
fonte foi alterado nesta tarefa.)

## Step 1 — Testes completos + release build (feito, verde)

Envs de build conforme o brief (jogo `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`,
launcher `C:\Users\atale\voxel-launcher-target`, PATH prefixado com
`.cargo\bin` + `mingw64\bin`):

- Jogo `cargo test` (raiz): **lib 205 passed / 0 failed**, **bin 20 passed /
  0 failed**, doc-tests 0 → `EXIT=0`. Total do jogo: **225**. Os 2 avisos
  dead-code pré-existentes em `menu.rs` (`NewWorld`/`SaveWorld`,
  campos de `MenuUiState`) seguem presentes, sem relação com a v0.6.
- Launcher `cargo test` (`launcher/`): **lib 45 passed / 0 failed**, bin 0,
  doc-tests 0 → `EXIT=0`.
- Jogo `cargo build --release`: `EXIT=0` (40,59 s; mesmos 2 avisos).
  Exe release: `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`,
  **28.134.078 bytes**.

## Step 2 — Snapshot v0.6.0-generation (antes do smoke do launcher, conforme o brief)

- Criado `versions/v0.6.0-generation/voxel-skeleton.exe` (cópia do exe
  release) e `versions/v0.6.0-generation/manifest.json` (19.415 bytes), no
  mesmo schema da v0.5: `previous_version: "0.5.0-crafting"`,
  `snapshot_date: 2026-12-13`, contagens reais do Step 1 (lib 205 / bin 20 /
  total 225), **SHA-256 `24AC695B93F75D5EF9C5C7A93005D8BBDE41E5E59B0F1F04E4350223A618F4FF`**,
  **28.134.078 bytes** (hash do arquivo copiado conferido igual ao do artefato
  release e ao registrado no manifesto).
- `mechanics` atualizado para a geração: 6 biomas terrestres + oceano por
  altura; superfície por bioma (oceano/praia/deserto com arenito/planícies
  nevadas/demais com grama+terra×3); deepslate `y ≤ 11` abaixo do sub-solo;
  8 minérios com bandas remapeadas (diamante sempre `y ≤ 17`; esmeralda
  9–62 só com altura ≥ 40) e densidade calibrada por linha (medido na T3:
  cobre 250 e ouro 108 blocos/9 chunks no fixture da seed 1337; esmeralda 0
  no fixture do spawn e 6 no chunk de montanha medido); árvores por bioma
  (plains 0,04%, floresta 3,5% carvalho/bétula, taiga 3,5% abeto cônico,
  nevadas 0,1% abeto, selva 10% `h ≤ 46`); cactos de deserto (0,4%, 1–3);
  drops de minério só com picareta correta e contagens fixas
  (cobre ×3, redstone ×4, lápis ×6); atlas 256×48/48 tiles (22–35 blocos
  novos; `icon_tile` 36–43 dos itens de minério sobre tiles filler magenta —
  ver Limitações); mantidas crafting de 7 receitas/ferramentas/durabilidade,
  telas/opções/criativo/dificuldades/persistência da v0.5.
- Manifesto validado por parse de volta (`ConvertFrom-Json`): versão,
  `previous_version`, contagens, SHA e bytes conferem com o exe ao lado.

## Step 3 — Smokes (temp `VOXEL_WORLDS_DIR`; exe do snapshot)

Todos os smokes do jogo rodaram o exe do snapshot
(`versions/v0.6.0-generation/voxel-skeleton.exe`) com cwd e
`VOXEL_WORLDS_DIR` dentro de um container temp
(`%TEMP%\voxel-t5-smoke`, removido na limpeza). Screenshots retidos em
`task-5-smokes/` ao lado deste relatório. Capturas via `CopyFromScreen`
da janela, com busca da janela pelo PID (título) após um primeiro
`b-ingame.png` ter capturado uma janela de console por handle obsoleto —
a captura (b) foi refeita e é a válida. Watermark "Ativar o Windows"
(intrusão do desktop, não do jogo) aparece no canto inferior direito das
capturas do jogo.

- **(a) Título efêmero — PASS.** Sem `VOXEL_WORLD`, `VOXEL_WORLDS_DIR` temp
  vazio: janela "Voxel Skeleton" viva após 7 s, stderr vazio (0 bytes),
  **0 arquivos no temp de mundos antes e depois do fechamento limpo**
  (`CloseMainWindow`, processo saiu). `a-title.png` (243.926 B, SHA-256
  `BFA4E132…46470`): logo VOXEL SKELETON, splash "Cuidado com creepers!",
  Um Jogador/Multijogador sobre terreno de grama com árvore à direita —
  **sem HUD vazando** (nada de corações/fome/hotbar na tela de título).
- **(b) Mundo novo via `VOXEL_WORLD` — PASS (captura refeita, ver nota).**
  `VOXEL_WORLD=t5gen2` em temp novo (seed 1337, survival/normal): após 14 s
  o processo estava vivo em jogo, stderr 0 bytes, `meta.json` criado no
  temp (spawn `[8,5; 38,0; 8,5]`). `b-ingame.png` (114.284 B, SHA-256
  `C3752215…168C`): **o que aparece de fato** — terreno plano de grama
  verde com manchas de terra exposta, duas árvores de copa "blob" à
  direita, faixa de areia e água no horizonte à direita; mira central,
  10 corações, fileira de fome e hotbar com tábuas×16 no slot 1 (a fileira
  da hotbar fica cortada na borda inferior da janela, como nas v0.4/v0.5).
  **Não alega deserto/neve**: o spawn (seed 1337, altura 38) cai em bioma
  de grama — deserto/neve por bioma estão cobertos pelos testes unitários
  da T3 (`biome_recipes_desert_and_snowy_columns` etc.), não por esta
  captura. A captura de reabertura (c) mostra o mesmo terreno.
- **(c) Persistência — PASS.** No run (b) original (`t5gen`), após entrar
  em jogo e esperar > 5 s, o `meta.json` já existia no temp **antes** do
  kill (autosave); o processo foi morto à força (`Stop-Process`, conforme
  o brief) e o meta conferido: 937 B, SHA-256
  `C6D59D8D…E1168`, mtime UTC `2026-12-13T13:47:33Z`, seed 1337,
  survival/normal, slot 1 = `minecraft:oak_planks` ×16 (kit inicial
  intacto), resto vazio; nenhum chunk editado (só o `meta.json` no temp —
  chunks gerados e limpos regeneram pela seed). Reabertura do mesmo mundo
  (`c-reopen.png`, 109.999 B, SHA-256 `4636A6F3…6E6F43CF`): mesma cena de
  grama/árvores/praia ao fundo, sem panic (stderr 0 bytes), fechamento
  limpo. Reabrir sem panic: sim; edição persistida além do kit inicial:
  não exercitada (sem input sintético de gameplay — ver "Não alegado").
- **(d) Launcher da raiz — lista PASS; "Jogar" sintético NÃO alcançado
  (best-effort honesto).** Lançado o `launcher.exe` da raiz (PID 3452):
  `d-launcher-list.png` (104.444 B, SHA-256 `2C2C6F74…CAC99BA`) mostra
  **6 encontradas** — **não cinco**: as cinco preexistentes (0.5…0.1) mais
  a v0.6, que aparece selecionada no topo
  (`voxel-skeleton 0.6.0-generation`), com detalhes batendo o manifesto
  (versão anterior 0.5.0-crafting, data 2026-12-13, seed padrão 1337,
  binário com 28.134.078 bytes, "Status do exe: encontrado", SHA-256
  `24AC695B…618F4FF`, testes "lib 205 · bin 20 · total 225" e a lista de
  mecânicas). O "cinco" do brief conta só as preexistentes; a descoberta
  real lista seis com a v0.6 selecionável — registrado como divergência
  de contagem do brief, não como defeito do produto.
  Clique sintético em **Jogar**: tentado por três métodos, sem processo
  de jogo observável — (i) `SetCursorPos`+`mouse_event` nas coordenadas
  do botão (janela confirmada por título/retângulo antes do clique):
  nenhum `voxel-skeleton` em 9 s; (ii) variante DPI-aware: a janela foi
  capturada em estado minimizado naquela rodada (retângulo inválido) e o
  clique se perdeu — rodada abortada sem alegação; (iii) `PostMessage`
  de `WM_MOUSEMOVE`/`LBUTTONDOWN`/`LBUTTONUP` com coordenadas de cliente
  do centro do botão, em três rodadas: na última, polling de 1 s × 12 do
  processo `voxel-skeleton` nunca viu processo algum, e a captura
  pós-clique pegou outra janela em primeiro plano (Discord) sobre o
  retângulo — descartada como evidência. **Não alegado:** "Jogar abriu o
  título do jogo". O caminho de spawn do launcher está coberto pelos
  seus 45 testes unitários (`build_launch_spec`/`launch`) e o exe do
  snapshot foi provado rodando diretamente em (a)–(c). Se o clique
  humano deve abrir o título, fica para verificação manual do operador —
  foi exatamente o limite que o brief marcou com "(sintético se viável)".
- **(e) Limpeza — PASS (detalhes no Step 5).**

**Não alegado (honesto):** quebra/colocação/craft/comer por input
sintético além do necessário para (b) **não** foram executados — nenhum
drop de minério foi minerado em smoke, nenhuma picareta foi craftada em
jogo, nenhum bloco foi quebrado/colocado. Essas evidências são as suítes
unitárias (205 lib + 20 bin do jogo, 45 lib do launcher) e a inspeção das
T1–T4. Tempos de quebra por ferramenta, durabilidade, drops por bloco ×
ferramenta (incl. contagens fixas ×3/×4/×6) e receitas repousam sobre
esses testes, não sobre gameplay sintético desta tarefa.

## Step 4 — README (feito)

`README.md` (raiz do jogo) atualizado: intro e ponteiro de snapshot para
`v0.6.0-generation`; **nova seção "Geração de mundo: biomas, minérios e
vegetação (v0.6)"** — seleção de bioma (6 + oceano), tabela resumida de
superfície por bioma (incl. praia e fundo de oceano), deepslate ≤ 11,
tabela dos 8 minérios com bandas remapeadas e drops com a regra da
picareta (contagens fixas de cobre/lápis/redstone marcadas), tabela de
árvores por bioma e cactos; parágrafo de ferramenta correta estendido
(arenito/deepslate/minérios) e tabela de drops de quebra atualizada
(neve→terra, cacto→si mesmo, arenito/deepslate/minérios só com picareta);
seção de resource packs para o atlas **256×48** (tiles 22–35 mapeados,
override antigo esticado para a grade 16×3); nota do launcher para
"o jogo v0.6"; contagens de teste reais (205 + 20 = 225; launcher 45 + 0);
seção de escopo renomeada para v0.6 com a novidade da geração no bloco
"incluído" e cavernas/estruturas nos não-objetivos; **limitações novas**:
sem cavernas/estruturas, drops fixos de cobre/lápis/redstone, remapeamento
de Y, cacto sem dano, ícones de minério magenta (36–43, sem caminho de
pack); roadmap com cavernas/estruturas. Controles: nada mudou (a tabela
existente já cobre quebra segurando/colocar/comer).

## Step 5 — Limpeza (feito, verificado)

- Container temp dos smokes (`%TEMP%\voxel-t5-smoke`) e scripts/logs
  `t5-*` em `%TEMP%\opencode` **removidos** (verificado ausente). As 5
  capturas válidas foram copiadas antes para `task-5-smokes/`.
- Processos: **zero** `voxel-skeleton`/`launcher` ao final (conferido
  após a limpeza). Todos os processos desta tarefa foram encerrados e
  verificados: jogos dos smokes (a/b/c/reabertura) fechados limpos ou,
  no passo de persistência, mortos após o autosave conforme o brief;
  as quatro instâncias do launcher lançadas para o smoke (PIDs 3452,
  5924, 12944, 6136) saíram via `WM_CLOSE`/fechamento. **Nenhum processo
  pré-existente foi tocado**: na conferência inicial e na pré-smoke do
  launcher não havia nenhum `voxel`/`launcher` rodando (o launcher de
  usuário mencionado no brief não estava aberto desta vez) — logo não
  houve PID pré-existente a preservar nem a reportar.
- Artefatos criados pelos smokes na árvore real **removidos**:
  `versions/v0.6.0-generation/profiles/` (o launcher criou
  `default/settings.json` de 83 B + pastas vazias no perfil) foi apagado
  após conferência do conteúdo (só itens do smoke); o snapshot v0.6
  termina com exatamente `voxel-skeleton.exe` + `manifest.json`.
  `launcher-settings.json` na raiz continuou inexistente (o launcher não
  o gravou). Perfis pré-existentes das outras versões (v0.1–v0.5) foram
  apenas listados, **não tocados**.
- `saves/` real: **intocado** — não existia antes (conferido no início)
  e continua inexistente; todos os mundos dos smokes viveram no temp.
- Hash final do snapshot conferido contra o manifesto:
  `24AC695B…618F4FF`, 28.134.078 bytes — bate.

## Concerns (precisos — sem correção unilateral, fora do escopo de docs)

1. **Ícones dos itens de minério são tiles magenta (36–47).** Inspeção de
   código: `Item::icon_tile()` devolve 36–43 para os 8 itens de minério
   (`src/inventory.rs`), mas `generate_atlas` só desenha tiles 0–35 e cai
   no fallback `[255,0,255,255]` para 36+ (`src/texture.rs`), e
   `TILE_PATHS[36..]` é `None`, então nem resource pack os substitui.
   Efeito: sem pack (e com pack), os drops de minério aparecem como
   quadrados magenta no inventário/hotbar. Já constava no ledger da v0.6
   como minor adiado da T1 ("tiles filler 36–47 magenta opacos — sentinela
   inofensiva"), mas "inofensivo" não se sustenta para quem minerar: é
   defeito visual de produto, não exercitado em smoke (nenhum minério foi
   minerado sinteticamente). Registrado como limitação no README e no
   manifesto; correção = desenhar tiles 36–43 em `generate_atlas` e/ou
   mapear `item/*.png` em `TILE_PATHS` — fora do escopo docs-only da T5.
2. **"Jogar" via launcher não demonstrado por clique sintético** (Step 3d):
   três métodos de input sintético falharam em acionar o botão de forma
   observável; a listagem/seleção da v0.6 está provada por captura e o
   spawn está coberto pelos testes do launcher, mas "clicar Jogar abre o
   título" **não** é alegado. Recomendado teste manual do operador ou um
   harness de input com janela em primeiro plano garantida (a captura
   pós-clique da última rodada pegou o Discord em primeiro plano — o
   ambiente de desktop interferiu nas tentativas).
3. **Brief dizia "cinco versões"; o launcher lista seis** (v0.1–v0.6 com a
   v0.6 selecionada). Divergência de contagem do brief, não do produto —
   registrada aqui e na captura `d-launcher-list.png`.
4. **Hotbar cortada na borda inferior da janela** nas capturas em jogo
   (slot 1 visível, fileira parcialmente fora da janela) — artefato de
   posicionamento já conhecido das v0.4/v0.5; o kit inicial está provado
   independentemente pelo `meta.json`.
5. Nenhum defeito de produto foi encontrado nos caminhos executados dos
   smokes (a)–(c): título efêmero sem escrita, mundo direto carregando,
   autosave + kill + reabertura sem panic, stderr sempre vazio.

## Evidência retida

- `task-5-smokes/a-title.png` — 243.926 B, `BFA4E132627C00380C4FDAF717028A00F6F84DA0F02AC61C06EAF04664146470`
- `task-5-smokes/b-ingame.png` — 114.284 B, `C37522153696D374D56C75AEA9F75514EAAC4C2371A9861363FC8E5E6CFA168C`
- `task-5-smokes/c-reopen.png` — 109.999 B, `4636A6F3EB9105CF6C70F7A27C278D049F3C1D0753989F656FBC539D6E6F43CF`
- `task-5-smokes/d-launcher-list.png` — 104.444 B, `2C2C6F74B12AA0E5A763E3DA5D2D7AA36F85C34A3A76A2B13C09882E8CAC99BA`
- `task-5-smokes/d-launcher-list4.png` — 85.804 B, `1DF0669307367F74663778314F5EABA91D329420491F98F15CCB3F838306313E`
- `versions/v0.6.0-generation/{voxel-skeleton.exe, manifest.json}` — exe
  28.134.078 B, SHA-256 `24AC695B93F75D5EF9C5C7A93005D8BBDE41E5E59B0F1F04E4350223A618F4FF`
