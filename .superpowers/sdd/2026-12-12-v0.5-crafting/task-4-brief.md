### Task 4: Integração no loop e na UI (quebra por ferramenta, drops, comer, bancada, cursor de inventário)

**Files:**
- Modify: `src/main.rs`, `src/menu.rs`
- Test: `#[cfg(test)]` em `main.rs` (helpers puros novos: comer maçã, roll da maçã)

**Interfaces:**
- Consumes: T1 (`Item`/`ItemStack`/`Inventory` novo modelo, `break_drops`, `tool_speed_for`, `damage_selected_tool`), T2 (`Block::CraftingTable`, atlas 256×32), T3 (`crafting::{match_recipe, consume_recipe}`).
- Produces (comportamento):
  - **Migração do bin:** todos os call sites do modelo antigo de inventário (`add_block`, `take_selected` antigo, `ItemStack{block,count}`) passam ao novo (`add_item`, `icon_tile`, durabilidade). O HUD usa `item.icon_tile()` dos slots 0..9 (helper `hud_tiles` existente passa a devolver `icon_tile` em vez de só `Block::tile`).
  - **Save/load:** `inventory_from_saved` converte nomes via `Item::from_canonical_name`, **filtrando `Item::Block(Block::Air)` para slot vazio** (save editado à mão com `minecraft:air` não materializa pilha fantasma); `current_meta` grava nome canônico do item + durabilidade via `to_saved`.
  - **Quebra (sobrevivência):** ticks efetivos = `ceil(dureza × divisor / velocidade)` segundos = ticks/20, onde divisor = 30 se a ferramenta segurada é correta p/ o bloco (`is_correct_tool_for`) **ou** o bloco não exige ferramenta (todos exceto Stone/Cobblestone p/ divisor; machado em madeira também é divisor 30 com velocidade da ferramenta), senão 100. Velocidade = `tool_speed_for` do item selecionado (1 se não-ferramenta/vazio). Progresso/rachaduras como hoje, com o tempo efetivo. Ao completar: `break_drops(block, selected_item)` → `add_item` cada drop (sobra loga), `damage_selected_tool()` uma vez, exaustão de mineração como hoje; **Folhas**: roll determinístico 0,5% (campo `rng_state: u64` no App semeado por tempo^pid, helper puro testável) ⇒ +1 Maçã. Criativo: instantâneo, sem drops/durabilidade/exaustão (como hoje).
  - **Colocar:** sobrevivência só com pilha selecionada `Item::Block(b)` colocável (não Air/Water): confere guardas → `decrement_selected` → coloca. Ferramenta selecionada ⇒ nada (não consome a ferramenta). Criativo: pilha selecionada sem consumir; slot vazio ⇒ paleta `HOTBAR[selected]` como na v0.2.
  - **Bancada:** RMB (press) mirando `CraftingTable` abre o Inventário em modo bancada (flag `crafting_table: bool` no `MenuUiState`; App guarda `crafting_open: bool`) **em vez de** colocar bloco. Fechar a tela (Esc/E) limpa a flag e devolve o cursor (abaixo).
  - **Inventário com cursor de pilha (menu.rs + main):** o App guarda `cursor_stack: Option<ItemStack>` e `craft_grid: [Option<ItemStack>; 9]`.
    Ações novas do menu (substituem o clique-troca da v0.2 onde conflitar): cliques em slots da mochila/hotbar e das células de crafting devolvem ações tipadas com botão (esquerdo/direito) e índice — defina-as no `menu.rs` e ligue-as no main com esta semântica:
    - clique esquerdo num slot/célula: cursor vazio+ocupado ⇒ pega a pilha inteira; cursor cheio ⇒ troca (célula/slot recebe o cursor, cursor recebe o que estava lá); hotbar com cursor vazio ⇒ seleciona o slot (comportamento atual preservado).
    - clique direito: cursor vazio+ocupado ⇒ pega 1; cursor cheio+slot vazio ⇒ coloca 1; cursor cheio+pilha do mesmo item ⇒ completa até 64 com o cursor.
    - resultado do crafting: mostra `match_recipe` da grade ativa (2×2 sem bancada, 3×3 com bancada); clique esquerdo no resultado ⇒ `consume_recipe` + `add_item` do resultado (ferramenta vai p/ slot vazio com durabilidade cheia).
    - tecla 1–9 com cursor vazio e mouse sobre slot do inventário: troca-mover como na v0.2 (`InventoryHotkey` existente).
    - Ao fechar o inventário (Esc/E/morte/troca de mundo): o cursor volta pro inventário via `add_item`; se sobrar (inventário cheio), o cursor **permanece** no App e reaparece na próxima abertura (nunca some).
    - O cursor é desenhado pelo menu seguindo o ponteiro (`MenuUiState` ganha `cursor: Option<&ItemStack>` p/ renderizar ícone+contagem).
  - **Comer maçã:** RMB **segurado** com `Item::Apple` selecionado em sobrevivência e `food < 20`: acumula progresso (1,6 s); soltar o botão, trocar de slot ou abrir tela cancela; ao completar: consome 1 maçã do slot (`decrement_selected`), `food = min(20, food+4)`, `saturation = min(food as f32, saturation + 2.4)` (helper puro `try_eat` testável: devolve false sem consumir quando fome cheia ou sem maçã). Enquanto come, segurar RMB não coloca bloco nem quebra (prioridade ao comer quando a selecionada é maçã).
  - **Kit inicial:** mundo novo continua nascendo com Tábuas×16 no slot 0 (agora via `add_item(Block(Planks), 16)`).

- [ ] **Step 1:** Migrar call sites do inventário/HUD/save-load p/ o novo modelo (binário compila).
- [ ] **Step 2:** Quebra por ferramenta (tempos/drops/durabilidade/maçã) + colocar consumindo + comer.
- [ ] **Step 3:** Bancada + cursor de pilha + grades 2×2/3×3 com resultado no menu.
- [ ] **Step 4:** `cargo test` + `cargo build` verdes; smoke curto (boot no título com `VOXEL_WORLDS_DIR` temp, zero arquivos persistidos pelo efêmero, kill limpo).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Escopo: só `main.rs` + `menu.rs`. Não altere assinaturas dos módulos T1–T3.
