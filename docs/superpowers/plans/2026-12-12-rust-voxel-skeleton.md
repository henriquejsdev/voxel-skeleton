# Rust Voxel Skeleton (v0.1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Um esqueleto jogável de jogo de blocos em Rust: mundo infinito de chunks com terreno procedural, andar/pular/voar com colisão, quebrar/colocar blocos com mira e hotbar. Texturas originais geradas por código por padrão, com suporte a resource packs locais no esquema do Minecraft (zip/pasta em `resourcepacks/`) e override direto opcional via `atlas.png`.

**Architecture:** Núcleo puro e testável (blocos, mundo/ruído, mesher, raycast, física) separado da camada wgpu/winit. O mesher gera, por chunk, malhas opaca/transparente com face culling e shading direcional; o renderer redesenha só chunks sujos/editados. Texturas vivem num atlas único 256×16 (16 tiles de 16px).

**Tech Stack:** Rust stable (rustup, perfil minimal), `wgpu 24`, `winit 0.30`, `bytemuck 1`, `image 0.25`, `zip 2`, `serde_json 1`, WGSL embutido.

**Spec:** `docs/superpowers/specs/2026-12-12-rust-voxel-skeleton-design.md`

## Global Constraints

- Clean-room: nenhum asset ou código da Mojang no repositório; texturas padrão são originais e procedurais.
- Texturas no esquema de resource pack do Minecraft: packs locais do usuário (`.zip`/pastas em `resourcepacks/`, ordem alfabética, posteriores vencem), `pack.mcmeta` tolerante, `assets/<namespace>/textures/**` com namespace `minecraft` prioritário; tile ausente cai para o procedural; `atlas.png` direto continua override total. Nada de pack commitado (`resourcepacks/` no `.gitignore`).
- Fora desta fatia (fatia própria depois): `models/block/*.json`/blockstates, tint/overlay, animação `.mcmeta`, atlas HD >16px.
- Constantes de mundo: chunk 16×64×16, nível do mar y=30, seed padrão 1337, raio de carregamento 6 chunks, raio de desenho 5 chunks.
- Jogador: pés na posição, altura 1.8, largura 0.6, olho a 1.62; gravidade 28 m/s², pulo 8.5 m/s, velocidade andar 4.3 m/s, voo 10 m/s, alcance de mira 6.
- Dependências fixadas nas majors acima; sem engine de jogo (Bevy) nesta fatia.
- Direção pós-v0.1 (não executar agora): slice de protocolo para conectar num servidor Minecraft Java de versão pinada (candidata: 1.21.1/protocolo 767). Nesta fatia, apenas não fechar portas: nomes canônicos `minecraft:*` nos blocos (T1) e mundo acessado só via `get_block` (T4/T6) — nenhuma dependência de rede entra agora.
- Cada tarefa termina com `cargo test` verde (ou o comando de verificação indicado) e um commit dentro de `voxel-skeleton/`.

## Review Focus

- Andar para além dos chunks carregados: `ensure_area` roda antes da física a cada frame; posição fora do mundo nunca é sólida por acidente — teste em T2/T6.
- Edição de bloco na borda do chunk deixar a malha do vizinho velha: conjunto de chunks sujos inclui vizinhos quando `lx==0||lx==15||lz==0||lz==15` — teste unitário da função em T4/T7.
- Colocar bloco dentro da AABB do jogador (sufocar/travar): rejeitar a colocação — teste em T6.
- Resource pack quebrado (zip inválido, PNG corrompido, `pack.mcmeta` inválido, textura HD/animada) quebrar a inicialização: pular entradas ruins, redimensionar para 256×16 (nearest), tile ausente cai para o procedural — testes em T3.
- Janela redimensionada para 0×0 ou minimizada travar/dividir por zero: ignorar reconfiguração com dimensão zero — verificação manual em T7/T8.

---

### Task 0: Toolchain e scaffold do projeto

**Files:**
- Create: `Cargo.toml`, `src/main.rs` (bin vazio que compila), `.gitignore`
- Test: nenhum (verificação por comando)

