### Fix: HUD 3D não deve desenhar atrás de telas de menu

** achado (review da T4, Important):** `src/main.rs` monta `HudData` incondicionalmente e o `Renderer::draw` desenha hotbar+crosshair (passe HUD) mesmo com `Screen` aberta — visível em todos os screenshots de menu. O HUD egui (corações/fome) já é gated; o 3D não.

**Files:**
- Modify: `src/render.rs` (gate do passe HUD), `src/main.rs` (passa a visibilidade), `versions/v0.3.0-menus/manifest.json` (hash/bytes novos; remover a limitação do HUD das `known_limitations`), `README.md` (remover a linha da limitação do HUD, se existir)
- Artefato: recópia do exe release do jogo p/ `versions/v0.3.0-menus/voxel-skeleton.exe`

**Comportamento:**
- `Renderer::draw` ganha um parâmetro `show_hud: bool` (assinatura interna, único chamador é o main): quando `false`, o passe HUD (crosshair + hotbar) não é desenhado; o passe egui (menu/HUD de corações) continua como está.
- `main.rs` passa `show_hud = screen().is_none()` (inclui Loading ⇒ sem HUD atrás do fundo de terra).
- Highlight (caixa de seleção) continua só em jogo como hoje; conferir que com tela aberta ele já é `None` (se não for, gate junto).

**Verificação:**
1. `cargo test` (jogo) verde; `cargo build --release` verde.
2. Recopiar o exe release pro snapshot; regenerar `manifest.json` (SHA-256/bytes novos; remover o item da limitação do HUD; contagens de teste inalteradas se nenhum teste novo).
3. Smokes com screenshot (temp worlds): título clássico **sem** faixa de hotbar/crosshair atrás; Opções sem crosshair atravessando o painel; em jogo (VOXEL_WORLD direto) HUD normal visível.
4. README raiz: remover/ajustar a linha da limitação do HUD.

Build: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`.
