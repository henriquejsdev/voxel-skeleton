### Task 1: Registro de blocos

**Files:**
- Create: `src/lib.rs` (exporta módulos), `src/block.rs`
- Test: `#[cfg(test)]` em `src/block.rs`

**Interfaces:**
- Consumes: nada (só o scaffold da Task 0).
- Produces (tudo `pub` — outros módulos consomem exatamente estas assinaturas):
  - `pub enum Face { Top, Bottom, North, South, East, West }` com `normal(self) -> [i32; 3]`.
    Valores fixos (convenção de mundo compartilhada com mesher/raycast):
    Top `[0,1,0]`, Bottom `[0,-1,0]`, North `[0,0,-1]`, South `[0,0,1]`, East `[1,0,0]`, West `[-1,0,0]`
    (x=leste, y=cima, z=sul).
  - `pub enum Block { Air, Grass, Dirt, Stone, Planks, Log, Leaves, Sand, Glass, Water, Bedrock, Cobblestone }` (ordem fixa = ids 0..=11).
  - `Block::from_id(id: u8) -> Block` (id desconhecido → `Air`), `id(self) -> u8`, `name(self) -> &'static str`.
  - `canonical_name(self) -> &'static str` — nome namespaced no padrão do jogo, para o futuro slice de protocolo e para casar com os arquivos de resource pack: `minecraft:air`, `minecraft:grass_block`, `minecraft:dirt`, `minecraft:stone`, `minecraft:oak_planks`, `minecraft:oak_log`, `minecraft:oak_leaves`, `minecraft:sand`, `minecraft:glass`, `minecraft:water`, `minecraft:bedrock`, `minecraft:cobblestone`.
  - `is_opaque(self) -> bool` (tudo sólido exceto `Air`, `Glass`, `Water`), `is_solid(self) -> bool` (opaque + `Glass` + `Leaves`; `Water`/`Air` false), `is_transparent(self) -> bool` (`Glass`, `Water`, `Air`).
  - `tile(self, face: Face) -> u16` — tiles do atlas: grama topo 0 / lado 1 / base 2 (terra), terra 2, pedra 3, tábua 4, tronco lado 5 / topo 6, folhas 7, areia 8, vidro 9, água 10, bedrock 11, pedregulho 12.
  - `pub const HOTBAR: [Block; 9] = [Grass, Dirt, Stone, Cobblestone, Planks, Log, Leaves, Glass, Sand]`.

- [ ] **Step 1: Teste que falha** — ids roundtrip (`from_id(b.id()) == b` para todos), opaco/sólido da água e do vidro, tile de grama por face, `Grass.canonical_name() == "minecraft:grass_block"` e `Log.canonical_name() == "minecraft:oak_log"`.
- [ ] **Step 2: Rodar e confirmar FAIL** (`cargo test --lib block`).
- [ ] **Step 3: Implementar `block.rs` e declará-lo em `lib.rs`.**
- [ ] **Step 4: Rodar e confirmar PASS.**
- [ ] **Step 5: Commit** — SUBSTITUÍDO por ruling do ledger (sem git nesta máquina): apenas implementar, testar e reportar.

Ambiente de build (obrigatório em todo comando cargo nesta máquina — toolchain
windows-gnu + MinGW portátil, target ASCII por causa do caminho OneDrive acentuado):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo test --lib block
```

Contrato de integração (vale para todas as tarefas): as assinaturas acima são a
fronteira deste módulo. Se algo parecer errado ou insuficiente, NÃO invente uma
variação silenciosa — reporte `NEEDS_CONTEXT` ao controlador. Tipos, nomes,
valores de tile/id e a convenção x/y/z têm de ser idênticos ao plano, porque
mesher (T4), texturas/packs (T3), raycast (T5) e física (T6) consomem isto.
