# SDD ledger — plan: docs/superpowers/plans/2026-12-12-v0.5-crafting.md
Spec: docs/superpowers/specs/2026-12-12-v0.5-crafting-design.md

## Rulings (setup, autonomia do usuário 2026-12-13)

- Ruling: clean-room mantido — receitas/regras vêm de pesquisa pública (wiki) e são
  reimplementadas como tabelas/módulos Rust próprios; nada de código ou assets do jar
  copiado/embutido. Packs do usuário seguem runtime-only (ex.: pacote 26.4 já testado).
- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado no fim.
- Ruling: paralelismo T1∥T2∥T3 (arquivos disjuntos; só a T3 toca `lib.rs` com 1 linha);
  T4 integração sequencial; T5 verificação/snapshot.
- Ruling: geração estilo Java (biomas/minérios) fica p/ v0.6 — v0.5 prova a progressão
  madeira→pedra só com os blocos atuais; fornalha/fundição dependem dos minérios da v0.6.

## Pre-flight scan

- T1×T4: `Item`/`ItemStack`/`Inventory` (add_item/take_selected/decrement_selected/damage_selected_tool/to_saved/from_saved) são a fronteira do loop e do menu.
- T1×save: `SavedStack.durability` default ⇒ saves v0.2 legíveis; nomes de bloco antigos mapeiam p/ `Item::Block`.
- T2×T1: `Item::icon_tile` (T1) aponta p/ tiles 13–21 que a T2 desenha no atlas 256×32; `Block::CraftingTable` (id 12) usado por receitas (T3) e drops (T1).
- T3×T4: `match_recipe`/`consume_recipe` sobre `&[Option<ItemStack>]` — o menu monta a grade a partir dos slots de crafting.
- T2 internal: `atlas_uv` vira grade 16×2 — tiles 0–12 mantêm UVs equivalentes (fileira 0), tint da v0.4 inalterado.
- Binário quebra na T1/T2 até a T4 (call sites de inventário/HUD) — esperado e documentado; `cargo test --lib` é o portão das tarefas de núcleo.

Scan clean com os rulings acima. Dispatch T1∥T2∥T3.

- Task 3: complete (sem git; crafting.rs matcher, 20 testes, review Approved).
- Task 2: complete (sem git; CraftingTable + atlas 256×32, review Approved).
- Task 2: minor (deferred): sem teste direto de compose na fileira 1 (tile ≥16 via pack); fixture de override legado é 32×8, não 256×16; `crafting_base_pixel` duplica as tábuas do tile 4 e o `16` de colunas se repete — cleanup na próxima passada em texture.rs.
- Task 3: minor (deferred): sem teste direto de consume em machado espelhado (mapeamento de índice só coberto indiretamente) nem negativo de flip vertical — adicionar na próxima passada em crafting.rs.
- Núcleo T1/T2: binário quebra até a T4 (call sites antigos no main + match exaustivo do menu p/ CraftingTable) — esperado; 2 asserts de dimensão 256×16 em resourcepack.rs (da expansão do atlas da T2) entram no ajuste da T4.
- Task 4: review Needs fixes — Important: na troca de mundo, `save_all()` roda antes de `return_cursor_and_grid()`, que devolve pilhas no inventário descartado em seguida (itens somem ou migram de mundo); Minor: rotas de respawn não tentam o retorno. Fix round 1 despachado (reordenar nos 3 sítios de troca, espelhando ExitToTitle; tentativa de retorno no Respawn).
- Task 4: complete após fix round 1 (re-review: Important+Minor ADDRESSED, sem breakage novo).
- Task 4: out-of-scope registrado — excluir o mundo carregado devolve o cursor no inventário descartado (pilhas somem com o mundo; homeless migram p/ o efêmero).
- Task 5: complete (sem git; asserts 256×32 + snapshot v0.5.0-crafting + README, smokes com craft sintético persistido, review Approved).
- Final fix wave v0.5: complete (re-review 5/5 ADDRESSED; durabilidade visível, pré-check de inventário cheio, troca de ferramenta reseta a quebra; snapshot reempacotado A64C01D2…).
- Fechamento v0.5: controlador reexecutou as suítes (jogo 193+20, launcher 45 — verdes). Workspace preservado (sem git). Próximo: v0.6 geração (workspace próprio), sem esperar verificação do usuário.

- Pesquisa jar (subagente dedicado): jar local oficial `1.21.11` (protocolo 774, world 4671) em `.minecraft\versions\1.21.11\` — só leitura de dados (receitas/worldgen/biomas/damage_type), nada copiado pro repo. Achados p/ v0.6: minérios por feature (veio/tentativas/faixa Y/hospedeiro — ferro 90+10+10, diamante 4 variantes no fundo, carvão 30 alto), biomas com temperatura (plains 0.8, desert 2.0, forest 0.7, snowy 0.0, taiga 0.25; água #3F76E4), receitas 1470 no jar (pré-calculado → iron tier/fornalha/fundição são o próximo degrau natural). Decisões adiadas p/ v0.6: remapeamento de Y (nosso CHUNK_Y=64 vs vanilla −64..319 — comprimir faixas, não expandir altura de uma vez) e versão-alvo do protocolo (1.21.11/774 local vs 767 antigo) só na fatia final, conforme o servidor que o usuário rodar. Relatório: `jar-analysis-report.md` neste workspace.
