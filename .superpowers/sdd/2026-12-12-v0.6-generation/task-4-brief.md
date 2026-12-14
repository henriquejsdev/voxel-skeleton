### Task 4: Integração mínima (main.rs/menu.rs/save.rs só onde o compilador exigir)

**Files:**
- Modify: `src/main.rs`, `src/menu.rs`, `src/resourcepack.rs` (só os asserts de dimensão do atlas nos testes)
- Test: suítes existentes

**Interfaces:**
- Consumes: T1 (blocos 13–24, atlas 48), T2 (itens/drops novos), T3 (geração nova).
- Produces (comportamento):
  - Binário compila com os blocos novos: completar matches exaustivos sobre `Block` em main/menu do jeito mais simples consistente com o código atual (ícones via `icon_tile`; nada de comportamento novo).
  - Conversão de save: `inventory_from_saved` aceita os nomes canônicos dos itens/blocos novos (via `Item::from_canonical_name` como fonte única, filtrando `Block(Air)` como na v0.5); `current_meta` grava pelo caminho inverso existente.
  - Os 2 asserts stale de `resourcepack.rs` passam a esperar `(256, 48)` e o comprimento de buffer correspondente (`256 * 48 * 4`) — só expectativas de teste, nenhum comportamento muda.
  - Nenhum outro comportamento muda ( título/gameplay/survival/crafting da v0.5 intactos; kit inicial idêntico).

- [ ] **Step 1:** Corrigir os erros de compilação por exaustividade e os 2 asserts do atlas.
- [ ] **Step 2:** `cargo test` (jogo inteiro) + `cargo build` verdes.
- [ ] **Step 3:** Smoke curto: boot no título com `VOXEL_WORLDS_DIR` em temp (6s, kill limpo, zero arquivos persistidos pelo efêmero) e entrada direta via `VOXEL_WORLD` num mundo temp novo (screenshot em jogo, kill limpo); `saves/` real intocado.

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test
cargo build
```

Escopo fechado: se um erro de compilação exigir decisão além de exaustividade/asserts (ex.: assinatura pública dos módulos T1–T3), **não** redesenhe — reporte `NEEDS_CONTEXT` com o erro exato.
