# Fix HUD 3D atrás de menus (v0.3 follow-up) — Relatório

Status: **DONE** — gate do passe HUD 3D por tela aberta, highlight conferido e
gatado, snapshot v0.3.0-menus reempacotado, smokes título/opções/em-jogo verdes.

## Mudanças (arquivo:linha)

- `src/render.rs:772` — `Renderer::draw` ganha parâmetro `show_hud: bool`
  (após `hud: &HudData`; único chamador é o `main`).
- `src/render.rs:921-928` — passe 2 (HUD): quando `show_hud == false`,
  `hud_vertices` fica vazio e o passe de crosshair+hotbar nem é desenhado;
  o passe egui (menu/HUD de corações) fica intacto, como mandava o brief.
- `src/main.rs:1762-1767` — `let show_hud = self.screen().is_none();`
  (inclui `Loading` ⇒ sem HUD atrás do fundo; computado fresco no ponto do
  desenho, então a transição Loading→jogo no mesmo frame já sai correta) e
  `let highlight = if show_hud { self.aim_hit() } else { None };`.
  **Highlight conferido: NÃO era `None` com tela aberta** — `aim_hit()`
  (main.rs:1428) é incondicional e a caixa de seleção era montada todo
  frame; por isso foi gatado junto, como previa o brief.
- `src/main.rs:1817` — call site passa `show_hud` como último argumento.
- `README.md` (raiz) — removido o bullet de Limitações conhecidas
  "Faixa da hotbar e mira atrás dos menus" (ex-linhas 350-354).
- `versions/v0.3.0-menus/manifest.json:8-9` — `binary.sha256`/`binary.bytes`
  novos (abaixo). A lista `known_limitations` do manifesto **não tinha**
  entrada do HUD (8 itens, conferido) — nada a remover ali; contagens de
  teste inalteradas (139 lib + 11 bin = 150, nenhum teste novo).
- `versions/v0.3.0-menus/voxel-skeleton.exe` — recópia do release
  (`voxel-target\release\`), hash idêntico fonte↔snapshot.

## Testes e build (saídas reais, reexecutados na verificação final)

Env: `PATH` cargo+MinGW; `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`.

- `cargo test` → **139 lib passed + 11 bin passed + 0 doc, 0 failed**,
  `TEST_EXIT=0`.
- `cargo build --release` → `Finished release profile`, `BUILD_EXIT=0`
  (build inicial de 28,61 s; reexecução de conferência em 0,89 s, no-op,
  hash inalterado). Warnings pré-existentes em `src/menu.rs` (variantes
  `NewWorld`/`SaveWorld` nunca construídas; campos `fov`/`render_distance`/
  `sensitivity` de `MenuUiState` nunca lidos) — intocados, fora do escopo.

## Novo snapshot

- SHA-256: `E4C80DBE864F0993F4A134C80AAB463860F59D04F53BA71AC10DF23F11FA8219`
- Bytes: `27950801` (antes: `37F0ACA8…F16` / 27950965)
- Manifesto validado por parse (`ConvertFrom-Json`) e conferido contra o
  exe do snapshot: `hash_match=True`, `bytes_match=True`.

## Smokes (exe do snapshot, `VOXEL_WORLDS_DIR` em temp, cwd = projeto)

Harness PowerShell temporário (removido na limpeza): `PrintWindow`
(`PW_RENDERFULLCONTENT`) + `CopyFromScreen`, janela movida para 0,0/topmost,
clique real via `SetCursorPos`+`mouse_event`. Screenshots inspecionados
visualmente (`*-print.png`):

- **Título limpo — PASS:** logo VOXEL SKELETON, splash, Um Jogador/
  Multijogador/Idioma/Opções…/Sair do jogo e rodapés sobre o mundo 3D;
  **sem faixa de hotbar** no rodapé central e **sem crosshair** "+" no centro.
- **Opções limpo — PASS:** painel Opções aberto (FOV Normal (70),
  Dificuldade desabilitada, Sensibilidade 1.00×, Tela Cheia, Vídeo…/
  Controles…/Idioma…/Acessibilidade…, Concluído); **sem crosshair**
  atravessando o painel e sem faixa de hotbar atrás.
- **Em jogo (VOXEL_WORLD=smoke-fixhud direto) — PASS:** HUD 3D normal
  visível — faixa da hotbar no rodapé central com tábuas ×16 no slot 1
  selecionado, crosshair "+" no centro, 10 corações à esquerda, 10 fomes
  à direita e toast "Salvando…". `meta.json` do mundo temporário criado
  (seed 1337). stderr dos dois processos: 0 bytes; fechamento gracioso.

## Limpeza

- Processos `voxel-skeleton`: 0 antes e depois da limpeza final
  (`procs_after_cleanup=0`).
- Removidos: `%TEMP%\opencode\voxel-fixhud-smoke\` (mundos + screenshots +
  logs) e o harness `fixhud-smoke.ps1` (`Test-Path` = False para ambos).
- **Saves reais intocados:** `saves/` do projeto inexistente antes e depois;
  nenhum `options.json` na raiz do projeto.
- Snapshot contém só `voxel-skeleton.exe` + `manifest.json` (hash conferido
  acima).

## Concerns

1. O roadmap do `README.md:396` ainda diz "esconder a faixa da
   hotbar/mira quando há menu aberto" (mesmo bullet que fala do pacing).
   Ficou intocado por escopo ("só a linha da limitação" no README); é texto
   obsoleto pós-fix — vale remover o trecho numa próxima faxina de docs.
2. Nada mais: nenhum outro defeito observado; gameplay não foi dirigido
   por input sintético além do clique em Opções… (quebra/colocar/movimento
   seguem cobertos pela suíte verde de 150 testes, como nas fatias anteriores).
