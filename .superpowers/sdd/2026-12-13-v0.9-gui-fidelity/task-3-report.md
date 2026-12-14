# Task 3 report — verificação, smokes, snapshot `versions/v0.9.0-gui/`, README

**Status: DONE_WITH_CONCERNS** — um bug real encontrado por smoke (texturas
`gui/container/*` do pack nunca chegam ao menu; ver §3); nenhum código-fonte
foi alterado nesta tarefa (só `README.md`, a snapshot nova e este relatório).

Build env (os dois crates): `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"`;
jogo `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`, launcher
`CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target` (manifest
`launcher/Cargo.toml`). Workdir `voxel-skeleton/`. Sem git.

## Step 1 — suítes + release (contagens reais desta verificação)

- Jogo `cargo test`: **lib 239 passed, bin 26 passed, doc 0 — total 265, 0 failed.**
  Entre os verdes desta fatia: `player::sneaking_lowers_height_eye_and_moves_at_1_31_without_sprinting`,
  `player::sneaking_on_ground_stops_at_edge_while_standing_walks_off`,
  `player::sneak_is_ignored_while_flying_and_down_still_descends`,
  `tests::sprint_double_tap_350ms_window_and_w_held_gate` (bin),
  `menu::tests::hud_anchor_rect_matches_both_hotbar_modes`,
  `menu::tests::container_panel_scale_clamps_to_three_and_fits_screen`,
  `menu::tests::container_tex_rect_scales_texture_px_to_panel`,
  `world::tests::biome_water_color_all_variants_match_jar_report`,
  `texture::tests::compose_atlas_tints_pack_water_tile10_preserving_alpha`,
  `model::tests::fallback_cactus_has_three_boxes_with_research_bounds`,
  `mesher::tests::cactus_fallback_three_boxes_emit_fractional_vertices`.
- Launcher `cargo test --manifest-path launcher/Cargo.toml`:
  **lib 45 passed, bin 0, doc 0 — 0 failed.**
- Jogo `cargo build --release`: exit 0 (`Finished release profile`, 56,96 s);
  3 warnings pré-existentes de dead-code em `menu.rs` (variantes
  `NewWorld`/`SaveWorld`, campos `MenuUiState`, getter `container_sprites`) —
  nenhuma introduzida por esta tarefa (nenhum fonte tocado).

## Step 2 — snapshot `versions/v0.9.0-gui/`

- `voxel-skeleton.exe`: cópia do release acima — **28.285.700 bytes**,
  SHA-256 **`00E58E7C9617493C70874BF0CC8FED7E4DE46DB56ADE39FA740092CD2304F493`**
  (computado após a cópia com `Get-FileHash`; re-verificado no fim: manifesto
  bate com o disco em sha e bytes).
- `manifest.json`: mesmo formato do v0.7 (`name/version/previous_version/
  snapshot_date/binary{file,sha256,bytes,built_from,build_profile,toolchain}/
  default_seed/mechanics/tests/entry_points/scope_notes/known_limitations/
  roadmap`), `version: "0.9.0-gui"`, `previous_version: "0.7.0-pack-gui"`
  (a árvore é cumulativa: esta snapshot fecha **v0.8 models + v0.9 gui**,
  sem snapshot 0.8 separado — dito explicitamente nas mechanics/scope_notes),
  `tests: lib 239 / bin 26 / total 265`, `snapshot_date: 2026-12-13`.
  Mechanics novas/ajustadas: modelos element-based de pack com fallback
  (incl. cacto 3 caixas, tiles 44–47 de face), HUD ancorada na hotbar,
  inventário/bancada em painel de container na geometria vanilla,
  água do pack tingida `#3F76E4`, sprint confiável (Ctrl esq/dir +
  double-tap 350 ms latched), agachar (1,31 m/s, altura 1,5, olho +1,27,
  proteção de borda) e opções com sliders/títulos pintados. O bug de
  container (§3) está registrado nas mechanics **e** em known_limitations.
