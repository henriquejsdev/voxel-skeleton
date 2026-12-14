# Task 5 — Verificação final, smokes, empacotamento e READMEs — Relatório

## Status

`DONE_WITH_CONCERNS` — todos os artefatos entregues e verificados por
execução; a preocupação é **sobre o caminho literal do Step 3 do brief**,
não sobre o código do launcher/jogo (detalhe em “Smoke 2” e “Concerns”):
`profiles/smoke-test/resourcepacks/assets/…/grass_block_top.png`, sozinho,
**não** carrega textura nenhuma no loader atual do jogo
(`magenta_px=0`, logs vazios). Com o layout documentado do jogo
(pack = subpasta nomeada dentro de `resourcepacks/`), o mecanismo exato
do botão Jogar foi exercido de verdade e o resultado foi magenta sólido
(`magenta_px=305254` + linha de log). Nenhum código-fonte do launcher ou
do jogo foi alterado nesta tarefa.

## Step 1 — Testes, build release e empacotamento

Workdir `voxel-skeleton/launcher`, env do brief
(`PATH` com `.cargo\bin` + `mingw64\bin`;
`CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target`):

- `cargo test` → **verde**: lib `38 passed; 0 failed; 0 ignored`
  (manifest 9 + profile 19 + launch 10), binário 0 testes, doc-tests 0;
  exit code 0 na reexecução limpa de confirmação.
- `cargo build --release` → **verde**, `EXIT=0`, `Finished release
  profile … in 4m 40s` (build completa do crate + dependências).
- Cópia do release para a raiz do projeto (ao lado de `versions/`):
  - Origem: `C:\Users\atale\voxel-launcher-target\release\voxel-launcher.exe`
  - Destino: `voxel-skeleton/launcher.exe`
  - **Bytes: 13.592.754** (origem e destino iguais)
  - **SHA-256: `C7AD47E89214AC676D9379328172790538D33716E5E3F8CABE0A5C1BDC60E292`**
    (origem e destino iguais, conferido com `Get-FileHash`)

## Step 2 — Smoke 1 (launcher da raiz)

