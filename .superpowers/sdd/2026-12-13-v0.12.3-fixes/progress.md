# SDD ledger — v0.12.3 (correções sobre a 0.12.2; 1.0 adiada de novo)
Base: v0.12.2-fixes (9380F0F7…).

## Backlog do operador (2026-12-13, screenshots image-1..6)
1. Livro de receitas nosso (image-1) não está idêntico ao vanilla (image-2): abas/painel/busca/grade/paginação.
2. Menu de pausa nosso (image-3) ≠ vanilla (image-4): painel com caixa arredondada sai; título fora, botões vanilla.
3. Menu de opções nosso (image-5) ≠ vanilla (image-6): layout 2 colunas vanilla (FOV slider|Online, Skin|Music, Video|Controls, Language|Chat, ResourcePacks|Accessibility, Telemetry|Credits, Done).
4. Bloco na mão em 1ª pessoa pequeno demais → referência real do jar (projeção da mão).
5. Item na mão do personagem em 3ª pessoa SUMIU (cadeia nova da 0.12.2 errou âncora/orientação).
6. Câmera gira: cabeça acompanha primeiro, corpo gira depois (lag corpo/cabeça vanilla §2.2).
7. Partículas: comer, quebrar bloco, correr/sprint (+ afins baratas).
8. Quebrando bloco: animação da mão repete no vanilla; aqui toca uma vez só.

## Feito
(quarentena — preencher por item)

## Diretrizes do operador (2026-12-13, noite — vale pra todas as versões)
- Trabalhar autonomamente patch atras de patch ate ficar perfeito; depois 1.0.
- Ir ALEM do pedido: adicionar tudo que o Minecraft tem, da melhor forma sem perder compatibilidade.
- Anotar tudo que o operador disse (este ledger + backlog.md).
- Subagentes permitidos com orientacao anti-loop clara; nada de loop de re-teste.
- Pode usar o navegador/contas do operador (Gemini/Claude/Google/Brave/Edge/Helium) se precisar pesquisar.
- Versionar e subir pro GitHub a cada patch; testar tudo; deixar sem bugs.
- Visual 1:1 com o Minecraft sempre; pesquisar no jar/internet/imagens quando precisar de referencia.
- Otimizacao: extrair o maximo de FPS que o Rust permitir (render/mesh/threads), sem perder funcionalidades.
- Java<->voxel multiplayer: por ultimo, depois da base completa (LAN Rust<->Rust antes como fundacao).
- Renderizacao pode ser refeita se for mais rapida/melhor, sem perder features.
- Base completa primeiro: blocos, biomas, mobs+features, criativo completo, opcoes de mundo (plano etc.), chat, LAN local.

## 0.13.0-blocks-creative (2026-12-13)
- 23 blocos (ids 25-47), atlas 80 tiles, glowstone emite luz (BFS de bloco), inventario criativo (paleta+busca+abas+pick meio), mundo plano persistido no meta.
- Suites: 315 lib + 137 bin (452). Snapshot E21204EE…, 29552702 bytes.
- Plano de worldgen 1.0 recebido do subagente (P0 RNG → P1 noise → P2 densidade → P3 prova de biomas → P4 altura 384/save v2).

## 0.14.0-chat + 0.15.0-lan (2026-12-14)
- Chat T/Enter/Esc com fade vanilla + comandos /help /seed /gamemode /tp /time /give /kill (SUITES 315+139). Snapshot D97BC18F….
- LAN v1 Rust<->Rust: protocolo JSON prefixado (src/net.rs) com smoke de socket real; host 25565 / cliente por endereco; sincroniza blocos/poses/chat; cliente efemero (nunca salva). Snapshot 41B3628D… (315+143).
- Proximo: hostis + espadas + drops; depois otimizacao; 1.0 por ultimo (Java<->Rust so no fim).

## 0.16.0-hostiles (2026-12-14)
- Zumbi/esqueleto (texturas do pack, geometria humanoide), IA de perseguicao + melee com cooldown, spawn noturno escuro cap 6.
- Espadas madeira/pedra (dano 4/5, durabilidade, receita+livro) e dano por item no ataque (machados 7/9, picaretas 2/3).
- Drops de mob completos (porco/vaca/ovelha/galinha/zumbi/esqueleto); atlas 96 tiles. Suites 315+144. Snapshot 5ABB31EF….

## 0.17.0-opt (2026-12-14)
- Meshing paralelo em lote (std::thread::scope, ate 4 threads) no reload de packs e no remesh de luz; caches tile_lookup estatico + fallback_elements por bloco no mesher.
- Suites iguais (315+144): saidas de malha identicas. Snapshot 6EF40136….

## 0.18.0-creeper-bow (2026-12-14)
- Creeper (modelo do jar via subagente+relatorio) funde/incha/explode (terreno+dano+remesh paralelo+broadcast LAN); aranha 11 partes neutra de dia.
- Arco: carga 1s no RMB, flechas com gravidade/arrasto, esqueletos atirando (cooldown 2s). Suites 315+147. Snapshot 9A255A82….

## 0.19.0-furnace (2026-12-14)
- Fornalha: estado no mundo (input/fuel/output+timers), tela com slots/progresso, tick de fundicao 10s/item, luz 13 acesa, save no meta, spill ao quebrar.
- Ferro: lingotes (fundir minérios), picareta/machado/espada de ferro (vel 6, dano 4/9/6, durab. 250), receitas no livro (12), comida generica por food_value.
- Atlas 112 tiles. Suites 316+147. Snapshot 4BEB99B3….

## 0.20.0-stairs (2026-12-14)
- 12 blocos escada/laje (ids 49-60) com facing por colocacao + receitas/livro/paleta; colisao ainda cubica (limitacao).
- P0 worldgen: src/javarandom.rs java.util.Random exato (vetor Random(42)=-1170105035). Suites 319+148. Snapshot 15E1081E….
