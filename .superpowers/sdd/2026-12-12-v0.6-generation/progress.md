# SDD ledger — plan: docs/superpowers/plans/2026-12-12-v0.6-generation.md
Spec: docs/superpowers/specs/2026-12-12-v0.6-generation-design.md
Dados-fonte: .superpowers/sdd/2026-12-12-v0.6-research/jar-worldgen-report.md §7 (jar local 1.21.11, só leitura de JSONs de dados)

## Rulings (setup, autonomia do usuário)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado no fim.
- Ruling: altura do mundo NÃO muda (64); bandas do vanilla −64…319 são remapeadas por
  landmarks (mar em 30, deepslate ≤11) — saves v0.2–v0.5 abrem intactos; chunks novos geram com a receita nova.
- Ruling: drops de minério com contagens fixas (cobre 3, lápis 6, redstone 4) documentadas
  como simplificação; fornalha/lingotes ficam p/ v0.7 junto da fundição.
- Ruling: paralelismo T1∥T2∥T3 (block/texture × inventory × world — disjuntos; contratos de id/tile/item pinados no plano).

## Pre-flight scan

- T1×T2: ids 13–24 (T1) são consumidos por `break_drops`/`tool_speed_for` (T2); `icon_tile` 36–43 (T2) aponta p/ tiles que a T1 desenha no atlas 48.
- T1×T3: blocos novos usados na geração (superfície/minérios) — nomes exatos pinados no plano.
- T2×T3: drops não dependem da geração; T3 só coloca blocos.
- T3 internal: `height_at` intocado (biomas não movem o terreno); ores antes das árvores; saves antigos: chunks salvos não são regenerados.

Scan clean com os rulings acima. Dispatch T1∥T2∥T3.
- Task 3 fix round 2 (do re-review): gate da esmeralda `h≥44` é inalcançável (`height_at` máx. real 43; scan de 25M colunas: ≥40 ≈0,7%); baixar p/ `h≥40` mantendo E=2.0+abort, recalibrar bound e adicionar teste positivo de engajamento em chunk de montanha.
- Roadmap (pedido do usuário, 2026-12-13): **v0.8 = mobs** — passivos primeiro (porco/vaca/ovelha/galinha: modelos em caixas no código, texturas do pack local em runtime c/ fallback procedural, IA de vagar, drops de comida/couro/lã), hostis na sequência (zumbi/esqueleto/creeper/aranha: spawn noturno, perseguição/ataque). Assets conferidos no zip do usuário: 982 texturas em `textures/entity/` (pig 15, cow 12, chicken 8, zombie 64, creeper 4, skeleton 9, spider 5) e 0 JSONs em `models/entity/` (modelos de mob são código no jar — dimensões/UVs viram pesquisa p/ a spec da v0.8).
- Task 1: complete (sem git; blocos 13–24 + atlas 256×48, review Approved).
- Task 1: minor (deferred): short name `snowy_grass` inferido (só canonical pinado); derive `Hash` aditivo em Block (usado nos testes da T3 — manter); tiles filler 36–47 magenta opacos (sentinela inofensiva); sem teste direto de compose p/ tile 35 (fileira 2) — adicionar na T4/final.
- Task 2: complete (sem git; itens de minério + drops/speeds estendidos, review Approved).
- Task 2: minor (deferred): simplificação Deepslate→si mesmo sem comentário no braço do drop; conjunto da picareta duplicado 3× em inventory.rs (helper único na próxima passada); pins negativos SnowyGrass/Cactus fora das tabelas speed/correct.
- Task 4: complete (sem git; integração mínima main/menu/resourcepack asserts, suíte 205+20 verde, review Approved).
- Task 4: minor (deferred): teste de save no main cobre só 7/12 blocos novos (roundtrip canônico da T2 cobre todos); rótulo SnowyGrass = "Snow Block" consistente com canonical/tile (aceito).
- Task 3: complete após fix rounds 1–2 (densidade de minérios calibrada por linha + gate da esmeralda h≥40 ENGANDO de verdade — 6 blocos no chunk de montanha, 0 no spawn; re-review limpo).
- Task 3: review Needs fixes — Critical: raridade da esmeralda destruída (20,8/chunk vs mecanismo de raridade por ar do vanilla); Important: cobre 85% do máximo e gold_extra quente. Fix round 1 despachado: gate de montanha (h≥44) + E da esmeralda cortado, escala por linha no cobre (×0,3) e gold_extra (×0,25), bounds de contagem nos testes, comentário do band-clip.
