### Task 6: Jogador — física, voo e regras de edição

**Files:**
- Create: `src/player.rs`
- Modify: `src/lib.rs` (acrescentar apenas `pub mod player;` — edição pontual, reler o arquivo antes)
- Test: `#[cfg(test)]` em `src/player.rs`

**Interfaces:**
- Consumes: `World/Block` (T1/T2).
- Produces (tudo `pub`):
  - `pub struct InputState { pub forward: bool, pub back: bool, pub left: bool, pub right: bool, pub jump: bool, pub down: bool }`
    (todos false no `Default` — derive `Default`).
  - `pub struct Player { pub pos: [f32; 3], pub vel: [f32; 3], pub yaw: f32, pub pitch: f32, pub on_ground: bool, pub flying: bool }`
    (`pos` = centro dos pés).
  - `Player::new(spawn: [f32; 3])`, `eye_pos(&self) -> [f32; 3]` (pos + 1.62),
    `look_dir(&self) -> [f32; 3]` com yaw/pitch em rad, yaw 0 = +Z:
    `[sin(yaw)*cos(pitch), sin(pitch), cos(yaw)*cos(pitch)]` (pitch > 0 = olhando para cima),
    `Player::half_width() -> f32` (= 0.3, função associada),
    `Player::height() -> f32` (= 1.8, função associada).
  - `update(&mut self, world: &World, input: &InputState, dt: f32)`:
    - Movimento horizontal relativo ao yaw: forward = `[sin(yaw), 0, cos(yaw)]`,
      right = `[-cos(yaw), 0, sin(yaw)]` (mesma base que a câmera da T7 deve usar);
      velocidade horizontal direta (sem aceleração): andar 4.3 m/s, voo 10 m/s.
    - Eixo-separado (x, depois z, depois y) contra blocos `is_solid` sobrepostos
      pela AABB do jogador (largura 0.6, altura 1.8 a partir dos pés); ao colidir,
      reposiciona na fronteira do bloco e zera a velocidade daquele eixo;
      colisão para baixo ⇒ `on_ground = true` (resetado a cada update antes do eixo y).
    - Gravidade 28 m/s² com velocidade terminal -40; pulo (velocidade 8.5) só com
      `on_ground`; voo (`flying`): sem gravidade, `jump` sobe e `down` desce a 10 m/s.
    - Água na célula dos pés: gravidade ×0.25 e `jump` nada para cima a 3 m/s
      (velocidade vertical = 3 enquanto `jump`, em vez de gravidade/pulo).
    - Clamp defensivo de `dt` em 0.05 dentro do `update` também.
  - `pub fn block_cell_intersects_player(player: &Player, cell: [i32; 3]) -> bool`
    (AABB do jogador × AABB da célula `[x,x+1)×[y,y+1)×[z,z+1)`, sobreposição estrita).

- [ ] **Step 1: Testes que falham** — mundos sintéticos (helper: `ensure_chunk` +
  varrer com `set_block(.., Air)`, depois montar chão/paredes): jogador caindo sobre
  chão sólido pousa com `pos.y` == topo do bloco e `on_ground`; pulo sai do chão e
  volta (simular ~2s a 60 Hz); sem blocos ao redor cai indefinidamente (velocidade
  terminal ≤ 40 em módulo); voando, `jump` sobe sem cair; `block_cell_intersects_player`
  verdadeiro para o bloco nos pés e falso para o bloco acima da cabeça;
  parede à frente bloqueia o eixo correspondente (jogador não atravessa).
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib player`).
- [ ] **Step 3: Implementar `player.rs`** (amostrar células da AABB por eixo).
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** — SUBSTITUÍDO por ruling do ledger (sem git): implementar,
  testar, reportar.

Ambiente de build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib player
```

Paralelismo: outro implementador (mesher, T4) está editando `src/lib.rs` neste
momento com a mesma operação de 1 linha. Releia `lib.rs` imediatamente antes da sua
edição pontual em `src/lib.rs` e não reescreva o arquivo inteiro. Se o `cargo test`
imprimir espera por lock do target, isso é normal — não é falha.

Contrato: `pos`/`vel`/`yaw`/`pitch`/`flying` e as velocidades acima são a fronteira
que a T7 consome (input → `InputState`, câmera ← `eye_pos`/`look_dir`).
