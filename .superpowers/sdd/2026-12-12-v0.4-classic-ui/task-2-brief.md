### Task 2: Fiação — sprites de pack no startup + escurecimento da pausa (main.rs/texture.rs)

**Files:**
- Modify: `src/texture.rs` (`load_startup_atlas_and_packs`), `src/main.rs` (passar sprites ao `GameMenu::new`; multiplicador de pausa no brilho)
- Test: nenhum unitário novo; build verde

**Interfaces:**
- Consumes: `GameMenu::new(..., gui_buttons: Option<GuiButtons>)` e `gui_buttons_from_pack(ctx, textures)` da T1 (assinaturas exatas; se a T1 ainda não aterrissou, programe contra elas e rode de novo quando compilar).
- Produces:
  - `pub fn load_startup_atlas_and_packs() -> (AtlasImage, std::collections::HashMap<String, image::DynamicImage>)` — com override `atlas.png` presente: `(override, HashMap::new())`; sem override: descobre packs **uma vez**, compõe o atlas a partir desse mapa e o devolve junto. `load_startup_atlas()` delega (`.0`) sem mudar comportamento.
  - Boot do jogo: usar a variante `_and_packs`; `let gui_buttons = gui_buttons_from_pack(&menu_ctx, &pack_textures);` passado ao `GameMenu::new` (o contexto egui é o mesmo já usado pelo menu — adapte à construção atual do App).
  - Escurecimento da pausa: o fator efetivo de luz (`effective_daylight(daylight, brightness)`) é multiplicado por **0.55** quando a tela aberta é `Paused`, `Inventory` ou `Dead`; Título e Loading ficam sem multiplicador. Onde o cálculo vive hoje (frame), aplique ali.

- [ ] **Step 1:** Implementar `load_startup_atlas_and_packs` + delegação em `load_startup_atlas`.
- [ ] **Step 2:** Fiar os sprites no boot (construção do `GameMenu`).
- [ ] **Step 3:** Multiplicador 0.55 nas três telas listadas, aplicado sobre o brilho efetivo.
- [ ] **Step 4:** `cargo test` + `cargo build` verdes; smoke curto (boot no título sem panic via `VOXEL_WORLDS_DIR` temp, kill limpo, zero órfãos).

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.

Paralelismo: outro agente está em `menu.rs` (T1) com as mesmas assinaturas pinadas. Edite **somente** `src/texture.rs` + `src/main.rs`. Se a compilação falhar por `menu.rs` em estado intermediário, aguarde ~30–60s e rode de novo (até ~10 min); se persistir, reporte com o erro exato em vez de mudar a assinatura.
