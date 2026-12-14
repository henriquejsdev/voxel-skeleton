# v0.7 docs fix wave — report

Date: 2026-12-13
Scope: docs-only. Touched only `versions/v0.7.0-pack-gui/manifest.json` and root `README.md`
(plus this report). No source-code changes, no rebuild/repackage.

Code order verified in `src/menu.rs:2451-2504` (`show_paused_ui`): Voltar ao Jogo →
Conquistas|Estatísticas → Dar Feedback|Reportar Bugs → Mods (full row, `mc_button`, disabled) →
Opções…|Abrir para LAN → Salvar e voltar ao título. Pack order verified in
`src/resourcepack.rs:58-88` (listed packs first in list order, unlisted after in discovery order;
later loads override earlier). Open-folder verified in `src/main.rs:558-577`
(`<exe_dir>/resourcepacks` first, then `./resourcepacks`, first existing wins).

## Per-line changes (post-edit line numbers)

### `versions/v0.7.0-pack-gui/manifest.json`

- `:48` — Resource Packs mechanics entry: added pack-order clarification clause
  "o de baixo vence: o topo da lista carrega primeiro, com menor prioridade, e packs nao
  listados carregam depois, na ordem de descoberta, e vencem" after "ordem (sobe/desce; …)".
- `:49` — pause mechanics entry rewritten to code order: "… Dar Feedback|Reportar Bugs
  (desabilitados, 'Em breve'); Mods (linha cheia, desabilitado, 'Mods chegam numa versao
  futura'); Opcoes…|Abrir para LAN (Abrir para LAN desabilitado, tooltip de protocolo);
  Salvar e voltar ao titulo". Removed old claim "Abrir para LAN …; Opcoes…|Opcoes de Mods…".
- `:84` — known-limitations label sync (ancillary): "Mod Options… desabilitado" →
  "Mods (linha cheia na pausa) desabilitado".

### `README.md`

- `:123-128` — pause-order bullet rewritten to code order (PT-BR): Voltar ao Jogo;
  Conquistas|Estatísticas (desabilitados); Dar Feedback|Reportar Bugs (desabilitados);
  **Mods** (linha cheia, desabilitado, "Mods chegam numa versão futura");
  **Opções…** | **Abrir para LAN** (LAN desabilitado, tooltip de protocolo);
  Salvar e voltar ao título.
- `:154-157` — pack order: "(o de cima vence em conflito de textura)" →
  "(o de baixo vence em conflito de textura: o de cima carrega primeiro, com menor
  prioridade; packs não listados carregam depois, na ordem de descoberta, e vencem)".
- `:165-166` — Abrir pasta (was ~`:163` pre-edit): "abre a pasta `resourcepacks/` do
  cwd/perfil" → "abre a pasta `resourcepacks/` ao lado do executável primeiro; se ela
  não existir, a do cwd/perfil em segundo".
- `:480-481` — second Resource Packs page mention (passo a passo, item 4): added clause
  "na lista, o de baixo vence, porque o de cima carrega primeiro".
- `:600` — "o jogo v0.6 ainda ignora …" → "o jogo v0.7 ainda ignora …" (current-snapshot
  phrasing in the Launcher/Testes area; historical v0.6 mentions elsewhere left untouched).
- `:610` — test counts: "lib (211 testes) + binário (20 testes) = 231 no jogo" →
  "lib (211 testes) + binário (22 testes) = 233 no jogo; launcher: 45 lib + 0 bin" (unchanged).
- `:615` — heading "## Escopo v0.6 e não-objetivos" → "## Escopo v0.7 e não-objetivos".
- `:636-637` — other pause-order mention in the scope paragraph: "(voltar,
  conquistas/estatísticas, feedback/bugs, LAN, opções/mods, salvar e sair …)" →
  "(voltar, conquistas/estatísticas, feedback/bugs, mods, opções/LAN, salvar e sair …)".
- `:704-707` — limitations label sync (ancillary): "o Opções de Mods… também" →
  "o botão **Mods** da pausa também".

No remaining "o de cima vence", "Opções de Mods", "Opcoes de Mods", "Mod Options",
"20 testes", "231 no jogo", "Escopo v0.6", or "jogo v0.6" in either edited file
(verified by grep; historical v0.6 generation/changelog mentions in README remain on purpose).

## Verification (fix 5)

Commands run from workdir `C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton`:

```powershell
$manifest = "versions\v0.7.0-pack-gui\manifest.json"
$json = Get-Content -Raw -LiteralPath $manifest | ConvertFrom-Json
"JSON parse OK: name=$($json.name) version=$($json.version) tests.lib=$($json.tests.lib) tests.bin=$($json.tests.bin) tests.total=$($json.tests.total) binary.sha256=$($json.binary.sha256) binary.bytes=$($json.binary.bytes)"
$exe = "versions\v0.7.0-pack-gui\voxel-skeleton.exe"
$h = Get-FileHash -LiteralPath $exe -Algorithm SHA256
$len = (Get-Item -LiteralPath $exe).Length
"SHA256=$($h.Hash)"; "Bytes=$len"; "Path=$exe"
"HashMatchExpected=$($h.Hash -eq '7111E1253BB3F297AEC6B68DE25CC67FA420DE78A43D65F06DB920D241FE5391')"
"BytesMatchExpected=$($len -eq 28219923)"
```

Output:

```
JSON parse OK: name=voxel-skeleton version=0.7.0-pack-gui tests.lib=211 tests.bin=22 tests.total=233 binary.sha256=7111E1253BB3F297AEC6B68DE25CC67FA420DE78A43D65F06DB920D241FE5391 binary.bytes=28219923
SHA256=7111E1253BB3F297AEC6B68DE25CC67FA420DE78A43D65F06DB920D241FE5391
Bytes=28219923
Path=versions\v0.7.0-pack-gui\voxel-skeleton.exe
HashMatchExpected=True
BytesMatchExpected=True
```

## Result

- `manifest.json` parses as valid JSON after edits (`ConvertFrom-Json` OK).
- Exe untouched: SHA256 `7111E1253BB3F297AEC6B68DE25CC67FA420DE78A43D65F06DB920D241FE5391`,
  28,219,923 bytes — matches expected `7111E125…FE5391`, 28,219,923 B.
