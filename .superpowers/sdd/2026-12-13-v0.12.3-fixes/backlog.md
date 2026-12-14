# Backlog de paridade com o Minecraft (inventário do que ainda falta)
Mantido pelo controlador. Ordem = prioridade sugerida, não obrigação.

## Base técnica / engine
- [ ] Projeção da mão fixa 70° (feita na 0.12.3 via uniform buffer próprio)
- [ ] Meshing em threads / fila de malhas (otimização)
- [ ] Frustum culling de chunks refinado + draw calls por seção
- [ ] Presets de desempenho (gráficos: rápido/luxo — entity shadows, mipmaps)
- [ ] Sons/música (motor de áudio wgpu/rodio ou similar) + sons de bloco/passos
- [ ] Rebind de teclas

## Mundo / geração (1.0)
- [ ] Altura -64..319 (hoje limitada), limites iguais ao Java
- [ ] Worldgen idêntico por seed (1.21.11): clima/biomas exatos, terreno, cavernas, desfiladeiros, minérios por distribuição Java
- [ ] Todos os biomas (hoje: 6 terrestres + oceano)
- [ ] Estruturas: vilas, templos, fortalezas, mansões, ocean monuments, stronghold, trial chambers
- [ ] Tipos de mundo: plano (superflat presets), debug, mundo grande de biomas
- [ ] Árvores/vegetação por bioma completas, lagos, praias, rios
- [ ] Clima (chuva/neve/trovão), ciclo completo, bosses de tempo

## Blocos / itens (famílias)
- [ ] Escadas, lajes, cercas, muros, portões, portas, alçapões, botões, alavancas, placas
- [ ] Famílias de madeira completas (8 madeiras × variantes)
- [ ] Pedras trabalhadas: tijolos de pedra, variantes musgosas, polidas, rachadas
- [ ] Lã colorida (16 cores), vidro colorido, concreto/pó de concreto, terracota
- [ ] Abóbora/melancia/livros/feno/glowstone/quartzo/púrpura/end stone/obsidiana/prismarine/purpur
- [ ] Cultivos (trigo, cenoura, batata, beterraba, cana, cacau, melancia/abóbora no chão)
- [ ] Fornalha/fumegador/altifalante? (fornalha, bigorna, mesa de encantamento, estande de cerveja, suporte de armadura, baú, caixas shulker)
- [ ] Redstone: pó, tocha, repetidor, comparador, pistão, observador, dispensador, trilhos
- [ ] TNT + explosões, fogo, lava fluindo, água fluindo (fluidos com fluxo)
- [ ] Escadas de mão, andaimes, ferrovias/vagões, barcos
- [ ] Itens: espadas/arcos/flechas/tridente/escudo, armaduras completas, ferramentas diamante/netherite, baldes, anzóis, mapas, bússola/relógio, tesoura, isqueiro, barco, carrinho, bundle, poções, enchant books
- [ ] Encantamentos (mesa de encantamento + bigorna + níveis)
- [ ] Alquimia (suporte de cerveja + poções + efeito)

## Mobs / entidades
- [ ] Hostis: zumbi, esqueleto, aranha, creeper, enderman, bruxa, slime, magma, blaze, ghast, wither skeleton, guardião, shulker, vindicator/pillager, ravager, warden
- [ ] Neutros: abelha, cavalo/burro/mula/llama, golfinho, raposa, cabra, panda, urso polar, tartaruga, lula, morcego
- [ ] Drops completos de mob (carne, pena, lã, couro, osso/flecha, pólvora, pérola do ender...)
- [ ] Reprodução/criação de animais, domar (cachorro/gato), montaria (cavalo/barco)
- [ ] Aldeões + comércio (job sites, troca por esmeraldas)
- [ ] Bosses: Ender Dragon, Wither; dimensões: Nether, End (portais, obsidiana, glowstone, soul sand, nether fortress, bastion, chorus, purpur, end city, shulker boxes, elytra)
- [ ] Itens-espalhados com física/mescla (feito), molduras/pinturas, estandes de armadura

## Sistemas
- [ ] Criativo completo: inventário criativo com abas + busca (todos os blocos/itens)
- [ ] Sobrevivência completa: fome/vida já existem; armadura reduz dano, queda, afogamento, veneno/efeitos de status jun... (efeitos: velocidade/força/regeneração/veneno/lentidão etc.)
- [ ] Combate: espadas/arcos/escudo bloqueando, crítico sprint, knockback enchant
- [ ] Chat: histórico, comandos (/gamemode, /tp, /give, /time, /weather, /setblock, /summon, /kill, /msg...), cores/formatação, links
- [ ] LAN local (Rust<->Rust): hospedar mundo, entrar por IP, sincronizar blocos/jogadores/chat; depois Java<->Rust (protocolo 774/1.21.11) por último
- [ ] Multiplayer tela de servidores (adicionar/excluir servidor, ping)
- [ ] Progressos (advancements) + Estatísticas (telas do menu de pausa que hoje são "em breve")
- [ ] Feedback/Report (telas do pausa hoje "em breve")
- [ ] Mapas (item mapa + tela), pinturas, banners com padrões, escudos com estandartes
- [ ] Servidor dedicado? (fora de escopo por ora)
- [ ] Save: regiões/arquivos iguais ao Java? (compat de mundo é meta 1.0 — decidir)

## Telas / HUD (1:1)
- [ ] Pausa sem caixa (0.12.3), Opções 2 colunas (0.12.3), livro com sprites do pack (0.12.3)
- [ ] Ícones de armadura/offhand vazios no inventário (silhuetas vanilla)
- [ ] Tela de carregamento com barra de progresso real por chunk
- [ ] Tela de morte com overlay vermelho + placar
- [ ] F3 debug completo (real Minecraft debug screen)
- [ ] Toasts (receita desbloqueada, etc.)
