# v0.7 fidelity fix — title/pause/panorama (2026-12-13)

Scope honored: only `src/menu.rs` + `src/main.rs` (title camera) edited as
code; plus the snapshot exe/manifest repackage and this report. A T3
reviewer concurrently read the previous tree — line numbers below are the
post-edit numbers (shifts are expected).

## Per-item changes

### 1. Title bottom row truly centered — `src/menu.rs`
- Pure helpers at `src/menu.rs:520-541`: `TITLE_BOTTOM_GAP_S = 2.0`,
  `title_bottom_row_width(s)` = lang(20s) + gap + options(98s) + gap +
  quit(98s) + gap + access(20s) = 236s + 3×2s, and
  `title_bottom_row_rect(screen, s)` (`src/menu.rs:532`) — the rect is
  centered on `screen.center().x` (FULL screen rect, not the
  width-limited `vertical_centered` parent), height 20s,
  bottom edge 34px above the screen bottom (footers unchanged).
- Rendering now allocates the four sub-rects manually from that row rect
  and places each button with the new `mc_button_at` (explicit-rect
  interact + shared painter): `src/menu.rs:1464-1524`. The shared paint
  path was factored out of `mc_button_sized` into `paint_mc_button`
  (`src/menu.rs:787`); `mc_button_sized` output/behavior unchanged.
- Language square keeps PT/EN text + `Idioma/Language` tooltip and the
  same `OptionsChanged` toggle action. Accessibility is now an
  EMPTY-label square (`src/menu.rs:1524`, `""`) with
  `on_hover_text(t(lang, "Acessibilidade", "Accessibility"))` at
  `src/menu.rs:1525-1527`, opening the same Accessibility page.
  Options… / Sair do jogo actions unchanged.
- Bin unit test `title_bottom_row_rect_is_centered_on_screen`
  (`src/menu.rs:3062-3081`): asserts `row.center().x == screen.center().x`
  (±0.01) for widths 320/854/1024/1280/1920/2560 plus a non-zero-origin
  screen, and row width/height against the formulas.

### 2. Title Mods button — `src/menu.rs:1436-1447`
Full-width (340×28, same size as Singleplayer/Multiplayer) disabled
`Mods` button directly below Multijogador, tooltip
`t(lang, "Mods chegam numa versão futura", "Mods arrive in a future version")`.
Uses `mc_button_sized(..., false, ...)` (disabled sprite/procedural dark
state, hover-only sense, never clickable).

### 3. Pause row order — `src/menu.rs:2451-2494` (`show_paused_ui`)
Now exactly the reference order:
1. Voltar ao Jogo (full, `ContinueSelected` — unchanged)
2. Conquistas | Estatísticas (disabled, "Em breve"/"Coming soon")
3. Dar Feedback | Reportar Bugs (disabled, "Em breve")
4. **Mods (full, disabled)** with the mods tooltip (item 2 strings) —
   replaces the old paired "Opções de Mods…" button
5. Opções… (enabled, opens options — unchanged) | Abrir para LAN
   (disabled, protocol tooltip `"Chega na etapa de protocolo"` /
   `"Coming in the protocol stage"`)
6. Salvar e voltar ao título (full, `ExitToTitle` — unchanged)

### 4. Panorama framing — `src/main.rs` (title camera only)
- New App field `panorama_yaw: f32` (`src/main.rs:1008`, init `0.0` at
  `src/main.rs:1096`). The title drift branch now advances
  `self.panorama_yaw += dt * 0.05` (`src/main.rs:2366`) — `player.yaw`
  is no longer mutated by the title screen.
- `panorama_eye(spawn, yaw)` (`src/main.rs:916`): spawn + (sin·14, +6,
  cos·14). `panorama_view_proj` (`src/main.rs:926`): that eye looking at
  spawn+(0,2,0), via the new shared `look_at_view_proj`
  (`src/main.rs:884`) extracted from `view_proj` (player camera math
  unchanged: same basis/proj, bob offset still applied on the player
  path only).
- Camera selection (`src/main.rs:2429-2435`): while
  `Screen::Title`, render with `panorama_view_proj(self.spawn_pos,
  self.panorama_yaw, aspect, fov)`; all other screens/play keep the
  player eye camera untouched.
- Supporting title-only change: chunk streaming/mesh center follows
  spawn while on title (`src/main.rs:2256-2257`, draw center reuses the
  same `(pcx, pcz)`), so a loaded backdrop (quit-to-title) actually has
  the spawn vicinity generated/meshed around the panorama. Player pos
  itself is never moved. Ephemeral boot title is unaffected (player pos
  == spawn there).
- Pure bin test `panorama_eye_orbits_spawn_at_radius_14_and_height_6`
  (`src/main.rs:2886-2902`): radius 14 / height +6 for several yaws and
  a finite panorama matrix.

