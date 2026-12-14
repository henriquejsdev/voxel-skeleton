# Task 1 report — Botões vanilla + telas título/pausa fiéis (`src/menu.rs`)

## Summary

Implemented the v0.4 Task 1 brief in `src/menu.rs` only (T2's `main.rs`/`texture.rs`
work had already landed with the matching call, so the permitted minimal `main.rs`
adjustment was **not** needed):

- **`GuiButtons`** (`pub struct` with `normal`/`hover`/`disabled: egui::TextureHandle`)
  and **`gui_buttons_from_pack(ctx, &HashMap<String, image::DynamicImage>) -> Option<GuiButtons>`**:
  looks up `gui/sprites/widget/button.png`, `gui/sprites/widget/button_highlighted.png`,
  `gui/sprites/widget/button_disabled.png`; returns `Some` only when **all three**
  exist (and are non-empty); each goes `to_rgba8()` → `egui::ColorImage::from_rgba_unmultiplied`
  → `ctx.load_texture(<pack path>, ..., egui::TextureOptions::NEAREST)`.
- **`GameMenu::new`** gained the final `gui_buttons: Option<GuiButtons>` parameter
  (after the pre-existing `window: Arc<Window>`; this matches the call T2 landed in
  `main.rs`, verified at `src/main.rs:2010-2017`) and stores it as `gui_buttons`.
  All existing contract names/signatures (`Screen`, `MenuAction`, `GameOptions`,
  `Lang`/`t()`, atlas) are unchanged.
- **`mc_button` painter** (method on `GameMenu`, so it can see the optional sprites):
  `mc_button(ui, label, enabled)` spans the available width at ~26px tall;
  `mc_button_sized(ui, label, enabled, size)` is the explicit-size core used by
  paired/fixed-width rows. Background is the pack sprite for the current state
  (normal / hover / disabled) when sprites are present, otherwise procedural:
  16-strip vertical gray gradient, 1px black border, light wire on top, dark
  shadow underneath; hover lightens, disabled darkens. Text is white with a 1px
  black shadow offset (gray `160` when disabled), font scaled to the allocated
  height (clamped 11–16pt). Disabled buttons allocate `Sense::hover()` so they
  never report clicks but still hover (tooltips are applied by callers via
  `response.on_hover_text(...)`, including on disabled buttons).
  `toggle_button` is now a `GameMenu` method built on `mc_button_sized`;
  the old free `button_sized`/`toggle_button` helpers are gone.
- **Title rebuilt** (`show_title_content`): two-layer "VOXEL SKELETON" logo
  (black shadow text displaced +3,+3 under white text); yellow rotated splash at
  the logo's right end (see splash note below); centered column — Um Jogador →
  internal `SelectWorld` (CreateWorld shortcut retained when no worlds exist,
  same outcome as the existing empty-list redirect in `show_screen`),
  Multijogador disabled with the protocol tooltip; bottom row pushed to just
  above the footers via an available-height spacer — language button (`PT`/`EN`,
  tooltip "Idioma/Language") toggling the language and returning
  `OptionsChanged` with the swapped `lang` · Opções… (opens Main options with
  return to Title) · Sair do jogo (`Quit`) · Acessibilidade short-text button
  ("Acessib."/"Access." + full-name tooltip; opens Options directly on the
  Accessibility page). Footers: left `"Voxel Skeleton 0.4.0-menus"`, right the
  unofficial-fan-project credit via `t()`.
- **Pause rebuilt** (`show_paused_ui`) in reference order: "Menu do Jogo" heading;
  Voltar ao Jogo (full); Conquistas|Estatísticas (disabled, "Em breve/Coming soon"
  tooltips); Dar Feedback|Reportar Bugs (disabled, same tooltip); Abrir para LAN
  (full, disabled, protocol tooltip); Opções…|Mod Options… (PT "Opções de Mods…";
  Mod Options disabled with "Mods chegam numa versão futura" tooltip); Salvar e
  voltar ao título (full).
- **Other screens migrated to `mc_button`/`mc_button_sized`** without changing any
  actions: SelectWorld (delete-confirm Excluir/Cancelar, rename Salvar/Cancelar,
  Play Selected World, Create New World, Renomear…, Excluir…, Cancelar),
  CreateWorld (game-mode cycle, difficulty cycle, disabled "Default" world type
  with its tooltip kept, Criar Novo Mundo, Cancelar), Options (all subpages:
  FPS cycle, all toggles, all Done buttons, difficulty cycle, Vídeo/Controles/
  Idioma/Acessibilidade pairs), and Dead (Renascer / Voltar ao título). Heights
  normalized to the ~26px logical button height (28px for primary actions).

## Build / test evidence

Environment (each command): `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton`.