Executado: `voxel-skeleton/launcher.exe` com cwd = raiz do projeto
(`voxel-skeleton\`), captura via **PrintWindow** (`PW_RENDERFULLCONTENT`):
`MainWindowTitle=Voxel Launcher`, `Responding=True`, janela 936×659,
`PrintWindow2=True`. Processo encerrado com `Stop-Process -Force` logo
após a captura; `RemainingSameName=0` (verificado também no bundle final).

Screenshot `smoke1-launcher.png` (81.021 bytes) — o que se vê:

- Título “Voxel Launcher”, tema escuro, abas Versões/Perfis/Mundos/Opções;
  rodapé: `● Versão voxel-skeleton selecionada · perfil "default" pronto.`
- Sidebar: `1 encontrada(s)` e o item selecionado em verde em **duas
  linhas** (`voxel-skeleton` / `0.1.0-skeleton`) — a dúvida anotada no
  relatório da T4 está resolvida na prática.
- Detalhes do manifesto de `v0.1.0-skeleton`: Nome `voxel-skeleton`;
  Versão `0.1.0-skeleton`; Data do snapshot `2026-12-12`; Seed padrão
  `1337`; Binário `…\versions\v0.1.0-skeleton\voxel-skeleton.exe`;
  Tamanho `21.7 MB (21739464 bytes) · manifesto: 21.7 MB (21739464 bytes)`;
  Status `encontrado`; SHA-256 do manifesto
  `DB7051536C93E379CC7BDE779274EA911C03C6B3A74BD88B92DC14FBCEAAAEFF`;
  Testes `lib 71 · bin 2 · total 73`; seções Mecânicas (7 itens) e
  Limitações conhecidas visíveis; botões Jogar/Verificar integridade/
  Abrir pasta/Atualizar.

**Prova extra de descoberta pelo exe-dir** (`smoke1b-launcher-exedir.png`,
mesmos 81.021 bytes): o mesmo `launcher.exe` da raiz foi lançado com
cwd = `%TEMP%\opencode` (pasta sem `versions/` e cujo pai também não tem)
e a tela foi idêntica, listando `v0.1.0-skeleton` — a raiz foi achada pelo
primeiro candidato (`default_root_candidates`: exe-dir primeiro), não
pelo cwd. Processo encerrado, `RemainingSameName=0`.

## Step 3 — Smoke 2 (isolamento por perfil)

**Honestidade (substituição já regrada no brief):** clique sintético no
Jogar não é viável neste ambiente. O clique foi verificado por
**inspeção + testes unitários do `LaunchSpec`** (`app.rs::try_play` salva
o rascunho e chama `build_launch_spec` + `launch`, descartando o `Child`;
`launch.rs::build_launch_spec` monta `program=exe_path`,
`cwd=profile_dir`, envs `VOXEL_PROFILE_DIR` sempre e
seed/render/FOV só quando definidos — coberto pelos testes
`spec_completa…`, `spec_sem_opcionais…`, `render_fora_da_faixa…`,
`exe_inexistente…`, `profile_dir_inexistente…`, todos verdes no Step 1).
A **execução do mecanismo** (exe do jogo, cwd = pasta do perfil,
`VOXEL_PROFILE_DIR` = perfil — único env para o `settings.json` default
com tudo `null`) foi executada de verdade, com stdout e stderr
redirecionados para arquivos separados.

Fixture criada manualmente (e depois removida por inteiro):

```
versions/v0.1.0-skeleton/profiles/smoke-test/
  settings.json            {"schema_version":1,"seed":null,
                            "render_distance":null,"fov":null}
  saves/
  resourcepacks/assets/minecraft/textures/block/grass_block_top.png
                            16×16, pixel (255,0,255), 147 bytes
```

### 3a. Corrida literal (caminho exatamente como no brief)

Jogo lançado com cwd = `profiles/smoke-test`: janela “Voxel Skeleton”
respondendo, captura PrintWindow 1296×759 OK, processo encerrado
(`RemainingSameName=0`). Resultado: **grama procedural verde, sem magenta**
(`smoke2-literal.png`; contagem R>200,G<90,B>160 na frame = **0 px**) e
**stdout e stderr vazios**.

Causa (inspeção do loader do jogo, sem tocar em código):
`resourcepack::discover_from_dirs` trata **cada subpasta de
`resourcepacks/` como raiz de um pack** e
`collect_folder_pack_textures` procura `<raiz-do-pack>/assets/…`.
Com `resourcepacks/assets/…`, o pack descoberto é a pasta `assets`, que
não tem `assets/assets/…` → zero texturas. É o layout documentado no
README do jogo (“subpastas … são carregadas” em `resourcepacks/`) e o
padrão usado nos smokes magenta anteriores (`resourcepacks/task8-magenta/
assets/…`, relatório da T8 do jogo). Ou seja: o shorthand do Step 3
omitiu o segmento do pack; o launcher não tem defeito aqui (ele só monta
o cwd — quem interpreta `resourcepacks/` é o jogo, como documentado).

### 3b. Corrida com o layout documentado (mesmo perfil `smoke-test`)

Acrescentado ao mesmo perfil (a fixture literal continuou presente, sem
efeito): `resourcepacks/smoke-magenta/pack.mcmeta`
(`"description": "smoke-test magenta perfil isolado"`) +
`resourcepacks/smoke-magenta/assets/minecraft/textures/block/grass_block_top.png`
(cópia do mesmo PNG magenta 16×16). Mesmo lançamento (exe do snapshot,
cwd = perfil, `VOXEL_PROFILE_DIR` = perfil):

- Screenshot `smoke2-game-magenta.png`: **todos os topos de grama em
  magenta sólido**; laterais/terra/tronco/folhas/pedra permanecem
  procedurais (fallback por tile visível na mesma frame); céu, árvore
  próxima e hotbar renderizados; **magenta_px = 305.254** na frame
  1296×759 (mesma métrica da T8 do jogo).
- Log: stdout vazio; **stderr** (o jogo usa `eprintln!`, não stdout, e o
  formato não tem colchetes) com exatamente:
  `resource pack resourcepacks\smoke-magenta: smoke-test magenta perfil isolado`
- Processo encerrado após a captura; `RemainingSameName=0`.

Conclusão executada: o isolamento por perfil funciona pelo mecanismo do
Jogar (cwd), pois o pack só existe dentro de `profiles/smoke-test/` e foi
carregado — sem ele (corrida 3a), nada de magenta.

### Limpeza do smoke

`Remove-Item -Recurse` de `profiles/smoke-test` inteiro →
`SMOKETEST_EXISTS=False`; restou apenas o perfil pré-existente `default`
(criado/garantido pelo próprio launcher no startup, comportamento
projetado); não existe `resourcepacks/` na raiz nem na pasta da versão.

## Step 4 — READMEs e hash

- Criado `voxel-skeleton/launcher/README.md`: o que é; como rodar
  (`launcher.exe` empacotado na raiz + `cargo run`/`build --release` do
  código com o snippet `PATH`/`CARGO_TARGET_DIR=voxel-launcher-target`);
  telas; layout completo
  `versions/<versão>/profiles/<perfil>/{resourcepacks/<pack>/{pack.mcmeta,
  assets/…},saves/,settings.json}` com o aviso explícito de que pack é
  subpasta/zip dentro de `resourcepacks/` (não `assets/` direto — lição
  da corrida 3a); descoberta tolerante (ordem de candidatos exe-dir →
  pai → cwd → pai do cwd, manifesto quebrado/sem manifesto ignorado,
  `binary.file` default, ordenação data/versão; `settings.json`
  tolerante/clampado); opções → envs (`VOXEL_PROFILE_DIR` sempre,
  `VOXEL_SEED`/`VOXEL_RENDER_DISTANCE`/`VOXEL_FOV` só quando definidos,
  clampados) com o **aviso de que a v0.1.0-skeleton ainda ignora as
  quatro** (e que `VOXEL_TEXTURE_DIR` não é definido pelo launcher);
  testes (38); artefato empacotado com bytes/SHA-256 do Step 1.
- `voxel-skeleton/README.md`: nova seção curta **“## Launcher”** (linha
  125) apontando para `launcher/README.md`, citando o exe na raiz, a
  descoberta pelo exe-dir e o cwd = perfil. Nenhuma outra alteração.
- SHA-256 + bytes reportados: ver Step 1
  (`C7AD47E8…60E292`, 13.592.754 bytes) — também registrados no
  `launcher/README.md`.

## Step 5 — Verificação final (bundle executado ao fim)

```
PROCESSES=0
SMOKETEST_EXISTS=False
PROFILES=default
ROOT_RESOURCEPACKS_EXISTS=False
VERSION_RESOURCEPACKS_EXISTS=False
LAUNCHER_EXE_BYTES=13592754 SHA256=C7AD47E89214AC676D9379328172790538D33716E5E3F8CABE0A5C1BDC60E292
SHOT=smoke1-launcher.png BYTES=81021
SHOT=smoke1b-launcher-exedir.png BYTES=81021
SHOT=smoke2-game-magenta.png BYTES=135535
SHOT=smoke2-literal.png BYTES=217831
LAUNCHER_README_EXISTS=True
ROOT_README_SECTION_LINE=125: ## Launcher
```

(`PROCESSES` = `Get-Process launcher, voxel-launcher, voxel-skeleton`;
`settings.json` do perfil `default` conferido intacto, com os defaults.)

## Artefatos

- `voxel-skeleton/launcher.exe` (cópia do release, hash acima)
- `voxel-skeleton/launcher/README.md` (novo)
- `voxel-skeleton/README.md` (seção “## Launcher” adicionada)
- Screenshots de evidência nesta pasta: `smoke1-launcher.png`,
  `smoke1b-launcher-exedir.png`, `smoke2-literal.png`,
  `smoke2-game-magenta.png`
- Scripts/logs de smoke fora do repo: `%TEMP%\opencode\capture.ps1`,
  `make-smoke-profile.ps1`, `count-magenta.ps1`, `smoke*.log[.err]`
- **Não alterados**: todo o código-fonte do launcher (`launcher/src/*`,
  `Cargo.toml`) e do jogo (`src/*`, snapshot) — escopo fechado respeitado;
  só docs + artefato empacotado + evidências de smoke.

## Concerns

1. **Caminho literal do Step 3 do brief está incompleto** para o loader
   do jogo: `resourcepacks/assets/minecraft/textures/block/…` sozinho
   carrega 0 texturas (provado por execução: `magenta_px=0`, logs vazios,
   corrida 3a). O layout que funciona — já documentado no README do jogo
   e nos smokes da T8 — é `resourcepacks/<nome-do-pack>/assets/…`
   (corrida 3b, `magenta_px=305254` + log em stderr). O
   `launcher/README.md` criado nesta tarefa documenta a forma correta
   com aviso explícito; nenhum código foi “corrigido” por conta própria.
   Se uma fatia futura quiser aceitar `resourcepacks/` como raiz de pack,
   isso é mudança de comportamento do jogo, fora do escopo desta tarefa.
2. O clique no **Jogar** em si não foi executado (sem clique sintético
   viável neste ambiente): verificado por inspeção de `try_play`/
   `build_launch_spec` + testes unitários da spec; o mecanismo por trás
   dele (cwd do perfil + env) foi executado de verdade nas corridas 3a/3b.
3. O log de pack do jogo sai em **stderr** via `eprintln!`
   (`resource pack <path>: <descrição>`), não em stdout nem no formato
   `[resourcepack]` citado no brief — capturado em arquivo `.err`
   separado e citado acima.
4. Nenhum outro defeito encontrado: UI, descoberta (inclusive só pelo
   exe-dir), integridade exibida (SHA do manifesto confere com o binário
   em disco), testes e limpeza — tudo verde e sem processos órfãos.
