# F6 — Menu / UI fidelity audit: every screen vs. Java 1.21.11

Research-only pass (v0.12 F6). No source file was edited. One subagent (this one); no subagents dispatched.

## Sources actually read

- Our code: `src/menu.rs` (all 5,000+ lines, every screen painter), `src/main.rs` (HUD/F3/F6 wiring, loading state, death flow, `MenuUiState`, key handling), `src/render.rs` (3D HUD pass).
- Java reference: the user's asset pack `versions/v0.11.0-mobs/profiles/default/resourcepacks/minecraft-assets-26.4.zip` (30,127 zip entries, listed read-only), plus prior research `2026-12-12-v0.6-research/jar-assets-report.md` (§1 GUI inventory, §2 fonts, §5 lang tables) and `jar-worldgen-report.md` (no loading-screen content — checked, nothing relevant).
- Operator-supplied Java screenshots (Select World, Create New World, Loading) were described in the task text; I could not read them, so their claims are used as given (marked "operator ref").

## Evidence rule for pack claims

Every "the pack has X" claim below comes from listing the actual zip entries under `minecraft-assets-26.4/assets/minecraft/textures/gui/` (and `lang/`, `font/`). Relevant verified entries:

- Root panels: `menu_background.png`, `menu_list_background.png`, `inworld_menu_background.png`, `inworld_menu_list_background.png`, `header_separator.png`, `footer_separator.png`, `inworld_header_separator.png`, `inworld_footer_separator.png`, `recipe_book.png`, `book.png`, `tab_header_background.png`. **There is no `options_background.png`** in 1.21.11 assets (the dirt tile is `menu_background.png`) — do not file it as missing.
- `container/`: `inventory.png`, `crafting_table.png`, … (26 legacy panels).
- `title/`: `minecraft.png`, `edition.png`, `realms.png`, `minceraft.png`, `background/panorama_0..5.png`, `background/panorama_overlay.png`.
- `sprites/hud/`: `crosshair.png`, `hotbar.png`, `hotbar_selection.png`, `hotbar_attack_indicator_{background,progress}.png`, `heart/{container,container_blinking,full,full_blinking,half,half_blinking,poisoned_*,withered_*,…}.png`, `food_{empty,half,full}.png` + `food_*_hunger.png`, `armor_{empty,half,full}.png`, `air{,_empty,_bursting}.png`, `experience_bar_{background,progress}.png`.
- `sprites/widget/`: `button{,_highlighted,_disabled}.png` (all with `.mcmeta`), `slider{,_highlighted}.png`, `slider_handle{,_highlighted}.png`, `checkbox{,_highlighted,_selected,_selected_highlighted}.png`, `text_field{,_highlighted}.png`, `tab{,_highlighted,_selected,_selected_highlighted}.png`, `scroller{,_background}.png`, `slot_frame.png`, `loading.png`, `page_{backward,forward}*`.
- `sprites/recipe_book/`: `button.png`, `button_highlighted.png`, `tab{,_selected}.png`, overlays, filters, pages.
- `sprites/container/`: `slot.png`, `slot_highlight_back.png`, `slot_highlight_front.png`, `slot/{helmet,chestplate,leggings,boots,shield,…}.png`.
- `sprites/icon/`: `language.png`, `accessibility.png`, `search.png`, `checkmark.png`, …
- `sprites/world_list/`: `join{,_highlighted}.png`, `warning{,_highlighted}.png`, `error{,_highlighted}.png`.
- `sprites/pause_menu/`: `bug.png`, `feedback.png`.
- `sprites/transferable_list/`: `move_{up,down}{,_highlighted}.png`, `select{,_highlighted}.png`, `unselect{,_highlighted}.png`.
- Lang: the pack ships **all** vanilla language files including `pt_br.json` and `en_us.json`.
- Font: `font/default.json` + `textures/font/{ascii,accented,nonlatin_european,ascii_sga,asciillager}.png`.

The PT-BR strings quoted below were read from the pack's own `pt_br.json` (read-only, in-memory), not re-translated.

## Severity scale

- **Critical** = unusable or wrong function.
- **Important** = visibly off from Java (layout, wrong asset, wrong behavior of an existing feature).
- **Minor** = polish (wording, 1–3 px, style).

Judgment: no screen is Critical today — every screen opens, is navigable and does its job. The worst gaps are visual/layout fidelity and missing interaction (graded Important). If the operator considers "cannot quick-move items" or "recipe book is a dead drawing" blocking, those two rows promote to Critical.

---

# 1. Per-screen audit

