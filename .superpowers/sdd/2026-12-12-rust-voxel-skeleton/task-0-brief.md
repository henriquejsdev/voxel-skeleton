### Task 0: Toolchain e scaffold do projeto

**Files:**
- Create: `Cargo.toml`, `src/main.rs` (bin vazio que compila), `.gitignore`
- Test: nenhum (verificação por comando)

**Interfaces:**
- Consumes: nada.
- Produces: pacote `voxel_skeleton` com `[[bin]] name = "voxel-skeleton"`, deps
  `wgpu = "24"`, `winit = "0.30"`, `bytemuck = { version = "1", features = ["derive"] }`,
  `image = "0.25"`, `zip = "2"`, `serde_json = "1"`; `.gitignore` com `/target`,
  `atlas.png`, `textures/`, `/resourcepacks/`.
  (Sem `git init`/commit: git não está instalado nesta máquina — ver ruling no ledger.)

- [ ] **Step 1: Instalar a toolchain** — baixar `rustup-init.exe` de
  `https://win.rustup.rs/x86_64` e rodar com `-y --default-toolchain stable --profile minimal`;
  confirmar `cargo --version` (recarregar PATH da sessão; cargo fica em
  `%USERPROFILE%\.cargo\bin`).
- [ ] **Step 2: Escrever `Cargo.toml`/`main.rs` mínimos** e rodar `cargo build` —
  esperado: compila. ATENÇÃO: `cargo build` vai baixar wgpu/winit (pode demorar
  minutos na primeira vez); use timeout longo no shell.
- [ ] **Step 3: Commit** — SUBSTITUÍDO por ruling: sem git nesta máquina, apenas
  crie o `.gitignore` e relate no relatório.

Global constraints que ligam esta tarefa: pacote/versões de dependência exatamente
como acima; projeto em `voxel-skeleton/` (não tocar nos projetos Lua vizinhos);
Windows/PowerShell — aspas em caminhos com espaços/acentos.
