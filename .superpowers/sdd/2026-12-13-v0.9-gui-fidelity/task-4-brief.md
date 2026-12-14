### Task 4: Água com colormap de bioma (world.rs + texture.rs)

**Files:** Modify `src/world.rs` (`Biome::water_color`), `src/texture.rs` (multiplicar tile 10 no ramo pack do `compose_atlas`).
**Contexto:** no Java a textura `water_still` é multiplicada pela `water_color` do bioma; hoje o ramo pack cola a textura crua (clara/desbotada) e o procedural já é o resultado final azul. Fonte dos números: `.superpowers/sdd/2026-12-12-v0.6-research/jar-worldgen-report.md` linha 133 — nos 10 biomas amostrados da 1.21.11, `water_color = #3f76e4` idêntica. Nossos 7 biomas (Ocean, Desert, SnowyPlains, Taiga, Jungle, Forest, Plains) estão todos entre os amostrados → tint constante é fiel ao jar; se um dia entrar bioma com outra cor (ex.: pântano), o tint por vértice vira tarefa própria.

**Produces:**
- `world.rs`: `impl Biome { pub fn water_color(&self) -> [u8; 3] }` retornando `[0x3F, 0x76, 0xE4]` para todas as variantes atuais, com doc citando a fonte (jar-worldgen-report §3). Teste pinando as 7 variantes.
- `texture.rs`: no `compose_atlas`, ramo pack, tile 10 multiplicado por `crate::world::Biome::Plains.water_color()` via `tint_px` existente (alpha preservado como hoje); tile procedural 10 **inalterado** (já é o produto final). Nenhum outro tile muda.

- [ ] **Step 1: Testes que falham** — `water_color` das 7 variantes == [63,118,228]; compose com textura de água sintética cinza (200,200,200,180) no pack → pixel do tile 10 == RGB multiplicado por canal com a fórmula de `tint_channel` existente e alpha 180 (ou o alpha que o ramo pack já produz hoje — leia o código e fixe o comportamento atual de alpha, mudando só o RGB).
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib` verde nos módulos.

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

Paralelismo: T1 da v0.9 está em `menu.rs`/`main.rs` agora — você edita **somente** `world.rs` + `texture.rs`. Não toque nos demais.
