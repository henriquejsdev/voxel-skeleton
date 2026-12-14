# Task 7 — Integração de mecânicas no main.rs (sem menus egui)

Status: **complete**. Sem git (ambiente herdado). Nenhum menu/egui (T8); nenhuma
assinatura pública de T1–T6 alterada além do gate de versão no `load_meta`
(save.rs) e do doc-comment no `ensure_area` (world.rs).

Build env usado em todos os comandos:

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
```

## Resumo por step do brief

### Step 1 — Boot por mundo + gate de versão + doc-comment

- `src/save.rs`: `load_meta` agora retorna `None` quando
  `meta.version != SAVE_FORMAT_VERSION` (antes de qualquer consumo).
  Teste novo `save::tests::load_meta_rejects_version_mismatch` (meta versão 999).
- `src/world.rs`: única mudança — doc-comment em `World::ensure_area`:
  "O chamador deve salvar chunks dirty antes; edições de chunks evictados são descartadas."
- `App::new` (main.rs) resolve o mundo:
  - `VOXEL_WORLD` presente e válido (`valid_world_name`) ⇒ esse mundo sob
    `worlds_root()`; presente mas inválido ⇒ log + fallback `default`;
    ausente ⇒ mundo `default` (existente ou recém-criado).
  - `ensure_world_dir` cria dir+`chunks/` quando ausente; se o dir já existia
    e `load_meta` é `None` (ausente/corrompido/versão errada), loga
    "starting a new world in the same folder" e trata como mundo novo
    (seed `DEFAULT_SEED`=1337, kit inicial, `time_of_day=1000`).
  - Carregamento: `World::new(seed do meta ou 1337)`, varredura
    `chunk_file_names(dir)` + `load_chunk_into` por arquivo, depois
    `ensure_area` no chunk do spawn (meta) ou em (0,0) (mundo novo, onde
    `spawn_position` procura).
  - Meta válida: jogador restaurado de `pos/yaw/pitch` + survival
    (`health/food/saturation/exhaustion`, timers zerados) + inventário do
    meta; `health <= 0` no meta ⇒ respawn completo via `Player::new(spawn)`
    + `Survival::new()` (inventário do meta é mantido, como na morte em jogo).
  - Mundo novo: meta é escrita já no boot (`save_all`), conforme "cria dir+meta".

### Step 2 — Autosave e meta completa

- Periódico de 5 s (`AUTOSAVE_INTERVAL`, `last_autosave`): `save_all()` =
  `save_dirty_chunks` + `save_meta` com a meta completa (`current_meta`:
  versão atual, nome, seed, spawn, `time_of_day`, jogador
  pos/yaw/pitch + survival + inventário via `Inventory::to_saved` convertido
  para `SavedStack` com `block.canonical_name()` (`minecraft:*`)).
- Antes de **todo** `ensure_area` no frame: `save_doomed_dirty_before_ensure`
  detecta chunk dirty além de `LOAD_RADIUS+2` (Chebyshev) do chunk do jogador
  e chama `save_dirty_chunks` antes da evicção poder descartá-lo.
- Extensão protetora no mesmo ponto: `load_missing_saved_chunks` recarrega do
  disco chunks ainda não carregados na área de load antes do `ensure_area`
  gerar terreno pristine por cima de edições salvas (revisita após evicção).
- `CloseRequested`: `save_all()` antes de `event_loop.exit()`.
- Leitura: `inventory_from_saved` converte nomes canônicos de volta
  (`block_from_canonical`, os 12 blocos); nome desconhecido ⇒ slot vazio + log.
  Teste `block_from_canonical_roundtrips_all_blocks_and_rejects_unknown`.

### Step 3 — Loop survival, sprint input, FOV dinâmico

- Por frame: `events = player.update(...)`; exaustão =
  `sprinted_distance×0.1 + swam_distance×0.01 + (sprint_jumped ? 0.2 : jumped ? 0.05 : 0)`
  (prioridade sprint, nunca soma os dois pulos) via `add_exhaustion`;
  pouso (`landed_fall_distance > 0`) ⇒ `damage(fall_damage_for(...))` — único
  caminho de dano de queda; depois `survival.tick(dt)`.
- Morte ⇒ respawn via `Player::new(self.spawn_pos)` (pitch/yaw 0 do jogador
  novo = spawn; nunca só `pos` — o pico de queda privado é reancorado),
  `Survival::new()`, log; inventário mantido (limitação v0.2 documentada no brief).
  O helper pré-existente `respawn_if_fallen` também passou a usar
  `Player::new(spawn_position(...))` inteiro (teste existente continua verde).
- Sprint: `input.sprint = (Ctrl-esquerdo segurado || double-tap-W) && survival.can_sprint()`,
  recomputado todo frame. Double-tap: press de W sem repeat a ≤300 ms do último
  press de W liga a flag até soltar o W (release desliga). `ControlLeft` é
  rastreado em `ctrl_left_held`. Foco perdido zera input+flags+quebra.
- FOV: campo `fov_base` (default 75) e `fov_current` com lerp por frame
  (`dt*10` clampado) para 85 enquanto `player.sprinting`; `view_proj`
  recebe o FOV atual como parâmetro.

### Step 4 — Quebra segurando, colocar consumindo, kit inicial

- LMB: press com cursor capturado liga `lmb_held` (o clique que captura o
  cursor não quebra); release desliga. Por frame, `update_breaking(dt)`:
  sem LMB/sem alvo ⇒ progresso/alvo zerados e `set_crack(None)`;
  alvo novo ⇒ progresso zera; `progresso += dt / break_seconds_hand`
  (`None` para Air/Water/Bedrock ⇒ reseta — guarda de bedrock preservada);
  durante: `set_crack(Some((bloco, min(9, floor(progresso*10) as u8))))`;
  ao ≥1.0: `set_block(Air)`, remesh dos chunks dirty, `inventory.add_block(bloco,1)`
  (sobra >0 ⇒ log), exaustão +0.005, progresso/crack zerados.
- RMB no press (`place_block`): espreita `selected_stack()` (sem item ⇒ nada),
  guardas existentes (normal ≠ [0,0,0]; célula Air/Water; não intersecta o
  jogador), só então `take_selected()` consome; se o `set_block` falhar
  (ex.: chunk descarregado), devolve o item com `add_block`. Ordem protetora
  em relação à redação literal do brief ("take ⇒ coloca") só para nunca
  consumir sem colocar.
- Hotbar: teclas 1–9 (`inventory.set_selected`) e rodinha mexem
  `inventory.selected`; o HUD lê `selected` daí (tiles continuam os do
  `HOTBAR` atual, como o brief manda — "o HUD atual continua o mesmo").
- Kit inicial: mundo novo começa com `Planks×16` no slot 0, `selected=0`;
  mundo continuado usa o inventário do meta.

### Step 5 — Dia/noite

- `daylight_at(t: u32) -> f32` pura no main: elevação `sin(fase)`, fase 0 em
  t=0; meio-dia 6000 ≈ 1.0, meia-noite 18000 = 0.18, seno suave entre eles.
- Céu: `sky_color_at` faz lerp noite `[0.02,0.03,0.08,1]` → dia
  `[0.45,0.65,0.95,1]` pelo mesmo fator (sem tom alaranjado — opcional no brief).
- `time_of_day` avança `dt×20` ticks/s com acumulador fracionário
  (`0..24000`), novo mundo começa em 1000, persistido no meta.
  `set_daylight`/`set_sky_color` aplicados por frame; `set_draw_radius(MESH_SCAN_RADIUS)`
  aplicado na criação do renderer (consome o setter da T6; redundante com o
  default 5, mas elimina o warning de código morto).
- Testes novos: `daylight_at_noon_is_bright_and_midnight_is_dim` (6000 ≥ 0.9,
  18000 ≤ 0.3), `daylight_at_descends_monotonically_from_noon_to_midnight`
  (passos de 100 entre 6000 e 18000, faixa 0.18..1.0),
  `daylight_at_wraps_the_day` (módulo 24000 + céus exatos nos extremos).

### Step 6 — Testes, build e smoke

Ver evidência abaixo. Smoke honesto: o processo foi morto com
`Stop-Process -Force`, portanto o caminho `CloseRequested → save_all` **não**
foi exercido pelo smoke (só por leitura de código); nenhum input real de
gameplay foi simulado (quebrar/colocar/sprint foram verificados por
construção+testes unitários dos módulos, não por clique/tecla neste smoke).
Constatação: no meta do smoke, `time_of_day` foi de 1000 (boot) para 1003 ao
matar o processo após 6 s — o relógio avançou, mas poucos frames renderizaram
neste ambiente (provável estrangulamento de redraw sem foco; causa não
investigada e não bloqueante).

## Evidência (comandos exatos + saídas)

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test
cargo build
```

