### Task 2: Sprint confiável + agachar (player.rs + fiação no main.rs)

**Files:** Modify `src/player.rs`, `src/main.rs` (só input/sneak/sprint).
**Produces:**
- `InputState` ganha `pub sneak: bool`.
- `Player` ganha `pub sneaking: bool` e `pub fn current_height(&self) -> f32` (1.5 se agachado, senão `height()` 1.8 — manter `height()` associado p/ compatibilidade); `eye_pos` = pés + 1.27 agachado / +1.62 em pé.
- Colisão usa a altura **atual** (todos os cálculos de AABB/olho/intersecção passam por `current_height()`).
- Agachado (só quando **não** voando): velocidade horizontal 1.31 m/s (sem sprint); proteção de borda — se, agachado **e no chão**, o movimento horizontal deixaria a célula sob os pés destino sem bloco sólido (`get_block(dest_x, feet_y-1, dest_z)` não sólido **e** a célula de destino nos pés não é sólida de chão), o eixo é cancelado (não cruza a quina).
- Helper puro no bin: `fn sprint_double_tap(last_press: Option<std::time::Instant>, now: std::time::Instant, w_held: bool) -> bool` (ativo se `w_held` e último press de W há ≤ 350 ms) — ou equivalente testável com durações explícitas; `input.sprint` efetivo = (Ctrl esq **ou** dir segurado **ou** double-tap ativo) && forward && !back && !flying, gated por fome na sobrevivência como hoje. Investigar no relatório por que o sprint anterior podia falhar na prática (roteamento de foco/tecla/janela de 300 ms) e o que mudou.
- Voando: Shift continua descida; sneak não se aplica voando.

- [ ] **Step 1: Testes que falham** — andar agachado 1s ≈ 1.31 (±0.2) e `current_height() == 1.5`, `eye_pos().y == pos.y + 1.27`; proteção de borda: agachado na beirada não cai ao andar pra fora, em pé cai; sprint helper: press em t0 + re-press em t0+300ms com W segurado ⇒ ativo; t0+400ms ⇒ inativo; soltar W ⇒ inativo.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib player` + suíte completa verdes.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

**Despacho adiado de propósito**: esta tarefa mexe no `main.rs`, que a T4 da v0.8 está integrando agora. Só despachar **depois** que a T4 da v0.8 fechar (branch limpa no main).
