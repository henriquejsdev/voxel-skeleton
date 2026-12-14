### Task 4: Dureza e tempo de quebra à mão (block.rs)

**Files:**
- Modify: `src/block.rs` (somente acréscimos: métodos novos no `impl Block` + testes)
- Test: `#[cfg(test)]` em `block.rs`

**Interfaces:**
- Consumes: nada novo (registry existente intacto — não renomeie/remove nada).
- Produces (métodos novos em `Block`, `pub`):
  - `hardness(self) -> f32`: Grass 0.5, Dirt 0.5, Sand 0.5, Stone 1.5, Cobblestone 2.0, Planks 2.0, Log 2.0, Leaves 0.2, Glass 0.3, Bedrock −1.0, Air 0.0, Water 0.0.
  - `break_ticks_hand(self) -> Option<u32>`: `None` para Air/Water/Bedrock; senão `ceil(hardness × 30.0) as u32` (fórmula à mão da v0.2, documentada na spec do plano).
  - `break_seconds_hand(self) -> Option<f32>`: `break_ticks_hand()/20.0`.
  - `is_survival_breakable(self) -> bool`: `break_ticks_hand().is_some()`.

- [ ] **Step 1: Testes que falham** — tabela completa de ticks/segundos: Dirt 15 (0.75s), Grass 15, Sand 15, Stone 45 (2.25s), Cobblestone 60 (3.0s), Planks 60, Log 60, Leaves 6 (0.3s), Glass 9 (0.45s); Bedrock/Air/Water ⇒ `break_ticks_hand() == None`, `break_seconds_hand() == None`, `is_survival_breakable() == false`; `hardness()` confere nos 12 blocos.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib block`).
- [ ] **Step 3:** Implementar as 3 funções (match exaustivo, sem mudar comportamento existente).
- [ ] **Step 4:** `cargo test --lib` completo verde (inclui os testes anteriores do registry).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib block
```

Paralelismo: edite **somente** `src/block.rs`. Não toque em `lib.rs`, `Cargo.toml` nem nos demais módulos (três agentes paralelos estão em `save.rs`/`survival.rs`/`inventory.rs`).
