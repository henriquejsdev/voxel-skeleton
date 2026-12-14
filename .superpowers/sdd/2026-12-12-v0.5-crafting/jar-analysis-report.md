# Análise do jar local do Minecraft Java — dados p/ o roadmap v0.6 e protocolo

Método: leitura somente via `System.IO.Compression.ZipFile`, em memória. Nada foi
executado, descompilado ou copiado para o repo. Números abaixo são constantes
factuais resumidas, com palavras próprias — nenhum JSON integral está neste relatório.

## 1. Jar(s) encontrado(s) / caminhos tentados

**Analisado em profundidade (vanilla, release):**

| Versão | Caminho absoluto (só neste relatório local) | Tamanho |
|---|---|---|
| 1.21.11 | `C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar` | 31.152.600 bytes (≈29,7 MiB) |

- `META-INF/MANIFEST.MF`: `Main-Class: net.minecraft.client.Main` (o resto é a lista
  de SHA-384 por entrada do jar).
- `version.json` dentro do jar: id `1.21.11`, `world_version` 4671,
  **`protocol_version` 774**, pack de dados 94.1, pack de recursos 75.0.
- Classes na raiz com nomes ofuscados (`a.class`, `gds.class`, …); só existe
  `net/minecraft/obfuscate/DontObfuscate.class` como exceção anotada.

**Também presente e conferido por contagens (cruzamento):**
`C:\Users\atale\AppData\Roaming\.minecraft\versions\1.20.1\1.20.1.jar`
(23.028.853 bytes; `version.json`: world 3465, **protocolo 763**).

**Outros jars vanilla na mesma pasta** (não analisados em profundidade):
`1.0` (2,4 MB), `1.8` (7,7 MB), `26.3` (41,5 MB) e clássicos `c0.0.11a`,
`c0.0.13a`, `c0.0.13a_03`, `c0.30_01c`. Há ainda cópias idênticas sob nomes de
loader (Fabric/Forge) e dezenas de jars de mods dentro de `versions\FPS\.fabric\…`
— ignorados por não serem o jogo vanilla.

