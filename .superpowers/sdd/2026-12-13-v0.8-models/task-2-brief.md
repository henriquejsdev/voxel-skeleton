### Task 2: Correções de tiles da bancada/deepslate/arenito/cacto + desenho dos tiles 44–47 (block.rs/texture.rs)

**Files:** Modify `src/block.rs`, `src/texture.rs`. Test nos mesmos.
**Produces:**
- `Block::tile()` corrigido pela pesquisa do jar (`model-research-report.md`):
  - CraftingTable: Top 16, **West 18 (frente)**, North/South/East 17 (lateral), **Bottom 4** (tábua/oak_planks).
  - Deepslate: Top/Bottom **44** (novo), lados 27.
  - Sandstone: Top **45** (novo), Bottom **46** (novo), lados 22.
  - Cactus: lados 25, Top 26, **Bottom 47** (novo).
  - Demais tiles inalterados (SnowyGrass Top23/Bottom2/Side24 incluso).
- `TILE_PATHS[44..48]` = `"block/deepslate_top.png"`, `"block/sandstone_top.png"`, `"block/sandstone_bottom.png"`, `"block/cactus_bottom.png"` (array continua `[Option<&str>; 48]`).
- `generate_atlas`: desenhos procedurais próprios p/ 44–47 (deepslate_top: cinza-escuro rajado mais escuro que o lado; sandstone_top: claro liso com faixa; sandstone_bottom: tom médio com faixa; cactus_bottom: verde canelado escuro), alpha 255; nenhum outro tile muda.

- [ ] **Step 1: Testes que falham** — tiles por face corrigidos (bancada West18/Bottom4; deepslate Top44; arenito Top45/Bottom46; cacto Bottom47); `TILE_PATHS` 44–47 exatos; tiles 44–47 gerados opacos e distintos dos vizinhos 27/22/25 (pelo menos um pixel difere de cada um).
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib` verde nos módulos (o bin pode quebrar até a T4 — esperado).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T1 em `model.rs`/`resourcepack.rs` e T3 em `mesher.rs` rodam agora. Edite **somente** `block.rs` + `texture.rs`. Não toque em `lib.rs`/`Cargo.toml`/`resourcepack.rs` nem nos demais módulos.
