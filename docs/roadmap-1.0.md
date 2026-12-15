# Roadmap 1.0 — Voxel Skeleton

Meta final: base completa fiel ao Java 26.x + geração de mundo **idêntica por
seed** ao jar + multiplayer compatível Java↔Rust (LAN primeiro, servidor
dedicado depois). Cada fase vira snapshots versionados com patches finos até
bater pixel a pixel / bloco a bloco.

## Fase 0 — preparação (feita em v0.35.x–v0.35.10)
- Camadas de render 1:1 (sólido/cutout/translúcido), modelos reais de bloco
  (mundo/mão/GUI), mão com depth-clear próprio, fonte bitmap do jar na GUI,
  perfis gráficos. WAARP como backend normal enquanto o GL não é religado.

## Fase 1 — mobs hostis (v1.0.0-alpha.1-hostiles, esta fatia)
- Roster completo do Overworld + summon-only: zombie, skeleton, creeper,
  spider, husk, drowned, stray, bogged, wither skeleton, cave spider,
  enderman (teleporte), witch, pillager, vindicator, evoker, slime,
  magma cube, phantom (voo/mergulho), warden. Poses/texturas via pack,
  tint procedural sem pack. `/summon <mob>` + ciclo F6 cobrem todos.
- Spawn por bioma/peso (superfície noturna), spawn subterrâneo (cavas),
  queima à luz do dia nos não-vivos certos, ranged por família
  (esqueleto/pilhador/bruxa/evocador), drops/HP/dano/XP por espécie.
- Pendente nesta fase (patches alpha.2+): split/escala dos slimes, escala
  do wither skeleton/warden, modelo/hat da bruxa e cabeças illager fiéis,
  sonic boom do warden, poções da bruxa, feitiços do evocador (vex/fangs),
  olhos do enderman no olhar, tridente do drowned.

## Fase 2 — geração de mundo idêntica (a pancada, depois dos hostis)
Ordem de trabalho, sempre comparando contra o jar 26.x na mesma seed:
1. **Alinhamento de Y**: o mundo atual usa Y=indexado (0 = camada MIN_Y=-64
   tem outra semântica interna); migrar para Y Java (-64..320) com migração
   de saves v2 (mundo novo para chunks gerados; edits preservados quando
   possível). Sem isso nada bate bloco a bloco.
2. **Noise pipeline do jar**: Perlin octavado semeado (`JavaRandom` já existe
   em `javarandom.rs`), samplers de continente/erosão/umidade/temperatura
   (overworld settings 26.x: continentalness, erosion, weirdness, peak/valley,
   profundidade), densidade 3D (base terrain + faltores), cave cheeses/spaghetti
   em vez do carve interim atual. Montanhas imensas vêm de peak/valley +
   ridged noise nos presets corretos — nada de heightmap simplificado.
3. **Biomas**: todos os biomas do jar com seus parâmetros (incl. **deep dark**
   com sculk/warden, **lush caves** com moss/dripstone/azaleia, mangrove,
   pale garden, cherry, jagged/stony peaks, frozen peaks, meadow, savanna,
   badlands, swamp, ocean variants, rivers, beach...), cores de água/folhagem
   e árvores/features por bioma via as mesmas tabelas do data do jar.
4. **Features/estruturas**: ores nos veios exatos, vegetação, lagos, fontes;
   estruturas com jigsaw do jar (villages, strongholds, mineshafts, temples,
   mansions, monuments, ancient cities...) geradas das mesmas receitas.
5. **Validação bloco a bloco**: harness que gera N chunks nas duas pontas
   (nosso gerador vs jar headless/dump) e conta divergências por chunk
   (alturas, biomas, blocos) até zerar nas fixtures.

## Fase 3 — dimensões e mobs restantes
- Nether (nether wart forest, basalt deltas, fortress/bastion): ghast, blaze,
  magma cube natural, piglin, piglin brute, zombified piglin, hoglin, zoglin,
  wither skeleton natural.
- End (end islands, end city): enderman populacional, shulker, endermite,
  ender dragon (boss).
- Guardião/ancião em monumentos; silverfish em strongholds; vex/ravager em
  mansões/raids; breeze em trial chambers; creaking no pale garden.

## Fase 4 — multiplayer Java↔Rust
1. **LAN (nossa net atual endurecida)**: ids estáveis por paridade
   (host ímpar/cliente par), snapshot completo no join (chunks dirty, mobs,
   itens, redstone autoritativo no host), `time_of_day` sincronizado,
   containers/placas via LAN, liveness, anti-desync de pickup.
2. **Protocolo Java 26.x**: handshake/login/play states fiéis ao jar
   (pacotes, registry data, chunks em formato de rede, entidades por
   network id, chunks authoritatives do servidor Java ou do nosso host
   para clientes Java), começando por entrar num servidor Java vanilla e
   por um cliente Java entrando no nosso host.
3. **Servidor dedicado**: binário headless `voxel-server` com o mesmo tick
   autoritativo, sem dependência de janela.

## Versões
- `v1.0.0-alpha.N` — slices de mecânica/mobs (esta fatia é a alpha.1).
- `v1.0.0-beta.N` — generation idêntica por seed (contagem de divergências
  publicada no manifest a cada beta).
- `v1.0.0-rc.N` — multiplayer Java↔Rust (LAN, depois servidor dedicado).
- `v1.0.0` — só quando base + geração + MP estiverem fiéis.