**Interfaces:**
- Consumes: nada.
- Produces: pacote `voxel_skeleton` com `[[bin]] name = "voxel-skeleton"`, deps `wgpu = "24"`, `winit = "0.30"`, `bytemuck = { version = "1", features = ["derive"] }`, `image = "0.25"`, `zip = "2"`, `serde_json = "1"`; repositório git inicializado em `voxel-skeleton/`; `.gitignore` com `/target`, `atlas.png`, `textures/`, `/resourcepacks/`.

- [ ] **Step 1: Instalar a toolchain** — baixar `rustup-init.exe` de `https://win.rustup.rs/x86_64` e rodar com `-y --default-toolchain stable --profile minimal`; confirmar `cargo --version` (recarregar PATH da sessão).
- [ ] **Step 2: Escrever `Cargo.toml`/`main.rs` mínimos** e rodar `cargo build` — esperado: compila sem warnings de erro.
- [ ] **Step 3: `git init` + commit** `chore: scaffold voxel-skeleton project`.

### Task 1: Registro de blocos

**Files:**
- Create: `src/lib.rs` (exporta módulos), `src/block.rs`
- Test: `#[cfg(test)]` em `src/block.rs`

**Interfaces:**
- Consumes: nada.
- Produces:
  - `pub enum Face { Top, Bottom, North, South, East, West }` com `normal(self) -> [i32; 3]`.
  - `pub enum Block { Air, Grass, Dirt, Stone, Planks, Log, Leaves, Sand, Glass, Water, Bedrock, Cobblestone }` (ordem fixa = ids 0..=11).
  - `Block::from_id(id: u8) -> Block` (id desconhecido → `Air`), `id(self) -> u8`, `name(self) -> &'static str`.
  - `canonical_name(self) -> &'static str` — nome namespaced no padrão do jogo, para o futuro slice de protocolo e para casar com os arquivos de resource pack: `minecraft:air`, `minecraft:grass_block`, `minecraft:dirt`, `minecraft:stone`, `minecraft:oak_planks`, `minecraft:oak_log`, `minecraft:oak_leaves`, `minecraft:sand`, `minecraft:glass`, `minecraft:water`, `minecraft:bedrock`, `minecraft:cobblestone`.
  - `is_opaque(self) -> bool` (tudo sólido exceto `Air`, `Glass`, `Water`), `is_solid(self) -> bool` (opaque + `Glass` + `Leaves`; `Water`/`Air` false), `is_transparent(self) -> bool` (`Glass`, `Water`, `Air`).
  - `tile(self, face: Face) -> u16` — tiles do atlas: grama topo 0 / lado 1 / base 2 (terra), terra 2, pedra 3, tábua 4, tronco lado 5 / topo 6, folhas 7, areia 8, vidro 9, água 10, bedrock 11, pedregulho 12.
  - `pub const HOTBAR: [Block; 9] = [Grass, Dirt, Stone, Cobblestone, Planks, Log, Leaves, Glass, Sand]`.

- [ ] **Step 1: Teste que falha** — ids roundtrip (`from_id(b.id()) == b` para todos), opaco/sólido da água e do vidro, tile de grama por face, `Grass.canonical_name() == "minecraft:grass_block"` e `Log.canonical_name() == "minecraft:oak_log"`.
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib block`).
- [ ] **Step 3: Implementar `block.rs` e declará-lo em `lib.rs`.**
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** `feat: block registry with tiles and physics flags`.

### Task 2: Ruído, chunks e geração de mundo

**Files:**
- Create: `src/noise.rs`, `src/world.rs`
- Test: `#[cfg(test)]` nos mesmos arquivos

