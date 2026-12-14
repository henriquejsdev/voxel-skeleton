# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.7-pack-gui.md
Spec: docs/superpowers/specs/2026-12-13-v0.7-pack-gui-design.md

## Rulings (setup)

- Ruling: renumeração por pedido do usuário (2026-12-13): GUI de pack é a **v0.7**;
  modelos de bloco/entidade viram **v0.8** (spec já escrita, com adendo da pesquisa:
  cacto 3 caixas, bancada frente-oeste/fundo-tábua, deepslate column, tiles 44–47 livres p/ deepslate_top/sandstone_top/bottom/cactus_bottom).
- Ruling: sem git/bash (herdado); paralelismo T1∥T2 com contratos pinados no plano
  (`HudSprites`, `GameMenu::new(..., gui_buttons, hud_sprites)`, ações novas); T3 sequencial.
- Ruling: nenhum asset da Mojang embutido — sprites só de pack local em runtime, fallback procedural por grupo.

## Pre-flight scan

- T1×T2: `HudSprites`/`hud_sprites_from_pack`/`set_hud_sprites` (T1) consumidos pelo boot/reload (T2); `MenuUiState.packs` montado pela T2 a partir da cache do App.
- T2×T1: `ResourcePacksChanged`/`OpenResourcePacksFolder` emitidos pela UI (T1) tratados na T2; `show_crosshair` novo no `Renderer::draw` só é chamado pelo main (T2).
- T1 internal: grupo de sprite parcial ⇒ grupo inteiro procedural (hotbar+seleção são um grupo só).
- T2 internal: filtro/ordem aplicados **antes** de decodificar (via `order_and_filter_packs` no startup e no reload).

Scan clean com os rulings acima. Dispatch T1∥T2.
- Task 2: complete (sem git; resourcepack/texture/render/main fiação, review Approved).
- Follow-up p/ T3 (Important do review da T2): `GameMenu` precisa de `set_atlas(ctx, atlas)` e o handler de reload deve chamá-lo — sem isso, os ícones do egui (inventário/hotbar sprite) ficam no atlas do boot até reiniciar (o 3D já recarrega).
- Task 2: minor (deferred): nenhum teste pina as chaves HUD no needed-keys do loader (estender o teste de GUI); double-read de pack.mcmeta no boot (build_pack_infos + log do loader) — negligível.
- Task 3: review Needs fixes — Important: fileira inferior do título sai alinhada à esquerda (não centrada) e "A11y" clipa; causa-raiz: `horizontal_centered` do egui 0.31 centra no eixo cross-axis (vertical), não no horizontal. Fix já em voo (alocação manual do grupo centrado + botão de acessibilidade vazio c/ tooltip + Mods na coluna/pausa + câmera panorama); reempacote do snapshot entra no fechamento.
- Task 1: complete (sem git; menu.rs HUD sprites/título centrado/Resource Packs, review Approved).
- Task 1: minor (deferred): sprite de seleção esticado ao slot (contrato pinado sem size); "A11y" pode vazar do quadrado em escala mínima; logo/splash sem escala; Done com draft vazio emite listas vazias (limpar-tudo) — polish na fix wave final se incomodar no smoke.
- Task 3: complete após fix de centralização (re-review 4/4 ADDRESSED; snapshot reempacotado 7111E125…; suítes reconfirmadas pelo controlador: jogo 211+22, launcher 45).
- Task 3 (fix): minor (deferred): vignette pintada depois da UI do título (escurece ~14px do fundo dos botões da fileira) — mover p/ antes do bloco do título na próxima passada em menu.rs; textos do manifesto/README sobre ordem da pausa e footer antigo — alinhar na fix wave final.
- Final review v0.7: With fixes → fix wave documental complete (re-review 4/4 ADDRESSED; snapshot E515F84D… intacto no exe). Branch v0.7 fechada; próximo: v0.8 modelos (workspace próprio), sem esperar verificação do usuário.