- `cargo build` — first attempt failed with 3 compile errors in the new code
  (moved `Response` after `on_hover_text` ×2, closure borrow conflict in the
  rename editor because `trimmed` borrowed `self.rename_text` across a closure
  that now calls `self.mc_button_sized`; also one `float_literal_f32_fallback`
  warning on `Stroke::new(1.0, …)`). Fixed by cloning the two title responses
  for tooltips, materializing `trimmed` as an owned `String` before the
  horizontal closure, and writing `1.0_f32`.
- `cargo build` (rerun) — **Finished** `dev` profile. Only 2 pre-existing
  warnings remain (unused `MenuAction::NewWorld`/`SaveWorld` variants, unread
  `MenuUiState` fields `fov`/`render_distance`/`sensitivity`); not introduced here.
  (One rerun waited on the sibling agent's build-directory file lock, then passed.)
- `cargo test` — **green**: lib 139 passed / 0 failed, bin 14 passed / 0 failed,
  doc-tests 0. No new unit tests (brief: none required).

## Files changed

- `src/menu.rs` — the only file edited. (`src/main.rs` untouched: T2 landed the
  `gui_buttons_from_pack` call + `GameMenu::new(…, window.clone(), gui_buttons)`
  first, which compiles against this signature as-is.)
- This report: `.superpowers/sdd/2026-12-12-v0.4-classic-ui/task-1-report.md`.

## Self-review

- Brief checklist re-read line by line against the diff: GuiButtons all-three-or-None
  ✓; NEAREST upload per sprite ✓; `GameMenu::new` +`gui_buttons` ✓ (positioned
  after `window` — see concerns); `mc_button` sprite states + procedural fallback,
  enabled-only clicks, caller-owned tooltips ✓; title order/layout, exact version
  footer, language toggle emitting `OptionsChanged`, accessibility opening the
  Accessibility page ✓; pause exact reference sequence with the specified
  enabled/disabled states and tooltips ✓; other screens adopted `mc_button`
  with actions unchanged ✓ (verified by grep: remaining `egui::Button` uses are
  only the world-list rows and empty inventory slots, see concerns).
- Actions spot-checked unchanged: Singleplayer→SelectWorld/CreateWorld, multiplayer
  tooltip text, language `OptionsChanged`, `open_options` return screens/pages,
  Play/Delete/Rename world actions, `NewWorldData`, difficulty `SetDifficulty`,
  options `emit_options`, pause `ContinueSelected`/`ExitToTitle`, Dead
  `Respawn`/`ExitToTitle`.
- `cargo build` + full `cargo test` green (evidence above). Not run: `cargo fmt`
  (rustfmt component is not installed for this toolchain; a couple of new call
  sites are wrapped less tightly than rustfmt would, purely cosmetic).

## Concerns

- **Signature position**: the brief's literal listing omits the existing `window`
  parameter; I appended `gui_buttons` after it (new last parameter). T2's landed
  `main.rs` call uses exactly this order, and everything compiles, so no change
  was needed — flagging only because the brief text alone is ambiguous.
- **Splash rotation approach**: unchanged mechanism from v0.3 — index picked once
  at construction (time/pid mix, no rand), phrase selected per current language,
  painted with `epaint::TextShape::with_angle(-0.35)` (~-20°). `TextShape` pivots
  on its top-left corner, so `draw_splash` compensates by shifting back by the
  rotated half-size (`center - Rot2 * (galley.size() * 0.5)`) to keep the block
  centered, with a small sinusoidal font pulse. I only moved the anchor to the
  logo's lower-right (`+175, -12` from the splash row center). It has not been
  visually re-verified this task (no screenshot in T1 scope) — T3 should confirm
  it reads as "right of the logo" at common window sizes; on narrow windows the
  fixed 560px logo/splash allocation is pre-existing behavior.
- **Sprite stretching**: pack sprites are painted stretched to the full button
  rect (no 9-slice). At the common 340×26 / 166×26 sizes distortion is mild, but
  very narrow buttons (34px language, 52px accessibility) will crush the sprite's
  side bevels horizontally. Acceptable per brief ("used as button background");
  revisit with 9-slicing if T3 screenshots with a real pack look off.
- **World rows & inventory slots kept as egui widgets**: the world-list rows
  (`egui::Button` with icon/text painted over the rect) and inventory slots
  (`ImageButton`/empty-slot `Button`) are custom selectable tiles that rely on
  egui's selected rendering, double-click (world rows), and hover tooltips —
  converting them to `mc_button` would lose the selected-state/double-click
  semantics and visually clash filled vs. empty slots. All labeled menu/action
  buttons on those screens did migrate.
- **Pause title text**: PT label changed from "Pausado" to "Menu do Jogo" per the
  reference/brief, and "Mod Options…" is localized as PT "Opções de Mods…" /
  EN "Mod Options…". If a checker greps the PT string literally, the EN branch
  contains the exact "Mod Options…".
- **`mc_button` full-width variant** (pause Back/LAN/Save, Dead buttons) sizes to
  `ui.available_width()` inside the `set_min/max_width`-constrained window; this
  rendered-correctly by construction but, like the title bottom-row spacer, wants
  a T3 screenshot pass at small window heights.
