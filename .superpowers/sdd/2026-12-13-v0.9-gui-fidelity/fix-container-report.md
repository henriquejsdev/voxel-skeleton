# Fix wave report — container textures + title footer (v0.9)

**Status: DONE_WITH_CONCERNS** (fix completo e provado por smoke; duas
pendências de processo registradas em Concerns — exe antigo travado pelo
jogo aberto do operador e contadores de teste do manifesto/docs conforme o
"ONLY sha/bytes" da ordem).

Env: `$env:PATH` com `.cargo\bin`+`mingw64\bin`; `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`.
Workdir `voxel-skeleton/`. Sem git, sem subagentes, nenhuma outra mudança de código.

## Mudanças (file:line)

1. `src/resourcepack.rs:119-124` — nova const `CONTAINER_TEXTURE_KEYS`
   (`gui/container/inventory.png`, `gui/container/crafting_table.png`),
   mesmo estilo de `GUI_BUTTON_TEXTURE_KEYS`/`HUD_TEXTURE_KEYS`.
2. `src/resourcepack.rs:144` — `needed_texture_keys()` agora faz
   `keys.extend(CONTAINER_TEXTURE_KEYS.iter().copied());` (doc do fn e de
   `load_pack_textures` atualizados para citar as texturas de container).
   Com isso `load_pack_textures` decodifica as duas chaves e
   `container_sprites_from_pack` (menu.rs, fiado em main.rs:1443/2768)
   finalmente as recebe.
3. `src/resourcepack.rs:930` — teste novo
   `folder_and_zip_pack_container_textures_are_kept`: folder pack com
   inventory magenta + crafting_table verde e zip pack com inventory
   vermelho + crafting_table amarelo; assert das duas chaves presentes com
   o pixel esperado nos dois formatos (padrão de
   `zip_pack_unrelated_texture_is_excluded_but_gui_button_kept`).
4. `src/menu.rs:1686-1687` — rodapé do título:
   `"Voxel Skeleton 0.7.0-pack-gui"` → `"Voxel Skeleton 0.9.0-gui"`
   (2 ocorrências, shadow + texto).

## Testes e build

- Alvo: `cargo test --lib folder_and_zip_pack_container_textures_are_kept`
  → **1 passed**.
- Suíte completa do jogo: `cargo test` → **lib 240 passed, bin 26 passed,
  doc 0 (total 266), 0 failed**, exit 0. (Contagem anterior 239+26/265;
  +1 é o teste novo acima.)
- `cargo build --release` → exit 0. Warnings: só os 3 dead-code
  pré-existentes em `menu.rs`.

## Repacote da snapshot

- Cópia do release sobre `versions/v0.9.0-gui/voxel-skeleton.exe`:
  a 1ª cópia falhou com arquivo travado — o operador estava com o jogo
  aberto a partir da snapshot (pids 10252/10824/13720, iniciados
  13:47–13:49, **não são meus**). Não matei nenhum processo do operador:
  renomeei a imagem em execução para
  `versions/v0.9.0-gui/voxel-skeleton.running-old.exe` (rename de exe em
  execução é permitido), copiei o binário novo por cima e segui. O exe
  antigo renomeado continua travado enquanto o jogo do operador estiver
  aberto (delete recusado ao fim — sobra esse arquivo na pasta até ele
  fechar o jogo; ver Concerns).
- Novo snapshot: **SHA-256
  `5F8C86D357FEEAE63E3666C35E673AF537A8A446777DA3BC50CEE5A3A06E033A`,
  28.288.765 bytes**.
- `versions/v0.9.0-gui/manifest.json`: **somente** `binary.sha256` e
  `binary.bytes` atualizados, conforme a ordem; JSON re-parseado
  (`ConvertFrom-Json` OK) e conferido contra o disco (sha e bytes batem).

## Smokes (temp; evidência honesta)

Harness da v0.7 reutilizado (leitura) + derivado CopyFromScreen em temp;
mundos só em `VOXEL_WORLDS_DIR` temporário; todos os pids meus com
`exited=True` ao fim.

- **Pack do usuário ativo** (cwd temp com junction `resourcepacks` →
  `versions/v0.3.0-menus/profiles/default/resourcepacks`, mesmo zip de
  434 MB): em jogo com sprites de HUD do pack; inventário aberto por
  clique real no centro + `E` sintético (`keybd_event`, janela em
  foreground; `pmkey` PostMessage não registrou com pack, como antes).
  Shot `fix-userpack-inventory.png`: painel na paleta vanilla **com a
  seta de crafting desenhada** entre a grade 2×2 e o slot de resultado —
  a seta faz parte da textura `inventory.png` do pack e **não** aparecia
  nos shots de fallback da verificação anterior. (A paleta é idêntica por
  desenho, então o discriminador decisivo é o run sintético abaixo.)
- **Discriminador sintético magenta** (pack temporário com
  `gui/container/inventory.png` magenta sólido + `grass_block_top.png`
  magenta de controle): shot `fix-synth-inventory.png` — **painel
  inteiro magenta** (textura de container aplicada; slots/bonequinho/
  livro desenhados por cima) com o terreno magenta do mesmo pack ao
  fundo. É a mesma prova que antes da correção mostrava o painel claro;
  agora a textura aparece. Decisivo.
- **Rodapé:** shot `fix-title-footer.png` (título sem pack, PrintWindow):
  canto inferior esquerdo lê **"Voxel Skeleton 0.9.0-gui"**.

## Cleanup

- `%TEMP%\opencode\voxel-v09fix-t3\` removido por completo (shots
  `fix-userpack-*`, `fix-synth-*`, `fix-title-footer.png`; cwd `a/b/c`
  com mundos `smoke09fix*`; pack sintético; `smoke-screen.ps1` derivado;
  logs). Junction `b\resourcepacks` removida com `rmdir` antes — alvo
  conferido intacto (zip presente).
- Logs `%TEMP%\voxel-v09fix-{game-test,release}.log` removidos.
- Processos meus: todos encerrados (`exited=True` em cada run). Os pids
  do operador (10252/10824 etc.) **não foram tocados** — por isso
  `voxel-skeleton.running-old.exe` (28.285.700 bytes, sha antigo
  `00E58E7C…`) permanece travado na pasta da snapshot; basta apagá-lo
  depois que o jogo aberto for fechado. A pasta `profiles/` na snapshot
  é do operador (criada pelo launcher dele) e também não foi tocada.
- Nenhum `saves/`/`options.json` novo na raiz do projeto.

## Concerns

1. **Leftover travado:** `versions/v0.9.0-gui/voxel-skeleton.running-old.exe`
   (build anterior) não pôde ser apagado porque o operador está jogando a
   snapshot neste momento. Apagar ao fechar o jogo; até lá a pasta tem um
   arquivo extra (o launcher lê só o nome do `binary.file`, então nada
   quebra).
2. **Manifesto/docs desatualizados por ordem expressa ("ONLY sha/bytes"):**
   `manifest.json` mantém `tests: 239/26/265` (real agora: 240/26/266),
   mechanics/limitações ainda descrevem o bug de container como vigente e
   o README idem (inclusive "rodapé ainda lê 0.7.0"). Nada disso foi
   tocado nesta onda por instrução; recomendo uma passada de docs de 1
   commit (tests counts + remover o bug das limitações + nota do fix).
3. O smoke com pack do usuário depende de leitura visual (paleta vanilla
   ≈ fallback); a prova dura da textura é o run sintético magenta +
   teste de loader — os dois verdes.