- Parse conferido: `ConvertFrom-Json` OK (47 mechanics).

## Step 3 — smokes (temp dir; exe da snapshot; evidência honesta)

Harness: reutilizado (somente leitura) o `smoke.ps1` da v0.7
(`.superpowers/sdd/2026-12-13-v0.7-pack-gui/task-3-smoke/`) + scripts
temporários derivados em temp (apagados na limpeza). Mundos sempre sob
`VOXEL_WORLDS_DIR` temporário; nenhum save real tocado. Janela 1280×740.

Observação de captura: com o pack grande do usuário carregado, **PrintWindow
capturou preto puro** (3 runs, até 90 s de espera) enquanto `CopyFromScreen`
mostrava o jogo renderizando normalmente (título e mundo legíveis) — artefato
do método de captura com pack, não do jogo (registrado como limitação de
harness no manifesto). As evidências abaixo dizem qual método gerou cada shot.

### (a) HUD em jogo — corações/comida logo acima da hotbar ✅ screenshot

- Sem pack (PrintWindow): `a-ingame-nopack.png` — 10 corações vermelhos
  **imediatamente acima** da hotbar à esquerda e 10 ícones de fome acima à
  direita, moldura da hotbar com tábuas ×16 no slot 0, crosshair ao centro,
  toast "Salvando…". Nenhum coração/fome nos cantos superiores.
- Com pack do usuário (CopyFromScreen): `pack-ingame-screen.png` /
  `pack2-ingame.png` — sprites de HUD do pack ativos (moldura de hotbar do
  pack, corações/fome de sprite logo acima dela alinhados às bordas, ícone
  de tábuas do pack com contagem 16), mesma ancoragem.

### (b) Inventário (E sintético) — fallback confirmado; textura de container do pack NÃO efetiva ⚠️ BUG

`pmkey:E` (PostMessage) abriu o inventário nas runs sem pack; com pack foi
preciso clique real (`clickrel` centro + `key:E` via `keybd_event` com a
janela em foreground) — as primeiras tentativas com `pmkey`/`key` sem
capturar o mouse não registraram (documentado, sem alegar input que não
chegou).

- Sem pack: `b-inventory-nopack.png` — painel claro fiel `#C6C6C6` com
  bisel, bonequinho de papel (cabelo marrom, camisa azul-clara, calça azul,
  sapatos escuros, sombra), 4 slots de armadura vazios à esquerda do
  modelo, slots de crafting 2×2 + resultado, offhand, livro de receitas
  verde desabilitado, grade da mochila e hotbar com tábuas ×16,
  mundo escurecido ao fundo. Segundo `E` fechou (`a-after-e.png` volta ao HUD).
- Pack do usuário via junction do cwd temp para
  `versions/v0.3.0-menus/profiles/default/resourcepacks` (zip de 434 MB
  com `gui/container/inventory.png` 256×256 confirmado por inspeção do zip):
  `pack3-inventory.png` — inventário abre e o HUD do pack estava ativo na
  mesma sessão, mas o painel é **pixel-a-pixel ≥95% idêntico ao fallback**
  (alinhamento por bbox do painel `#C6C6C6`: 61.305 iguais vs 2.901
  diferentes em amostragem 2 px; paleta `#C6C6C6`/`#8B8B8B`/bisel é a mesma
  do `inventory.png` vanilla por desenho do fallback). Sozinho, esse shot
  **não** prova textura-vs-fallback.
- **Discriminador sintético (pack temporário só de container):**
  `gui/container/inventory.png` magenta sólido 256×256 →
  `synth-inventory.png`: painel permaneceu **claro**, sem nenhum magenta.
- **Controle no mesmo pack sintético:** adicionado
  `block/grass_block_top.png` magenta → `synth-control-inventory.png`:
  terreno **magenta** ao fundo (pack carregado e aplicado ao atlas) com o
  painel de container **ainda claro**. Fica isolado: o pack carrega, o
  container é descartado antes do menu.
