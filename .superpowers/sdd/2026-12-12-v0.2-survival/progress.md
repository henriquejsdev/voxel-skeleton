# SDD ledger — plan: docs/superpowers/plans/2026-12-12-v0.2-survival-saved-world.md
Spec: docs/superpowers/specs/2026-12-12-v0.2-survival-saved-world-design.md

## Rulings (setup)

- Ruling: sem git/bash (ambiente herdado da v0.1/launcher) — ledger/briefs/relatórios manuais, reviews sobre arquivos; workspace preservado no fim.
- Ruling: paralelismo máximo nas fases independentes (pedido do usuário):
  T1–T4 do núcleo em paralelo (arquivos disjuntos; único ponto comum é
  `src/lib.rs` com 1 linha `pub mod` por tarefa — edição pontual relendo o
  arquivo, merge conferido pelo controlador), T5∥T6 idem (`player.rs`/`render.rs`).
- Ruling: condição de entrada vinda do review final do launcher — antes de o jogo
  consumir envs `VOXEL_*` de settings/mundo, o launcher limpa as chaves herdadas
  do próprio processo (env_remove) e o profile dir deixa de ser lossy; entra na T9.
- Ruling: desvios conscientes da v0.2 (documentados na spec): tempo de quebra à mão
  para todos os blocos (`ceil(hardness×30)`, sem ferramentas até a v0.3), morte mantém
  inventário, quebrar adiciona direto ao inventário (sem entidades de item), sem comida.

## Pre-flight scan

Pairs sharing files/interfaces:
- T1×T7: `save_dirty_chunks`/`load_chunk_into`/`WorldMeta` + dirty API do World — consumidos no boot/autosave da T7.
- T1×T8: `list_worlds`/`WorldSummary` alimentam a tela de título; `SavedPlayer.inventory` (nomes canônicos) ↔ `Inventory` da T3 via `to_saved/from_saved`.
- T2×T7: `Survival::{add_exhaustion,damage,tick,can_sprint,fall_damage_for}` — números fixos no plano (wiki).
- T3×T7: `Inventory::{add_block→sobra, take_selected, selected_stack, swap_slots}` — hotbar sincroniza por `selected`.
- T4×T7: `break_seconds_hand` alimenta o progresso de quebra; `Bedrock ⇒ None` mantém o guard da v0.1.
- T5×T7: `PlayerEvents` + `input.sprint` + `player.sprinting` (FOV) — assinatura de `update` muda; único chamador é o main.
- T6×T7/T8: `set_daylight/set_sky_color/set_crack/set_draw_radius` — setters novos, firma de `draw` inalterada exceto o céu via setter.
- T7×T8: máquina de estados do main; T8 cria `menu.rs` e edita o main DEPOIS da T7 (sequencial de propósito).
- T8×T9: launcher lê `meta.json` (formato T1) e seta `VOXEL_WORLD`; jogo lê a env na T7.
- lib.rs (T1/T2/T3): 1 linha cada (`save`, `survival`, `inventory`) — merge conferido.
- Cargo.toml: só T1 (serde) no lote paralelo; egui* só na T8.

Scan clean com os rulings acima. Dispatch T1–T4 em paralelo.

- Task 2: review Approved. Ruling do controlador (emenda ao brief/spec): regen NÃO drena
  recursos com vida cheia — adicionar gate `health < 20.0` nos dois ramos do tick (+ parar
  ao atingir o teto no meio do tick) com testes de vida cheia; fix despachado ao implementador
  da T2 antes da integração (T7). Custo se errado: nenhum — wiki Java só regenera com HP faltando.
