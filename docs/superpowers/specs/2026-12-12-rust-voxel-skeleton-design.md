# Desenho — Esqueleto voxel em Rust (v0.1)

Data: 2026-12-12
Projeto: `voxel-skeleton` (pasta nova ao lado dos projetos Roblox/Lua existentes)

## Intenção

Criar primeiro o **esqueleto jogável** de um jogo de blocos em Rust, inspirado nas
mecânicas conhecidas do Minecraft Java (mundo de chunks, terreno procedural,
quebrar/colocar blocos, câmera em primeira pessoa). A fidelidade aumenta em fatias
sucessivas; a v0.1 é a fundação, não o jogo completo.

## Objetivos (v0.1)

- Janela 3D com `wgpu` + `winit` em Windows, câmera FPS com mouse capturado.
- Mundo infinito por **chunks de 16×64×16** gerados ao redor do jogador
  (HashMap de chunks carregados; descarregar os distantes).
- Geração determinística por seed (padrão `1337`): mapa de altura com ruído,
  camadas bedrock → pedra → terra → grama; areia e água perto do nível do mar;
  árvores esparsas e determinísticas dentro do chunk.
- Blocos: ar, grama, terra, pedra, tábua, tronco, folhas, areia, vidro, água,
  bedrock, pedregulho. Registro único: id, nome, tile por face, opacidade, solidez.
- **Texturas — padrão do Minecraft (resource packs):** o motor carrega packs
  locais do usuário no esquema conhecido do jogo:
  - Fontes: arquivos `.zip` e pastas dentro de `resourcepacks/` (ao lado do
    executável e no diretório de trabalho), em ordem alfabética — packs
    posteriores sobrepõem os anteriores, tile a tile.
  - Cada pack é lido como no jogo: `pack.mcmeta` na raiz (descritor, leitura
    tolerante a erro) e texturas em `assets/<namespace>/textures/<caminho>`,
    com o namespace `minecraft` prioritário dentro do pack.
  - Mapeamento tile → arquivo (relativo a `textures/`), nomes canônicos atuais:
    topo da grama `block/grass_block_top.png`, lado `block/grass_block_side.png`,
    terra `block/dirt.png`, pedra `block/stone.png`, tábua `block/oak_planks.png`,
    tronco `block/oak_log.png` (topo `block/oak_log_top.png`), folhas
    `block/oak_leaves.png`, areia `block/sand.png`, vidro `block/glass.png`,
    água `block/water_still.png` (fallback `block/water.png`), bedrock
    `block/bedrock.png`, pedregulho `block/cobblestone.png`.
  - Tile ausente no pack ⇒ textura **procedural original** gerada por código
    (fallback por tile, nunca tela preta). Textura HD de pack é reduzida para
    16×16 (nearest); textura animada em tira vertical usa só o primeiro quadro.
  - Um `atlas.png` direto (ao lado do executável ou via `VOXEL_TEXTURE_DIR`)
    continua sendo override total opcional, com prioridade máxima.
- Meshing por chunk com **face culling** (só faces expostas), rebuild do chunk
  editado, shading direcional por face (topo mais claro, como no Minecraft).
  Água/vidro em malha separada e transparente.
- Jogador: WASD, pulo, gravidade, colisão AABB eixo-separada contra o voxel sólido,
  olho a 1.62, corpo 0.6×1.8; modo voo alternável com **F** (espaço sobe, shift desce),
  natação simples na água, Esc libera o mouse.
- Interação: raycast voxel (DDA) até 6 blocos, caixa de seleção, botão esquerdo
  quebra, direito coloca o bloco da hotbar (teclas 1–9 e rodinha do mouse),
  crosshair e barra de hotbar simples na tela.
- Testes automatizados desde já: determinismo do ruído, contagem de faces no
  meshing, raycast DDA, colisão do jogador, loader de resource packs (pasta e zip).

## Não-objetivos da v0.1

- Salvar/carregar mundo em disco (edições vivem só em memória).
- Mobs, inventário completo, crafting, ferramentas, vida/fome, ciclo dia/noite,
  sons, redstone, multiplayer, menus fiéis, iluminação dinâmica propagada,
  compatibilidade com mundos/Java ou com os assets internos do Minecraft.
