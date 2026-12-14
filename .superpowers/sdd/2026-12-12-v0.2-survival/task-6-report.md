# Task 6 — Renderer: brilho do dia, cor do céu, raio configurável e rachaduras

## Resumo
Implementado em `src/render.rs` (único arquivo de código tocado), conforme o brief:

- **Uniform estendido**: `{ view_proj, params: vec4<f32> }` (buffer 64→80 bytes, `min_binding_size` 80). `draw()` escreve 20 floats: matriz transposta (col-major) + `params = [daylight, 0, 0, 0]`. WGSL: só o ramo do atlas multiplica — `textureSample(...) * input.shade * uniforms.params.x`; o ramo sentinela (`uv.x < 0`, linhas/HUD flat) permanece `white × shade`, sem brilho. O binding 0 do layout passou a `VERTEX | FRAGMENT` (necessário: o fragmento agora lê `params.x`; sem isso o wgpu rejeita o pipeline).
- **`set_daylight(f32)`**: clamp 0.0–1.0 (NaN → 1.0, guarda extra), default 1.0.
- **`set_sky_color([f32; 4])`**: default `[0.45, 0.65, 0.95, 1.0]`; usado como clear (cast `f64` p/ `wgpu::Color`) do passe 1.
- **`set_draw_radius(i32)`**: clamp 3–8, default 5 (novo campo `draw_radius`; a antiga constante `DRAW_RADIUS` foi removida e substituída por `DEFAULT_DRAW_RADIUS = 5` no filtro `in_range` de `draw()`).
- **Defaults visualmente idênticos aos atuais**: daylight 1.0 (multiplicador no-op), céu com os mesmos valores, raio 5.
- Assinaturas existentes (`new/resize/set_chunk_mesh/remove_chunk/has_mesh/chunk_keys/draw`) inalteradas — `main.rs` compila sem mudanças; os setters são aditivos para a T7.

## Rachaduras (`set_crack`)
- **Textura procedural 160×16** (`generate_crack_rgba`, upload igual ao do atlas, `Rgba8UnormSrgb`): 8 random-walks radiais de 28 passos a partir do centro do tile, geradas uma única vez por um xorshift64* de seed fixa (direção inicial em bússola por branch, "kinks" ocasionais, reflexão nas bordas 0–15). Todos os estágios compartilham os mesmos walks: o estágio `s` revela o prefixo de `min(28, 3·(s+1))` passos por branch (3, 6, …, 27, 28), ou seja, o traço só cresce. Ao redor do núcleo há halo de 1px (gate determinístico `hash % 3 != 0`) e "chips" esparsos (`hash % 100 < 2s`); o hash por pixel (multiply-avalanche, mesmo formato do gerador do atlas) varia a cor escura (núcleo ~RGB 16–35/12–27/10–21). Alpha sobe com o estágio: núcleo `130 + 14s` (cap 255), halo `55 + 12s`, chips `35 + 6s`. Fora do núcleo/halo/chips: transparente total.
- **Pipeline dedicado** (`pipeline-crack`): mesmo `blend_alpha` do transparente, depth-write off, `depth_compare = LessEqual`, cull `None` (via `make_pipeline`, que já usa `cull_mode: None`; o `depth_state` interno virou parametrizado por compare). **Segundo bind group** reutilizando o mesmo layout, uniform e sampler, trocando apenas a textura (binding 1 = textura de rachadura).
- **Geometria**: cubo do bloco expandido por 0.002 em cada eixo, 6 faces com a mesma ordem de cantos do mesher, 36 vértices em triangle-soup, `shade = 1.0`, UV = sub-retângulo do estágio com inset de meio texel (mesmas fórmulas de `atlas_uv`: `u0=(s·16+0.5)/160`, `u1=((s+1)·16−0.5)/160`, `v0=0.5/16`, `v1=15.5/16`).
- **Buffer persistente**: criado em `new` com capacidade para 36 vértices (`VERTEX | COPY_DST`). `set_crack(Option<([i32;3], u8)>)` normaliza o estágio (`min(9)`), retorna cedo se o valor (normalizado) não mudou, e só então regenera/escreve o buffer via `queue.write_buffer` (o `Renderer` guarda um clone do `Queue` da construção, pois a assinatura de `set_crack` não recebe queue). `None` apenas limpa o estado.
- **Desenho**: no passe 1, depois dos transparentes e antes das linhas de seleção, quando `Some`; após desenhar, restaura o bind group do mundo para as linhas.

## Evidência de build/testes
Ambiente do brief (`PATH` com cargo+mingw, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`), workdir = crate do jogo:

- `cargo build` → **EXIT=0** (`Finished dev profile`). (Primeira tentativa falhou só no tipo `f64` de `wgpu::Color` no clear do céu; corrigido com casts e rebuild verde.)
- `cargo test --lib` → **EXIT=0, 129 passed; 0 failed**.

Avisos atuais (esperados, não são erros): dead-code dos novos setters/campo `queue`/helpers de rachadura em `render.rs` — `main.rs` só passa a chamá-los na T7, por design do brief; e 2 avisos em `player.rs` do agente paralelo (T5), não tocados aqui. Durante os builds houve `Blocking waiting for file lock` (builds simultâneos do agente T5); reruns concluíram normalmente.

## Arquivos alterados
- `src/render.rs` (único arquivo de código)
- Este relatório (`.superpowers/sdd/2026-12-12-v0.2-survival/task-6-report.md`)

## Preocupações / observações
- **Sem smoke visual nesta tarefa** (build headless apenas): aparência das rachaduras, depth em ângulos rasantes e o gradiente de estágios só serão validados na integração/smoke T7/T10.
- Como o shader é compartilhado, o ramo atlas multiplica **também** a textura de rachadura e os ícones do HUD (que amostram o atlas) pelo daylight; só o ramo sentinela escapa, conforme o brief. Se a T7 quiser HUD/rachadura sempre acesos, precisará de branch/pipeline separado.
- `set_crack` escreve pelo `Queue` clonado na construção; `draw()` segue usando o `queue` passado por parâmetro (assinatura inalterada). O `main` atual passa o mesmo queue nos dois lugares.
- `set_sky_color` não faz clamp nos componentes (o brief não pede); valores fora de 0–1 são repassados ao clear como f64.
