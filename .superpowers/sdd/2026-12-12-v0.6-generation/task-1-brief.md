### Task 1: Blocos novos + atlas 256×48 (block.rs/texture.rs)

**Files:** Modify `src/block.rs`, `src/texture.rs`. Test nos mesmos.
**Produces:**
- `Block::{Sandstone(13), SnowyGrass(14), Cactus(15), Deepslate(16), CoalOre(17), IronOre(18), CopperOre(19), GoldOre(20), RedstoneOre(21), LapisOre(22), DiamondOre(23), EmeraldOre(24)}` — adjacentes após `CraftingTable(12)`, nunca renumerar os existentes.
  - `name()` no padrão curto existente; `canonical_name()`: `minecraft:sandstone`, `minecraft:snow_block` (SnowyGrass — tile de topo é o `snow.png` do pack), `minecraft:cactus`, `minecraft:deepslate`, `minecraft:coal_ore`, `minecraft:iron_ore`, `minecraft:copper_ore`, `minecraft:gold_ore`, `minecraft:redstone_ore`, `minecraft:lapis_ore`, `minecraft:diamond_ore`, `minecraft:emerald_ore`.
  - Flags: todos opacos+sólidos (Cactus incluso, cubo cheio nesta fatia). Durezas: Sandstone 1.5, SnowyGrass 0.5, Cactus 0.4, Deepslate 3.0, todos os minérios 3.0.
  - `tile()`: Sandstone 22 (todas), SnowyGrass Top 23 / Bottom 2 (dirt) / lados 24, Cactus lados 25 / Top 26 / Bottom 26, Deepslate 27, CoalOre 28, IronOre 29, CopperOre 30, GoldOre 31, RedstoneOre 32, LapisOre 33, DiamondOre 34, EmeraldOre 35. (Tiles 13–21 inalterados.)
- Atlas: `ATLAS_TILES = 48`, `ATLAS_H = 48` (`ATLAS_W = 256`); `atlas_uv` grade 16×3 (`col = tile % 16`, `row = tile / 16`, inset de meio texel nos dois eixos — tiles 0–21 com UVs equivalentes em espaço-texel às atuais).
- `TILE_PATHS: [Option<&str>; 48]` = índices 0–21 atuais + 22–35 conforme o plano da v0.6 (`block/sandstone.png`, `block/snow.png`, `block/grass_block_snow.png`, `block/cactus_side.png`, `block/cactus_top.png`, `block/deepslate.png`, `block/coal_ore.png`, `block/iron_ore.png`, `block/copper_ore.png`, `block/gold_ore.png`, `block/redstone_ore.png`, `block/lapis_ore.png`, `block/diamond_ore.png`, `block/emerald_ore.png`), resto `None`.
- `generate_atlas`: manter 0–21; desenhar 22–35 procedurais próprios (arenito claro com faixas, neve branca, lateral de grama nevada = terra com topo branco, cacto verde com espinhos, deepslate cinza-escuro rajado, minérios = fundo pedra com pintas da cor do minério). Tint de bioma continua só tiles 0/1/7 do ramo de pack.
- `compose_atlas`/override: funcionam pelas constantes (override antigo 256×32 estica p/ 256×48 — documente no relatório).

- [ ] **Step 1: Testes que falham** — ids 13–24 roundtrip + canonical de cada um; durezas da tabela; tiles por face (SnowyGrass Top23/Bottom2/Side24; Cactus Side25/Top26/Bottom26); atlas 256×48 determinístico; `atlas_uv(32)` na fileira 2 (`v0 >= 2/3`), `atlas_uv(0)` igual ao atual em espaço texel; tiles 22–35 gerados com pixels opacos.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib` verde nos módulos (o bin pode quebrar até a T4 — esperado).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T2 em `inventory.rs` e T3 em `world.rs` rodam agora. Edite **somente** `block.rs` + `texture.rs`. Não toque em `lib.rs`/`Cargo.toml`/`resourcepack.rs` (as needed-keys derivam de `TILE_PATHS` automaticamente) nem nos demais módulos.
