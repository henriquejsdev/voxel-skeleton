### Task 8: Menus egui, inventário visual e HUD de sobrevivência

**Files:**
- Create: `src/menu.rs` (módulo do binário: `mod menu;` no `main.rs`)
- Modify: `src/main.rs` (máquina de estados de tela + roteamento + ações), `Cargo.toml` (`egui = "0.29"`, `egui-wgpu = "0.29"`, `egui-winit = "0.29"`)
- Test: nenhum unitário novo; verificação por execução (T10)

**Interfaces:**
- Consumes: T1 (`save` mundos/meta), T2 (`Survival`), T3 (`Inventory`), T6 (renderer 3D), atlas em memória (`AtlasImage`).
- Produces:
  - `menu.rs`: 
    - `pub enum Screen { Title, Paused, Inventory, Dead }`
    - `pub enum MenuAction { None, ContinueSelected, LoadWorld(PathBuf), NewWorld { name: String, seed: Option<u64> }, SaveWorld, ExitToTitle, Respawn, Quit, OptionsChanged { fov: u32, render_distance: i32, sensitivity: f32 }, InventorySwap(usize), SelectSlot(usize), InventoryHotkey { slot: usize, hotkey: usize } }`
    - `pub struct MenuUiState<'a> { pub worlds: Vec<WorldSummary>, pub inventory: &'a Inventory, pub health: f32, pub food: i32, pub fov: u32, pub render_distance: i32, pub sensitivity: f32 }`
    - `pub struct GameMenu` com `new(ctx: &egui::Context, atlas: &AtlasImage, device: &wgpu::Device, format: wgpu::TextureFormat) -> Self` (guarda `egui_winit::State`, `egui_wgpu::Renderer`, textura egui do atlas via `ctx.load_texture` com `TextureOptions::NEAREST`),
      `screen(&self) -> Option<Screen>`, `set_screen(&mut self, screen: Option<Screen>)`,
      `handle_event(&mut self, ctx: &egui::Context, event: &winit::event::WindowEvent) -> bool` (delega ao `State`; retorna se o evento foi consumido pela UI),
      `show(&mut self, ctx: &egui::Context, device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView, size: [u32; 2], state: &MenuUiState) -> MenuAction`
      (se `screen.is_some()`: `begin_frame` com o input acumulado do `State`, desenha a tela;
      se `None`: desenha **só o HUD** (corações/fome) com o painter, sem widgets;
      ao final `end_frame` → `renderer.write`/`update_buffer` + passe `LoadOp::Load` com `ScreenDescriptor { size_in_pixels: size, format }` — a textura do alvo já é `view`, o passe só desenha por cima).
    - Telas (PT-BR, estilo janela central escura translúcida sobre o 3D):
      Título (título do jogo, Continuar se houver mundo carregado/selecionável, lista de mundos `WorldSummary` com nome/seed/data, inputs nome+seed p/ Novo Mundo, Opções, Sair),
      Pausa (Continuar, Salvar, Opções, Salvar e voltar ao título),
      Opções dentro de Título/Pausa (sliders FOV 60–100, render 3–8, sensibilidade 0.5–2.5; botão Salvar devolve `OptionsChanged`),
      Inventário (grade 9×4 de botões com ícone do tile via `Image::uv` do atlas; fundo do slot selecionado destacado; clique devolve troca/seleção; tecla 1–9 com o mouse sobre um slot devolve `InventoryHotkey`),
      Morte ("Você morreu!", Renascer, Voltar ao título).
    - HUD (`screen=None`): 10 corações acima da hotbar à esquerda e 10 ícones de fome à direita, por unidades de meio-ponto (`health.ceil()` 0–20; `food` 0–20): cheio/meio/vazio desenhados com `painter` (corações: 2 círculos + triângulo; meio via clip rect; fome: círculo marrom + osso claro simplificados). Sem interatividade em jogo.
  - `main.rs`:
    - `App` ganha `menu: GameMenu`, `screen` espelhado via `menu.screen()`, `fov_base: f32` (default 75, vem das opções), `render_distance: i32` (default 5 ⇒ raio de carga = render+1 e mesh-scan = render; `renderer.set_draw_radius` na mudança), `mouse_sensitivity: f32` (default 0.0025, substitui a constante no look), `options_path` (`worlds_root().parent()/options.json`) lido no boot (tolerante; defaults acima).
    - Boot: sem `VOXEL_WORLD` ⇒ tela `Title` (mundo default carregado ao fundo, câmera com deriva lenta de yaw enquanto no título, sem update de jogador/tempo); com `VOXEL_WORLD` ⇒ direto em jogo (comportamento da T7).
    - Roteamento: com tela aberta, todo `WindowEvent` passa antes por `menu.handle_event` (resize também atualiza o egui); eventos de teclado do jogo (WASD etc.) só são processados em `Playing`. Esc em jogo ⇒ Pausa + soltar cursor; Esc na pausa ⇒ continuar (recapturar no próximo clique); E em jogo ⇒ Inventário; E na pausa/inventário fecha volta. Morte (`survival.is_dead()` após o tick) ⇒ tela Dead + soltar cursor + **limpar input/sprint/LMB/crack** (reset centralizado reusado também no Esc/focus-loss).
    - Congelamento: com tela aberta, não roda `player.update`, `survival.tick`, avanço de tempo nem quebra — só render + menu (+ autosave continua? não: salvamento só sob ação Salvar/ExitToTitle/CloseRequested e no `ContinueSelected`);
      `CloseRequested` com tela aberta também salva antes de sair.
    - Ações: `LoadWorld`/`NewWorld` ⇒ salvar estado atual (dirty+meta) se houver mundo carregado, resetar mundo/jogador/survival/inventário a partir do destino (refatorar o boot da T7 num helper `load_world(dir, meta)` reusado), entrar em jogo com mouse solto (jogador clica p/ capturar); `SaveWorld` ⇒ dirty+meta agora; `ExitToTitle` ⇒ salvar + tela Title (mundo segue carregado ao fundo); `Respawn` ⇒ `Player::new(spawn)`, survival novo, crack limpo, tela None; `OptionsChanged` ⇒ aplicar fov/render/sensibilidade + persistir `options.json`; `InventorySwap(slot)` ⇒ `inventory.swap_slots(slot, inventory.selected)`; `SelectSlot(i)` ⇒ `set_selected(i)`; `InventoryHotkey{slot,hotkey}` ⇒ `swap_slots(slot, hotkey)`; `Quit` ⇒ salvar + sair pelo caminho de close existente.
    - `End`/`gamepad` fora de escopo. Nenhuma assinatura pública de lib muda (menu é módulo do binário).

- [ ] **Step 1:** Dependências + esqueleto (janela abre no título sobre o 3D; `VOXEL_WORLD` entra direto em jogo como antes).
- [ ] **Step 2:** Telas completas + ações ligadas (load/new/save-title/respawn/opções persistidas/inventário interativo).
- [ ] **Step 3:** HUD de corações/fome em jogo + congelamento correto fora de `Playing`.
- [ ] **Step 4:** `cargo test` + `cargo build` verdes; smoke curto com `VOXEL_WORLDS_DIR` em temp (título visível por 6s, sem panic, kill limpo, zero órfãos; saves reais intocados).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test
cargo build
```

Escopo: só `menu.rs`, `main.rs` e as 3 linhas no `Cargo.toml`. Não altere `render.rs`/módulos da lib (o HUD 3D atual e o passe egui são independentes; o passe egui usa encoder próprio com `LoadOp::Load` depois do `Renderer::draw`).
