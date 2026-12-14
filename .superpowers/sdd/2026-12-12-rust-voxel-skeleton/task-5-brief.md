### Task 5: Raycast voxel (DDA)

**Files:**
- Create: `src/raycast.rs`
- Modify: `src/lib.rs` (acrescentar apenas `pub mod raycast;` — edição pontual, reler o arquivo antes)
- Test: `#[cfg(test)]` em `src/raycast.rs`

**Interfaces:**
- Consumes: `World/Block` (T1/T2).
- Produces:
  - `pub struct RayHit { pub block: [i32; 3], pub normal: [i32; 3], pub dist: f32 }`.
  - `raycast(world: &World, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<RayHit>`
    — Amanatides & Woo; ignora `Air` e `Water` (alvo = bloco nem Air nem Water);
    `dir` normalizado pelo chamador; `dir` zero ⇒ `None`.
    A célula inicial (onde `origin` está) é testada primeiro, com
    `normal == [0,0,0]` e `dist == 0` se for atingível; ao cruzar uma fronteira,
    `normal` é o oposto do passo no eixo cruzado e `dist` é o parâmetro t da travessia.

- [ ] **Step 1: Testes que falham** — mundo sintético (helper: `ensure_chunk` +
  varrer com `set_block(.., Air)`, depois colocar alvos): origem a 2.5 do bloco-alvo
  em +X acerta `block` e `normal == [-1,0,0]`; raio para o céu sem blocos ⇒ `None`;
  alvo além de `max_dist` ⇒ `None`; tiro diagonal acerta a face esperada; água no
  caminho não bloqueia (atinge o bloco atrás da água).
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib raycast`).
- [ ] **Step 3: Implementar `raycast.rs`.**
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** — SUBSTITUÍDO por ruling do ledger (sem git): implementar,
  testar, reportar.

Ambiente de build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo test --lib raycast
```

Contrato: `RayHit` é o que a T7 usa p/ seleção (highlight = `block`) e colocação
(`block + normal`). Convenção de coordenadas/signos igual à T1/T2/T4.
