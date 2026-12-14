# T6 (v0.11) — Skin manager no launcher: relatório

## Resumo

Página **Skin** no launcher (`launcher/src/app.rs`, padrão da página Configurações:
header com aba, `t()` PT/EN, status no rodapé, botão de acento) + módulo novo
`launcher/src/skin.rs` (`voxel_launcher::skin`) com toda a lógica pura/persistência.
Preview frontal 2D via painter do egui (textura `NEAREST` recomposta por chave
perfil|modelo|tamanho|mtime), arquivo atual + modelo atual do disco, seletor
**Clássico (wide)/Linha (slim)** persistido na hora, aplicar por caminho validado,
remover, e download opcional por nome do jogador (Minotar, thread + `curl.exe`).
Árvore `src/` do jogo intocada (leituras read-only de `menu.rs`/`main.rs` para
confirmar o contrato).

## Caminhos exatos gravados + garantia "o jogo acha"

Por perfil selecionado, o launcher grava exatamente:

```
<version-dir>/profiles/<perfil>/resourcepacks/skin.png
<version-dir>/profiles/<perfil>/resourcepacks/skin-model.txt   (conteúdo: "wide" ou "slim", sem newline)
```

- `<version-dir>/profiles/<perfil>` é o `profile_dir` já existente do launcher
  (`profile.rs:62-68`), e `resourcepacks/` é a pasta que `ensure_profile` já cria
  no perfil (`profile.rs:79`).
- O lançamento do jogo usa `cwd = profile_dir` (`launch.rs:83-88`,
  `build_launch_spec`) e exporta `VOXEL_PROFILE_DIR=<perfil>`. Logo
  **`resourcepacks/skin.png` fica sob a raiz cwd do jogo lançado**.
- Contrato do jogo (estado v0.10, confirmado por leitura): prioridade
  pack → arquivo → Steve procedural (`main.rs:285-296`), descoberta do arquivo
  solto exe-dir → cwd (`menu.rs:385-400`). A T7 (contrato fixado no plano/pai)
  lê `skin-model.txt` ao lado do `skin.png` pelas raízes de descoberta de packs:
  `resourcepacks/` do exe-dir primeiro, depois `resourcepacks/` do cwd.
  **Nossos arquivos caem na raiz cwd — são achados quando não há
  `skin.png` sombreando no `resourcepacks/` do exe-dir.** Dependência de
  interface explícita: se a T7 mantiver só as raízes peladas exe/cwd (sem
  `resourcepacks/`), o arquivo do launcher não é encontrado — verificar no smoke
  da T9. Ressalva conhecida e herdada: se o pack habilitado tiver textura de
  jogador, ela vence o arquivo solto na prioridade do jogo (o preview do
  launcher mostra a skin do arquivo independentemente).

## Decisão de dependências (justificativa)

| Dep | Decisão | Motivo |
|---|---|---|
| `image` 0.25 (`png` only) | **adicionada** (`launcher/Cargo.toml`) | Já estava na árvore como transitiva do `eframe` (lockfile: `image 0.25.10`); vira dependência direta sem **nenhum crate novo** no grafo (o lock só ganha `"image"` na lista de `voxel-launcher`). Necessária para decodificar/validar PNG (preview, detecção slim) e para gerar PNGs sintéticos nos testes. |
| `rfd` | **não adicionada** | Não está no lockfile nem na árvore. Entraria puxando crates novos de diálogo nativo (risco de fetch/código não-testável aqui). Plano prevê o fallback: campo de caminho completo + **Aplicar** (valida antes de gravar) + **Abrir pasta do perfil** (Explorer existente). Documentado na própria UI. |
| `ureq`/`reqwest` | **não adicionadas** | Não estão na árvore; trariam pilha TLS nova (rustls/webpki…) só para um GET best-effort. O launcher já é Windows-only e shell-outa para `explorer.exe`; o download usa **`curl.exe` do sistema** (`-fsSL --max-time 20`) em thread, com canal de retorno — falha qualquer ⇒ status, nada gravado. `curl 8.13.0 (Windows)` verificado presente nesta máquina; o fetch contra o Minotar real **não** foi exercitado (sem rede nos testes — ver Concerns). |

## Regra slim (download) e preview

- **Detecção slim** (`is_slim_skin_rgba`, layout 64×64 escalado por fator inteiro):
  pela pesquisa (§5 entity-models-report, lido do projeto): a 4ª coluna da face
  frontal de cada braço slim é inutilizada (footprint acaba em u=54/46 vs 56/48
  do wide). Slim ⇔ coluna x=47 (braço dir., y20..32) **e** x=39 (braço esq.,
  y52..64) 100% alpha 0, com algum alpha>0 nas 3ª colunas (x=46/x=38). Só um
  braço limpo ⇒ wide; imagem toda transparente ⇒ wide.
