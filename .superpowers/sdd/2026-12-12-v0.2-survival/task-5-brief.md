### Task 5: Jogador — sprint e eventos de movimento

**Files:**
- Modify: `src/player.rs`
- Test: `#[cfg(test)]` em `player.rs` (adaptar chamadas existentes ao novo retorno com `let _ =`)

**Interfaces:**
- Consumes: `World`/`Block` como hoje. Não conhece survival/inventário (o gate de fome é do `main.rs` via `input.sprint`).
- Produces (tudo `pub`):
  - `InputState` ganha `pub sprint: bool` (continua `Default` tudo false).
  - `Player` ganha `pub sprinting: bool` + campos privados de queda (pico de altura no ar).
  - `pub struct PlayerEvents { pub sprinted_distance: f32, pub swam_distance: f32, pub jumped: bool, pub sprint_jumped: bool, pub landed_fall_distance: f32 }` (`Default`).
  - `update(&mut self, world: &World, input: &InputState, dt: f32) -> PlayerEvents`:
    - Sprint efetivo = `input.sprint && input.forward && !input.back && !self.flying`; velocidade horizontal 5.61 se sprint efetivo, senão 4.3 (voo continua 10).
    - `self.sprinting` = sprint efetivo deste frame, **exceto** que colisão horizontal (eixos x/z clampados pelo `move_axis`) ao se mover para frente encerra o sprint (`sprinting = false`).
    - Eventos medidos do deslocamento real (pós-colisão): `sprinted_distance` = distância horizontal percorrida enquanto sprintando; `swam_distance` = deslocamento 3D enquanto com água na célula dos pés; `jumped`/`sprint_jumped` = impulso de pulo aplicado neste frame (`sprint_jumped` se sprint efetivo).
    - Queda: pico de altura (`peak_y`) atualizado enquanto no ar (não-voando, sem água nos pés); água nos pés ou voo reseta o pico para o Y atual. Ao pousar (colisão Y para baixo saindo do ar): `landed_fall_distance = peak_y - pos.y` (se > 0) e pico reseta. Pular não zera o pico até pousar.
  - Física existente (gravidade/pulo/voo/nado/colisão AABB eixo-separado) intacta além disso.

- [ ] **Step 1: Testes que falham** (mundo sintético como nos testes atuais do player) — sprintando reto por 1s em chão plano ⇒ deslocamento ≈ 5.61 (±0.3) e `sprinted_distance` ≈ mesmo valor; `sprint=true` sem `forward` (só strafe) ⇒ velocidade de andar (4.3) e `sprinting=false`; sprint contra parede ⇒ `sprinting=false` após a colisão e distância ~0 depois; cair de ~8 blocos ⇒ `landed_fall_distance` ∈ [7.0, 9.0] no pouso; cair na água ⇒ evento 0; ativar voo no meio da queda ⇒ pico zerado (pousar depois não emite a queda antiga); pulo normal ⇒ `jumped`, pulo sprintando ⇒ `sprint_jumped`.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib player`).
- [ ] **Step 3:** Implementar em `player.rs`.
- [ ] **Step 4:** `cargo test --lib` completo verde (assinatura nova só afeta o main, que a T7 adapta — se o binário quebrar por isso, ajuste mínimo de compilação no `main.rs` é permitido **só** para o retorno novo (`let _ =`), sem implementar a T7).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib player
```

Paralelismo: outro agente em `render.rs` (T6). Edite **somente** `player.rs` (e o ajuste mínimo de compilação no `main.rs` do Step 4, se necessário).