- **Causa pinpointada (leitura de código, sem correção — fora do escopo):**
  `src/resourcepack.rs:126-137` `needed_texture_keys()` monta o conjunto de
  chaves consumidas (tiles + `block/water.png` + overlay + keys de botão
  `GUI_BUTTON_TEXTURE_KEYS:99-103` + keys de HUD `HUD_TEXTURE_KEYS:107-117`)
  **sem** `gui/container/inventory.png`/`crafting_table.png`;
  `load_pack_textures` (linha 148) e os coletores de pasta/zip (linhas
  284–319) só decodificam chaves desse conjunto. Logo
  `container_sprites_from_pack` (`src/menu.rs:295-319`, fiado em
  `src/main.rs:1443` no reload e `:2768` no boot) sempre recebe `None` para
  os dois e fica no painel claro fiel. A pintura sobre textura existe no
  menu, mas é inalcançável com o loader atual. Correção futura de 2 chaves
  no filtro — **não aplicada** (tarefa proíbe mudança de fonte).

### (c) Opções — página aberta por clique sintético; sliders sem screenshot ⚠️ parcial

- `opt2-main.png` (CopyFromScreen): clique sintético no título abriu uma
  página de Opções (Resource Packs) com o título **pintado centrado com
  sombra** ("Pacotes de Recursos", estilo `mc_options_title`) sobre o mundo
  escurecido — evidência visual do restyle de títulos.
- A página Principal com os sliders pintados (`mc_slider`) **não** foi
  obtida em screenshot: cliques seguintes erraram o botão (cursor deformado
  pela captura de mouse / PostMessage sem efeito; uma tentativa capturou a
  janela de chat do operador cobrindo o jogo). Evidência de sliders:
  código `mc_slider`/`mc_options_title` no `menu.rs` (zero `egui::Slider`
  restante), suítes verdes e review aprovado da T5 — **sem** alegar shot
  que não existe.
- `opt-main.png`/`opt-title.png` da 1ª tentativa saíram com a janela
  minimizada (160×28) — descartados como evidência.

### (d) Descoberta pelo launcher ✅ por regra filesystem (GUI não lançada)

Evidência usada (sem lançar a GUI do launcher): leitura de
`launcher/src/manifest.rs:100-147` — `discover_versions` varre
`versions/*/manifest.json` parseável, anota metadados do exe nomeado no
`binary.file` e ordena por `snapshot_date` desc com desempate por versão
desc. Conferido em disco: 8 pastas (`v0.1.0-skeleton` … `v0.7.0-pack-gui`,
`v0.9.0-gui`), manifesto novo parseia e o exe existe com o tamanho do
manifesto; mesma data do v0.7 (2026-12-13), `"0.9.0-gui" > "0.7.0-pack-gui"`
lexicograficamente ⇒ a v0.9 ordena primeiro. Nenhum `profiles/` foi criado
(launcher nunca executado nesta tarefa).

### Sprint/agachar — evidência por teste, sem input sintético de gameplay

Conforme o plano: `sprint_double_tap_350ms_window_and_w_held_gate` (bin) e os
3 testes de sneak do `player.rs` verdes na suíte acima. Nenhum input
sintético de W/Ctrl/Shift foi usado como prova de gameplay.

## Step 4 — README (`README.md`)

- Intro: snapshot atual `v0.9.0-gui` + manifesto; modelos element-based
  (v0.8), HUD ancorada, sprint/sneak, água `#3F76E4` e opções pintadas.