- **Preview** (`compose_front_preview`, 16×32): recorta as faces frontais da
  camada base nas retas da tabela do jogo (`skin_face_rect_px`): cabeça (8,8),
  torso (20,20), braço dir. (44,20), braço esq. (36,52), perna dir. (4,20),
  perna esq. (20,52). Slim: 3 colunas encostadas no torso (dir. em dst x1..4,
  esq. em x12..15). Overlay (chapéu/jaqueta) não é composto — mesmo corte da
  doll do jogo (`menu.rs:402-405`).
- **Validação na aplicação** (`validate_skin_bytes`): PNG decodificável,
  quadrado, múltiplo de 64 (64×64 ou HD 128/256). 64×32 legado é rejeitado
  (geometria do jogo é 64×64 fixa; legado desalinharia — `menu.rs:377`).
  Falha de validação/leitura ⇒ **nada é escrito nem sobrescrito** (testado).
- Arquivo local: o seletor manual é a autoridade do modelo. Download: a
  detecção decide e atualiza o seletor (hint na UI). Trocar o rádio grava
  `skin-model.txt` na hora (mesmo sem `skin.png` — persiste a preferência;
  o jogo só consulta o txt ao lado de um `skin.png`).

## TDD (evidência)

- Baseline antes de tocar: `cargo test` do launcher = **45 passed**.
- Vermelho: `skin.rs` com stubs + testes finais ⇒ filtro `skin`:
  **3 passed, 8 failed** (roundtrip, validate, preview wide/slim, slim, model, url).
- Verde: implementação ⇒ filtro `skin` **11 passed**; suíte completa do launcher:
  **56 passed, 0 failed, EXIT=0, sem warnings** (único erro foi `Pos2::ONE`
  inexistente no egui 0.29, corrigido para `pos2(1.0,1.0)` e re-verde).
- Testes novos (`skin::tests`, 11): paths em `resourcepacks/`; parse do modelo
  (caixa/espaço/newline/lixo); save/load roundtrip + missing⇒Wide;
  apply/remove roundtrip em perfil temp (bytes idênticos, txt=`slim`, remoção
  idempotente); apply inválido não escreve nem sobrescreve (não-PNG, 32×32,
  origem ausente); validate (64 ok, 128 HD ok, 64×32/32×32/lixo rejeitados);
  preview wide pixel-a-pixel (segmentos vizinhos com cores distintas pegam
  off-by-one; coluna 44..47 do braço mapeada); preview slim (3 colunas,
  folgas transparentes); preview dimensões inválidas ⇒ None;
  detecção slim (dois braços limpos ⇒ slim; um só ⇒ wide; tudo transparente ⇒ wide);
  URL Minotar (validação estrita de nome: 1–32 `[A-Za-z0-9_]`, trim).

## Arquivos

- `launcher/src/skin.rs` (novo): `SkinModel`, paths, `load/save_skin_model`,
  `validate_skin_bytes`, `decode_skin_rgba`, `apply_skin_png/bytes`, `remove_skin`,
  `is_slim_skin_rgba`, `compose_front_preview`, `minotar_url`, `fetch_minotar_skin` + testes.
- `launcher/src/app.rs`: aba Skin no header; campos de estado; `show_skin_page`
  (preview por painter, labels do disco, rádio persistido, caminho+Aplicar+
  Abrir pasta, Remover, Baixar com thread/canal e `poll_skin_download` no `update`),
  `apply/remove/start_download/reload_preview`. `show_footer` **não tocado**
  (fricção mínima com o agente footer-fix em paralelo).
- `launcher/src/lib.rs`: `pub mod skin;`
- `launcher/Cargo.toml` + `Cargo.lock`: dep direta `image` (ver acima).
- Este relatório.

## Self-review

- [x] Item a item da T6 do plano: preview frontal por regiões ✓; nome do arquivo
  atual ✓; Escolher arquivo…→fallback caminho+Abrir pasta (justificado) ✓;
  Remover apaga png+txt ✓; seletor Clássico/Linha persistido ✓; nome+Baixar
  Minotar best-effort com detecção documentada ou seletor ✓; grava em
  `<perfil>/resourcepacks/` ✓; testes temp-profile + pixel-check ✓.
- [x] Recarga de preview: chave perfil|modelo|len|mtime (troca de perfil via
  Varsões/criar/excluir sincroniza o modelo do disco) + limpeza explícita após
  aplicar/remover/baixar/trocar modelo.
- [x] Download: thread não congela a UI; clique durante download é ignorado
  (rótulo "Baixando…"); se o perfil trocar no meio, a skin vai para o perfil do
  clique (nomeado no status) e **não** mexe no seletor do perfil corrente.
- [x] Nada na árvore do jogo alterado; suíte completa verde.

## Concerns

1. **Interface com a T7** (acima): garanti `cwd/resourcepacks/`; a T7 precisa ler
   `skin-model.txt` dessa raiz (2ª na ordem exe→cwd). Confirmar no smoke da T9,
   inclusive o sombreamento por pack com textura de jogador.
