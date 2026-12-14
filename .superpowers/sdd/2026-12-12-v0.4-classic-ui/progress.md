# SDD ledger — plan: docs/superpowers/plans/2026-12-12-v0.4-classic-ui.md
Spec: docs/superpowers/specs/2026-12-12-v0.4-classic-ui-design.md

## Rulings (setup, autoridade total do usuário em 2026-12-12)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado.
- Ruling: **nada de asset da Mojang embutido** — o pedido de "baixar os assets" é atendido
  via resource pack LOCAL do usuário em runtime + sprites de botão opcionais com fallback
  procedural; o snapshot/repo continuam clean-room. Documentado no README da T3.
- Ruling: paralelismo T1∥T2 (menu.rs × main/texture) com `GameMenu::new(..., Option<GuiButtons>)`
  e `gui_buttons_from_pack` pinados no plano; quem aterrissar adapta o call site (1 linha).
- Ruling: mods (OptiFine/Forge/Fabric) e protocolo Java↔Rust continuam por último;
  Multijogador/LAN/Mod Options nas telas são botões desabilitados com tooltip honesto.

## Pre-flight scan

- T1×T2: `GuiButtons`/`gui_buttons_from_pack`/`GameMenu::new` — assinaturas idênticas nos dois briefs.
- T2×T3: sprites vêm de `load_startup_atlas_and_packs` (textura nova) com delegação preservando `load_startup_atlas`.
- T1 internal: sprite ausente em qualquer estado ⇒ `None` total (procedural assume os três).
- T2 internal: escurecimento só em Pausa/Inventário/Morte; Título/Loading sem multiplicador.

Scan clean com os rulings acima. Dispatch T1∥T2.

- Task 2: complete (sem git; texture/main fiação de sprites + pausa 0.55 no terreno, review Approved).
- Task 2: minor (deferred): cor do céu não escurece na pausa (só o terreno) — escalar RGB do céu pelo mesmo fator na próxima passada de main.rs.
- Pós-feedback do usuário (texturas cinza + botões): biome tint no compose (só tiles de pack: grama topo/franja lateral ×#91BD59, folhas ×#48B518, overlay da grama lateral multiplicado; chave do overlay no needed-keys) + 9-slice nos sprites de botão + céu escurecido junto na pausa; suíte 146 lib + 14 bin; smoke do controlador com o zip real do usuário (30.127 entradas): janela em 1,5s, grama verde visível na screenshot `userpack-tint-smoke.png` (workspace v0.3-menus). Snapshot v0.3 reempacotado (59ABE1EB…); T4/fix wave final reconstrói do fonte final de qualquer forma.
- Pós-T2 (pedido do usuário no meio da T3): loader tolera pack com pasta-raiz (zip do GitHub `minecraft-assets-26.4/assets/...`) + filtro needed-keys (só tiles/sprites, sem decodificar 30k PNGs); suíte 141→143 lib. Smoke do controlador com o zip REAL do usuário (30.127 entradas, 434 MB, em `profiles/default/resourcepacks/`): janela responsiva em 3,5s, screenshot `userpack-smoke.png` confere texturas MC (dirt/stone/leaves) no fundo do título. Snapshot reempacotado pelo fix (28F42FF4…); o fechamento da branch reconstrói/recopia do fonte final p/ eliminar corrida com a T3.
- Task 1: complete (sem git; menu.rs botões/sprites/telas clássicas, review Approved).
- Task 1: minor (deferred p/ T3 visual): sprite esticado sem 9-slice em botões estreitos (idioma/acessibilidade), âncora do splash e fit do texto "Acessib." a confirmar nos screenshots; linhas de mundo/slots do inventário seguem widgets egui padrão (trade-off documentado).
- Task 3: complete (sem git; snapshot v0.4.0-classic-ui (CD272B75…) + READMEs + smokes, review Approved).
- Repacote final do controlador: snapshot reconstruído do fonte final (loader wrapper+filter, biome tint, 9-slice) antes do review final — manifesto regenerado (hash/counts/limitações sem tint/9-slice).
- Final review v0.4: With fixes (1 Important: filtro needed-keys mata o fallback `water.png` prometido no manifesto; docs: counts stale no README, instrução de wrapper ultrapassada, footer 0.4.0-menus). Fix wave única despachada com reempacote; resto deferido.
- Final fix wave v0.4: complete (re-review 4/4 ADDRESSED; snapshot E515F84D…). Branch v0.4 fechada; próximo: v0.5 crafting (workspace próprio), sem esperar verificação do usuário (ordem dele).