## 1.1 Title (`Screen::Title`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| T1 | Important | Bottom row: language button with the globe glyph (`sprites/icon/language.png`), accessibility button with its glyph (`sprites/icon/accessibility.png`). | Text squares: `"PT"`/`"EN"` and an **empty** label square (`menu.rs:2365-2413`). | Load both icon sprites through the pack loader (keys exist in the pack) and paint them inside the same rects; keep text fallback when absent. |
| T2 | Minor | Main column: Singleplayer / Multiplayer / (Realms) / Options / Quit. | Singleplayer / Multiplayer (disabled) / **Mods** (disabled, non-vanilla) (`menu.rs:2304-2330`); no Realms row although `title/realms.png` exists. | Replace the Mods row with the Realms sprite row (disabled is fine), or drop Mods from the title. |
| T3 | Minor | Splash is clickable (cycles phrases), sits rotated at the logo's right, and has hundreds of phrases + the `Mincerraft` easter egg (`title/minceraft.png`). | 6 phrases, not clickable, drawn via `draw_splash` (`menu.rs:2291-2300`, `3656-3669`). | Make the splash rect interactive → advance `splash_index`; add the minceraft easter egg if the logo ever becomes a sprite. |
| T4 | Minor | Logo is the art bitmap `title/minecraft.png` (1024×256) + `edition.png`. | Text wordmark "VOXEL SKELETON" 44 px with displaced shadow (`menu.rs:2271-2289`). | Deliberate clean-room choice (prior research §7.6); keep unless the operator wants pack art. Mark as accepted deviation. |
| T5 | Minor | Footer shows the running version (bottom-left) and copyright (bottom-right). | Hardcoded `"Voxel Skeleton 0.10.0-engine"` (`menu.rs:2426`) — stale (project is v0.12, Cargo.toml is 0.1.0). | Inject the version from `env!("CARGO_PKG_VERSION")` or a build var. |
| T6 | Minor | `menu.singleplayer` = "Um jogador"; `menu.options` = "Opções...". | "Um Jogador" (Title Case), "Opções…" (U+2026) (`menu.rs:2305`, `2385`). | String pass, see X6. |
| T7 | Minor | Buttons are 200×20 logical at GUI scale 2 → 400×40; every pixel multiple of the GUI scale. | 340×28 and 340×26 px, mixed heights, arbitrary scale (`menu.rs:2305`, `2314`, `319`). | Snap all widget sizes to one `gui_scale` integer (see X7). |

## 1.2 Select World (`Screen::SelectWorld`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| SW1 | Important (operator-flagged) | Full-screen dirt tile (`gui/menu_background.png`), list widget over `gui/menu_list_background.png`, header/footer separators, title at top, buttons at bottom. Operator ref: dirt background, world list with icons on rows, search on top, buttons Play Selected World / Create New World / Edit / Delete / Re-Create / Back. | Live 3-D world + flat black overlay (110 alpha) + centered dark rounded egui window (`menu.rs:2106-2109`, `2128-2161`; world backdrop `main.rs:4335-4349`). | Paint `menu_background.png` tiled full-screen on SelectWorld/CreateWorld (only Title keeps the panorama), draw `menu_list_background.png` behind the list, drop the window frame for these screens. |
| SW2 | Important | Each row shows the world's saved screenshot icon (world icon from the save). | Always the grass atlas tile (`menu.rs:2507-2510`, `2527-2533`). | Load `icon.png` from each world dir (main already lists worlds) or paint the world's spawn view; fall back to grass. |
| SW3 | Important | Buttons: Play Selected World; Create New World; **Edit**; **Delete**; **Re-Create**; **Back**. | Play; Create + "Renomear…" (inline editor); "Excluir…" + "Cancelar" (`menu.rs:2663-2724`). No Re-Create, no Edit screen, back is labelled Cancel. | Add `MenuAction::RecreateWorld` and a Back label; keep inline rename only as a secondary path. |
| SW4 | Minor | One search box, placeholder "buscar mundos" (`selectWorld.search`), search icon (`sprites/icon/search.png` exists). | "Buscar:" label + field, hint "Nome do mundo", matches display name only (`menu.rs:2444-2451`, `2507`, `2518`). | Drop the label, use the vanilla placeholder, match folder name too, paint the search icon. |
| SW5 | Minor | "Selecionar mundo", "Jogar no mundo selecionado", "Criar novo mundo" (pt_br.json). | "Selecionar Mundo", "Jogar Mundo Selecionado", "Criar Novo Mundo" (`menu.rs:2442`, `2666`, `2681`). | String pass (X6). |
| SW6 | Minor | Delete opens a modal confirm: "Apagar" / "Deseja mesmo apagar esse mundo?" (`selectWorld.delete`, `deleteQuestion`). | Whole screen replaced by an inline confirm page: "Excluir" / "Você tem certeza que deseja excluir \"name\"?" (`menu.rs:2453-2505`, `2464-2477`, `2481`). | Use the pack wording and keep it as a modal overlay over the list, not a page swap. |
| SW7 | Minor | Row: icon, name, folder/date, mode line; row width follows the list widget. | Row 448×54 hardcoded with name 16 px, date 12 px, a third line with seed + "Cheats" (`menu.rs:2523-2525`, `2536-2575`). Rows use the default egui button style, not the MC button sprite; long names are not truncated (text can clip). | Use the button sprite for rows, truncate names with ellipsis, drop the seed line (not vanilla), use `sprites/world_list/join.png` for the hovered row. |
| SW8 | Minor | Empty list keeps the screen (Create/Back still available). | Empty list silently redirects to Create World (`menu.rs:2099-2104`). | Keep Select World and show the empty list (Java behavior). |
| SW9 | Minor | List height fills the screen. | `ScrollArea` capped at 220 px (`menu.rs:2513-2515`). | Derive from screen height. |