**Interfaces:**
- Consumes: `Block` (T1).
- Produces:
  - `noise.rs`: `pub struct Noise2 { seed: u64 }`, `Noise2::new(seed)`, `noise2(&self, x: f32, z: f32) -> f32` em `[-1, 1]` (value noise com hash determinístico + interpolação suave), `fbm(&self, x: f32, z: f32, octaves: u32) -> f32`.
  - `world.rs`: `pub const CHUNK_X: usize = 16`, `CHUNK_Y: usize = 64`, `CHUNK_Z: usize = 16`, `SEA_LEVEL: i32 = 30`, `DEFAULT_SEED: u64 = 1337`.
  - `pub struct Chunk { data: Vec<u8> }` com `index(x, y, z)`, `get`, `set` locais.
  - `pub struct World { seed: u64, noise: Noise2, chunks: HashMap<(i32, i32), Chunk> }`.
  - `World::new(seed)`, `height_at(&self, x: i32, z: i32) -> i32` (= `34 + (fbm(x*0.012, z*0.012, 4) * 10.0) as i32`, clamp 4..=56), `get_block(&self, x, y, z) -> Block` (`Air` fora/ não carregado), `set_block(&mut self, x, y, z, b) -> bool` (false se chunk ausente ou y fora), `ensure_chunk(&mut self, cx, cz)`, `ensure_area(&mut self, cx, cz, radius: i32)` (carrega quadrado `[-radius, radius]²` e remove chunks com Chebyshev > radius+2), `loaded(&self, cx, cz) -> bool`.
  - Geração do chunk: por coluna, y=0 bedrock, pedra até h-4, terra até h-1, topo grama (areia se h ≤ SEA_LEVEL+1), água preenchendo até SEA_LEVEL quando h < SEA_LEVEL; árvore determinística por hash de `(x, z, seed)` com chance ~0.8% e margem 2 da borda: tronco 4–5 + copa de folhas 3×3×2/5×5 parcial.

- [ ] **Step 1: Testes que falham** — mesmo seed ⇒ mesma altura e mesmo bloco em/de coluna amostrada após `ensure_chunk(0,0)` duas vezes em mundos separados; `get_block(0,0,0) == Bedrock`; abaixo do nível do mar há `Water`; `ensure_area(0,0,2)` carrega 25 chunks e `get_block` fora do chunk não carregado é `Air`; ruído em `[-1,1]` em grade amostrada e determinístico.
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib`).
- [ ] **Step 3: Implementar `noise.rs` e `world.rs`** (conversão mundo→chunk com `div_euclid`/`rem_euclid`).
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** `feat: seeded noise and infinite chunk worldgen`.

### Task 3: Atlas de texturas + loader de resource packs (esquema Minecraft)

**Files:**
- Create: `src/texture.rs`, `src/resourcepack.rs`
- Test: `#[cfg(test)]` nos mesmos arquivos (packs sintéticos em pasta temporária única por teste)

**Interfaces:**
- Consumes: tiles de T1 (13 tiles usados; atlas tem 16).
- Produces (`texture.rs`):
  - `pub const ATLAS_TILES: u32 = 16`, `TILE_PX: u32 = 16`, `ATLAS_W: u32 = 256`, `ATLAS_H: u32 = 16`.
  - `pub struct AtlasImage { pub width: u32, pub height: u32, pub rgba: Vec<u8> }` (RGBA8, linha de cima primeiro).
  - `pub const TILE_PATHS: [Option<&'static str>; 16]` — caminho relativo a `textures/` por tile: `0→block/grass_block_top.png`, `1→block/grass_block_side.png`, `2→block/dirt.png`, `3→block/stone.png`, `4→block/oak_planks.png`, `5→block/oak_log.png`, `6→block/oak_log_top.png`, `7→block/oak_leaves.png`, `8→block/sand.png`, `9→block/glass.png`, `10→block/water_still.png`, `11→block/bedrock.png`, `12→block/cobblestone.png`, `13..16→None`.
  - `generate_atlas(seed: u64) -> AtlasImage` — padrões determinísticos por tile (grão via hash xorshift por pixel): grama topo verde variado; grama lado terra com faixa verde no topo; terra marrom; pedra cinza com manchas; tábua com réguas horizontais; tronco com veios verticais / topo com anéis; folhas verde-escuro com buracos (alfa cheio, pois é opaca); areia; vidro quase transparente com borda; água azul com alfa 180; bedrock cinza irregular; pedregulho com células.
  - `compose_atlas(seed: u64, pack_textures: &HashMap<String, DynamicImage>) -> AtlasImage` — começa do `generate_atlas(seed)`; para cada tile com caminho em `pack_textures`, recorta o quadro quadrado do canto superior esquerdo (`min(w,h)`) da imagem do pack, redimensiona para 16×16 (nearest, via `image::imageops`) e cola no lugar do tile.
  - `load_atlas_override() -> Option<AtlasImage>` — procura `VOXEL_TEXTURE_DIR/atlas.png` e depois `atlas.png` ao lado do executável; se abrir, redimensiona (nearest) para 256×16; qualquer erro ⇒ `None`. Prioridade máxima sobre packs.
  - `load_startup_atlas() -> AtlasImage` — `load_atlas_override()` se existir, senão `compose_atlas(DEFAULT_SEED, &load_pack_textures(&discover_resourcepacks()))`. É isto que T7 consome.
  - `atlas_uv(tile: u16) -> (f32, f32, f32, f32)` ⇒ `(u0, v0, u1, v1)` com inset de meio texel para evitar sangramento.
