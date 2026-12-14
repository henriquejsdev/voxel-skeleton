# SDD ledger — plan: docs/superpowers/plans/2026-12-12-launcher-v1.md
Spec: docs/superpowers/specs/2026-12-12-launcher-v1-design.md

## Rulings (setup)

- Ruling: sem git/bash nesta máquina (mesmo ambiente da v0.1) — commits e
  scripts do SDD substituídos por ledger/briefs/relatórios manuais e reviews
  sobre os arquivos; workspace preservado ao fim pelo mesmo motivo da v0.1.
- Ruling: execução paralela do núcleo T1/T2/T3 a pedido explícito do usuário,
  tornado seguro por construção: APIs fechadas no plano, `lib.rs` pré-declarado
  na T0 (ninguém edita), um arquivo por módulo, target dir próprio do launcher
  (`C:\Users\atale\voxel-launcher-target`, lock do cargo serializa os builds).
- Ruling: zero toque no jogo (`voxel-skeleton/src/` intocável nesta fatia);
  acoplamento só via subprocesso/cwd/envs. `ProfileSettings` deriva `Clone`
  (T3 clampa uma cópia sem mover o settings da UI).
- Ruling: eframe/egui pinados em 0.29 (API conhecida, mesma era do wgpu 24).

## Pre-flight scan

Pairs sharing files/interfaces:
- T0×T1/T2/T3: T0 predeclara `pub mod manifest/profile/launch` com arquivos
  vazios; cada tarefa preenche só o seu arquivo — sem edição de `lib.rs` em paralelo.
- T1×T3: `VersionEntry { exe_path, exe_exists }` e `Manifest.binary` produzidos
  pela T1 são consumidos por `build_launch_spec`/`verify_integrity` da T3 — OK.
- T1×T4: `discover_versions`/`find_versions_root`/`default_root_candidates` — OK.
- T2×T3: `ProfileSettings.clamped` + `profile_dir`/`ensure_profile` — OK (Clone acima).
- T2×T4: `list_profiles`/`load_settings`/`save_settings`/`list_worlds` — OK.
- T3×T4: `LaunchSpec`/`launch`/`Integrity` são a fronteira da UI — OK.
- T4×T5: smoke depende da UI compilada + snapshots reais em `../../versions` — OK.
- T0 internal: módulo `app` NÃO entra na lib (é do binário, declarado no `main.rs` da T4) — OK.
- T1 internal: ordenação com datas ausentes usa `""` (vai pro fim) — consistente com o teste de ordem.
- T2 internal: slug permite começar com dígito (spec regex `[A-Za-z0-9]` inicial) — testes alinhados a isso.
- T3 internal: `build_launch_spec` NÃO cria perfil (só valida existência); quem cria é a T4 via `ensure_profile` antes — ordem fixada no plano da T4.

Scan clean com os rulings acima. Dispatch T0.

- Task 0: complete (sem git; launcher/Cargo.toml + lib/main stubs + 3 módulos vazios
  pré-declarados, build verde eframe 0.29.1/sha2 0.10.9, review Approved sem minors).
  ⚠️ build-não-reexecutado do reviewer: resolvido na prática pelas compilações das
  T1–T3/T5 que seguem; reconfirmar na suíte final da T5.

- Task 1: complete (sem git; src/manifest.rs, 10 testes manifest, review Approved).
- Task 1: minor (deferred): doc-comment do módulo diz "hashing" (não há hash ali) — cosmético.
- Task 1: minor (deferred, plan-mandated): null/tipo errado em binary/tests/listas derruba o parse inteiro (versão some da lista) — hardening futuro; ordenação lexical de versão ("0.10"<"0.9") + sem tie-break terciário.
- Task 3: review Approved, MAS controlador encontrou desvio da spec não pinçado pelo reviewer:
  `build_launch_spec` gravava `cwd: entry.dir` em vez da pasta do perfil (spec: cwd=perfil é o isolamento de packs).
  Fix de 1 linha + teste despachado ao implementador da T3; T3 só fecha após fix + re-check.

