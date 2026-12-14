# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.8-models.md
Spec: docs/superpowers/specs/2026-12-13-v0.7-models-design.md (+ adendo de pesquisa)
Dados-fonte: .superpowers/sdd/2026-12-13-v0.7-models/model-research-report.md (25/25 blocos resolvidos nos JSONs locais)

## Rulings (setup)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado.
- Ruling: **nada de JSON/PNG de modelo copiado pro repo** — loader lê o pack local em runtime; fallback = formas no código com as dimensões pesquisadas. Rename: esta fatia é a v0.8 (a GUI de pack virou v0.7).
- Ruling: rotação de elemento só múltiplos de 90° aplicados (outros ângulos ignorados com log uma vez por bloco no load); faces com textura não resolvida caem pro tile atual do bloco.
- Ruling: paralelismo T1∥T2∥T3 (model.rs+resourcepack × block/texture × mesher — disjuntos; estruturas pinadas no plano/briefs).

## Pre-flight scan

- T1×T3: `ResolvedModel`/`ModelElement`/`ModelFace`/`ModelDir` são a fronteira — assinaturas idênticas nos dois briefs.
- T1×T4: `load_pack_models` (resourcepack) + `resolve_block_model`/`fallback_elements` (model) consumidos no boot/reload do main.
- T2×T3: tiles 44–47 e correções de `Block::tile` são dados p/ o fallback do mesher (busca reversa em `TILE_PATHS`).
- T3 internal: `build_chunk_mesh` delega com mapa vazio (testes v0.1–v0.6 intactos); saves intactos (ids não mudam).

Scan clean com os rulings acima. Dispatch T1∥T2∥T3.
- Task 2: complete (sem git; block.rs/texture.rs tiles 44–47 + correções de face, review Approved).
- Task 2 → T4: `Item::icon_tile` da Bancada usa Face::North (lateral 17) — trocar p/ West (frente 18) na integração final; minors de teste (compose fileira 44–47 sem tint, distinctness 45×46) deferidos.
- Task 1: review Needs fixes — miolo do cacto fallback com laterais coplanares aos braços (z-fighting); decisão do integrador: forma literal da pesquisa (el0 cheio 0–16 só Down/Up, braços laterais sem cullface) + ajustar expectativa de contagem no teste do mesher. Fix round 1 despachado.
- Task 1: complete após fix round 1 (re-review ADDRESSED; cacto = 36 verts exatos; suíte lib 234).
- Task 3: complete (sem git; mesher por elementos, review Approved; reconciliações documentadas: tile dual-form, UV inset half-texel, cláusula same-kind no cullface). Minors p/ T4: semântica literal de cullface em modelo de pack (flag fallback-only), teste glass–glass 60, cache de fallback_elements no mesher.
- Task 4 (integração main.rs) aguarda a T1 da v0.9 liberar o main.rs (ela toca o arquivo só p/ compilar) — despachar em seguida, incluindo ícone da bancada West (frente 18).
- Task 4: implementada (boot/reload com `load_pack_models`+resolve por bloco, 2 call sites com modelos, remesh no reload, container sprites fiados, ícone West tile 18); cargo build/test verdes (lib 236 + bin 25), smoke título+mundo 24s com screenshot, sem pack no disco (fallback exercitado; resolução real coberta por testes de lib). Review despachado.
- Task 4: review Approved (minors deferidos: discovery dupla no boot, teto hardcoded 0..=24, nome de teste stale). Branch v0.8 fechada no código; o snapshot próprio ficou superseded — as mudanças da v0.9 pousaram na mesma árvore, então o próximo snapshot (v0.9.0-gui) fecha as duas fatias.
