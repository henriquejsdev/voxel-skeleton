### Task 3: Geração por bioma + minérios + árvores/cactos (world.rs)

**Files:** Modify `src/world.rs` (só ele). Test no mesmo.
**Fonte dos números (leia antes):** `.superpowers/sdd/2026-12-12-v0.6-research/jar-worldgen-report.md` §7 (remapeamento de Y §7.1, tabela de minérios, thresholds §7.2, receitas de superfície, árvores §7.4).

**Interfaces:**
- Consumes: blocos novos da T1 (`Sandstone`, `SnowyGrass`, `Cactus`, `Deepslate`, `CoalOre`…`EmeraldOre`) — programe contra esses nomes; se ainda não existirem na primeira compilação, aguarde ~30–60s e rode de novo (até ~10 min) sem mudar o contrato.
- Produces:
  - `pub enum Biome { Ocean, Desert, SnowyPlains, Taiga, Jungle, Forest, Plains }` (`Copy/Clone/Debug/PartialEq/Eq`) + `pub fn biome_for(temperature: f32, downfall: f32, surface_y: i32) -> Biome` **pura** (ordem do relatório §7.2): `surface_y < SEA_LEVEL` ⇒ Ocean; `temp ≥ 1.35 && down ≤ 0.35` ⇒ Desert; `temp ≤ 0.18` ⇒ SnowyPlains; `temp < 0.48 && down ≥ 0.50` ⇒ Taiga; `temp ≥ 0.82 && down ≥ 0.62` ⇒ Jungle; `down ≥ 0.58 && temp ≥ 0.42` ⇒ Forest; senão Plains.
  - `World` ganha `temp_noise: Noise2` (`Noise2::new(seed ^ 0x7E57)`) e `hum_noise` (`seed ^ 0x8BAD`) — o ruído de altura (`height_noise`) e `height_at` ficam **intocados**.
  - `pub fn temperature_at(&self, x: i32, z: i32) -> f32` = `-0.15 + 2.05 * (temp_noise.fbm(x*0.0022, z*0.0022, 4)*0.5 + 0.5)`;
    `pub fn downfall_at(&self, x: i32, z: i32) -> f32` = `0.05 + 0.95 * (hum_noise.fbm(x*0.0031, z*0.0031, 3)*0.5 + 0.5)`;
    `pub fn biome_at(&self, x: i32, z: i32) -> Biome` = `biome_for(temperature_at, downfall_at, height_at(x,z))`.
  - `generate_chunk` reestruturada por coluna:
    1. `h = height_at`, `biome = biome_at` da coluna.
    2. Camadas: y=0 Bedrock; abaixo da subsolo: `y ≤ 11` ⇒ Deepslate, senão Stone (vale em todos os biomas, mas só abaixo da subsolo — subsolo pode descer abaixo de 11 em colunas baixas).
    3. Superfície/subsolo por bioma (§7.2): Ocean `h<SEA` ⇒ topo Sand, subsolo Sand×1; Beach (`SEA ≤ h ≤ SEA+1`, qualquer bioma) ⇒ Sand topo + Sand×2; Desert ⇒ Sand topo + Sand×3 + Sandstone×2; SnowyPlains ⇒ SnowyGrass + Dirt×3; demais ⇒ Grass + Dirt×3. Água preenche até SEA_LEVEL como hoje (só onde `h < SEA`).
    4. **Minérios** (depois do terreno, antes das árvores): as 18 linhas da tabela §7.1 do relatório (banda Y remapeada, tentativas esperadas, tamanhos/discard) com `pub const ORE_DENSITY_SCALE: f64 = 1.0`; por chunk: `n = floor(E) + Bernoulli(E−floor)` via hash64 `(seed, cx, cz, salt)` (SplitMix atual generalizado p/ chunk+salt, sais distintos por linha e **sem colisão com o hash de árvores** — domínio separado, ex.: `seed ^ 0x4F52`); por tentativa: coluna uniforme no chunk, Y pela forma da linha (uniform: `min + rand(range)`; trapezoid: triangular `(u1+u2)/2` mapeado), random walk de até `size` colocações com passos ≤ `size×3`: só substitui Stone/Deepslate; em Air com `rand < discard` aborta a veio; clip nas bordas do chunk e Y 1…62.
    5. **Árvores/cactos por bioma** sobre o passe atual (margem 2, `set_leaf`, checagem de superfície): chances por coluna interior da tabela §7.4 (plains 0.0004 blob tronco 4–6; forest 0.035 blob carvalho ⅔/bétula ⅓ por hash, tronco 4–7; taiga 0.035 cone de spruce tronco 5–8; snowy 0.001 cone; jungle 0.10 blob alto tronco 4–12 com gate `h ≤ 46`; desert/ocean/beach zero), construtores blob (existente, parametrizado por tronco) e cone de spruce (camadas do topo com raio 2→1→0 a cada 1–2 Y, corte de cantos no raio 2, + ponta de 1 bloco). Espécies reusam `Log`/`Leaves`. Cactos no deserto: chance 0.004 por coluna de areia com margem 1, altura 1–3 (`hash` próprio), nunca adjacente à água.

- [ ] **Step 1: Testes que falham** — `biome_for` tabela completa de thresholds (incl. Ocean por altura); determinismo: dois mundos mesma seed ⇒ mêmes blocos em colunas amostradas e mesma contagem de minérios num chunk; receita de coluna: procurar uma coluna Desert na grade (`biome_at`) ⇒ topo Sand e Sandstone×2 na subsolo; coluna Snowy ⇒ topo SnowyGrass; `y=5` abaixo da subsolo é Deepslate numa coluna alta; minérios: em ≥ 9 chunks gerados (seed fixa) há ≥ 1 CoalOre e ≥ 1 IronOre no total, nenhum minério com y fora da sua banda remapeada (conferir DiamondOre: todo em y ≤ 17), nenhum minério como bloco de superfície (`height_at` da coluna nunca é minério).
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib world`).
- [ ] **Step 3:** Implementar em `world.rs` (manter `height_at` byte-idêntico; manter o comportamento de chunks salvos — `put_chunk_bytes`/dirty intactos).
- [ ] **Step 4:** `cargo test --lib` completo verde nos módulos (o bin pode quebrar até a T4 por matches exaustivos novos — esperado).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T1 em `block.rs`/`texture.rs` e T2 em `inventory.rs` rodam agora. Edite **somente** `world.rs`.