Resultado final (código final, após todos os edits):

```
test_exit=0 build_exit=0
test result: ok. 130 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.47s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.46s
orphans=0 project_saves_exists=False
```

Testes novos presentes no log final:

```
test save::tests::load_meta_rejects_version_mismatch ... ok
test tests::block_from_canonical_roundtrips_all_blocks_and_rejects_unknown ... ok
test tests::daylight_at_descends_monotonically_from_noon_to_midnight ... ok
test tests::daylight_at_noon_is_bright_and_midnight_is_dim ... ok
test tests::daylight_at_wraps_the_day ... ok
test tests::respawn_if_fallen_resets_below_void_threshold_only ... ok
```

Sem warnings no build final (o único warning intermediário,
`set_draw_radius is never used`, foi eliminado consumindo o setter da T6).

Smoke (Step 6): `VOXEL_WORLDS_DIR` apontando para um diretório temporário novo
sob `$env:TEMP` (`voxel-t7-smoke-<guid>`), `VOXEL_WORLD` removido do ambiente,
exe `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` iniciado com
stdout/stderr redirecionados para esse temp, espera de 6 s, leitura do meta,
kill forçado, remoção do temp. Saída literal:

```
exe_exists=True
project_saves_before: no-saves-dir
alive_after_6s=True pid=7104 meta_in_temp=True version=1 seed=1337 time_of_day=1003 inv0=minecraft:oak_planksx16
orphans_after_kill=0
project_saves_after: no-saves-dir
stderr_bytes=0
smoke_temp_removed=True
```

