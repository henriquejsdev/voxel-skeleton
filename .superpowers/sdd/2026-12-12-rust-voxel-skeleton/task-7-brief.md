### Task 7: Renderer wgpu, janela e laço de jogo

**Files:**
- Create: `src/render.rs` (módulo do binário: `mod render;` no `main.rs`, não entra na lib)
- Rewrite: `src/main.rs`
- Test: nenhum unitário novo; verificação por execução

**Interfaces:**
- Consumes: tudo (T1–T6) — `Block/Face/HOTBAR`, `World`, `atlas_uv`,
  `load_startup_atlas()` para a textura do bind group, `build_chunk_mesh`/`Vertex`/
  `dirty_chunks_for_edit`, `raycast`/`RayHit`, `Player`/`InputState`/
  `block_cell_intersects_player`.
- Produces (`render.rs`):
  - `pub struct HudData { pub selected: usize, pub tiles: [u16; 9] }`
  - `pub struct Renderer` com:
    `new(surface: &wgpu::Surface, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, atlas: &AtlasImage)`,
    `resize(&mut self, width: u32, height: u32)` (ignora 0×0; recria depth),
    `set_chunk_mesh(&mut self, cx: i32, cz: i32, mesh: &MeshData)` (nada de buffer
    de tamanho 0: malha vazia fica registrada com contagem 0),
    `remove_chunk(&mut self, cx: i32, cz: i32)`,
    `has_mesh(&self, cx: i32, cz: i32) -> bool`,
    `chunk_keys(&self) -> Vec<(i32, i32)>`,
    `draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView,
          view_proj: [[f32; 4]; 4], player_chunk: (i32, i32), highlight: Option<RayHit>, hud: &HudData)`.
  - Shader WGSL único com dois pontos de entrada de vértice:
    `vs_main` (aplica uniform `view_proj`) p/ pipelines de mundo/linhas e
    `vs_hud` (passa `pos` direto, já em clip space) p/ o pipeline HUD; fragmento
    único: se `uv.x < 0` ⇒ branco × shade (sentinela p/ linhas/HUD chapado), senão
    amostra o atlas × shade.
  - Bind groups: textura do atlas (RGBA8) + sampler nearest/clamp; uniform
    `view_proj` do mundo. Pipelines: opaco (depth write, sem blend),
    transparente (blend alpha, depth write off), linhas (`LineList`, depth test on),
    HUD (sem depth attachment). `cull_mode: None` nos pipelines de mundo nesta
    fatia. Depth format `Depth24Plus`, refeito no `resize`.
  - `draw` em dois passes: (1) cor+profundidade com clear de céu
    (0.45, 0.65, 0.95, 1.0) e depth 1.0 — desenha chunks com Chebyshev ≤ 5 do
    chunk do jogador (opacos, depois transparentes), depois a caixa de seleção:
    12 arestas do cubo do bloco mirado (expandido 0.002), `uv=(-1,-1)`, shade 1.
    (2) só cor (`LoadOp::Load`) — desenha o HUD: crosshair (2 quads sentinela) e
    hotbar 9 slots na base (fundo sentinela shade 0.4 / 0.9 no selecionado;
    ícone = quad com `atlas_uv(tiles[i])`, shade 1).
- Produces (`main.rs`):
  - `ApplicationHandler` (winit 0.30): cria janela 1280×720, superfície wgpu 24,
    `block_on` mínimo próprio p/ os futuros de adapter/device (sem crate nova).
  - Estado: `World::new(DEFAULT_SEED)`, spawn `(8.5, height_at(8,8)+2, 8.5)`
    (após `ensure_area(0,0,6)`), `Player`, seleção da hotbar, conjunto de teclas.
  - Mouse: captura com `CursorGrabMode::Confined` (fallback `Locked`), clique
    esquerdo captura quando solto; `DeviceEvent::MouseMotion` (só capturado):
    `yaw -= dx*0.0025`, `pitch -= dy*0.0025`, pitch clamp ±89° (1.553 rad).
    Esc libera o cursor.
  - Teclado físico: WASD → `InputState`; Espaço → `jump`; Shift esquerdo → `down`;
    F (no press, sem repeat) alterna `flying`; `Digit1..9` seleciona slot;
    rodinha do mouse troca a seleção (cima = anterior, módulo 9).
  - Interação (capturado): botão esquerdo quebra o bloco mirado
    (`raycast` da `eye_pos` ao longo de `look_dir`, alcance finito 6); direito coloca
    `HOTBAR[selected]` em `hit.block + hit.normal` se a célula for `Air`/`Water` e
    `!block_cell_intersects_player`. Edição ⇒ rebuild das malhas de
    `dirty_chunks_for_edit`.
    Caso especial (review da T5): hit com `normal == [0,0,0]` (olho dentro do bloco)
    ⇒ quebra permitida, **colocação proibida** nesse frame de mira.
  - Por frame: `dt` do relógio (clamp 0.05) → `ensure_area(chunk do jogador, 6)` →
    gerar malhas dos chunks carregados sem malha → remover malhas de chunks
    descarregados → `player.update(world, &input, dt)` → raycast p/ highlight →
    `view_proj` (perspectiva vertical 75°, near 0.1, far 1000.0; base da câmera
    coerente com a T6: right = normalize(cross(forward, up)), RH look-at) →
    `renderer.draw(...)`, sobre a textura do frame da superfície.
  - Resize da janela reconfigura a superfície (ignorar 0×0) e chama
    `renderer.resize` (profundidade).

- [ ] **Step 1: `cargo build` até compilar** (API wgpu 24/winit 0.30; sem mudar as
  interfaces acima — ajustes internos de pipeline/tipos são livres).
- [ ] **Step 2: `cargo test --lib` continua verde** (suíte T1–T6 intacta).
- [ ] **Step 3: Smoke executável** — rodar o binário por alguns segundos e encerrar
  (timeout de processo + kill): esperado zero panic no stderr, janela abre, e o
  processo só sai pelo kill/timeout. Reporte exatamente como executou/verificou.
- [ ] **Step 4: Commit** — SUBSTITUÍDO por ruling do ledger (sem git).

Ambiente de build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo build
```

Notas de integração já resolvidas pelo controlador:
- Textura: `atlas_uv` da T3 tem v=0 no topo; os dados do `AtlasImage` estão
  linha-de-cima-primeiro; em wgpu, v=0 é a primeira linha — **sem flip-Y**,
  com `Rgba8UnormSrgb` e `mip_level_count=1` nesta fatia.
- O winding das faces da T4 foi verificado como voltado p/ fora; com
  `cull_mode: None` a orientação não pode sumir com faces na tela.
- Nada de crate nova: `block_on` próprio (waker + `thread::park`) no `main.rs`.
- `HudData.tiles` = `HOTBAR[i].tile(Face::North)` calculado no `main`.
