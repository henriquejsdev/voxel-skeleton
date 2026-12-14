### Task 2: AO por vértice (mesher.rs)

**Files:** Modify `src/mesher.rs` only. Test no mesmo.
**Contexto:** o `Vertex.shade` hoje é um escalar por face (tabela de direção). O vanilla aplica ambient occlusion por vértice: cada canto da face escurece conforme os blocos vizinhos na direção da face — é O visual de "sombra" do Minecraft. Plano: `docs/superpowers/plans/2026-12-13-v0.10-engine-models.md` Task 2.

**Produces:**
- Pra cada vértice emitido de um bloco **opaco**, shade final = `face_shade(direção) × ao(vértice)`, onde `ao` ∈ {0.45, 0.65, 0.8, 1.0} pelos 3 vizinhos do canto dentro do plano da face (lateral A, lateral B, diagonal AB — regra vanilla: os 3 sólidos → nível 0 = ×0.45; 2 (A+B ou AB+um lado) → 1 = ×0.65; 1 → 2 = ×0.8; 0 → 3 = ×1.0 — documente a tabela que usar no código).
- Flip da diagonal do quad: se `ao(v0)+ao(v2) > ao(v1)+ao(v3)` mantém a diagonal atual, senão inverte a ordem dos triângulos pra interpolar pelo par mais escuro consistente (regra padrão de AO de voxel).
- Blocos não-opacos (água, vidro) e faces em malha transparente: AO = 1.0 (sem mudança). Emissão existente (culling, cullface, contagens) intacta — só mudam valores de shade e a ordem de triângulos onde o flip manda.
- Elementos de modelo (mesher por elementos da 0.8): AO aplicado por elemento da mesma forma quando o bloco é opaco; elementos do mesmo bloco não se sombreiam entre si (vizinhos só de outros blocos, como hoje no culling).

- [ ] **Step 1: Testes que falham** — mundo sintético: (a) bloco isolado → todos os shades == tabela por direção atual (compat); (b) quina: dois blocos adjacentes formando canto → o vértice encostado nos dois tem shade menor que os demais da mesma face, com os valores exatos da sua tabela; (c) túnel 1×1 (bloco com vizinhos nos 3 lados do canto) → shade mínimo ×0.45 documentado; (d) contagem de vértices inalterada nos testes legacy.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test --lib mesher` verde (suíte mesher atual intacta exceto asserts de shade que você atualizar com justificativa no relatório).

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

Paralelismo: T3 (luz) está em `world.rs` agora; pesquisa de entidades é read-only. Você edita **somente** `mesher.rs`. Se precisar de `world.get_block` com coordenadas fora do chunk (já existe via World), use a API atual sem alterá-la.