**Caminhos tentados sem resultado útil:**
- `%LOCALAPPDATA%\Programs\Minecraft Launcher` — não existe.
- `C:\Program Files (x86)\Minecraft Launcher` — não existe.
- `Downloads\*.jar` — só mods em `Downloads\mods\…` (Forge 1.20.1), nenhum jar do jogo.
- Glob `**/*.jar` dentro do projeto `Projeto Padrão` — **zero** jars.
- Pasta `versions\1.21.10\` existe, mas contém apenas `1.21.10.json`, sem o jar.
- **Não há jar 1.21.1 local** (ver §4 — o plano atual do projeto cita 1.21.1/protocolo 767
  como candidata; o jar local equivalente é o 1.21.11/protocolo 774).
  Se um dia for preciso o 1.21.1 exato: instalar/abrir o launcher oficial, rodar
  essa versão uma vez — o jar cai em `.minecraft\versions\1.21.1\` sozinho.

## 2. Inventário por categoria (contagens de entradas no zip)

Jar principal **1.21.11** (28.163 entradas no total):

| Categoria | Qtd |
|---|---|
| `data/minecraft/recipe/` | 1.470 |
| `data/minecraft/worldgen/configured_feature/` | 224 |
| `data/minecraft/worldgen/placed_feature/` | 258 |
| `data/minecraft/worldgen/biome/` | 65 |
| `data/minecraft/loot_table/blocks/` | 1.083 |
| `data/minecraft/damage_type/` | 50 |

Texturas em `assets/minecraft/textures/` por subpasta: `block` 1.210, `item` 792,
`entity` 631, `gui` 565, `particle` 255, `painting` 52, `trims` 57, `mob_effect` 40,
`map` 37, `misc` 20, `environment` 14, `font` 5, `colormap` 3, `effect` 1.

Cruzamento **1.20.1** (20.953 entradas) — atenção à renomeação entre versões:
`recipes/` (plural) 1.174 em vez de `recipe/`; `loot_tables/blocks/` (plural) 925;
biomes 64; configured 194; placed 231; damage_type 44. Ou seja: **os caminhos de
dados mudaram de singular/plural entre 1.20.1 e 1.21.11** — código que lê dados do
jar precisa saber a versão pinada.

## 3. Tabelas resumidas

### 3.1 Minérios — configured (veio) + placed (onde/quando)

Hosts verificados nos alvos: cada minério overworld tem dois alvos,
`tag_match` em `minecraft:stone_ore_replaceables` → minério em pedra, e
`minecraft:deepslate_ore_replaceables` → variante em deepslate.
Minérios do Nether têm alvo único (netherrack). "Tamanho" = nº máximo de blocos
por tentativa de veio; "descarte" = chance de abortar o veio ao expor ao ar.
Contagem = tentativas por chunk (16×16); altura como escrita no JSON
(`absolute` = Y direto; `above_bottom`/`below_top` = relativos — ver §5).

| Minério (placed) | Configured (tam./descarte) | Tentativas/chunk | Altura Y | Forma |
|---|---|---|---|---|
| coal_lower | buried 17 / 0,5 | 20 | trapezoid −0…192 abs | — |
| coal_upper | coal 17 / 0 | 30 | uniform 136…topo (below_top 0) | — |
| iron_upper | iron 9 / 0 | 90 | trapezoid 80…384 abs | — |
| iron_middle | iron 9 / 0 | 10 | trapezoid −24…56 abs | — |
| iron_small | iron_small 4 / 0 | 10 | uniform acima do fundo…72 | veio pequeno |
| gold | gold_buried 9 / 0,5 | 4 | trapezoid −64…32 abs | enterrado |
| gold_lower | gold_buried 9 / 0,5 | uniform(0..1) tentativas | uniform −64…−48 abs | enterrado |
| gold_extra | gold 9 / 0 | 50 | uniform 32…256 abs | — |
| diamond | diamond_small 4 / 0,5 | 7 | trapezoid above_bottom −80…80 | — |
| diamond_buried | diamond_buried 8 / 1,0 | 4 | trapezoid above_bottom −80…80 | enterrado |
| diamond_medium | diamond_medium 8 / 0,5 | 2 | uniform −64…−4 abs | — |
| diamond_large | diamond_large 12 / 0,7 | rarity 1/9 chunks | trapezoid above_bottom −80…80 | — |
| redstone | redstone 8 / 0 | 4 | uniform fundo…15 | — |
| redstone_lower | redstone 8 / 0 | 8 | trapezoid above_bottom −32…32 | — |
| lapis | lapis 7 / 0 | 2 | trapezoid −32…32 abs | — |
| lapis_buried | lapis_buried 7 / 1,0 | 4 | uniform fundo…64 | enterrado |
| copper | copper_small 10 / 0 | 16 | trapezoid −16…112 abs | — |
| copper_large | copper_large 20 / 0 | 16 | trapezoid −16…112 abs | — |
| emerald | emerald 3 / 0 | 100 | trapezoid −16…480 abs (quase sempre acima do mundo → raro) | — |
| debris_small (Nether) | ancient_debris_small 2 / 1,0 | sem filtro count/rarity | uniform 8 acima do fundo…8 abaixo do topo | — |
| ancient_debris_large | ancient_debris_large 3 / 1,0 | sem filtro count/rarity | trapezoid 8…24 abs | — |
| gold_nether | nether_gold 10 / 0 | 10 | uniform 10…10 (fundo/topo do Nether) | — |
| quartz_nether (Nether) | quartz 14 / 0 | 16 | uniform 10…10 | — |

Leituras rápidas p/ v0.6: ferro domina em volume (90+10+10 tentativas);
carvão é o recurso "de superfície" (30 tentativas altas); diamante concentra-se
no fundo do mundo em 4 variantes (pequena/média/grande/enterrada) somando
~13 tentativas + 1/9; esmeralda é deliberadamente rara (100 tentativas de
veio de 1–3 blocos espalhadas por ~500 de altura).

Outros configured de enxerto (não-minério, só tamanhos): andesite 64, diorito 64,
granito 64, tufo 64, argila 33, terra 33, cascalho 33, blackstone 33, magma 33,
soul_sand 12, infested 9.

### 3.2 Biomas principais — clima e cores

| Bioma | Temper. | Chuva (downfall) | Precipitação | Água | Céu |
|---|---|---|---|---|---|
| plains | 0,8 | 0,4 | sim | `#3f76e4` | `#78a7ff` |
| desert | 2,0 | 0,0 | **não** | `#3f76e4` | `#6eb1ff` |
| forest | 0,7 | 0,8 | sim | `#3f76e4` | `#79a6ff` |
| snowy_plains | 0,0 | 0,5 | sim (neve) | `#3f76e4` | `#7fa1ff` |
| taiga | 0,25 | 0,8 | sim | `#3f76e4` | `#7da3ff` |

