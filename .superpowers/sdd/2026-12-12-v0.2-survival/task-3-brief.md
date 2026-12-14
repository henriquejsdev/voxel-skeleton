### Task 3: Modelo de inventário (módulo puro)

**Files:**
- Create: `src/inventory.rs`; Modify: `src/lib.rs` (`pub mod inventory;` — edição pontual de 1 linha, reler antes)
- Test: `#[cfg(test)]` em `inventory.rs`

**Interfaces:**
- Consumes: `Block` (existente).
- Produces (tudo `pub`):
  - `MAX_STACK: u8 = 64`, `HOTBAR_SLOTS: usize = 9`, `INV_SLOTS: usize = 36`.
  - `ItemStack { block: Block, count: u8 }` (invariante: count ≥ 1 quando presente).
  - `Inventory { slots: [Option<ItemStack>; 36], selected: usize }` (`new()` vazio selected 0; `Default` = `new()`):
    - `add_block(&mut self, block: Block, count: u32) -> u32` — retorno = sobra não acomodada. Ordem: completar pilhas existentes do mesmo bloco até 64, depois slots vazios (cada um pilha nova até 64). `count = 0` ⇒ retorna 0 sem mudar nada.
    - `count_of(&self, block: Block) -> u32`
    - `selected_stack(&self) -> Option<ItemStack>` (cópia)
    - `take_selected(&mut self) -> Option<Block>` (decrementa 1 do slot `selected`; ao zerar vira `None`; slot vazio ⇒ `None`)
    - `set_selected(&mut self, idx: usize)` (ignora `idx >= 9`)
    - `swap_slots(&mut self, a: usize, b: usize)` (qualquer índice >= 36 ⇒ ignora)
    - `to_saved(&self) -> Vec<Option<(Block, u8)>>` (36 itens; `save.rs` converte p/ nomes canônicos)
    - `from_saved(v: &[Option<(Block, u8)>]) -> Inventory` (padding com `None`/trunta em 36; counts 0 ⇒ slot vazio)

- [ ] **Step 1: Testes que falham** — add 70 de Dirt em mochila vazia ⇒ slots [64, 6] e sobra 0; add sobre pilha parcial (10) com +60 ⇒ completa 64 e abre novo slot com 6; mochila cheia (36×64 de um bloco) + add 1 ⇒ sobra 1 e nada muda; `take_selected` decrementa, esvazia ao zerar, retorna o bloco; `take_selected` em slot vazio ⇒ `None`; colocar consome só da hotbar selecionada; `swap_slots` troca grade↔hotbar e ignora 36/999; `set_selected(9)` mantém a seleção; `count_of` soma todas as pilhas; roundtrip `to_saved`/`from_saved` preserva pilhas e ignora count 0.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib inventory`).
- [ ] **Step 3:** Implementar. **Step 4:** Confirmar PASS.

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib inventory
```

Paralelismo: edite só `inventory.rs` + a sua linha no `lib.rs`. Não toque nos demais módulos nem no `Cargo.toml`.