- Produces (`resourcepack.rs`, esquema de pastas/zip do Minecraft):
  - `discover_resourcepacks() -> Vec<PathBuf>` — junta `<exe_dir>/resourcepacks` e `./resourcepacks`; entradas: arquivos `*.zip` (extensão case-insensitive) e pastas (exceto nomes começando com `.`); ordena por nome de arquivo (posteriores sobrepõem anteriores); diretório inexistente ⇒ lista vazia, sem panic.
  - `load_pack_textures(packs: &[PathBuf]) -> HashMap<String, DynamicImage>` — para cada fonte na ordem (chaves sobrescritas pelas seguintes): se diretório, varre recursivamente `assets/<namespace>/textures/**/*.png`; se arquivo, abre como zip e lê as mesmas entradas em memória. Chave = caminho após `textures/`, normalizado com `/` e minúsculas (ex.: `block/dirt.png`). Dentro de cada pack, processa namespaces ≠ `minecraft` primeiro e `minecraft` por último (ele vence). PNG que não decodifica é pulado com `eprintln!`; zip inválido é pulado inteiro, sem panic.
  - `read_pack_description(source: &Path) -> Option<String>` — lê `pack.mcmeta` da fonte (pasta ou zip), extrai `pack.pack_format`/`description` via `serde_json` de forma tolerante; qualquer erro ⇒ `None`. Usado só para log de startup.

- [ ] **Step 1: Testes que falham (procedural)** — `generate_atlas(1337)` tem 256×16 e `rgba.len() == 256*16*4`; duas chamadas geram bytes idênticos; tile da água tem alfa < 255 e tile da pedra alfa == 255 em todos os pixels; `atlas_uv(1)` dentro de `[0,1]` e `u1 > u0`; `TILE_PATHS[0] == Some("block/grass_block_top.png")`.
- [ ] **Step 2: Rodar e confirmar FAIL.**
- [ ] **Step 3: Implementar `texture.rs`** (padrões pequenos e determinísticos; sem rand externo).
- [ ] **Step 4: Rodar e confirmar PASS.** Teste extra: salvar o atlas gerado como PNG temporário, apontar `VOXEL_TEXTURE_DIR` para a pasta e confirmar `load_atlas_override()` devolvendo 256×16 (ou `None` com pasta inexistente, sem panic).
- [ ] **Step 5: Commit** `feat: procedural texture atlas with external override`.
- [ ] **Step 6: Testes que falham (packs)** — usando pastas temporárias únicas (`std::env::temp_dir()` + pid + nome do teste, limpeza no fim): (a) pack em pasta com `assets/minecraft/textures/block/dirt.png` sólido magenta e `assets/outro/textures/block/dirt.png` ciano ⇒ `load_pack_textures` devolve magenta (namespace `minecraft` vence); (b) pack `.zip` montado com `zip::write` contendo `block/cobblestone.png` verde e `pack.mcmeta` válido ⇒ entra no mapa e `read_pack_description` devolve `Some`; (c) dois packs `[p1, p2]` com a mesma textura ⇒ valor de `p2`; (d) `compose_atlas` com o mapa de (a) cola magenta no tile 2 e mantém o procedural no tile 3; (e) textura 32×32 quadrada e uma tira 16×64 (animada) compõem sem panic e o atlas segue 256×16; (f) zip com bytes lixo e PNG corrompido são ignorados sem panic.
- [ ] **Step 7: Implementar `resourcepack.rs`** (zip via `zip` crate sobre `Cursor<Vec<u8>>`; pasta via varredura recursiva com `std::fs`) **e completar `compose_atlas`/`load_startup_atlas` em `texture.rs`.**
- [ ] **Step 8: Rodar `cargo test --lib` e confirmar PASS.**
- [ ] **Step 9: Commit** `feat: minecraft-schema resource pack loader (zip and folder)`.

