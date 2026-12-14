### Task 4: Fiação dos modelos no boot/reload (main.rs) + ícone da bancada

**Files:** Modify `src/main.rs` (fiação), `src/inventory.rs` (1 linha: ícone da bancada). A T1 da v0.9 já passou `ContainerSprites::default()` no `GameMenu::new` — a fiação real dos sprites de container entra aqui junto (mesmos pontos de boot/reload), pra não reabrir o boot outra vez.

**Produces:**
- Boot: depois do carregamento de texturas filtrado (mesmo padrão dos HUD sprites da v0.7): `load_pack_models(&packs_filtrados)` → `(models, blockstates)`; para cada variante de `Block`, `resolve_block_model(blockstates.get(chave), &models)` onde a chave é o nome canônico sem namespace (ex.: `grass_block`; derive de `Block::canonical_name()` removendo `minecraft:` quando presente — confira o helper existente). Resultado `Some` entra num `HashMap<Block, ResolvedModel>` guardado no App (inclui water `Some([])` — o mesher já trata vazio como fallback).
- Todos os pontos de meshing usam `build_chunk_mesh_with_models(&world, cx, cz, &models_map)` (hoje são 2 call sites de `build_chunk_mesh` em main.rs — streaming e loading/edição; confira se há outros em render.rs e não mexa neles se forem HUD/crack).
- Reload (`ResourcePacksChanged`): reconstruir o mapa de modelos com os packs já filtrados/ordenados do reload **e** os sprites de container via `container_sprites_from_pack(ctx, &textures)` + `menu.set_container_sprites(...)` (mesmo padrão de `set_atlas`/`set_hud_sprites`); depois, remalhar todos os chunks já com malha em memória (reconstruir as MeshData dos coords carregados com o novo mapa) — sem restart.
- `inventory.rs`: `Item::icon_tile` da Bancada troca `Face::North` → `Face::West` (frente tile 18). Ajuste testes que pinavam o tile antigo, se houver.

- [ ] **Step 1:** fiar boot + reload + call sites + ícone.
- [ ] **Step 2:** `cargo test` (os dois crates não — só o jogo) + `cargo build` verdes.
- [ ] **Step 3:** smoke curto: boot até o título sem panic (temp dir), e screenshot em jogo se viável sem input sintético forçado (diga honestamente o que rodou).

Build: `$env:PATH = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\mingw64\\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\\Users\\atale\\voxel-target"`.

Paralelismo: o reviewer da T1 da v0.9 lê `menu.rs` em paralelo (read-only) — você edita só `main.rs` + a linha do `inventory.rs`. Não toque em menu.rs/model.rs/mesher.rs/texture.rs/world.rs/block.rs/resourcepack.rs.