- Controles: sprint Ctrl esq/**dir** + double-tap 350 ms latched; `Shift`
  esq/dir = agachar andando / descer voando.
- Telas: título ganha o botão **Mods** desabilitado (faltava no texto) e a
  nota de que o rodapé ainda lê `0.7.0-pack-gui`; Inventário descreve o
  painel de container/bonequinho/armadura/offhand/livro desabilitado +
  ressalva do bug; Opções descreve sliders/títulos pintados.
- Sobrevivência: frase do agachar (1,31 m/s, altura 1,5, olho +1,27,
  proteção de borda, degrau bloqueado). Geração: tingimento de água do pack.
- Resource packs: tiles 44–47 de face na tabela (sem "filler"), nova
  subseção de modelos element-based + container com a ressalva do filtro.
- Launcher: "o jogo v0.7" → snapshot v0.9.0-gui. Testes: 239 + 26 = 265.
- Escopo renomeado para v0.9.0-gui (fecha v0.8+v0.9), com parágrafos de
  novidade v0.8/v0.9; bullet fora-de-escopo de models atualizado; Limitações:
  bullet do bug de container no lugar do filler 44–47, bullets de degrau
  agachado e de slider (label 1 frame/arrasto absoluto), crafting cita o
  livro presente mas desabilitado; Roadmap troca o item de models pelo
  conserto do filtro + variantes. Menções históricas (v0.5/v0.6/v0.7)
  preservadas.

## Cleanup (lista completa)

Removidos e conferidos ausentes ao fim:

- `%TEMP%\opencode\voxel-v09-t3\` inteiro (shots `a-*`, `b-*`, `b2-*`,
  `b3-*`, `b4-*`, `pack-*`, `pack2-*`, `pack3-*`, `probe-*`, `synth-*`,
  `opt*`; cwd temporários `a/` `b/` `c/` com mundos `smoke09a/b/c`; pack
  sintético magenta; scripts `probe.ps1`/`probe2.ps1`/`smoke-screen.ps1`
  derivados em temp; logs `smoke-*.log`/`probe*.log`).
- Junction `%TEMP%\opencode\voxel-v09-t3\b\resourcepacks` removida com
  `rmdir` (alvo `versions/v0.3.0-menus/profiles/default/resourcepacks/`
  intacto — zip de 434 MB conferido presente após a remoção).
- Logs de suíte/build em `%TEMP%\voxel-v09-{game-test,launcher-test,release}.log`.
- Processos: todos os pids lançados pelos harnesses encerrados com
  `exited=True` (log de cada run); ao fim, `Get-Process voxel-skeleton` = 0.
  Nenhum launcher.py/exe foi morto (a GUI do launcher nunca foi lançada).
- Projeto: sem `saves/`, `resourcepacks/` ou `options.json` novos na raiz;
  `versions/v0.9.0-gui/` contém só `manifest.json` + `voxel-skeleton.exe`;
  nenhum `profiles/` criado sob a snapshot nova.

Arquivos alterados por esta tarefa (só os permitidos): `README.md`,
`versions/v0.9.0-gui/{voxel-skeleton.exe,manifest.json}` e este relatório.
Nenhum arquivo de fonte/código foi tocado.

## Concerns

1. **Bug de container (principal):** texturas `gui/container/*` do pack são
   ineficazes na v0.9.0-gui por omissão no filtro `needed_texture_keys()`
   (`src/resourcepack.rs:126-137`) — inventário/bancada mostram sempre o
   painel claro fiel. O painel fallback em si está correto e bonito nos
   shots; a textura do pack, que era metade da promessa da fatia, não
   aparece. Não corrigido por escopo da tarefa (sem mudança de fonte);
   manifesto e README registram o bug em mechanics/limitações.
2. **Sliders das Opções sem prova visual:** só a página Resource Packs
   (título pintado) foi fotografada; a Principal com `mc_slider` não saiu
   nos cliques sintéticos. Vale um playtest manual rápido.
3. **PrintWindow preto com pack grande:** artefato de captura (CopyFromScreen
   mostra o jogo íntegro); registrado para não virar falso bug no futuro.
4. Rodapé do título ainda lê `0.7.0-pack-gui` (string no código, fora do
   escopo de mudança desta tarefa) — documentado no README/manifesto.
