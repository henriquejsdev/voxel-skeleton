### Task 0: Scaffold do crate launcher

**Files:**
- Create: `launcher/Cargo.toml`, `launcher/src/lib.rs`, `launcher/src/main.rs` (stub), `launcher/src/manifest.rs`, `launcher/src/profile.rs`, `launcher/src/launch.rs` (arquivos vazios com doc-comment de 1 linha cada)
- Modify: `voxel-skeleton/.gitignore` (acrescentar `/versions/*/profiles/` e `/launcher.exe`)
- Test: nenhum (verificação por comando)

**Interfaces:**
- Consumes: nada.
- Produces: pacote `voxel-launcher` (`[lib] name = "voxel_launcher"`, `[[bin]] name = "voxel-launcher" path = "src/main.rs"`), deps `eframe = "0.29"`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `sha2 = "0.10"`; `lib.rs` declara `pub mod manifest; pub mod profile; pub mod launch;` (para as tarefas paralelas T1–T3 não editarem o arquivo).
  Paths acima são relativos à raiz do projeto do jogo (`voxel-skeleton/`); o crate fica em `voxel-skeleton/launcher/`.

- [ ] **Step 1:** Escrever `Cargo.toml`/`lib.rs`/módulos vazios/`main.rs` stub (`fn main() {}`) e o ajuste no `.gitignore`.
- [ ] **Step 2:** `cargo build` no workdir `launcher/` com o snippet abaixo — esperado: compila (baixa e compila eframe/egui na 1ª vez; timeout longo).
- [ ] **Step 3:** Reportar (sem git: passo de commit substituído por ruling permanente do projeto).

Ambiente de build (obrigatório — target dir PRÓPRIO do launcher, não confundir com o do jogo):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"
# workdir: C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher
cargo build
```

Escopo fechado: NÃO crie `src/app.rs` (é da T4), não implemente nada dos módulos
do núcleo (arquivos vazios com doc-comment), não toque em `voxel-skeleton/src/`
(código do jogo).
