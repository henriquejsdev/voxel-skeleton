### Task 1: Item geral + pilhas com durabilidade (inventory.rs + SavedStack)

**Files:**
- Modify: `src/inventory.rs`, `src/save.rs` (só o campo `durability` do `SavedStack`)
- Test: `#[cfg(test)]` nos mesmos

**Interfaces (do plano da v0.5, verbatim):**
- `pub enum Item { Block(Block), Stick, WoodenPickaxe, StonePickaxe, WoodenAxe, StoneAxe, Apple }` (`Copy/Clone/Debug/PartialEq/Eq`):
  - `canonical_name(&self) -> &'static str` (`Block(b)` ⇒ `b.canonical_name()`; `Stick` ⇒ `"minecraft:stick"`, `WoodenPickaxe` ⇒ `"minecraft:wooden_pickaxe"`, `StonePickaxe` ⇒ `"minecraft:stone_pickaxe"`, `WoodenAxe` ⇒ `"minecraft:wooden_axe"`, `StoneAxe` ⇒ `"minecraft:stone_axe"`, `Apple` ⇒ `"minecraft:apple"`)
  - `from_canonical_name(name: &str) -> Option<Item>` (todos os `Block::canonical_name()` — incl. `minecraft:crafting_table`, id 12 da T2 — viram `Item::Block`; os seis itens acima)
  - `icon_tile(&self) -> u16` (`Block(b)` ⇒ `b.tile(Face::North)`; Stick 13, WoodenPickaxe 14, StonePickaxe 15, WoodenAxe 19, StoneAxe 20, Apple 21)
  - `max_durability(&self) -> Option<u16>` (Wooden* 59, Stone* 131, resto `None`)
  - `is_tool(&self) -> bool` (as 4 ferramentas)
  - `tool_speed_for(&self, block: Block) -> u32`: picaretas em Stone/Cobblestone ⇒ madeira 2 / pedra 4; machados em Log/Planks/CraftingTable ⇒ 2/4; qualquer outro caso 1.
  - `is_correct_tool_for(&self, block: Block) -> bool`: picareta+{Stone,Cobblestone}; machado+{Log,Planks,CraftingTable}; não-ferramenta ⇒ false.
- `pub fn break_drops(block: Block, held: Option<Item>) -> Vec<Item>` — ferramenta só conta se `held` for `Some(item)` com `is_correct_tool_for(block)` (qualquer outro item/holding = mão): Grass⇒[Block(Dirt)], Dirt⇒[Block(Dirt)], Sand⇒[Block(Sand)], Stone⇒ picareta? [Block(Cobblestone)] : [], Cobblestone⇒ idem, Log/Planks/CraftingTable⇒[Block(self)], Leaves⇒[] (maçã é da T4), Glass⇒[], Bedrock/Air/Water⇒[].
- `pub struct ItemStack { pub item: Item, pub count: u8, pub durability: Option<u16> }`:
  - `new(item, count)`: ferramenta ⇒ count forçado a 1 (se count==0, trate como 1) e `durability = max_durability()`; demais ⇒ durability None, count como dado.
  - `is_tool_stack(&self) -> bool`.
- `Inventory` (36 slots, selected 0–8) — **substitui** `add_block` por:
  - `add_item(&mut self, item: Item, count: u32) -> u32` (sobra; ordem: completar pilhas existentes (só não-ferramentas de mesmo item e sem durabilidade especial — pilhas com `durability: Some` nunca são alvo de empilhamento), depois slots vazios; ferramentas ocupam 1 slot cada com durabilidade cheia).
  - `count_of(&self, item: Item) -> u32`
  - `selected_stack(&self) -> Option<ItemStack>` (cópia)
  - `take_selected(&mut self) -> Option<ItemStack>` (pilha inteira selecionada; esvazia o slot)
  - `decrement_selected(&mut self) -> Option<Item>` (tira 1 p/ colocar: ferramenta sai inteira e esvazia; demais decrementam e esvaziam ao zerar; slot vazio ⇒ None)
  - `damage_selected_tool(&mut self) -> bool` (só se a selecionada for ferramenta: durabilidade −1; ao zerar remove a pilha e retorna true)
  - `set_selected` (ignora ≥9), `swap_slots` (bounds ⇒ ignora) — como hoje.
  - `to_saved(&self) -> Vec<Option<(Item, u8, Option<u16>)>>` (36 entradas)
  - `from_saved(v: &[Option<(Item, u8, Option<u16>)>]) -> Inventory` (padding/trunca em 36; count 0 ⇒ vazio; não-ferramenta count clamp 64; ferramenta count=1 e durability = clamp(valor,1..=máx) ou máx se `None`)
- `save.rs`: `SavedStack { block: String, count: u8, #[serde(default)] durability: Option<u16> }` (campo `block` continua o nome — agora do **item** canônico; saves antigos com nomes de bloco seguem válidos).

- [ ] **Step 1: Testes que falham** — canonical roundtrip dos 7 itens + todos os blocos; `icon_tile` Block usa face North e itens usam 13/14/15/19/20/21; tabelas de `tool_speed_for`/`is_correct_tool_for` (picareta madeira/pedra em Stone; machado em Log; picareta em Log = 1/false); `break_drops` tabela completa da spec (mão em Stone ⇒ [], picareta de madeira em Stone ⇒ [Cobblestone], Grama⇒[Dirt], Vidro⇒[], Folhas⇒[] com qualquer ferramenta); `add_item`: ferramenta não empilha (2 picaretas = 2 slots), bloco empilha até 64 antes de slot novo, sobra ao lotar; `take_selected`/`decrement_selected` (ferramenta sai inteira; bloco decrementa e some no zero); `damage_selected_tool`: durabilidade 59 ⇒ após 59 chamadas o slot limpa e a última retorna true; saved roundtrip com durabilidade + `from_saved` de save antigo (count de bloco, durability `None`).
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib inventory`).
- [ ] **Step 3:** Implementar (atualizar usos internos/testes existentes ao novo modelo neste módulo; call sites do `main.rs` são da T4 — o bin pode quebrar até lá, reporte isso).
- [ ] **Step 4:** `cargo test --lib` verde no módulo.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"` (workdir raiz do jogo).

Paralelismo: T2 em `block.rs`/`texture.rs` e T3 em `crafting.rs` (novo) rodam agora. Edite **somente** `inventory.rs` + `save.rs`. Não toque em `lib.rs` (módulos já declarados), `Cargo.toml`, `main.rs`, `menu.rs`, `block.rs`, `texture.rs`.
