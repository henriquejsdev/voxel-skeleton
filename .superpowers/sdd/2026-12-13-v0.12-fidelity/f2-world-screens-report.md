# F2 — World screens: Select World / Create New World / Loading

Scope: `src/menu.rs` only (no other file touched). No subagents/reviewers dispatched.
Authoritative audit read first: `f6-menu-audit-report.md` §1.2, §1.3, §1.4 and the
cross-cutting table (§2: X1–X12). PT/EN values were read from the pack's own
`assets/minecraft/lang/{pt_br,en_us}.json` (read-only, in-memory) and are quoted below.

## What changed, per screen

### Loading (`show_loading_screen`, L1–L4)

- Full-screen dirt background through the new shared `paint_menu_dirt` (same tile path
  as before, 32 logical px tiles): the pack's `gui/menu_background.png` is preferred
  when the loader delivers it, else the atlas dirt tile (tile 2, `block/dirt.png`) with
  the historical gray-150 tint. The extra black 120 overlay is gone (Java has none).
- One centred `multiplayer.downloadingTerrain` line: **"Carregando terreno..."** /
  **"Loading terrain..."** at 35 % height, white with a 1 px shadow.
- Progress bar removed entirely. The meshing percent survives only as small (11 px)
  low-contrast gray text under the title and only while `pct < 100`; it is our
  addition, kept because it is useful for long loads and costs no vanilla fidelity
  beyond a subtle line. The old status string (hardcoded PT from main) is no longer
  painted, so EN mode is fully English (L2 effectively fixed). The bar itself: gone.
- L4 (spawn-prep phase mapping) not done: main only supplies one meshing percentage,
  so "Preparando área de nascimento: N%" cannot be distinguished from terrain load.

### Select World (`show_select_world_screen`)

- Full-screen classic layout over dirt (no dimmed 3-D world, no rounded dark window):
  centred title, search field at the top, world list, then the button grid.
- Rows are now hand-painted, clickable, full-width entries: grass icon (atlas tile),
  ellipsized name, `folder • date` line, `mode • difficulty [• cheats]` line; white
  outline when selected, light fill on hover, 48 px row height scaled by the same
  854-px reference scale as the title row. Seed is no longer shown (not vanilla).
- Search matches the display name **and** the folder name; vanilla placeholder
  "buscar mundos" / "search for worlds"; the "Buscar:" label is gone.
- Button grid in reference order: Play Selected World (full width), Create New World +
  Edit, Delete + Re-Create, Back. Re-Create is present but **disabled**
  ("Ainda não implementado" / "Not implemented yet") because there is no copy-world
  action in main. Edit opens the existing inline rename editor; Delete opens the
  existing confirmation. Both are now modal overlays (`egui::Window`) over the list
  instead of page swaps, with the vanilla question/warning wording. Back replaces the
  old "Cancelar".
- Empty list no longer redirects to Create World (SW8): the screen stays with
  "Nenhum mundo encontrado." and Create/Back available.
- List height derives from the screen (fills between the search box and the buttons)
  instead of a fixed 220 px.
- Existing actions all kept: play (button and double-click), create, rename, delete,
  back. Selection still requires the world to be visible under the current search.

### Create New World (`show_create_world_screen`)

- Full-screen dirt layout: centred title, tab strip **Jogo / Mundo / Mais**
  (`CreateTab`, new field on `GameMenu`, reset with the rest of the form), active tab
  marked by a white underline, tab content, bottom **Criar novo mundo / Cancelar**.
- Jogo tab: World Name field (default "Novo mundo"), folder-slug preview line,
  Game Mode button, Difficulty button (hidden in Creative, like vanilla), Allow
  Cheats as a full-width MC button showing `Sim`/`Não` (`ON`/`OFF`).
- Mundo tab: seed field with the vanilla hint "Deixe em branco para uma semente
  aleatória", the integer validation message, and a disabled `Tipo de mundo: Padrão`
  button ("Único tipo por enquanto").
