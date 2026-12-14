# Task 0 — Toolchain e scaffold do projeto — Relatório

**Status: DONE_WITH_CONCERNS** (build verde, mas toolchain default precisou virar `windows-gnu`
e builds futuros precisam de `CARGO_TARGET_DIR` ASCII — detalhes abaixo).

## O que foi implementado

1. **Toolchain Rust (rustup)**
   - Baixado `rustup-init.exe` de `https://win.rustup.rs/x86_64` para
     `C:\Users\atale\AppData\Local\Temp\opencode\rustup-init.exe` (12.839.424 bytes).
   - Instalado exatamente como no brief: `-y --default-toolchain stable --profile minimal`
     → toolchain default inicial `stable-x86_64-pc-windows-msvc`. O rustup avisou:
     `warn: installing msvc toolchain without its prerequisites`.
   - Versões: `cargo 1.100.1 (3acc79c0c 2026-11-05)`, `rustc 1.100.1 (20ddd0171 2026-11-25)`,
     `rustup 1.29.3 (edbc831ce 2026-11-02)`.

2. **Arquivos do projeto** (em `voxel-skeleton/`, projetos Lua vizinhos intocados):
   - `Cargo.toml` — pacote `voxel_skeleton`, `[[bin]] name = "voxel-skeleton"` (`path = "src/main.rs"`),
     deps **exatas do brief**: `wgpu = "24"`, `winit = "0.30"`,
     `bytemuck = { version = "1", features = ["derive"] }`, `image = "0.25"`, `zip = "2"`,
     `serde_json = "1"`. `edition = "2021"`, `version = "0.1.0"`.
   - `src/main.rs` — mínimo que compila: `fn main() {}`.
   - `.gitignore` — `/target`, `atlas.png`, `textures/`, `/resourcepacks/` (4 linhas exatas).
   - `Cargo.lock` — gerado pelo primeiro `cargo build` (362 pacotes travados); mantido no repo.
   - Sem `git init`/commit (ruling: git não instalado — confirmado `git` não encontrado).

3. **Pré-requisito de linker (desvio necessário, ver Concerns)**
   - Sem VS Build Tools / Windows SDK e sem admin nesta sessão, instalei por usuário:
     - toolchain `stable-x86_64-pc-windows-gnu` via rustup (a MSVC continua instalada);
     - MinGW-w64 portátil WinLibs GCC 16.2.0 (`winlibs-x86_64-posix-seh-gcc-16.2.0-mingw-w64ucrt-14.0.0-r2.zip`,
       273.613.326 bytes) extraído em `%USERPROFILE%\mingw64` — `gcc.exe (MinGW-W64 x86_64-ucrt-posix-seh) 16.2.0`.
   - `rustup default stable-x86_64-pc-windows-gnu` (default trocado de MSVC para GNU).
   - User PATH atualizado com `%USERPROFILE%\.cargo\bin` e `%USERPROFILE%\mingw64\bin`
     (verificado no registry; **shells do harness não herdam** — ver Concerns).
   - User `CARGO_TARGET_DIR=C:\Users\atale\voxel-target` (ver Concerns).

## Comandos executados e saída real

- `rustup-init.exe -y --default-toolchain stable --profile minimal` →
  `stable-x86_64-pc-windows-msvc installed … Rust is installed now.` (com o warn de prerequisites acima).
- `cargo --version` / `rustc --version` (com PATH refrescado) →
  `cargo 1.100.1 (3acc79c0c 2026-11-05)` / `rustc 1.100.1 (20ddd0171 2026-11-25)`.
- 1º `cargo build` (toolchain MSVC, caminho real) → **FALHOU**:
  `error: linker 'link.exe' not found … the msvc targets depend on the msvc linker but 'link.exe' was not found`.
  Confirmado: sem `cl.exe`/`link.exe`, sem Visual Studio, sem Windows Kits; usuário **não é admin**
  (`IsAdmin: False`), então VS Build Tools (exige elevação) não pôde ser instalado nesta sessão.
- `cargo +stable-x86_64-pc-windows-gnu build` (sem MinGW) → **FALHOU**:
  `error: error calling dlltool 'dlltool.exe': program not found` (a toolchain GNU do rustup não traz gcc/dlltool).
