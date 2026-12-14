# Task 9 — Launcher: separação launcher × jogo (configurações próprias)

## Resumo

O launcher perdeu as páginas duplicadas do jogo e ganhou configurações próprias:

- **profile.rs**: novos `Lang` (Pt/En, serde `pt`/`en`, default Pt), `OnLaunch`
  (Keep/Minimize/Close, serde `keep`/`minimize`/`close`, default Keep) e
  `LauncherSettings { lang, memory_mb, on_launch }` (default Pt/2048/Keep,
  `clamped()` 512–8192), com `load_launcher_settings` (ausente/corrompido ⇒
  default clampado, nunca panic) e `save_launcher_settings` (clampado, pretty,
  cria pastas-mãe). Constantes `MEMORY_MB_MIN/MAX/DEFAULT` (512/8192/2048).
- **launch.rs**: `LaunchSpec.remove_envs` populado exatamente com
  `VOXEL_PROFILE_DIR, VOXEL_WORLD, VOXEL_SEED, VOXEL_RENDER_DISTANCE, VOXEL_FOV,
  VOXEL_MEMORY_MB` (nesta ordem); `build_launch_spec(..., memory_mb: Option<u32>)`
  — `Some` adiciona `VOXEL_MEMORY_MB` clampado depois das envs de settings,
  `None` omite; `launch()` aplica `env_remove` de cada chave antes de `.envs(...)`.
  `VOXEL_TEXTURE_DIR` fora da lista de propósito, com comentário documentando a decisão.
- **app.rs**: removidas as páginas Mundos/Opções (e a página Perfis, absorvida) e
  todo o rascunho de jogo (seed/render/FOV). Restam **Versões** e **Configurações**.
  - Versões: seletor compacto de perfil (ComboBox via `from_id_salt` com os perfis
    da versão), linha de criar perfil (input+botão) e excluir o selecionado
    (confirmação em 2 cliques existente), reutilizando `ensure_profile`/
    `delete_profile`/`list_profiles`/`valid_profile_name` como antes; botão
    "Abrir pasta do perfil" mantido. Jogar lê o `ProfileSettings` do disco via
    `load_settings` e passa `Some(memory_mb)` das configurações do launcher.
  - Configurações (`launcher-settings.json` na raiz descoberta, ao lado de
    `versions/`): idioma (radio PT/EN, aplica na hora aos rótulos fixos via helper
    `t(lang, pt, en)` — header/rodapé/Versões/Config traduzidos; conteúdo de
    manifesto e mensagens de status dinâmicas não traduzem), RAM (slider
    512–8192 MB com passo de 512 via arredondamento em `changed()` e no Salvar,
    com aviso visível de que o jogo nativo ainda não aplica limite), comportamento
    ao iniciar (radio Manter aberto/Minimizar/Fechar). Salvar persiste via
    `save_launcher_settings`; resultado vai para o status no rodapé.
  - Pós-spawn OK: Keep = só status; Minimize = `ViewportCommand::Minimized(true)`;
    Close = `ViewportCommand::Close` (filho já spawnado e não aguardado, como antes).
  - Sem raiz descoberta: a página Configurações mostra explicação (WARN) em vez
    dos controles — sem panic; o estado vazio de Versões segue como antes.
    As settings são (re)lidas quando a raiz descoberta muda (startup/Atualizar).

## Evidência TDD

1. **RED**: testes novos escritos primeiro (profile: default Pt/2048/Keep,
   roundtrip En/8192/Close com criação de pastas-mãe, clamp na leitura
   100⇒512 e 99999⇒8192, ausente/corrompido ⇒ default; launch: `remove_envs`
   exato e sem `VOXEL_TEXTURE_DIR`, `VOXEL_MEMORY_MB` clampado/pós-settings
   quando `Some`, ausente quando `None`, topo 99999⇒8192). `cargo test` falhou
   com 23 erros de compilação (itens/assinatura ausentes) — FAIL confirmado.
2. **GREEN (lib)**: após implementar profile/launch e atualizar os call
   sites/testes existentes para a nova assinatura (None nos antigos),
   `cargo test --lib` = 45 passed (38 anteriores + 7 novos).
3. **GREEN (crate)**: após a refatoração da UI, `cargo test` completo =
   **45 passed; 0 failed** (lib 45 + bin 0 + doc 0), `cargo build` limpo,
   sem warnings. Rodado duas vezes (antes/depois do ajuste do passo do slider).

## Smoke (curto, fora da T10)

Binário debug aberto por ~4 s a partir de uma raiz temporária com
`versions/vtest-smoke/` (manifesto mínimo + exe fake) e
`launcher-settings.json` `{"lang":"en","memory_mb":100,"on_launch":"minimize"}`:
janela abriu sem panic, versão descoberta/selecionada (perfil `default` criado
na pasta temporária), settings existentes lidos sem serem sobrescritos na
abertura, fechamento gracioso via `CloseMainWindow`, **0 processos restantes**,
pasta temporária removida. (Uma primeira tentativa com manifesto gravado com
BOM pelo PowerShell gerou estado vazio — refeita sem BOM; nada foi tocado nas
versões reais.) Jogar de verdade (spawn do jogo) fica para a T10.

## Arquivos alterados

- `launcher/src/profile.rs` — `Lang`, `OnLaunch`, `LauncherSettings`, load/save, constantes de RAM + 4 testes.
- `launcher/src/launch.rs` — `remove_envs`, parâmetro `memory_mb`, `env_remove` no spawn, comentário `VOXEL_TEXTURE_DIR` + 3 testes (call sites antigos atualizados para `None`).
- `launcher/src/app.rs` — páginas Mundos/Opções/Perfis removidas; seletor de perfil na Versões; página Configurações; `t()`; `on_launch` pós-spawn.

Nada fora de `launcher/src/{app,launch,profile}.rs` foi alterado (jogo, `manifest.rs`, `versions/` intactos; sem git).

## Self-review

- Brief conferido item a item: ordem exata de `remove_envs`, clamp 512–8192,
  env de memória depois das de settings, serde lowercase dos enums, defaults,
  load/save nunca-panic, Salvar com status, `ViewportCommand` corretos.
- Grep pós-refatoração: sem referências restantes a rascunho/páginas antigas em
  `app.rs`; `save_settings`/`SETTINGS_SCHEMA`/`list_worlds` saíram dos imports
  da UI (seguem no núcleo, usados pelos testes e pelo jogo via disco).
- Ajuste pós-revisão: snap de 512 MB também em `changed()` (teclado) e no
  Salvar — suíte e smoke refeitos depois disso.

## Concerns

- Mensagens de status dinâmicas continuam em PT mesmo com idioma EN (só
  rótulos fixos passam por `t()`); conteúdo de manifesto é dado, como manda o brief.
- Idioma/RAM/comportamento passam a valer em memória assim que alterados
  (idioma: exigido pelo brief; RAM/on_launch: valem já no próximo Jogar mesmo
  antes de Salvar — Salvar apenas persiste).
- Sem raiz, Configurações explica e não mostra controles (alternativa
  "desabilitada" permitida pelo brief); se a raiz aparecer depois, Atualizar
  recarrega.
- Smoke foi só abrir/fechar; interação real com Jogar/on_launch/salvar pela UI
  fica para a T10.
