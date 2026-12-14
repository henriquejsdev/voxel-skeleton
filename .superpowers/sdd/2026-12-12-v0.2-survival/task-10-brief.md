### Task 10: Verificação final + snapshot v0.2.0-survival + READMEs

**Files:**
- Create: `versions/v0.2.0-survival/voxel-skeleton.exe` + `versions/v0.2.0-survival/manifest.json`
- Modify: `README.md` (jogo), `launcher/README.md`, `launcher.exe` (raiz — reempacotar da build release nova do launcher)
- Test: suítes do jogo e do launcher + smokes por execução

**Interfaces:**
- Consumes: T1–T9 completos.
- Produces: snapshot v0.2 congelado, launcher da raiz atualizado, docs fiéis.

- [ ] **Step 1:** `cargo test` (jogo lib+bin; launcher lib+bin) verdes; `cargo build --release` dos dois. Anotar as contagens reais.
- [ ] **Step 2 (smokes):**
  (a) **Título do jogo:** com `VOXEL_WORLDS_DIR` em pasta temp, screenshot da tela de título (mundo default ao fundo, lista/opções visíveis).
  (b) **Novo mundo + persistência:** com a mesma temp + `VOXEL_WORLD=smoke-world`: abre em jogo (screenshot com HUD de corações/fome), aguarda > 5 s (autosave), registra `time_of_day` do `meta.json`, mata o processo (hard kill), confere `meta.json` + arquivos em `chunks/`; reabre o mesmo mundo, screenshot sem panic, confere que o `time_of_day` continuou de onde parou (±tol.) e seed idêntica.
  (c) **Launcher:** reempacotar ANTES: copiar o exe release do launcher (target `voxel-launcher-target/release/voxel-launcher.exe`) para `voxel-skeleton/launcher.exe` (sobrescreve o da v1). Lançar o da raiz: screenshot da página Versões (v0.1.0 + v0.2.0 quando o snapshot existir — ordem: fazer o Step 3 antes deste smoke se for preciso listar as duas). Tentar cliques sintéticos (mouse Win32, como nos smokes da T8): ir à página Configurações, trocar idioma p/ EN e **Salvar** ⇒ conferir `launcher-settings.json` na raiz com `"lang": "en"`; religar PT e salvar de novo (ou remover o arquivo no cleanup); se os cliques falharem, reporte honestamente e verifique persistência por inspeção do arquivo gerado via teste existente.
  (d) **Jogar pelo launcher:** com o launcher da raiz, clicar Jogar (sintético se viável; senão, mecanismo direto documentado como nos smokes anteriores) ⇒ jogo abre no **título** (não direto no mundo), screenshot; fechar jogo e launcher, zero processos.
  (e) **Limpeza total:** remover a pasta temp de mundos e qualquer `launcher-settings.json` de teste na raiz (se não existia antes); `saves/` real do projeto intocado; zero processos launcher/jogo restantes.
  Quebrar/colocar/sprint por input sintético não são viáveis — não alegue esses passes; a evidência deles é unit tests + inspeção (diga isso).
- [ ] **Step 3:** Criar `versions/v0.2.0-survival/` com o exe release do jogo; `manifest.json` no formato da v0.1 (mesmos campos; `previous_version: "0.1.0-skeleton"`; `mechanics`: save/autosave, sobrevivência, sprint+FOV, quebra segurando com rachaduras, inventário, menusegui título/pausa/opções/morte, dia/noite; `tests` com contagens reais do Step 1; SHA-256+bytes do exe; limitações atualizadas).
- [ ] **Step 4:** Atualizar `README.md` do jogo: controles novos (Ctrl/double-W sprint, E inventário, Esc pausa, F voo), loop de sobrevivência, onde ficam os saves e o formato, limitações (sem crafting/ferramentas/comida/mobs/entidades de item; morte mantém inventário; tempo de quebra à mão simplificado; RAM do launcher ainda sem enforcement), contagens de teste reais; atualizar `launcher/README.md` (Configurações do launcher no lugar de Mundos/Opções; envs scrubadas; `VOXEL_MEMORY_MB`). Corrigir de quebra a contagem velha "70+1" se ela ainda estiver no README do jogo.
- [ ] **Step 5:** Reportar evidências completas e limpeza (zero processos, zero pastas de teste, hashes do `launcher.exe` e do exe do snapshot).

Build (obrigatório, snippets dos dois crates conforme o README de cada um):

```powershell
# jogo
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test; cargo build --release
# launcher (workdir launcher/): mesmo PATH, CARGO_TARGET_DIR=C:\Users\atale\voxel-launcher-target
cargo test; cargo build --release
```

Escopo fechado: nenhum código-fonte muda nesta tarefa. Defeito achado em smoke ⇒ `DONE_WITH_CONCERNS` com o defeito preciso (a fix wave vem do review final), nunca correção unilateral.
