### Task 2: Estatísticas de sobrevivência (módulo puro)

**Files:**
- Create: `src/survival.rs`; Modify: `src/lib.rs` (`pub mod survival;` — edição pontual de 1 linha, reler antes)
- Test: `#[cfg(test)]` em `survival.rs`

**Interfaces:**
- Produces (tudo `pub`):
  - `Survival { health: f32, food: i32, saturation: f32, exhaustion: f32, regen_timer: f32, starve_timer: f32 }` com `new()` (health 20, food 20, saturation 5.0, exhaustion 0) e `Default` = `new()`.
  - `can_sprint(&self) -> bool` (`food > 6`), `is_dead(&self) -> bool` (`health <= 0.0`).
  - `add_exhaustion(&mut self, amount: f32)`: acumula; enquanto `exhaustion >= 4.0`: `exhaustion -= 4.0`; se `saturation > 0` ⇒ `saturation = max(0.0, saturation-1.0)`, senão `food = max(0, food-1)`. Ao final, `saturation = min(saturation, food as f32)` (saturação nunca passa da fome).
  - `damage(&mut self, amount: f32) -> bool`: se `amount > 0`: `health = max(0.0, health-amount)` e `add_exhaustion(0.1)`; retorna `is_dead()`.
  - `tick(&mut self, dt: f32)`: se morto, nada. Regen rápido (Java): se `food == 20 && saturation > 0.0`: acumulador += dt; a cada 0.5s: cura `min(1.0, saturation/1.5)` e desconta a saturação correspondente (`-1.5` ou zera o resto); senão se `food >= 18`: a cada 4s cura 1 (teto 20) e chama `add_exhaustion(6.0)`; se a condição cai, zera o timer. Starvation: se `food == 0`: a cada 4s, `health = max(1.0, health-1.0)` (piso Normal) — timer próprio, zera quando `food > 0`.
  - `pub fn fall_damage_for(distance: f32) -> f32` = `floor(max(0.0, distance - 3.0))`.

- [ ] **Step 1: Testes que falham** — `add_exhaustion(0.1*40)` ⇒ saturação 5→4 e fome 20 intacta; drenar saturação a 0 e mais 4.0 ⇒ fome 19; saturação clampada à fome cai junto; `can_sprint`: food 6 ⇒ false, 7 ⇒ true; regen rápido: tick(0.5) com fome20/sat5 ⇒ health+1 e sat−1.5; regen lento: fome18/sat0 ⇒ sem cura antes de 4s, cura 1 aos 4s e exaustão sobe (fome pode cair junto); fome17 ⇒ nada cura em 10s; starvation: fome0 ⇒ −1 a cada 4s até piso 1 (nunca 0/morte por fome); `fall_damage_for`: 3.0⇒0, 4.9⇒1, 23⇒20; `damage(25)` ⇒ morto true, `damage(0)` ⇒ false e sem exaustão.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib survival`).
- [ ] **Step 3:** Implementar. **Step 4:** Confirmar PASS.

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib survival
```

Paralelismo: edite só `survival.rs` + a sua linha no `lib.rs`. Não toque em `world.rs`/`block.rs`/`player.rs`/`render.rs`/`main.rs`/`Cargo.toml`.