- Mais tab: disabled "Experimentos" and "Pacotes de dados" buttons ("Em breve").
- All prior behavior kept: slug/folder rule, seed parsing (`Option<u64>`), cheats,
  survival/creative toggle, difficulty cycle, Create gated on a valid name and seed,
  Cancel returning to Title when there are no worlds or to Select World otherwise.

## F6 findings addressed / deferred

| ID | State | Note |
|---|---|---|
| SW1 | Addressed | Dirt + list background, no window frame. |
| SW2 | Deferred | World `icon.png` is not exposed to menu by main; grass tile kept. |
| SW3 | Addressed (Re-Create disabled) | Edit = rename editor, no separate Edit World screen. |
| SW4 | Mostly | Placeholder + folder matching; search icon not delivered by the loader. |
| SW5 | Addressed | Vanilla strings below. |
| SW6 | Addressed | Modal confirm with `selectWorld.deleteQuestion`/`deleteWarning`. |
| SW7 | Mostly | Custom rows, hover/selection, truncation; `world_list/join.png` not delivered. |
| SW8 | Addressed | Empty list keeps the screen. |
| SW9 | Addressed | List height from screen geometry. |
| CW1 | Addressed (tab shell) | Tabs + dirt; experiments/data packs are placeholders. |
| CW2 | Addressed | MC button `Permitir trapaças: Sim/Não`. |
| CW3 | Addressed | `Tipo de mundo: Padrão` (localized). |
| CW4 | Addressed | Vanilla seed label/hint. |
| CW5 | Kept deliberately | The folder-slug preview is useful and was explicitly kept as behavior; it is small gray text. |
| CW6 | Partially | Difficulty hidden in Creative; extra game modes deferred. |
| CW7 | Addressed | "Novo mundo" default, Create allowed with it. |
| CW8 | Deferred | Arbitrary-text seeds need hashing in main's world creation; integer-only kept. |
| CW9/CW10 | Addressed shell / deferred content | More tab has disabled placeholders. |
| L1 | Addressed | No bar, no percent label, vanilla text. |
| L2 | Addressed | `t(lang, ...)`; main's PT status string is no longer shown. |
| L3 | Addressed | Pack tile preferred, atlas fallback, no overlay. |
| L4 | Deferred | Single meshing percent from main. |
| X3 | Deferred | Nine-slice source margin still 4 px; mcmeta borders need loader support. |
| X4 | In scope only | The three screens; Pause/Options keep the window. |
| X6 | Addressed for menu.rs strings | Table below. |
| X9 | Addressed | World-row hover/selection. |
| X11/X12 | Deferred | Loading spinner and header/footer separators are not delivered by the loader. |

## String table (before → after, vanilla value)

