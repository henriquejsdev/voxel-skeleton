# LAN audit — v0.35.1 (subagente read-only, 2026-12-14)

Relatório completo de bugs/limitações de LAN. Ordem de correção sugerida:
#1 → #4 → #2/#3 → #5/#7/#9 → #6/#8/#10 → médios → baixos.

## HIGH

1. **[DESYNC] Edits em chunks não-carregados somem silenciosamente; edits pré-join nunca replayados.**
   `World::set_block` false em chunk não-gerado (`world.rs:1205-1222`), braço `Block` descarta (`main.rs:6669-6691`). Cliente entra com terreno-pristina por seed (`main.rs:6792-6801`); toda edição do host pré-join (base construída) é invisível na sessão.
   Fix: snapshot no accept — host envia `chunk_bytes()` (`world.rs:1308`, 98.304 B < cap 1 MB `net.rs:51`) de cada chunk dirty, cliente `put_chunk_bytes()` (`world.rs:1316`); + mapa de edits pendentes com replay pós-`ensure_chunk`.

2. **[LAG] Dreno de luz orçado ainda recomputa/remesha trabalho ilimitado por frame.**
   2 chunks dirty → até 18 targets via `light_targets_for`, BFS sky+block 16×384×16 cada (`world.rs:835+`); `remesh_light_affected` (`main.rs:8946,7593-7611`) remesha tudo síncrono (thread::scope join) sem checagem de tempo.
   Fix: cap ≤4 chunks/frame no remesh (resto pro `mesh_batch`); time-check no loop de recompute.

3. **[LAG] `poll_net` drena tudo; cada `Block` remesha síncrono.**
   mpsc unbounded; `poll_net` (`main.rs:6399-6410`) processa toda a fila. Por `Block`: `remesh_dirty` (`7613-7632`) roda `apply_light_dirty_affected()` completo + até 4 meshes síncronos. Explosão ~100 msgs = freeze de centenas de ms.
   Fix: aplicar todos os `Block` primeiro, remesh da união uma vez; coalescer Pos/MobPose/Breaking (last-wins); cap de eventos/frame (Block só adia, nunca dropa).

4. **[LAG/UX] Join (e disconnect) congelam a UI síncronos.**
   `apply_lan_hello` chama `ensure_area(load_radius)` na main thread dentro de `poll_net` (`main.rs:6800`) ANTES do `set_screen(Loading)` — 169 chunks a rd=5, 1089 a rd=16. Idem disconnect via backdrop efêmero (`main.rs:3811-3814`).
   Fix: remover o `ensure_area` do hello (Loading orçada já gera ao redor de `player.pos`); orçar o backdrop.

5. **[DESYNC] Colisão de item-id entre peers.**
   Ambos `next_item_id: 1` (`main.rs:4536,4771`); dedupe do receiver dropa o item alheio (`6503`), `PickupItem` retain deleta as duas cópias (`6518-6520`).
   Fix: passo 2 nos dois lados; cliente começa em 2 no `apply_lan_hello`.

6. **[DESYNC] Redstone simulado dos dois lados; pistões brigam.**
   Cliente roda `tick_repeaters` (`9299`) e pistões (`8279`); cada `Block` recebido re-dispara `refresh_powered_around` (`6689`). Moves de pistão não-idempotentes; checks usam player local de cada lado.
   Fix: redstone autoritativo no host — gate `tick_repeaters`/pistões em `!is_lan_client`; cliente só recomputa dust/portas pra exibição.

7. **[DESYNC] Sem snapshot de mobs/itens no join.**
   Hello limpa mobs (`6822`); host só manda `MobSpawn` no instante do spawn (`5317-5345`). Mobs pré-existentes invisíveis/intangíveis pro cliente.
   Fix: no accept, burst de `MobSpawn` de todos os mobs vivos + `DropItem` de todos item entities id≠0.

8. **[DESYNC] Delay do repeater nunca sincroniza (nem salva).**
   Side-map `world.rs:454-465`, ausente do save; clique-direito local (`main.rs:8446-8451`); `Block` só carrega block id (`net.rs:105`).
   Fix: `#[serde(default)] aux: u8` em `NetMsg::Block`; sender seta p/ repeater, receiver `set_repeater_delay`+`register_repeater`. (Aproveitar e persistir no save.)

