### Task 8: Verificação final e README (+ conserto do spawn)

**Files:**
- Create: `README.md`
- Modify: `src/main.rs` (somente a escolha do spawn, ver abaixo), `.gitignore` (só se faltar algo)
- Test: suíte completa + smoke por execução/screenshot

**Interfaces:**
- Consumes: T0–T7 completos (70 testes de lib verdes, build debug+release verdes,
  smoke da T7 com screenshot).
- Produces:
  1. **Conserto do spawn (ruling do controlador):** a fórmula literal
     `(8.5, height_at(8,8)+2, 8.5)` cai sobre uma copa de árvore determinística
     (folhas a ~0.5 m). Substituir por busca determinística de coluna limpa:
     helper `spawn_position(world: &World) -> [f32; 3]` no `main.rs` que varre
     offsets em ordem determinística a partir de (8,8) (anéis de Chebyshev
     crescente até raio 16, desempate estável por dz/dx) e escolhe a primeira
     coluna onde: bloco da superfície em `height_at(x,z)` é `Grass` **e** as
     células `height+1 ..= height+4` são todas `Air`. Spawn = centro da coluna,
     pés em `(height+1) as f32`. Se nada for encontrado, fallback = fórmula original.
     Teste unitário no `main.rs` (`cargo test --bin voxel-skeleton`): com
     `World::new(DEFAULT_SEED)` + `ensure_area(0,0,2)`, o bloco sob os pés do
     spawn não é `Leaves`/`Log` e há ao menos 2 células de ar acima da cabeça.
  2. **Verificação final:** `cargo test` completo verde (lib 70 + bin),
     `cargo build --release` compila; smoke por execução com screenshot do spawn
     inicial (vista livre, sem folhas na cara); smoke com resource pack de teste
     temporário (pasta com `assets/minecraft/textures/block/grass_block_top.png`
     e `dirt.png` sólidos de cor distinta, ex. magenta) em `resourcepacks/` —
     screenshot mostra o tile trocado sem recompilar; remover o pack e conferir
     que volta ao procedural. Reporte com honestidade o que foi verificado por
     execução/screenshot vs. inspeção (teclado/mouse sintéticos não são viáveis
     neste ambiente; resize/minimizar idem — não invente passes que não rodou).
  3. **`README.md`** com: o que é o projeto (esqueleto voxel Rust clean-room;
     nenhum asset/código da Mojang no repo); **como rodar nesta máquina**
     (toolchain windows-gnu + MinGW portátil, snippet completo de PATH +
     `CARGO_TARGET_DIR` ASCII e por quê, `cargo run` / exe em
     `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe`); controles
     (mouse/clique captura, WASD, espaço, F voo + espaço/shift, quebra/coloca,
     hotbar 1–9/rodinha, Esc); **resource packs no esquema do Minecraft**
     (pasta `resourcepacks/` ao lado do exe ou no cwd, zip ou pasta,
     árvore `assets/minecraft/textures/block/*.png`, `pack.mcmeta`, precedência,
     fallback procedural por tile, mapeamento tile→arquivo, `atlas.png` opcional
     via `VOXEL_TEXTURE_DIR`); testes (`cargo test --lib`, 70+); escopo v0.1 e
     não-objetivos (sem salvar mundo, sem mobs/craft/multiplayer/redstone,
     packs só-textura nesta fatia); limitações conhecidas (água cubo cheio,
     folhas opacas, pacing ~25–38fps observado em smoke); roadmap (salvar mundo,
     models/tint de packs, slice de protocolo p/ servidor Java com versão pinada).
- [ ] **Step 1:** Conserto do spawn + teste do binário; `cargo test` completo verde;
  `cargo build --release` compila.
- [ ] **Step 2:** Smokes com screenshot (spawn limpo; pack magenta; pack removido).
  Encerrar todos os processos do jogo ao fim; limpar o pack de teste e qualquer
  artefato temporário fora do `src/`/`README.md`.
- [ ] **Step 3:** Revisar `.gitignore` (`/target`, `atlas.png`, `textures/`,
  `/resourcepacks/`) e escrever o `README.md`.
- [ ] **Step 4: Commit** — SUBSTITUÍDO por ruling do ledger (sem git).

Ambiente de build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo test
cargo build --release
```

Escopo fechado: NÃO corrija os demais Minors deferred no ledger (foco, pacing,
offsets, logs) — eles vão para a triagem da revisão final da branch. Só spawn +
verificação + README.
