### Task 3: Setter do atlas egui + verificação visual + snapshot v0.7.0-pack-gui + README

**Files:**
- Modify (passo 0, pequeno): `src/menu.rs` (`set_atlas`), `src/main.rs` (chamar no reload)
- Create: `versions/v0.7.0-pack-gui/{voxel-skeleton.exe, manifest.json}`
- Modify: `README.md` (jogo)
- Test: suítes dos dois crates + smokes

**Interfaces:**
- Consumes: T1–T2 completos.

- [ ] **Step 0 (fix do review da T2):** adicionar `pub fn set_atlas(&mut self, ctx: &egui::Context, atlas: &crate::texture::AtlasImage)` em `GameMenu` (mesma conversão do `new`: `ColorImage::from_rgba_unmultiplied([w,h], &atlas.rgba)` + `load_texture(..., TextureOptions::NEAREST)`, atribuindo ao campo da textura do atlas) e chamá-lo em `reload_resource_packs` (main.rs) **junto** de `set_gui_buttons`/`set_hud_sprites`, com o atlas recém-composto. Sem outras mudanças de código.
- [ ] **Step 1:** `cargo test` (jogo lib+bin; launcher lib+bin) verdes; `cargo build --release` (jogo). Anotar contagens reais.
- [ ] **Step 2 (snapshot antes do smoke do launcher):** copiar o exe release para `versions/v0.7.0-pack-gui/`; `manifest.json` no mesmo schema (`previous_version: "0.6.0-generation"`; mechanics com HUD por sprites, título centrado fiel, tela Resource Packs com reload em runtime; contagens reais; SHA-256+bytes).
- [ ] **Step 3 (smokes, temp worlds via `VOXEL_WORLDS_DIR`):**
  (a) **Título sem pack:** screenshot (logo/splash, botões Um Jogador/Multijogador, fileira inferior centrada idioma·Opções·Sair·acessibilidade, rodapé de versão 0.7.0-pack-gui) + temp continua vazia (efêmero).
  (b) **Com pack sintético mínimo:** cwd temp com `resourcepacks/smokepack/assets/minecraft/textures/gui/sprites/widget/button*.png` em cores sólidas distintas (normal/hover/disabled) ⇒ screenshot do título com os botões coloridos por estado; remover o pack ⇒ procedurais de volta.
  (c) **HUD em jogo:** mundo temp via `VOXEL_WORLD`: screenshot em jogo (hotbar/crosshair 3D atuais sem pack).
  (d) **Resource Packs:** abrir Opções → Resource Packs… (sintético best-effort): screenshot da lista; desabilitar o pack sintético e Concluir ⇒ conferir que o jogo relogou/recarregou (screenshot pós-reload com botões procedurais de volta, **sem reiniciar**); `options.json` da temp com `disabled_packs` conferido no disco.
  (e) **Launcher:** exe da raiz lista **cinco** versões; Jogar na v0.7 (sintético se viável) abre o título.
  Limpeza total (temp removida, zero processos próprios, `saves/` real intocado).
- [ ] **Step 4:** Atualizar `README.md`: fluxo da tela Resource Packs (onde fica, ordem/ligas-desliga o que faz, `options.json` campos novos), HUD com sprites (grupos e fallback), rodapé de versão; limitações restantes (sem sons de clique, sprites de HUD de armadura/ar/XP fora, `atlas.png` override continua sem GUI sprites).
- [ ] **Step 5:** Reportar evidências completas (resultados, hashes, screenshots descritos, limpeza) — defeito visual ⇒ `DONE_WITH_CONCERNS` preciso, sem correção unilateral além do Step 0.

Builds (obrigatórios):

```powershell
# jogo (workdir raiz do projeto)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test; cargo build --release
# launcher (workdir launcher/): mesmo PATH; CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target
cargo test
```
