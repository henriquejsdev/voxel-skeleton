### Task 11: F5 alternar perspectiva (main.rs câmera, render do modelo do jogador via T8)

**Files:** Modify `src/main.rs`, `src/player.rs` (só se o olho precisar de helper novo), `src/render.rs`/`src/entity.rs` (só o necessário pro modelo do jogador no mundo). **Despacho depois que a T8 fechar** (usa o sistema de entidades dela).
**Contexto:** pedido do usuário — F5 de mudar o POV igual ao Java: 1ª pessoa → 3ª atrás → 3ª frente (selfie) → 1ª. Plano: Task 11. Fonte da geometria do jogador: pesquisa §5 (wide; slim se existir no cache de textura da T6).

**Produces:**
- `enum Perspective { FirstPerson, ThirdPersonBack, ThirdPersonFront }` no App (default FirstPerson); F5 (KeyCode::F5, mundo aberto, sem repeat) cicla na ordem acima.
- Câmera: 1ª pessoa = olho atual (comportamento byte-idêntico ao de hoje, incluindo bob). Atrás: olho − forward×dist; frente: olho + forward×dist (o jogador olha pra câmera: a view usa o yaw invertido 180° no modo frente). `dist` alvo 4.0 encurtada por raycast de voxel a voxel contra blocos sólidos (passos de 0.25 até `dist`, para no primeiro sólido — helper puro testável `camera_distance(world, eye, dir, max)`); bob desligado em 3ª pessoa.
- Modelo do jogador em 3ª pessoa: mesh da espécie Player (geometria §5 wide, UVs na textura da skin carregada na T6 — pack/`skin.png`; sem skin: textura procedural Steve tingida por região grosseira ou cor sólida declarada) posicionada nos pés do jogador com yaw do corpo (= yaw do olhar), renderizada pela via de entidades da T8 (cachedraw existente); luz amostrada na célula do jogador. Em 1ª pessoa não renderiza. Pose estática (sem animação de andar — 0.11).
- F5 não persiste no save (ephemeral por sessão, como no vanilla).

- [ ] **Step 1: Testes que falham** — ciclo F5 (ordem + wrap); helper de distância: parede a 2 blocos ⇒ dist ≤ 2.x; caminho livre ⇒ 4.0; modo frente inverte o sinal do offset.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test` jogo verde + build; smoke best-effort (boot sem panic).

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

**Despacho adiado de propósito**: depende do sistema de entidades da T8 (cache/draw de textura de entidade).