- Task 2: complete (sem git; src/profile.rs, 18 testes próprios, review Approved).
- Task 2: minor (deferred): `ensure_profile` exists-then-write não-atômico (TOCTOU) — accepted por spec; `create_new` se endurecer depois.
- Task 2: minor (deferred): `list_profiles`/`list_worlds` não seguem symlinks/junctions (`file_type`) — comportamento p/ pastas reais correto.
- Task 3: reviewApproved com minors (deferred): `launch()` spawn sem teste (smoke na T5 por desenho); branches FOV-clamp/file-as-profile/sha-vazio sem assert; `to_string_lossy` em VOXEL_PROFILE_DIR; limpeza de temp só após asserts.
- Task 3: complete após fix do cwd (controlador verificou a linha 63 `cwd: profile_dir.to_path_buf()` e `cargo test --lib` = 38 passed reexecutado).

- Task 4: complete (sem git; src/app.rs + main.rs reescrito, build sem warnings,
  núcleo 38 testes intacto, smoke abre/responde, review Approved).
- Task 4: minor (deferred): perfil deletado pode ressurgir se `ensure_profile(default)` falhar (rebind no Err);
  `pending_delete` sobrevive a refresh da mesma versão; "Pasta aberta" só confirma spawn (saves/ pode não existir).
- Task 4: minor (deferred): integridade síncrona na UI thread e `list_worlds` a cada repaint — background/refresh-por-página depois; botões com seed inválida não esmaecem (gate funcional ok).

- Task 5: complete (sem git; launcher.exe raiz 13.592.754 bytes SHA C7AD47…E292,
  smokes 1/2 com screenshots, pack magenta no perfil + limpeza, review Approved).
  ⚠️ tests/build não reexecutados pelo reviewer = resolvido pelo controlador abaixo.
- Task 5: minor (deferred): evidência foreign-cwd é frame idêntico ao smoke 1 (prova fraca por artefato);
  log do pack só em %TEMP% (magenta corrobora); path absoluto da máquina no README é nit de portabilidade.

## Final whole-branch review — Ready to merge: Yes (sem fix wave)

- Nenhum fix-before-handoff; todos os minors deferred triados como seguros (triggers nomeados no review).
- Condição de entrada da v0.2 (Important): contrato de herança de envs — o jogo herda o
  ambiente do launcher; ao consumir VOXEL_* na v0.2, limpar as chaves do launcher antes
  de aplicar o spec e trocar a conversão lossy do profile dir. Carregado para a T9/v0.2.
- Launcher v1 entregue: `voxel-skeleton/launcher.exe` + crate em `launcher/`; workspace
  preservado (sem git, mesmo motivo da v0.1). Próximo: SDD da v0.2 em workspace próprio.

## Pós-launcher autorizado pelo usuário (2026-12-12, ausência + autoridade total)

- Usuário saiu e autorizou: ao terminar o launcher, testar a inicialização do jogo
  e começar a PRÓXIMA snapshot (v0.2) com sobrevivência e suas funções
  (animação de quebrar bloco, correr/sprint, inventário, menus estilo Minecraft,
  salvar mundos), separando em versões seguintes o que for grande demais, e
  pesquisando as funcionalidades específicas do Minecraft para fidedignidade.
- Decisões tomadas pelo controlador (autoridade delegada): v0.2 = Sobrevivência +
  Mundo Salvo conforme spec `docs/superpowers/specs/2026-12-12-v0.2-survival-saved-world-design.md`
  e plano `docs/superpowers/plans/2026-12-12-v0.2-survival-saved-world.md`
  (valores da minecraft.wiki; crafting/ferramentas/comida/mobs/entidades → v0.3).
  Execução SDD própria (workspace novo) começa após T5+review final do launcher.
