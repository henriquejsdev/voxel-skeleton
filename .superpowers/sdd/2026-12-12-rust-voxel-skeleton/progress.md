# SDD ledger — plan: docs/superpowers/plans/2026-12-12-rust-voxel-skeleton.md
Spec: docs/superpowers/specs/2026-12-12-rust-voxel-skeleton-design.md

## Rulings (setup)

- Ruling: workspace = `voxel-skeleton/` novo (sem worktree; pai não é repo git e o
  projeto é pasta isolada nova) — why: Task 0 do plano já cria o projeto do zero;
  cost if wrong: baixo, é só uma pasta nova reversível.
- Ruling: `git` e `bash` estão ausentes da máquina (verificado: não estão no PATH
  nem em `C:\Program Files\Git`), então os passos "Commit" do plano e os scripts
  bash do SDD (`task-brief`, `review-package`) são substituídos por ledger,
  briefs e relatórios manuais em `.superpowers/sdd/2026-12-12-rust-voxel-skeleton/`
  e review sobre os arquivos reais — why: não travar o plano num ambiente sem
  essas ferramentas; cost if wrong: perde-se o histórico por tarefa (recuperável
  instalando Git depois e fazendo um commit inicial do esqueleto pronto).
- Ruling: subagentes sem parâmetro `model` explícito (modelo da sessão) — why:
  regra do harness proíbe fixar modelo sem pedido explícito do usuário;
  cost if wrong: custo maior por subagente, mitigado pelo escopo pequeno das tarefas.

## Pre-flight scan

Pairs sharing files/interfaces:
- T0×T7: Cargo.toml fixa wgpu 24 / winit 0.30 / bytemuck 1 / image 0.25 / zip 2 /
  serde_json 1; T7 consome exatamente essas majors — OK.
- T1×T2: ids/tile de Block (T1) usados pela geração (T2: Bedrock/Water/Grass…) — OK.
- T1×T3: `Block::tile` produz 0..12; `TILE_PATHS[0..12]` do T3 casa tile a tile
  (0 grass_top, 1 grass_side, 2 dirt, 3 stone, 4 oak_planks, 5 oak_log,
  6 oak_log_top, 7 oak_leaves, 8 sand, 9 glass, 10 water_still, 11 bedrock,
  12 cobblestone) — OK.
- T1×T4: `Block::tile(face)` + `is_opaque/is_transparent` consumidos pelo mesher — OK.
- T2×T4: mesher lê vizinhos via `World::get_block` (Air fora do carregado);
  T7 carrega raio 6 e desenha raio 5, sobra 1 chunk de margem p/ culling de borda — OK.
- T2×T6: física lê `get_block` (Air fora do loaded); T7 roda `ensure_area` antes
  da física todo frame — OK (ordem obrigatória em T7).
- T3×T7: `load_startup_atlas()` é a única entrada de textura do renderer — OK.
- T4×T7: `Vertex` (pos/uv/shade) é o formato único de vértice; pipelines de T7
  compartilham esse layout — OK.
- T5×T7: `RayHit { block, normal, dist }` usado p/ seleção (highlight) e
  colocação (block+normal) — OK.
- T6×T7: `Player` campos e `InputState` precisam ser `pub` (main.rs os lê/escreve);
  `block_cell_intersects_player` chamado na colocação — OK com `pub` explícito.
- T3 internal: tira animada (16×64) → primeiro quadro via crop `min(w,h)`; teste (e)
  cobre — OK.
- T2 internal: árvores com margem 2 (tronco em 2..13, copa ±2 ⇒ 0..15) não cruzam
  a borda do chunk — OK.
- T4 internal: `dirty_chunks_for_edit(16,0)` ⇒ lx=0 ⇒ inclui (0,0) e (1,0) como no
  teste especificado — OK.
- T7 internal: sentinela `uv.x < 0` p/ linhas exige o branch no fragment shader
  antes de amostrar a textura; HUD usa pipeline sem depth test — OK, dispatch de T7
  deve repetir esses dois pontos.
- T0 conflict: plano assume `git` p/ init/commits; máquina não tem git/bash →
  ruling acima substitui commits e scripts; restante de T0 (rustup + scaffold) intacto.
