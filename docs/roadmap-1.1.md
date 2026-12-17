# Roadmap 1.1 - Voxel Skeleton

Objetivo da linha 1.1: fidelidade visual 1:1 com o Minecraft Java 1.21.11
(menus primeiro, depois o registro completo de blocos/itens/entidades),
sempre em patches finos (`1.1.x`) com a suite verde e pacote versionado em
`versions/`.

## Fatias

1. **v1.1.0 - tela de título vanilla.** Layout exato do `gsd`/`gjw`/`gkm`:
   escala de GUI (`Window.calculateScale`), logo 256x44 + edition 128x14,
   splash rotacionado -20 graus com pulso `1.8 - |sin(ms)| * 0.1`, botoes
   200x20 (Singleplayer/Multiplayer/Realms), linha Options/Quit 98x20 com
   botoes quadrados de idioma/acessibilidade, credito e versao embaixo.
   Strings de idioma e splashes vem do pack em runtime.
2. **v1.1.1 - panorama do Java.** Cubemap `panorama_0..5` do pack
   (ordem de faces GL `[1,3,5,4,0,2]`), FOV 85, rotacao lenta e blur do
   `menuBackgroundBlurriness`. Hoje mostra o mundo 3D como fundo.
3. **v1.1.2 - telas de opcoes e pausa.** Layout vanilla (fundo de terra,
   titulo, lista rolavel, Done embaixo) e a grade do `grx` (Back to Game,
   Advancements, Statistics, feedback, Options, LAN, Save and Quit).
4. **v1.1.3 - inventario criativo vanilla.** Abas iguais ao
   `CreativeModeInventoryScreen` (Building Blocks, Colored Blocks,
   Natural, Functional, Redstone, Tools, Combat, Food, Ingredients,
   Spawn Eggs, Operator) + busca, com todos os itens registrados.
5. **v1.1.4+ - registro completo de blocos.** Enum `Block` gerado dos
   blockstates do jar 1.21.11 (1168 hoje; temos 256 variantes e 161
   nomes) com estado por posicao (facing/half/waterlogged/...), save v4,
   modelos resolvidos dos JSONs do pack (variants e multipart), hitboxes
   por forma.
6. Depois: entidades/mobs restantes, itens, receitas.

## Auditoria da lacuna de blocos (2026-12-17)

- blockstates no jar: 1168; variantes nossas: 256; nomes canonicos: 161.
- Faltam 1019 blockstates. Por familia: slab 58, stairs 55, sign 48,
  wall 25, carpet 18, door 17, sapling 17, trapdoor 17, pane 17, plate 16,
  bed 14, log 14, candle 14, banner 32, terracotta 26, concrete 16,
  wool 16, glass 17, copper 22, fan 20...
- 5 nomes nossos nao existem no jar (`sandstone_slab_top`,
  `sandstone_stairs_{east,north,south,west}`): sao estados inventados como
  variantes separadas - o novo registro deve modelar estado de verdade.

## Notas tecnicas

- **Modelos exatos do Java**: nada e reconstruido. O pack do operador
  entrega `blockstates/*.json` + `models/block/*.json` + texturas em
  runtime (`resourcepack.rs::load_pack_models`, resolvidos por
  `build_block_models` em `main.rs`). O trabalho e nosso registro de
  blocos e o resolvedor de estados (variants com x/y e multipart), nao a
  geometria.
- Estado por posicao exige guardar um byte de estado junto do id u16 no
  chunk (save v4), com migracao de mundos antigos (estado default).
- Hitbox por bloco/estado vem das shapes do jar (`VoxelShape`), tabela
  gerada a partir do mc-jar - cama, cerca, carpete, escada, slab.