### 5. Vignette — `src/menu.rs`
- `paint_title_vignette(painter, screen)` (`src/menu.rs:545-566`): 8
  stacked 6px strips (48px) at the top and at the bottom edge, alpha
  from 90 at the outermost strip fading linearly inward.
- Called once, title-only, after the title UI block and before the
  footer captions (`src/menu.rs:1536`).

### 6. Repackage
- `cargo test` (full) + `cargo build --release` green (below).
- Exe recopied: `versions/v0.7.0-pack-gui/voxel-skeleton.exe`.
- `versions/v0.7.0-pack-gui/manifest.json`: only `binary.sha256`,
  `binary.bytes`, and `tests` updated (all other fields preserved per
  spec; JSON re-validated and hash/size cross-checked against the file).

## Verification evidence

Build env (per spec): `PATH` += `~/.cargo/bin;~/mingw64/bin`,
`CARGO_TARGET_DIR=C:\Users\atale\voxel-target`.

- `cargo test`: **exit 0** — lib **211 passed**, bin **22 passed**
  (previous 20 + the two new tests above), doc-tests 0; **total 233**.
  0 failed. (2 pre-existing bin warnings unchanged: never-constructed
  `NewWorld`/`SaveWorld` variants, unread `MenuUiState` fields.)
- `cargo build --release`: **exit 0** (35.2s, same 2 warnings).
- New snapshot: `voxel-skeleton.exe` — **28,219,923 bytes**,
  SHA-256 `7111E1253BB3F297AEC6B68DE25CC67FA420DE78A43D65F06DB920D241FE5391`
  (matches manifest; previous was 28,203,216 / `B9CAB0…`).

### Smokes (snapshot exe, harness `task-3-smoke/smoke.ps1`, PrintWindow)

Temp root `…\Temp\opencode\voxel-fix-smoke` (worlds/cwd/shots), removed
afterwards; no `voxel-skeleton` processes remain; repo has no `saves/`
dir and none was created (all runs used temp cwd + temp
`VOXEL_WORLDS_DIR`).

- **Title** (no `VOXEL_WORLD`, temp worlds dir, cwd temp): window
  1280×740 responsive, pid stopped cleanly by the harness. Screenshot
  `title.png` (496,356 B, SHA-256 `AA709733…B5EDAD` at capture):
  elevated panorama landscape (hills/trees seen from above spawn, not
  eye level); logo/splash; Um Jogador / Multijogador (disabled) /
  **Mods (disabled)** column; bottom row **PT · Opções… · Sair do jogo ·
  empty square** visibly centered as a group on the window width
  (~463–820 px of 1280, center ≈ 641); footers intact; **no HUD leak**
  (no hotbar/crosshair/hearts). Temp worlds dir stayed EMPTY (0 items)
  and temp cwd EMPTY — ephemeral backdrop persisted nothing.
- **Pause** (fresh temp world `fixpause` via `VOXEL_WORLD`): boot →
  in-world shot `inworld.png` (normal eye-level player camera + HUD,
  confirming the player camera resumes untouched outside Title) →
  synthetic Esc (`pmkey`) → `pause.png` (155,343 B, SHA-256
  `4FE64306…7782C5`): dimmed backdrop with rows **Voltar ao Jogo →
  Conquistas|Estatísticas → Dar Feedback|Reportar Bugs → Mods (full) →
  Opções…|Abrir para LAN → Salvar e voltar ao título**, disabled rows
  dark, Options bright — exactly the reference order.
- Screenshots were viewed directly (image read) for both smokes;
  hashes above were taken before temp removal.

## Concerns / honest limits

- **Vignette subtlety**: at alpha ≤90 over 48px the strips read as a
  mild edge darkening in the title shot (clearer at the very top/bottom
  rows) — that is the spec's cheap approximation, not a blur; judging
  "blur-like" beyond the smoke resolution was not possible.
- **Gap choice**: used 2s per the spec's `gap(2s?)` (the old flow
  spacing was 4s). Centering is exact either way and unit-tested; only
  the inter-button spacing differs slightly from the previous build.
- **Tooltips/hover**: Mods/LAN/accessibility tooltips share the
  existing `on_hover_text` + disabled-hover-sense pattern and were NOT
  separately hover-verified in smoke (buttons/states verified visually;
  clicks on the relabeled empty accessibility square reuse the same
  `mc_button_at` interact path as the other three row buttons).
- **Loaded-backdrop title** (save & quit from a far-away player pos):
  the spawn-centered streaming change makes the panorama area mesh in,
  but this exact path was not smoke-exercised (smokes: ephemeral boot
  title + fresh-world pause, both executed). Panorama drift rate kept
  0.05 rad/s as before; long-dwell drift not measured.
- **Manifest text preserved**: per spec only sha256/bytes/tests were
  touched, so two `mechanics` strings still describe the pre-fix pause
  order / "Mod Options…" wording — a follow-up text-only manifest edit
  may want to align them.
