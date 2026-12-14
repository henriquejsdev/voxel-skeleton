### Task 6: Renderer — brilho do dia e rachaduras de quebra

**Files:**
- Modify: `src/render.rs`
- Test: nenhum unitário novo; verificação por build (integração/smoke nas T7/T10)

**Interfaces:**
- Consumes: `Vertex` (T4 do jogo, inalterado), `RayHit` só como tipo do parâmetro de highlight já existente.
- Produces:
  - Uniform do mundo estendido: `{ view_proj: [[f32; 4]; 4], params: [f32; 4] }` com `params.x` = brilho do dia. WGSL: o ramo que amostra o atlas multiplica por `shade × params.x`; o ramo sentinela (`uv.x < 0`, HUD/linhas) **não** aplica o brilho.
  - `pub fn set_daylight(&mut self, daylight: f32)` (clamp 0.0–1.0; default 1.0).
  - `pub fn set_sky_color(&mut self, color: [f32; 4])` (default `[0.45, 0.65, 0.95, 1.0]`; usada no clear do passe 1).
  - `pub fn set_draw_radius(&mut self, radius: i32)` (clamp 3–8; default 5; substitui a constante atual no filtro de desenho de chunks).
  - `pub fn set_crack(&mut self, crack: Option<([i32; 3], u8)>)` (estágio clampado 0–9; `None` limpa):
    - Textura procedural própria 160×16 (10 estágios de 16×16 px; rachaduras escuras cujo traço/cobertura cresce com o estágio; hash determinístico, alpha sobe com o estágio).
    - Pipeline dedicado: transparente (mesmo blend), depth-write off, depth compare `LessEqual`, cull none; segundo bind group (textura de rachadura + mesmo sampler/uniform se o layout permitir — se precisar de bind group separado com a textura trocada, crie um segundo bind group reutilizando o layout).
    - Geometria: cubo do bloco expandido por 0.002 em cada eixo, 6 faces, UV = sub-retângulo do estágio (com inset de meio texel como no atlas). Buffer de vértices persistente (capacidade ≥ 36 vértices em `new`), regerado só quando o valor de `set_crack` muda.
    - Desenho no passe 1 depois dos transparentes e antes das linhas de seleção, quando `Some`.
  - Assinaturas existentes de `Renderer` (`new/resize/set_chunk_mesh/remove_chunk/has_mesh/chunk_keys/draw`) inalteradas para o `main.rs` atual compilar sem mudanças (o `main` só ganha chamadas novas na T7).

- [ ] **Step 1:** Estender o uniform + WGSL (brilho só no ramo atlas) e os setters de dia/céu/raio.
- [ ] **Step 2:** Implementar textura/pipeline/buffer de rachaduras e o desenho no passe 1.
- [ ] **Step 3:** `cargo build` + `cargo test --lib` verdes (suíte atual sem regressão; o binário do jogo deve continuar abrindo igual — brilho default 1.0 e céu default idênticos aos atuais).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo build
cargo test --lib
```

Paralelismo: outro agente em `player.rs` (T5). Edite **somente** `src/render.rs`.
