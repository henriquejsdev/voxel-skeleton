### Task 1: Save de mundo (save.rs + API de bytes/dirty no World)

**Files:**
- Create: `src/save.rs`
- Modify: `src/world.rs` (dirty tracking + API de bytes), `src/lib.rs` (`pub mod save;` — edição pontual de 1 linha, reler antes), `Cargo.toml` (adicionar `serde = { version = "1", features = ["derive"] }`)
- Test: `#[cfg(test)]` em `save.rs` e `world.rs`

**Interfaces:**
- Produces em `world.rs`:
  - campo privado `dirty: HashSet<(i32, i32)>`; `set_block` marca o chunk da posição dirty; chunks gerados nascem limpos.
  - `pub fn loaded_chunk_positions(&self) -> Vec<(i32, i32)>`
  - `pub fn dirty_chunks(&self) -> Vec<(i32, i32)>` (ordenado)
  - `pub fn chunk_bytes(&self, cx: i32, cz: i32) -> Option<Vec<u8>>` (cópia dos dados crus)
  - `pub fn put_chunk_bytes(&mut self, cx: i32, cz: i32, data: Vec<u8>) -> bool` (se `data.len() == CHUNK_VOLUME` insere **limpo** e retorna true; senão false sem tocar)
  - `pub fn mark_clean(&mut self, cx: i32, cz: i32)`
- Produces em `save.rs` (tudo `pub`):
  - `SAVE_FORMAT_VERSION: u32 = 1`
  - `SavedStack { block: String, count: u8 }`, `SavedPlayer { pos: [f32;3], yaw: f32, pitch: f32, health: f32, food: i32, saturation: f32, exhaustion: f32, inventory: Vec<Option<SavedStack>> }`, `WorldMeta { version: u32, name: String, seed: u64, spawn: [f32;3], time_of_day: u32, player: SavedPlayer }` (serde derive)
  - `worlds_root() -> PathBuf` (env `VOXEL_WORLDS_DIR`, senão `<cwd>/saves`, fallback dir do exe + `saves`)
  - `valid_world_name(&str) -> bool` (slug 1–32: `[A-Za-z0-9][A-Za-z0-9_-]*`)
  - `world_dir(root, name) -> Option<PathBuf>`, `ensure_world_dir(root, name) -> io::Result<PathBuf>` (cria `<nome>/chunks`)
  - `save_dirty_chunks(world: &mut World, dir: &Path) -> io::Result<usize>` (escreve cada dirty em `chunks/<cx>_<cz>.bin`, marca limpo, retorna a quantidade)
  - `save_meta(dir, &WorldMeta) -> io::Result<()>`; `load_meta(dir) -> Option<WorldMeta>` (falha/corrompido ⇒ None)
  - `load_chunk_into(world: &mut World, dir, cx, cz) -> bool` (ausente/tamanho errado ⇒ false)
  - `chunk_file_names(dir) -> Vec<(i32, i32)>` (parseia `<cx>_<cz>.bin` da pasta `chunks/`, ignora o resto)
  - `WorldSummary { name: String, dir: PathBuf, seed: Option<u64>, modified: Option<SystemTime> }`, `list_worlds(root) -> Vec<WorldSummary>` (subpastas com meta legível; ordena modified desc, desempate nome asc)

- [ ] **Step 1: Testes que falham** (temp dirs únicos) — gerar chunk + `set_block` ⇒ está em `dirty_chunks`; `save_dirty_chunks` grava e limpa; mundo novo mesmo seed + `load_chunk_into` ⇒ bloco editado preservado; `.bin` de 100 bytes ⇒ `false` e mundo intacto; meta roundtrip completo (seed/spawn/time/player + pilhas); `list_worlds` com 2 mundos (um sem meta ignorado) ordena por modified desc; slug `../x` recusado em `world_dir`/`ensure_world_dir`.
- [ ] **Step 2:** Confirmar FAIL (`cargo test --lib save`).
- [ ] **Step 3:** Implementar `world.rs` + `save.rs` + serde no Cargo.
- [ ] **Step 4:** `cargo test --lib` completo verde.

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo test --lib save
```

Paralelismo: 3 outros agentes em paralelo (`survival.rs`, `inventory.rs`, `block.rs`) — você edita `save.rs`, `world.rs`, `lib.rs` (1 linha) e `Cargo.toml` (só a linha do serde). Nada de `player.rs`/`render.rs`/`main.rs`.
