### Task 3: Mesher por elementos (mesher.rs)

**Files:** Modify `src/mesher.rs`. Test no mesmo.
**Interfaces (pinadas — a T1 implementa em paralelo contra estas assinaturas exatas):**
- `crate::model::{ModelDir, ModelFace, ModelElement, ResolvedModel}` com:
  `ModelDir::{Down,Up,North,South,West,East}` + `normal() -> [i32;3]`;
  `ModelFace { uv: [f32;4], texture: String, tintindex: Option<i32>, cullface: Option<ModelDir>, rotation: u16 }`;
  `ModelElement { from: [f32;3], to: [f32;3], faces: [Option<ModelFace>;6] }` (ordem Down,Up,North,South,West,East);
  `ResolvedModel { elements: Vec<ModelElement> }`.
  Se o módulo ainda não existir na sua primeira compilação, aguarde ~30–60s e rode de novo (até ~10 min) — não mude as assinaturas.
- Consumes: `World::get_block`, `Block`/`Face` da T2 (tiles corrigidos são só dados — você lê `block.tile(face)` como hoje no fallback).
- Produces:
  - `pub fn build_chunk_mesh_with_models(world: &World, cx: i32, cz: i32, models: &std::collections::HashMap<Block, crate::model::ResolvedModel>) -> MeshData`
  - `build_chunk_mesh(world, cx, cz)` continua existindo e delega com mapa vazio (fallback puro via `model::fallback_elements` — atenção: mesmo com mapa vazio, o caminho novo emite via elementos; os testes atuais de contagem do cubo cheio devem continuar verdes porque o fallback de cubo cheio emite exatamente as mesmas 6 faces/UVs para os blocos simples).
  - Emissão por elemento: origem `block_pos + from/16`, tamanho `(to-from)/16` em coordenadas de mundo; elemento degenerado (`from >= to` em qualquer eixo) é pulado.
  - Por face presente do elemento:
    - tile: índice cujo `TILE_PATHS[tile] == Some(face.texture)` (busca reversa linear 48 — pré-calcule um `HashMap<&str, u16>` por chamada a partir de `TILE_PATHS`); não achou (incl. textura `""`) ⇒ `block.tile(dir_face)` atual.
    - UV: sub-retângulo do tile a partir de `face.uv` em unidades 0–16: `u = (col*16 + clamp(x,0,16)) / 256`, `v = (row*16 + clamp(y,0,16)) / ATLAS_H` usando `crate::texture::{ATLAS_W, ATLAS_H, TILE_PX}` e a grade 16×3 atual (helper local simples, sem mudar `atlas_uv` público); `face.rotation` (0/90/180/270) permuta os cantos no plano da face.
    - Culling: se `face.cullface == Some(d)` ⇒ emite só se `!world.get_block(pos + d.normal()).is_opaque()`; sem `cullface` ⇒ regra atual (`!neighbor_opaque && neighbor != block`) com o vizinho na direção da face.
    - Sombreamento por direção igual ao atual; malha opaca/transparente pela opacidade do **bloco** (como hoje); água usa o fallback (cubo) — o modelo dela não tem elementos.
  - Faces internas entre elementos do mesmo bloco seguem a regra acima sem tratamento especial (documentar no relatório).

- [ ] **Step 1: Testes que falham** (mundo sintético com o helper existente de esvaziar chunk):
  - modelo sintético de 1 elemento metade da altura (`to.y = 8`) p/ um bloco ⇒ só faces dentro da metade inferior (contagem de vértices = faces laterais+topo da metade, sem face de baixo do bloco) e UVs dentro do tile;
  - face com `cullface` p/ o leste: vizinho opaco ⇒ some; vizinho ar ⇒ aparece;
  - `fallback_elements(Cactus)` (3 caixas) num mundo vazio (só o cacto) ⇒ contagem de vértices maior que a de um cubo cheio (36) e há vértices com x fracionário 1/16 e 15/16 (braços laterais);
  - rotação de UV 90° numa face sintética troca os cantos (assert pelo menos num vértice com uv esperado);
  - `build_chunk_mesh` (mapa vazio) num cubo de pedra isolado continua 36 vértices opacos (compat com a suíte atual).
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib` verde no módulo (suíte mesher atual intacta).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T1 em `model.rs`/`resourcepack.rs` e T2 em `block.rs`/`texture.rs` rodam agora. Edite **somente** `mesher.rs`.
