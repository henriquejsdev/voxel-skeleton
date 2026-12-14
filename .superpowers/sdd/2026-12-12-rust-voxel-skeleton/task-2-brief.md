### Task 2: Ruído, chunks e geração de mundo

**Files:**
- Create: `src/noise.rs`, `src/world.rs`
- Modify: `src/lib.rs` (declarar `pub mod noise; pub mod world;`)
- Test: `#[cfg(test)]` nos mesmos arquivos

**Interfaces:**
- Consumes: `Block` (T1, exatamente como implementado: `Block::from_id`, `.id()`,
  variantes e flags — não redefina nada de bloco aqui).
- Produces (tudo `pub` onde indicado; coordenadas de mundo: x=leste, y=cima, z=sul):
  - `noise.rs`: `pub struct Noise2 { seed: u64 }`, `Noise2::new(seed)`,
    `noise2(&self, x: f32, z: f32) -> f32` em `[-1, 1]` (value noise com hash
    determinístico dos pontos de lattice + interpolação suave — smoothstep —
    remapeado `*2-1`), `fbm(&self, x: f32, z: f32, octaves: u32) -> f32`
    (soma de oitavas com lacunaridade 2 e ganho 0.5, normalizada pela soma das
    amplitudes, resultado em `[-1, 1]`).
  - `world.rs`: `pub const CHUNK_X: usize = 16`, `CHUNK_Y: usize = 64`,
    `CHUNK_Z: usize = 16`, `SEA_LEVEL: i32 = 30`, `DEFAULT_SEED: u64 = 1337`.
  - `pub struct Chunk { data: Vec<u8> }` com `index(x, y, z)`, `get`, `set` locais
    (layout interno livre, mas `get`/`set`/`index` têm que ser mutuamente
    consistentes; `data` inicializada com `Air`).
  - `pub struct World` com `World::new(seed)`, `height_at(&self, x: i32, z: i32) -> i32`
    (= `34 + (fbm(x*0.012, z*0.012, 4) * 10.0) as i32`, clamp 4..=56),
    `get_block(&self, x, y, z) -> Block` (`Air` fora do mundo não carregado ou y fora de 0..64),
    `set_block(&mut self, x, y, z, b) -> bool` (false se chunk ausente ou y fora),
    `ensure_chunk(&mut self, cx, cz)`, `ensure_area(&mut self, cx, cz, radius: i32)`
    (carrega quadrado `[-radius, radius]²` e remove chunks com Chebyshev > radius+2),
    `loaded(&self, cx, cz) -> bool`.
  - Geração do chunk: por coluna, y=0 bedrock, pedra até h-4, terra até h-1, topo
    grama (areia se h ≤ SEA_LEVEL+1), água preenchendo até SEA_LEVEL quando
    h < SEA_LEVEL; árvore determinística por hash de `(x, z, seed)` com chance
    ~0.8% e margem 2 da borda do chunk: tronco 4–5 + copa de folhas 3×3×2/5×5 parcial.
    Árvores escrevem só dentro do próprio chunk (folhas fora do limite são puladas).

- [ ] **Step 1: Testes que falham** — mesmo seed ⇒ mesma altura e mesmo bloco em/de
  coluna amostrada após `ensure_chunk(0,0)` duas vezes em mundos separados;
  `get_block(0,0,0) == Bedrock`; abaixo do nível do mar há `Water` (procure uma
  coluna com `height_at < SEA_LEVEL` numa grade amostrada e afirme `Water` em
  `y == SEA_LEVEL` nela); `ensure_area(0,0,2)` carrega 25 chunks e `get_block`
  fora do chunk não carregado é `Air`; ruído em `[-1,1]` em grade amostrada e
  determinístico; coordenadas negativas: bloco em (-1, 0, -1) cai no chunk (-1,-1)
  (roundtrip set/get após ensure).
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib`).
- [ ] **Step 3: Implementar `noise.rs` e `world.rs`** (conversão mundo→chunk com
  `div_euclid`/`rem_euclid`).
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** — SUBSTITUÍDO por ruling do ledger (sem git nesta máquina):
  apenas implementar, testar e reportar.

Ambiente de build (obrigatório em todo comando cargo nesta máquina):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo test --lib
```

Contrato de integração: `World::get_block`/`set_block`/`ensure_area`/`loaded` e as
constantes são a fronteira que mesher (T4), raycast (T5) e física (T6) vão consumir
— não acesse `chunks` fora de `world.rs`, e não mude nomes/assinaturas/valores.
Qualquer dúvida ⇒ `NEEDS_CONTEXT`, nunca variação silenciosa.
