### Task 1: Meta modo/dificuldade + Survival por dificuldade

**Files:**
- Modify: `src/save.rs`, `src/survival.rs`
- Test: `#[cfg(test)]` nos mesmos arquivos

**Interfaces:**
- Consumes: formato atual da v0.2 (metas existentes devem continuar legíveis via serde defaults).
- Produces:
  - `save.rs`: `pub enum GameMode { Survival, Creative }` (serde rename_all lowercase, `Default = Survival`, derives usuais);
    `WorldMeta` ganha `game_mode: GameMode` (serde default), `difficulty: String` (serde default `"normal"`), `allow_cheats: bool` (serde default false). Valores de difficulty são as strings canônicas `peaceful|easy|normal|hard` (validação/conversão é do main — aqui é só transporte).
    `WorldSummary` ganha `game_mode: String` (de `meta.game_mode` via match p/ `"survival"`/`"creative"`), `difficulty: String` (do meta), `allow_cheats: bool` (do meta).
  - `survival.rs`: `pub enum Difficulty { Peaceful, Easy, Normal, Hard }` (serde rename_all lowercase, `Default = Normal`, `Copy/Clone/Debug/PartialEq/Eq`) com `starve_floor(&self) -> f32` (Peaceful 20.0, Easy 10.0, Normal 1.0, Hard 0.0);
    campo `pub difficulty: Difficulty` no `Survival` (default Normal em `new()` e no `Default` manual);
    `pub fn set_difficulty(&mut self, d: Difficulty)` (se Pacífica: `food = 20`, `saturation = 20.0`);
    `tick()`: ramo Pacífica **primeiro** — `food = 20`, `saturation = 20.0`, `health = min(20.0, health + 4.0*dt)`, timers zerados, retornar sem exaustão/regen normal/starvation;
    starvation usa `starve_floor()` no lugar do piso 1.0 fixo (com piso 0.0 no Hard a fome mata: `health = max(floor, health-1)` a cada 4s, podendo chegar a 0 ⇒ morto).

- [ ] **Step 1: Testes que falham** — parse de meta antiga sem os campos novos ⇒ defaults (Survival/normal/false); roundtrip com Creative/hard/cheats=true preservando os três; `WorldSummary` expõe modo/dificuldade/cheats do meta; starvation: Easy para em 10 HP (nunca abaixo em ticks longos), Hard cai a 0 e `is_dead()`, Normal para em 1; Pacífica: `tick(10.0)` com health 5/food 0 ⇒ health 20 (cap), food 20, saturation 20, exhaustion sem subir; `set_difficulty(Peaceful)` ⇒ food/saturation 20 na hora; `set_difficulty(Normal)` volta ao comportamento (starvation com piso 1).
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib save survival`).
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test --lib` completo verde.

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib
```

Paralelismo: outro agente reescreve `menu.rs` agora (T2) contra os nomes de campo acima. Edite **somente** `save.rs` + `survival.rs`. Não toque em `lib.rs` (módulos já declarados), `main.rs`, `Cargo.toml` (serde já é dependência).