### Task 4: Mesher de chunk (face culling)

**Files:**
- Create: `src/mesher.rs`
- Test: `#[cfg(test)]` em `src/mesher.rs`

**Interfaces:**
- Consumes: `Block/Face` (T1), `World` (T2), `atlas_uv` (T3).
- Produces:
  - `#[repr(C)] pub struct Vertex { pos: [f32; 3], uv: [f32; 2], shade: f32 }` (`bytemuck::Pod`/`Zeroable`).
  - `pub struct MeshData { opaque: Vec<Vertex>, transparent: Vec<Vertex> }` (triângulos não indexados, 6 vértices/face).
  - `build_chunk_mesh(world: &World, cx: i32, cz: i32) -> MeshData` — para cada bloco não-ar, emite face quando o vizinho tem `!opaque` (e, se ambos transparentes, só quando vizinho ≠ bloco atual); shading: Topo 1.0, Base 0.55, Leste/Oeste 0.8, Norte/Sul 0.65; transparentes (vidro/água) na malha `transparent`. Vértices em coordenadas de mundo. O mesher lê o mundo **somente** via `World::get_block` (nunca o `HashMap` de chunks) — invariante para o futuro mundo vindo de servidor reutilizar o mesher.
  - `dirty_chunks_for_edit(x: i32, z: i32) -> Vec<(i32, i32)>` — chunk do bloco + vizinhos quando `lx==0||15` / `lz==0||15` (Review Focus).

- [ ] **Step 1: Testes que falham** — mundo sintético: um único bloco de pedra no ar ⇒ 36 vértices opacos; dois blocos adjacentes ⇒ 60 vértices (10 faces, 2 internas cortadas); bloco totalmente cercado por opacos ⇒ 0 vértices; `dirty_chunks_for_edit(16, 0)` inclui `(0,0)` e `(1,0)`, `dirty_chunks_for_edit(24, 8)` só `(1,0)`; UVs dentro de `[0,1]`.
- [ ] **Step 2: Rodar e confirmar FAIL.**
- [ ] **Step 3: Implementar `mesher.rs`** com tabela de faces (cantos + normal + tile por face via `Block::tile`).
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** `feat: chunk mesher with face culling`.

### Task 5: Raycast voxel (DDA)

**Files:**
- Create: `src/raycast.rs`
- Test: `#[cfg(test)]` em `src/raycast.rs`

**Interfaces:**
- Consumes: `World/Block` (T1/T2).
- Produces:
  - `pub struct RayHit { pub block: [i32; 3], pub normal: [i32; 3], pub dist: f32 }`.
  - `raycast(world: &World, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<RayHit>` — Amanatides & Woo; ignora `Air` e `Water`; `dir` normalizado pelo chamador.

- [ ] **Step 1: Testes que falham** — origem a 2.5 do bloco-alvo em +X acerta `block` e `normal == [-1,0,0]`; raio para o céu sem blocos ⇒ `None`; alvo além de `max_dist` ⇒ `None`; tiro diagonal acerta a face esperada; água no caminho não bloqueia.
- [ ] **Step 2: Rodar e confirmar FAIL.**
- [ ] **Step 3: Implementar `raycast.rs`.**
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** `feat: voxel raycast (DDA)`.

