### Task 2: Bloco Bancada + atlas 256×32 com ícones (block.rs/texture.rs)

**Files:**
- Modify: `src/block.rs`, `src/texture.rs`
- Test: `#[cfg(test)]` nos mesmos

**Interfaces:**
- Consumes: nada novo (registry/atlas existentes).
- Produces:
  - `Block::CraftingTable` — novo **id 12** (último da ordem atual: `..., Cobblestone(11), CraftingTable(12)`):
    - `name()` no padrão existente de nomes curtos do enum (olhe como os demais são escritos e siga).
    - `canonical_name() = "minecraft:crafting_table"`, `is_opaque/is_solid = true`, `is_transparent = false`.
    - `hardness() = 2.5` (`break_ticks_hand`/`break_seconds_hand`/`is_survival_breakable` seguem a fórmula existente — viram 75 ticks / 3.75 s automaticamente).
    - `tile(face)`: Top 16, North **18** (frente), South/East/West 17 (lateral), Bottom 17.
  - `texture.rs`:
    - `ATLAS_TILES = 32`, `ATLAS_H = 32` (`ATLAS_W = 256` inalterado).
    - `atlas_uv(tile)` em grade 16×2: `col = tile % 16`, `row = tile / 16`; u/v com inset de meio texel nos dois eixos (tiles 0–12 devem produzir UVs equivalentes aos atuais na fileira 0).
    - `TILE_PATHS: [Option<&'static str>; 32]`: índices 0–12 iguais aos atuais; 13 `"item/stick.png"`, 14 `"item/wooden_pickaxe.png"`, 15 `"item/stone_pickaxe.png"`, 16 `"block/crafting_table_top.png"`, 17 `"block/crafting_table_side.png"`, 18 `"block/crafting_table_front.png"`, 19 `"item/wooden_axe.png"`, 20 `"item/stone_axe.png"`, 21 `"item/apple.png"`, 22–31 `None`.
    - `generate_atlas`: manter os padrões 0–12; desenhar os novos tiles **procedurais próprios**: 13 graveto (linha diagonal marrom, fundo transparente), 14 picareta de madeira (cabo diagonal + cabeça em arco marrom-clara), 15 picareta de pedra (cabo + cabeça cinza), 16 topo da bancada (tábuas com linhas de grade escuras), 17 lateral (tábuas + faixa escura embaixo), 18 frente (tábuas + grade + silhuetas escuras simples), 19 machado de madeira (cabo + cunha marrom), 20 machado de pedra (cunha cinza), 21 maçã (círculo vermelho + cabo marrom + folha verde). Itens (13–15, 19–21) com fundo transparente (alpha 0 fora do desenho).
    - `compose_atlas`/tint de bioma e `load_atlas_override` (resize p/ `ATLAS_W×ATLAS_H`) continuam funcionando pelas constantes — confira se o override antigo 256×16 é tratado (resize estica; aceitável e documentado no relatório).

- [ ] **Step 1: Testes que falham** — atlas 256×32 e determinismo (duas gerações iguais); `atlas_uv(16)` cai na fileira 1 (`v0 >= 0.5`) e `atlas_uv(17)` tem u maior que o de 16 na mesma fileira; `atlas_uv(0..13)` equivalentes aos valores anteriores (fileira 0); CraftingTable: id 12 roundtrip `from_id`, canonical, hardness 2.5, tiles Top16/North18/South17/Bottom17, opaco+sólido; tiles novos gerados têm algum pixel opaco (graveto, picaretas, machados, maçã, bancada) e, nos itens, cantos transparentes.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib block` e/ou `texture`).
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test --lib` verde no módulo (o bin pode quebrar até a T4 — esperado).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T1 em `inventory.rs`/`save.rs` e T3 em `crafting.rs` rodam agora. Edite **somente** `block.rs` + `texture.rs`. Não toque em `lib.rs`, `Cargo.toml` nem nos demais módulos. Atenção: `resourcepack.rs` deriva as needed-keys de `TILE_PATHS` — nenhuma edição nele é necessária (os paths novos de item/bancada entram automaticamente).