Achados: **não há** `grass_color_modifier`/`foliage_color_modifier` nesses JSONs
na 1.21.11 — `effects` só traz `water_color` (idêntica nos 5). O tom de grama/
folha no jogo vem das texturas `colormap/` combinadas com temperatura/umidade
do bioma (conta feita pelo motor, não pelo JSON). Único atributo extra relevante:
desert marca `snow_golem_melts: true` e música ambiente própria.

### 3.3 Receitas além do nosso subset

Nosso subset (spec v0.5): tronco→4 tábuas (shapeless), 2 tábuas verticais→4 gravetos,
2×2 tábuas→bancada, picaretas e machados de madeira/pedra.

Contagem por tipo no jar (1.470 arquivos): `crafting_shaped` 706, `crafting_shapeless`
320, `stonecutting` 254, `smelting` 73, `crafting_transmute` 32 (novo na 1.21.11),
`blasting` 25, `smithing_trim` 18, `smithing_transform` 12, `campfire_cooking` 9,
`smoking` 9, e 12 tipos `crafting_special_*` (mapa clonar/estender, banner duplicar,
livro clonar, reparo, foguete/estrela de fogo, tingir armadura, ponta de flecha…).

Notáveis p/ próximos passos (por nome de arquivo, padrões shaped/shapeless/fundição):
- **Mesma família do subset, próximo tier**: `iron/golden/diamond_pickaxe`, `iron_axe`,
  `wooden/stone/iron_shovel`, `…_sword`, `…_hoe` — só muda o material no padrão.
- **Fundição (smelting/blasting)**: `iron_ingot_from_smelting_raw_iron`,
  `…_from_blasting_iron_ore`, idem ouro (12 arquivos só nesses dois metais);
  exige furnace+fuel, fora do matcher de grade atual.
- **Utilitários de grade única**: `furnace` (8 pedras), `chest`, `torch`, `bow`,
  `arrow`, `bucket`, `shield`, `shears`, `flint_and_steel`, `compass`, `map`,
  `minecart`, `rail`, `ladder`, `lantern`, `soul_torch`.
- Fora do matcher (não-grid): os 254 `*_stonecutting`, smithing, campfire/smoking —
  só fazem sentido com essas estações/blocos implementados.

### 3.4 Damage types (50 ids)

`arrow, bad_respawn_point, cactus, campfire, cramming, dragon_breath, drown,
dry_out, ender_pearl, explosion, fall, falling_anvil, falling_block,
falling_stalactite, fireball, fireworks, fly_into_wall, freeze, generic,
generic_kill, hot_floor, in_fire, in_wall, indirect_magic, lava, lightning_bolt,
mace_smash, magic, mob_attack, mob_attack_no_aggro, mob_projectile, on_fire,
out_of_world, outside_border, player_attack, player_explosion, sonic_boom, spear,
spit, stalagmite, starve, sting, sweet_berry_bush, thorns, thrown, trident,
unattributed_fireball, wind_charge, wither, wither_skull`

Detalhe amostrado (fall, generic, magic, lava, drown): `scaling`
`when_caused_by_living_non_player` nos 5; `exhaustion` 0 em todos exceto `lava` (0,1);
só `fall` traz `death_message_type` (`fall_variants`). Nota: a fome é **`starve`**,
não `starvation`.

## 4. Mapa: dado do jar → módulo nosso

### v0.6 (geração)

