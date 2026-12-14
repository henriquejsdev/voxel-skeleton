### Task 9: Limite de chunks maior (menu.rs opções/clamp, main.rs teto de streaming se existir)

**Files:** Modify `src/menu.rs` (range do slider + `clamped()`), `src/main.rs` (só se houver teto interno além da opção). **Despacho depois do F3 fechar** (mesmos arquivos).
**Contexto:** pedido do usuário — aumentar o limite de chunks. Hoje a opção vai de 3..=8 (preservada na T5 da 0.9). Plano: Task 9.

**Produces:**
- Distância de renderização 2..=**16** na opção (slider mc_slider existente, rótulo "Distância de Renderização: N chunks"); `GameOptions::clamped()` aceita 2..=16; default atual preservado (o que um save existente carrega continua valendo; options.json antigo com valor dentro da faixa não muda).
- Confira se há teto interno no streaming (raio fixo, cap de malhas, fila) — se houver, alinhe ao valor da opção (a opção manda); fila de meshing existente continua governando o ritmo (sem remesh síncrono em massa).
- **Medição obrigatória no relatório:** smoke com distância no teto (16) por ~30 s em mundo novo: sem panic, boot/malhing progride (chunks malhados sobem — evidência por log/contador do F3 ou screenshot), tempo até estabilizar. Se 16 engasgar a fila por minutos, baixe o teto pro maior que sustentou (mínimo 12) e registre o número e o motivo. Custo de memória/chunk de luz novo (T3) entra na conta: chunks de luz são 2×16 KB/chunk — mencione a ordem de grandeza no relatório.

- [ ] **Step 1:** ajustar range/clamp/teto interno. **Step 2:** `cargo test` jogo verde. **Step 3:** smoke no teto (acima) sem crash; screenshot do sliders em 16 se viável.

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

Paralelismo: sozinho sobre menu.rs/main.rs. Não toque nos demais módulos.