9. **[DESYNC] Cliente aplica dano de mob localmente E reporta — double-apply.**
   `attack_mob` roda `mob_hurt`/morte/rewards no mirror (`main.rs:5504-5568`) e ainda manda `MobHit` (`5551-5559`) que o host reaplica. Mirror pode morrer no cliente (XP/drops duplicados, ids colidindo c/ #5) com o mob vivo no host. Contradiz a nota da v0.33.
   Fix: mob sincronizado (id≠0) no cliente só manda `MobHit`; morte/rewards vêm do host (`MobDespawn`). Vale p/ melee e flechas.

10. **[DESYNC] Relógio (day/time) nunca ressincroniza.**
    Adotado uma vez no Hello (`6811`); cada lado tica local (`8855-8858`); pausa/morte do host congela o relógio dele; `/time set` local.
    Fix: `time_of_day` no `Pos` (serde-default), cliente adota do host; broadcast no `/time`.

## MEDIUM

11. **[LAG] `MAX_DT=0.05` slow-motion sob carga.** Abaixo de 20 fps o movimento integra dt clampado (10 fps = 0,5×) enquanto o mouse é event-driven sem clamp — "input lag severo". Fix: substep no `player.update` com dt real fatiado em ≤0,05.
12. **[LAG] Budgets de mesh/geração só barram o início.** `mesh_batch` paralelo junta síncrono (`8644-8664`); 1 chunk 384 de altura pode estourar a fatia sozinho. Fix: pool persistente + dreno por frame; batch adaptativo em play.
13. **[DESYNC] Dano de explosão só no player local.** `explode()` danifica só `self.player` (`4997-5012`); cliente recebe terreno mas não o golpe; creepers espelhados nunca explodem. Fix: `Explosion{centre,radius}` msg, receiver aplica a mesma fórmula.
14. **[DESYNC] Flechas frame-rate-dependent e meio-sincronizadas.** `step_arrows` fixo 3 substeps + `age+=1/60` por call (`1926-1936`); `ArrowSpawn` do host não reproduz no cliente; flecha de player nunca enviada. Fix: timestep fixo 60 Hz com acumulador; `ArrowSpawn` nas duas direções com flag `from_player`.
15. **[DESYNC] Conteúdo de containers não sincroniza.** Mapa local (`world.rs:241-242`); cliente abre baú do host = cópia vazia própria; quebra derrama só a cópia do quebrador; migração de pistão local. Furnace acesa nunca aparece no cliente.
16. **[ROBUSTNESS] Sem detecção de liveness — sessão zumbi.** Reader retenta timeouts pra sempre (`main.rs:2754`, 10 s `net.rs:44`); `net_send` engole erro de escrita (`6286`). Fix: timestamp do último evento; >15 s silêncio → `Gone`.
17. **[DESYNC] Pressure plates travam desligadas.** Cada lado só sabe dos próprios pés (`9143-9189`); release do peer desliga plate sob o player local. Fix: estado derivado das duas células.
18. **[DESYNC/UX] Sair pro título não encerra a sessão LAN.** `ExitToTitle` (`7038-7045`) não toca no net; `Bye` nunca enviado. Fix: mandar `Bye` + cleanup `Gone` nas saídas.
19. **[DESYNC] Void-fall respawn ignora spawn do host.** `respawn_if_fallen` (`603-610`) usa `spawn_position(world)` (scan de grama na origem, `572`) em vez de `spawn_pos` do hello.
20. **[UX/ROBUSTNESS] Mismatch de protocolo invisível por 10 s.** Só chat (`6780-6790`), deadline segue armado. Fix: `set_mp_status` + limpar deadline/rx/writer na hora.
21. **[ROBUSTNESS] Hello tardio sequestra load singleplayer.** `connect_lan` troca `net_rx` sem cancelar tentativa anterior (`6367-6393`); nenhum load limpa estado net pendente. Fix: limpar no load/criação/voltar-ao-título; hello só em telas MP/Loading.
22. **[ROBUSTNESS] `allow_cheats=false` cosmético em creative.** `can_use_cheats()=allow_cheats||creative` (`6070`) → cliente em mundo creative do host ganha `/tp`, `/time`, `/give` locais. Aceitável LAN-trust; não afirmar enforcement.

## LOW

23. **[UX] Falantes do chat indistinguíveis** — `<Player>`/`<Jogador>` hardcoded (`6098-6102`). Fix: campo de nome no Hello/opções.
24. **[UX] Restos da tela multiplayer** — clique na linha só preenche endereço (sem duplo-clique join, `menu.rs:4069-4072`); Edit/Delete desabilitados permanentes; servidores adicionados não persistem; player-count do discovery descartado (`net.rs:284`).
25. **[COSMETIC] Gaps de pose remota** — `Pos` sem flying/sprinting/airborne (`net.rs:73-93`); mirrors de mob snapam a 10 Hz sem interp (`6568-6576`); pitch em degraus; teleporte interpola atravessando o mapa; sem hurt-flash sincronizado.
26. **[ROBUSTNESS] `try_clone().expect`** nas threads de accept/connect (`6310`,`6377`) — panic mata a thread calado, host anuncia com listener morto. Fix: mapear pra `ConnectFailed`.
27. **[ROBUSTNESS] Dano confiado sem validação** — `Hit`/`MobHit` sem range/cooldown; `MobHit` negativo cura via `mob_hurt`. Risco aceito de LAN-trust; anotado.
28. **[PERF minor]** `lock+encode+write_all` por mensagem (`6282-6289`) — N+1 syscalls/100 ms; `held_item` aloca String canônica por Pos. Ok até dezenas de mobs.
29. **[DESYNC cosmetic]** `feed_mob` cura o mirror no cliente sem sync; expiração de botão depende do timer de quem pressionou (`9302-9327`) → peer desconectado = botão travado ligado; física de drop diverge por lado → corridas raras de pickup.
30. **[UX]** Disconnect descarta inventário da sessão em silêncio; host precisa reabrir LAN manual após peer sair (listener morre no accept único, `6306-6319`); segundo cliente pré-accept espera o deadline de 10 s.
31. **[CRASH: limpo no fio]** Nenhum panic por dado de rede (`from_id`→Air, cap de frame, JSON inválido skipado, stage clampado). Superfícies restantes: `join().expect` dos mesh workers (`7587`,`8662`) se o mesher panicar, e #26.

## Verificado correto — não re-litigar

- Framing length-prefix JSON, buffering parcial, resync, skip de JSON inválido c/ testes (`net.rs:316-348,350-655`); `TCP_NODELAY` + timeouts limitados; deadline de Hello (`8827-8851`).
- Contrato do Hello: gate de protocolo, seed+flat+gamemode+difficulty+time+spawn+pos adotados antes da geração (`6780-6819`); terreno por seed determinístico.
- Cobertura de broadcast `Block`: place/break (+par de porta), toggles, candles/alavancas/botões, plates, expiração de botão, pistões via `set_block_synced`, flips de repeater, portas/dust por energia, explosões. Exceções = #1/#6/#8/#15.
- Autoridade de mobs: host simula, cliente espelha sem AI local (`5193-5238`); ciclo `MobSpawn`/`MobDespawn` incl. vanish; drops single-sided na quebra; `PickupItem` nas duas direções.
- Interpolação do player remoto (smoothstep, arco menor de yaw, fase de caminhada, crouch eased); mira PvP usa pose interpolada com folga; imunidade creative da vítima no `Hit`.
- Cliente entra pela Loading com gates orçados (`8915-8966`) — lag restante é custo DENTRO dos budgets (#2/#3/#11/#12).
- Discovery: responder só no host, stop por alive-flag; scan só na tela MP, 3 s; cliente nunca sobe responder.
- Cleanup de disconnect: `Gone` limpa writer/rx/remoto/deadline nos dois papéis, ghost removido no host, cliente → backdrop efêmero + Title; `ConnectFailed` visível; strings bilíngues.
- Weather/dimensões não existem — n/a.
