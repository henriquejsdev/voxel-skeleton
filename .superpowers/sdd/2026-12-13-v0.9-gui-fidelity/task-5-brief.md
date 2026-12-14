### Task 5: Menu de opções fiel ao Java (menu.rs — sliders/títulos no estilo vanilla)

**Files:** Modify `src/menu.rs` (só a área das páginas de opções). **Despacho só depois** do review da T1 da v0.9 (mesmo arquivo).
**Contexto:** hoje as páginas usam `ui.heading` e `egui::Slider` nativos (cinza do toolkit) em volta dos `mc_button` — é o que "não tá nada a ver com o do mine". No Java, opções são: título centrado no topo, sliders pintados como botões de pedra com o valor no rótulo ("FOV: 70º" / "Distância de Renderização: 12 chunks"), toggles como botões de pedra com estado no rótulo.

**Produces:**
- Helper `fn mc_slider(&self, ui: &mut egui::Ui, label: &str, value: &mut f32, min: f32, max: f32, step: f32) -> bool` (ou genérico equivalente usado por todos os sliders atuais): aloca retângulo altura de botão (~26px em escala egui), pinta com o mesmo painter dos `mc_button` (sprite de botão do pack quando presente, procedural senão), rótulo `"<label>: <valor formatado>"` centrado, e arraste horizontal (interact + drag) alterando o valor com snap por `step`; retorna `true` se mudou. Cliques sem arraste não alteram.
- Substituir os `egui::Slider` atuais: FOV (30..=110, passo 1, rótulo com valor), Sensibilidade (0.5..=2.5, passo 0.05 — confira a faixa/formatos atuais no código e preserve), Brilho % (0..=100), Distância de Renderização (3..=8 chunks no nosso mundo — **não** invente faixa nova; preserve a atual, só muda a pintura/rótulo).
- Títulos das páginas de opções (`Opções`, `Opções de Vídeo`, `Controles`, `Idioma`, `Acessibilidade`, `Pacotes de Recursos`): substituir `ui.heading` por texto centrado pintado em tamanho de título vanilla (mesmo painter/fonte já usado nos outros títulos do jogo), sem widget nativo.
- Semântica intacta: mesmos campos de `GameOptions`, mesmos `MenuAction`/Done, mesma navegação entre páginas. Nenhum campo novo.

- [ ] **Step 1:** helper `mc_slider` + troca dos 4 sliders e dos títulos das páginas de opções.
- [ ] **Step 2:** `cargo test` verde (sem testes novos exigidos; build limpo sem warnings novos nos trechos tocados).

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

**Despacho adiado de propósito**: `menu.rs` está com a T1 da v0.9. Despachar só após o review dela.