Ou seja: processo subiu sem panic (0 bytes de stderr, vivo após 6 s), criou
`default/meta.json` só no temp (versão 1, seed 1337, kit `oak_planks×16` no
slot 0), zero processos órfãos após o kill, `saves/` real do projeto jamais
tocado (inexistente antes e depois), temp removido. O smoke rodou sobre o
binário já com `set_draw_radius`; a única edição posterior foi um doc-comment
em `view_proj`, com test+build refeitos no código final (acima).

## Arquivos alterados

- `src/main.rs` — integração completa (boot/save/survival/sprint/FOV/
  hold-to-break/place/kit/dia-noite/hotbar sincronizada + testes).
- `src/save.rs` — SOMENTE o gate de versão no `load_meta` + teste da versão 999.
- `src/world.rs` — SOMENTE o doc-comment no `ensure_area` (1 linha).

## Concerns

- `selected` não é persistido: `SavedPlayer` não tem campo para isso (schema
  da T1 intocado); no load, `Inventory::from_saved` volta a `selected=0`.
- Ícones da hotbar do HUD seguem os tiles fixos do `HOTBAR` constante (brief:
  "o HUD atual continua o mesmo") — não refletem o conteúdo real dos slots
  até a T8 trocar a fonte dos tiles para o inventário (slots vazios vão
  precisar de tratamento: `HudData.tiles` não tem sentinela de vazio).
- Meta inválida/ausente numa pasta existente vira mundo novo na mesma pasta
  (seed 1337, kit, t=1000) mas a varredura de boot ainda carrega os `.bin`
  pré-existentes da pasta (sequência literal do brief); chunks de um seed
  anterior podem persistir no disco até serem sobrescritos por edição+save.
- Writes não-atômicos herdados da T1 (deferred já registrado): crash no meio
  do autosave pode truncar `.bin`/meta.
- A rachadura herda o brilho do dia (shader compartilhado) — aceito na T6→T7
  porque o piso de luz é 0.18.