### Task 6: Jogador — física, voo e regras de edição

**Files:**
- Create: `src/player.rs`
- Test: `#[cfg(test)]` em `src/player.rs`

**Interfaces:**
- Consumes: `World/Block` (T1/T2).
- Produces:
  - `pub struct InputState { pub forward: bool, pub back: bool, pub left: bool, pub right: bool, pub jump: bool, pub down: bool }` (todos false no `Default`).
  - `pub struct Player { pos: [f32; 3], vel: [f32; 3], yaw: f32, pitch: f32, on_ground: bool, flying: bool }` (`pos` = centro dos pés).
  - `Player::new(spawn: [f32; 3])`, `eye_pos() -> [f32; 3]` (pos + 1.62), `look_dir() -> [f32; 3]` (yaw/pitch em rad; yaw 0 = +Z), `half_width() = 0.3`, `height() = 1.8`.
  - `update(&mut self, world: &World, input: &InputState, dt: f32)` — eixo-separado (x, z, y) contra blocos `is_solid` na AABB; voo: sem gravidade, `jump` sobe e `down` desce a 10 m/s; água nos pés: gravidade ×0.25, `jump` nada para cima a 3 m/s; andar 4.3 m/s (relativo a yaw).
  - `pub fn block_cell_intersects_player(player: &Player, cell: [i32; 3]) -> bool` (Review Focus: colocação dentro do corpo).

- [ ] **Step 1: Testes que falham** — jogador caindo sobre chão sólido pousa com `pos.y` == topo do bloco e `on_ground`; pulo sai do chão e volta; sem blocos ao redor cai indefinidamente (velocidade terminal ≤ 40); voando, `jump` sobe sem cair; `block_cell_intersects_player` verdadeiro para o bloco nos pés e falso para o bloco acima da cabeça; parede à frente bloqueia o eixo x/z.
- [ ] **Step 2: Rodar e confirmar FAIL.**
- [ ] **Step 3: Implementar `player.rs`** (amostrar células da AABB por eixo; clamp de `dt` em 0.05 no chamador).
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** `feat: player physics, flight and placement rules`.

### Task 7: Renderer wgpu, janela e laço de jogo

**Files:**
- Create: `src/render.rs`, reescrever `src/main.rs`
- Test: nenhum unitário novo; verificação por execução (Step 5)

**Interfaces:**
- Consumes: tudo (T1–T6); `Vertex/MeshData` (T4), `load_startup_atlas()` (T3) para a textura do bind group.
- Produces:
  - `render.rs`: `pub struct Renderer` — `new(surface, device, queue, format, atlas)`, `resize(w, h)`, `set_chunk_mesh(cx, cz, &MeshData)`, `remove_chunk(cx, cz)`, `draw(view_proj: [[f32; 4]; 4], player_chunk: (i32, i32), highlight: Option<RayHit>, hud: &HudData)`.
  - Pipelines por topologia/profundidade compartilhando 1 shader WGSL e 1 bind group (textura+sampler) e 1 uniform `view_proj`: opaco (depth write, sem blend), transparente (blend alpha, sem depth write), HUD (sem teste de profundidade), linhas (topologia `LineList`, fragmento branco quando `uv.x < 0` — sentinela para a caixa de seleção).
  - Profundidade refeita em `resize`; ignorar resize 0×0 (Review Focus).
  - `main.rs`: `ApplicationHandler` do winit 0.30; captura de mouse (`CursorGrabMode::Confined`, fallback `Locked`); `DeviceEvent::MouseMotion` ⇒ yaw/pitch (sensibilidade 0.0025, pitch clamp ±89°); teclado físico: WASD, Espaço, Shift=`down`, F alterna voo, 1–9 hotbar, rodinha troca seleção, Esc libera o cursor (clique recoloca); botões: esquerdo quebra, direito coloca (respeitando `block_cell_intersects_player`); a cada frame: `ensure_area` no chunk do jogador (raio 6), remontar malhas de chunks carregados sem mesh e dos `dirty_chunks_for_edit`, atualizar física com `dt` do relógio.
  - HUD em clip space (mesmo shader, pipeline HUD): crosshair (2 quads brancos centrais) + 9 slots da hotbar com o tile lateral do bloco selecionado pelo índice, slot ativo com brilho maior. Caixa de seleção: 12 arestas do bloco mirado via pipeline de linhas.
  - Spawn: `(8.5, height_at(8,8)+2, 8.5)` do mundo `DEFAULT_SEED`; céu limpo via `LoadOp clear` cor 0.45/0.65/0.95.

