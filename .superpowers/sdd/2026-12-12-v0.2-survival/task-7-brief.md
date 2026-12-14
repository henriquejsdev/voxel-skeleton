### Task 7: Integração de mecânicas no main.rs (sem menus ainda)

**Files:**
- Modify: `src/main.rs` (principal), `src/save.rs` (só o gate de versão do `load_meta` + teste), `src/world.rs` (só doc-comment no `ensure_area`)
- Test: `#[cfg(test)]` em `main.rs` (`daylight_at`) e `save.rs` (gate de versão)

**Interfaces:**
- Consumes: T1 (`save`/`World` dirty), T2 (`Survival`), T3 (`Inventory`), T4 (`break_seconds_hand`), T5 (`PlayerEvents`, `input.sprint`, `player.sprinting`), T6 (`set_daylight/set_sky_color/set_crack/set_draw_radius`).
- Produces (comportamento em jogo; menus egui são a T8):
  - **Boot do mundo:** resolver `(dir, meta?)`: env `VOXEL_WORLD` (nome da pasta sob `worlds_root()`) ⇒ esse mundo (cria dir+meta se ausente); senão `default` existente; senão cria `default` (seed 1337). `load_meta` com **gate de versão**: `version != SAVE_FORMAT_VERSION ⇒ None` (implementar na T7 em `save.rs` + teste com meta versão 999) — meta inválida/ausente num mundo existente ⇒ mundo novo na mesma pasta com log. Carregar: `World::new(seed)`, varrer `chunk_file_names(dir)` com `load_chunk_into`, `ensure_area` no chunk do spawn; jogador/survival/inventário do meta (vida ≤ 0 no meta ⇒ respawn completo no spawn).
  - **Save contínuo:** a cada 5 s: antes de qualquer `ensure_area` no frame, salvar os chunks dirty que estariam além de `LOAD_RADIUS+2` do jogador (nunca perder edição no unload); autosave periódico de dirty+meta; salvar tudo no `CloseRequested`. Meta leva posição/yaw/pitch, survival, inventário (converter `Inventory::to_saved` ↔ `SavedStack` com nomes canônicos `minecraft:*`; leitura tolerante a nome desconhecido ⇒ slot vazio + log) e `time_of_day`.
  - **Handle de documento:** doc-comment em `World::ensure_area`: "o chamador deve salvar chunks dirty antes; edições de chunks evictados são descartadas".
  - **Loop de sobrevivência:** `PlayerEvents` por frame ⇒ exaustão: `sprinted_distance×0.1 + swam_distance×0.01 + (sprint_jumped ? 0.2 : jumped ? 0.05 : 0)` (prioridade sprint; eventos são subconjunto, não somar os dois de pulo); pouso ⇒ `damage(fall_damage_for(landed_fall_distance))`; `survival.tick(dt)`; morte ⇒ respawn **via `Player::new(spawn)`** (nunca só mexer `pos` — o pico de queda é privado), yaw/pitch do spawn, `Survival::new()`, log. Inventário mantido na morte (limitação v0.2 documentada).
  - **Sprint/FOV:** `input.sprint = (Ctrl esquerdo segurado || double-tap W ≤ 300ms) && survival.can_sprint()` — double-tap: no press de W (sem repeat), se < 300ms desde o último press de W, ativa até soltar o W; FOV atual interpola (lerp por frame) entre `fov_base` (campo do App, default 75) e 85 quando `player.sprinting`.
  - **Quebra segurando:** LMB mantido ⇒ raycast (alcance 6) no alvo; alvo novo/solto ⇒ progresso e crack zeram; progresso += dt/`break_seconds_hand` (em segundos); `renderer.set_crack(Some((bloco, min(9, floor(progress*10) as u8))))`; ao ≥ 1.0: `set_block(Air)`, `inventory.add_block(bloco, 1)` (sobra > 0 ⇒ log), exaustão +0.005 (via survival), rebuild das malhas dirty, progresso/crack zeram. Sem alvo ou botão solto ⇒ `set_crack(None)`.
  - **Colocar (RMB no press):** `inventory.take_selected()` ⇒ havendo item, coloca em `block+normal` (guardas existentes: célula Air/Water, não intersecta o jogador, `normal != [0,0,0]` proibido). Sem item ⇒ nada.
  - **Kit inicial:** mundo novo (meta recém-criado) começa com `Planks×16` no slot 0 da hotbar e selected=0; mundo continuado usa o inventário do meta.
  - **Dia/noite:** `time_of_day: u32` (0–23999; novo mundo começa 1000) avança `dt×20` ticks/s em jogo. `daylight_at(t: u32) -> f32` função pura no main: meio-dia (6000) ≈ 1.0, meia-noite (18000) ≈ 0.18, curvas suaves (seno) entre eles; céu = lerp entre noite `[0.02,0.03,0.08,1]` e dia `[0.45,0.65,0.95,1]` pelo mesmo fator (com um toque alaranjado no entardecer é opcional). Aplicar `set_daylight/set_sky_color` por frame. Persistir `time_of_day` no meta.
  - **Hotbar sincronizada:** teclas 1–9/rodinha mexem `inventory.selected` (e o índice lido pelo HUD vem daí); o HUD atual continua o mesmo (corações/fome chegam na T8).

- [ ] **Step 1:** Boot por mundo (env/default/novo) + gate de versão no `load_meta` (+ teste) + doc-comment `ensure_area`.
- [ ] **Step 2:** Autosave (5s + antes do unload + no close) e meta completa (conversões de inventário).
- [ ] **Step 3:** Loop survival (eventos→exaustão/dano/tick/morte-respawn), sprint input + FOV dinâmico.
- [ ] **Step 4:** Quebra segurando com rachaduras + colocar consumindo; kit inicial.
- [ ] **Step 5:** Dia/noite (`daylight_at` + testes: 6000 ≥ 0.9, 18000 ≤ 0.3, monotônico 6000→18000 descendo) .
- [ ] **Step 6:** `cargo test` + `cargo build` verdes; smoke curto de abertura (processo sobe sem panic, mata o processo, confirma zero órfãos; saves de teste só em pasta temporária via `VOXEL_WORLDS_DIR` apontando pra temp — nunca escrever em `saves/` real do projeto neste smoke).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test
cargo build
```

Escopo: nada de egui/menus nesta tarefa (T8). Não altere as assinaturas públicas dos módulos T1–T6 além do gate de versão no `load_meta` e do doc-comment pedidos acima.
