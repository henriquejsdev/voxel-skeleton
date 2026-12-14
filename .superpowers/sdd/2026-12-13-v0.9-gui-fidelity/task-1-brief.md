### Task 1: HUD ancorada + inventário/bancada com GUI do pack (menu.rs)

**Files:** Modify `src/menu.rs` (só ele; ajuste mínimo de compilação no `main.rs` passando `ContainerSprites::default()` é permitido e esperado nesta tarefa — a fiação real dos sprites é da T2).
**Fonte de layout:** `.superpowers/sdd/2026-12-12-v0.6-research/jar-assets-report.md` §2 (sprites de HUD/container e coordenadas) — leia antes de codar.

**Interfaces:**
- Consumes: contratos atuais (`GameMenu::new(..., gui_buttons, hud_sprites)`, `paint_hud`, tela de inventário/crafting da v0.5/v0.7, `AtlasImage`, `hud_sprites_from_pack`).
- Produces:
  - `pub struct ContainerSprites { pub inventory: Option<egui::TextureHandle>, pub crafting_table: Option<egui::TextureHandle> }` (`Default` = ambos `None`) e `pub fn container_sprites_from_pack(ctx: &egui::Context, textures: &HashMap<String, DynamicImage>) -> ContainerSprites` — chaves `gui/container/inventory.png` e `gui/container/crafting_table.png`, cada uma independente (`None` se ausente; upload NEAREST via `to_rgba8()`/`ColorImage`).
  - `GameMenu::new(..., container_sprites: ContainerSprites)` (novo último parâmetro) + `pub fn set_container_sprites(&mut self, sprites: ContainerSprites)` p/ o reload da T2.
  - **HUD ancorada:** `paint_hud` calcula o retângulo da hotbar (mesma geometria atual: largura 45% da tela centrada na base; quando o sprite de hotbar está ativo, a moldura desenhada na v0.7 já define esse retângulo — reutilize a mesma conta nos dois modos) e desenha corações **imediatamente acima** dela alinhados à esquerda, comida **imediatamente acima** alinhados à direita (mesma lógica full/half/container da v0.7, sprites ou shapes). Nada de HUD nos cantos superiores.
  - **Inventário estilo Java:** painel centralizado com a textura `inventory` escalada (nearest, ~3× da nativa 176×166, clampada à tela) quando presente; slots interativos sobrepostos nas coordenadas da textura (armaduras x=8,y=8/32/56/80 em px de textura; modelo x8..75/y8..75; crafting 2×2 x=98,y=15 passo 18; resultado x=154,y=28; offhand x=77,y=62; mochila x=8+18c, y=84+18r; hotbar y=142) — converta px de textura → retângulo de tela pela escala do painel. Área do modelo: retângulo preto + bonequinho de painter (cabeça/peito/braços/pernas em caixas com tons de pele/camisa/calça, sombra simples). Slots de armadura/offhand renderizados vazios (sem clique). Botão-livro de receitas ao lado da grade: quadrado com ícone de livro desenhado (retângulo verde + capa) **desabilitado** com tooltip.
    Sem textura: painel cinza-claro `#C6C6C6` com **a mesma geometria**, slots com bisel (borda escura sup/esq, clara inf/dir), área do modelo preta com o mesmo bonequinho.
  - **Bancada:** idem com `crafting_table` (grade 3×3 x=30,y=17 passo 18; resultado x=124,y=35; mochila/hotbar iguais), fallback painel claro na mesma geometria.
  - Interações atuais intactas (cursor de pilha, clique direito, hotkeys 1–9, resultado) — só pintura/coordenadas mudam; nenhum `MenuAction` novo além dos já existentes.

- [ ] **Step 1:** `ContainerSprites` + construção do pack + assinatura/setter no `GameMenu` (+ ajuste mínimo no main p/ compilar).
- [ ] **Step 2:** `paint_hud` ancorado no retângulo da hotbar nos dois modos (sprite/procedural).
- [ ] **Step 3:** Inventário/bancada sobre textura de container ou painel claro fiel (modelo, armaduras, offhand, livro desabilitado).
- [ ] **Step 4:** `cargo build` + `cargo test` verdes.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: a v0.8 está integrando `main.rs` agora (T4) — você edita **somente** `menu.rs` (+ a linha de compilação no main, se precisar). Não toque em `player.rs`/`render.rs`/`texture.rs`/`resourcepack.rs`.
