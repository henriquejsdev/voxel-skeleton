### Task 1: HUD por sprites + título centrado + página Resource Packs (menu.rs)

**Files:** Modify `src/menu.rs`. Test: nenhum unitário novo exigido; build verde (ajuste mínimo no `main.rs` só p/ compilar, passando `HudSprites` vazia, se a nova assinatura exigir).

**Interfaces:**
- Consumes: contratos atuais (`GameMenu::new(ctx, atlas, device, format, window, gui_buttons)`, `MenuUiState`, `GameOptions`, actions existentes) — manter tudo, exceto os acréscimos abaixo.
- Produces:
  - `pub struct HudHotbarSprites { pub background: egui::TextureHandle, pub selection: egui::TextureHandle }`
    `pub struct HudSprites { pub crosshair: Option<egui::TextureHandle>, pub hotbar: Option<HudHotbarSprites>, pub hearts: Option<[egui::TextureHandle; 3]>, pub food: Option<[egui::TextureHandle; 3]> }`
    (hearts: `[container, full, half]`; food: `[empty, half, full]`; `Default` = tudo `None` via derives/`new()` vazio).
  - `pub fn hud_sprites_from_pack(ctx: &egui::Context, textures: &HashMap<String, DynamicImage>) -> HudSprites` — chaves `gui/sprites/hud/crosshair.png`; par `hotbar.png`+`hotbar_selection.png` (só com os dois); trio corações `heart/container.png`, `heart/full.png`, `heart/half.png`; trio fome `food_empty.png`, `food_half.png`, `food_full.png`. Cada grupo presente só se **todas** as suas chaves existirem; upload via `to_rgba8()` → `ColorImage` → `load_texture(..., TextureOptions::NEAREST)`.
  - `GameMenu::new(ctx, atlas, device, format, window, gui_buttons, hud_sprites: HudSprites)` (novo último parâmetro) + `pub fn set_hud_sprites(&mut self, hud_sprites: HudSprites)` + `pub fn hud_sprites(&self) -> &HudSprites` + `pub fn set_gui_buttons(&mut self, gui_buttons: Option<GuiButtons>)` (p/ o reload da T2; se já existir setter equivalente, reusar e reportar).
  - `paint_hud`: com `hotbar` presente, desenhar no egui a moldura `hotbar` (largura-alvo = a mesma largura total que a hotbar 3D ocupa hoje — derive de `screen_rect().width()` com o mesmo fator que o renderer usa p/ a fileira; altura proporcional 182×22), os 9 ícones dos slots por cima via textura do atlas (`atlas_uv(icon_tile)` dos slots da `MenuUiState.inventory`, inset de ~2px quando o slot é 20px-lógicos), `hotbar_selection` sobre o selecionado; crosshair: sprite centrado (15px lógico × escala da moldura) quando `crosshair` presente, senão 2 rects finos procedurais centrados (porque o main suprime o 3D quando o sprite de hotbar existe). Corações: com grupo presente, por ícone desenhar `container` e sobrepor `full`/`half` conforme unidades de meio-ponto (mesma matemática atual de `draw_heart`, trocando forma por imagem); sem grupo, manter `draw_heart` atual. Fome idêntico com `food_*` (ordem de preenchimento atual preservada).
  - **Título:** fileira inferior **centrada como grupo** — idioma (quadrado ~20px×escala, texto `PT`/`EN`), Opções… (meia largura ≈98px×escala), Sair do jogo (idem), acessibilidade (quadrado, texto curto se o glifo não renderizar); escala derivada da largura da janela com clamp (ex.: `s = (screen_w / 854.0).clamp(0.8, 1.6)`), logo centralizado, splash ancorado no retângulo do logo (não em offset fixo de tela); rodapé esquerdo `"Voxel Skeleton 0.7.0-pack-gui"`.
  - **Página Resource Packs** (subpágina de Opções, estado interno do menu): botão **Resource Packs…** na página principal de Opções; lista do draft copiado de `MenuUiState.packs` ao abrir: linha = checkbox habilitado + nome + descrição (se houver) + botões ↑/↓ que movem o item no draft; rodapé: **Abrir pasta** (`MenuAction::OpenResourcePacksFolder`), **Cancelar** (descarta draft, volta à página anterior), **Concluído** (devolve `MenuAction::ResourcePacksChanged { disabled: Vec<String>, order: Vec<String> }` — `disabled` = nomes desmarcados na ordem exibida; `order` = todos os nomes do draft de cima p/ baixo).
  - `pub struct PackInfo { pub name: String, pub description: Option<String>, pub enabled: bool }` em `menu.rs`; `MenuUiState` ganha `pub packs: Vec<PackInfo>` (o main preenche; default vazio).
  - `GameOptions` ganha `disabled_packs: Vec<String>` e `pack_order: Vec<String>` (serde defaults vazios; roundtrip da T8 preservado).

- [ ] **Step 1:** `HudSprites`/`hud_sprites_from_pack` + nova assinatura do `new` + setters.
- [ ] **Step 2:** `paint_hud` com sprites por grupo (fallback procedural por grupo assente).
- [ ] **Step 3:** Fileira inferior do título centrada + rodapé de versão novo.
- [ ] **Step 4:** Subpágina Resource Packs (draft, ↑↓, Abrir pasta, Concluído/Cancelar) + botão de acesso nas Opções.
- [ ] **Step 5:** Botões das demais telas continuam `mc_button` (sem regressão de ações).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"` (workdir raiz). `cargo build` + `cargo test` verdes.

Paralelismo: outro agente está em `texture.rs`/`render.rs`/`main.rs`/`resourcepack.rs` (T2) com as mesmas assinaturas pinadas. Edite **somente** `src/menu.rs` (+ ajuste mínimo de compilação no `main.rs` passando hud vazio, se necessário — sem lógica nova nele).
