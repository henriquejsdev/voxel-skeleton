### Task 3: Verificação visual + snapshot v0.4.0-classic-ui + README

**Files:**
- Create: `versions/v0.4.0-classic-ui/{voxel-skeleton.exe, manifest.json}`
- Modify: `README.md` (jogo)
- Test: suítes dos dois crates + smokes por screenshot

**Interfaces:**
- Consumes: T1–T2 completos (botões vanilla/sprites opcionais + fiação/escurecimento).

- [ ] **Step 1:** `cargo test` (jogo lib+bin; launcher lib) verdes; `cargo build --release` do jogo. Anotar contagens reais.
- [ ] **Step 2 (snapshot primeiro, p/ o smoke do launcher listar as 4):** copiar o exe release para `versions/v0.4.0-classic-ui/`; `manifest.json` no mesmo schema (`previous_version: "0.3.0-menus"`; mechanics com título clássico, pausa fiel, botões vanilla procedurais, sprites de GUI opcionais de pack local, escurecimento da pausa; contagens reais; SHA-256+bytes).
- [ ] **Step 3 (smokes com screenshots, tudo em temp):**
  (a) **Título sem pack:** lançar o exe do snapshot com `VOXEL_WORLDS_DIR` em temp ⇒ screenshot conferindo logo/splash/botões/rodapés fiéis às referências e **sem HUD vazando** atrás.
  (b) **Pausa:** entrar num mundo temp (via `VOXEL_WORLD` + temp), abrir a pausa com Esc sintético (best-effort Win32, como nos smokes da T8) ⇒ screenshot das fileiras na ordem da referência com o mundo escurecido atrás; se o Esc sintético não funcionar, reporte honestamente e verifique por inspeção.
  (c) **Pack sintético de sprites:** cwd temp com `resourcepacks/smokepack/assets/minecraft/textures/gui/sprites/widget/button.png` (vermelho sólido), `button_highlighted.png` (verde), `button_disabled.png` (azul) 200×20 ⇒ lançar com esse cwd: screenshot do título com Um Jogador vermelho e Multijogador azul (estados normais visíveis); remover o pack e conferir que os botões voltam ao procedural (screenshot ou diff honesto). Registrar o que observou sobre esticamento nos botões estreitos (idioma/acessibilidade).
  (d) **Launcher:** lançar o `launcher.exe` da raiz ⇒ screenshot listando as **quatro** versões; Jogar na v0.4 (sintético se viável) ⇒ título do jogo.
  (e) Limpeza: temp removida, zero processos, `saves/` real intocado.
- [ ] **Step 4:** Atualizar `README.md`: fluxo de telas clássicas (título com Um Jogador/Multijogador desabilitado/Opções/Sair, pausa completa), seção **packs locais** com o passo-a-passo p/ usar um pacote baixado pelo próprio usuário (extrair → pasta com `assets/` dentro de `resourcepacks/<pack>/` ao lado do exe ou no cwd/perfil → o que o motor usa: texturas de bloco e sprites de botão; deixar claro que nenhum asset oficial acompanha o snapshot), limitações restantes (sem sons, Multijogador/LAN/mods desabilitados por etapa futura, sprites esticados sem 9-slice).
- [ ] **Step 5:** Reportar evidências completas (resultados, hashes, screenshots descritos, limpeza) e qualquer defeito visual achado como `DONE_WITH_CONCERNS` preciso (sem corrigir por conta própria).

Builds:

```powershell
# jogo
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test; cargo build --release
# launcher (workdir launcher/): mesmo PATH; CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target
cargo test
```

Escopo fechado: nenhum código-fonte muda (só docs + artefatos). Smoke de gameplay clicável além das telas não é alegado.
