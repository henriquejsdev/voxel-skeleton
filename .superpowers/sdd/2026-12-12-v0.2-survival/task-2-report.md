# Task 2 — Estatísticas de sobrevivência (`src/survival.rs`)

## Resumo

Módulo puro `survival` implementado conforme o brief (valores Java/Minecraft):

- `Survival { health, food, saturation, exhaustion, regen_timer, starve_timer }` (todos `pub`), `new()` = health 20, food 20, saturation 5.0, exhaustion 0, timers 0; `Default` delega para `new()`.
- `can_sprint()` = `food > 6`; `is_dead()` = `health <= 0.0`.
- `add_exhaustion(amount)`: acumula; a cada 4.0 drena 1 de saturação (se > 0) senão 1 de fome (piso 0); ao final `saturation = min(saturation, food)`.
- `damage(amount) -> bool`: se `amount > 0`, `health = max(0, health-amount)` e `add_exhaustion(0.1)`; retorna `is_dead()`.
- `tick(dt)`: morto ⇒ nada. Regen rápido (`food == 20 && saturation > 0`): a cada 0.5s cura `min(1.0, saturation/1.5)` (teto 20) e desconta 1.5 de saturação (ou zera o resto). Regen lento (`food >= 18`): a cada 4s cura 1 (teto 20) e `add_exhaustion(6.0)`. Condição caiu ⇒ `regen_timer = 0`. Starvation (`food == 0`): a cada 4s `health = max(1.0, health-1.0)`; timer próprio, zerado com `food > 0`.
- `fall_damage_for(distance)` = `floor(max(0.0, distance - 3.0))`.

## TDD evidence

Ambiente (PowerShell, em cada comando):
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"` a partir de `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`.

1. **RED** — criado `survival.rs` com os 14 testes do brief e stubs `todo!()`, adicionada a linha no `lib.rs`; comando `cargo test --lib survival` falhou na compilação, **mas por arquivos irmãos mid-write** (`src/save.rs`/`src/world.rs` de outro agente: 66 erros E0422/E0425/E0599, nenhum em `survival.rs` — apenas warnings de variáveis não usadas nos stubs). Ou seja, o RED dos testes de survival ficou mascarado pela escrita paralela; os stubs `todo!()` falhariam se compilassem isolados.
2. **Implementação** — substituídos os stubs pela lógica acima.
3. **GREEN** — após aguardar ~30s (irmãos) e rerodar `cargo test --lib survival`: **15 passed; 0 failed** (14 testes `survival::tests::*` + `block::tests::block_is_survival_breakable`, que casa com o filtro "survival").

## Arquivos alterados

- `src/survival.rs` (novo): implementação + `#[cfg(test)]` com 14 testes cobrindo todos os cenários do Step 1 do brief, mais extras: resto pequeno de saturação na regen rápida, piso 0 de fome, reset do timer de starvation ao comer, `tick` morto, `damage(1)` ⇒ exaustão 0.1.
- `src/lib.rs`: 1 linha inserida, `pub mod survival;` (relido imediatamente antes; agentes paralelos inseriram `pub mod inventory;`/`pub mod save;` sem conflito).

Nenhum outro arquivo tocado (sem git, conforme instrução).

## Self-review vs números do brief

- `add_exhaustion(0.1*40)` ⇒ saturação 5→4, fome 20 ✓ (teste usa tolerância 1e-4 para o resíduo float de `0.1f32*40`).
- Drenar saturação a 0 (`add_exhaustion(20.0)`) + `4.0` ⇒ fome 19 ✓.
- Saturação clampada à fome ao final de `add_exhaustion` (inclusive com `amount = 0`) ✓; fome nunca abaixo de 0 ✓.
- `can_sprint`: food 6 ⇒ false, 7 ⇒ true ✓.
- Regen rápido: `tick(0.5)` com fome 20/sat 5 ⇒ +1 HP, sat −1.5 (3.5) ✓; sat 0.9 ⇒ cura 0.6 e zera ✓.
- Regen lento: fome 18/sat 0 ⇒ sem cura em 2s, cura 1 aos 4s, exaustão 2.0 residual e fome 17 (6.0 drena 1 sem saturação) ✓; fome 17 ⇒ nada em 10s ✓.
- Starvation: −1 a cada 4s até piso 1, nunca morre por fome ✓.
- `fall_damage_for`: 3.0⇒0, 4.9⇒1, 23⇒20 ✓.
- `damage(25)` ⇒ morto/`true`; `damage(0)` ⇒ `false`, sem exaustão ✓.

