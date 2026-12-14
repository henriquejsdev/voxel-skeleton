### Task 6: Modelo do jogador a partir da skin no inventário (resourcepack.rs keys, main.rs carga, menu.rs doll)

**Files:** Modify `src/resourcepack.rs` (needed keys — só a lista), `src/main.rs` (carga da skin no boot/reload), `src/menu.rs` (doll texturizado). **Despacho depois da T7 fechar** (mesmo menu.rs).
**Fonte dos números:** `.superpowers/sdd/2026-12-13-v0.10-engine-models/entity-models-report.md` §5 (layout 64×64 do player wide/slim, face rects e mirror por caixa) — leia antes de codar.

**Produces:**
- Loader: needed keys ganha `entity/player/steve.png`; se a pesquisa indicar caminho/alex no pack, inclua `entity/player/alex.png` também (registre no relatório qual caminho usou).
- Carga (main.rs, padrão dos container sprites): textura do mapa de packs → fallback arquivo `skin.png` nas raízes de descoberta (mesma ordem do "Abrir pasta": dir do exe primeiro, depois cwd — reuse o helper/lógica existente se houver) → `None`. Upload NEAREST 64×64 (ou 128×128 HD: normalize UV pelo tamanho real da imagem, regiões proporcionais) via `GameMenu::set_skin(Option<egui::TextureHandle>)` no boot e no reload.
- Doll do inventário: partes cabeça/torso/braços/pernas nas proporções vanilla da pesquisa (pivôs das tabelas), desenhadas como polígonos texturizados por região da skin via `epaint::Mesh` com UV na textura da skin — frente + lateral direita (sombreada ×0.8) + topo da cabeça inclinado, aproximação 3/4 documentada no código. Wide (4px) padrão; slim só se a imagem tiver região de braço 3px detectável pela regra documentada — senão wide sempre (registre a decisão). Sem skin (`None`) → doll pintado atual intacto.

- [ ] **Step 1: Teste puro que falha** — tabela região→UV das partes (cabeça frente/topo/lateral, torso frente, braço/perna frente) bate nos rects da pesquisa §5.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test` + `cargo build` verdes.

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

**Despacho adiado de propósito**: `menu.rs` está com a T7 (ícones 3D). Despachar só após o review dela.