2. **Fetch real não exercitado**: `curl.exe` existe (8.13.0), URL/validação/
   apply-bytes testados; um GET vivo ao Minotar fica para o smoke da T9
   (ambiente de teste sem rede). Falhas de rede/curl estão tratadas (status, nada gravado).
3. Preview é camada base (sem overlay chapéu/jaqueta), igual à doll do jogo —
   chapéu desenhado na skin aparece no jogo 3D, não no preview 2D.
4. 64×32 legado rejeitado na aplicação (decisão alinhada à geometria 64×64 do
   jogo); mensagem de erro na UI explica o formato esperado.

## Fix round 1 (pós-review)

Três Minors, só `launcher/src/skin.rs` + `launcher/src/app.rs`:

1. **Escrita atômica do par** — `write_skin_bytes` (`skin.rs:133`): os dois arquivos
   são escritos em temporários no mesmo `resourcepacks/` (`skin.png.tmp-<pid>`,
   `skin-model.txt.tmp-<pid>`); destinos atuais viram `.bak-<pid>`; commit por
   rename no mesmo diretório **PNG primeiro, txt por último (marcador de commit)**;
   sucesso apaga os backups. Qualquer falha limpa os temporários e roda
   `rollback_pair` (`skin.rs:109`), restaurando o par anterior — falha no estágio
   (escrita dos temps) nem chega a tocar os destinos.
2. **Botão de pasta** — `app.rs:1213` (rótulo "Abrir pasta de resourcepacks") +
   `app.rs:1225`: abre `skin_resourcepacks_dir(&profile_dir)` em vez da raiz do
   perfil (alinhado ao caminho exibido acima do campo); import em `app.rs:24`.
3. **Teto do download** — `skin.rs:345-346`: `Command::new("curl.exe")`
   (explícito, como já documentado no código) com
   `-fsSL --max-time 20 --max-filesize 2097152` (2 MiB; excesso ⇒ curl sai com
   erro ⇒ `Err`, nada gravado).

Teste novo: `apply_sobrescreve_par_via_temp_sem_residuos` (`skin.rs:499`) —
aplica wide, sobrescreve com slim por cima do par existente via temp+rename,
confere bytes/txt novos e ausência de resíduos `.tmp-`/`.bak-` em
`resourcepacks/` (a preservação do par em apply inválido segue coberta pelo
teste preexistente `apply_invalido_nao_escreve_nem_sobrescreve`).

Resultado (`cargo test`, manifest `launcher/Cargo.toml`, target compartilhado):

```
EXIT=0
test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
(56 baseline + 1 novo; bin/doc-tests 0, sem warnings)
```

## Fix round 2 (pós re-review)

Borda do rollback no primeiro apply: sem par prévio (sem `.bak`), se o rename
do txt falhasse após o commit do PNG, o `rollback_pair` antigo só agia em
arquivos com backup e o `skin.png` novo ficava para trás (nem intacto nem
ausente). Só `launcher/src/skin.rs` mudou:

- **Decisão pura por arquivo** — `rollback_action(has_backup, committed)`
  (`skin.rs:118`, enum em `skin.rs:112`) + tabela-verdade:

  | has_backup | committed | ação |
  |---|---|---|
  | true | true | `RestoreBackup` (remove o colocado, renomeia `.bak` de volta) |
  | true | false | `RestoreBackup` (destino está no `.bak`; restaura) |
  | false | true | `RemoveCommitted` (remove o recém-colocado: volta à ausência anterior) |
  | false | false | `Leave` (nunca existiu nesta operação: não toca) |

- **`rollback_pair` simétrico** (`skin.rs:132`): aplica a tabela por arquivo
  (PNG e txt) com as flags `png_committed`/`model_committed`; limpeza de
  temporários inalterada nos dois caminhos.
- **Flags no commit** (`write_skin_bytes`): `png_committed = true` em
  `skin.rs:232` (após o rename do PNG), `model_committed = true` em
  `skin.rs:249` (após o rename do txt); os três pontos de rollback (backup,
  rename PNG, rename txt) passam as flags correntes. Caminho de sucesso
  inalterado (backups descartados, sem resíduos).

Testes novos (sem mocking de OS): `rollback_action_tabela_verdade`
(`skin.rs:606`) cobre as 4 linhas; `rollback_pair_primeiro_apply_remove_png_commitado`
(`skin.rs:615`) simula em temp dir a borda exata — PNG commitado sem `.bak` ⇒
removido, txt ausente, temps limpos — e o caso com backup ⇒ conteúdo anterior
restaurado.

Resultado (`cargo test`, manifest `launcher/Cargo.toml`):

```
EXIT=0
test result: ok. 59 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
(57 da rodada 1 + 2 novos; bin/doc-tests 0, sem warnings)
```
