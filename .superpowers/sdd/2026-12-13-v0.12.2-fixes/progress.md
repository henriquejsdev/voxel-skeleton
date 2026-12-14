# SDD ledger — v0.12.2 (correções básicas, aplicadas pelo controlador)
Base: snapshot v0.12.1-visual-parity (7CF446BF…). Depois deste patch, 1.0 começa.

## Backlog do operador (2026-12-13)
1. Cor do mob ao apanhar ≠ Java → pesquisar e igualar.
2. Livro de receitas ≠ Minecraft (image.png nosso vs image-2.png vanilla).
3. Knockback muito alto → valores do próprio Minecraft.
4. Mão em 1ª pessoa aparecendo demais, deveria ser um pouco mais pra baixo.
5. Modelo 3D dos blocos: um triângulo retângulo com textura bugada numa face (vê-se por dentro), todos os blocos.
6. Na mão o modelo 3D é maior na tela; em 3ª pessoa o item na mão está completamente bugado.

## Feito
- [5] CUBO: face West de ITEM_CUBE_FACES tinha vértice [1,0,1] fora do plano x=0 — triângulos cortando o interior (textura esticada, vê-se por dentro). Corrigido p/ perímetro x=0 + teste item_cube_faces_are_planar_on_their_axis (todas as faces planares no eixo certo).
- [3] KNOCKBACK (jar 1.21.11, walker+disasm): hurtServer passa strength 0.4f; LivingEntity.knockback multiplica (1-resistência=1), horizontal ×0.5 (ldc 2.0), vertical +strength com Math.min(0.4) quando grounded. Novo: Δhoriz = 0.2/tick, vy += 0.4 cap 0.4 grounded (antes: 0.4 horizontal e vy=max(vy,0.4)).
- [1] HURT: duração 0.3s→0.5s (maxHurtTime=10 ticks). Shader: mistura a textura iluminada pro vermelho (1,0,0) pela fração hurt restante (marcador -light.y), com luz/fog normais — antes era vermelho chapado (1,0.25,0.25)*shade sem textura/luz/fog. Base LivingEntityRenderer.getWhiteOverlayProgress=0 (overlay branco é outro efeito, 0x26FFFFFF); o vermelho do hurt vai pela fração hurtTime/maxHurtTime.
- [6] 3ª PESSOA (ItemInHandLayer.submitArmWithItem disasm): cadeia do jar = parte do braço → Rx(-90°)·Ry(180°) → translate(j/16, 0.125, -0.625), j=+1 dir/-1 esq → display §8.2 (bloco [75,45,0] trans [0,2.5,0]px esc. 0.375; flat [0,∓90,±55] trans [0,4,0.5]px esc. 0.85). Antes: posição do ponto da mão + yaw do corpo (item não herdava a pose do braço/swing). Aplicado via player_part_matrix completo.
- [4] MÃO: HAND_ANCHOR y -0.38→-0.46 (direção do operador; jar §8.1 é -0.52 com equipOffset). Braço segue literal do jar.
- [2] LIVRO (menu.rs): painel vanilla — abas laterais (Todos/Ferramentas/Blocos/Sobrevivência/Redstone, glifos procedurais), campo escuro, busca com filtro por nome localizado, toggle "só fabricáveis" (X vermelho), grade 5×4 com moldura clara (fabricável) / vermelha (não fabricável) / branca (selecionada), paginação "n/total" com setas triangulares. Helpers puros recipe_book_visible/recipe_book_pages + 2 testes. Painel 175px (28 abas + 147 vanilla).

## Pendente
- Suíte completa + build release + snapshot v0.12.2 + manifesto/README + commit/push + release GitHub.
- Conferência visual do operador (mão mais baixa, item 3ª pessoa, livro).

## Fechamento (2026-12-13)
- Suites: jogo 312 lib + 134 bin (446), launcher 64 — verdes.
- Snapshot v0.12.2-fixes: sha256 9380F0F777DCB6421F67E5DB7A3C04CFCDE09C394D995CFEF3C3CA7B2BA5D9C4, 29508744 bytes; manifesto verificado (JSON+hash).
- GitHub: commit 773dd6c pushado; release v0.12.2-fixes publicada com exe+SHA256SUMS.txt.
- Conferencia visual final (mao mais baixa, item 3a pessoa, livro) fica com o operador.
- Proxima milestone: 1.0 (mundogen identico Java 1.21.11, cavernas, mobs hostis, otimizacao medida).
