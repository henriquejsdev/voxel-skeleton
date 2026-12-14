# Fix: center game window on primary monitor at startup

## Change summary

Only `src/main.rs`, only the window-creation code in `App::resumed`
(no import-line changes; `PhysicalPosition` is spelled fully qualified):

- `src/main.rs:2368-2387` — before creating the window, capture
  `event_loop.primary_monitor()`. When present and `scale_factor() > 0`,
  compute the requested inner size in logical px from
  `monitor.size() / scale_factor()`:
  `desired = (min(1280, 80% logical width), min(720, 80% logical height))`,
  each axis clamped to `>= 320`. Otherwise (no monitor or bad scale
  factor) fall back to the previous `1280 x 720` logical inner size.
- `src/main.rs:2397-2413` — after `Arc::new(window)`, center it:
  monitor = `window.current_monitor()` if any, else the captured primary
  monitor. With `outer_size()` (physical), monitor `position()`/`size()`
  (physical), compute
  `x = mon_pos.x + (mon_w - outer_w)/2`, `y = mon_pos.y + (mon_h - outer_h)/2`
  in saturating i32 math, each clamped to `>= mon_pos`, then
  `window.set_outer_position(PhysicalPosition::new(x, y))`.

Nothing else changed: same title, same size on monitors >= 1600x900
logical (1280x720 cap), fullscreen toggle behavior untouched, centering
runs only at creation.

## Build / test evidence

(workdir `voxel-skeleton`, `$env:CARGO_TARGET_DIR=C:\Users\atale\voxel-target`,
PATH prefixed with cargo + mingw64)

- `cargo build` — exit 0 (`Finished dev profile`); only the 2 pre-existing
  `dead_code` warnings in `src/menu.rs` (untouched by this fix).
- `cargo test --lib` — exit 0, **193 passed; 0 failed**.
- `cargo test --bin voxel-skeleton` — exit 0, **20 passed; 0 failed**.

## Smoke measurement

Launched `C:\Users\atale\voxel-target\debug\voxel-skeleton.exe` with
`VOXEL_WORLDS_DIR=<temp>/worlds` and working directory `<temp>`
(under `AppData\Local\Temp\opencode`), waited for the responsive main
window titled "Voxel Skeleton", then read `GetWindowRect` and the
window's monitor via `MonitorFromWindow`/`GetMonitorInfo`:

```
TITLE=Voxel Skeleton RESPONDING=True
WINRECT=(128,57)-(1237,710) 1109x653
MONRECT=(0,0)-(1366,768) 1366x768
WORKRECT=(0,0)-(1366,738)
WINCENTER=682.5,383.5 MONCENTER=683,384
CENTER_OFFSET_PX=-0.5,-0.5
EXPECTED_TOPLEFT=128,57 ACTUAL_TOPLEFT=128,57 DELTA_PX=0,0
```

Center offset is 0.5 px per axis (pure odd-dimension parity: window and
monitor widths differ in parity, so exact center falls between pixels);
the top-left matches the integer-expected centered position exactly
(delta 0,0). The 80% cap also shrank the window on this 1366x768 panel
(inner request ~1093x614 logical, outer 1109x653 physical incl. frame).

Cleanup: `CloseMainWindow` sent, process exited code 0 on its own (no
force kill needed), temp dir removed, `voxel-skeleton` process count
before = 0, after = 0. Real `saves/` was never touched
(`VOXEL_WORLDS_DIR` pointed at the temp dir throughout).
