# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.11-mobs-anim.md
Spec: docs/superpowers/specs/2026-12-13-v0.11-mobs-anim-design.md

## Rulings (setup)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado.
- Ruling: mobs são runtime (não persistem no save nesta fatia); saves antigos abrem intactos.
- Ruling: skin gerenciada pelo launcher grava `skin.png` + `skin-model.txt` (`wide`/`slim`) em `<perfil>/resourcepacks/`; jogo lê nessa ordem: pack → arquivo (com flag) → procedural.
- Ruling: hostis/sons/multiplayer fora da 0.11 (0.12 / fatia própria / etapa final).

- Task 10 (snapshot): complete pelo controlador inline — release build, `versions/v0.11.0-mobs/` com exe `A761B872…` (29.405.476 B) + manifesto (jogo 288+77, launcher 59); JSON parseia, hash/bytes conferidos no disco, launcher descobre por varredura. Branch 0.11 FECHADA. Smokes visuais de mob/mao/opcoes ficam para o operador (relatado, nao alegado).
- Proximo pedido do operador: v0.12 otimizacao pesada (~30 fps) — spec/plano escritos em docs/superpowers/{specs,plans}/2026-12-13-v0.12-optimization-*.

## Pre-flight scan

- T4×T3: drops do T3 nascem como item entities da T4 — API de spawn compartilhada pelo main.rs (mesmo arquivo: serializar T4 antes do miolo de drops do T3 ou um agente só por vez no main).
- T2×T7: ambos em entity.rs (pose vs PlayerSlim) — serializar (T7 primeiro, mais barato).
- T6 (launcher) é crate separado: paralelo total com o jogo.
- Save format intocado (mobs/itens runtime).

