### Task 5: Verificação final + snapshot v0.5.0-crafting + README

**Files:**
- Modify: `src/resourcepack.rs` (só os 2 asserts de dimensão do atlas nos testes: `(256, 16)` → `(256, 32)`), `README.md` (jogo)
- Create: `versions/v0.5.0-crafting/{voxel-skeleton.exe, manifest.json}`
- Test: suítes dos dois crates + smokes

**Interfaces:**
- Consumes: T1–T4 completos.

- [ ] **Step 0 (pré-requisito):** corrigir os 2 asserts stale em `resourcepack.rs` que ainda esperam atlas 256×16 (a T2 expandiu p/ 256×32) — só as expectativas de dimensão nos testes de compose; nenhum comportamento muda.
- [ ] **Step 1:** `cargo test` (jogo lib+bin; launcher lib+bin) **100% verdes** (incl. os 2 asserts corrigidos); `cargo build --release` (jogo) verde. Anotar contagens reais.
- [ ] **Step 2 (smokes, temp worlds via `VOXEL_WORLDS_DIR`, screenshots):**
  (a) título sem persistir nada (temp continua vazia);
  (b) mundo temp novo via criação pela tela **ou** `VOXEL_WORLD` direto: em jogo com HUD mostrando o kit inicial (tábuas no slot 1);
  (c) inventário (E sintético best-effort): grade com 2×2 visível; se cliques sintéticos funcionarem, craftar gravetos (2 tábuas verticais no 2×2 ⇒ resultado Graveto) e screenshot — senão, reporte honestamente (matcher coberto por unit tests);
  (d) persistência: matar o processo após autosave, conferir `meta.json` da temp (inventário com item não-bloco se o craft ocorreu; kit se não), reabrir sem panic.
  Quebra/colocar/comer por input sintético de gameplay **não** são alegados além do que executar de fato.
- [ ] **Step 3:** Snapshot: copiar exe release p/ `versions/v0.5.0-crafting/`; `manifest.json` no mesmo schema (`previous_version: "0.4.0-classic-ui"`; mechanics com crafting 2×2/3×3, receitas da fatia, ferramentas/durabilidade/drops, maçã/comer, bancada; contagens reais do Step 1; SHA-256+bytes).
- [ ] **Step 4:** Atualizar `README.md`: seção de crafting (receitas da fatia em tabela curta, grade 2×2/3×3, cursor de pilha), ferramentas (velocidade/colheita/durabilidade, drops por bloco incl. regra da picareta e maçã 0,5%), comer maçã, kit inicial; limitações restantes (sem fornalha/fundição/lingotes, sem livro de receitas, sem shift-craft, vidro não dropa, morte mantém inventário). Corrigir contagens de teste citadas.
- [ ] **Step 5:** Limpeza total (temp removida, zero processos, `saves/` real intocado) e relatório com evidências.

Builds (obrigatórios):

```powershell
# jogo (workdir raiz)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test; cargo build --release
# launcher (workdir launcher/): mesmo PATH; CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target
cargo test
```

Escopo fechado: além dos 2 asserts do Step 0, nenhum código-fonte muda. Defeito achado em smoke ⇒ `DONE_WITH_CONCERNS` preciso.
