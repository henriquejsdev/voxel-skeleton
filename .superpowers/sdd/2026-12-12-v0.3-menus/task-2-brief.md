### Task 2: Telas clássicas no menu.rs (título/seleção/criação/carregamento/opções)

**Files:**
- Modify: `src/menu.rs` (reescrita das telas; manter fiação 3D/HUD da T8)
- Test: nenhum unitário novo; build verde (integração na T3)

**Interfaces:**
- Consumes (contratos fixados — a T1 implementa em paralelo):
  `WorldSummary { name, dir, seed, modified, game_mode: String, difficulty: String, allow_cheats: bool }`,
  `SavedPlayer/WorldMeta` não são lidos aqui; modo/dificuldade chegam como strings `"survival"|"creative"`, `"peaceful"|"easy"|"normal"|"hard"`.
- Produces (tudo `pub`):
  - `pub enum Lang { Pt, En }` (serde rename_all lowercase, `Default = Pt`, `Copy/Clone/Debug/PartialEq/Eq`) e helper `pub fn t(lang: Lang, pt: &'static str, en: &'static str) -> &'static str`.
  - `pub struct GameOptions { fov: u32, render_distance: i32, sensitivity: f32, invert_x: bool, invert_y: bool, brightness: f32, max_fps: u32, vsync: bool, fullscreen: bool, view_bobbing: bool, fov_effects: bool, autosave_indicator: bool, lang: Lang }`
    (serde com defaults por campo via funções `default_*` ou `Default` do struct + `#[serde(default)]` por campo: fov 70, render 5, sensitivity 1.0, invert false/false, brightness 1.0, max_fps 0=Ilimitado, vsync true, fullscreen false, view_bobbing true, fov_effects true, autosave_indicator true, lang Pt).
  - `Screen` ganha `SelectWorld`, `CreateWorld`, `Loading` (DeleteConfirm é sub-estado interno do `GameMenu`, não variante).
  - `MenuAction` ganha: `NewWorldData { name: String, seed: Option<u64>, game_mode: String, difficulty: String, allow_cheats: bool }`, `DeleteWorld(PathBuf)`, `RenameWorld { dir: PathBuf, new_name: String }`, `SetDifficulty(String)`, `OptionsChanged(GameOptions)`. (Manter as ações existentes da T8 com suas assinaturas.)
  - `MenuUiState` ganha: `options: GameOptions`, `loading: Option<(u8, String)>`, `creative: bool`, `show_autosave_toast: bool`, `in_world: bool`.
  - Telas (PT-BR com `t()` nos rótulos fixos; layout inspirado no Java, assets nossos):
    - **Título clássico:** logo "VOXEL SKELETON" grande (com sombra via texto deslocado), splash amarelo inclinado sorteado na construção do `GameMenu` de frases PT/EN conforme lang inicial (lista curta), botões centrais: Um Jogador → transição interna p/ `SelectWorld`; Multijogador **desabilitado** com tooltip "Chega na etapa de protocolo"; fileira inferior: Idioma (toggle PT/EN rápido — devolve `OptionsChanged` com a outra língua), Opções… (página de opções com retorno ao Título), Sair do jogo (`Quit`); rodapés: versão à esquerda ("MineRust 0.3.0-menus"), crédito de fã à direita.
    - **Selecionar Mundo:** campo de busca (filtra por nome substring case-insensitive); lista rolável com ícone (tile de grama do atlas), nome em destaque, linha `pasta • data`, linha `modo • dificuldade • seed` (+ " • Cheats" se permitido); clique seleciona (fundo destacado), duplo clique ou Jogar carrega; botões Jogar Mundo Selecionado (desabilitado sem seleção), Criar Novo Mundo, Renomear… (modo de edição inline do nome do selecionado com Salvar/Cancelar), Excluir… (sub-estado de confirmação "Você tem certeza…?" com Excluir/Cancelar), Cancelar → Título. Sem mundos na lista ⇒ a tela já abre em `CreateWorld`.
    - **Criar Novo Mundo:** nome (default localizado "Novo Mundo"), preview da pasta slug abaixo do campo, seed em branco = aleatória, Modo (botão cíclico Sobrevivência/Criativo), Dificuldade (botão cíclico Pacífica/Fácil/Normal/Difícil; desabilitada no Criativo), Permitir cheats (toggle), Tipo de Mundo (botão "Default" fixo com tooltip "Único tipo por enquanto"); botões Criar Novo Mundo / Cancelar (volta à seleção).
    - **Carregando:** quando `state.loading` é `Some((pct, status))`: fundo de tiles de terra (tile 2 do atlas em grade, escurecido por overlay), status + `"{pct}%"` e barra com borda e preenchimento verde; sem botões.
    - **Pausa clássica:** Voltar ao jogo, Salvar e sair pro título, Opções…, Conquistas/Estatísticas desabilitados (só referência visual).
    - **Opções** (subpáginas internas `Main/Video/Controls/Language/Accessibility`, retorno configurável Título ou Pausa):
      Main: FOV slider 30–110 (rótulo do valor: 70 ⇒ `Normal (70)`, 110 ⇒ `Quake Pro (110)`), Dificuldade cíclica (desabilitada fora de jogo via `state.in_world`; clique devolve `SetDifficulty` com a próxima), Inverter Mouse Y (toggle), Sensibilidade (slider 0.5–2.5)×, Tela Cheia (toggle), botões Vídeo…/Controles…/Idioma…/Acessibilidade…, Concluído (devolve `OptionsChanged` com tudo).
      Vídeo: Brilho 0–100% (converte p/ multiplicador 0.5–2.0 e volta), Distância de Renderização 3–8 (`"{n} chunks"`), FPS Máximo cíclico (30/60/120/Ilimitado), VSync, Indicador de Autosalvamento, Balanço da Câmera (toggles).
      Controles: lista somente-leitura dos bindings atuais + toggles Inverter X/Y; nota de rodapé que rebind vem depois.
      Idioma: rádios PT/EN (aplicam na hora via estado local + `OptionsChanged` ao concluir).
      Acessibilidade: Balanço da Câmera, Efeitos de FOV, Inverter Mouse Y (espelham os mesmos campos).
    - **Inventário/HUD/Morte:** manter da T8, com rótulos principais via `t()`; HUD some (corações/fome) quando `state.creative`; toast "Salvando…" no canto quando `state.show_autosave_toast && options.autosave_indicator`.

- [ ] **Step 1:** Reestruturar `menu.rs` até `cargo build` verde (dead code warnings aceitos; o main atual ainda compila contra as ações antigas que ficarem — se você remover/alterar alguma ação existente, o build quebra: nesse caso, ajuste **mínimo** no `main.rs` só para compilar (mapear ações novas p/ `None`/existentes), sem implementar a T3).
- [ ] **Step 2:** `cargo test` continua verde (130+8).
- [ ] **Step 3:** Reportar (telas implementadas × pendentes, abordagem do splash/rotação, qualquer texto que ficou fora do `t()`).

Build (obrigatório):

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"
cargo build
cargo test
```

Paralelismo: outro agente está em `save.rs`/`survival.rs` (T1). Edite **somente** `src/menu.rs` (+ ajuste mínimo de compilação no `main.rs` se o Step 1 exigir). Não toque em `Cargo.toml` (egui já é dependência da T8) nem nos módulos da lib.
