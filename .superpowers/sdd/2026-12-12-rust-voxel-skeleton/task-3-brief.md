### Task 3: Atlas de texturas + loader de resource packs (esquema Minecraft)

**Files:**
- Create: `src/texture.rs`, `src/resourcepack.rs`
- Modify: `src/lib.rs` (declarar `pub mod texture; pub mod resourcepack;`)
- Test: `#[cfg(test)]` nos mesmos arquivos (packs sintéticos em pasta temporária única por teste)

**Interfaces:**
- Consumes: tiles de T1 (13 tiles usados; atlas tem 16) e `DEFAULT_SEED` de T2.
- Produces (`texture.rs`, tudo `pub`):
  - `pub const ATLAS_TILES: u32 = 16`, `TILE_PX: u32 = 16`, `ATLAS_W: u32 = 256`, `ATLAS_H: u32 = 16`.
  - `pub struct AtlasImage { pub width: u32, pub height: u32, pub rgba: Vec<u8> }` (RGBA8, linha de cima primeiro).
  - `pub const TILE_PATHS: [Option<&'static str>; 16]` — caminho relativo a `textures/`
    por tile: `0→block/grass_block_top.png`, `1→block/grass_block_side.png`,
    `2→block/dirt.png`, `3→block/stone.png`, `4→block/oak_planks.png`,
    `5→block/oak_log.png`, `6→block/oak_log_top.png`, `7→block/oak_leaves.png`,
    `8→block/sand.png`, `9→block/glass.png`, `10→block/water_still.png`,
    `11→block/bedrock.png`, `12→block/cobblestone.png`, `13..16→None`.
  - `generate_atlas(seed: u64) -> AtlasImage` — padrões determinísticos por tile
    (grão via hash xorshift por pixel, sem rand externo): grama topo verde variado;
    grama lado terra com faixa verde no topo (linhas y<4); terra marrom; pedra cinza
    com manchas; tábua com réguas horizontais; tronco com veios verticais / topo com
    anéis; folhas verde-escuro com buracos (**alfa cheio**, pois é opaca); areia;
    vidro quase transparente com borda clara; água azul com alfa 180 em todos os
    pixels; bedrock cinza irregular; pedregulho com células.
  - `compose_atlas(seed: u64, pack_textures: &HashMap<String, DynamicImage>) -> AtlasImage`
    — começa do `generate_atlas(seed)`; para cada tile cujo `TILE_PATHS[tile]` esteja
    no mapa, recorta o quadro quadrado do canto superior esquerdo (`min(w,h)`) da
    imagem do pack, redimensiona para 16×16 (nearest) e cola no lugar do tile.
  - `load_atlas_override() -> Option<AtlasImage>` — procura `VOXEL_TEXTURE_DIR/atlas.png`
    e depois `atlas.png` ao lado do executável; se abrir, redimensiona (nearest) para
    256×16; qualquer erro ⇒ `None`. Prioridade máxima sobre packs.
  - `load_startup_atlas() -> AtlasImage` — `load_atlas_override()` se existir, senão
    `compose_atlas(DEFAULT_SEED, &load_pack_textures(&discover_resourcepacks()))`.
    É isto que T7 consome.
  - `atlas_uv(tile: u16) -> (f32, f32, f32, f32)` ⇒ `(u0, v0, u1, v1)` com inset de
    meio texel para evitar sangramento. Convenção: v=0 no topo da imagem
    (o renderer da T7 sobe a textura coerente com isso).
