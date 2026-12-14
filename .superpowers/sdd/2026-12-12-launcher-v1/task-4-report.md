# Task 4 — UI egui completa (integradora) — Relatório

## Status

Concluída. `cargo build` verde e `cargo test` do crate completo verde (38 testes do núcleo intactos). Um smoke curto de abertura/fechamento foi feito (ver “Smoke”); screenshot completo fica para a T5.

## Arquivos alterados

- Criado: `voxel-skeleton/launcher/src/app.rs` — toda a UI (`LauncherApp`, tema, 4 páginas).
- Reescrito: `voxel-skeleton/launcher/src/main.rs` — `mod app;` + `fn main()` com `eframe::run_native` (janela 920×620, mín. 720×480).
- **Não alterados**: `manifest.rs`, `profile.rs`, `launch.rs`, `lib.rs`, `Cargo.toml` (o bin consome o núcleo via crate `voxel_launcher`).

Nota de API (eframe 0.29.1): o creator do `run_native` precisa ser `Box::new(|cc: &CreationContext| -> Result<Box<dyn App>, DynError>)` — o compilador forçou as duas correções (tipo explícito do parâmetro e o `Box::new` do closure) e um `1.0_f32` explícito; build final sem warnings.

## O que foi implementado

Estado `LauncherApp`: raiz descoberta, `versions`, seleção de versão (índice `Option`) e de perfil, rascunho de settings (`seed_text` + toggles/valores de render/FOV sobre `ProfileSettings`), cache de integridade da seleção, `pending_delete` (confirmação em 2 cliques), `status`, página atual.

- **Versões**: lista lateral (painel de 240px redimensionável) com nome/versão e selo laranja “exe ausente”; detalhes em `ScrollArea` — nome, versão, versão anterior (se houver), data do snapshot, seed padrão do manifesto, binário (caminho, tamanho real × manifesto, encontrado/ausente, SHA-256 do manifesto), testes (lib/bin/total presentes), mecânicas, limitações conhecidas (+ escopo/roteiro quando presentes). Botões: **Jogar** (verde, grande), Verificar integridade, Abrir pasta (pasta da versão), Atualizar. Estado vazio honesto quando não há versões.
- **Perfis**: lista com perfil selecionado marcado, criar por input de slug (validado por `valid_profile_name`, com regra explicada em PT-BR), excluir com confirmação em 2 cliques (1º clique arma “Confirmar exclusão?”, 2º apaga), Abrir pasta por perfil.
- **Mundos**: lista de `saves/` do perfil selecionado (nome + caminho + Abrir pasta por mundo), botão “Abrir pasta de mundos”, estado vazio explicando onde os mundos ficam.
- **Opções**: seed opcional (texto; erro de parse destacado em vermelho e bloqueia salvar/jogar), toggle + slider de distância de renderização 2–16, toggle + slider de FOV 50–100, botões Salvar/Restaurar (verde / neutro).
- **Rodapé**: linha de `status` permanente (ponto verde + texto com wrap).

Comportamentos do brief:

- Startup descobre versões via `default_root_candidates` + `find_versions_root` + `discover_versions`, seleciona a primeira (mais recente) e garante o perfil `default`.
- Trocar de versão chama `ensure_profile(DEFAULT)` e recarrega perfis + rascunho; trocar de perfil recarrega o rascunho sem tocar no disco.
- **Jogar** salva o rascunho primeiro (`persist_draft`): seed inválida ⇒ status de erro e **não joga**; depois `build_launch_spec` + `launch`, `Child` descartado sem aguardar; qualquer erro vira `status` — nunca panic.
- Abrir pasta usa `Command::new("explorer").arg(path)` (argumento separado).
- Atualizar redescobre preservando a seleção por nome da pasta da versão; se a versão sumiu, cai para índice válido (`.filter(< len).unwrap_or(0)`) e refaz o fluxo de troca.

## Layout/tema

Tema escuro: painéis `#1B1B1B`, janela `#141414`, acento verde `#4CAF50` / escuro `#2E7D32` (seleção, botão Jogar/Salvar) / claro `#81C784` (título, “selecionado”, sucesso). Avisos em laranja, erros em vermelho suave, textos auxiliares em cinza `#9E9E9E`. Espaçamento `item_spacing` 8×6 e `button_padding` 10×5. Cabeçalho fixo com os 4 tabs, rodapé de status fixo; na página Versões, sidebar à esquerda e detalhes com botões fixos acima da área rolável. Textos curtos em PT-BR.

## Verificação

Comando (workdir `launcher`, env do brief):

```powershell
cargo build  # verde (dev, sem warnings no build final)
cargo test   # ok. 38 passed; 0 failed (lib) + 0 (bin) + 0 doc-tests
```

Auto-revisão por busca em `app.rs`/`main.rs`: nenhum `unwrap(`/`expect(`/`panic!`/indexação direta — acessos via `.get()`, `.first()`, `.position()`, `unwrap_or`. Seleção revalidada após refresh; lista vazia (máquina nova) tratada em todas as páginas; rascunho parseado/clampado na conversão e no save.

## Smoke (honestidade)

Limite respeitado: um único smoke curto de abertura/fechamento, **sem** screenshot nem interação com botões (isso é a T5).

1. Primeira tentativa nem abriu: o script PowerShell falhou ao passar `-WorkingDirectory` com caminho acentuado (encoding do `.ps1`) — `DirectoryNotFoundException`, nenhum processo iniciado (`RemainingProcesses=0`).
2. Segunda tentativa: abriu `voxel-launcher.exe` (debug) com cwd na pasta do launcher; após ~4 s: `HasExited=False`, `MainWindowTitle=Voxel Launcher`, `Responding=True`. Em seguida `Stop-Process -Force`, `FinalHasExited=True`, `RemainingProcesses=0` — **nenhum processo ficou rodando**.
3. Efeito colateral esperado do startup: `ensure_profile` confirmou/criou `versions/v0.1.0-skeleton/profiles/default/settings.json` (comportamento projetado, não é alteração de código-fonte).

## Concerns

- Na sidebar, o rótulo selecionável usa `"nome\nversão"` em um único widget; a quebra visual deve ser conferida no screenshot da T5 (se renderizar em linha única, continua legível).
- “Verificar integridade” hasheia o exe (~20 MB) de forma síncrona na thread de UI: pausa curta aceitável nesta escala, mas trava a janela durante o cálculo em exes maiores.
- “Criar perfil” com nome já existente apenas seleciona/carrega o perfil existente (via `ensure_profile` idempotente), em vez de acusar duplicidade.
- Excluir o último perfil selecionado recria o `default` vazio (para manter sempre um perfil válido selecionável).
- A lista de perfis só é recarregada em ações da UI/troca de versão/Atualizar; mudanças externas em disco aparecem após “Atualizar” na página Versões. Mundos são relistados a cada frame.
