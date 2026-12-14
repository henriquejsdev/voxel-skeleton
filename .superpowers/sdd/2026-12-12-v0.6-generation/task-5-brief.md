### Task 5: Verificação final + snapshot v0.6.0-generation + README

**Files:**
- Create: `versions/v0.6.0-generation/{voxel-skeleton.exe, manifest.json}`
- Modify: `README.md` (jogo)
- Test: suítes dos dois crates + smokes

**Interfaces:**
- Consumes: T1–T4 completos.

- [ ] **Step 1:** `cargo test` (jogo lib+bin; launcher lib+bin) verdes; `cargo build --release` (jogo). Anotar contagens reais.
- [ ] **Step 2 (snapshot antes do smoke do launcher):** copiar o exe release para `versions/v0.6.0-generation/`; `manifest.json` no mesmo schema (`previous_version: "0.5.0-crafting"`; mechanics com biomas (6 + oceano), superfície por bioma, minérios (8 tipos, bandas remapeadas), deepslate ≤11, árvores por bioma + cactos, drops de minério; contagens reais do Step 1; SHA-256+bytes).
- [ ] **Step 3 (smokes, temp worlds via `VOXEL_WORLDS_DIR`):**
  (a) **Título:** screenshot clássico sem HUD vazando; temp continua vazia após ~7s (efêmero).
  (b) **Mundo novo em jogo:** via `VOXEL_WORLD` direto num mundo temp novo (ou criação sintética se viável): screenshot do terreno gerado com a receita nova (descreva o que aparece — se o spawn cair em plains, diga isso; não force alegar deserto/neve que não apareceram; as receitas por bioma estão cobertas pelos testes unitários da T3).
  (c) **Persistência:** esperar autosave (>5s), kill, conferir `meta.json` na temp, reabrir sem panic.
  (d) **Launcher:** lançar o `launcher.exe` da raiz ⇒ screenshot listando **cinco** versões com a v0.6 selecionável; Jogar na v0.6 (sintético se viável) ⇒ título do jogo.
  (e) Limpeza: temp removida, zero processos próprios (um launcher do usuário pré-existente, se houver, não tocar), `saves/` real intocado.
  Quebra/colocar/craft por input sintético além do necessário p/ (b) **não** são alegados — evidência é unit tests + inspeção.
- [ ] **Step 4:** Atualizar `README.md`: seção de geração (biomas/tabela de superfície resumida, minérios e drops com a regra da picareta, árvores por bioma, cactos), controles se algo mudou (não deve), limitações restantes (sem cavernas/estruturas/fornalha/lingotes, drops fixos de cobre/lápis/redstone, remapeamento de Y, cacto sem dano), contagens de teste reais.
- [ ] **Step 5:** Reportar evidências completas (resultados, hashes, screenshots descritos, limpeza) e qualquer defeito achado como `DONE_WITH_CONCERNS` preciso — sem correção unilateral.

Builds (obrigatórios):

```powershell
# jogo (workdir raiz do projeto)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test; cargo build --release
# launcher (workdir launcher/): mesmo PATH; CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target
cargo test
```

Escopo fechado: nenhum código-fonte muda (só docs + artefatos do snapshot).
