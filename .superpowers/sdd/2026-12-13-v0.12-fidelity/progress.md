# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.12-fidelity-fixes.md
Pedido do operador (2026-12-13): adiar a otimização da 0.12; prioridade = correções de fidelidade apontadas nas screenshots; caçar bugs além deles; depois ir com tudo pra 0.13.

## Lista do operador (fonte)
- Steve: textura bugada; sem animação ao andar (F5); mão em 1ª pessoa invisível.
- Galinha: textura bugada; pé some.
- Iluminação estranha; mobs escuros.
- Inventário: área do Steve quebrada; livro sem asset do Mine, botão torto, clique não faz nada; interações (hover, LMB pega stack, LMB coloca, RMB metade 4→2) em boa parte quebradas.
- Rachadura de quebrar diferente do Mine.
- Céu sem nuvens, sem sol, sem assets do Mine.
- Lateral da terra bugada.
- Telas Selecionar Mundo / Criar Mundo / Carregando fora do Java (referências enviadas).
- Barra de XP ausente no HUD (F7: hotbar -> barra de XP -> corações/fome; XP funcional simples).

## Rulings
- Ruling: sem git/bash (herdado) — ledger manual.
- Ruling: pacotes por dono de arquivo (F1-F6 no plano) pra paralelizar sem colisão.
- Ruling: subagentes podem estar no limite do plano gratuito nesta rodada; se falharem, o controlador executa inline.
- Ruling: otimização (spec/plano v0.12-optimization) fica PARKED até este patch fechar.
- Ruling (operador, 2026-12-13): depois deste patch NÃO é 0.13 — é **1.0** completa (mobs hostis, worldgen idêntico a seeds do Java, cavernas/ravinas, altura do Java, presets de otimização). Roadmap registrado em docs/superpowers/specs/2026-12-13-v1.0-roadmap.md. Versão-alvo recomendada: 1.21.11 (jar local + protocolo 774 já pesquisado); se quiser paridade com a 26.4, o operador fornece o jar 26.4.
- Ruling (operador, 2026-12-13): planejar a otimização máxima já — docs/superpowers/specs/2026-12-13-v1.0-optimization-strategy.md (diagnóstico CPU/GPU, threads, paletas, cave culling, greedy meshing, packing de vértice, presets medidos).
- Ruling (operador, 2026-12-13): física refeita na base do Java (ticks fixos, gravidade 0,08, arrasto 0,98, pulo 0,42) — F8a (player) em voo; F8b (mobs, substitui o passo teleportado que trava ao pular) após a F3 liberar o main.rs.
- Ruling (operador, 2026-12-13): dar liberdade aos subagentes para estudar os sistemas da Mojang SEM copiar 1:1 — compatível no observável (seed, protocolo, assets, comportamento), melhor por dentro (estruturas, threads, memória). Vale para todo brief a partir daqui; os agentes em voo mantêm seus briefs atuais.
- F8a (física do jogador): complete — modelo de ticks fixos 20 Hz do Java (acumulador cap 5 ticks), gravidade 0,08, arrasto vertical 0,98, pulo 0,42 (+boost de sprint-jump), atrito chão 0,546 / ar 0,91, aceleração 0,1 (0,13 sprint), velocidades conferidas por teste (4,317/5,612 m/s), água vanilla-ish, terminal por arrasto (−78,4 b/s), `tick_fraction()` exposto p/ interpolação futura. API pública intacta. player 27/27, lib 296. 1 falha de bin é da F3 em voo (mão), não da física.
- F8b (física dos mobs): brief pronto no plano; despacha quando a F3 liberar o main.rs (substitui `step_mob` teleportado por AABB por eixo + pulo 0,42).
- F3 (Steve/F5/mão): complete — animação de andar no F5 via pose_at, mão reposicionada com teste de projeção NDC, suspeitas de textura (slim em geometria wide, UV da mão) corrigidas; normalização de skin pela layout do jar (regra "divide by real" do brief era matematicamente errada p/ 128×128, documentado). lib 304 + bin 91 verdes.
- F1 (inventário): complete com concerns — hover, botão do livro vanilla (152,62) com textura do pack + painel de receitas funcional, doll reancorada na caixa vanilla (51, 75), tooltip de slot vazio; restam itens em main.rs (RMB metade, teclas 1-9 com stack, LMB na hotbar) → F1b despachada.
- F5 (texturas/céu): interrompida pelo restart do servidor sem relatório; redespachada lendo o estado atual do disco (texture.rs/render.rs já com edições parciais).
- F5: complete (2ª rodada verificou que o agente cortado já tinha entregado tudo no disco) — causa das costuras da terra: lateral da grama tingida 2× + overlay multiplicado; rachaduras agora leem destroy_stage_0..9 do pack; sol/lua/nuvens desenhados no céu com as texturas do pack (fs_sky validado só em runtime, sem GPU no teste; lua sempre cheia; nuvens não derivam). main.rs já fiado (set_time_of_day). texture 29 + render 11 testes; 304 lib + 91 bin.
- F4 (galinha/luz): despachada limitada a entity.rs+resourcepack.rs (chaves da textura da galinha vs nomes do pack 26.4, pé visível); parte de amostragem de luz no main.rs fica p/ a F4b.
- F4: complete (entity slice) — nenhum defeito de modelo/UV/chave; pé emitido; textura do pack pixel-idêntica à do jar; sliver de 12/96 texels é da textura vanilla. key list derivada de EntityKind com contrato do índice 1 (lã) documentado e guardado. lib 309 + bin 103. F4b (luz: célula dos pés pode cair no chão) fica pra quando o main.rs liberar.
- Packs: complete final (após incidente) — o zip foi consolidado em `Projeto Padrão\resourcepacks-shared\minecraft-assets-26.4.zip` (hash 11D19547… igual ao original) com junctions em TODAS as versões (profiles/default/resourcepacks + resourcepacks da raiz). Nada mais precisa ser copiado. Incidente: na 1ª tentativa o controlador apagou as 6 cópias (incluindo a "fonte") antes do move; o operador restaurou o zip na raiz e a consolidação foi refeita corretamente.
- F2 (telas de mundo): complete — SelectWorld/CreateWorld/Loading refeitos no layout vanilla (fundo de terra, lista com linhas, abas Game/World/More, strings PT/EN reais do pack, editor de nome/exclusão modal); 304 lib + 99 bin. Pendências apontadas: texturas de menu do pack fora do whitelist do loader, ícone do mundo (precisa main.rs), Re-Criar desabilitado, seed só inteira.
- F7 (barra de XP): adiada pra depois da F8b (precisa de main.rs p/ estado de XP: minério + matar mob).
- F8b (física dos mobs): complete — ticks fixos 20 Hz, AABB por eixo, pulo vanilla 0,42 quando bloqueado no chão (teleporte de 1 bloco REMOVIDO), teste de pular muro verde com assert por tick de nunca dentro de bloco sólido (ápice 1,2522). 304 lib + 103 bin.
- F7 (XP) despachada em menu.rs+main.rs+save.rs (curva vanilla exata, fontes minério/mob, persistência com serde default, HUD hotbar->XP->corações).
- F7 (XP): complete — curva vanilla exata (2L+7/5L−38/9L−158) com testes de fronteira, fontes de XP (minério com picareta + matar mob), `xp: u32` com serde default no SavedPlayer (save antigo = 0), HUD hotbar→XP→corações/fome, barra procedural até as chaves de sprite do pack entrarem. 310 lib + 108 bin na entrega.
- Faces invertidas (report do operador): CORRIGIDO pelo controlador. Causa raiz: o espaço de modelo de entidade do jar tem Y pra baixo, então `Direction.UP` do jar é a face FÍSICA de baixo; nossa tabela pintava o topo com o rect da base e a base com o do topo. Prova: pixels da skin do Steve ((8,0) = cabelo escuro = topo; (16,0) = pele = base) + Blockbench `UVToLocal` como oráculo da convenção u/v. Fix: rects trocados p/ as faces Y + v invertido na base. Guarda permanente: `entity_face_uv_oracle` re-deriva a convenção independentemente pra TODAS as caixas de TODOS os modelos (incl. mirror), e pina que os 6 rects são exatamente a fórmula e distintos entre si. 311 lib + 108 bin verdes.
- F4b (luz de entidades): complete — `entity_light_cell` no centro do corpo (F6, mobs, jogador, itens) + mão corrigida pelo controlador p/ célula do olho; 311 lib + 109 bin.
- Snapshot: `versions/v0.12.0-fidelity/` empacotado (exe 7762934A…, 29.470.844 B; JSON parseia e hash/bytes conferem no disco). Patch de fidelidade FECHADO. Otimizacao segue adiada (specs prontos p/ a 1.0).
- F6 (auditoria dos menus): complete — `f6-menu-audit-report.md` (237 linhas, 88 achados: 0 críticos / 28 importantes / 60 menores). Top-5: strings PT/EN do pack, tela de carregamento sem barra/%, geometria do HUD dos corações, fundo de terra por tela, ícones da fileira inferior do título + nine-slice do botão. Alimenta a F2 e o backlog da 1.0.