| Where | Before (PT / EN) | After (PT / EN) |
|---|---|---|
| Title | Um Jogador | Um jogador |
| Title / Pause | Opções… / Options… | Opções... / Options... |
| Toggle rows | Ligado / Desligado (On / Off) | Sim / Não (ON / OFF) |
| Difficulty | Normal | Padrão (EN stays Normal) |
| Options | Campo de Visão (FOV) | Campo visual |
| Options | Sensibilidade do Mouse | Sensibilidade |
| Options (3x) | Inverter Mouse Y | Inverter mouse |
| Options | Tela Cheia | Tela cheia |
| Options | Vídeo… / Video… | Gráficos... / Video Settings... |
| Video page | Opções de Vídeo / Video Options | Ajustes gráficos / Video Settings |
| Video page | VSync | Sincronização vertical |
| Options | Idioma… / Acessibilidade… / Pacotes de Recursos… | Idioma... / Acessibilidade... / Pacotes de recursos... |
| Pause | Menu do Jogo | Menu do jogo |
| Pause | Voltar ao Jogo | Voltar ao jogo |
| Pause | Conquistas / Achievements | Progressos / Advancements |
| Pause | Dar Feedback | Feedback... |
| Pause | Reportar Bugs | Informar erros |
| Pause | Abrir para LAN | Abrir em LAN |
| Pause | Salvar e voltar ao título | Salvar e voltar ao menu principal |
| Death | Voltar ao título / Back to Title | Menu principal / Title Screen |
| Select World | Selecionar Mundo | Selecionar mundo |
| Select World | Buscar: + Nome do mundo | (label removed) buscar mundos / search for worlds |
| Select World | Jogar Mundo Selecionado | Jogar no mundo selecionado |
| Select World | Criar Novo Mundo | Criar novo mundo |
| Select World | Renomear… | Editar |
| Select World | Excluir… | Apagar |
| Select World | Cancelar (back) | Voltar / Back |
| Delete modal | Você tem certeza… | Deseja mesmo apagar esse mundo? + "«name» será perdido para sempre! (É muito tempo!)" |
| Create World | Criar Novo Mundo / Nome do Mundo / Modo de Jogo / Tipo de Mundo | Criar novo mundo / Nome do mundo / Modo de jogo / Tipo de mundo |
| Create World | Seed / Vazio = aleatória | Semente / Deixe em branco para uma semente aleatória |
| Create World | Permitir cheats | Permitir trapaças |
| Create World | Default (EN in PT mode) | Padrão / Default |
| Create World | Novo Mundo | Novo mundo |
| Loading | Carregando… + status | Carregando terreno... / Loading terrain... |

Note: the brief's arrow list ("Apagar"→"Excluir", "Progressos"→"Conquistas",
"Gráficos"→"Vídeo") points opposite to the pack. As instructed, the actual vanilla
lang values were followed: Excluir→**Apagar**, Conquistas→**Progressos**,
Vídeo→**Gráficos**, "Voltar ao título"→**Menu principal**, world type →**Padrão**.

## Background implementation

`GuiButtons` (already passed to menu by main through `gui_buttons_from_pack` /
`set_gui_buttons`) gained optional `background` (`gui/menu_background.png`) and
`list_background` (`gui/menu_list_background.png`) handles. `paint_menu_dirt` tiles
`menu_background` when present, else atlas dirt; `paint_menu_list_background` paints
the list tile when present, else a translucent black fill. No main.rs change is
needed. `needed_texture_keys` in `resourcepack.rs` does not currently request those
two pack files, so with this pack they are absent and the fallbacks paint; adding the
keys there (not my file) would light up the real tiles with no further change.

## Tests

`cargo test` (env: cargo + mingw64 on PATH, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`):

- lib: **304 passed**, 0 failed
- bin (includes 26 `menu::tests`): **99 passed**, 0 failed
- doc: 0
- Total **403 passed, 0 failed**, exit 0.

Five new pure tests: `select_world_layout_keeps_every_widget_on_screen_in_order`
(bounds/order at 320×240 … 1920×1080), `create_world_layout_tabs_and_footer_stay_on_screen`,
`dirt_tile_count_covers_rect` (including degenerate tile sizes), `ellipsize_counts_chars_not_bytes`
(UTF-8 accents), `difficulty_labels_follow_vanilla_pt`. All 16 pre-existing menu tests
still pass unchanged.

## Concerns / what is not verified

- The pack tiles/icons/separators/loading spinner are not delivered to menu because
  `resourcepack.rs::needed_texture_keys` is outside this slice; everything degrades as
  documented (atlas dirt, black list fill, no search icon).
- World icons remain the grass tile (SW2 needs main to pass `<world>/icon.png`).
- Re-Create has no implementation (disabled); Edit is the rename editor, not a full
  Edit World screen; seeds are integer-only (CW8).
- Tabs are `mc_button` with an underline, not `widget/tab*.png`; search/name/seed fields
  are native egui `TextEdit` (X2), styled square by the default egui look only.
- On very small windows the Create World tab content can overflow its content rect
  (egui does not clip); the layout itself stays on screen (tested at 320×240).
- No live run was performed (no GUI in this environment): painted layout is verified by
  geometry tests and compilation, not by a screenshot.
