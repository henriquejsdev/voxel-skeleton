### Task 3: Receitas e matcher de crafting (crafting.rs puro)

**Files:**
- Create: `src/crafting.rs`; Modify: `src/lib.rs` (1 linha `pub mod crafting;` — reler antes de editar; é a única tarefa do lote que toca o `lib.rs`)
- Test: `#[cfg(test)]` em `crafting.rs`

**Interfaces:**
- Consumes (T1, em paralelo — programe contra estas assinaturas exatas; se `inventory.rs` ainda estiver no modelo antigo na sua primeira compilação, aguarde ~30–60s e rode de novo, repetindo até ~10 min, sem mudar o contrato):
  - `crate::inventory::{Item, ItemStack, Inventory}` com `Item::{Block(Block), Stick, WoodenPickaxe, StonePickaxe, WoodenAxe, StoneAxe, Apple}`, `ItemStack { item: Item, count: u8, durability: Option<u16> }`, `ItemStack::new(item, count)`.
  - `crate::block::Block` (incl. `Block::Planks`, `Block::Log`, `Block::Cobblestone`, `Block::CraftingTable` da T2).
- Produces:
  - `pub fn match_recipe(grid: &[Option<ItemStack>], width: usize) -> Option<ItemStack>` — grade row-major `width×width` (2 ou 3); célula ocupada = `Some(stack)` com `count >= 1` (ferramenta como ingrediente nunca casa: nenhum padrão a usa).
  - `pub fn consume_recipe(grid: &mut [Option<ItemStack>], width: usize) -> Option<ItemStack>` — se casa: decrementa 1 de cada célula consumida pelo padrão (limpa ao zerar) e devolve a pilha de resultado (ferramentas com `durability = max_durability()`); se não casa, `None` **sem mutar** nada.
  - Regras (trim das bordas vazias da grade de entrada antes de comparar; padrões shaped também aceitos espelhados horizontalmente):
    - shapeless: exatamente 1 célula ocupada com `Item::Block(Block::Log)` (count ≥ 1) → `ItemStack::new(Block(Block::Planks), 4)`.
    - shaped Graveto: padrão `["P","P"]` → 4× `Stick`.
    - shaped Bancada: `["PP","PP"]` → 1× `Block(CraftingTable)`.
    - Picareta de Madeira: `["PPP","_S_","_S_"]` → 1× `WoodenPickaxe`; de Pedra: `["CCC","_S_","_S_"]` → 1× `StonePickaxe`.
    - Machado de Madeira: `["PP","PS","_S"]` → 1× `WoodenAxe`; de Pedra: `["CC","CS","_S"]` → 1× `StoneAxe`.
    - Legenda: `P` = `Item::Block(Block::Planks)`, `C` = `Item::Block(Block::Cobblestone)`, `S` = `Item::Stick`, `_` = vazio. O casamento usa só `item` + `count >= 1` (durabilidade de ingrediente é ignorada — ingredientes nunca são ferramentas nestas receitas).
    - Precedência: tente shapeless primeiro; depois shaped (com trim, as formas de 1 célula do shapeless não colidem com shaped de 2+ células).

- [ ] **Step 1: Testes que falham** — grade 2×2: tábuas (1 tronco) → 4 tábuas; graveto vertical nas colunas 1 e 2; bancada 2×2; picareta de madeira 3×3 fora da exibição 2×2 (não cabe ⇒ `None` na 2×2); picareta de pedra 3×3; machados madeira/pedra e versão **espelhada** do machado aceita; negativos: graveto horizontal, picareta com pedregulho no lugar do graveto, tronco ×2 no shapeless, grade vazia, ingrediente com count 0 tratado como vazio (slot `Some` com count 0 não casa — monte o stack manualmente via campos públicos); `consume_recipe`: decrementa só as células do padrão (slot com count 3 do ingrediente vira 2; slots fora do padrão intactos; resultado de ferramenta com count 1 e durabilidade cheia 59/131).
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib crafting`).
- [ ] **Step 3:** Implementar `crafting.rs` (matcher puro: normalizar/limpar bordas, comparar com padrões — sem I/O, sem estado).
- [ ] **Step 4:** `cargo test --lib crafting` verde.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: T1 (`inventory.rs`/`save.rs`) e T2 (`block.rs`/`texture.rs`) rodam agora. Edite **somente** `crafting.rs` + a sua linha no `lib.rs`. Não toque nos demais arquivos.
