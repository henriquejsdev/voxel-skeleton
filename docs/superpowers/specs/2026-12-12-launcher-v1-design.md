# Desenho — Launcher v1 (shell completa, local)

Data: 2026-12-12
Subprojeto: `launcher/` (crate Rust separado, em `voxel-skeleton/launcher/`)
Depende de: snapshots `versions/<versão>/` com `manifest.json` (formato definido na v0.1)

## Intenção

Um launcher local em janela para acessar as versões do jogo: a `v0.1.0-skeleton`
é a primeira entrada; cada grande mecânica futura (save de mundos e modo
sobrevivência na v0.2, slice de protocolo depois) vira uma nova pasta em
`versions/` com seu manifesto — sem mudar o código do launcher. O launcher já
nasce com os lugares estruturais dessas mecânicas (perfis isolados com
`resourcepacks/` e `saves/`, settings por perfil) mesmo antes de o jogo
consumi-las.

## Objetivos (v1)

- **Janela bonita em `egui`** (tema escuro, acento verde), texto em PT-BR:
  - **Versões:** lista descoberta dos snapshots (nome/versão/data, selo quando
    o exe falta), painel de detalhes da selecionada (mecânicas, testes,
    limitações, seed padrão), botão **Jogar** grande, botão **Abrir pasta**,
    botão **Verificar integridade** (SHA-256 do exe × `binary.sha256` do
    manifesto, quando o campo existir).
  - **Perfis:** perfis por versão (criar com nome slug seguro, selecionar,
    excluir com confirmação em dois cliques). Cada perfil é uma pasta
    `versions/<versão>/profiles/<nome>/` com `resourcepacks/` e `saves/`
    próprios — isolamento de packs e dos futuros mundos sem tocar no jogo.
  - **Mundos:** lista as pastas em `profiles/<perfil>/saves/` da versão
    selecionada (nome; vazio honesto até a v0.2 salvar jogo), botão de abrir
    a pasta.
  - **Opções:** settings do perfil selecionado — seed (opcional), distância
    de render (slider 2–16), FOV (slider 50–100) — persistidos em
    `settings.json` (schema versionado) e passados ao jogo via variáveis de
    ambiente no lançamento (`VOXEL_SEED`, `VOXEL_RENDER_DISTANCE`,
    `VOXEL_FOV`). A v0.1 ainda ignora essas envs; versões futuras consomem.
  - Rodapé de status com erros/avisos em linguagem simples.
- **Descoberta de versões tolerante:** procura a pasta `versions/` em
  candidatos (dir do exe, cwd e seus pais — ver Regras); lê cada
  `manifest.json` com serde ignorando campos desconhecidos (campos futuros
  como `protocol_version` não quebram o launcher); pasta sem manifesto é
  ignorada; exe ausente desabilita o Jogar com o motivo visível. Ordena por
  `snapshot_date` desc, depois `version` desc.
- **Lançamento isolado:** `Command` com o exe da versão, cwd = pasta do
  perfil (é isso que faz o jogo achar os packs do perfil antes dos packs da
  versão, pela ordem exe→cwd já existente no loader de packs do jogo) e
  `VOXEL_PROFILE_DIR` + envs de settings quando definidos.
- **Testes do núcleo sem GUI:** descoberta/ordenação, parse tolerante de
  manifesto, slug de perfil, roundtrip de settings (com clamp/validação),
  `LaunchSpec` puro (programa/cwd/envs) e listagem de mundos sobre pastas
  temporárias únicas. Smoke da janela com screenshot ao final.

## Não-objetivos da v1

- Contas/login Microsoft, downloads, auto-update, servidor de notícias/status
  (não há infraestrutura; packs/mundos são locais do usuário).
- Jogar via launcher de builds fora de `versions/` (só snapshots versionados).
- Gerenciar conteúdo de mundos/packs além de listar pastas e abrir no Explorer
  (sem renomear/apagar mundos na v1; excluir perfil apaga a pasta do perfil).
- Qualquer mudança no código do jogo nesta fatia: o launcher consome os
  snapshots como estão (cwd do perfil + envs são o único acoplamento).

## Regras e decisões

- **Layout:** crate próprio `launcher/` (`voxel-launcher`), binário final
  copiado para a raiz do projeto como `voxel-skeleton/launcher.exe`, ao lado
  de `versions/`. Build com o mesmo snippet de toolchain da v0.1
  (windows-gnu/MinGW), mas `CARGO_TARGET_DIR` próprio
  (`C:\Users\atale\voxel-launcher-target`) para não misturar artefatos com o jogo.
- **Deps:** `eframe`/`egui` (janela+UI), `serde`+`serde_json` (manifestos/
  settings), `sha2` (integridade). Nada de webview/Tauri/JS.
- **Raiz de versões (`find_versions_root`):** candidatos em ordem —
  dir do exe, pai do dir do exe, cwd, pai do cwd (deduplicados); o primeiro
  que contém `versions/` vence. Cobre: exe na raiz do projeto, `cargo run`
  dentro de `launcher/` (cwd pai = projeto) e exe em snapshot.
- **Manifesto (tolerante):** campos conhecidos opcionais com defaults —
  `name`, `version`, `previous_version`, `snapshot_date`, `default_seed`,
  `mechanics[]`, `tests{lib,bin,total}`, `scope_notes[]`,
  `known_limitations[]`, `roadmap[]`, `binary{file,sha256,bytes}`.
  `VersionEntry { dir, manifest, exe_path, exe_exists, exe_bytes }` é o
  modelo da UI; pasta da versão = nome do diretório em `versions/`
  (ex.: `v0.1.0-skeleton`), `binary.file` default `voxel-skeleton.exe`.
- **Perfil:** nome validado por slug (`[A-Za-z0-9][A-Za-z0-9_-]{0,31}` sem
  separadores/`..`); perfil default `default` criado sob demanda. A pasta do
  perfil é a fonte da verdade (descobrir = listar subpastas com
  `settings.json` **ou** qualquer subpasta de `profiles/`).
- **Settings:** `ProfileSettings { schema_version: 1, seed: Option<u64>,
  render_distance: Option<u32>, fov: Option<u32> }`; valores fora da faixa
  são clampados na leitura (render 2–16, FOV 50–100); escrita direta simples
  é aceitável nesta escala local.
- **Execução paralela (pedido do usuário):** núcleo em 3 módulos de arquivo
  único (`manifest.rs`, `profile.rs`, `launch.rs`) com APIs fechadas nesta
  spec e declarações pré-criadas no scaffold — três implementadores em
  paralelo sem tocar no mesmo arquivo; UI (`app.rs`+`main.rs`) integradora
  depois, num agente só, para coerência visual. Reviews por tarefa continuam.

## Critérios de aceite

1. Abrir o launcher pelo exe na raiz lista a `v0.1.0-skeleton` com detalhes
   do manifesto e Jogar habilitado; screenshot confere a tela.
2. Jogar abre o jogo da versão (smoke: processo sobe, morre ao fechar a
   janela do jogo; launcher continua vivo e reporta no rodapé).
3. Perfil novo cria `resourcepacks/`+`saves/` isolados; pack colocado lá
   vale só naquele perfil (smoke com pack magenta num perfil, sem pack no default).
4. Opções persistem em `settings.json` e voltam na reabertura; envs chegam ao
   processo (conferido no `LaunchSpec`/log de smoke).
5. `cargo test` do crate verde (descoberta, manifesto tolerante, slug,
   settings, launch spec, mundos).
6. Zero alterações no código do jogo (`src/` da v0.1 intocado).
