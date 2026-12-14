# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.9-gui-fidelity.md
Spec: docs/superpowers/specs/2026-12-13-v0.9-gui-fidelity-design.md

## Rulings (setup)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado.
- Ruling: assets só de pack local em runtime (nada embutido); sem pack, painel/HUD procedurais na mesma geometria.
- Ruling: ordem de execução — T1 (menu.rs) roda já em paralelo à v0.8; T2 (player/main: sneak+sprint) só depois da T4 da v0.8 pousar no main.rs, p/ não colidir na fiação.
- Ruling: sneak é só andando (Shift); voando, Shift continua descida. Sprint: Ctrl esq/dir ou double-tap W (350 ms, helper puro).

## Pre-flight scan

- T1×T2: `ContainerSprites`/`container_sprites_from_pack` (T1) consumidos pelo boot/reload (T2-main, depois); HUD ancorada usa o mesmo retângulo da hotbar 3D/sprite.
- T1 internal: grupo de sprite de container é por-textura (inventory XOR crafting_table independentes); fallback procedural mantém coordenadas.
- T2 internal: `current_height()` substitui `height()` nos cálculos de colisão/olho; saves intactos (sneak não persiste).

Scan clean com os rulings acima. Dispatch T1 já; T2 após a T4 da v0.8.
- Pedido adicional do usuário (pós-screenshots): água sem colormap por bioma + menu de opções fora do padrão Java. Viraram T4 (água, arquivos disjuntos — despachada já) e T5 (opções em menu.rs — despacha só após o review da T1).
- Task 4: implementada (world.rs `Biome::water_color` #3F76E4 + texture.rs tile 10 pack multiplicado); expectativa do teste em resourcepack.rs:1005 corrigida pelo controlador ([12,34,200,180]→[3,16,179,180]); testes `water` 12/12 verdes. Review despachado.
- Task 1: implementada (menu.rs HUD ancorada + inventário/bancada GUI; main.rs só pass-through `ContainerSprites::default()`); build limpo, lib 236 + bin 25 verdes (3 testes novos de geometria). Review despachado. Concern do implementador p/ o review: slots de armadura y=80 (coords do brief) sobrepõem a mochila y=84 — conferir contra o layout vanilla (stride 18: 8/26/44/62) e corrigir em fix round se confirmado.
- Fiação real dos ContainerSprites (boot/reload) migrou p/ a T4 da v0.8 (mesmos pontos do boot) — main.rs liberado após a T1.
- Task 4 (água): review Approved (minors cosméticos deferidos: assert redundante world.rs, tint por pixel).
- Task 1: review Needs fixes — Important único: `INVENTORY_ARMOR_Y` stride 24 (coords erradas do brief) desalinhado da textura e slot 4 sobrepondo a mochila; correto é stride 18 (8/26/44/62). Fix round 1 despachado. Minors deferidos: crop de sheet 2×, overlap de HUD em tela estreita (pré-existente).
- Task 1: fix round 1 implementado (constante [8,26,44,62], comentários, assert `armor.max.y < backpack.min.y` no teste de geometria; build exit 0, `menu::` 4/4). Re-review enxuto despachado.
- Task 1: complete após fix round 1 (re-review ADDRESSED, sem breakage nova). Task 4 (água): complete (Approved).
- Task 5 (opções vanilla): despachada sobre a T1 fechada (menu.rs); T2 (sneak/sprint) aguarda o review da T4 da v0.8 liberar o main.rs p/ edição.
- T4 da v0.8 Approved (review) → main.rs liberado: Task 2 (sneak/sprint, player.rs+main.rs) despachada em paralelo à T5.
- Task 5: implementada (mc_slider pintado + títulos centrados em menu.rs; lib 239 + bin 26 verdes). Review despachado. Minors conhecidos: rótulo atrasa 1 frame no drag; sem playtest visual.
- Task 2: implementada (sneak 1.31 m/s + altura 1.5/olho 1.27 + proteção de borda; sprint_double_tap puro 350 ms latched + CtrlLeft/CtrlRight; causa do sprint antigo: janela 300 ms ancorada no press anterior + só CtrlLeft); lib 239 + bin 26 verdes, saves intactos. Review despachado. Concern p/ o review: step-down de 1 bloco agachado também bloqueado pela fórmula literal do brief.
- Task 5: review Approved (minors cosméticos deferidos: label 1 frame no drag, dois-pontos sensibilidade, drag absoluto).
- Task 2: review Approved (step-down bloqueado = fiel ao vanilla pela fórmula pinada; causa-raiz #1 do sprint parcialmente superestimada no relatório — fix real foi CtrlRight + janela 350 ms; minors deferidos).
- Task 3 (verificação + snapshot v0.9.0-gui + README): despachada. Snapshot único fecha v0.8+v0.9 (árvore cumulativa; sem snapshot 0.8 separado).
- Task 3: DONE_WITH_CONCERNS — snapshot `00E58E7C…` (28,285,700 B) no disco, launcher descobre por varredura de `versions/`; HUD ancorada confirmada com/sem pack. BUG achado pelo smoke: `needed_texture_keys()` (resourcepack.rs) omite `gui/container/*` → textura de container do pack nunca chega ao menu (fallback sempre). Fix wave despachada (chaves + footer 0.7→0.9 no menu.rs + reempacote do snapshot + smoke com pack).
- Fix wave: complete — `CONTAINER_TEXTURE_KEYS` no loader + teste pasta/zip; footer `0.9.0-gui`; snapshot reempacotado `5F8C86D3…` (28,288,765 B), smoke PASS (pack do usuário mostra a seta do crafting no inventário; magenta sintético prova o caminho). Resíduo: exe velho renomeado `voxel-skeleton.running-old.exe` no snapshot (estava rodando na máquina do operador — apagar depois de fechar o jogo); contagens no manifesto/README defasadas (real 240/26/266) — alinhar num docs-touch futuro.
