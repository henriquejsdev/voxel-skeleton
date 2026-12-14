### Task 2: Itens de minério + drops/velocidades estendidos (inventory.rs)

**Files:** Modify `src/inventory.rs` (só ele). Test no mesmo.
**Produces:**
- `Item::{Coal, RawIron, RawCopper, RawGold, Redstone, Lapis, Diamond, Emerald}` (novas variantes; as existentes intocadas):
  - `canonical_name()`: `minecraft:coal`, `minecraft:raw_iron`, `minecraft:raw_copper`, `minecraft:raw_gold`, `minecraft:redstone`, `minecraft:lapis_lazuli`, `minecraft:diamond`, `minecraft:emerald`.
  - `from_canonical_name`: cobre os 8 novos **e** os 12 blocos novos da T1 como `Item::Block` (Sandstone…EmeraldOre pelo `canonical_name` de cada um) — programe contra os nomes pinados no plano da v0.6; se `block.rs` ainda não tiver as variantes, aguarde ~30–60s e rode de novo em vez de mudar o contrato.
  - `icon_tile()`: Coal 36, RawIron 37, RawCopper 38, RawGold 39, Redstone 40, Lapis 41, Diamond 42, Emerald 43.
  - `max_durability() = None`, `is_tool() = false` p/ os 8.
- `tool_speed_for`: picaretas também valem (2 madeira/4 pedra) p/ {Sandstone, Deepslate, CoalOre, IronOre, CopperOre, GoldOre, RedstoneOre, LapisOre, DiamondOre, EmeraldOre}; machados inalterados (Log/Planks/CraftingTable); resto 1.
- `is_correct_tool_for`: picareta ⇒ {Stone, Cobblestone, Sandstone, Deepslate, todos os 8 minérios}; machado ⇒ {Log, Planks, CraftingTable}; resto false.
- `break_drops` estendido (contagens fixas documentadas):
  Sandstone⇒ picareta? [Sandstone] : []; SnowyGrass⇒[Dirt] (mão ok); Cactus⇒[Cactus] (mão ok); Deepslate⇒ picareta? [Deepslate] : [] (sem CobbedDeepslate nesta fatia); CoalOre⇒ picareta? [Coal] : []; IronOre⇒[RawIron]; CopperOre⇒[RawCopper ×3]; GoldOre⇒[RawGold]; RedstoneOre⇒[Redstone ×4]; LapisOre⇒[Lapis ×6]; DiamondOre⇒[Diamond]; EmeraldOre⇒[Emerald]. (×N = N entradas iguais na lista.)

- [ ] **Step 1: Testes que falham** — canonical roundtrip dos 8 itens + dos 12 blocos novos via `Item::Block`; `icon_tile` 36–43; tabelas speed/correct estendidas (picareta em Sandstone/Deepslate/minérios = correta com velocidade; machado em minério = 1/incorreta; mão em minério = incorreta); `break_drops` completo: mão em minério ⇒ [], picareta de madeira em IronOre ⇒ [RawIron], cobre ⇒ 3 pilhas de 1 RawCopper, SnowyGrass à mão ⇒ [Dirt], Cactus à mão ⇒ [Cactus], Deepslate sem picareta ⇒ [] e com picareta ⇒ [Deepslate].
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib inventory`).
- [ ] **Step 3:** Implementar (só `inventory.rs`; testes existentes que enumeram blocos/itens devem ser estendidos p/ cobrir os novos onde fizer sentido).
- [ ] **Step 4:** `cargo test --lib` verde no módulo.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T1 em `block.rs`/`texture.rs` e T3 em `world.rs` rodam agora. Edite **somente** `inventory.rs`.