- Após instalar o WinLibs e defaultar para GNU, `cargo build` no caminho real →
  **FALHOU no link de proc-macros** (`thiserror-impl`, depois `strum_macros`):
  `ld.exe: cannot find C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\target\...\*.o: No such file or directory`
  — arquivos existem no disco (verificado por listagem); cópia idêntica do projeto em caminho ASCII
  (`…\Temp\opencode\voxel-test`) compilou 100% (`Finished … in 7m 33s`, EXIT:0), isolando o problema
  ao caminho do projeto (OneDrive + `Projeto Padrão` acentuado + longo, ~140 chars nos objetos).
  Mini-projeto com `thiserror` reproduziu em 30 s; junction ASCII resolveu o mini, mas no projeto
  completo 2 artefatos (`syn`, `heck`) ainda voltavam ao caminho real acentuado e falhavam.
  Solução validada no mini e no projeto: `CARGO_TARGET_DIR` em caminho ASCII.
- **Build final (projeto real, toolchain GNU, `CARGO_TARGET_DIR=C:\Users\atale\voxel-target`) → SUCESSO**:
  `Compiling voxel_skeleton v0.1.0 (…)`, 5 warnings apenas de `unused dependency` (esperado: `main.rs` vazio,
  as deps serão usadas nas Tasks 1–8), `Finished 'dev' profile … in 8m 24s`, **EXIT:0**.
- Verificações finais:
  - `cargo tree --depth 1` → `bytemuck v1.25.2`, `image v0.25.10`, `serde_json v1.0.157`,
    `wgpu v24.0.5`, `winit v0.30.13`, `zip v2.6.1` (todos dentro das versões pedidas no brief).
  - Build incremental repetido → `Finished … in 0.86s`, EXIT:0.
  - `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` existe (5.075.036 bytes) e roda com exit 0.
  - `cargo --version` **sem** refresh de PATH numa shell nova do harness → `cargo não reconhecido`
    (o PATH de usuário atualizado no registry não é herdado pelo servidor OpenCode já em execução).

## Como buildar daqui em diante (Tasks 1–8)

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
# a partir de C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton
cargo build
```
Sem `CARGO_TARGET_DIR` ASCII, o `ld` do MinGW falha com "cannot find … .o" nos caminhos
acentuados/OneDrive. Com ele, o build pelo caminho real funciona (validado).

## Self-review

- `Cargo.toml`: nome do pacote `voxel_skeleton`, bin `voxel-skeleton`, versões das deps idênticas às do brief. ✔
- `.gitignore`: 4 entradas exatas do brief. ✔ `src/main.rs`: `fn main() {}`. ✔
- Árvore final do projeto: `.superpowers/`, `docs/` (pré-existentes), `src/main.rs`,
  `.gitignore`, `Cargo.toml`, `Cargo.lock`. Sem `target/` local (externalizado), sem arquivos de teste
  (mini-projeto de diagnóstico criado e apagado; junction `C:\voxel-skeleton` de teste removida).
- Projetos vizinhos não tocados; nenhum subagente despachado. ✔

## Concerns

1. **Desvio de toolchain (principal):** o default `stable` do rustup é MSVC, mas esta máquina não tem
   `link.exe` nem direitos de admin para instalar o VS Build Tools. Por isso o build verde usa a toolchain
   `stable-x86_64-pc-windows-gnu` + GCC portátil em `%USERPROFILE%\mingw64`. A toolchain MSVC continua
   instalada; se o controller instalar o VS Build Tools (com VC++), basta
   `rustup default stable-x86_64-pc-windows-msvc` e remover o uso de `CARGO_TARGET_DIR`/`mingw64` do PATH.
2. **`CARGO_TARGET_DIR` obrigatório** enquanto toolchain for GNU: artefatos ficam em
   `C:\Users\atale\voxel-target` (não em `voxel-skeleton/target/`), por causa do bug do `ld` com o caminho
   `…\OneDrive\Documentos\Projeto Padrão\…`. Não incluí `.cargo/config.toml` no projeto para não gravar
   caminho absoluto de máquina no repo; fica o comando documentado acima (+ variável já gravada no User).
3. **PATH não herdado pelas shells do harness:** `cargo`/`gcc` só são encontrados após o refresh de PATH
   do bloco acima (registry já atualizado para shells interativas futuras do usuário).
4. Download do WinLibs: a API do GitHub retornou rate-limit; usei a URL direta de release
   (`releases/download/16.2.0posix-14.0.0-ucrt-r2/…`, HTTP 200 confirmado) via `curl.exe` — sem problemas de rede.
5. A primeira compilação completa baixa/compila ~362 crates e levou 7–8 min; builds seguintes são incrementais.
