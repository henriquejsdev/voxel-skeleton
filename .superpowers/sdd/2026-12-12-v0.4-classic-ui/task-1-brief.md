### Task 1: Botões vanilla + telas título/pausa fiéis (menu.rs)

**Files:**
- Modify: `src/menu.rs`
- Test: nenhum unitário novo; build verde (ajuste mínimo no `main.rs` só p/ compilar, passando `None` nos sprites, se a nova assinatura exigir)

**Interfaces:**
- Consumes: contratos atuais da v0.3 (`Screen`, `MenuAction`, `GameOptions`, `Lang/t()`, atlas) — manter nomes/assinaturas exceto os acréscimos abaixo.
- Produces:
  - `pub struct GuiButtons { pub normal: egui::TextureHandle, pub hover: egui::TextureHandle, pub disabled: egui::TextureHandle }`
  - `pub fn gui_buttons_from_pack(ctx: &egui::Context, textures: &std::collections::HashMap<String, image::DynamicImage>) -> Option<GuiButtons>`
    — chaves `gui/sprites/widget/button.png`, `gui/sprites/widget/button_highlighted.png`, `gui/sprites/widget/button_disabled.png`; `Some` **só se os três** existirem; cada um via `to_rgba8()` → `egui::ColorImage` → `ctx.load_texture(name, image, egui::TextureOptions::NEAREST)`.
  - `GameMenu::new(ctx, atlas, device, format, gui_buttons: Option<GuiButtons>)` (último parâmetro novo).
  - `mc_button(ui, label, enabled) -> egui::Response` (privado ou `pub(crate)`): altura lógica ~26px (ou a altura do retângulo alocado); fundo por sprite quando presente (estado normal/hover/disabled), senão painter procedural (gradiente vertical cinza, borda preta, fio claro no topo, sombra embaixo; hover clareia); texto branco com sombra de 1px (desabilitado: texto cinza); clique só habilitado; tooltip via `response.on_hover_text` no chamador.
  - **Título refeito:** logo "VOXEL SKELETON" grande com sombra deslocada (duas camadas de texto), splash amarelo inclinado sorteado por sessão (já existe), coluna central: Um Jogador → `SelectWorld` interno; Multijogador desabilitado + tooltip `t("Chega na etapa de protocolo", "Coming in the protocol stage")`; fileira inferior: botão de idioma (alterna PT/EN devolvendo `OptionsChanged` com lang trocado) · Opções… (abre Opções com retorno ao Título) · Sair do jogo (`Quit`) · botão Acessibilidade (abre Opções já na subpágina Accessibility; glifo pode ser texto curto se o símbolo não renderizar); legendas de rodapé: esquerda `"Voxel Skeleton 0.4.0-menus"`, direita `t("Projeto de fã não-oficial — feito em Rust/wgpu", ...)`.
  - **Pausa refeita** na ordem da referência: "Menu do Jogo"; Voltar ao Jogo (cheio); Conquistas|Estatísticas (desabilitados, tooltip `t("Em breve","Coming soon")`); Dar Feedback|Reportar Bugs (desabilitados, mesmo tooltip); Abrir para LAN (cheio, desabilitado, tooltip do protocolo); Opções…|Mod Options… (segundo desabilitado, tooltip `t("Mods chegam numa versão futura", ...)`); Salvar e voltar ao título (cheio).
  - Demais telas (SelectWorld/CreateWorld/Opções/Inventário/Morte/Carregando): trocar os botões existentes por `mc_button` sem mudar ações/contratos.

- [ ] **Step 1:** Implementar `GuiButtons`/`gui_buttons_from_pack`/`mc_button` + nova assinatura do `GameMenu::new`.
- [ ] **Step 2:** Refazer Título e Pausa; migrar os botões das demais telas.
- [ ] **Step 3:** `cargo build` + `cargo test` verdes (ajuste mínimo no main só p/ compilar com `None`, se necessário).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: outro agente está em `main.rs`/`texture.rs` (T2) com a mesma assinatura pinada. Edite **somente** `src/menu.rs` (+ o ajuste mínimo de compilação no main, se precisar).
