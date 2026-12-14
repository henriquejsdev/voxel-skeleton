# SDD ledger — plan: docs/superpowers/plans/2026-12-12-v0.3-classic-menus.md
Spec: docs/superpowers/specs/2026-12-12-v0.3-classic-menus-design.md

## Rulings (setup, autoridade total delegada pelo usuário em 2026-12-12)

- Ruling: sem git/bash (herdado) — ledger/briefs manuais, workspace preservado no fim.
- Ruling: escopo da v0.3 = menus clássicos + criativo/dificuldades/opções reais;
  mods (OptiFine/Forge/Fabric) e protocolo Java↔Rust explicitamente por último;
  launcher sem mudança de código nesta fatia (só consome o manifesto novo).
- Ruling: paralelismo T1∥T2 (save/survival × menu — arquivos disjuntos, contratos
  fixados no plano), T3 sequencial (main.rs), T4 verificação/snapshot.

## Pre-flight scan

- T1×T3: campos novos do meta + `WorldSummary.game_mode/difficulty/allow_cheats` consumidos pelo main (boot/loading/criativo) e pelo título (lista).
- T1×T2: menu exibe `WorldSummary` com os campos novos como strings — sem depender dos enums da T1 em tempo de compilação além dos nomes de campo fixados no plano.
- T2×T3: contratos `Screen::{SelectWorld,CreateWorld,Loading}`, `MenuAction::{NewWorld{..},DeleteWorld,RenameWorld{..},SetDifficulty(String),OptionsChanged(GameOptions)}`, `MenuUiState::{options, loading, creative, show_autosave_toast, in_world}` — definidos no plano, implementados nos dois lados.
- T3×T4: smokes dependem do título/seleção/carregamento reais no binário.
- T1 internal: metas antigas (v1 sem campos) fazem parse com defaults; `difficulty` no meta é String canônica (conversão no main).
- T2 internal: `GameOptions.sensitivity` é multiplicador (0.5–2.5); a migração do formato rad/px antigo mora na T3.

Scan clean com os rulings acima. Dispatch T1∥T2.

- Task 1: complete (sem git; save.rs modos/meta + survival.rs dificuldades, lib 139, review Approved).
- Task 1 → T3: em Pacífica, `add_exhaustion` fora do tick ainda drena transitoriamente entre frames (tick reseta a cada frame — ordem eventos→tick no loop resolve; guard opcional no add_exhaustion se o integrador quiser o lock estrito). Binário só recompila na T3 (literais Survival/WorldMeta no main).
- Task 2: complete (sem git; menu.rs telas clássicas, build+testes verdes, review Approved).
- Task 2 → T3 (dos Important do review): (a) sincronizar dificuldade atual via novo campo `difficulty` no MenuUiState (ou setter) alimentado pelo meta — boot direto não pode exibir Normal p/ mundo Hard; (b) `WorldSummary.name` deve ser o display name (`meta.name`, fallback pasta) — corrigir em save.rs::list_worlds; (c) rename: capturar `rename_target` e derivar `has_selection` da lista filtrada visível; mensagem de nome inválido condizente com o slugify; payload Criativo normaliza dificuldade no main ao persistir ("normal").
- Task 3: complete (sem git; main/menu/save integração, 139 lib + 11 bin, review Approved).
- Task 3: minor (deferred): SetDifficulty no Criativo persiste string não-normalizada até o próximo load (normaliza no load; guard de 1 linha na próxima passada); toast usa o relógio do autosave (falso "Salvando…" ≤2s pós-loading/falha) — separar anchor de last-success; bobbing congela no pico do seno ao parar/respawnar; completion do Loading centrada no spawn (save longe do spawn entra com streaming do entorno do jogador).
- Task 3: complete (sem git; integração main/menu/save, 139 lib + 11 bin, review Approved).
- Task 4: complete (sem git; snapshot v0.3.0-menus + READMEs, smokes, review Approved).
- Follow-up pós-T4 (decisão do controlador): defeito Important do review da T4 — HUD 3D (hotbar+crosshair) desenhado atrás das telas de menu; corrigir ANTES do review final (gate do passe HUD por `screen().is_none()`, reempacotar snapshot + regenerar manifesto, rescreenshot título/opções).
- Follow-up HUD: complete (show_hud gate + highlight gate, snapshot reempacotado E4C80DBE…, smokes título/opções limpos e HUD normal em jogo; roadmap do README ainda cita o fix como futuro — stale de docs p/ triagem final).
- Final review v0.3: With fixes (0 Critical; 2 Important): brilho >1.0 capado pelo clamp do renderer (slider 0.5–2.0 sem efeito acima de 1.0 ao meio-dia) + README com mapping errado do default; toast de autosave falso após loading/falha (um timestamp só p/ relógio e toast). Fix wave única despachada (+ remover linha stale do roadmap); resto deferido p/ v0.4 com triggers.
- Final fix wave v0.3: complete (re-review 4/4 ADDRESSED; snapshot reempacotado 7AD811AE…, 27.951.406 B).
- Fechamento v0.3: controlador reexecutou as suítes (jogo 139+14, launcher 45 — verdes). Workspace preservado (sem git).