| Dado do jar | Módulo consumidor | Uso |
|---|---|---|
| placed_feature `ore_*` (contagem, altura, forma) | `src/world.rs` (geração de chunk) | tabela de tentativas por chunk + amostradores trapezoid/uniform |
| configured_feature `ore_*` (tamanho, descarte, hosts) | novo `src/ore.rs` (tabelas) + `world.rs` | passeio aleatório do veio substituindo só o host (pedra/deepslate), abortando em exposição ao ar |
| biomas (temp/downfall/precipitação/céu/água) | `world.rs` + `noise.rs` | seleção de bioma por ruído de temperatura/umidade; areia/neve/grama por coluna |
| tint por temperatura/umidade via `colormap/` | `src/texture.rs` (hoje tint de plains fixo) | substituir a constante pela conta por bioma |
| `loot_table/blocks/` (1.083) | `src/block.rs` + `src/inventory.rs` | drops ao minerar (hoje a lógica é nossa) |
| texturas `block/` (nomes) | `src/texture.rs` / `src/resourcepack.rs` | candidatos de tile do atlas por nome canônico |

**Divergência de altura a decidir na v0.6:** nosso mundo tem `CHUNK_Y = 64` e
`SEA_LEVEL = 30` com y=0 no fundo; o vanilla usa Y −64…319 (384) e nível do mar ~63.
As faixas de minério acima precisam de remapeamento (ex.: comprimir/offset) —
não dá para copiar os números crus.

### Fatia de protocolo (última etapa)

| Dado do jar | Módulo consumidor | Uso |
|---|---|---|
| `version.json` (protocolo 774, world 4671, packs 94.1/75.0) | futuro módulo de rede | pin da versão + handshake/status |
| nomes canônicos `minecraft:*` (blocos/itens nos JSONs) | `src/block.rs` (`canonical_name` já existe), `src/inventory.rs` | ids estáveis p/ pacotes, sem depender de classe ofuscada |
| `damage_type/` ids | `src/survival.rs` | enum de causas de dano alinhado ao servidor |
| `recipe/` ids e tipos | `src/crafting.rs` | validação autoritativa futura (servidor manda a receita) |
| `data/` JSONs em geral | nenhum módulo de leitura de jar em runtime | referência de desenho, não dependência: o clone lê packs do usuário, não o jar oficial |

**Por que os dados, e não as classes:** o jar oficial é ofuscado (classes `a`, `b`,
`gds$1`… sem mapeamentos embutidos). Portar classe desofuscada seria manutenção
infinita a cada snapshot e briga jurídica. Os JSONs de dados, os nomes
`minecraft:*` e o `version.json` **são** a superfície estável e legível; o resto
do protocolo (pacotes, login, compressão) se apoia na documentação pública do
protocolo da versão pinada. **Decisão pendente:** o plano atual cita 1.21.1/767,
mas o jar local analisado é 1.21.11/774 (e há 1.20.1/763). Re-pinar para 774
(barato, já está na máquina) ou gerar o 1.21.1 via launcher oficial antes da fatia.

## 5. Limites do que foi verificado

- Verificado: existência/tamanho/hash de SHA-256 dos jars citados; manifesto e
  `version.json`; contagens por categoria dos dois jars; os 5 biomas (JSON pleno);
  tamanhos/descarte de **todos** os 32 configured `ore_*`; placed detalhado de 23
  variantes de minério; tipos de receita contados nos 1.470 arquivos (via regex
  no campo `type` — um arquivo tem chaves duplicadas `I`/`i` que quebram o parser
  ingênuo do PowerShell); 5 de 50 `damage_type` lidos em detalhe.
- **Não** verificado: hosts dos minérios do Nether individualmente (alvo único,
  tag não conferida); semântica exata de `above_bottom`/`below_top` e de
  "sem filtro count ⇒ 1 tentativa/chunk" (presumidas da convenção vanilla, não
  testadas em runtime); alturas convertidas para o nosso `CHUNK_Y` (decisão aberta);
  jars 26.3/clássicos e qualquer pasta fora dos caminhos do brief; nenhuma classe
  foi aberta além da listagem de nomes.
- Nada foi executado; nenhum arquivo do jar foi copiado ou extraído para o repo.
