# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.12.1-visual-parity.md
Base: snapshot v0.12.0-fidelity (7762934A…)

## Rulings
- Ruling: 1.0 ADIADA até o operador permitir (instrução explícita 2026-12-13). Nada de worldgen/seeds/mobs hostis agora.
- Ruling: meta = paridade visual 1:1 com o Java nas telas/modelos/HUD; liberdade de implementação por dentro (regra de compatibilidade já registrada).
- Ruling: subagentes com liberdade pra pesquisar e comparar com as referências; detalhes visuais provados por screenshot de smoke quando possível.
- Ruling: sem git/bash — ledger manual.

## Feito pelo controlador (inline, 2026-12-13)
- MÃO: cadeia §8.1 literal (braço só com mão vazia; com item, SÓ o item) + display do item calibrado à referência do Java (a tabela do jar é autorada pro passe completo; o gap §10 é renderer-internal). Testes NDC atualizados (braço encosta na borda direita como no Java; mão esquerda NÃO é espelho puro - rotateX(200°) igual pras duas).
- Mob apanhando: flash vermelho (marcador no canal de luz lido pelo fs_main_cutout), knockback + pulinho, fuga correndo.
- Básicos do Java: voo criativo por DUPLO ESPAÇO (F livre), F troca com offhand, offhand aparecendo no inventário (set_offhand por frame), drops de bloco nascem como item entity no chão (nunca direto no inv; inventário cheio apenas deixa no chão), merge de itens no chão, desgaste da ferramenta ao acertar mob.
- P1 round 2 complete (seta por tela, overlays slim, durabilidade só danificada, contagem x+17, press/hover na área 16px; menu 45/45).
- P5 (menu.rs+resourcepack.rs: F1 HUD, corações/fome vanilla, sprites XP) e P6 (main.rs: LMB hotbar, 1-9 com stack, Q cursor, clique fora) despachadas em paralelo.

## Fila
- P1 inventário (menu.rs), P2 mão/3ª pessoa/crouch/offhand (main+render+entity), P3 pesquisa comparativa (read-only) — despachados em paralelo nesta rodada.
- P4 (operador, 2026-12-13): mob apanhando não fica vermelho (hurt_timer existe mas o render não tinge), sem pulo/knockback do golpe, e fuga só "anda mais rápido" em vez de correr. Despachar após a P2 liberar main.rs/render.rs. Inclui: flash vermelho no draw, knockback + pulinho na direção do olhar, estado Flee correndo com velocidade própria.
- Doll seguindo o mouse no inventário: já coberto pela P1 (item 1 do brief).
- MÃO (ruling do controlador após reclamação do operador): aplicar EU MESMO a cadeia exata do jar assim que a P2 liberar main.rs/render.rs/entity.rs. Cadeia da mão vazia (§8.1 do anim-research-report, literal): âncora translate(0.64,−0.60,−0.72) → rotateY(45°) → translate(−1.0,3.6,3.5) → rotateZ(120°) → rotateX(200°) → rotateY(−135°) → translate(5.6,0,0) → hand mesh 1/16. Regra: mão vazia = braço; segurando item = SÓ o item (§8.2 display transforms: plano [0,−90,25]º/[1.13,3.2,1.13]px/0.68; bloco [0,45,0]º/0.40). Prova por teste de projeção NDC.
- P1 (inventário): DONE_WITH_CONCERNS — doll estático frontal com overlays (não render 3D), hover alpha 0.4 POR BAIXO dos itens, LMB/RMB via harness headless egui (+11 testes, menu 40/40), offhand emite InventorySlotClick{slot:36}. Pendências em main.rs (offhand + LMB na hotbar) documentadas pro P4. Review despachado.
- P3 (auditoria de paridade): complete — `p3-parity-audit-report.md` com 2 críticos (offhand ausente em todo lugar; item na mão do modelo em 3ª ausente), 17 importantes (crouch pose ausente com hitbox 1,5 vs modelo 1,8; mão no passe de profundidade do mundo; swing sem o Y de fechamento; grid 2×2 em y=15; hover sobre ícones; corações 18 px fixos; fome espelhada; sprites de XP nunca pedidos), 55 menores. Críticos já são o escopo da P2 em voo; itens de inventário/HUD vão p/ a P1 ou fix wave seguinte.

## Fechamento 0.12.1 (2026-12-13)
- P5 DONE (menu: F1/hud_hidden core, corações/fome vanilla, sprites XP do pack) + wiring F1 no main.rs pelo controlador (toggle no menu, padrão do F3).
- P6 DONE (main.rs: LMB hotbar com cursor, 1-9 troca, Q cursor, clique fora descarta).
- MÃO: base rotateY(45°) inserida no hand_item_matrix (item plano não fica de perfil); teste hand_swing re-pin o repouso p/ âncora+base (não identidade) — deltas do swing seguem zerados nas pontas.
- Snapshot v0.12.1-visual-parity empacotado: sha256 7CF446BF9398E1831CC4FC35DFC4F4298B28F0364814D0ABBB780B4BEDF4AC3C, 29498371 bytes; testes jogo 312+131, launcher 64.
- GitHub: repo PRIVADO henriquejsdev/voxel-skeleton (initial import pushed), release v0.12.1-visual-parity publicada (exe+SHA256SUMS.txt); updater no launcher (releases/latest, curl via stdin-config, token env/settings local, verifica SHA-256 antes de trocar, backup .bak).
- Segurança: .gitignore exclui *.exe/*.zip/packs/profiles/PNGs de evidência/settings com token; scans de segredo limpos em src/launcher/.superpowers; commit identity noreply do GitHub.
