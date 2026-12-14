### Task 3: Motor de luz do céu propagada (world.rs)

**Files:** Modify `src/world.rs` only (propagação + hooks nos seus próprios caminhos de geração/edição; se precisar de 1 linha em main.rs pra disparar relight, pare e reporte em vez de editar — o integrador decide).
**Contexto:** hoje não há luz armazenada: o mesher estima brilho por direção e cavernas ficam claras. O vanilla guarda luz 0–15 por bloco (céu desce 15 da superfície e decai −1 por passo através de blocos não-opacos). Plano: `docs/superpowers/plans/2026-12-13-v0.10-engine-models.md` Task 3. A T4 (depois) vai amostrar esta luz no mesher — sua API é o contrato.

**Produces:**
- `Chunk` ganha `sky_light: Vec<u8>` (volume CHUNK_VOLUME, inicializado 0) + `block_light: Vec<u8>` reservado todo 0 (não propague bloco ainda).
- `World::pub fn light_at(&self, x: i32, y: i32, z: i32) -> u8` — luz do céu na célula: chunk não carregado → 15 se `y >= CHUNK_Y` senão 0 (documente); `pub fn block_light_at(...) -> u8` análogo (0).
- Propagação ao gerar/preencher chunk (`set_block` em massa da geração pode desligar a propagação por chamada e ligar um `recompute_light(cx, cz)` único ao final — API interna sua, documente): semeia 15 das células de céu aberto (primeira célula não-opaca descendo de y=CHUNK_Y-1... use a semântica: célula com opacidade false acima da maior coluna opaca recebe até a fronteira) e BFS −1 pros 6 vizinhos através de células não-opacas (opacas recebem e propagam? No vanilla, bloco opaco tem luz própria reduzida à da fonte, mas não propaga pra além — implemente: célula opaca guarda o valor de entrada, não espalha).
- Edição (`World::set_block` usado pelo jogo): marca a vizinhança (chunk +adjacent) pra relight; expose `pub fn take_light_dirty(&mut self) -> Vec<(i32,i32)>` ou recalcula sync nos chunks afetados — escolha a forma simples correta e documente; correção de luz **velha** (remover luz onde ela não chega mais) via recompute completo do chunk afetado (sem BFS incremental de remoção).
- Luz é derivada: chunks de sistemas de save atuais não têm array → `Chunk::new`/load inicializa zerado e o caminho de entrada do mundo recomputa (garanta que todo chunk que entra via geração normal já nasce com luz computada).

- [ ] **Step 1: Testes que falham** — (a) coluna aberta: `light_at` == 15 do topo até a superfície; (b) teto opaco de 1 bloco sobre uma sala: dentro decai (≤14 e menor com a distância da borda; centro da sala < borda); (c) bloco opaco zera a propagação atrás dele (célula atrás == valor < célula da fonte); (d) editar bloco removendo o teto → `light_at` sobe pro valor de céu aberto; recolocar o teto → volta a cair (sem luz velha); (e) chunk não carregado → regra documentada.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib world` verde.

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`. Sem crates novas: BFS com fila própria.

Paralelismo: T2 (AO) está em `mesher.rs`; pesquisa de entidades é read-only. Você edita **somente** `world.rs`.