Scan clean com os rulings acima. Batch A: T1 pesquisa ∥ T6 launcher ∥ T4 item entities.
- Task 6 (launcher skin): implementada (página Skin: preview frontal NEAREST por regiões, aplicar por caminho validado, remover, seletor Clássico/Linha persistido, Baixar via Minotar em thread com curl.exe do sistema + detecção slim por alpha do braço; grava `profiles/<perfil>/resourcepacks/skin.png`+`skin-model.txt`; dep nova só `image` direta); launcher 56 verdes (11 novos). Review despachado. Premissa p/ T7/T9: cwd do jogo lançado = perfil (verificar no smoke).
- Task 4 (item entities): implementada (gravidade+pouso por coluna, pickup ≥0.5s/≤1.2bl empilhando via API existente, Q larga 1 do slot, despawn 300s, clear na troca de mundo; render: bloco = mini-cubo atlas 0.25 (vidro→transparente), plano = quad girando; API `spawn_dropped_item/stack` pro T3); lib 278 + bin 57 (13 novos). Review despachado. Sem smoke visual (T9).
- Task 4: review Approved (sem duplicação no pickup por construção; minors: tunneling em queda terminal, clip de bob ~0.055, doc da API). Fix round 1 despachado: scan do pouso cobrindo o trecho varrido + teste plataforma fina, `ITEM_REST_OFFSET` ≥0.21, doc "pos = centro" nos métodos de spawn.
- Task 4: fix round 1 implementado (`item_ground_top(prev_y)` scan varrido preservando velocidade terminal; `ITEM_MIN_REST_OFFSET=0.13+0.08+0.01` single-source no render; docs de centro nos dois spawns; lib 278 + bin 59). Re-review enxuto despachado.
- Task 4: complete (fix re-review ADDRESSED nos 3 itens, sem breakage).
- Task 6: fix round 2 implementado (rollback simétrico via `rollback_action(has_backup, committed)` tabela-verdade + flags png/model; 59 verdes). Re-review enxuto despachado.
- Task 7 (PlayerSlim no jogo): despachada (entity.rs/menu.rs/main.rs; resolução `(image, slim)` incl. `skin-model.txt` ao lado do `skin.png`).
- Task 7: complete — o subagente caiu no limite de uso a meio caminho; controlador conferiu o disco (slim já implementado: `model_for_player(slim)`, doll slim, `skin-model.txt`, `set_skin_slim`) e fechou o único erro de compilação restante (call site do boot destruturando `(sizes, slim)`). Suíte completa 280 lib + 66 bin verdes. Sem task-7-report.md (escrito tarde demais pelo limite) — evidência nos testes do próprio código.
- Task 1 fix: complete pelo controlador (rampa da ovelha `(40−t+pt)/4`, sweep 28.7→0, mapa de nomes, regra absoluto-vs-delta, `tickCountFloat`, `includeY`, dangling da pausa, ordem do comer; nota "Fix round 1" no relatório).
- Subagentes limitados pelo plano gratuito nesta rodada: trabalho restante segue inline no canal principal.
- Task 3 (mobs): complete pelo controlador inline — `Mob` runtime (nunca salvo), spawn por bioma/luz≥7/anel 20–40/cap 12, gravidade+pouso+passo de 1 bloco, IA Idle/Wander/Graze/Flee/Follow (maçã substitui trigo), dano por clique via ray vs AABB (bloco na frente corta o alcance), flash/knockback/fuga, morte com tombo (tilt de vértices) e remoção, despawn 64 bl. Render: lista de entidades generalizada (F6 + mobs) com pose. **Drops de mob ficaram vazios, documentado**: os itens de carne/pena/lã não existem e criar exigiria a 4ª linha do atlas (tarefa própria). 11 testes novos; 288 lib + 74 bin.
- Task 8 (partículas): complete pelo controlador inline — `Particle{kind Heart|Poof}` com scatter determinístico, gravidade leve, fade e expiração; corações ao alimentar (maçã no mob via `feed_mob`, consome 1), poof na morte; desenho como billboards no passe transparente do atlas com arte placeholder (redstone=pink/stone=cinza) documentada. 1 teste novo; 288 lib + 77 bin.
- Task 5 (mão em 1ª pessoa): complete pelo controlador inline — `swing_timer` no App (LMB/RMB), `hand_swing(t)` com a tabela §6.3, `hand_point` com base da câmera, braço como quad da frente do braço direito da skin (wide/slim), item segurado: bloco = mini-cubo atlas / plano = quad orientado no braço; pipelines: cutout p/ braço (textura do jogador), opaco/transparente p/ item. Aproximações documentadas: braço é quad plano, sem depth-clear separado da vanilla. 2 testes novos; 288 lib + 76 bin.
- Task 2 (pose engine): complete pelo controlador inline — `AnimState` (walk_pos/speed, swing, head_yaw/pitch, age, graze_tick, flap/flap_speed), `pose_at` com as fórmulas da pesquisa §1/§2.1/§3/§4/§5/§6.2 (player com overlay follow, sheep wool espelhada, graze 40t, flap da galinha, WHACK no braço direito), builders `*_posed` mantendo os atuais byte-idênticos com pose vazia. 8 testes novos; suíte 288 lib + 66 bin. Não modelado (documentado no código): drop de 9px do graze (contrato só rotação), offsets de pivô do ataque, speedValue de elytra, ataque de braço esquerdo.
- Task 1 (pesquisa animação): complete — `anim-research-report.md` (398 linhas, tudo etiquetado): fórmulas de caminhada/pose do jogador wide+slim, quadruped trot (pig/cow sem override), graze 40t da ovelha, flap integrator da galinha (sem peck na 1.21.11), swing WHACK 6t, ease de comer pow27, transforms FP de item (generated/handheld/bloco) corroborados pelo pack. Gaps: spear FP, dip smoothing, centring no baking. Verificação despachada.
- Task 1: verificação Needs rework (1 blocker) — rampa superior do graze da ovelha com sinal do `pt` errado no relatório (`(40−t−pt)/4` ⇒ correto `(40−t+pt)/4`, conferido no bytecode pelo verificador). Fix documental despachado (fórmula + direção do comentário + sweep L185 + clarificações: mapa rightArm→right_arm, regra absoluto-vs-delta, definição `tickCountFloat`, `includeY` da galinha, dangling passenger L86, ordem eat §7).
- Task 6: review Approved (garantia cwd=perfil verificada no launch.rs). Fix round 1 despachado: escrita atômica do par via temp+rename, "Abrir pasta" aponta p/ resourcepacks/, `--max-filesize` no curl (minors 1–3 do review).
- Task 6: fix round 1 implementado (temp+backup+rename com rollback, txt como commit marker; botão abre `skin_resourcepacks_dir`; curl.exe + `--max-filesize 2097152`); launcher 57 verdes. Re-review enxuto despachado.
- Task 6: complete (fix round 2 re-review ADDRESSED — rollback simétrico por tabela-verdade; launcher fecha a fatia).
- Task 6: re-review — itens 2/3 ADDRESSED; item 1 (atômico) resta aberto num edge Minor: no primeiro apply (sem `.bak`), falha no rename do txt após commit do PNG deixa PNG órfão (`rollback_pair` só restaura quem tem backup). Fix round 2 despachado (flags de commit por arquivo).