## Concerns

- **RED mascarado**: a primeira corrida falhou por erros de compilação dos arquivos irmãos (`save.rs`/`world.rs`) ainda incompletos, não pelos testes de survival; o GREEN final foi obtido após eles estabilizarem. Não foi possível isolar um RED limpo de `survival` sem tocar em arquivos alheios.
- **`tick` com vida cheia**: seguindo o brief literalmente (sem gate `health < 20`), regen rápido consome saturação mesmo a 20 HP (cura é limitada ao teto). Se o design quiser o gate do Java, é ajuste de 1 linha nas duas branches.
- **Timers em transições no meio de um `tick` grande**: quando a saturação zera no meio do loop rápido (ou a fome cai de 18 no lento), o restante do `dt` daquele tick é descartado (`regen_timer = 0`, conforme "se a condição cai, zera o timer"). Com dt típico de frame (≤0.5s) isso é irrelevante.
- **`add_exhaustion` com `amount <= 0`** é no-op quanto à exaustão (só aplica o clamp de saturação), defensivo — o brief só define quantidades positivas.
- Derives extras `Debug, Clone, PartialEq` no struct (inócuos, úteis em testes).

## Fix (controller ruling — reviewer Minor 1): no regen drain at full health

Diff summary (`src/survival.rs`, `tick()` only):

- Fast branch condition: `food == 20 && saturation > 0.0` → adicionado `&& health < 20.0`.
- Slow branch condition: `food >= 18` → adicionado `&& health < 20.0`.
- Fast loop: break condition `saturation <= 0.0` → `saturation <= 0.0 || health >= 20.0` (zera `regen_timer` e sai; a cura que atinge o teto paga seu dreno, sem drenos seguintes no mesmo tick).
- Slow loop: break condition `food < 18` → `food < 18 || health >= 20.0` (idem: sem nova `add_exhaustion(6.0)` depois do teto).

Novos testes (4):

- `no_regen_drain_at_full_health_fast`: 20 HP, food 20, sat 5, `tick(10.0)` ⇒ health/food/saturation/exhaustion/timers inalterados.
- `no_regen_drain_at_full_health_slow`: 20 HP, food 18, sat 0, `tick(10.0)` ⇒ tudo inalterado.
- `fast_regen_stops_draining_at_cap_mid_tick`: 19 HP, `tick(10.0)` ⇒ 20 HP, sat 3.5 (um dreno), timer 0.
- `slow_regen_stops_draining_at_cap_mid_tick`: 19 HP, food 19, sat 0, `tick(12.0)` ⇒ 20 HP, exhaustion 2.0, food 18, timer 0.

Test output (`cargo test --lib survival`, env prefix padrão, workdir project root):

```
running 19 tests
test block::tests::block_is_survival_breakable ... ok
test survival::tests::add_exhaustion_drains_food_after_saturation_empty ... ok
test survival::tests::add_exhaustion_drains_saturation_first ... ok
test survival::tests::can_sprint_threshold ... ok
test survival::tests::damage_rules ... ok
test survival::tests::fall_damage ... ok
test survival::tests::fast_regen ... ok
test survival::tests::fast_regen_small_saturation_remainder ... ok
test survival::tests::fast_regen_stops_draining_at_cap_mid_tick ... ok
test survival::tests::new_defaults ... ok
test survival::tests::no_regen_below_18_food ... ok
test survival::tests::no_regen_drain_at_full_health_fast ... ok
test survival::tests::no_regen_drain_at_full_health_slow ... ok
test survival::tests::saturation_clamped_to_food_and_food_floors_at_zero ... ok
test survival::tests::slow_regen ... ok
test survival::tests::slow_regen_stops_draining_at_cap_mid_tick ... ok
test survival::tests::starvation_drains_to_floor_one ... ok
test survival::tests::starvation_timer_resets_when_fed ... ok
test survival::tests::tick_when_dead_does_nothing ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 100 filtered out; finished in 0.00s
```

(18 testes `survival::tests::*` + 1 `block::tests::block_is_survival_breakable` que casa com o filtro. Os testes pré-existentes, que partem de <20 HP, seguem passando.)