- Resource pack **completo**: nesta fatia só a parte de texturas no esquema de
  pastas/zip. Ficam para uma fatia própria: `models/block/*.json` e blockstates
  (geometria/UV/rotação por modelo), camadas de tint/overlay (ex.: grama),
  animação de textura via `.mcmeta` e fontes HD acima de 16px no atlas. Packs
  que só substituem PNGs funcionam; packs que mudam a geometria dos modelos
  terão as texturas aplicadas ao nosso cubo.

## Restrições

- **Clean-room:** nenhum código, textura ou dado extraído do jogo da Mojang entra
  no repositório. O comportamento é calibrado pelas regras conhecidas do gênero.
  Resource packs são arquivos locais do usuário, lidos só em tempo de execução e
  fora do repositório (`resourcepacks/` no `.gitignore`).
- "Funcionar exatamente como o Java" é meta de **sensação e regras jogáveis**,
  aproximada fatia a fatia — não igualdade bit a bit de sistemas internos.
- **Direção futura — cliente de servidor Java:** o plano de longo prazo inclui este
  player Rust conectando num servidor Minecraft Java. Isso é um subsistema separado
  (slice de protocolo, pós-v0.1), não uma consequência automática do esqueleto:
  exige versão de protocolo pinada, login legítimo, criptografia/compressão e os
  pacotes de play/chunk/entidade daquela versão, além de trocar o registro de
  blocos do esqueleto por um data-driven (nomes `minecraft:*`, propriedades e
  block states). Para não fechar portas, o esqueleto já nasce com nomes canônicos
  nos blocos e com mesher/física lendo o mundo só via `get_block`.
- **Direção futura — launcher de versões:** após a v0.1, cada grande mecânica
  vira uma versão numerada acessível por um launcher (a v0.1 é a primeira
  entrada). A convenção nasce no fechamento desta fatia (snapshot da build +
  manifesto por versão com mecânicas/changelog); o launcher em si é fatia
  própria, desenhada quando houver uma segunda versão para comparar — ele lê
  os manifestos, isola packs/mundos por perfil e lança o exe da versão escolhida.
- Rust **não está instalado** nesta máquina (`rustc`/`cargo` ausentes): o passo 0
  do plano é instalar a toolchain stable via rustup (perfil minimal).
- Dependências de leitura de packs: `zip` (packs `.zip`) e `serde_json`
  (`pack.mcmeta`), além de `image` para decodificar PNGs.
- Desempenho alvo: ~60 FPS em PC comum a ~8 chunks de raio; meshing ingênuo
  primeiro, otimizações (greedy meshing, threads) só quando houver medição.

## Abordagens consideradas

1. **Rust + wgpu + winit (escolhida):** renderer transparente e moderno, controle
   fino de chunks/mesh/VBO; caminho mais curto até algo jogável e performático.
2. Rust + Bevy: forte para entidades/itens depois, mas voxel exige mesh/render
   customizado de qualquer forma e o compile é bem mais pesado agora.
3. Rust + OpenGL: tutoriais abundantes, API datada e pior para escalar chunks.

## Estrutura prevista (módulos)

- `src/main.rs` — janela, loop principal, input.
- `src/world.rs` — chunks, geração por seed, acesso/edição de blocos.
- `src/block.rs` — registro de blocos e tiles do atlas.
- `src/texture.rs` — atlas procedural, composição tile a tile e mapeamento tile → caminho do pack.
- `src/resourcepack.rs` — descoberta e leitura de packs (zip/pasta, `pack.mcmeta`, namespace `minecraft`).
- `src/mesher.rs` — construção de vértices por chunk (opaco/transparente).
- `src/player.rs` — física AABB, voo, natação.
- `src/raycast.rs` — DDA voxel.
- `src/render.rs` — pipeline wgpu, culling de chunks por distância, HUD simples.

## Critérios de aceite da v0.1

1. `cargo run` abre a janela e o jogador anda/pula/voa e colide com o terreno.
2. Horizonte com chunks gerados infinitamente ao caminhar (sem crash ao descarregar).
3. Quebrar/colocar blocos funciona com mira, seleção visível e hotbar trocável.
4. `cargo test` passa (ruído, meshing, raycast, colisão, resource packs).
5. Sem nenhum asset da Mojang no repositório; packs e `atlas.png` externos são
   opcionais, locais, e um pack colocado em `resourcepacks/` troca os tiles
   correspondentes sem recompilar o jogo.