## 1.3 Create New World (`Screen::CreateWorld`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| CW1 | Important (operator-flagged) | Tabbed screen over dirt: header tabs **Jogo / Mundo / Mais** (`createWorld.tab.*.title`; `widget/tab*.png` exist), then per-tab fields. Operator ref: tab header Game\|World\|More..., World Name field, Game Mode/Difficulty/Allow Cheats/Experiments buttons, Create New World / Cancel. | One flat form in a dark window: heading, name, folder preview, seed, mode, difficulty, cheats checkbox, world type row, Create/Cancel (`menu.rs:2728-2873`). | Paint tab header with `tab_header_background.png` + `tab*` sprites; split fields Game (name/mode/difficulty/cheats), World (seed/type/structures), More (experiments, data packs). |
| CW2 | Important | "Allow Cheats" is an MC button toggling "Permitir trapaças: Sim/Não" (`selectWorld.allowCommands`, `options.on/off`). | egui checkbox "Permitir cheats" (`menu.rs:2823-2826`). | Use `mc_button_sized` with the vanilla strings. |
| CW3 | Important | World Type row (World tab) with a "Customize" button. | Disabled button literally labelled `"Default"` (English in PT mode) (`menu.rs:2827-2835`). | Localize ("Padrão"), or hide the row until a second type exists. |
| CW4 | Minor | "Semente para o gerador de mundos" / "Deixe em branco para uma semente aleatória". | "Seed" + hint "Vazio = aleatória" (`menu.rs:2762-2767`). | String pass. |
| CW5 | Minor | No folder-slug line. | "Pasta: <slug>" preview (`menu.rs:2744-2749`). | Hide behind debug or drop. |
| CW6 | Minor | Game modes Survival/Creative/Adventure/Spectator/Hardcore; difficulty hidden in Creative. | Survival/Creative only; difficulty disabled in Creative (`menu.rs:2787-2821`). | Defer extra modes; hide rather than disable the difficulty row in Creative. |
| CW7 | Minor | Create is enabled with the default name "Novo mundo". | Create disabled until the name is valid; default "Novo Mundo" (`menu.rs:2730-2735`, `2838`). | Sentence case; allow Create with the default name. |
| CW8 | Minor | Seed accepts any text (hashed). | Only a `u64` parses; anything else is an error (`menu.rs:2768-2784`). | Hash arbitrary strings (same as Java's `String.hashCode`-style seed path) or keep a clear error. |
| CW9 | Minor | Java 1.21 header has a dark tab strip; window title is not repeated. | Heading "Criar Novo Mundo" inside the window plus no tabs (`menu.rs:2737`). | Covered by CW1. |
| CW10 | Minor | More tab: experiments and data packs. | Absent. | Defer with CW1. |

## 1.4 Loading (`Screen::Loading`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| L1 | Important (operator-flagged) | Dirt background + centered "Carregando terreno..." (`multiplayer.downloadingTerrain` in pt_br.json), **no progress bar, no percent**. Operator ref: dirt background, "Loading terrain..." text, no bar. | Progress bar + green fill + "N%" + status text (`menu.rs:2217-2244`; `2182-2246`). | Delete the bar and percent; keep one centered status label. If a percent is wanted for spawn prep, use the vanilla string only: "Preparando área de nascimento: %s%%" (`menu.preparingSpawn`). |
| L2 | Important | Localized text. | Status hardcoded Portuguese `"Carregando blocos…"` (`main.rs:4174`) — EN mode still shows PT, and it is not the vanilla phrase. | Route through `t(lang, …)` with "Carregando terreno..." / "Loading terrain...". |
| L3 | Minor | Tiles `gui/menu_background.png` (16×16) at GUI scale, no extra dark overlay. | Tiles atlas dirt (tile 2) at 32 px, grey 150 tint, then a black 120 overlay (`menu.rs:2187-2206`). | Use the pack's `menu_background.png` when present (it is), fallback to the atlas tile; drop the overlay or keep it very light. |
| L4 | Minor | Spawn prep shows a percentage in the string, not a bar. | Percent is meshing progress only. | Map phases: chunk gen → "Preparando área de nascimento", meshing → "Carregando terreno...". |

## 1.5 Options pages (`OptionsPage::{Main,Video,Controls,Language,Accessibility,ResourcePacks}`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| O1 | Important | Options main is a button hub: Gráficos..., Controles..., Música e sons..., Idioma..., Pacotes de recursos..., Acessibilidade..., Personalização da skin..., Chat..., Telemetria. | Mixes live sliders (FOV, sensitivity, brightness rows) and gameplay toggles into the hub (`menu.rs:3234-3368`). | Move sliders/toggles to Video; keep the hub as buttons. |
| O2 | Important | In-world options use `gui/inworld_menu_background.png`; from the title, the dirt/panorama screen. | Same world + black overlay + window as everything else (`menu.rs:2106-2109`). | Tie background to context (title vs in-world), same fix as SW1/P2. |
| O3 | Minor | "Gráficos...", "Pacotes de recursos...", "Acessibilidade...", "Concluído". | "Vídeo…", "Pacotes de Recursos…", "Acessibilidade…", "Concluído" (`menu.rs:3314`, `3349`, `3336`, `3361`). | String pass. |
| OV1 | Important | Sliders draw the `widget/slider*.png` track + `slider_handle*.png` handle and move on **click** as well as drag. | Slider is a button with text; value changes only while dragging (`menu.rs:1538-1574`, drag-only at `1557-1570`). | Paint the pack slider sprites; support click-to-jump. |
| OV2 | Minor | "Brilho", "Distância de renderização", "Sincronização vertical", "Campo visual", "Sensibilidade", "Inverter mouse". | "Brilho" ok; "Distância de Renderização", "VSync", "Campo de Visão (FOV)", "Sensibilidade do Mouse", "Inverter Mouse Y" (`menu.rs:2904`, `2939`, `3250`, `3291`, `3279`). | String pass. |
| OV3 | Minor | Graphics, Particles, Entity Shadows, Mipmap, GUI Scale, Fullscreen rows. | Only brightness, render distance, max FPS, VSync, autosave, bobbing (`menu.rs:2882-2963`). | Defer unsupported systems; add GUI Scale when X7 lands. |
| OC1 | Minor | Full key-binding list with click-to-rebind. | Static text list ("Reconfigurar teclas chegará depois") (`menu.rs:2972-3039`). | Defer; keep the list as read-only reference. |
| OL1 | Minor | Language list from all pack lang files (the pack ships ~150 including pt_br), with a search field. | Two radio buttons (egui style) (`menu.rs:3041-3067`). | Offer the pack's languages (pt_br, en_us) through the dirt list layout later. |
| OL2 | Minor | "Português (Brasil)" and "English (US)". | "Português" / "English" (`menu.rs:3044-3045`). | Match Java language names. |
| OA1 | Minor | Dozens of accessibility toggles (narrator, subtitles, high contrast, text background…). | 3 toggles (`menu.rs:3068-3106`). | Defer. |
| RP1 | Important | Two lists (Available / Selected) with pack icons, drag or arrow transfer (`transferable_list/*` sprites exist), Done/Cancel. | One checkbox list with ↑/↓ buttons and Done/Cancel/Open Folder (`menu.rs:3119-3231`; sprites `3125-3181`). | Split into available/selected lists and use `move_up/down`, `select/unselect` pack sprites. |
| RP2 | Minor | Selected pack's icon + description in a side panel. | Description under each row (`menu.rs:3163-3169`). | Move to a detail panel when RP1 lands. |

## 1.6 Paused (`Screen::Paused`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| P1 | Important | One column of full-width buttons, in order: Back to Game / Advancements / Statistics / Give Feedback / Report Bugs / Options / Open to LAN / Save and Quit to Title. | Two-column pairs, mixed widths, plus a non-vanilla **Mods** row (`menu.rs:3374-3424`). | Single column, vanilla order, remove Mods (or put it in Options). |
| P2 | Important | In-world menu background (`gui/inworld_menu_background.png` or blur) per Java. | World + black 110 overlay + window (`menu.rs:2106-2109`). | Use the in-world background tile. |
| P3 | Minor | "Voltar ao jogo", "Menu do jogo", "Abrir em LAN", "Salvar e voltar ao menu principal", "Progressos", "Feedback...", "Informar erros". | "Voltar ao Jogo", "Menu do Jogo", "Abrir para LAN", "Salvar e voltar ao título", "Conquistas", "Dar Feedback", "Reportar Bugs" (`menu.rs:3375-3417`). | String pass (X6). |
| P4 | Minor | Advancements/Statistics/Feedback/Report Bugs are live. | All disabled with "Em breve" tooltips (`menu.rs:3383-3393`). | Acceptable deferral; keep tooltips but use the vanilla names. |
| P5 | Minor | Heading "Menu do jogo" centered at top of the panel. | Heading inside the window (`menu.rs:3374-3376`). | Layout with P1. |

## 1.7 Inventory / Crafting Table (`Screen::Inventory`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| I1 | Important (operator-flagged) | Recipe book button from `sprites/recipe_book/button.png` (+ highlighted), toggles the recipe book panel (`gui/recipe_book.png` exists). | Hand-drawn grey book, hover-only, disabled (`menu.rs:3496-3505`, `4352-4432`); pack sprite never used. | Use the pack sprites and wire the toggle; the panel can be a stub list of matching recipes (we already have `match_recipe`). |
| I2 | Important (operator-flagged) | Full slot interaction: left/right click, shift-click quick move, drag distribution, double-click collect, Q drop, armor/offhand equip. | Left/right click and 1–9 swap only (`menu.rs:3526-3638`; actions handled in main). Armor/offhand are painted but dead (`menu.rs:3488-3493`). | Add shift-click (hotbar ↔ backpack ↔ craft), drag, double-click; wire the 4 armor + offhand slots once an armor system exists. |
| I3 | Important | 2×2 crafting grid item origins at texture (98,18)/(116,18)/(98,36)/(116,36). | Grid at (98,**15**) (`menu.rs:3515`). Measured from the pack's `gui/container/inventory.png` (read-only pixel probe, in memory): the #373737 slot-edge rows sit at y=17 and x=97/115 → item origins y=18, x=98/116. | Change `grid_y` for the inventory from 15 to 18. |
| I4 | Minor | Crafting table panel has the "Crafting" title; inventory has none. | No title on either panel (`menu.rs:3459-3494`). | Paint "Criação"/"Crafting" at texture (28,6) on the crafting table. |
| I5 | Minor | Empty slots show no tooltip. | Every empty slot says "Vazio"/"Empty" (`menu.rs:4471-4494`, called at `3535`, `3608`). | Suppress the tooltip for `None`. |
| I6 | Minor | Hovered slots get `slot_highlight_back/front` (both in the pack). | No hover highlight (`menu.rs:3526-3638`). | Paint the highlight sprites on hover. |
| I7 | Minor | Armor slots show ghost icons (`sprites/container/slot/{helmet,chestplate,leggings,boots}.png`, shield for offhand). | Bare bevel/outline (`menu.rs:3488-3493`, `3802-3813`). | Blit the ghost icons (pack has them) while empty. |
| I8 | Minor | No instruction text inside the GUI. | Instruction line under the panel (`menu.rs:3640-3652`). | Remove or move to a tooltip. |
| I9 | Minor | Slot numbers/counts use the bitmap font at the slot's GUI scale. | egui proportional font (`menu.rs:4198-4215`). | Font pass X1. |
| I10 | Minor | Recipe book panel is part of the inventory. | Absent (`gui/recipe_book.png` unused). | With I1. |
| I11 | Minor | Integer GUI scale; slots land on whole pixels. | Panel scale is fractional (up to 3.0, `container_panel_scale` `menu.rs:3698-3708`), so 18 px slots blur. | Round to integer scale (1, 2, 3). |
| I12 | Minor | Cursor stack is one slot icon with bitmap count. | Fixed 36 px icon, egui count text (`menu.rs:1691-1730`). | Size to the panel slot, font pass. |
| I13 | Minor | Container screens draw over the world without dimming it (pause is the one that dims/blurs). | Inventory dims the world (black 110 + daylight ×0.55) (`menu.rs:2106-2109`; `main.rs:4274-4281`). | Verify against the reference; likely drop the dim for containers. |

## 1.8 Dead (`Screen::Dead`)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| D1 | Important | Full-screen death overlay: large red "Você morreu!", cause-of-death line, "Pontuação: N", buttons Respawn / Menu principal at the bottom. | Small centered window: red title + separator + Respawn + Back to Title (`menu.rs:3427-3447`). | Full-screen overlay; add the cause line (expose last damage source from survival) and the score line (`deathScreen.score`). |
| D2 | Minor | "Menu principal" (`deathScreen.titleScreen`). | "Voltar ao título" (`menu.rs:3441`). | String pass. |
| D3 | Minor | Title is plain large red text, no separator, no panel. | `ui.colored_label` + `ui.separator` inside the window (`menu.rs:3430-3436`). | Part of D1 layout. |

## 1.9 HUD (no screen open; `paint_hud` + 3D pass)

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| HUD1 | Important | Hearts/food are 9×9 sprites on the 182×22 hotbar grid, sitting fully above the hotbar (8 px gap). | Icons fixed at 18 px, `row_y = anchor.top() - 16` → they span `top-25..top-7`, i.e. **overlap the hotbar by 7 px** and don't scale with the hotbar: at 1920 px the hotbar is 864 px wide, so vanilla hearts would be ~42.7 px, ours stay 18 px (`menu.rs:1952-2005`). | Derive `icon = frame_w * 9 / 182`, `step = frame_w * 8 / 182`, `row_y = anchor.top() - icon - gap`. |
| HUD2 | Important | Hunger icons anchor at the **right** edge and fill right → left. | `hunger_start_x = right - 10*step + 2`, then `i` increases to the right with `half_level(food, i)` → fills left → right (mirrored) (`menu.rs:1983-2005`). | Index icons from the right: `x = right - (i+1)*step`. |
| HUD3 | Important | Damage flash: hearts blink on damage (`heart/*_blinking.png` exist); regeneration/lost-heart jitter. | Only `container/full/half` loaded; no blink state (`menu.rs:242-256`, `1962-1981`). | Load the blinking variants, switch on a damage timer (already have `last_damage`-ish state in survival). |
| HUD4 | Important | Hotbar with selection frame and item icons + counts + durability. | If the pack hotbar is absent, the 3-D HUD draws sentinel quads (shade 0.4/0.9), no counts, no durability, no selection sprite (`render.rs:1633-1669`); the egui path does show counts (`menu.rs:2008-2068`). Inconsistent between pack/no-pack. | Always draw counts/durability in the egui path, or add them to the 3-D path; use `hotbar_selection.png` even without `hotbar.png` (both exist in the pack, so today the pack path wins — still fix the fallback). |
| HUD5 | Minor | XP bar (`experience_bar_*`), armor (`armor_*`), air (`air*`) sprites exist and are drawn when the systems exist. | Absent (no XP/armor/air systems). | Defer with the systems; sprites are ready. |
| HUD6 | Minor | `hotbar_selection.png` is 24×23 for a 20×22 slot → overhangs 2 px / 1 px. | Stretched to the full 20×22 slot rect (`menu.rs:2059-2066`). | Draw at slot ± the overhang. |
| HUD7 | Minor | No such element. | Autosave toast top-right (`menu.rs:2072-2086`). | Keep (option-gated) or move to a vanilla-ish spot. |
| HUD8 | Minor | Crosshair uses an inverted-colour blend. | Always white; pack sprite drawn normally (`menu.rs:1934-1948`). | Use egui's subtractive/blend mode if available, or keep (minor). |

## 1.10 F3 debug overlay

| ID | Sev | Java shows | Ours (`file:line`) | Fix sketch |
|---|---|---|---|---|
| F3-1 | Minor | Java F3 lines include version, dimension, XYZ, block, chunk + "in" chunk-relative, facing, biome, targeted block/entity, light, time (ticks + day), local difficulty, chunks cached/loaded/rendered. | fps, XYZ, chunk, block, facing, biome, targeted block, seed, time label, mode, difficulty (if not creative), light, chunks loaded/meshed (`menu.rs:1748-1816`; `main.rs:3759-3817`). | Add version, dimension, day/ticks, local difficulty, chunk-relative coords; align wording to Java ("Chunks: L/C/M"). |
| F3-2 | Minor | F3 combos: F3+B hitboxes, F3+G chunk borders, F3+H advanced tooltips, F3+F4 gamemode switcher; F1 hides HUD, F2 screenshot. | Only F3, F5, F6 are bound (`main.rs:3635-3652`); no F1/F2/F4 handlers. | Add F1/F2 and at least F3+G (chunk borders) in a later slice. |
| F3-3 | Minor | Debug screen stays visible over menus. | Suppressed whenever a screen is open (`main.rs:4667-4674`; `menu.rs:1274-1283`). | Draw it from the egui pass regardless of screen if open. |
| F3-4 | Minor | Java text has only a shadow, no panel. | Opaque black panel behind the text (`menu.rs:1836-1840`). | Optional style change. |

## 1.11 F6 entity preview

| ID | Sev | Java shows | Ours | Fix sketch |
|---|---|---|---|---|
| F6-1 | Minor | F6 is unbound in vanilla; this is a dev feature. | Cycles off → Pig → Cow → Sheep → Chicken (`main.rs:97-130`, `3640-3646`). Shares the mob models that the operator already flagged (chicken foot, mob lighting) — see §3. | Keep; fix the underlying model/lighting complaints in the entity slice. |

---

# 2. Cross-cutting findings

| ID | Sev | Finding | Evidence | Fix sketch |
|---|---|---|---|---|
| X1 | Important | All text is egui's proportional font; the pack ships the bitmap font system (`font/default.json`, `textures/font/{ascii,accented,nonlatin_european}.png`). Text is the biggest "not Minecraft" tell on every screen. | `menu.rs` uses `egui::FontId::proportional` everywhere (`1475`, `1510`, `1818`, `3658`, …); pack entries listed above. | Hand-authored 8×8 bitmap font (ASCII + PT accents), integer-scaled; register as an egui font family. |
| X2 | Important | Native egui widgets remain: `TextEdit` (search, world name, seed, rename), `Checkbox` (cheats), `Radio` (language), `ScrollArea` (lists). The pack ships `text_field*`, `checkbox*`, `tab*`, `scroller*` sprites. | `menu.rs:2444-2451`, `2609-2612`, `2741-2743`, `2763-2767`, `2823-2826`, `3044-3045`, `3136-3171`. | Custom egui widget wrappers that 9-slice the pack sprites; at minimum style egui's widgets to square corners + gray palette. |
| X3 | Important | Button nine-slice uses a hardcoded 4 px source margin; the pack's `button.png.mcmeta` declares nine-slice border 3 (verified in the prior research §1.3). Sliders never use `slider*` sprites. | `menu.rs:145-149`, `1538-1574`. | Parse `.png.mcmeta` borders in the loader; default to 3 for buttons. |
| X4 | Important | Every non-title screen uses the live world + flat black overlay + rounded dark window; the pack's menu backgrounds and separators are unused. | `menu.rs:2106-2109`, `2128-2161`; pack entries `menu_background.png`, `menu_list_background.png`, `inworld_menu_background.png`, `*_separator.png`. | A `MenuBackground` enum per screen (Panorama for title, Dirt for select/create/loading, Inworld for pause/options in-world), painted before the widgets. |
| X5 | Minor | Tooltips are egui-styled; pack has `sprites/tooltip/background.png` (nine-slice) + `frame.png`. | `on_hover_text` calls throughout. | 9-slice the tooltip background once X3's mcmeta support exists. |
| X6 | Important | PT strings are hand-written and systematically diverge from the pack's `pt_br.json`: Title Case on every word vs Java's sentence case, plus specific words. Verified pairs: Um Jogador→"Um jogador"; Criar Novo Mundo→"Criar novo mundo"; Excluir→"Apagar"; Voltar ao título→"Menu principal" (death) / "Voltar ao menu principal" (toTitle); Conquistas→"Progressos"; Normal→"Padrão"; Ligado/Desligado→"Sim"/"Não"; Vídeo…→"Gráficos…"; VSync→"Sincronização vertical"; Abrir para LAN→"Abrir em LAN"; Jogar Mundo Selecionado→"Jogar no mundo selecionado"; Selecionar Mundo→"Selecionar mundo"; Dar Feedback→"Feedback..."; Reportar Bugs→"Informar erros". | `menu.rs` label calls; `pt_br.json` read from the pack. | One data-only pass replacing every PT literal with the pack value (EN with `en_us.json`). |
| X7 | Minor | No GUI Scale option (`options.guiScale` in Java). All sizes are logical points, so the UI is tiny on 4K and the HUD icons don't track the hotbar. | `GameOptions` (`menu.rs:738-769`) has no gui_scale field. | Add `gui_scale: u32` (auto/1..4), multiply every widget size; fixes HUD1/I11 at the root. |
| X8 | Minor | Rounded corners and soft egui styling (window radius 8, tooltips) vs Java's hard pixel edges. | `menu.rs:2137-2140`; egui default style elsewhere. | Square corners + 1 px black borders in a custom egui style. |
| X9 | Minor | No hover state on the world list rows or container slots; pack `world_list/join.png` and `container/slot_highlight_*` exist. | `menu.rs:2523-2580`, `3526-3638`. | Paint hover variants. |
| X10 | Minor | Fixed pixel text sizes (logo 44, heading 16-20, rows 11-16) don't scale with the window; long world names/status strings can clip. | `menu.rs:2280-2288`, `2536-2575`, `2211-2215`. | Part of X7; truncate long strings. |
| X11 | Minor | Animated `widget/loading.png` spinner unused on Loading (and any async wait). | Pack entry `sprites/widget/loading.png` + mcmeta; `menu.rs:2208-2245` draws a bar instead. | Use the spinner if any loading state keeps a widget (with L1). |
| X12 | Minor | `header_separator.png` / `footer_separator.png` unused (list screens in Java use them). | Pack entries listed; `menu.rs` uses `ui.separator()` (`2443`, `2655`, `2738`, …). | Paint the pack separators in the list screens. |

---

# 3. Known operator complaints — where they land

Folded in as given, not re-investigated:

| Complaint | Where it lands | Notes |
|---|---|---|
| Steve texture / anim / hand | Inventory doll `build_skin_doll_mesh_for` (`menu.rs:643-704`) + in-world hand (`main.rs:4602`, `build_hand_vertices`) | The doll is a 3/4 approximation with no overlays (hat/jacket/sleeves); the in-world hand is separate. |
| Chicken texture / foot | Entity models (F6 preview `main.rs:3640-3646`, mobs `entity.rs`) | Outside the menu surface; F6-1 references it. |
| Lighting / mob darkness | Renderer light pipeline (`render.rs`, `mesher.rs`) | Outside this audit. |
| Inventory interactions + recipe book | I1, I2 | The two biggest inventory findings. |
| Crack texture | Break stage `main.rs:3919` (10 stages) + render | Outside this audit; stage count matches vanilla (0..9). |
| No clouds / sun | Sky/render pass | Outside this audit. |
| Dirt side texture | Atlas tile for grass/dirt side | Outside this audit. |
| Select World / Create New World / Loading screens | SW1, CW1, L1 | All three share the missing full-screen dirt background (X4). |

---

# 4. Prioritized backlog for v0.13

P0 = do first (operator-visible, cheap or blocks others). P1 = next. P2 = later / depends on systems. Effort: S (< half day), M (1–2 days), L (multi-day).

| Pri | Item | Findings | Effort | Notes |
|---|---|---|---|---|
| P0 | PT/EN string pass from the pack's own lang files | X6 (and the label rows in every screen) | S | Data-only, biggest perceived-fidelity win per line changed. |
| P0 | Loading screen: drop the bar/percent, localize "Carregando terreno...", dirt background | L1, L2, L3, L4, X11 | S | Operator-flagged. |
| P0 | HUD geometry: icon size/step from the hotbar frame, hearts/food above the hotbar, food right-to-left, damage blink | HUD1, HUD2, HUD3 | M | Operator-visible every second of play. |
| P0 | Menu background system (dirt for select/create/loading, in-world tile for pause) | SW1, CW1, O2, P2, X4, X12 | M | Shared by all three operator-flagged screens. |
| P0 | Title bottom-row icons (language/accessibility) + nine-slice border from mcmeta | T1, X3 | S | Pack assets already there. |
| P1 | Inventory: pack recipe-book sprite + working toggle, 2×2 grid y=18, shift-click quick move | I1, I2, I3, I10 | L | Operator-flagged; I2 is the deep one. |
| P1 | Select World layout/buttons: Edit, Re-Create, Back, world icons, empty state, row styling | SW2, SW3, SW4, SW6, SW7, SW8, SW9, X9 | M | Operator-flagged screen. |
| P1 | Create World tabs (Jogo/Mundo/Mais) + MC buttons for cheats/type | CW1, CW2, CW3, CW4, CW9, CW10 | M | Operator-flagged screen. |
| P1 | Pause menu: single column, vanilla order, no Mods row | P1, P3, P4, P5 | S | |
| P1 | Death screen: full-screen overlay, cause line, score, "Menu principal" | D1, D2, D3 | M | Needs last-damage-source exposed by survival. |
| P1 | Widget sprite adoption (slider, checkbox, text field, tabs) + click-to-set sliders | X2, OV1, RP1, OL1, OA1, OC1, O1, O3, OV2, OV3 | L | Large; do slider/text field first. |
| P1 | Bitmap font (original 8×8, ASCII + PT accents) | X1, I9, I12, X10 | L | Biggest single "looks like Minecraft" change; independent of the rest. |
| P2 | HUD sprite completeness: selection overhang, crosshair invert, XP/armor/air when systems exist, 3-D hotbar counts/durability | HUD4, HUD5, HUD6, HUD8 | M | |
| P2 | Inventory polish: hover highlight, ghost armor icons, no empty-slot tooltip, crafting title, integer scale, cursor stack | I4, I5, I6, I7, I8, I11, I12, I13 | M | After the P1 inventory work. |
| P2 | F3 parity: more lines, F3 combos, F1/F2, overlay over menus | F3-1..F3-4 | M | |
| P2 | Title polish: Realms row, splash click/easter egg, footer version from Cargo | T2, T3, T5, T7 | S | |
| P2 | GUI Scale option | X7 (root of HUD1/I11) | M | Do with the HUD work if possible. |
| P2 | Resource pack split lists | RP1, RP2 | M | |
| P2 | Tooltip/panel style polish (tooltip nine-slice, square corners) | X5, X8 | S | |
| P2 | Known non-menu complaints (Steve, chicken, lighting, crack, clouds/sun, dirt side) | §3 | L | Out of this audit's scope; tracked in the world/entity slices. |
