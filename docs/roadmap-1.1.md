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

## Inventario criativo - constantes do jar 1.21.11 (verificadas)

Classes certas (o mapa antigo `dkl` = criativo estava errado):
`gua` = CreativeModeInventoryScreen, `dkk` = CreativeModeTab,
`dkl` = CreativeModeTabs.

- Painel 195x136 (`this.d`/`this.e`).
- Grade 9 colunas x 5 linhas (`K`/`J`): itens em (9+18c, 18+18r); hotbar
  no y=111/112; slot de destruicao em (173, 112).
- Abas 26x32 (`L`/`M`): topo em y=-32, baixo em y=+136; x = 27*h;
  right-aligned (search/inventario): x = 195 - 27*(7-h) + 1;
  icone em (x+13-8, y+16-8), +1 no topo/-1 embaixo.
- Campo de busca: (82, 6, 80x9).
- Scrollbar: x=175, y=18, trilho de 112 px, thumb 12x15.
- Abas do vanilla: Building Blocks, Colored Blocks, Natural Blocks,
  Functional Blocks, Redstone Blocks, Tools & Utilities, Combat,
  Food & Drinks, Ingredients, Spawn Eggs, Op Blocks + Search +
  Inventory (essas duas right-aligned). Hoje temos 5 abas (All=Search,
  Blocks, Tools, Food, Eggs) mapeadas nos slots 1:1 em `menu.rs`
  (`creative_tab_placement`), panel sheet por aba e scroller do pack.

## Modelos de entidade - pipeline (`scripts/extract_entity_models.py`)

- Descoberta: grafo de referencias do constant pool; classes de modelo
  referenciam `hdl` (CubeListBuilder) e `hdi` (PartPose); a classe de bake
  `hdd` (LayerDefinitions) referencia 112 delas; `hdf` (ModelLayers) da os
  nomes ("zombie", "witch", ...).
- Parse: `hdl.c().a(u,v).a().a(x,y,z,w,h,d,deform[,u,v])` vira cubo
  (multi-cubo por lista, texOffs por cubo, mirror por flag), `hdi.a(x,y,z
  [,rx,ry,rz])`/`hdi.b(rx,ry,rz)` vira pose.
- Hoje: 279 camadas resolvidas, 279 com metodo de mesh, 225 com tamanho de
  textura, 163 emitidas como arvore de partes.
- Proximo: `entity.rs` precisa de hierarquia pai/filho de verdade (hoje as
  partes sao achatadas em pivo + Euler XYZ, que nao compoe exato -
  `EntityPart` deve ganhar indice de pai e o mesher compor matrizes), e o
  renderer de box-UV ja existe (`FACES`/`face_rects_px`). Depois trocar os
  modelos escritos a mao pelos dados gerados e comparar com o Java.

## Registro de blocos - estado (v1.1.3)

- `scripts/gen_block_registry.py` resolve os 1168 blockstates do jar (modelo
  padrao pela cadeia de parents, textura por face) e gera
  `src/block_data.rs`: nome canonico, tiles por face (Top, Bottom, North,
  South, East, West) e flag de item para os 1019 blocos que ainda nao
  existiam.
- `Block` ganhou a cauda gerada como `Block::Other(u16)` (ids 256..) -
  `id`/`from_id`/`name`/`canonical_name`/`tile` consultam as tabelas.
  `BLOCK_COUNT` = 256 + 1019 e `item_blocks()` alimenta o criativo.
- Atlas cresceu para 2048 tiles (256x2048 px, grade de 16 colunas):
  636 texturas novas, 1148 slots em uso.
- Pendente: hardness/drops por bloco (hoje default 1.5/auto-drop), estados
  por posicao (save v4) e variants/multipart no mesher, nomes localizados
  do pack, abas completas do criativo.

