# Voxel Skeleton (Rust)

Esqueleto de jogo voxel em Rust — mundo cúbico gerado proceduralmente,
primeira pessoa, com quebra/colocação de blocos sensível a ferramentas, **sobrevivência** (vida,
fome, sprint, inventário), **geração por biomas com minérios** (v0.6: 6 biomas terrestres +
oceano, superfície por bioma, 8 minérios em bandas remapeadas, deepslate, árvores por bioma e
cactos, com drops de minério), **crafting 2×2/3×3** (mesa de trabalho,
ferramentas de madeira/pedra com durabilidade e maçã para comer),
**menus clássicos estilo Java fiéis** (título
com splash, selecionar/criar mundo, carregamento com barra, pausa
completa na ordem de referência e opções multipáginas — com **botões
vanilla** procedurais e **sprites de botão de GUI opcionais vindos de
resource pack local**), **modo criativo**, **dificuldades**,
**mundos salvos em disco**, suporte a resource packs no esquema do
Minecraft (texturas de bloco/itens + sprites de botão + **sprites de
HUD**, nesta fatia), **modelos element-based de bloco** lidos dos JSONs
do pack com fallback procedural por forma — incluindo o **cacto em
3 caixas** (v0.8) — e tela **Resource Packs** nas Opções com
**liga/desliga e ordem aplicados em runtime, sem reiniciar o jogo**
(v0.7). A **v0.9** ancora corações/fome **logo acima da hotbar** (sprite
ou procedural), redesenha inventário/bancada sobre painel estilo GUI
de container na geometria vanilla (painel claro fiel; ver limitação
das texturas `gui/container/*` abaixo), torna o **sprint confiável**
(Ctrl esquerdo/direito + double-tap de 350 ms) e adiciona **agachar**
(Shift andando: 1,31 m/s, altura 1,5, proteção de borda), água do pack
tingida pela cor do bioma (`#3F76E4`) e opções com sliders/títulos
pintados estilo vanilla. A **v0.10** (engine + modelos) adiciona **AO por
vértice** (com a regra vanilla dos dois lados), **luz do céu propagada
0–15** com luz por vértice e curva do dia, **fog** seco/submerso estilo
Java, o **jogador montado da skin** no inventário (pack `entity/player/*`
→ `skin.png` solto → bonequinho pintado), **ícones 3D de blocos** na
hotbar/inventário/cursor, o **sistema de modelos de entidade**
(porco/vaca/ovelha/galinha temperados, preview estático com **F6**),
perspectiva com **F5** (1ª → 3ª atrás → 3ª frente, com o modelo do
jogador no mundo), o overlay de debug com **F3** e distância de
renderização **2–16** (padrão 5; o teto 16 é opt-in e pesado).
Versão atual do snapshot: `v1.1.26` (ver `versions/v1.1.26/manifest.json`) - tela de acessibilidade 1:1 com o `AccessibilityOptionsScreen` do jar: as 24 opcoes na ordem exata (narrador, legendas, alto contraste, desfoque do menu, opacidades do texto/chat, espacamento, atraso, notificacoes, balanco da camera, efeitos de tela/FOV/escuridao, brilho, relampagos, panorama, splash, atalho do narrador, carrinho, contorno) com balanco da camera e efeitos de FOV funcionando e o resto desabilitado no lugar; o Balanco da Camera saiu do video (no jar ele mora aqui); antes disso `v1.1.25` - tela de video 1:1 com o `VideoSettingsScreen` do jar: tres grupos com cabecalhos (Tela/Qualidade/Preferencias) e as 22 linhas na ordem exata do jar em duas colunas, com as opcoes que temos funcionando (FPS maximo em slider 0-260, VSync, escala da interface, tela cheia, brilho, graficos, distancia de renderizacao, autosalvamento, balanco da camera) e as demais desabilitadas no lugar do jar; antes disso `v1.1.24` - escala de resolução interna: no adaptador de software (WARP) o mundo e a mao renderizam em metade da resolução num alvo offscreen e um passe de blit (triangulo fullscreen, amostragem nearest) amplia para a superficie - 1/4 do trabalho de fragmento; em GPU real a escala e 1 e o caminho e identico ao anterior; antes disso `v1.1.23` - lote duplo: tartaruga (casco duplo + plastrao, nadadeiras traseiras/dianteiras, 128x64) e golfinho (corpo com barbatana dorsal, nadadeiras laterais, cauda com ponta e cabeca com nariz, 64x64), com ovos de invocacao, texturas, hitbox, vida e poses; tolerancia do teste de pes das entidades passa a 0.1 bloco (geometria rotacionada do jar); balanco da camera reduzido a 25% (enjoo) e a opcao Balanco da Camera no menu desliga tudo; no WARP o AO some e o teto de particulas cai para 256; antes disso `v1.1.22` - icone no exe (assets/icon.ico gerado + windres no build.rs linkando o .res nos binarios) e perfil economico no adaptador de software WARP (distancia de render limitada a 4 chunks, sem fabulous/clouds: menos RAM de chunks e menos carga de CPU); antes disso `v1.1.21` - papagaio adicionado com o modelo do `ParrotModel` do jar (32x32: corpo inclinado, cauda, asas, cabeca com bico/crista e pernas), ovo de invocacao, textura, hitbox, vida, queda de penas e asas batendo; antes disso `v1.1.20` - texturas de mobs: aliases do pack 26.4 para o morcego (`entity/bat/bat.png`) e o coelho (`entity/rabbit/rabbit_white.png`), que caíam na textura procedural; auditoria de todos os 34 caminhos de textura contra o pack e o jar; antes disso `v1.1.19` - cabra adicionada com o modelo do `GoatModel` do jar (64x64: cabeca com orelhas, barba, chifres e focinho inclinado, corpo duplo e quatro patas), ovo de invocacao, textura, hitbox, vida e caminhada; antes disso `v1.1.18` - urso polar adicionado com o modelo do `PolarBearModel` do jar (128x64: cabeca com boca e orelhas, corpo duplo inclinado, patas traseiras/dianteiras), ovo de invocacao, textura, hitbox, vida e caminhada; antes disso `v1.1.17` - lula adicionada com o modelo do `SquidModel` do jar (64x32: corpo inflado 0.02 e oito tentaculos em anel de raio 5, cada um com seu yaw), ovo de invocacao, textura, hitbox, vida e onda nos tentaculos; antes disso `v1.1.16` - abelha adicionada com o modelo do `BeeModel` do jar (64x64: corpo com ferrão e antenas, asas planas inclinadas, 3 pares de pernas), asas vibrando na animação, ovo de invocação, textura, hitbox e vida; teste de UV de entidade passa a aceitar placas de espessura zero (asas/orelhas) no oráculo de faces; antes disso `v1.1.15` - morcego adicionado com o modelo do `BatModel` do jar (32x32: cabeca com orelhas, corpo, asas com pontas, pes) e asas batendo na animacao, ovo de invocacao, textura, hitbox e vida; antes disso `v1.1.14` - coelho adicionado com o modelo do `RabbitModel` do jar (64x32: cabeca com orelhas e focinho, corpo inclinado, patas dianteiras/traseiras com os pes opostos, cauda), ovo de invocacao, textura, hitbox, vida e animacao; antes disso `v1.1.13` - raposa adicionada com o modelo do `FoxModel` do jar (48x32: cabeca com orelhas e focinho, corpo inclinado, quatro patas, cauda), ovo de invocacao, textura, hitbox, vida e animacao; antes disso `v1.1.12` - ordem do inventário criativo igual ao registro do jar: os blocos entram na ordem de declaração da classe `Blocks` (1142 entradas extraídas do mapeamento oficial, `src/block_order.rs`), em vez de blocos escritos à mão primeiro e gerados depois; antes disso `v1.1.11` - icone de item plano: blocos cujo contorno inteiro tem no maximo 1 px de altura (redstone, trilhos, placas de pressao) desenham o sprite plano do atlas em vez do modelo 3D achatado que sumia; antes disso `v1.1.10` - vilager e golem de ferro adicionados com modelos transcritos do jar (`VillagerModel` 64x64 com chapeu inflado, nariz e maca cruzada; `IronGolemModel` 128x128 com cabeca, corpo 18x12x11, bracos de 30 e pernas), ovos de invocacao, texturas, hitbox, vida e quedas próprias; antes disso `v1.1.9` - lobo adicionado (modelo do `WolfModel` do jar: cabeca com orelhas e focinho, corpo e juba inclinados, 4 patas, cauda) com ovo de invocacao, textura, tamanho de hitbox, vida e animacao de caminhada proprios; antes disso `v1.1.8` - modelo do zumbi refeito com a geometria exata do `HumanoidModel`/`ZombieModel` do jar (bracos 4x12x4 com caixa em x=-3 e pivo -5,2,0; pernas em +-1.9), redstone e trilho com colisao/contorno planos (antes eram cubo solido inteiro), entrada duplicada de redstone removida do criativo e o item Redstone passa a colocar o fio; antes disso `v1.1.7` - placas: editor de texto (4 linhas), texto por posicao salvo no mundo, rotacao guardada e aplicada no mesh (modelo gira em Y como o SignRenderer), troca para wall sign ao clicar na parede, remocao do texto ao quebrar; crash do item na mao de blocos gerados acimo do teto antigo de 1024 corrigido (cache por id agora cobre BLOCK_COUNT); antes disso `v1.1.6` - inventario criativo com as 12 abas do vanilla na geometria do jar (7 em cima: construcao, coloridos, naturais, funcionais, redstone, busca a direita; 6 embaixo: ferramentas, combate, comida, ingredientes, ovos, operador), tiras 26x32 em y-28 / y+132 como o `CreativeModeInventoryScreen`, icones por aba e itens agrupados por categoria; junto, o flag de item dos blocos gerados passa a ler `assets/minecraft/items/` do 1.21.11 (872 blocos gerados com item, era 235); antes disso `v1.1.5` - bob da camera na formula exata do `GameRenderer.bobView`: o roll de 3° gira no eixo Z (antes girava no X) e o pitch de 5° no eixo X (antes no Y), na ordem do jar (translate, roll, pitch), com a amplitude do `bob` sem gate de chao/agua/voo como no Java; antes disso `v1.1.4` - estados de bloco de ponta a ponta: tabelas de estado por bloco gerado (props do jar completos), mesher, colisao e raycast por estado, colocacao vanilla (escada com shape de canto, slab com merge duplo, cerca/parede/vidraca conectando, porta com dobradica e metade de cima, cama com cabeca, alcapao, botao, tocha de parede, tronco por eixo, placa) e refresh dos vizinhos ao colocar/quebrar; antes disso `v1.1.3` - registro de blocos do jar: os 1168 blockstates entram como Block::Other(u16) gerado (1019 blocos novos, 235 com item no criativo), atlas dobrado pra 2048 tiles com 636 texturas novas - la, carpete, cama, escada, slab, cerca, folhas, troncos, mudas e tabuas incluidos; antes disso `v1.1.2` — abas do inventario criativo na geometria exata do Java 1.21.11 (tiras 26x32 fora do painel, busca right-aligned em x = 195 - 27*(7-h) + 1, icone do rect da aba; painel 195x136, busca 80x9 com tab_item_search, scrollbar e tooltips ja existentes); antes disso `v1.1.1` — IA no criativo corrigida (mobs nao perseguem mais jogador criativo; creeper desarma), knockback na formula do jar (metade da velocidade + 0.4 na direcao oposta, 0.4 pra cima so no chao) e barra de carregamento maior/grossa; antes disso `v1.1.0` — fidelidade de menu: tela de titulo 1:1 com o Java 1.21.11 (escala de GUI vanilla com opcao Auto/1..N persistida no options.json, logo + edition + splash com a formula do gkm, botoes 200x20 incluindo Minecraft Realms, linha Options/Sair com icones quadrados de idioma e acessibilidade, credito e versao embaixo), strings de idioma e splashes lidos do pack em runtime; fix de namespace nos campos de ruido do density graph (8 testes de mundo falhando) e perfil de teste otimizado; antes disso `v1.0.0-beta.6.21` — sync completa com servidor Java: formatos outbound exatos do jar (chat sem checksum com bitset de 20 bits, use_item_on com cursor f32 + 2 bools, dig START/STOP/ABORT pelos estágios de quebra — eram os kicks ao quebrar/colocar/chatear), yaw/pitch em graus com conversão de sinal, gamemode do login aplicado (creative_slot só em criativo), players Java espelhados e renderizados com interpolação, chat de entrada parseado (player_chat + nomes do player_info + componentes translate com %s); no voxel-server, NBT do system_chat com nome de tamanho certo (fecha o crash do Java ao entrar); antes disso `v1.0.0-beta.6.20` — play login do servidor Java corrigido: game mode e previous game mode são um único byte cada (varint -1 vazava 4 bytes e desalinhava o pacote, "Failed to decode packet clientbound/minecraft:login"); o mundo externo do cliente Rust só entra no modo externo depois que a conexão Java abre de fato; sincronização Java completa no cliente: inventário do servidor (hotbar/mochila/offhand/cursor), entidades espelhadas (mobs e itens dropados), vida/comida, ataque/drop criativo e movimento enviados de volta; antes disso correção do pacote de tags do servidor Java; antes disso LAN Rust↔Java consertado nos dois sentidos: cliente Rust agora negocia a criptografia AES/CFB8 do login (RSA PKCS#1 do segredo + token), responde select_known_packs no formato do jar (namespace/id/versão) e entra em mundos LAN do Java; servidor voxel-server envia os registries que o cliente exige (timeline, wolf_sound_variant) e o pacote update_tags resolvido do mc-jar; antes disso estruturas single do jar: pirâmide do deserto (peça fhj transcrita com armadilha de areia/terracota e câmara oculta), cabana do pântano (fii), igloos (templates empilhados com porão em 50%), shipwrecks afundados/encalhados (templates por rotação/degradação) e tesouro enterrado (scan por solo enterrável + baú), família sandstone nos blocos; antes disso fidelidade de seeds: todos os noises nascem de forks nomeados por MD5 do registry id ("minecraft:temperature" etc., como no `eve` do jar) em vez do stream sequencial único — mesma seed do Java agora gera o mesmo campo de ruído (clima, terreno, cavernas, aquíferos, minérios, clay bands); chunks já salvos ficam intactos, só os novos nascem com o campo novo; antes disso geodos de ametista do jar; antes disso villages do jar: placement random_spread (34/8, sal 10387312), algoritmo jigsaw sobre os 483 templates NBT do mc-jar (town centers, ruas, casas; pools por bioma com fallback), beard de terreno, variantes plains/desert/savanna/snowy/taiga; antes disso micro-features de caverna do jar: glow lichen espalhando nas paredes/pisos de caverna (multiface growth), dripstone clusters, large dripstone e pointed dripstone avulso; antes disso mineshafts do jar (placement random_spread 0.004 legacy_type_3, sala raiz, corredores com piso de tábuas/suportes de cerca/trilhos/teias/baús ocasionais, cruzamentos, poços de caverna; variante mesa no badlands), blocos novos dark oak planks/fence, trilho e teia; antes disso botão "Servidor Java" + descoberta de LAN do Java na tela Multijogador; antes disso cliente Rust falando o protocolo Java 1.21.11 (774) via `VOXEL_JAVA_SERVER`, logando num servidor Java (mundo aberto em LAN no Java 1.21.11 ou dedicado offline), recebendo chunks/posicao/chat, andando, quebrando e pondo blocos de verdade; junto do servidor dedicado `voxel-server` da beta.6.5, o multiplayer Rust↔Java fecha nos dois sentidos; antes disso features colocadas do jar (veios pequenos de todos os minérios via OreFeature em união de esferas com trapezoid/uniform/rarity e descarte por exposição ao ar, lagos de lava elipsoidais, nascentes de água/lava, gates por bioma: esmeralda/infestada só em montanhas, ouro extra no badlands, cobre grande no dripstone, argila no lush), 9 blocos novos deepslate ores + infestados; antes disso ore veins grandes do jar (veio de cobre no granito em cima, veio de ferro no tufo embaixo, com blocos de minério bruto raros), blocos deepslate iron ore/raw iron/raw copper; antes disso surface system do jar (árvore de regras completa: biomas, stone_depth, água, steepness, noise, gradiente vertical, bandas de terracota do badlands), 13 blocos novos (neve, gelo compactado, neve fofa, gelo, terracotas, lama, podzol, micélio, terra grossa) + item bola de neve; antes disso aquíferos do jar (centros de aquífero com nível por floodedness/spread, água e lava inundando bolsas de ar subterrâneas), preliminary surface level (find_top_surface) no grafo e bloco Lava; antes disso modelos oficiais de todos os mobs a partir do jar 1.21.11 (enderman alto, warden 128px com tendrils/ribcage, bruxa com chapéu em 4 segmentos, illagers, esqueleto de membros finos, wither ×1.2, phantom segmentado, slime/magma do jar), olhos emissivos compostos (enderman/phantom), itens na mão dos mobs (arco, espada de pedra do wither, machado do vindicator, espadas de ferro dos zumbis) com animações de uso (puxar o arco, carregar a besta, machadada), rotações de variante de blockstate (x/y por facing) nos modelos de pack, drops de bloco com modelo real, itens 2D extradidos como a slab fina do jar, stacks fiéis (ferramentas 1, pérolas 16, resto 64), contador da hotbar na posição vanilla e indicador de mira só com alvo vivo/carregando; antes disso ferramentas completas (pás e enxadas nos 5 tiers, tier dourado com durabilidade 32), lote de blocos da selva (tronco/madeira/tábuas/escada/laje/cerca/porta/alçapão) + variantes de pedra (granito, diorito, andesito e polidos, tufo, calcita, areia/arenito vermelhos, família deepslate, pedra lisa), atlas 512 tiles, ids de bloco u16 (save v3, mundos antigos carregam com conversão), noodle interpolado como no jar (sem faixas flutuantes), tile do fogo no caminho do jar (fire_0) e bob com trig em f64; antes disso camera do Java (bob de andar completo, olho do agachar suavizado, interpolacao de tick, FOV de arco/agua) + ferramentas de diamante e isqueiro (com fogo); antes disso geracao por densidade estilo NoiseChunk (sem mesas de heightmap), spawn em terra firme + step-up, texturas de mob corrigidas (hostis visiveis de novo), scroll do criativo menos sensivel; antes disso boot corrigido (janela branca "nao respondendo" na abertura: carve de cavernas interpolado 4x8, area sincrona inicial capada, splash pintando antes do stage pesado); antes disso patch de selecao de GPU (enumera adapters, prefere GPU real Dx12/Vulkan, cai pro proximo se device/surface/renderer falhar em vez de crashar); antes disso cavernas do grafo de densidade do jar (cheese/spaghetti/noodle/pillars/entrances com WeirdScaledSampler exato e interpolação de célula 4×8 como no NoiseChunk), substituindo o carve interino; inclui a correção do bug "farlands" (aninhamento do lerp no ImprovedNoise, squeeze e ShiftB do jar, smear por drem) que quebrava o terreno em spikes; antes disso blocos de caverna novos (sculk no deep dark, musgo nas lush caves, dripstone nas dripstone caves, com tiles/drops/nomes do jar) gerados onde o selector multi-noise marca cada bioma subterrâneo, mais surface rules de leito de rio (gravel) e picos de pedra/neve; antes disso selector multi-noise do overworld portado do preset builder do jar (`dye`/`dxx`, fitness por distância aos ranges): bioma por profundidade (superfície, rios, deep dark/lush/dripstone selecionados), deep dark vira deepslate na geração; antes disso avaliador de densidade final do jar 1.21.11 (`final_density`/`sloped_cheese` transcritos dos dados do mc-jar em `src/density_data.rs`, gerador em `scripts/gen_density.py`): altura de superfície por coluna sai da densidade (montanhas gigantes, oceano), com `NormalNoise` posicional exato, `BlendedNoise.compute` transcrito do jar cliente 1.21.11 e a forja de seeds CFR-exata (`Seed128bit`/`Xoroshiro128++`); antes disso base de versao corrigida pro jar que temos (1.21.11, extracao em Temp/mc-jar): clima refeito sobre NormalNoise com os parametros firstOctave/amplitudes do mc-jar, amostragem shifted_noise e ridges_folded/depth exatos dos density_functions 1.21.11 (parametros completos em docs/worldgen-1.21.11-params.md); antes disso fundacoes da geracao identica: Xoroshiro128++ com Seed128bit, skip de oitava stream-exato no PerlinNoise e ClimateSampler com os campos do jar (temperature/umidade/continente/erosao/ridge); antes disso efeitos de status (veneno/lentidao/wither do jogador por cave spider, stray, bogged e wither skeleton; regeneracao da bruxa), slimes com tamanhos 4/2/1, hitbox/visual escalados, hop e split em 4 filhos ao morrer; antes disso ovos de invocacao das 23 especies modeladas (item proprio com tile no atlas expandido, clique direito invoca, aba Spawn Eggs no criativo); antes disso o comeco da 1.0: roster hostil do Overworld completo (19 especies com IA, spawn por bioma/subterraneo, ranged por familia, voo do phantom, teleporte do enderman, queima a luz do dia, drops/HP/dano por especie, /summon e F6 ate o warden; roadmap completo em docs/roadmap-1.0.md); antes disso fonte bitmap do jar sintetizada em TTF em runtime (GUI inteira nos glifos reais do pack), barra de boot fina no estilo vanilla e barra grossa com percentual na tela de loading, saves atomicos, /tp sem coordenadas nao-finitas, seed string/negativa aceita como no Java e alfa preservado no shader; antes disso camada de render 1:1 (solido/cutout/translucido) com pipelines proprias, modelos reais de bloco na mao, no chao e no mundo (lajes, escadas, cercas, parede), mao em primeira pessoa com depth-clear proprio, wordmark e sprites de slot/fundo do jar na GUI, adapter de volta no fallback WARP (GL cisalhado em investigacao) e a base de perf da fatia (arena de vertices, buffers persistentes, culling); antes disso o segundo lote de — segundo lote de
correções dos hunts (explosão derrama container, fornalha
validada, charge do arco cancela, XP de fundição, machado
completo); antes: baú duplo
(54 slots, painel 6×9) + trapped chest com sinal de comparador;
antes: morte derruba
inventário/XP, offhand persistido, parede de cobble dropando,
obsidian só com diamante, re-grab de mouse e alt-tab pausa;
antes: correções de
bugs dos hunts (pick-block sem conjurar, chat T alcançável, foco
de texto segura o teclado, receitas de fornalha/arco/flecha);
antes: camas branca/vermelha
(coloque pé+cabeça, durma à noite pra pular pra manhã e fixar o
spawn); antes: shift-clique
(quick-move) em todos os containers + barrel (27 slots, receita do
jar); antes: comparador de
redstone completo (16 variantes, leitura de baú/fornalha, modo
subtract) + lâmpada de redstone; lote visual: atlas 160 tiles com
as texturas que faltavam, shapes de slab/escada/cerca/parede,
poeira com textura de chão, faces por lado nos cubos, baú recortado
da sheet do pack, outline preto na hitbox real e fonte runtime
monoespaçada estilo uniform; antes: POV refeito no modelo do
`Camera` do jar (frontal horizontal na altura da cabeça mirando o
peito, zoom de 8 raios), mão na escala do jar + item flat extrudado
por silhueta, LMB vanilla no inventário, fileiras do multiplayer
centradas, cliente LAN pela Loading + streaming orçado por tempo;
antes ainda: baú completo (4 facings,
GUI 3×9 nas coords do ChestMenu com painel composto do
`generic_54.png` do jar, receita any-planks em anel, conteúdo salvo
no meta, spill ao quebrar, pistão migra o conteúdo); antes: panorama renderizado
atrás do splash até estar 169/169 meshed e apresentado, depois
fade-out vanilla de 1000 ms (`FADE_OUT_TIME` do `LoadingOverlay`)
revelando o Title; antes: cabeça do Steve
com U desinvertido nas faces laterais (pixels do jar), boot com dwell
desde a janela visível + log do panorama, e packs achados em toda
raiz possível (compartilhada, pasta do Minecraft, perfis e versões
irmãs); antes: LAN sincronizada de
verdade (mobs do host espelhados no cliente, itens na mão do remoto,
rachadura de mineração espelhada, flash de dano + crítico com
partículas, mesh paralelo e geração orçada contra o input-lag), água
com superfície 14/16 e bolhas azuis, pack achado na pasta do Minecraft
Java automaticamente; antes: boot final (logo
embedido, barra Mojang fiel, panorama meshado antes do título), LAN
sincronizada (interpolação, itens dropados, rachadura de mineração,
PvP com mira interpolada), **pasta compartilhada** de mundos e packs
(`~/.voxel-skeleton/`) para todas as versões + save v2 com mundos
antigos avisados na lista; antes: hotfix: tela de boot pelo
pipeline do menu (panic de textura corrigido) e braços do swing
zerados no repouso; antes: **boot com tela de
carregamento** laranja-ferrugem + logo VOXEL + barra estilo Mojang
(boot em estágios, sem janela congelada; panorama de seed fixa 1337),
**LAN completa**: descoberta automática UDP na rede, jogador remoto
**animado** (caminhar/ataque/agachar/nadar sincronizam) e **PvP**
funcional; **otimização pesada** (mesher por slice, hash Fx no World,
luz por coluna, cache de alturas, frustum culling); antes:
**animações 1:1 do jar**:
respiração ociosa, swing WHACK completo, nado com ciclo e rampa do
jar, braços de zumbi/esqueleto, comer e arco puxado em 1ª pessoa,
swell do creeper e morte na curva exata, fases de perna corrigidas;
antes: **repetidores de
redstone** (atraso 1–4 por clique direito, diodo direcional) e
**auditoria completa de telas vs jar**: fornalha religada com sprites
reais, bolhas de ar e indicador de ataque no HUD, strings cotadas do
`en_us.json`, F3 no formato vanilla; antes: **pistões**
(normal/grudento, 6 direções, empurram até 12 blocos, puxam com slime)
e **partículas vanilla** (chamas de vela/tocha, fumaça de fornalha,
faiscas de poeira, bolhas, splash e poeira de pouso); antes:
**jogabilidade 1:1 do
jar**: física (gravidade/drag/pulo/acelerações vanilla, gelo e soul
sand com atrito real, natação/afogamento), combate com ticker de
força/crítico/knockback/invulnerabilidade, arco e explosões nas
fórmulas do jar, mineração com tiers de colheita e penalidades de
água/ar, fome/XP nas fórmulas exatas; antes: **poeira de
redstone** (nível 0–15 propagado das fontes, liga portas à distância)
e **placas de pressão** de pedra/madeira (ids 102-106), mais o
**criativo refeito 1:1 do jar 1.21.11**: painel real 195×136 com as
molduras assadas no sprite do pack, abas com sprites de seleção,
scrollbar de arrasto e busca sem glifo inventado (medido da textura e
do bytecode `gua.class`); antes: **energia básica**:
alavanca, tocha de redstone (luz 7) e botões de pedra/madeira (ids
95-101) abrem/fecham portas e trapdoors adjacentes, com receitas
vanilla e sync na LAN; antes: **mundo de 384 de altura**
nos moldes do Java 1.21.11 (MIN_Y −64, mar em Java Y63, montanhas
altas, fronteira deepslate em Java Y8), **cavernas** escavadas por
noise 3D, minérios remapeados pras faixas verdadeiras e saves antigos
migrados automaticamente (chunk de 64 camadas completado com ar);
otimizações por trás dos panos (mesher para no topo da coluna, luz de
céu só enfileira fronteiras) sem mudar nenhum observável; antes:
**interações de uso**:
clique direito abre/fecha portas e trapdoors (as duas metades juntas,
ids 80-91) e acende/apaga velas (ids 92-94, luz 3), sneak coloca bloco;
antes: **portas**
(carvalho/abeto/bétula, metades inferior+superior), **trapdoors** e
**velas** (ids 65-79, item favo de mel novo, receitas de porta/trapdoor/
vela no livro com 27 entradas); **LAN destravada**: o "Conectando..."
infinito vinha de `poll_net` preso atrás do estado `playing` (menus
nunca drenavam Hello/ConnectFailed) — agora rede roda em qualquer tela,
com timeout de conexão de 8s, deadline de Hello de 10s ("Falha: tempo
esgotado") e pose do outro jogador semeada do Hello (dá pra se ver ao
entrar); menus pausa/opções com coluna única alinhada no padrão vanilla
e multijogador refeito (lista LAN + "Procurando jogos..." + botões
Join/Direct/Add/Edit/Delete/Refresh/Back). Antes: cercas e parede de
pedra, escadas e lajes, fornalha com fundição e tier de ferro,
creeper/aranha/arco, meshing paralelo, chat, luz de bloco real,
criativo completo e a fundação **P1 do worldgen**
(`ImprovedNoise`/`PerlinNoise` bit-exato, seeds 0 e 42).
A jornada continua: P2-P5 do worldgen rumo à 1.0.

**Clean-room:** todo o código e todos os assets visuais deste repositório
foram escritos do zero para este projeto. Nenhum código ou asset da Mojang
(Minecraft) está incluído no repo — os nomes de arquivos de textura do
Minecraft são usados apenas como *chaves de mapeamento* para o sistema de
resource packs (ver seção abaixo), do mesmo jeito que um mod externo faria.

## GitHub (privado) e atualizações

O projeto vive num repo **privado** (`henriquejsdev/voxel-skeleton`): o git
guarda código, docs, relatórios e manifestos das versões; **binários vão
para GitHub Releases** (exe + `SHA256SUMS.txt`), nunca para o histórico.
Resource packs do usuário, saves, skins e PNGs de evidência ficam só
localmente (ver `.gitignore`) — nada de asset de terceiro ou dado pessoal
sobe pro repo.

Publicar uma versão nova:

```powershell
.\tools\publish-release.ps1 -Tag v0.12.2-nome -Title "v0.12.2 - nome"
```

O **launcher** tem updater embutido (Configurações → *Atualizações do
jogo*): ele consulta a release mais nova, confere o SHA-256 (digest do
asset ou `SHA256SUMS.txt`) e só então substitui o exe da versão
selecionada, guardando o anterior como `.bak`. Como o repo é privado, o
download usa um **token somente-leitura** (PAT fine-grained, permissão
*Contents: Read*) — salvo só no `launcher-settings.json` local (fora do
git) ou na variável de ambiente `VOXEL_GITHUB_TOKEN`. Nunca versione o
token.

## Como rodar nesta máquina (Windows)

O toolchain é **rustup com target `windows-gnu`** + **MinGW portátil**
(sem MSVC). Os binários do cargo ficam em `%USERPROFILE%\.cargo\bin` e o
MinGW (gcc/ld do target gnu) em `%USERPROFILE%\mingw64\bin`; é preciso
prefixar ambos no `PATH` em cada sessão do PowerShell.

O repositório fica sob um caminho com espaços e acento
(`C:\Users\atale\OneDrive\Documentos\Projeto Padrão\...`), o que quebra
ferramentas de build sensíveis a caminho não-ASCII. Por isso o diretório
de artefatos do cargo é forçado para um caminho só-ASCII
(`C:\Users\atale\voxel-target`) via `CARGO_TARGET_DIR`.

```powershell
cd "C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"

cargo run                 # debug (rápido de compilar)
cargo build --release     # release (mais rápido de rodar)
```

Executáveis resultantes:

- Debug: `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe`
- Release: `C:\Users\atale\voxel-target\release\voxel-skeleton.exe`

## Controles

| Entrada | Ação |
|---|---|
| Clique esquerdo (janela sem foco capturado) | Captura o mouse (cursor confinado/travado e invisível) |
| Mouse | Olhar ao redor (só com o mouse capturado) |
| `W` `A` `S` `D` | Mover (frente / esquerda / trás / direita, relativo ao olhar) |
| `Ctrl` esquerdo **ou direito** (segurado) ou `W` duas vezes rápido (double-tap de 350 ms, mantido enquanto o `W` fica segurado) | Sprintar (só com fome > 6; só para frente, sem voar nem agachar; o FOV sobe 10° sobre a base, teto de 110°, enquanto sprinta) |
| `Espaço` | Pular (no chão) / subir voando; nadar para cima na água |
| `F` | Alternar voo ligado/desligado |
| `Shift` esquerdo ou direito | **Agachar** andando (fora de voo: 1,31 m/s, altura 1,5 com olho mais baixo e proteção de borda no chão) / descer voando |
| Clique esquerdo (capturado), **segurado** | Quebrar o bloco mirado (alcance 6 m): o tempo depende da dureza e da ferramenta segurada (divisor/velocidade — ver Crafting/ferramentas) e rachaduras aparecem progressivamente; ao concluir, caem os drops da tabela por bloco × ferramenta e a ferramenta selecionada perde 1 de durabilidade (no **Criativo**: quebra instantânea e sem drops) |
| Clique direito (capturado) | Colocar o bloco selecionado na face mirada (na Sobrevivência consome 1 do stack; ferramenta ou maçã selecionada não coloca nada). Mirando uma **mesa de trabalho**, abre o inventário em modo bancada 3×3 em vez de colocar |
| Clique direito (capturado), **segurado** com maçã selecionada | Comer a maçã (1,6 s na Sobrevivência, com fome < 20): consome 1 maçã, fome +4, saturação +2,4 (ver Crafting/ferramentas) |
| `1`–`9` | Selecionar slot da hotbar (no inventário aberto, só troca/seleciona com a pilha do cursor vazia) |
| Rodinha do mouse | Trocar de slot (cima = anterior, baixo = próximo) |
| `E` | Abrir/fechar o inventário (36 slots: hotbar + mochila, grade de crafting 2×2 e pilha de cursor) |
| `F3` | Overlay de debug estilo Java (FPS + gráfico de frametime, XYZ, chunk, direção, bioma, bloco mirado, seed, hora, modo/dificuldade, luz céu/bloco e chunks carregados/malhados) — só com mundo aberto |
| `F5` | Alternar perspectiva: 1ª pessoa → 3ª atrás → 3ª frente (selfie), com o modelo do jogador renderizado no mundo em 3ª (skin do pack/`skin.png`/procedural) |
| `F6` | Preview/debug de entidade: cicla a espécie (porco → vaca → ovelha → galinha) e posiciona 1 modelo estático 3 blocos à frente do jogador |
| `Esc` | Com o mouse capturado: abrir a pausa (e soltar o cursor); na pausa/inventário: voltar ao jogo |

A hotbar mostra os 9 primeiros slots do inventário (ícone só onde há pilha;
slot vazio aparece sem ícone). Um mundo **Sobrevivência** novo nasce com
tábuas ×16 no primeiro slot (kit inicial) e o resto vazio — dá para
começar craftando gravetos (2 tábuas verticais no 2×2) e a mesa de
trabalho (2×2 cheio de tábuas). No Criativo o kit não nasce.

### Telas (menus egui clássicos)

Fluxo clássico: **Título → Um Jogador → Selecionar Mundo** (ou **Criar
Novo Mundo** se não houver mundos) **→ Carregando → em jogo**.

- **Título** (sem `VOXEL_WORLD` na inicialização): tela cheia estilo
  Java sobre o mundo 3D ao fundo — logo **VOXEL SKELETON** com sombra,
  splash amarelo inclinado e pulsante (frase sorteada a cada abertura),
  coluna central **Um Jogador**, **Multijogador** (desabilitado,
  tooltip "Chega na etapa de protocolo") e **Mods** (desabilitado,
  tooltip "Mods chegam numa versão futura"), fileira inferior junto aos
  rodapés: **PT/EN** (o botão de idioma, alterna na hora), **Opções…**,
  **Sair do jogo** e **Acessib.** (abre direto a página de
  Acessibilidade); rodapés "Voxel Skeleton 0.9.0-gui" (esq.; o
  texto ainda não foi atualizado para 0.10.0-engine) e
  crédito de fã não-oficial (dir.), com deriva lenta da câmera ao
  fundo. Todos os botões são **vanilla procedurais** (gradiente cinza,
  borda preta, fio claro em cima e sombra em baixo, texto branco com
  sombra) — ou usam os sprites de GUI de um pack local, se houver (ver
  Resource packs). O fundo é **efêmero**: sem `VOXEL_WORLD` o mundo de
  fundo é gerado só em memória (seed 1337) e **nada é gravado em
  disco** enquanto se está no título — nenhum mundo é criado só por
  abrir o jogo.
- **Selecionar Mundo**: busca por substring no nome (sem distinguir
  caixa); lista rolável com ícone de grama, nome de exibição,
  `pasta • data` e `modo • dificuldade • seed` (+ `• Cheats` quando
  ligado). Clique seleciona; duplo clique ou **Jogar Mundo
  Selecionado** entra no mundo (via **Carregando**). **Criar Novo
  Mundo**, **Renomear…** (edição inline; grava só o nome de exibição no
  `meta.json`, a pasta não muda), **Excluir…** (confirmação interna
  "Você tem certeza…?") e **Cancelar** (volta ao título). Sem mundos, a
  tela redireciona direto para Criar Novo Mundo.
- **Criar Novo Mundo**: nome livre (a pasta é um *slug* único gerado
  pelo jogo: espaços/acentos viram `-`, colisão ganha sufixo `-2`,
  `-3`…; o preview "Pasta:" aparece abaixo do campo), **Seed** opcional
  (em branco = aleatória), **Modo de Jogo** Sobrevivência/Criativo
  cíclico, **Dificuldade** Pacífica/Fácil/Normal/Difícil cíclica
  (desabilitada no Criativo), **Permitir cheats** (checkbox) e **Tipo
  de Mundo** "Default" fixo desabilitado. **Criar Novo Mundo** confirma;
  **Cancelar** volta à seleção (ou ao título se não houver mundos).
- **Carregando**: fundo de tiles de terra escurecido, status
  ("Carregando blocos…"), barra verde e `%`. O progresso é real: a
  malha é feita em lotes de até 8 chunks por frame a partir do chunk
  do spawn (o streaming em jogo usa o mesmo lote); ao chegar a 100%
  entra em jogo e o relógio do autosave reinicia.
- **Pausa** (`Esc` em jogo, estilo clássico fiel, nesta ordem):
  **Menu do Jogo** → **Voltar ao Jogo**; **Conquistas** | **Estatísticas**
  (desabilitados, "Em breve"); **Dar Feedback** | **Reportar Bugs**
  (desabilitados, "Em breve"); **Mods** (linha cheia, desabilitado,
  "Mods chegam numa versão futura"); **Opções…** | **Abrir para LAN**
  (LAN desabilitado, tooltip de protocolo); **Salvar e voltar ao título**.
  Com a pausa aberta o mundo ao fundo é **escurecido** (daylight
  efetivo × 0,55 — o mesmo vale para o inventário e a tela de morte;
  título/seleção/criação/carregamento e o jogo em si ficam em 1,0).
- **Inventário** (`E`, 36 slots + grade **Fabricar 2×2** com célula de
  resultado e **pilha de cursor** desenhada no ponteiro; subindo em uma
  mesa de trabalho a grade vira **3×3**): o painel é desenhado sobre a
  geometria vanilla do container (v0.9) — textura `gui/container/*` do
  pack quando presente (o filtro do loader foi corrigido na v0.10) ou
  painel claro fiel `#C6C6C6` com bisel na mesma geometria, e o modelo
  do jogador no retângulo preto: **texturizado da skin** quando uma skin
  carrega (pack `entity/player/*`, depois arquivo `skin.png` solto;
  modelo wide, layout clássico 64×64) ou o bonequinho de papel pintado
  como fallback (cabelo marrom, camisa azul-clara, calça azul,
  sapatos escuros), 4 slots de armadura vazios à esquerda, offhand sob
  o crafting e botão de livro de receitas desabilitado (tooltip);
  clique esquerdo pega a pilha
  inteira ou troca com o cursor; clique direito pega/coloca 1 (ou
  completa pilha do mesmo item não-ferramenta até 64); clique esquerdo
  na hotbar com cursor vazio seleciona o slot; clicar no resultado
  consome 1 de cada célula do padrão e entrega o resultado (se não
  couber em lugar nenhum, nada é consumido). Ao fechar, cursor e grade
  retornam ao inventário — o que não couber fica na pilha/grade, sem
  sumir. **Morte** (vida a 0 → tela de morte; **Renascer** volta ao
  spawn **mantendo o inventário**).
- **Opções** (do título ou da pausa; multipáginas, rascunho aplicado e
  persistido no **Concluído** de cada página principal; v0.9: sliders
  pintados estilo vanilla — FOV, sensibilidade, brilho e distância de
  renderização arrastam sobre o desenho de botão, clique sem arrastar
  não altera nada — e títulos das páginas pintados centrados com
  sombra, sem widgets nativos de slider/título):
  - *Principal*: FOV 30–110 (padrão 70; "Normal (70)"/"Quake Pro
    (110)"), Dificuldade cíclica (**desabilitada fora de jogo**; em jogo
    aplica e persiste na hora), Inverter Mouse Y, Sensibilidade do
    Mouse 0.5×–2.5× (padrão 1.00×), Tela Cheia, e os botões Vídeo… /
    Controles… / Idioma… / Acessibilidade… / **Pacotes de Recursos…**
    (tela Resource Packs abaixo).
  - *Pacotes de Recursos…* (v0.7, da página Principal das Opções):
    lista os packs instalados em `resourcepacks/` (nome da pasta/zip e
    descrição do `pack.mcmeta` quando houver), cada um com caixinha de
    **liga/desliga** e botões ↑/↓ de **ordem** (o de baixo vence em
    conflito de textura: o de cima carrega primeiro, com menor
    prioridade; packs não listados carregam depois, na ordem de
    descoberta, e vencem). Editar é um **rascunho**: **Cancelar**
    descarta e volta; **Concluído** persiste `disabled_packs` (nomes
    desligados) e `pack_order` (ordem atual, de cima para baixo) no
    `options.json` e o jogo **recarrega na hora, sem reiniciar** —
    recompõe o atlas de blocos/itens, recarrega a textura do atlas no
    renderizador 3D e nos menus/HUD (egui) e troca os sprites de botão
    e de HUD dos packs ligados (sem os três sprites de botão ou com um
    grupo de HUD incompleto, volta o procedural/3D daquela parte). O
    botão **Abrir pasta** abre a pasta `resourcepacks/` ao lado do
    executável primeiro; se ela não existir, a do cwd/perfil em segundo.
    Arquivos `options.json` antigos sem os campos novos carregam com
    listas vazias (tudo ligado, ordem de descoberta).
  - *Vídeo*: Brilho 0–100% (multiplicador 0.5–2.0 sobre a luz do céu,
    mapeamento linear 0–100% → 0.5–2.0; o multiplicador padrão 1.0
    corresponde a ~33%), Distância de Renderização 2–16 chunks (padrão 5;
    o teto 16 é opt-in: na máquina de desenvolvimento sustenta ~9–10 fps
    parado após malhar tudo, sem travar a fila),
    FPS Máximo cíclico 30/60/120/Ilimitado, **VSync** (padrão ligado),
    **Indicador de Autosalvamento** (padrão ligado) e **Balanço da
    Câmera** (padrão ligado).
  - *Controles*: lista somente-leitura dos bindings atuais e toggles
    de Inverter Mouse X/Y (rebind de teclas ainda não existe).
  - *Idioma*: Português/English — troca os rótulos dos menus na hora.
  - *Acessibilidade*: Balanço da Câmera, Efeitos de FOV (o salto de FOV
    ao sprintar; padrão ligado) e Inverter Mouse Y.
  - Tudo é salvo em `options.json` (ver abaixo) e aplicado na hora:
    FOV base, raio de carga/malha, sensibilidade efetiva (com sinais de
    inverter X/Y), brilho, limitador de FPS, VSync (present mode com
    fallback Fifo), tela cheia e idioma.
- Com qualquer tela aberta o jogo congela (sem andar, sem avançar o
  relógio, sem autosave) e o cursor é liberado.

### Loop de sobrevivência (v0.2) e dificuldades (v0.3)

O HUD mostra 10 corações (vida, 20) à esquerda e 10 ícones de fome
(fome, 20) à direita, logo acima da hotbar. Andar, sprintar, nadar, pular
e quebrar blocos geram **exaustão**; a cada 4 pontos, drena 1 de
saturação (começa em 5) e, com a saturação zerada, 1 de fome. Com fome
≥ 18 a vida regenera aos poucos (mais rápido com fome cheia e saturação);
com fome 0 a vida desce até o piso da dificuldade (1 em Normal) —
em Normal, fome não mata sozinha. Sprint
exige fome > 6. **Agachar** (`Shift` fora de voo) anda a 1,31 m/s sem
sprintar, com altura de colisão 1,5 (olho a +1,27 em vez de +1,62) e
proteção de borda: no chão, o passo cujo destino não tem bloco sólido
embaixo é cancelado naquele eixo (a descida de um degrau de 1 bloco
também é bloqueada agachado — ver Limitações). **Dano de queda** = 1 por bloco além dos 3 primeiros da
queda. Se a vida chegar a 0 (ex.: queda longa), abre a tela de morte e o
respawn devolve você ao spawn com vida/fome cheias **e o inventário
intocado** (sem despejo de itens no chão nesta fatia).

**Comida (v0.5):** a única comida é a **maçã** — drop de folhas ao
quebrar (0,5%, determinístico) — comida em 1,6 s segurando o botão
direito com a maçã selecionada: fome +4 (teto 20) e saturação +2,4
(teto = fome resultante). Soltar o botão, trocar de slot ou abrir tela
cancela; com fome cheia nada é consumido (ver a seção
Crafting/ferramentas abaixo).

**Dificuldades** (do `meta.json` do mundo; escolhida na criação ou
trocada nas Opções em jogo, persistida no meta): **Pacífica** trava
fome e saturação cheias e regenera a vida (nunca morre de fome);
**Fácil** para a fome em 10 de vida; **Normal** (padrão) em 1;
**Difícil** deixa a fome levar a vida até 0 (e à tela de morte). Trocar
para Pacífica enche fome/saturação na hora.

### Geração de mundo: biomas, minérios e vegetação (v0.6)

Cada coluna do mundo é classificada num bioma por temperatura/umidade
(ruído derivado da seed; a altura do terreno não mudou) e pela altura da
superfície. A seleção é pura (`biome_for`): **Ocean** quando a superfície
fica abaixo do nível do mar (30); senão, nesta ordem — **Desert** (quente
e seco), **SnowyPlains** (muito frio), **Taiga** (frio e úmido), **Jungle**
(quente e úmido), **Forest** (úmido) e **Plains** (o resto).

**Superfície por bioma** (o bloco do topo e o sub-solo logo abaixo):

| Bioma / situação | Superfície | Sub-solo |
|---|---|---|
| Oceano (fundo do mar) | Areia | Areia ×1 |
| Praia (superfície no nível do mar ou mar+1, qualquer bioma) | Areia | Areia ×2 |
| Deserto | Areia | Areia ×3 + Arenito ×2 |
| Planícies nevadas | Bloco de neve (`SnowyGrass`) | Terra ×3 |
| Demais biomas (planície, floresta, taiga, selva) | Grama | Terra ×3 |

Abaixo do sub-solo, `y ≤ 11` é **deepslate** (ardósia profunda) em todos os
biomas e acima é pedra. A água preenche até o nível do mar onde a
superfície está abaixo dele. A textura de água vinda de pack (tile 10,
incluindo o fallback `water.png`) é multiplicada pela cor de água do
bioma — constante `#3F76E4` nos 7 biomas atuais, alpha preservado; o
tile 10 procedural nunca é tingido (v0.9). Chunks **novos** nascem com esta receita;
chunks já salvos em mundos antigos (v0.2–v0.5) **não** são regenerados —
abrem intactos, e a receita nova vale ao explorar além do já salvo.

**Minérios (8 tipos, bandas remapeadas):** as profundidades do vanilla
(−64…319) foram remapeadas para o mundo de 64 de altura pelos marcos
nível do mar = 30, deepslate ≤ 11 e diamante ≤ 17 — as profundidades
relativas se preservam, os valores absolutos de Y diferem do vanilla:

| Minério | Bandas de Y (remapeadas) | Drop (só com picareta correta) |
|---|---|---|
| Carvão | 12–50 e 45–62 | Carvão ×1 |
| Ferro | 34–62, 8–28 e 1–32 | Ferro bruto ×1 |
| Cobre | 9–41 (duas linhas) | Cobre bruto **×3** (fixo) |
| Ouro | 1–21, 1–4 e 21–56 | Ouro bruto ×1 |
| Redstone | 1–16 e 1–7 | Redstone **×4** (fixo) |
| Lápis-lazúli | 7–21 e 1–30 | Lápis-lazúli **×6** (fixo) |
| Diamante | sempre `y ≤ 17` | Diamante ×1 |
| Esmeralda | 9–62, **só em colunas altas (altura ≥ 40)** | Esmeralda ×1 |

As contagens ×3/×4/×6 são **fixas** (simplificação documentada — sem roll
por veio/fortuna); não há fundição/lingotes nesta fatia, então ferro,
cobre e ouro dropam como itens brutos empilháveis. Veios substituem
somente pedra/deepslate (nunca na superfície) e são determinísticos por
(seed, chunk, linha); a densidade foi calibrada por linha (cobre e o
ouro extra cortados após medição) e a esmeralda tem portão de montanha
(altura ≥ 40; perto do spawn da seed 1337 não há colunas assim, então
esmeralda não aparece ali — é o comportamento esperado).

**Picareta é obrigatória para os drops de minério** (e de arenito/
deepslate): picaretas de madeira/pedra são a ferramenta correta para
arenito, deepslate e os 8 minérios (velocidade ×2/×4); sem a picareta
correta, esses blocos não dropam nada (ver a tabela de drops em
Crafting/ferramentas). Areia, neve e cacto dropam com a mão.

**Árvores por bioma** (tronco/copa nos blocos atuais; a espécie muda a
altura e o formato da copa):

| Bioma | Chance/coluna | Forma |
|---|---|---|
| Planícies | 0,04% | Carvalho (copa blob, tronco 4–6) |
| Floresta | 3,5% | Carvalho ⅔ (4–6) ou bétula ⅓ (5–7), copa blob |
| Taiga | 3,5% | Abeto cônico (tronco 5–8) |
| Planícies nevadas | 0,1% | Abeto cônico (5–8) |
| Selva | 10% (só `h ≤ 46`) | Copa alta de carvalho (tronco 4–12) |
| Deserto / Oceano / Praia | — | Sem árvores |

**Cactos:** só no deserto, sobre areia, chance de 0,4% por coluna,
altura 1–3. O cacto é um cubo sólido comum nesta fatia — **sem dano de
contato/espinho** ao encostar ou quebrar.

### Crafting, ferramentas e comida (v0.5)

**Grades e cursor.** `E` abre o inventário com a grade **2×2**; clicar
direito mirando uma **mesa de trabalho** colocada abre o mesmo
inventário em modo bancada com a grade **3×3** (e não coloca bloco).
A pilha do **cursor** segue as regras do bullet Inventário acima:
esquerdo pega/troca a pilha inteira, direito pega/coloca 1 ou completa
até 64 o mesmo item não-ferramenta; ferramentas nunca mesclam nem
empilham (sempre count 1, com a durabilidade atual). O matcher apara
as bordas vazias da grade antes de comparar (padrão deslocado casa),
aceita espelhamento horizontal dos machados, ignora durabilidade dos
ingredientes e consome exatamente 1 de cada célula do padrão — o
resultado só é entregue se couber no inventário — completando primeiro
pilhas parciais existentes do mesmo item não-ferramenta (até 64) e
depois slots vazios (ferramenta entra em slot vazio com durabilidade
cheia: madeira 59, pedra 131) — ou, o que sobrar, na pilha do cursor;
senão, nada é consumido.

**Receitas da fatia (7):**

| Receita | Grade | Resultado |
|---|---|---|
| 1 tronco em qualquer célula (shapeless; 2 troncos não casam) | 2×2 ou 3×3 | 4 tábuas |
| 2 tábuas verticais (mesma coluna) | 2×2 ou 3×3 (aparado) | 4 gravetos |
| 2×2 cheio de tábuas | 2×2 (ou 3×3 aparado) | 1 mesa de trabalho |
| `PPP` / `_S_` / `_S_` | 3×3 | 1 picareta de madeira (durab. 59) |
| `CCC` / `_S_` / `_S_` | 3×3 | 1 picareta de pedra (durab. 131) |
| `PP` / `PS` / `_S_` (espelhado aceito) | 3×3 | 1 machado de madeira (durab. 59) |
| `CC` / `CS` / `_S_` (espelhado aceito) | 3×3 | 1 machado de pedra (durab. 131) |

(`P` tábuas, `C` pedregulho, `S` graveto, `_` vazio.)

**Ferramentas: velocidade, colheita e durabilidade.** O tempo efetivo
na Sobrevivência é `ceil(dureza × divisor / velocidade)` ticks a 20/s,
onde o divisor é **30** se a ferramenta segurada é a correta para o
bloco ou se o bloco não exige ferramenta específica (todos exceto
pedra/pedregulho, arenito, deepslate e os minérios) e **100** caso
contrário; a velocidade é a da
ferramenta correta (**madeira ×2, pedra ×4**), 1 para mão/item errado.
Ex.: mão — terra 0,75 s, tronco 3,0 s, mesa 3,75 s, pedra 7,5 s,
pedregulho 10 s; picareta de pedra em pedregulho 0,75 s; machado de
pedra em tronco 0,75 s. Ferramenta correta: **picaretas** →
pedra/pedregulho, arenito, deepslate e os 8 minérios (v0.6);
**machados** → tronco/tábuas/mesa de trabalho. Ao
concluir a quebra na Sobrevivência, a ferramenta selecionada perde
**1 de durabilidade** (a última quebra o item e esvazia o slot) — a
durabilidade persiste no `meta.json` (`durability` por pilha; saves
antigos sem o campo carregam ferramentas com a durabilidade cheia).

**Drops por bloco** (ao concluir a quebra na Sobrevivência; com a
ferramenta certa indicada):

| Bloco | Drop |
|---|---|
| Grama / Terra / Bloco de neve | Terra |
| Areia | Areia |
| Pedra | Pedregulho — **somente com picareta** (correta); sem ela, nada |
| Pedregulho | Pedregulho — **somente com picareta** (correta); sem ela, nada |
| Arenito / Deepslate | O próprio bloco — **somente com picareta** (correta); sem ela, nada |
| Minério de carvão / ferro / cobre / ouro / redstone / lápis / diamante / esmeralda | Carvão ×1 / Ferro bruto ×1 / **Cobre bruto ×3** / Ouro bruto ×1 / **Redstone ×4** / **Lápis-lazúli ×6** / Diamante ×1 / Esmeralda ×1 — **somente com picareta** (correta); sem ela, nada (contagens fixas de cobre/lápis/redstone) |
| Tronco / Tábuas / Mesa de trabalho / Cacto | O próprio bloco |
| Folhas | Nada — mas **0,5% de maçã** (roll determinístico por quebra) |
| Vidro / Bedrock / Ar / Água | Nada (vidro **não dropa**, nem com ferramenta) |

**Mesa de trabalho:** bloco craftável (ver tabela), dura 2,5 de
dureza (mão: 3,75 s; machado acelera), dropa a si mesma ao quebrar e,
ao receber clique direito mirado, abre o inventário 3×3.

**Comer maçã:** segurar o botão direito **1,6 s** com a maçã no slot
selecionado, na Sobrevivência e com fome < 20, consome 1 maçã:
`fome = min(20, fome+4)`, `saturação = min(fome, saturação+2,4)`.
Enquanto segura, não coloca nem quebra; soltar, trocar de slot ou
abrir uma tela cancela. Fome cheia ou slot sem maçã: nada acontece.

### Modo Criativo (v0.3)

Mundo criado com Modo **Criativo** (campo `game_mode` no meta; a
dificuldade é forçada para `normal`): quebra **instantânea** (a
bedrock continua inquebrável), colocar **sem consumir** o stack,
sem tick de sobrevivência — nada de fome, exaustão, dano de queda ou
morte —, sprint liberado independente da fome e HUD **sem**
corações/fome. O kit inicial de tábuas ×16 só nasce na Sobrevivência.
No Criativo, quebrar também não gera exaustão, **drops** nem dano de
ferramenta; colocar usa a pilha selecionada sem consumir (slot vazio →
paleta da hotbar; ferramenta/maçã selecionada não coloca nada).

### Mundos salvos: onde ficam e como são gravados

- Raiz dos mundos: `$env:VOXEL_WORLDS_DIR` (se definida e não vazia),
  senão `<cwd>/saves/` (fallback: pasta do exe + `saves/`). É assim que
  o launcher isola mundos por perfil: ele lança o jogo com cwd = pasta
  do perfil, então os saves ficam em `<perfil>/saves/`.
- Cada mundo é uma pasta `<raiz>/<slug>/`. O **slug** é gerado pelo jogo
  a partir do nome de exibição (minúsculas, espaços/acentos/pontuação
  viram `-`, resultado `1–32` chars `[A-Za-z0-9][A-Za-z0-9_-]*`; colisão
  com pasta existente ganha sufixo `-2`, `-3`…). O nome livre mora no
  `meta.name`:
  - `meta.json` — `version` (formato 1), `name` (exibição), `seed`,
    `spawn`, `time_of_day` (ticks do dia, 20/s, 0–23999; mundo novo
    começa em 1000, de manhã), `player` (posição, yaw/pitch, vida,
    fome, saturação, exaustão e os 36 slots do inventário serializados
    como pilhas `{block, count, durability}` — `block` guarda o nome
    canônico do **item** (`minecraft:*`, blocos e itens não-bloco) e
    `durability` é a durabilidade atual das ferramentas (`null` nos
    demais; saves antigos sem o campo carregam com durabilidade cheia)),
    `game_mode` (`"survival"`/`"creative"`),
    `difficulty` (`"peaceful"`/`"easy"`/`"normal"`/`"hard"`) e
    `allow_cheats` (booleano). Metas v1 antigos **sem** os três campos
    novos carregam com defaults `survival`/`normal`/`false`. Mundo
    Criativo grava dificuldade sempre `"normal"` (forçada também ao
    carregar qualquer meta criativo).
  - `chunks/<cx>_<cz>.bin` — apenas chunks **modificados** (quebrados/
    colocados). Chunks gerados e nunca editados não são gravados:
    regeneram idênticos a partir da seed.
- **Autosave a cada 5 s** enquanto se está em jogo (chunks sujos +
  `meta.json`), com o toast **"Salvando…"** no canto superior direito
  por ~2 s após cada salvamento (desligável em Opções → Vídeo →
  Indicador de Autosalvamento), além de salvar ao fechar a janela e ao
  trocar de mundo/sair pelo menu. Um `meta.json` com `version` diferente da atual
  não é carregado: o mundo é recriado na mesma pasta (com log) e, havendo
  chunks salvos, eles são postos em quarentena em
  `chunks-corrupt-backup/` (preservados, mas não carregados) antes de
  qualquer leitura de chunks.
- Opções completas do jogo (FOV, renderização, sensibilidade,
  inverter X/Y, brilho, FPS máximo, VSync, tela cheia, balanço da
  câmera, efeitos de FOV, indicador de autosalvamento e idioma) ficam
  em `options.json` **ao lado da raiz de mundos** (pai de `saves/`), com
  leitura tolerante (default por campo) e clamp nos valores ao
  carregar. Um `options.json` antigo de 3 campos continua válido; a
  sensibilidade legada em rad/px (< 0.1) é migrada para o multiplicador
  0.5–2.5× na leitura.
- `$env:VOXEL_WORLD=<slug>` pula a tela de título e entra direto nesse
  mundo **pela tela de Carregando** (cria se não existir) — uso de
  testes/smokes; o launcher **não** escolhe mundo (quem lista mundos é
  a tela Selecionar Mundo do jogo). Sem a variável, o título abre sobre
  o fundo **efêmero** em memória (seed 1337): **nenhum mundo é criado
  nem gravado** só por abrir o título — mundos só nascem ao criar na
  tela Criar Novo Mundo (ou via `VOXEL_WORLD`).

## Resource packs (esquema Minecraft: texturas de bloco/item + sprites de botão)

Na inicialização, o jogo procura packs em duas pastas, nesta ordem:

1. `resourcepacks\` ao lado do executável;
2. `resourcepacks\` no diretório de trabalho atual (cwd).

Entradas do cwd são processadas por último e, portanto, **sobrescrevem**
as do exe em caso de conflito. Dentro de cada pasta, arquivos `.zip`
(extensão case-insensitive) e subpastas (exceto as começando com `.`)
são carregados em ordem alfabética de nome; para a mesma chave de textura,
o pack posterior vence. Dentro de um pack, namespaces diferentes de
`minecraft` são processados primeiro e o `minecraft` por último (vence).

Um pack é uma pasta ou um `.zip` com a árvore:

```
meu-pack/
  pack.mcmeta                                      (recomendado)
  assets/
    minecraft/
      textures/
        block/
          grass_block_top.png
          dirt.png
          ...
```

Caminhos, namespace e nomes de arquivo são normalizados (minoúsculas,
separadores `/`). PNGs inválidos/corrompidos e zips inválidos são pulados
sem travar o jogo. O `pack.mcmeta` é lido para a descrição do pack
(`pack.description`, com fallback para `pack.pack_format`), mas a ausência
dele não impede o carregamento das texturas.

### Como usar um pacote baixado por você (passo a passo)

**Nenhum asset oficial acompanha este snapshot** — os packs são arquivos
locais que **você** fornece. Para usar um pacote que você baixou:

1. Baixe o resource pack (formato do Minecraft) por conta própria e
   **extraia o .zip** (ou mantenha o `.zip` como está — as duas formas
   são aceitas).
2. Confira a estrutura: precisa existir uma pasta `<pack>/` contendo
   `assets/` dentro — ou seja, `resourcepacks/<pack>/assets/minecraft/
   textures/...`. Se o zip ou a pasta vier com uma pasta de embrulho
   (`meu-pack/meu-pack/assets/...`), não é preciso promover a pasta
   interna: o loader tolera o embrulho automaticamente — funciona com
   ou sem ele, tanto no `.zip` quanto na pasta extraída.
3. Copie a pasta `<pack>` (ou o `.zip`) para uma pasta `resourcepacks/`:
   **ao lado do executável** do snapshot, ou **no diretório de
   trabalho (cwd)** — ao lançar pelo launcher, o cwd é o perfil, então
   o lugar é `versions/<versão>/profiles/<perfil>/resourcepacks/`.
4. Reinicie o jogo — ou, **a partir da v0.7, nem precisa**: com o jogo
   aberto, Opções → **Pacotes de Recursos…**, confira o pack na lista
   (ele já nasce ligado; desliga quem você não quer — na lista, o de
   baixo vence, porque o de cima carrega primeiro) e **Concluído**:
   o reload é em runtime (texturas, botões e HUD trocam na hora e
   `disabled_packs`/`pack_order` ficam no `options.json`).
   O que o motor usa do pack:
   - as **texturas de bloco e de item** da tabela abaixo
     (`textures/block/...` e `textures/item/...`, com fallback
     procedural por tile para as que faltarem);
   - os **sprites de botão de GUI** `assets/minecraft/textures/gui/
     sprites/widget/button.png` (estado normal),
     `button_highlighted.png` (hover) e `button_disabled.png`
     (desabilitado) — veja a subseção abaixo. Se o pack não tiver os
     **três**, os botões ficam nos procedurais vanilla.
5. Sem recompilar nada: trocou o pack, recarrega pela tela (ou
   reinicia, se preferir) e está valendo.

**Fallback procedural por tile:** o atlas começa procedural (gerado por
código, 48 tiles de 16×16 em grade 16×3, 256×48 — linha 0: tiles 0–15,
linha 1: tiles 16–31, linha 2: tiles 32–47; tiles 22–35 são os blocos
novos da v0.6, 36–43 são os ícones dos itens de minério (desenhados
proceduralmente, com caminho de pack `item/*.png`) e 44–47 são as faces
novas da v0.8 — topo de deepslate, topo/base de arenito e base do cacto,
com caminhos de pack próprios na tabela abaixo). Cada tile presente no pack substitui o tile
correspondente (recorte do quadrado superior esquerdo, redimensionado
nearest para 16×16 — vale textura 16×16 ou maior, ex. 32×32; numa tira
animada vertical, usa-se o primeiro frame). Tiles ausentes permanecem
procedurais. Nada precisa recompilar: basta reiniciar o jogo.

Mapeamento tile → arquivo (relativo a `assets/minecraft/textures/` — blocos em `block/`, ícones de item em `item/`):

| Tile | Arquivo | Uso |
|---|---|---|
| 0 | `grass_block_top.png` | topo da grama |
| 1 | `grass_block_side.png` | laterais da grama |
| 2 | `dirt.png` | terra (e base da grama) |
| 3 | `stone.png` | pedra |
| 4 | `oak_planks.png` | tábuas |
| 5 | `oak_log.png` | laterais do tronco |
| 6 | `oak_log_top.png` | topo/base do tronco |
| 7 | `oak_leaves.png` | folhas |
| 8 | `sand.png` | areia |
| 9 | `glass.png` | vidro |
| 10 | `water_still.png` | água |
| 11 | `bedrock.png` | rocha-mãe |
| 12 | `cobblestone.png` | pedregulho |
| 13 | `item/stick.png` | ícone do graveto |
| 14 | `item/wooden_pickaxe.png` | ícone da picareta de madeira |
| 15 | `item/stone_pickaxe.png` | ícone da picareta de pedra |
| 16 | `block/crafting_table_top.png` | topo da mesa de trabalho |
| 17 | `block/crafting_table_side.png` | laterais da mesa de trabalho |
| 18 | `block/crafting_table_front.png` | frente da mesa de trabalho |
| 19 | `item/wooden_axe.png` | ícone do machado de madeira |
| 20 | `item/stone_axe.png` | ícone do machado de pedra |
| 21 | `item/apple.png` | ícone da maçã |
| 22 | `block/sandstone.png` | arenito |
| 23 | `block/snow.png` | topo do bloco de neve |
| 24 | `block/grass_block_snow.png` | laterais do bloco de neve |
| 25 | `block/cactus_side.png` | laterais do cacto |
| 26 | `block/cactus_top.png` | topo/base do cacto |
| 27 | `block/deepslate.png` | deepslate |
| 28–35 | `block/coal_ore.png`, `iron_ore.png`, `copper_ore.png`, `gold_ore.png`, `redstone_ore.png`, `lapis_ore.png`, `diamond_ore.png`, `emerald_ore.png` | os 8 minérios |
| 44 | `block/deepslate_top.png` | topo/base do deepslate (v0.8) |
| 45 | `block/sandstone_top.png` | topo do arenito (v0.8) |
| 46 | `block/sandstone_bottom.png` | base do arenito (v0.8) |
| 47 | `block/cactus_bottom.png` | base do cacto (v0.8) |

**Sprites de botão de GUI (v0.4, opcionais):** se um pack carregado
contiver os **três** arquivos `assets/minecraft/textures/gui/sprites/
widget/button.png`, `button_highlighted.png` e `button_disabled.png`,
eles são usados como fundo dos botões vanilla das telas (título,
pausa, seleção/criação de mundo, opções, morte) nos estados normal,
hover e desabilitado, respectivamente (upload nearest-neighbor). Sem
os três, os botões usam o desenho **procedural** estilo vanilla
(gradiente cinza, borda, luz/sombra) — que é também o padrão do
snapshot, sem pack nenhum. Com um `atlas.png` de override presente, os
sprites de GUI não são carregados e os botões ficam procedurais. Os
sprites são **fatiados em 9 regiões (9-slice)** ao tamanho do botão:
os cantos/bordas do sprite são preservados e só o miolo estica, inclusive
nos botões estreitos (idioma, acessibilidade).

**Sprites de HUD (v0.7, opcionais, por grupo):** em jogo, cada grupo
abaixo é **todos-ou-nenhum** — grupo ausente/incompleto volta ao
caminho procedural/3D anterior só naquela parte, sem afetar as
demais (todos os sprites sob `assets/minecraft/textures/gui/sprites/
hud/`, upload nearest-neighbor, nenhum asset oficial acompanha o
snapshot):
- **crosshair**: `crosshair.png` (15×15 no vanilla), centrado na tela.
  Sem ele **e** com hotbar em sprite, um crosshair procedural fino
  (2 barrinhas) substitui o do passo 3D (suprimido nesse caso).
- **hotbar**: `hotbar.png` (182×22) **e** `hotbar_selection.png` —
  moldura na largura do hotbar 3D atual (45% da tela, centrada em
  baixo) com os ícones do atlas, a contagem e a barrinha de
  durabilidade desenhados por cima, e o sprite de seleção sobre o
  slot selecionado.
- **corações**: `heart/container.png` (fundo) + `heart/full.png` +
  `heart/half.png`, 10 ícones acima da hotbar à esquerda (some no
  Criativo, como o procedural).
- **fome**: `food_empty.png` (fundo) + `food_half.png` +
  `food_full.png`, 10 ícones à direita.
Sprites de HUD de **armadura, ar (bolhas) e XP ficam fora desta
fatia**. Com `atlas.png` de override, os sprites de HUD também não
são carregados (volta tudo ao procedural/3D).

**Modelos element-based (v0.8) e container GUI (v0.9):** além das
texturas acima, o loader também lê os JSONs `models/block/*.json` e
`blockstates/*.json` do pack local (pasta ou zip, em qualquer
profundidade/namespaces, pack posterior vence; JSON quebrado é
ignorado sem travar). Cada bloco é resolvido (herança de `parent`,
variáveis de textura `#…`, blockstate de variante vazia) e o mesher
desenha os **elementos** do modelo — caixas com faces/UV por face,
rotações arredondadas ao múltiplo de 90° mais próximo, inset de meio
texel e `cullface` — em vez do cubo único por bloco. Sem modelo de
pack (ou sem pack nenhum), o fallback é uma forma procedural por bloco
no código, com as dimensões pesquisadas: cubo cheio para quase tudo,
**cacto em 3 caixas** (tronco central + dois braços laterais), mesa de
trabalho com a frente voltada para oeste e as faces dos tiles 44–47
acima. Face de modelo cuja textura não resolve cai para o tile atual
do bloco. Recarregar packs pela tela de Resource Packs recompõe atlas
e modelos e remesha os chunks já carregados, sem reiniciar. As
texturas de painel `gui/container/inventory.png` e
`gui/container/crafting_table.png` são procuradas pelo menu para
inventário/bancada (**desde a v0.10 o filtro do loader
(`needed_texture_keys`) inclui as duas chaves** — na v0.9.0-gui elas
eram descartadas antes de chegar ao menu, bug provado por smoke com
pack sintético; ver Limitações). A v0.10 também carrega do pack as
**texturas de entidade** (`entity/player/*` para a skin do jogador —
steve/alex wide, planas e slim retidas, modelo wide renderizado —,
`entity/pig/pig_temperate.png` e as demais espécies do sistema de
modelos) e o arquivo solto **`skin.png`** (ao lado do exe, depois no
cwd) como fallback da skin; sem pack/arquivo, o jogador usa o
procedural por espécie/pintado.

**Atlas avulso (override):** se existir um `atlas.png` em
`$env:VOXEL_TEXTURE_DIR\atlas.png` (primeira tentativa) ou ao lado do exe,
ele é usado no lugar de tudo acima (packs inclusive), redimensionado
(nearest) para 256×48 (um override antigo 256×32 é esticado para a
grade 16×3). A busca é tolerante, nesta ordem: diretório da
variável de ambiente → diretório do exe → packs (com o fallback procedural
por tile descrito acima).

## Launcher

`voxel-skeleton/launcher.exe` (raiz do projeto, ao lado de `versions/`)
é o launcher de versões: descobre os snapshots em `versions/` a partir
da pasta do próprio exe, mostra os detalhes de cada `manifest.json` e
lança o jogo com cwd = pasta do perfil
(`versions/<versão>/profiles/<perfil>/`, com seus `resourcepacks/`,
`saves/` e `settings.json`). As configurações **do launcher** (idioma,
RAM repassada via `VOXEL_MEMORY_MB`, comportamento ao jogar) ficam em
`launcher-settings.json` na raiz, ao lado de `versions/` — separadas das
opções do jogo, que moram no próprio jogo (tela de título/pausa e
`options.json`). Antes de lançar, o launcher remove do ambiente herdado
`VOXEL_PROFILE_DIR, VOXEL_WORLD, VOXEL_SEED, VOXEL_RENDER_DISTANCE,
VOXEL_FOV, VOXEL_MEMORY_MB, VOXEL_WORLDS_DIR` (o jogo não herda valores de outro processo);
o jogo (snapshot v0.10.0-engine) ainda **ignora** `VOXEL_SEED`, `VOXEL_RENDER_DISTANCE`,
`VOXEL_FOV` e `VOXEL_MEMORY_MB` (seed vem do `meta.json`/tela de
criação, FOV/renderização/opções vêm do `options.json` do jogo, e o
limite de RAM não é aplicado) — o isolamento real do perfil é o cwd.
Detalhes, layout e como
rodar do código-fonte: [`launcher/README.md`](launcher/README.md).

## Testes

```powershell
cargo test            # lib (278 testes) + binário (44 testes) = 322 no jogo; launcher: 45 lib + 0 bin (ver launcher/README.md)
cargo test --lib      # só a biblioteca (inclui modelo de item/durabilidade, receitas/matcher de crafting, geração por bioma/minérios, atlas 256×48, modelos element-based, sneak, AO por vértice, luz do céu, regiões de UV da skin, ícones 3D e tabelas de modelos de entidade)
cargo test --bin voxel-skeleton   # só os testes do binário (spawn, HUD ancorada, geometria de container, sprint double-tap, quarentena, opções legadas, slug, dificuldade, brilho, toast de autosave, comer maçã, tempo de quebra por ferramenta, roll de maçã, pilha de cursor, ciclo F5/encurtamento de câmera, helper cardeal do F3, distância de renderização 2–16)
```

## Escopo v0.10.0-engine (sobre a v0.9.0-gui, que fecha v0.8 + v0.9) e não-objetivos

Incluído (além de tudo da v0.4 — mundo determinístico seed `1337`,
física de primeira pessoa, quebra segurando com rachaduras, colocação
com remesh, streaming de chunks, HUD corações/fome/hotbar, inventário
de 36 slots, sobrevivência completa, salvar/carregar com autosave,
ciclo dia/noite persistido, menus clássicos estilo Java em egui
(título com splash e fundo efêmero, selecionar mundo com
busca/renomear/excluir, criar mundo com modo/dificuldade/cheats e
pasta slug, carregamento progressivo em lotes com barra e %, opções
completas em multipáginas aplicadas na hora e persistidas em
`options.json` com migração do formato legado, **modo Criativo**,
**dificuldades** (Pacífica/Fácil/Normal/Difícil) no meta do mundo e o
indicador "Salvando…" do autosave):
**botões vanilla em todas as telas** (procedurais estilo Minecraft
como padrão, com estados normal/hover/desabilitado corretos),
**sprites de botão de GUI opcionais de resource pack local** (os três
sprites `gui/sprites/widget/` do pack do usuário; nenhum asset
oficial acompanha o snapshot), **título refeito na ordem de
referência** (Um Jogador, Multijogador desabilitado, fileira inferior
Idioma/Opções…/Sair/Acessibilidade) e **pausa fiel completa**
(voltar, conquistas/estatísticas, feedback/bugs, mods, opções/LAN,
salvar e sair — com os desabilitados certos) com o **mundo escurecido
atrás** (daylight × 0,55 na pausa, no inventário e na morte);
**novidade da v0.5:** modelo de item geral com durabilidade persistida,
**crafting 2×2/3×3** com as 7 receitas da fatia (tábuas, gravetos,
mesa de trabalho, picaretas e machados de madeira/pedra), **mesa de
trabalho** que abre a bancada 3×3, **ferramentas** com
velocidade/colheita/durabilidade e drops por bloco × ferramenta,
**maçã** de folhas (0,5%) e comer (fome +4 / saturação +2,4), atlas
expandido para **256×32** (ícones de item + faces da mesa) — mantidas
todas as telas/opções/criativo/dificuldades da v0.4;
**novidade da v0.6:** **geração por biomas** (6 terrestres + oceano) com
superfície por bioma (deserto de areia/arenito, planícies nevadas, praia,
fundo de oceano), **deepslate** abaixo de `y=11`, **8 minérios** em bandas
remapeadas (diamante sempre `y ≤ 17`; esmeralda só em colunas altas)
com densidade calibrada por linha, **drops de minério** com a regra da
picareta e contagens fixas (cobre ×3, redstone ×4, lápis ×6), **árvores
por bioma** (carvalho/bétula, abeto cônico, copa alta de selva) e
**cactos** no deserto — com 12 blocos novos (ids 13–24), 8 itens de
minério empilháveis e atlas expandido para **256×48**;
**novidade da v0.8 (modelos, fechada junto nesta snapshot):**
**modelos element-based de bloco de resource pack** — loader de
`models/block` + `blockstates` em runtime, mesher por elementos com
faces/UV/rotação/cullface, fallback procedural por forma sem pack
(**cacto em 3 caixas**, mesa com frente oeste) e tiles de face 44–47
em uso; **novidade da v0.9 (GUI fiel):** **HUD ancorada na hotbar**
(corações à esquerda e comida à direita logo acima dela, sprite ou
procedural), **inventário/bancada redesenhados** sobre painel estilo
container na geometria vanilla (painel claro fiel `#C6C6C6` com bisel,
bonequinho de papel, slots de armadura/offhand e livro de receitas
desabilitado — a textura `gui/container/*` do pack está fiada, mas o
filtro do loader hoje a impede de chegar ao menu, ver Limitações),
**sprint confiável** (Ctrl esquerdo/direito + double-tap de 350 ms),
**agachar** (1,31 m/s, altura 1,5, olho +1,27, proteção de borda),
**água do pack tingida** pela cor de bioma `#3F76E4` e **opções com
sliders e títulos pintados** estilo vanilla; **novidade da v0.10
(engine + modelos):** **AO por vértice** no mesher (sombreamento clássico
por vértice com flip de diagonal e a regra vanilla dos dois lados sólidos
⇒ ×0,45), **motor de luz do céu propagada 0–15** (arrays por chunk, BFS de
decaimento, relight deferido ao editar — luz derivada do terreno, saves
antigos recalculam no load), **luz por vértice** no pipeline com a curva
do dia, **fog estilo Java** (seco por distância de renderização e
submerso denso), **skin do jogador** montada no inventário (pack
`entity/player/*` → `skin.png` → pintado; modelo wide) e no mundo em
terceira pessoa, **ícones 3D de blocos** (hotbar/inventário/cursor),
**sistema de modelos de entidade** com as tabelas vanilla do jar 1.21.11
(porco, vaca, ovelha com lã e galinha temperados) exercitado pelo
**preview F6**, perspectiva **F5** (1ª → 3ª trás → 3ª frente/selfie),
overlay de debug **F3** completo e **distância de renderização 2–16**
(padrão 5 preservado; teto 16 opt-in, ~9–10 fps na máquina de
desenvolvimento); nesta fatia as chaves `gui/container/*` passam a entrar
no filtro do loader (o bug da v0.9 foi corrigido).

Fora de escopo nesta fatia (não-objetivos):

- cavernas e estruturas (a geração v0.6 é de superfície, biomas,
  minérios e vegetação apenas);
- rebind de teclas (a página Controles é somente-leitura) e sons/música;
- comandos de cheat (o campo `allow_cheats` é gravado/exibido, mas
  nenhum comando existe ainda);
- fornalha/fundição/lingotes, livro de receitas, shift-craft e as
  demais receitas/equipamentos do jogo completo (espadas, pás,
  enxadas, armaduras, encantamentos) — só as 7 receitas da fatia v0.5
  existem; mobs e entidades de item no chão (drops/resultados vão
  direto ao inventário/cursor; morrer mantém o inventário);
- multiplayer, redstone, mods (OptiFine/Forge/Fabric) e protocolo
  Java↔Rust — explicitamente por último;
- modelos/blockstates de pack além do element-based atual (rotações de
  elemento só múltiplos de 90° arredondados; face sem textura resolvida
  cai para o tile do bloco; sem variantes de blockstate além da vazia e
  sem animação de modelo) — as texturas `gui/container/*` já são efetivas
  desde a v0.10 (filtro do loader corrigido);
- mobs funcionais: a v0.10 entrega o sistema de modelos de entidade, o
  preview estático F6 e o modelo do jogador em 3ª pessoa (F5), mas sem
  IA, animação de andar ou spawn de entidades no mundo;
- física de fluidos além de nadar na água como cubo cheio.

## Limitações conhecidas

- **Sem cavernas nem estruturas:** a geração por biomas da v0.6 cobre
  superfície, minérios e vegetação; não há cavernas, ravinas, vilas ou
  outras estruturas geradas.
- **Drops de minério com contagens fixas:** cobre ×3, redstone ×4 e
  lápis ×6 são valores fixos por bloco (sem roll por veio, sem fortuna,
  sem XP de mineração); ferro/cobre/ouro dropam brutos, sem
  fornalha/fundição/lingotes nesta fatia.
- **Remapeamento de Y dos minérios:** as bandas do vanilla (−64…319)
  foram remapeadas para o mundo de 64 de altura (mar em 30, deepslate
  ≤ 11, diamante ≤ 17) — profundidades relativas preservadas, Y absoluto
  diferente do vanilla.
- **Cacto sem dano:** encostar ou quebrar cacto não causa dano nem
  lentidão; o bloco é um cubo sólido opaco comum.
- **Texturas de container do pack (corrigido na v0.10):** na v0.9.0-gui,
  `needed_texture_keys()` em `resourcepack.rs` omitia
  `gui/container/inventory.png` e `gui/container/crafting_table.png` e o
  painel de container do pack nunca chegava ao menu (provado por smoke
  com pack sintético magenta). Na v0.10 as duas chaves entraram no filtro
  (com testes de regressão): inventário/bancada usam a textura do pack
  quando presente e o painel claro fiel `#C6C6C6` na mesma geometria
  vanilla como fallback.
- **Distância de renderização 16 é pesada:** no teto (release, máquina
  de desenvolvimento) o mundo malha inteiro em ~45 s (1225 chunks
  carregados / 1089 malhados, ~288 MB) e estabiliza sem crash, mas a
  taxa fica em ~9–10 fps parado — o 16 é opt-in; o padrão continua 5.
- **Entidades e jogador em 3ª são estáticos:** o preview F6 e o modelo
  do jogador em terceira pessoa (F5) renderizam na pose atual, sem
  animação de andar nem IA/spawn (mobs funcionais são fatia futura); o
  pipeline cutout das entidades duplica o shader principal (drift futuro
  registrado no review da fatia).
- **Rodapé do título:** a tela de título ainda lê "Voxel Skeleton
  0.9.0-gui" nesta snapshot (string não atualizada para 0.10.0-engine).
- **Agachar bloqueia a descida de um degrau:** a proteção de borda
  cancela o eixo horizontal sempre que a célula abaixo do destino não
  é sólida, então descer 1 bloco agachado também para na beirada (pular
  agachado continua possível; a proteção só vale no chão).
- **Sliders das Opções:** o rótulo desenhado reflete o valor do início
  do frame durante o arrasto (atrasa 1 frame, exato ao soltar) e o
  arrasto é por posição absoluta — clicar-arrastar salta o valor para a
  posição do ponteiro; clique sem arrastar nunca altera o valor.
- **Sem rebind de teclas nem sons:** a página Controles das Opções lista
  os bindings atuais em somente-leitura ("Reconfigurar teclas chegará
  depois") e o jogo não tem nenhum efeito sonoro/música rolando —
  **nem som de clique nos botões** nesta fatia.
- **Sprites de HUD parciais:** só crosshair, hotbar (fundo+seleção),
  corações e fome (por grupo, todos-ou-nenhum com fallback
  procedural/3D); **armadura, ar e XP fora**. Com `atlas.png` de
  override, **nenhum** sprite de GUI/HUD carrega (botões e HUD
  procedurais/3D).
- **Multijogador, LAN e mods desabilitados:** o botão Multijogador do
  título e o Abrir para LAN da pausa ficam desligados (tooltip de
  protocolo) e o botão **Mods** da pausa também ("Mods chegam numa versão
  futura") — o protocolo Java↔Rust é etapa futura explícita.
- **Sprites de GUI fatiados (9-slice):** os sprites de botão de um pack
  preservam os cantos ao tamanho do botão; o texto de botões muito
  estreitos (idioma, acessibilidade) pode ficar apertado. Sem os três
  sprites, voltam os botões procedurais.
- **Cheats ainda sem comandos:** `allow_cheats` pode ser ligado na
  criação do mundo e aparece na lista de mundos, mas nenhum comando de
  cheat foi implementado ainda.
- **Crafting ainda fatiado:** sem fornalha/fundição/lingotes, sem
  livro de receitas funcional (o botão livro existe no painel, mas
  fica desabilitado com tooltip), sem shift-craft (craft em massa) e sem as demais
  receitas/equipamentos (espadas, pás, enxadas, armaduras,
  encantamentos) — só as 7 receitas da seção Crafting existem. A
  única comida é a maçã (folhas, 0,5%).
- **Sem mobs funcionais nem entidades de item:** a v0.10 tem modelos de
  entidade com preview estático (F6) e o modelo do jogador em 3ª (F5),
  sem IA/animações/spawn; drops e resultados de crafting vão direto ao
  inventário/cursor. A morte mantém o inventário inteiro (respawn no
  spawn com os itens).
- **Vidro não dropa:** quebrar vidro não produz item (nem com
  ferramenta); pedra/pedregulho/arenito/deepslate/minérios sem a
  picareta correta também não dropam nada. Folhas só dropam a maçã
  ocasional (0,5%).
- **Pilha do cursor/grade ao sair:** ao fechar o inventário, cursor e
  grade tentam voltar ao inventário; o que não couber fica na
  pilha/grade em memória (nunca some) e é tentado de volta nas trocas
  de mundo — se o inventário estiver cheio ao encerrar o processo, o
  excedente não chega ao save.
- **Tempo de quebra simplificado:** `segundos = ceil(dureza × divisor /
  velocidade) / 20` (divisor 30 com a ferramenta correta ou em blocos
  que não exigem ferramenta específica, 100 nos demais; velocidade
  madeira ×2 / pedra ×4 só com a ferramenta correta), sem
  encantamento; bedrock continua inquebrável.
- **RAM do launcher sem enforcement:** o `VOXEL_MEMORY_MB` repassado pelo
  launcher é apenas informativo nesta versão — o jogo nativo não aplica
  limite de memória.
- **Água como cubo cheio:** sem rebaixamento de superfície, fluxo ou
  propagação — o bloco de água ocupa o cubo inteiro.
- **Folhas opacas:** renderizadas como cubo opaco (alpha cheio), sem
  recorte de transparência ("fast graphics").
- **Ritmo de frames observado:** nos smokes desta máquina (debug e
  release), o espaçamento entre frames ficou em ~26–40 ms
  (≈25–38 fps) mesmo após o meshing completar. A correção visual não é
  afetada (sem erros de validação do wgpu), mas vale investigar o
  modo de apresentação da superfície em uma fatia futura.
- **Inventário cheio ao minerar:** se os drops da quebra (mais a maçã
  rolada, quando houver) não couberem no inventário, a quebra é abortada
  ao concluir — o bloco fica intacto, o progresso zera e nada é gasto
  (sem dano à ferramenta, exaustão ou maçã); o descarte é registrado no
  log. Trocar a ferramenta segurada no meio da quebra também zera o
  progresso.
- **Saves não-atômicos:** chunks e `meta.json` são gravados diretamente;
  um crash no meio de um autosave pode corromper um chunk (ele regenera a
  partir da seed) ou o `meta.json` — nesse caso o mundo recomeça fresco na
  mesma pasta e os chunks salvos são postos em quarentena
  (`chunks-corrupt-backup/`, preservados, mas não carregados).
- **Slot selecionado da hotbar:** não é persistido — ao reabrir o jogo (ou
  trocar de mundo), a seleção volta para o slot 0.
- **Spawn inicial:** a busca de coluna limpa exige grama na superfície e
  ar em todo o volume 3×3 ao redor da coluna (dx, dz ∈ [-1, 0, 1]) nas
  linhas `h+1..=h+4`; o espaço imediato do jogador nasce livre de
  tronco/folhas, mas árvores vizinhas fora desse volume ainda podem ficar
  próximas e dentro do campo de vista.

## Roadmap

- Cavernas e estruturas na geração procedural.
- Fornalha/fundição e lingotes, mais receitas/equipamentos
  (espadas/pás/…), livro de receitas e shift-craft; entidades de item
  dropadas do chão.
- Mobs e entidades em geral.
- Resource packs: modelos/blockstates mais completos (variantes além
  da vazia); as texturas `gui/container/*` já são efetivas desde a
  v0.10.
- Rebind de teclas (página Controles editável) e sons/música.
- Comandos de cheat atrás do `allow_cheats`.
- Fatia de protocolo para conversar com um servidor Java real, com a
  versão do protocolo pinada; mods (OptiFine/Forge/Fabric) por último.
- Investigar o ritmo de frames (modo de apresentação da superfície).