- Task 2: minor (deferred): descarte do resto de dt ao cair a condição no meio do tick + timer compartilhado entre ramos — negligível a dt de frame.
- Task 4: complete (sem git; durezas em block.rs, review Approved; suíte lib 115 verde reportada pela T4).
- Task 4: minor (deferred): `break_ticks_hand` usa wildcard (variante futura com hardness 0/−1 viraria quebrável calada) — enumerar variantes quando block.rs for tocado; assert de consistência só cobre os 9 quebráveis.
- Task 3: review Needs fixes — Important: `from_saved` preserva count >64 (viola o teto global; propaga no save/load); Minor: `take_selected` com count 0 cunha um bloco. Fix round 1 despachado ao implementador original (clamp no load + zero-count ⇒ None + testes de regressão).
- Task 1: complete (sem git; save.rs + dirty/bytes no World + serde, review Approved).
- Task 1 → T7 (obrigatório): (a) gate de versão em `load_meta` (`version != SAVE_FORMAT_VERSION ⇒ None` + teste 999) antes do boot consumir metas; (b) `save_dirty_chunks` SEMPRE antes de `ensure_area` no loop (evicção descarta edits sujos); doc-comment no `ensure_area` se tocar o arquivo.
- Task 1: minor (deferred): writes não-atômicos (crash no meio do autosave trunca .bin/meta) — hardening temp+rename futuro; teste que muta env VOXEL_WORLDS_DIR (race teórica futura).
- Task 2: complete após fix (gate de vida cheia ADDRESSED no re-review; 19 testes filtrados verdes). Residual pré-existente: overshoot fracional no teto de HP (19.8 HP paga saturação cheia) — cosmético, deferred.
- Task 3: fix round 1 aplicado (clamp no load + zero-count None, 17 testes); re-review enxuto despachado.
- Task 3: complete após fix (re-review: Important e Minor ADDRESSED, sem breakage novo).
- Task 6: complete (sem git; render.rs dia/rachaduras, build+129 testes, review Approved).
- Task 6 → T7 (decisão): rachadura/ícones da hotbar herdam o brilho do dia (shader compartilhado) — aceito na v0.2 porque o piso de luz é 0.18; entry point separado só se o smoke noturno incomodar.
- Task 5: complete (sem git; player.rs sprint/eventos, 18 testes player, review Approved).
- Task 5 → T7: precificar pulo com prioridade sprint (nunca somar); distância do frame de colisão não conta (aceito); respawn via `Player::new`; dano de queda só via fórmula com limiar (pulo normal emite ~1.3).
- Task 7: complete (sem git; main/save gate/world doc, 130 lib + 6 bin, review Approved).
- Task 7: minor (deferred): respawn não limpa input preso (Ctrl/W/LMB) nem usa spawn_pos no void — centralizar reset na T8 junto das telas; Esc só solta cursor (T8 vira pausa com reset); refund de place pode cair noutro slot; quebrar com inventário cheio perde o item (pré-check futuro); chunks velhos sobrevivem a meta inválida (seed nova híbrida); selected não persiste no schema; tiles do HUD fixos até T8.
- Task 8: complete (sem git; menu.rs + main rewired + egui 0.31.1 alinhado aceito, 130+6 testes, review Approved).
- Task 8: minor (deferred): ContinueSelected não força save (autosave cobre; 1-linha se quiser); NewWorld com nome do mundo atual/morto não passa pelo branch de respawn do Load; ScaleFactorChanged não forwardado; list_worlds lido do disco por frame no título; options.json parcial cai pra defaults; save-doomed roda sob telas (exceção deliberada).
- Task 8 desvio aceito pelo controlador: egui 0.29.1 fixa wgpu 22 e não compila com o wgpu 24 do jogo (provado por build) → usado egui/egui-wgpu/egui-winit 0.31.1 alinhados, superfície `Screen`/`MenuAction` inalterada. Alinhamento de versão vence o pin após verificação do reviewer.
- Decisão do usuário (2026-12-12): separação launcher×jogo — mundos/opções de jogo moram nos menus do MineRust (T8); launcher fica com configurações próprias (idioma, RAM, comportamento ao iniciar: manter/minimizar/fechar) + seletor de perfil compacto. T9 do plano reescrita nesse desenho (spec/plano atualizados); condição de entrada de envs herdadas absorvida na T9 (remoção das chaves `VOXEL_*` próprias antes do spawn).
- Task 9: complete (sem git; launcher settings/env-scrub/UI, 45 testes, review Approved).
- Task 9: minor (deferred): strings fixas de integridade/hint e status dinâmicos fora do `t()` (PT); RAM/on_launch valem em memória antes do Salvar (brief-compliant); aritmética de snap da RAM duplicada em app.rs.
- Task 9: complete (sem git; launcher settings/env-scrub/UI, 45 testes, review Approved).
- Task 10: complete (sem git; snapshot v0.2.0-survival + launcher.exe reempacotado, smokes com 26 screenshots, review Approved; hashes reconferidos pelo reviewer).
- Task 10: minor (deferred): relatório da T10 confunde paleta fixa do HUD com o stack inicial de tábuas (screenshot não prova o kit) — wording, não produto; datas UTC-3 no título e footer PT sob EN já conhecidos.
- Final review v0.2: With fixes (0 Critical; 6 Important): HUD hotbar desconectado do inventário real; Continuar do título abre `default` e não o mais recente; scrub do launcher omite `VOXEL_WORLDS_DIR`; meta inválida gera mundo híbrido e sobrescreve; README com ranges errados de FOV/render; FOV de sprint fixo em 85 (quebra com base ≠75). Fix wave única despachada (inclui NewWorld-with-dead 1-linha e docs/typos); resto do backlog deferido p/ v0.3 com triggers no review.
- Final fix wave v0.2: complete (re-review 9/9 ADDRESSED, sem breakage novo; jogo 130+8, launcher 45, ambos exes reempacotados).
- Fechamento v0.2: controlador reexecutou as duas suítes (verdes) e corrigiu a linha stale da hotbar no README raiz (docs-only). Workspace preservado (sem git, mesmo motivo).
