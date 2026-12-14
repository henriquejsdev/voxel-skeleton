# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.10-engine-models.md
Spec: docs/superpowers/specs/2026-12-13-v0.10-engine-models-design.md

## Rulings (setup)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado.
- Ruling: JAva-faithful em luz/AO/fog (sem shadow map dinâmico — o Java não tem); constantes não extraíveis do jar local vão documentadas como forma conhecida.
- Ruling: luz é derivada do terreno (save antigo recalcula no load; formato de bloco intacto).
- Ruling: mobs funcionais ficam pra 0.11 — aqui só sistema de modelos + preview F6.
- Ruling: skin com prioridade pack > `skin.png` solto (exe-dir, depois cwd) > Steve pintado.

## Pre-flight scan

- T2×T4: AO entra no `Vertex.shade`; `light` novo é um campo só, adicionado na T4 em todos os construtores (render.rs HUD/crack = [1,1]).
- T3×T4: `light_at` (world) é consumido pelo mesher na T4; ordem de relight nos hooks de edição é da T3.
- T6×T7×T5×T9: todos em menu.rs (+fiação main) — série, um por vez; T8 em render/entity/main roda em paralelo às de menu depois da T4.
- T1 alimenta T6 (regiões da skin) e T8 (caixas/UVs) — pesquisa primeiro, código depois.

