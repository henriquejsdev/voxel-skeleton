### Task 4: Mesher de chunk (face culling)

**Files:**
- Create: `src/mesher.rs`
- Modify: `src/lib.rs` (declarar `pub mod mesher;`)
- Test: `#[cfg(test)]` em `src/mesher.rs`

**Interfaces:**
- Consumes: `Block/Face` (T1), `World` (T2), `atlas_uv` (T3) — exatamente como implementados.
- Produces (tudo `pub`):
  - `#[repr(C)] #[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Vertex { pub pos: [f32; 3], pub uv: [f32; 2], pub shade: f32 }`
    com `bytemuck::{Pod, Zeroable}`.
  - `pub struct MeshData { pub opaque: Vec<Vertex>, pub transparent: Vec<Vertex> }`
    (triângulos não indexados, 6 vértices/face).
  - `build_chunk_mesh(world: &World, cx: i32, cz: i32) -> MeshData`:
    - Lê o mundo **somente** via `World::get_block` (nunca o `HashMap` de chunks,
      nunca `Chunk.data`) — invariante para o futuro mundo vindo de servidor.
    - Itera os blocos do chunk (locais 0..16/0..64/0..16 → coords de mundo),
      pula `Air`. Para cada face do bloco `B` na direção `d` com vizinho
      `N = get_block(pos + d)`: emite a face sse `!N.is_opaque() && N != B`.
    - Bloco opaco → malha `opaque`; transparente (vidro/água) → malha `transparent`.
      Água é cubo cheio nesta fatia (topo em y+1, sem rebaixamento).
    - Tile por face via `B.tile(face)` + `atlas_uv(tile)`; UV com v=0 no **topo**
      da face (nas faces laterais, a faixa superior do quad — y+1 — recebe v0,
      então a faixa verde do lado da grama fica em cima).
    - Shading por face: Top 1.0, Bottom 0.55, East/West 0.8, North/South 0.65.
    - `pos` em coordenadas de mundo (metros), não relativas ao chunk.
  - `dirty_chunks_for_edit(x: i32, z: i32) -> Vec<(i32, i32)>` — chunk do bloco
    (`div_euclid`) + vizinhos quando `lx==0||lx==15` / `lz==0||lz==15`.

- [ ] **Step 1: Testes que falham** — mundo sintético (helper nos testes: `ensure_chunk`
  + varrer o chunk com `set_block(.., Air)` para esvaziar o terreno gerado, depois
  colocar os blocos do cenário): um único bloco de pedra no ar ⇒ `opaque.len()==36`
  e `transparent` vazia; dois blocos de pedra adjacentes ⇒ 60 vértices (10 faces,
  2 internas cortadas); bloco totalmente cercado por opacos ⇒ 0 vértices;
  um bloco de vidro sozinho ⇒ 36 em `transparent` e 0 em `opaque`; dois blocos de
  água adjacentes ⇒ 60 em `transparent` (face interna água-água cortada);
  `dirty_chunks_for_edit(16, 0)` inclui `(0,0)` e `(1,0)`, e
  `dirty_chunks_for_edit(24, 8)` == `[(1,0)]` exatamente; todos os UVs em `[0,1]`;
  nenhuma posição de vértice fora do chunk pedido.
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib mesher`).
- [ ] **Step 3: Implementar `mesher.rs`** com tabela de faces (cantos do cubo
  `[0,1]³` por direção + tile via `Block::tile(face)`), triangulação (0,1,2)(0,2,3)
  com os cantos ordenados de forma consistente por face.
- [ ] **Step 4: Rodar e confirmar PASS** (`cargo test --lib` inteiro, sem regressão).
- [ ] **Step 5: Commit** — SUBSTITUÍDO por ruling do ledger (sem git): implementar,
  testar, reportar.

Ambiente de build (obrigatório em todo comando cargo nesta máquina):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo test --lib mesher
```

Contrato de integração: `Vertex` (layout pos/uv/shade) é o formato único que o
renderer (T7) vai consumir; `Face::normal` da T1 define as direções; `atlas_uv` da
T3 define as UVs (v=0 topo). Não mude nada disso — dúvida ⇒ `NEEDS_CONTEXT`.
