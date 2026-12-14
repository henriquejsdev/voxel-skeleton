### Task 7: Ícones 3D de blocos na hotbar/inventário (menu.rs + fiação main.rs)

**Files:** Modify `src/menu.rs`, `src/main.rs` (só a fiação do mapa de modelos). Se `ResolvedModel`/`ModelElement`/`ModelFace` não derivarem `Clone`, adicione o derive em `src/model.rs` (só isso) e reporte.
**Contexto:** no Java, item de bloco na hotbar/inventário é o modelo 3D visto em perspectiva isométrica (não sprite chapado); item não-bloco é sprite 2D. Hoje tudo é sprite do atlas (`icon_tile`). Plano: `docs/superpowers/plans/2026-12-13-v0.10-engine-models.md` Task 7. O mapa `HashMap<Block, ResolvedModel>` já existe no App (boot/reload da 0.8).

**Produces:**
- `GameMenu::set_block_models(&mut self, models: HashMap<Block, ResolvedModel>)` (clone do mapa do App no boot e no reload, junto dos outros setters).
- Helper puro de projeção (testável sem egui): dada uma caixa do modelo (from/to 0–16) e a matriz de rotação declarada, projeta os 8 cantos pra 2D normalizado [-1,1]². Rotação do inventário vanilla: escolha yaw/pitch documentados no código (referência: ver topo+frente+lado como no Java) e fixe-os em constantes nomeadas.
- Painter: pra item de bloco no slot (hotbar e grade do inventário/bancada), montar `egui::epaint::Mesh` com as faces dos elementos do modelo resolvido (fallback `model::fallback_elements` quando o mapa não tem o bloco), UV = sub-retângulo do tile no atlas egui atual (helper `atlas_uv` existente via `crate::texture`), shade por direção (mesma tabela do mesher: topo 1.0, lados 0.8/0.65, base 0.55 — ou a tabela já usada nos ícones, documente), faces pintadas em ordem de profundidade (painter's algorithm pela z média girada, descendente). Item sem bloco (graveto, comida, ferramentas) mantém o sprite 2D atual intocado.
- Slot vazio/seleção/moldura da hotbar não mudam.

- [ ] **Step 1: Teste que falha** — projeção pura: cubo cheio 0–16 projeta cantos dentro de [-1,1]² e o canto superior (y=16) fica acima dos cantos da base (y=0) na tela; rotação declarada constante bate nos valores documentados.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test` (módulos menu/main) + `cargo build` verdes.

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

Paralelismo: T2 em `mesher.rs` e T3 em `world.rs` rodam agora — você edita `menu.rs`, `main.rs` (só o setter call) e, se preciso, o derive em `model.rs`. Não toque nos demais.