- T6 internal: convenção yaw (0=+Z) e sinal do pitch ficam com o implementador de
  T6/T7, desde que consistentes entre `look_dir`, movimento e mouse — dispatch de
  T7 fixa `dir = [sin(yaw)*cos(pitch), sin(pitch), cos(yaw)*cos(pitch)]`, pitch>0 = cima.

Scan clean apart from the T0/git conflict ruled above. Proceeding.

## Ruling pós-dispatch — compatibilidade futura com servidor Java (pedido do usuário)

- Objetivo de longo prazo do usuário: player deste cliente Rust conectando num
  servidor de Minecraft Java. Isso NÃO é parte da v0.1 (single-player local) e
  NÃO acontece automaticamente ao terminar o esqueleto.
- Ruling: tratar como fatia/subprojeto separado pós-esqueleto ("slice de
  protocolo"), com versão de protocolo pinada escolhida antes de começar
  (candidata: 1.21.1 / protocolo 767, muito usada em servidores; servidor vanilla
  expulsa cliente com protocolo diferente). Escopo esperado dessa fatia: login
  legítimo (fluxo Microsoft/Xbox/Minecraft Services em servidores online; modo
  offline de servidor local primeiro), handshake+login+configuração, criptografia
  AES-CFB8 e compressão zlib, pacotes de play (join, chunk data com paleta de
  block states, entidades, posição/teleporte), movimento reportado ao servidor.
- Ruling (vale já): (1) T1 ganha `Block::canonical_name()` com nomes `minecraft:*`
  (grass_block, oak_log, water…) — mesmos nomes dos arquivos de resource pack;
  (2) mesher/física só acessam o mundo via `World::get_block` (nunca o HashMap de
  chunks), para um futuro mundo vindo da rede reutilizar mesher/render/player;
  (3) o enum de 12 blocos é andaime do esqueleto — o slice de protocolo deve trocar
  o registro por um data-driven (nome+propriedades+estados da versão alvo), não
  expandir o enum à mão.
- Ruling: nenhuma dependência de rede entra agora (YAGNI); Task 0 em curso não muda.

## Ruling — sistemas têm que conversar (contrato de integração)

- Pedido do usuário: os sistemas devem funcionar da mesma forma/conversar entre si.
- Ruling: as seções "Interfaces / Produces" do plano são contrato vinculante entre
  tarefas — assinaturas, nomes, valores (ids, tiles, constantes), convenção de
  coordenadas (x=leste, y=cima, z=sul) e unidades (blocos = metros) não podem ser
  reinterpretados por um implementador. Divergência necessária ⇒ `NEEDS_CONTEXT`
  ao controlador, nunca variação silenciosa. O reviewer de cada tarefa confere
  conformidade com as interfaces das tarefas vizinhas, além do spec da própria tarefa.
- Execução contínua: assim que a Task 0 entregar (Rust instalado + scaffold),
  despachar Task 1 (brief já preparado em `task-1-brief.md`) sem pausa para
  confirmação, e seguir tarefa a tarefa com review entre elas.

## Task 0 report — DONE_WITH_CONCERNS (handling: observações de ambiente, seguir para review)

- Build verde no projeto real (8m24s; incremental 0.86s), deps exatas
  (wgpu 24.0.5 / winit 0.30.13 / bytemuck 1.25.2 / image 0.25.10 / zip 2.6.1 /
  serde_json 1.0.157), cargo/rustc 1.100.1. Arquivos: Cargo.toml, src/main.rs,
  .gitignore, Cargo.lock.
- Ruling: toolchain default efetiva = `stable-x86_64-pc-windows-gnu` + MinGW-w64
  portátil em `%USERPROFILE%\mingw64` (máquina sem `link.exe` e sem admin p/ VS
  Build Tools; MSVC continua instalada) — why: foi o único caminho que linkou;
  cost if wrong: baixo, reversível com VS Build Tools + `rustup default ...msvc`.
- Ruling: todo comando cargo de qualquer subagente (Tasks 1–8 e reviews) começa com
  `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`
  — why: shells do harness não herdam o PATH de usuário, e o `ld` GNU falha em
  caminhos acentuados/OneDrive sem target ASCII; cost if wrong: só lentidão de rebuild
  se o target externo for limpo.

- Task 0: complete (sem git; arquivos Cargo.toml/src/main.rs/.gitignore/Cargo.lock,
  review Approved, 2 Minor registrados). ⚠️ do reviewer resolvidos pelo controlador:
  `cargo --version`/`rustc --version` = 1.100.1 conferidos e
  `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` existe. Minor do reviewer
  (propagar snippet de build) aplicado ao brief da Task 1.

- Task 1: complete (sem git; src/lib.rs + src/block.rs, 7/7 testes, review Approved).
- Task 1: minor (deferred): `name()` não documentado/testado como nome curto/debug — documentar vs `canonical_name()` na revisão final.
- Task 1: minor (deferred): testes de flags não cobrem os 12 blocos exaustivamente — tabela exaustiva na revisão final.
- Task 1: minor (deferred): `Air.tile()==0` sentinela sem comentário/teste — comentar na revisão final ou na T4 (mesher pula Air).

- Task 2: complete (sem git; src/noise.rs + src/world.rs, 19/19 testes, review Approved).
  ⚠️ do reviewer (suíte não reexecutada) resolvido pelo controlador: `cargo test --lib`
  reexecutado = 19 passed.
- Task 2: minor (deferred): testes não assertam perfil completo de coluna (stone/dirt/areia-vs-grama/limiar SEA+1) nem seed diferente — polish de rede de regressão p/ revisão final.
- Task 2: minor (deferred): finalizer SplitMix duplicado em noise.rs/world.rs — extrair helper `pub(crate)` na revisão final.
- Task 2: minor (deferred): `Chunk::get/set/index` pub sem doc de panic out-of-range — doc-comment na revisão final.
- Task 2: minor (deferred): clamp de raio negativo sem teste — 1 assert na revisão final.

- Task 3: complete (sem git; src/texture.rs + src/resourcepack.rs, 36/36 testes,
  review Approved). ⚠️ do reviewer resolvido pelo controlador: `cargo test --lib`
  reexecutado = 36 passed.
- Task 3: minor (deferred): override cai do env-dir p/ exe-dir mesmo com atlas corrompido (leitura estrita seria None) — decidir na revisão final.
- Task 3: minor (deferred): caminhada recursiva de pasta sem guarda contra ciclo de symlink/junction — visited-set ou pular symlink na revisão final.
- Task 3: minor (deferred): higiene de testes (env removido em vez de restaurado; prioridade de namespace em zip e origem do crop sem teste) — revisão final.
- Task 3: minor (deferred): pontos de swallow silencioso em discover/walk (sem eprintln) — diagnosabilidade, revisão final.
- Task 3: minor (deferred, plan-mandated): description objeto (text component) no pack.mcmeta loga o pack_format — extrair "text" é melhoria futura, só log.
- Task 3: minor (deferred): discovery duplicada quando exe-dir == cwd (carrega 2×, perf) — dedupe na revisão final se valer.

## Ruling — paralelismo a pedido do usuário (exceção ao despacho sequencial)

- Usuário pediu mais de um agente em paralelo p/ agilizar. Exceção limitada:
  T4 (mesher, em curso) ∥ T6 (player), tarefas independentes com arquivos
  disjuntos (`mesher.rs` vs `player.rs`) exceto `src/lib.rs` (1 linha `pub mod`
  cada um, append pontual relendo o arquivo antes de editar; controlador confere
  o merge das duas linhas ao fim). Segundos `cargo test` simultâneos apenas
  aguardam o lock do target — não é falha. Reviews seguem como gate por tarefa;
  T5 despacha quando um slot liberar (máx. 2 implementadores simultâneos);
  T7 (renderer) continua sequencial por depender de tudo. Se o merge do `lib.rs`
  perder uma linha, o controlador reinsere a declaração (integração, não fix).
  Custo se der errado: uma linha reposta + reexecução da suíte.
  Merge conferido pelo controlador em 2026-12-12: `pub mod mesher;` e
  `pub mod player;` presentes em `src/lib.rs` (suíte relatada 59/59 pela T6).

- Task 4: complete (sem git; src/mesher.rs, 13 testes mesher + 36 anteriores,
  review Approved). ⚠️ do reviewer (orientação end-to-end no renderer) é item da
  T7: winding do mesher verificado p/ fora e UV lat. ereta conferidos; T7 decide
  flip-Y/cull coerentes e valida no smoke visual.
- Task 4: minor (deferred): sem teste glass-glass/glass-vs-opaco nem winding do
  2º triângulo — pinagem na revisão final.
- Task 4: minor (deferred): sem assert `size_of::<Vertex>() == 24` — pinar na revisão final.
- Task 4: minor (deferred, plan-mandated): par Glass↔Water emite faces coincidentes
  dos dois lados pela fórmula literal do brief — só revisitar se T7 mostrar z-fighting.

- Task 6: complete (sem git; src/player.rs, 10 testes player, review Approved).
  ⚠️ fly-vs-water resolvido por ruling: voo tem precedência sobre natação
  (como implementado em player.rs:91-99) — quem ligou o voo quer voar, mesmo na água.
- Task 6: minor (deferred): flicker de `on_ground` com dt==0 (early-return faltante) — polish p/ revisão final.
- Task 6: minor (deferred): sem testes de teto, parede -X/-Z, walk-off de borda, magnitude diagonal — cobertura p/ revisão final.
- Task 6: minor (deferred): `solid_colliders` aloca Vec — irrelevante nesta escala.

- Task 5: complete (sem git; src/raycast.rs, 11 testes raycast, review Approved).
  ⚠️ do reviewer (contagens não reexecutadas) resolvido pelo controlador:
  `cargo test --lib` reexecutado = 70 passed (T1–T6 completos na lib).
- Task 5: minor (deferred): guarda de `max_dist` NaN/infinito inconsistente e
  pré-condição de finitude não documentada — T7 usa alcance finito 6; endurecer na revisão final.
- Task 5: minor (deferred): tie-break de eixos x→y→z não especificado (cantos exatos) — aceitável p/ T7.
- Task 5: minor (deferred): gaps de teste (origem inteira exata, +Y/±Z, diagonal negativa).
- Task 5 → T7 (plan-mandated, tratar já): hit na célula inicial tem `normal==[0,0,0]`;
  T7 não pode colocar bloco nesse caso (só quebrar) — embutido no brief da T7.

- Task 7: complete (sem git; src/render.rs + src/main.rs reescrito, build debug+release,
  smoke 25s + screenshot, review Approved). ⚠️ do reviewer resolvido pelo controlador:
  `cargo build` (Finished) e `cargo test --lib` (70 passed) reexecutados.
- Task 7: minor (deferred→T8): spawn plan-mandated cai na copa de árvore determinística
  — ruling: T8 corrige p/ busca de coluna limpa (superfície Grass + ar acima), fallback fórmula original.
- Task 7: minor (deferred): pacing ~25–38fps (present mode + buffers por frame) — triar na revisão final.
- Task 7: minor (deferred): sem handler de perda de foco (teclas presas ao voltar) — triar na revisão final.
- Task 7: minor (deferred): erros de superfície não-Outdated/Lost descartados em silêncio — log throttled na revisão final.
- Task 7: minor (deferred): `expect`s de invariante em render_frame (inalcançáveis hoje) — guarda única na revisão final.
- Task 7: minor (deferred): offsets de vértice hardcoded 0/12/20 sem assert vs Vertex — `offset_of!` na revisão final.
- Task 7: minor (deferred): transparentes em ordem de HashMap (sem sort back-to-front) — polish futuro.

## Direção futura — launcher de versões (pedido do usuário, 2026-12-12)

- Ideia do usuário: após a T8, um launcher para acessar versões diferentes,
  sendo a v0.1 (esqueleto) a primeira; cada grande mecânica vira uma nova
  versão adicionada ao launcher.
- Ruling do controlador: ideia aprovada em duas fases — (1) agora, ao fechar
  esta branch: convenção de versões (snapshot copiado da build release em
  `versions/v0.1.0-skeleton/` + manifesto com versão, mecânicas/changelog,
  seed padrão) para a v0.1 ser reproduzível/comparável; (2) launcher como
  fatia/subprojeto próprio com desenho próprio (brainstorming → spec → plano →
  SDD), lendo os manifestos e lançando o exe da versão escolhida — sem UI/UX
  presumida antes de existir a segunda versão para comparar. Motivo: launcher
  cheio agora desenharia a organização em torno de uma única versão;
  cost if wrong: baixo — o manifesto é simples de adaptar.
- Uso futuro coerente: perfis por versão do jogo E por versão de protocolo
  (slice servidor Java), mundos/packs isolados por perfil.
- Decisão do usuário (2026-12-12): "Snapshot v0.1 + launcher depois" — o
  snapshot `versions/v0.1.0-skeleton/` (exe release + manifesto) é feito no
  fechamento da branch, após review final/fix wave; launcher é fatia própria
  posterior, com desenho próprio.

- Task 8: complete (sem git; spawn fix + README, 70 lib + 1 bin testes, release,
  smokes com screenshots incl. pack magenta, review Approved). ⚠️ do reviewer
  resolvido pelo controlador: `cargo test` reexecutado (70+1 passed) e
  `cargo build --release` (Finished).
- Task 8: minor (deferred→revisão final): vista do spawn vê tronco a ~2.5 m
  (regra literal cumprida; endurecer critério = decisão do controlador).
- Task 8: minor (deferred): README "(ver roadmap)" pendurado sem item de spawn no roadmap.
- Task 8: minor (deferred): README superestima leitura de descrição do pack.mcmeta no startup (só lib, sem log/UI).
- Task 8: minor (deferred): README usa `$VOXEL_TEXTURE_DIR` em vez de `$env:VOXEL_TEXTURE_DIR` (1 palavra).
- Task 8: minor (deferred): teste do bin não pina a coluna exata/determinismo do spawn.

## Final whole-branch review — "With fixes" (sem Critical)

Fix-before-snapshot: (1) bedrock quebrável → queda no void sem respawn;
(2) fallback `water.png` da spec ausente em `compose_atlas`;
(3) chunks meshed na borda de carga (raio 6) guardam faces espúrias ao entrar no raio de desenho (5);
(4) perda de foco/minimizar (tecla presa, spin com superfície suspensa, erros de superfície silenciosos).
- Ruling: #6b (pack.mcmeta) — **ligar o log de startup** dos packs descobertos
  (descrição via `read_pack_description`) em vez de só corrigir o texto — why:
  feedback útil ao testar packs, custo de poucos linhas; cost if wrong: só ruído de log.
- Ruling: override de atlas — **manter fallthrough tolerante** env→exe→packs/procedural
  (nunca tela preta) e explicitar no README — why: UX melhor que `None` estrito p/ experimento local.
- Final fix wave: complete (sem git; main.rs/texture.rs/README, lib 71 + bin 2,
  release, smokes incl. minimize 0,0% CPU; re-review: 6/6 achados ADDRESSED,
  sem Critical/Important novo).
- Final fix wave: minor (parked) — throttle de log de superfície nunca reseta
  após recuperação (só diagnosabilidade); limpar no Ok quando main.rs for tocado.
- Final fix wave: minor (parked) — `respawn_if_fallen` longe do spawn pode cair
  no fallback literal (copa) se chunks do spawn descarregaram; caminho inalcançável
  com bedrock inquebrável, escapável quebrando o bloco; garantir chunks no respawn depois.
- Final fix wave: minor (parked) — README cita 70+1 testes (pré-fix-wave); real
  71+2, registrado no manifesto do snapshot; corrigir na próxima edição do README.
- Fechamento: snapshot `versions/v0.1.0-skeleton/` (exe release + manifest.json)
  criado pelo controlador; workspace do SDD PRESERVADO (sem git não há histórico
  para substituí-lo — desvio registrado do `rm -rf` do protocolo final).
- Ruling: spawn — endurecer predicado p/ 3×3 livre (Air em dx,dz∈[-1,1], h+1..=h+4)
  além da coluna — why: primeira vista do usuário, custo trivial; teste do bin estendido.
- Declined-to-judge do review final: aceitos como fora do escopo v0.1 (não-objetivos da spec e fatias futuras já ruladas).