- [ ] **Step 1: Rodar `cargo build` e corrigir até compilar** (erros de API wgpu 24/winit 0.30 resolvidos aqui, sem mudar interfaces).
- [ ] **Step 2: `cargo test --lib`** continua verde.
- [ ] **Step 3: Executar `cargo run` (timeout curto/importar como processo e encerrar após abrir)** — esperado: janela abre sem panic, terreno visível ao redor do spawn.
- [ ] **Step 4: Commit** `feat: wgpu renderer, window and game loop`.

### Task 8: Verificação final e README

**Files:**
- Create: `README.md`
- Test: suíte completa + smoke manual

**Interfaces:**
- Consumes: T0–T7 completos.
- Produces: `README.md` (como rodar, controles, como usar resource packs em `resourcepacks/` no esquema do Minecraft e o `atlas.png` opcional, escopo e não-objetivos, roadmap de fatias seguintes).

- [ ] **Step 1: `cargo test` completo verde; `cargo build --release` compila.**
- [ ] **Step 2: Smoke manual guiado** — andar/pular/colidir, F para voar, quebrar/colocar com mira e caixa de seleção, trocar hotbar, caminhar além do chunk inicial sem cair no vazio, redimensionar a janela (inclusive minimizar) sem panic; colocar um resource pack de teste (pasta ou zip mínimo com `assets/minecraft/textures/block/dirt.png` de cor distinta) em `resourcepacks/` e conferir que o tile muda sem recompilar, e que removê-lo volta ao procedural.
- [ ] **Step 3: Revisar `.gitignore`** (target/, atlas.png, textures/, resourcepacks/ fora do repo) e escrever o README.
- [ ] **Step 4: Commit final** `docs: manual smoke pass and README`.

---

## Self-review

- **Cobertura do spec:** janela wgpu/winit → T7; chunks infinitos + seed → T2; blocos/registro → T1; atlas procedural + override direto + loader de resource packs no esquema do Minecraft (zip/pasta, `pack.mcmeta`, namespaces, mapeamento tile→arquivo) → T3; meshing/face-culling/shading/malhas → T4; colisão/gravidade/voo/natação → T6; raycast/seleção/quebrar-colocar/hotbar → T5+T6+T7; testes de ruído/meshing/raycast/colisão/packs → T2/T4/T5/T6/T3. Fora de escopo do spec (persistência, mobs, craft, multiplayer, redstone, dia/noite, models/blockstates e tint de packs) ficam fora do plano de propósito.
- **Review Focus:** os 5 itens têm teste dono (T2/T6 borda do mundo, T4 `dirty_chunks_for_edit`, T6 intersecção do corpo, T3 packs quebrados, T7 resize 0×0 por verificação manual).
- **Consistência de tipos:** `Block/Face/tile` definidos em T1 e consumidos com os mesmos nomes em T3 (`atlas_uv(tile)`)/T4 (`Block::tile(face)`); `World::get_block/set_block/ensure_area` idênticos em T2/T4/T5/T6/T7; `Vertex` de T4 é o formato de vértice único do renderer em T7; `RayHit` de T5 é usado por T7 para seleção/colocação.
- **Proporção:** plano mais detalhado que o spec (precisa fixar assinaturas), mas sem corpos de código além de trechos de teste — quem executa escreve a implementação.