- Produces (`resourcepack.rs`, esquema de pastas/zip do Minecraft, tudo `pub`):
  - `discover_resourcepacks() -> Vec<PathBuf>` — junta `<exe_dir>/resourcepacks` e
    `./resourcepacks` (nesta ordem; os do cwd sobrepõem os do exe); entradas: arquivos
    `*.zip` (extensão case-insensitive) e pastas (exceto nomes começando com `.`);
    ordena por nome de arquivo dentro de cada diretório (posteriores sobrepõem
    anteriores); diretório inexistente ⇒ lista vazia, sem panic.
  - `load_pack_textures(packs: &[PathBuf]) -> HashMap<String, DynamicImage>` — para
    cada fonte na ordem dada (chaves sobrescritas pelas seguintes): se diretório,
    varre recursivamente `assets/<namespace>/textures/**/*.png`; se arquivo, abre
    como zip e lê as mesmas entradas em memória. Chave = caminho após `textures/`,
    normalizado com `/` e minúsculas (ex.: `block/dirt.png`). Dentro de cada pack,
    processa namespaces ≠ `minecraft` primeiro e `minecraft` por último (ele vence).
    PNG que não decodifica é pulado com `eprintln!`; zip/pack inválido é pulado
    inteiro, sem panic.
  - `read_pack_description(source: &Path) -> Option<String>` — lê `pack.mcmeta` da
    fonte (pasta ou zip), extrai via `serde_json` tolerante: prefere a string
    `pack.description`; senão o número `pack.pack_format` como string; qualquer
    erro/ausência ⇒ `None`. Usado só para log de startup.

- [ ] **Step 1: Testes que falham (procedural)** — `generate_atlas(1337)` tem 256×16 e
  `rgba.len() == 256*16*4`; duas chamadas geram bytes idênticos; tile da água tem
  alfa < 255 e tile da pedra alfa == 255 em todos os pixels; `atlas_uv(1)` dentro de
  `[0,1]` e `u1 > u0`; `TILE_PATHS[0] == Some("block/grass_block_top.png")`.
- [ ] **Step 2: Rodar e confirmar FAIL.**
- [ ] **Step 3: Implementar `texture.rs`** (padrões pequenos e determinísticos).
- [ ] **Step 4: Rodar e confirmar PASS.** Teste extra: salvar o atlas gerado como PNG
  temporário, apontar `VOXEL_TEXTURE_DIR` para a pasta e confirmar
  `load_atlas_override()` devolvendo 256×16 (ou `None` com pasta inexistente, sem
  panic). Cuide para restaurar/remover a variável de ambiente ao fim do teste.
- [ ] **Step 5: Commit** — SUBSTITUÍDO por ruling do ledger (sem git): implementar,
  testar, reportar.
- [ ] **Step 6: Testes que falham (packs)** — usando pastas temporárias únicas
  (`std::env::temp_dir()` + pid + nome do teste, limpeza no fim): (a) pack em pasta
  com `assets/minecraft/textures/block/dirt.png` sólido magenta e
  `assets/outro/textures/block/dirt.png` ciano ⇒ `load_pack_textures` devolve magenta
  (namespace `minecraft` vence); (b) pack `.zip` montado com `zip::write` contendo
  `block/cobblestone.png` verde e `pack.mcmeta` válido ⇒ entra no mapa e
  `read_pack_description` devolve `Some`; (c) dois packs `[p1, p2]` com a mesma
  textura ⇒ valor de `p2`; (d) `compose_atlas` com o mapa de (a) cola magenta no
  tile 2 e mantém o procedural no tile 3; (e) textura 32×32 quadrada e uma tira
  16×64 (animada) compõem sem panic e o atlas segue 256×16; (f) zip com bytes lixo e
  PNG corrompido são ignorados sem panic.
- [ ] **Step 7: Implementar `resourcepack.rs`** (zip via `zip` crate sobre
  `Cursor<Vec<u8>>`; pasta via varredura recursiva com `std::fs`) **e completar
  `compose_atlas`/`load_startup_atlas` em `texture.rs`.**
- [ ] **Step 8: Rodar `cargo test --lib` e confirmar PASS.**

Ambiente de build (obrigatório em todo comando cargo nesta máquina):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo test --lib
```

Contrato de integração: `TILE_PATHS` ↔ tiles da T1 (0..12), chaves do mapa de packs
normalizadas como acima, e `load_startup_atlas()` são a fronteira que o renderer
(T7) consome. Nada de assets da Mojang no repositório: os packs dos testes são
sintéticos gerados no teste. Dúvida ⇒ `NEEDS_CONTEXT`, nunca variação silenciosa.