Scan clean com os rulings acima. Pesquisa (T1) despachada já, em paralelo à fix wave da 0.9.
- Task 1 (pesquisa): complete — `entity-models-report.md` (34 KB, 264 linhas): player wide+slim, pig/cow/sheep(+wool)/chicken e variantes cold/warm extraídos do bytecode do jar 1.21.11 (parser próprio, sem JDK) + inventário do pack 26.4; gaps etiquetados (ColdChicken dx=0 literal, mooshroom unverified, anim_runtime fora de escopo, pack renomeia texturas → UVs normalizados pelo texture_size do jar). Smoke visual de orientação fica pra T8.
- Task 7 (ícones 3D de bloco): despachada (menu.rs+main.rs fiação do mapa de modelos); T6 (skin) em seguida sobre o menu.rs liberado.
- Task 7: implementada (`set_block_models` boot+reload, projeção yaw −30°/pitch 30° documentada, `epaint::Mesh` com painter's algorithm a partir dos elementos resolvidos/fallback, itens não-bloco seguem sprite; lib 255 + bin 28 verdes, testes de projeção 2/2). Review despachado.
- Task 7: review Approved (ângulos julgados vanilla-fiéis; cursor-stack 3D consistente). Fix round 1 despachado: skip de culling pra blocos não-opacos no ícone (vidro/água mostram faces de fundo) + `project_model_box` fora de cfg(test). Minor deferidos: hotbar sem sprite segue flat no render.rs (follow-up), custo por frame dos ícones.
- Task 7: fix round 1 implementado (culling só pra opacos `menu.rs:3329`; `project_model_box` em produção, bound analítico; block_icon 3/3, build limpo). Re-review enxuto despachado.
- Task 7: complete (fix re-review ADDRESSED; resíduo Minor: ordem far→near do vidro só por leitura — screenshot da T10 confere).
- Task 4: implementada (Vertex.light amostrado por célula, curva pow-1.5 sem double-darken via params.x só dentro do lvl, fog seco/submerso por uniforms, hook `apply_light_dirty()` antes de malhar, assert AO ×0.65; lib 260 + bin 31 verdes; smoke título 18 s sem click no mundo). Review despachado.
- Task 6 (skin): despachada em recorte sem main.rs (menu.rs doll + keys no loader + helper de carga); fiação boot/reload de ~6 linhas fica pro integrador após o review da T4.
- Task 4: review Approved (curve anchors ok, fs_hud split elogiado; look in-world fica pro smoke da T10). Fix round 1 despachado: remesh dos chunks vizinhos cuja luz mudou no drain (faixa de borda com luz velha) — `apply_light_dirty` retorna afetados, main remalha os que têm malha.
- Task 4: fix round 1 implementado (`apply_light_dirty_affected()` só chunks com sky_light alterada, compare no write-back; `remesh_light_affected` loaded∩has_mesh nos dois pontos de drain; lib 263 + bin 34). Re-review enxuto despachado; fiação da skin (T6) em seguida.
- Task 4: complete (fix re-review ADDRESSED, sem breakage).
- Task 6 wiring: despachada (só main.rs — boot/reload `skin_from_pack` + fallback `skin.png` no disco, snippet do relatório da T6).
- Task 6 (skin, recorte menu/loader): implementada (keys entity/player/* incl. wide/steve, `skin_from_pack`/`set_skin`, doll texturizado por região da pesquisa §5 wide-only, fallback pintado sem skin; bin 34 + resourcepack 23 verdes; main.rs intocado — snippet de fiação no relatório). Review despachado.
- Task 6 (recorte): review Approved (36 rects batem com §5; HD fix verificado; minors: orientação/espelho só no smoke T10, teste de rects 8/36, lista de keys duplicada, âncora stale no snippet, nota 64×32 só no relatório).
- Task 6 wiring: implementada pelo próprio autor da T6 (main.rs: import + `skin_from_pack`/fallback-arquivo no boot 2871/2890 e reload 1466/1477, via `set_skin`); conferido pelo controlador nos 2 sites; lib 263 + bin 34 verdes. Minors de hardening da skin (tabela 36 rects, doc 64×32, keys dedup) deferidos pra passada única pós-F3.
- Task 5 (F3 debug): implementada (DebugInfo + overlay pintada com minigráfico de frametime 120 samples, F3 com guard de tela, custo zero com overlay fechada; convenção yaw0=+Z ⇒ 0°sul/90°leste 8-ventos; lib 263 + bin 36). Review despachado. Sem smoke visual (fica pra T10).
- Task 5: review Approved (yaw conferido no player.rs; minors: ring O(1) sempre ligado, fps 0 até 1ª janela — ambos teóricos/aceitos, painel sem clamp em tela minúscula pro smoke da T10).
- Task 9 (limite de chunks): despachada (range 2..=16 alvo, medição no teto obrigatória no relatório).
- Task 9: implementada (range 2..=16, default 5 preservado, saves antigos passam; teto real estava em render.rs `draw_radius.clamp(3,8)` — corrigido lá, main.rs intocado); smoke release@16: completo ~45 s, F3 1225/1089 estável, 288 MB flat, 82,8 s sem crash (~9–10 fps parado); lib 263 + bin 37. Review despachado.
- Task 9: review Approved (consts únicas menu.rs:77-79, nenhum segundo cap em main/world por grep+aritmética 1225 chunks; default real é 10 — o "5" do relatório estava errado, sem efeito). Task 8 (entidades+F6) despachada; F5 (Task 11) em seguida sobre o sistema.
- Task 8 (entidades): implementada (entity.rs novo com tabelas §3/§4/§6/§7 literais incl. lã deformada, `build_entity_mesh` pivô+yaw+origem nos pés, cache de textura por espécie no render com fallback tingido, F6 cicla preview à frente; keys de entidade no loader; lib 277 + bin 39). Review despachado. Sem screenshot F6 ao vivo (smoke T10).
- Task 8: review Approved (tabelas conferem byte a byte; minors debug-only). Riders incorporados à T11: ordem de draw (entidades antes dos transparentes), doc da armadilha sheep no builder combinado, teste yaw-90 de verdade.
- Task 11 (F5 perspectiva + modelo do jogador em 3ª): despachada.
- Task 11: implementada (ciclo F5 1ª→trás→frente ephemeral, câmera dist 4.0 encurtada por voxel em passos 0.25, bob só em 1ª, PlayerWide §5 no mundo em 3ª com skin do cache de entidades boot+reload, riders a/b/c da T8 inclusos); lib 278 + bin 43. Review despachado.
- Task 11: review Needs fixes — **Critical**: overlays transparentes da skin pintam preto sólido (pipeline opaco sem discard de alpha; verificado no PNG do jar: chapéu/jaqueta/calças 100% alpha-0 RGB preto). Fix round 1 despachado: pipeline cutout (alpha<0.5 discard) pras entidades/jogador + teste do branch pack da skin + asserts das partes restantes + gating de tela da câmera em 3ª.
- Task 11: fix round 1 implementado (`fs_main_cutout` discard alpha<0.5 + `pipeline_entity_cutout` só preview/jogador, posição entre opacos/transparentes mantida, chunks intocados; gating de câmera alinhado; testes de prioridade da skin e asserts §5 por índice; lib 278 + bin 44). **Prova visual PASS**: screenshot real em selfie F5×2 com pack do usuário — rosto visível, sem cascas pretas. Re-review enxuto despachado.
- Task 11: complete (fix re-review ADDRESSED nos 4 itens; revisor leu o PNG da selfie em primeira mão). Branch 0.10 fechada no código — só falta a T10 (snapshot). Minors/carried p/ T10 smoke: fs_main_cutout duplicado (drift futuro), screenshot F6 ainda não capturado, look in-world de caverna/fog.
- Task 10 (snapshot): DONE — `versions/v0.10.0-engine/` hash `AAC08D11…` (29,374,102 B) conferido pelo controlador no disco contra o relatório; suítes re-confirmadas (278+44+45); smokes c/d/e/f/g capturados, fog parcial, AO de caverna não capturado (honesto); default de render distance real = 5 (`default_render_distance()`, menu.rs:622 — manifesto/README corretos). Resíduo: footer do título ainda lê `0.9.0-gui` → fix+reempacote despachado. Branch 0.10 FECHADA.
- Footer fix: complete — literal `0.10.0-engine` (menu.rs:2313-2314), snapshot reempacotado `0E449613…` (mesmos 29,374,102 B), smoke de título lê o footer novo. 0.10 fechada de vez; próxima: 0.11 (Batch A em voo).
- Hardening da skin (minors do review da T6): despachado em paralelo (tabela 36 rects, doc 64×32, dedup das keys via const pub).
- Hardening: implementado (teste tabela 36 rects + retention slim pasta/zip; `SKIN_TEXTURE_KEYS` pub único em resourcepack.rs com re-export em menu.rs; doc 64×32; lib 278 + bin 43). Re-review enxuto despachado.
- Hardening: complete (re-review ADDRESSED nos 3 itens, sem breakage).
- Pedido do usuário: F5 perspectiva — brief da Task 11 escrito (ciclo 1ª→3ª atrás→3ª frente, modelo do jogador em 3ª via sistema da T8).
- Pedido novo do usuário: F5 alternar perspectiva (1ª → 3ª atrás → 3ª frente/selfie). Vira Task 11 no plano, colada no sistema de entidades (modelo do jogador visível em 3ª pessoa).
- Task 4 (luz por vértice + fog + hook apply_light_dirty): despachada (main.rs liberado pela T7).
- Task 2 (AO): implementada (mesher.rs; tabela ×0.45/0.65/0.8/1.0, flip por soma com empate mantendo diagonal legacy — byte-idêntico em isolado); mesher 26/26 verdes sem atualizar asserts legacy. Review despachado.
- Task 2: review Approved. Fix round 1 despachado: regra vanilla ambos-os-lados-sólidos ⇒ ×0.45 (quina côncava em L) + assert de AO em face lateral. Minors deferidos: AO de face topo-only nos testes, perf de 12 lookups/face.
- Task 2: fix round 1 implementado (both-sides ⇒ 0.45 em `ao_multiplier`; quina SE recomputada com flip invertido 1.45<1.60; teste east-face novo c0=0.36; mesher 27/27). Re-review enxuto despachado.
- Task 2: complete (fix re-review ADDRESSED; resíduo Minor: assert do fallthrough ×0.65 — adicionar na T4 que já mexe no mesher).
- Task 3 (luz do céu): implementada (world.rs; arrays sky/block por chunk, seed de coluna + BFS −1 recompute completo nos chunks afetados, `light_at`/`block_light_at`, relight deferido via `apply_light_dirty()`/`take_light_dirty()`); world 33/33, lib 254 verdes. Hook no main.rs fica p/ a T4 (integrador). Review despachado.
- Task 3: review Approved (engine correta incl. inflow cross-chunk; minors = força de teste/doc). Fix round 1 despachado: teste 2-chunk exato através da borda x=15/16, assert exato atrás do pilar (=9), doc forte no `take_light_dirty` (hook correto é o `apply_light_dirty`).
- Task 3: fix round 1 implementado (teste borda exato 14/10, variante parede cai pra 9; pilar exato source 14/pillar 12/behind 9; docs de não-convergência; world 34/34). Re-review enxuto despachado.
- Task 3: complete (fix re-review ADDRESSED nos 3 minors, sem breakage; perf do apply em 5×5 fica p/ profiling da T4).
