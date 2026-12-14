### Task 1: Loader/resolução de modelos + fallbacks (model.rs + resourcepack.rs)

**Files:** Create `src/model.rs`; Modify `src/resourcepack.rs` (loader de JSONs de modelo), `src/lib.rs` (1 linha `pub mod model;`)
**Fonte dos números:** `.superpowers/sdd/2026-12-13-v0.7-models/model-research-report.md` — leia a tabela dos 25 blocos antes de codar os fallbacks.

**Produces:**
- `resourcepack.rs`: `pub fn load_pack_models(packs: &[PathBuf]) -> (HashMap<String, String>, HashMap<String, String>)` — `(models, blockstates)`:
  - models: entradas `models/block/<nome>.json` em pasta ou zip → chave `"<nome>"` ... **formato fixo:** chave = caminho após o segmento `models/` sem `.json`, normalizado com `/` e lowercase — ex.: `"block/grass_block"`, `"block/cube_all"`.
  - blockstates: entradas `blockstates/<nome>.json` → chave `"<nome>"` sem extensão (ex.: `"grass_block"`).
  - Busca o segmento (`models/block/` ou `blockstates/`) em qualquer profundidade da entrada (zip com pasta-raiz incluso); case-insensitive no nome do arquivo; JSON ilegível é pulado com log; ordem dos packs como recebida (posteriores sobrescrevem a mesma chave).
- `model.rs` (tudo `pub`):
  - `pub enum ModelDir { Down, Up, North, South, West, East }` com `normal() -> [i32; 3]` (Down [0,-1,0], Up [0,1,0], North [0,0,-1], South [0,0,1], West [-1,0,0], East [1,0,0]) e `from_name(&str) -> Option<ModelDir>`.
  - `pub struct ModelFace { pub uv: [f32; 4], pub texture: String, pub tintindex: Option<i32>, pub cullface: Option<ModelDir>, pub rotation: u16 }` — uv `[x1,y1,x2,y2]` em unidades de modelo (0–16, pode sair da faixa — o mesher clampa); `texture` já **resolvida** (sem `#`, ex. `"block/dirt"`, namespace `minecraft:` removido se presente); rotation normalizada em {0,90,180,270} (arredondada p/ o múltiplo de 90 mais próximo).
  - `pub struct ModelElement { pub from: [f32; 3], pub to: [f32; 3], pub faces: [Option<ModelFace>; 6] }` — ordem dos índices: Down, Up, North, South, West, East.
  - `pub struct ResolvedModel { pub elements: Vec<ModelElement> }`.
  - `pub fn resolve_block_model(blockstate_json: Option<&str>, models: &HashMap<String, String>) -> Option<ResolvedModel>`:
    - blockstate: parse `variants`; escolha a chave `""` se existir, senão a menor chave em ordem lexicográfica; leia `model` (string `"minecraft:block/grass_block"` → chave `"block/grass_block"`; sem namespace idem). Sem blockstate/`variants`/`model` ⇒ `None`.
    - modelo: siga `parent` recursivamente (chave montada do mesmo jeito; parent ausente/quebrado ⇒ pare no último válido; ciclo ⇒ pare sem loop); `textures` mesclados com o filho vencendo; `elements`: os do filho se presentes (não-vazios), senão os do pai herdado mais próximo que os definir; elemento sem `from`/`to` usa `[0,0,0]`/`[16,16,16]`.
    - face: `texture` começa com `#` ⇒ resolve na variável mesclada (valor pode ser `"minecraft:block/dirt"` → `"block/dirt"`; forma objeto `{"texture": "..."}` tolerada onde aparecer — o zip 26.4 usa objeto p/ vidro); sem `#` ⇒ use como está (strip `minecraft:`). `uv` ausente ⇒ caixa cheia derivada de from/to projetada na face (fórmula vanilla: up/down usam x/z; north/south usam x e (16−z..16−y) conforme a convenção — documente a sua e teste com um cubo 0–16 ⇒ uv [0,0,16,16] em todas as faces). `tintindex`/`cullface`/`rotation` lidos quando presentes; face sem textura resolvível ⇒ textura = `""` (o mesher cai pro tile do bloco).
  - `pub fn fallback_elements(block: Block) -> Vec<ModelElement>` — formas no código com as dimensões da pesquisa (relatório §mapa por bloco): cubos cheios 0–16 com texturas por face via `TILE_PATHS` inverso quando o path existir (senão o path canônico da tabela), exceto: grass_block/snowy = base bottom_top de um elemento só (topo tile 0/23, base dirt, lateral 1/24 — o overlay de 2 elementos fica só no caminho de pack); tronco/deepslate = column (topo/base próprios); arenito = bottom_top (topo 45/base 46/laterais 22); bancada = cubo único com West=frente (`block/crafting_table_front`), Down=`block/oak_planks`, demais faces como no relatório; **cacto = 3 elementos** (`[1,0,1]-[15,16,15]` miolo, `[0,0,1]-[16,16,15]` N/S, `[1,0,0]-[15,16,16]` E/W; laterais dos braços SEM cullface; topos `block/cactus_top`, base miolo `block/cactus_bottom`); água = cubo cheio com a textura atual (o mesher trata água como antes).

- [ ] **Step 1: Testes que falham** — loader: zip com prefixo de pasta-raiz (`wrap/models/block/dirt.json` + blockstate) entra nas chaves certas; pasta com wrapper idem; JSON quebrado pulado. Resolução: blockstate `""` vence outras chaves; herança cube_all sintética com override de textura no filho; ciclo de parent termina; `#var` ausente ⇒ texture `""` sem falhar o resolve; forma objeto `{"texture":...}` resolvida; uv default de cubo ⇒ [0,0,16,16]; rotation 45 ⇒ 90.
  Fallbacks: cacto tem 3 elementos com os `from/to` acima; bancada West usa textura front e Down usa `block/oak_planks`; deepslate topo ≠ lateral.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib` verde nos módulos.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T2 em `block.rs`/`texture.rs` e T3 em `mesher.rs` rodam agora contra estas assinaturas pinadas. Edite **somente** `model.rs` (novo), `resourcepack.rs` (loader de modelos no fim/área própria) e a sua linha no `lib.rs`.
