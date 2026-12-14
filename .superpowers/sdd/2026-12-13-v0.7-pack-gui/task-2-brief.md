### Task 2: Fiação de packs (filtro/ordem, reload de atlas, HUD coordenado)

**Files:** Modify `src/resourcepack.rs`, `src/texture.rs`, `src/render.rs`, `src/main.rs`.
**Interfaces:**
- Consumes: contratos da T1 (`HudSprites`, `hud_sprites_from_pack`, `GameMenu::new(..., gui_buttons, hud_sprites)`, `set_hud_sprites`/`set_gui_buttons`, `MenuAction::ResourcePacksChanged{disabled, order}`/`OpenResourcePacksFolder`, `GameOptions.disabled_packs/pack_order`, `MenuUiState.packs`). Se a T1 ainda não aterrissou, programe contra estas assinaturas e rode de novo quando compilar (até ~10 min de espera).
- Produces:
  - `resourcepack.rs`:
    - needed-keys += `gui/sprites/hud/crosshair.png`, `gui/sprites/hud/hotbar.png`, `gui/sprites/hud/hotbar_selection.png`, `gui/sprites/hud/heart/container.png`, `gui/sprites/hud/heart/full.png`, `gui/sprites/hud/heart/half.png`, `gui/sprites/hud/food_empty.png`, `gui/sprites/hud/food_half.png`, `gui/sprites/hud/food_full.png`.
    - `pub fn order_and_filter_packs(packs: Vec<PathBuf>, disabled: &[String], order: &[String]) -> Vec<PathBuf>` — remove os cujo `file_name` (lossy) está em `disabled`; ordena: primeiro os presentes em `order` (na ordem da lista), depois os demais **na ordem de descoberta** (estável). Nome de arquivo repetido em `order` é ignorado após a primeira ocorrência.
  - `texture.rs`: `pub fn load_startup_atlas_and_packs_filtered(disabled: &[String], order: &[String]) -> (AtlasImage, HashMap<String, DynamicImage>)` — override `atlas.png` continua curto-circuitando com mapa vazio; senão descobre → `order_and_filter_packs` → carrega o mapa → compõe. `load_startup_atlas_and_packs()` delega com listas vazias; `load_startup_atlas()` idem (comportamento atual preservado).
  - `render.rs`: `Renderer::draw` ganha `show_crosshair: bool` (último parâmetro, depois de `show_hud`) — no passe HUD, os quads da mira só são gerados quando `true` (hotbar segue o `show_hud`); `pub fn reload_atlas(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, atlas: &AtlasImage)` recria a textura do atlas e **todos** os bind groups que a referenciam (reutilizando layouts/pipelines existentes; a textura de rachaduras não muda).
  - `main.rs`:
    - Boot: carrega as opções **antes** do atlas quando o código atual permitir (senão, aplica o filtro relendo as opções já carregadas — o importante é o atlas inicial já nascer filtrado/ordenado); usa `load_startup_atlas_and_packs_filtered(&options.disabled_packs, &options.pack_order)`; constrói `gui_buttons` **e** `hud_sprites` do mesmo mapa; passa ambos ao `GameMenu::new`.
    - Cache `pack_infos: Vec<PackInfo>` no App, montada no boot e refeita só em `ResourcePacksChanged` (nome = `file_name` lossy do path; descrição via `read_pack_description`; `enabled` = não está em `disabled_packs`) — passada ao `MenuUiState` a cada frame **sem** reler disco.
    - `ResourcePacksChanged { disabled, order }`: atualiza `options.disabled_packs/pack_order`, persiste `options.json`, recarrega packs filtrados/ordenados, recompõe o atlas, `renderer.reload_atlas(...)`, atualiza os sprites do menu (`set_gui_buttons`/`set_hud_sprites`, reconstruídos do novo mapa) e loga o reload concluído.
    - `OpenResourcePacksFolder`: abre no Explorer o primeiro diretório `resourcepacks` existente entre `<exe_dir>/resourcepacks` e `./resourcepacks` (nessa ordem); se nenhum existir, cria o `<exe_dir>/resourcepacks`? Não — só loga e não abre nada (status via log); nunca panic.
    - Coordenação do HUD no frame: `hud_active = menu.hud_sprites().hotbar.is_some()`; `show_hud_3d = screen().is_none() && !hud_active`; `show_crosshair_3d = show_hud_3d && menu.hud_sprites().crosshair.is_none()`; passar ambos a `draw` (highlight continua gated por tela como hoje).

- [ ] **Step 1: Testes que falham** — `order_and_filter_packs`: desabilitar remove só o nomeado; ordem explícita inverte a descoberta; não-listado vai depois preservando ordem relativa; duplicado em `order` não duplica o pack.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib resourcepack`).
- [ ] **Step 3:** needed-keys + helpers + variante filtrada no texture (delegação da antiga).
- [ ] **Step 4:** `reload_atlas` no renderer + parâmetro `show_crosshair` no `draw`.
- [ ] **Step 5:** Fiação no main (boot filtrado, cache de packs, handlers de reload/abrir pasta, flags de HUD).
- [ ] **Step 6:** `cargo test` + `cargo build` verdes; smoke curto (boot no título com `VOXEL_WORLDS_DIR` temp, kill limpo, zero arquivos persistidos pelo efêmero).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"` (workdir raiz).

Paralelismo: outro agente está em `menu.rs` (T1) com as mesmas assinaturas pinadas. Edite **só** os 4 arquivos acima. Se a compilação falhar só pela T1 não ter aterrissado, aguarde ~30–60s e rode de novo (até ~10 min); persistindo, reporte `NEEDS_CONTEXT` com o erro — não mude as assinaturas pinadas.
