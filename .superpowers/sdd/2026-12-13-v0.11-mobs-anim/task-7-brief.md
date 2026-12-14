### Task 7: PlayerSlim no jogo (entity.rs, menu.rs doll, main.rs resolução)

**Files:** Modify `src/entity.rs`, `src/menu.rs`, `src/main.rs`.
**Fonte:** `.superpowers/sdd/2026-12-13-v0.10-engine-models/entity-models-report.md` §5 (player slim: braços 3px, pivôs/offsets/UVs slim) — leia a seção slim antes de codar. Convenção do launcher (T6 fechada): grava `skin.png` + `skin-model.txt` (`wide`/`slim`) em `<perfil>/resourcepacks/`; cwd do jogo lançado = perfil.

**Produces:**
- `entity.rs`: `model_for_player(slim: bool) -> EntityModel` (ou `PlayerSlim` dedicado — sua escolha, documente): wide = modelo atual da T11; slim = braços 3px (offset/size/pivôs da pesquisa §5, UVs das regiões slim, pernas/cabeça/torso idênticos ao wide exceto o que a tabela disser).
- Resolução da skin vira `(image, slim: bool)`: slim=true quando (a) a fonte foi chave slim/alex do pack, ou (b) o `skin-model.txt` ao lado do `skin.png` encontrado diz `slim`; wide nos demais casos (pack steve/flattened, arquivo sem flag, procedural). A detecção vale nos dois caminhos de carga (pack map e arquivo) — refatore `resolve_player_skin_image`/equivalente atual pra devolver o par, mantendo a prioridade da T6 (wide steve → flattened steve → wide alex → flattened alex → slim steve → slim alex? — confira a ordem atual das keys e NÃO a mude; só anote qual chave venceu).
- Consumers: doll do inventário (menu.rs) usa a geometria slim quando `slim` (braços 3px nas regiões slim), senão wide atual; modelo F5 no mundo (via cache de entidades/boot-reload em main.rs+entity.rs) idem — o kind/layer de jogador slim sobe pro cache de entidades como variante do PlayerWide (decida: `EntityKind::PlayerSlim` ou parâmetro no upload — documente).
- Sem skin: comportamento atual intocado (fallback pintado/procedural wide).

- [ ] **Step 1: Testes que falham** — tabela slim: braço mede 3px no eixo certo (≠4 do wide) com pivô/UV da §5; resolução: mapa sintético com só alex ⇒ slim=true; `skin-model.txt` slim ao lado de `skin.png` (temp dir) ⇒ slim=true; steve do pack ⇒ wide.
- [ ] **Step 2:** Confirmar FAIL. **Step 3:** Implementar. **Step 4:** `cargo test` jogo verde + build.

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

Paralelismo: pesquisa de animação é read-only; re-review do launcher é no crate dele. Você edita só os três arquivos acima. Não toque em world.rs/mesher.rs/render.rs (só consume a API de cache existente)/player.rs/texture.rs/block.rs/model.rs/resourcepack.rs (keys já incluem slim/alex)/lib.rs.
