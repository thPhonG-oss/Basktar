# Phase 1: Visual Taskbar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A black Frame bar on the bottom edge of one monitor that shows pinned apps, launches them, shows the time and battery, and shares the edge safely with the Windows taskbar.

**Architecture:** One process, one crate, one UI thread. Every input, timer and worker result becomes an `Event` posted to the UI thread's own Windows queue and is handled by `App` in the message loop, never inside the window procedure. Pure modules (`model`, `ui/tokens`, `ui/layout`, `ui/raster`) hold the decisions and are unit tested; `platform` and `ui/scene` hold all `unsafe`.

**Tech Stack:** Rust 1.101 (edition 2024), `windows` 0.101 (Win32, Windows.UI.Composition, Direct2D, DirectWrite), `serde`, `toml`, `tracing`, `tracing-subscriber`.

**Spec:** [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md), [tokens.json](../../design/tokens.json), [ARCHITECTURE.md](../../ARCHITECTURE.md), [TECHNICAL_DECISIONS.md](../../TECHNICAL_DECISIONS.md) (TD-1, 3, 7, 9), [PRODUCT_SPEC.md](../../PRODUCT_SPEC.md). Working techniques to borrow, not copy wholesale: `prototypes/phase0/frame/src/main.rs`.

**Not in this phase:** running and active state, the sliding light, tooltips, menus, keyboard access and screen readers (Phase 2); search, tray, status button, panels, growing (Phase 3 and 4). No placeholder buttons for them.

## Global Constraints

- Runtime dependencies: `windows`, `windows-numerics`, `serde`, `toml`, `tracing`, `tracing-subscriber`. One dev-dependency, `serde_json`, only for the token test. Anything else needs a reason in TD-6.
- `unsafe` only in `src/platform/` and `src/ui/scene/`.
- Sizes are px at 96 DPI, multiplied by the monitor scale and rounded once, in `ui/layout.rs`. Font sizes and the 0.8 px hairline are not rounded.
- The bar never takes focus: `WS_EX_NOACTIVATE`, and `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE`.
- No polling. The only timers are the clock (once a minute) and one-shot timers.
- Never swallow an error: handle it or log it with `tracing`.
- Nothing touches the network. Interface text is English, sentence case.
- Budgets: private working set 25 MB, commit 40 MB, idle CPU under 16 ms in 20 s, visible within 400 ms (warm median), 20 threads.
- **`FRAME_HOME`:** when set, settings, log, icon cache and taskbar note live in that folder. Every script uses a fresh folder in `%TEMP%`, with a `config.toml` that sets `hide_windows_taskbar`, so the first-run question never blocks it. Otherwise settings are in `%APPDATA%\Frame` and the rest in `%LOCALAPPDATA%\Frame`. Programs started from the Claude app see a private copy of AppData, so checks of the real folders must be run from the user's own terminal.
- Scripts that change the taskbar setting or move the mouse restore both in `finally`. Captures contain only our own windows over our own backdrop. Scripts stop only processes they started.
- Every task ends with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` passing, then a commit on branch `phase-1`.

## Review Focus

1. **A full-screen video or game on the bar's monitor:** the bar and the edge strip get out of the way, and come back afterwards. (Task 8)
2. **Signing out or shutting down while Frame runs:** the Windows taskbar setting is put back. (Task 9)
3. **A pinned app that was moved or uninstalled:** its key dims, the others work, no Windows error dialog. (Tasks 6 and 7)
4. **A settings file with a typo, or saved with a byte order mark:** the mark is ignored; a broken file means defaults for this run, and the file is never overwritten. (Task 2)
5. **A display change while the mouse button is down:** nothing launches and no key stays pressed. (Tasks 5 and 7)

## File map

| File | Responsibility |
| --- | --- |
| `Cargo.toml`, `.gitignore` | Package `frame`; release profile copied from `prototypes/phase0/Cargo.toml` |
| `src/main.rs` | Startup order, message loop, shutdown |
| `src/app.rs` | `Event`, `App`: owns everything and routes events |
| `src/home.rs` | Folder paths, log file, panic hook |
| `src/config.rs` | Load, validate, save settings |
| `src/model/pointer.rs` | Hover, press, click rules |
| `src/model/clock.rs` | When the clock next changes |
| `src/ui/tokens.rs` | Design values as constants |
| `src/ui/layout.rs` | All geometry in physical pixels |
| `src/ui/raster.rs` | Shapes to premultiplied BGRA |
| `src/ui/scene/{mod,gfx}.rs` | Composition visuals; device, surfaces, text |
| `src/platform/window.rs` | Classes, windows, window procedure, `Sender` |
| `src/platform/monitor.rs` | Monitor list, choice, scale |
| `src/platform/icons.rs` | Shell icons and their disk cache |
| `src/platform/launch.rs` | Starting apps |
| `src/platform/status.rs` | Time text and battery |
| `src/platform/appbar.rs` | Reserved space, full-screen notice |
| `src/platform/taskbar.rs` | Windows taskbar auto-hide and the edge guard |
| `assets/InterVariable.ttf`, `assets/Inter-LICENSE.txt` | Font |
| `tests/win/*.ps1` | Checks that need a real desktop |

---

### Task 1: Process that starts, logs and quits cleanly

**Files:** Create `Cargo.toml`, `.gitignore`, `src/main.rs`, `src/app.rs`, `src/home.rs`, `src/platform/mod.rs`, `src/platform/window.rs`, `tests/win/lifecycle.ps1`

**Interfaces:**
- Produces:
  - `home::Home { pub config: PathBuf, pub data: PathBuf }`, `Home::find() -> io::Result<Home>` (creates both folders), `home::start_log(&Home) -> io::Result<()>`
  - `app::Event` (enum; starts with `Quit`), `app::App` with `fn handle(&mut self, e: Event) -> ControlFlow<()>`
  - `window::Sender` (`Copy + Send`, holds the HWND as `isize`), `Sender::send(self, e: Event)`
  - `window::create_bar(inst: HINSTANCE) -> Result<HWND>`; class `FrameBar`, title `Frame`
  - `window::run(app: &mut App)`

- [x] **Step 1: Baseline.** With the owner's yes, commit the current `docs/` and `prototypes/` on `main`, then create branch `phase-1`.
- [x] **Step 2: Write `tests/win/lifecycle.ps1`** (takes `-Exe`, default `target\release\frame.exe`). It prints `PASS` or `FAIL` for each:
  - `frame.exe` stays running and a window of class `FrameBar` exists within 2 s
  - a second `frame.exe` exits with code 0 within 2 s, and the first is still running
  - `frame.exe --quit` makes the first exit with code 0 within 2 s
  - `frame.log` in `FRAME_HOME` contains `started`, `already running` and `stopped`
- [x] **Step 3: Run it.** Expected: fails, there is no exe.
- [x] **Step 4: Implement.**
  - `main.rs` has `#![cfg_attr(not(test), windows_subsystem = "windows")]`, sets per-monitor-v2 DPI awareness first, then log, named mutex `Local\Frame.Single`, COM (apartment threaded), window, loop.
  - `Sender::send` boxes the event and posts it as `WM_APP + 1`. `window::run` takes that message out of `GetMessageW` and calls `App::handle` itself. If it ever reaches the window procedure (a modal loop), drop the box and log a warning.
  - The window procedure only translates messages to events. `WM_CLOSE` sends `Quit`.
  - `--quit` finds the `FrameBar` window and posts `WM_CLOSE`.
  - The log rotates at start: over 1 MB, `frame.log` replaces `frame.old.log`. The panic hook logs the message and location; release builds abort.
- [x] **Step 5: Run** `cargo build --release; pwsh tests/win/lifecycle.ps1`. Expected: 4 × `PASS`.
- [x] **Step 6: Commit** `add process lifecycle and logging`.

### Task 2: Settings file

**Files:** Create `src/config.rs`. Modify `src/app.rs`.

**Interfaces:**
- Produces:
  - `Config { monitor: String, scene: SceneChoice, size: SizeChoice, hide_windows_taskbar: Option<bool>, pinned: Vec<Pin> }`, `Pin { name: String, path: String }`
  - `SceneChoice { Auto, Sky, Dune, Tide, Ember }`, `SizeChoice { Auto, Compact, Regular, Large }`, lower case in the file
  - `Loaded { config: Config, problem: Option<String>, may_save: bool }`
  - `config::parse(text: &str) -> Result<Config, String>`, `config::load(dir: &Path) -> Loaded`, `config::save(dir: &Path, c: &Config) -> io::Result<()>`
- File: `config.toml`. Every field is optional. `hide_windows_taskbar` absent means "not asked yet".

- [x] **Step 1: Write the failing tests** in `src/config.rs`:

```rust
#[test] fn empty_file_gives_defaults() {
    let c = parse("").unwrap();
    assert_eq!((c.monitor.as_str(), c.scene, c.size, c.hide_windows_taskbar), ("primary", SceneChoice::Auto, SizeChoice::Auto, None));
    assert_eq!(c.pinned.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["File Explorer", "Microsoft Edge", "Terminal", "Notepad", "Settings"]);
}
#[test] fn an_empty_pin_list_is_respected() { assert!(parse("pinned = []").unwrap().pinned.is_empty()); }
#[test] fn a_byte_order_mark_is_ignored() { assert_eq!(parse("\u{feff}scene = \"tide\"").unwrap().scene, SceneChoice::Tide); }
#[test] fn unknown_scene_is_an_error_that_names_it() { assert!(parse("scene = \"blue\"").unwrap_err().contains("blue")); }
#[test] fn save_then_load_is_the_same() { /* temp dir; Config with every field changed; assert_eq!(load(dir).config, c) */ }
#[test] fn a_broken_file_is_kept() {
    // write "scene = " to config.toml in a temp dir
    // let l = load(dir): config == Config::default(), problem.is_some(), !l.may_save
    // the file still reads "scene = "
}
#[test] fn a_missing_file_may_be_saved() { /* load(empty dir): problem None, may_save true */ }
```

- [x] **Step 2: Run** `cargo test config`. Expected: does not compile, `parse` missing.
- [x] **Step 3: Implement.** `save` writes `config.toml.tmp` and renames it over the old file. Default pins:

| Name | Path |
| --- | --- |
| File Explorer | `C:\Windows\explorer.exe` |
| Microsoft Edge | `shell:AppsFolder\MSEdge` |
| Terminal | `shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App` |
| Notepad | `shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App` |
| Settings | `shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel` |

- [x] **Step 4: Run** `cargo test config`. Expected: 7 passed. Load it in `App`; log `problem` as a warning.
- [x] **Step 5: Commit** `add settings file`.

### Task 3: Tokens and layout

**Files:** Create `src/ui/mod.rs`, `src/ui/tokens.rs`, `src/ui/layout.rs`

**Interfaces:**
- Consumes: `SceneChoice`, `SizeChoice`
- Produces:
  - `tokens::Rgb([u8; 3])`; `tokens::Palette { glow: Rgb }`; `tokens::palette(SceneChoice, windows_is_light: bool) -> Palette` (`Auto`: Sky when light, Ember when dark)
  - `tokens::Metrics { bar, key_w, key_h, icon: f32 }`, `tokens::metrics(SizeChoice, effective_height: f32) -> Metrics`
  - constants named after `tokens.json`: `KEY_RADIUS 11`, `KEY_GAP 6`, `BAR_RADIUS 24`, `JOINT 22`, `SIDE_PADDING 13`, `SIDE_GROUP_MVP 72`, `SIDE_INNER 9`, `HAIRLINE 0.8`, `HAIRLINE_ALPHA 0.34`, `CORNER_N 2.549`
  - `layout::RectI { x, y, w, h: i32 }`
  - `layout::Layout { scale: f32, w: i32, h: i32, pad: i32, joint: i32, body: RectI, keys: Vec<RectI>, icon: i32, left: RectI, right: RectI }`, all relative to the window
  - `Layout::new(monitor_w: i32, scale: f32, m: Metrics, keys: usize) -> Layout`, `Layout::key_at(&self, x: i32, y: i32) -> Option<usize>`, `Layout::icon_rect(&self, key: usize) -> RectI`

The window is the bar body plus a joint on each side, plus `pad = ceil(0.8 × scale)` rows above for the hairline. In this phase the side groups are 72 wide (clock, battery), so each side of the keys is 13 + 72 + 9 = 94. The body may use the monitor width minus 48; pins that do not fit are left out, last first, and `App` logs how many.

- [x] **Step 1: Write the failing tests:**

```rust
#[test] fn regular_bar_at_100_percent() {
    let l = Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), 5);
    assert_eq!((l.w, l.h, l.pad, l.joint), (496, 57, 1, 22));
    assert_eq!(l.body, RectI { x: 22, y: 1, w: 452, h: 56 });
    assert_eq!(l.keys[0], RectI { x: 116, y: 7, w: 48, h: 44 });
    assert_eq!(l.keys[4].x, 332);
    assert_eq!(l.icon_rect(0), RectI { x: 125, y: 14, w: 30, h: 30 });
}
#[test] fn regular_bar_at_125_percent() {
    let l = Layout::new(1920, 1.25, metrics(SizeChoice::Auto, 864.0), 5);
    assert_eq!((l.w, l.h, l.pad, l.joint), (624, 71, 1, 28));
    assert_eq!(l.keys[0], RectI { x: 146, y: 8, w: 60, h: 55 });
    assert_eq!(l.keys[1].x, 214);
    assert_eq!(l.icon, 38);
}
#[test] fn keys_that_do_not_fit_are_left_out() {
    assert_eq!(Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), 99).keys.len(), 31);
    assert_eq!(Layout::new(1920, 1.25, metrics(SizeChoice::Auto, 864.0), 99).keys.len(), 24);
}
#[test] fn no_keys_is_fine() { assert_eq!(Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), 0).body.w, 188); }
#[test] fn size_follows_effective_height() {
    for (h, bar) in [(799.0, 48.0), (800.0, 56.0), (1299.0, 56.0), (1300.0, 64.0)] { assert_eq!(metrics(SizeChoice::Auto, h).bar, bar); }
    assert_eq!(metrics(SizeChoice::Large, 700.0).bar, 64.0);
}
#[test] fn gaps_between_keys_hit_nothing() {
    let l = Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), 5);
    assert_eq!((l.key_at(116, 7), l.key_at(163, 50), l.key_at(164, 20), l.key_at(116, 6)), (Some(0), Some(0), None, None));
}
#[test] fn constants_match_the_design_file() { /* serde_json over docs/design/tokens.json: every constant above, the three sizes, and glow of all four scenes */ }
```

- [x] **Step 2: Run** `cargo test ui`. Expected: does not compile.
- [x] **Step 3: Implement.** Round each size once with `(v * scale).round()`, then add integers. Centre with integer division.
- [x] **Step 4: Run** `cargo test ui`. Expected: 7 passed.
- [x] **Step 5: Commit** `add tokens and bar layout`.

### Task 4: Shapes

**Files:** Create `src/ui/raster.rs`

**Interfaces:**
- Consumes: `Layout`, `RectI`, `Rgb`, token constants
- Produces:
  - `Image { w: i32, h: i32, px: Vec<u8> }`, premultiplied BGRA, with `Image::at(x, y) -> [u8; 4]`
  - `raster::bar(&Layout) -> Image`, `raster::key(&Layout, hover: bool) -> Image`
  - `raster::strip(scale: f32, glow: Rgb) -> Image` (running light: 28 × 1.2 px, offset 1, fading over 3)
  - `raster::battery(scale: f32, percent: u8) -> Image` (20 × 20 box)
  - `raster::region(&Image) -> Vec<RectI>` (rows with any alpha, equal neighbours merged)
  - `raster::premultiply(px: &mut [u8])`

Distances are not obvious from the signatures, so they are fixed here. Black is `clamp(0.5 - d, 0, 1)`; the hairline is white at `0.34 × clamp(0.5 + 0.8 × scale - d, 0, 1) × (1 - black)`.

```rust
/// Signed distance to a rounded rectangle whose corners are superellipses. Negative is inside.
fn rounded(x: f32, y: f32, r: &RectF, rad: f32) -> f32 {
    let (qx, qy) = ((x - r.cx).abs() - r.hw + rad, (y - r.cy).abs() - r.hh + rad);
    if qx <= 0.0 || qy <= 0.0 { return qx.max(qy) - rad; }
    let (u, v) = (qx / rad, qy / rad);
    let f = (u.powf(N) + v.powf(N)).powf(1.0 / N);
    let grad = ((u / f).powf(N - 1.0)).hypot((v / f).powf(N - 1.0));
    (f - 1.0) * rad / grad
}
/// Bar: the body, extended 100 px below the screen so it has no bottom edge, joined with two concave corners.
/// Left joint, for x < joint and y >= h - joint: joint - hypot(x, y - (h - joint)). Mirror it on the right. Take the minimum.
```

- [x] **Step 1: Write the failing tests** (`L` is the five-key layout at 100%):

```rust
#[test] fn bar_is_black_down_to_the_screen_edge() { let b = bar(&L); assert_eq!((b.at(248, 56), b.at(248, 1)), ([0, 0, 0, 255], [0, 0, 0, 255])); }
#[test] fn hairline_sits_just_outside() { assert_eq!(bar(&L).at(248, 0), [69, 69, 69, 69]); }
#[test] fn joints_curve_into_the_edge() { let b = bar(&L); assert_eq!((b.at(21, 56), b.at(0, 40)), ([0, 0, 0, 255], [0, 0, 0, 0])); }
#[test] fn left_and_right_mirror() { let b = bar(&L); for y in 0..b.h { for x in 0..b.w { assert_eq!(b.at(x, y), b.at(b.w - 1 - x, y)); } } }
#[test] fn corners_are_squarer_than_a_circle() {
    // 24 px corner: the edge crosses the diagonal 18.29 from the corner's centre; a circle would cross at 16.97
    let r = RectF { cx: 50.0, cy: 50.0, hw: 50.0, hh: 50.0 };
    assert!(rounded(24.0 - 18.2, 24.0 - 18.2, &r, 24.0) < 0.0 && rounded(24.0 - 18.4, 24.0 - 18.4, &r, 24.0) > 0.0);
}
#[test] fn key_gradient_passes_through_its_middle_stop() { let p = key(&L, false).at(24, 26); for (a, b) in p.iter().zip([0x22u8, 0x1F, 0x1D, 255]) { assert!(a.abs_diff(b) <= 1); } }
#[test] fn region_covers_exactly_what_is_visible() { /* every pixel with alpha > 0 is inside a rect; every rect row starts and ends on one; fewer than 60 rects */ }
#[test] fn battery_level_fills_left_to_right() { /* scale 5: level box x 18..70, y 39..61; at 50% (30, 50) is opaque and (60, 50) is clear; at 100% both are opaque */ }
#[test] fn straight_alpha_is_premultiplied_once() {
    let mut a = [200, 100, 50, 128]; premultiply(&mut a); assert_eq!(a, [100, 50, 25, 128]);
    let mut b = [100, 50, 25, 128]; premultiply(&mut b); assert_eq!(b, [100, 50, 25, 128]);
}
```

- [x] **Step 2: Run** `cargo test raster`. Expected: does not compile.
- [x] **Step 3: Implement.**
  - Key: corner 11, gradient from `tokens.json` (`key.gradient`, `key.hover`), and the first 0.5 px row lightened with white at 20%.
  - Battery, in a 20 × 20 box, white: outline 14 × 8 at (1.8, 6) with a 1.6 stroke; tip a 1.6 line from (18.2, 8.6) to (18.2, 11.4); level from (3.6, 7.8), 4.4 high, 10.4 wide at 100%.
  - `premultiply` acts only if some colour byte is greater than its alpha.
- [x] **Step 4: Run** `cargo test raster`. Expected: 9 passed.
- [x] **Step 5: Commit** `draw bar, keys, light and battery`.

### Task 5: The bar on the screen

**Files:** Create `src/platform/monitor.rs`, `src/ui/scene/mod.rs`, `src/ui/scene/gfx.rs`, `tests/win/place.ps1`, `tests/win/look.ps1`. Modify `window.rs`, `app.rs`, `main.rs`.

**Interfaces:**
- Consumes: `Layout`, `raster::*`, `Sender`
- Produces:
  - `monitor::Monitor { id: String, rect: RECT, dpi: u32, primary: bool }`, `monitor::list() -> Vec<Monitor>`, `monitor::choose<'a>(all: &'a [Monitor], wanted: &str) -> Option<&'a Monitor>`
  - `scene::Gfx::new() -> Result<Gfx>` (compositor, WARP device, fonts)
  - `scene::Scene::new(g: &Gfx, bar: HWND, l: &Layout, p: &Palette) -> Result<Scene>` (bar and plain keys; dropping it removes everything)
  - `window::place(bar: HWND, l: &Layout, screen: &RECT, bottom: i32)`: centred on the monitor, sets the region from `raster::region`, topmost, not activated
  - `Event::DisplayChanged`, `Event::DisplaySettled`; `App::rebuild(&mut self) -> Result<()>`

`id` is the device interface path from `EnumDisplayDevicesW` with `EDD_GET_DEVICE_INTERFACE_NAME`. The log lists every monitor's id at start, so it can be copied into the settings.

- [x] **Step 1: Write the failing tests** in `monitor.rs`: `choose` returns the primary for `"primary"`; the match for a known id; the primary for an id that is not connected; `None` for an empty list.
- [x] **Step 2: Run** `cargo test monitor`. Expected: does not compile. Implement `list` and `choose`. Run again: 4 passed.
- [x] **Step 3: Write `tests/win/place.ps1`.** For each connected monitor, start Frame with that id in a fresh `FRAME_HOME`, five pins and `hide_windows_taskbar = false`, and check:
  - window size is 496 × 57 at 100% and 624 × 71 at 125%, centred within 1 px
  - the foreground window is the same before and after start
  - `WindowFromPoint` is the bar on a key, and is not the bar 10 px above it or in the empty corner of a joint
- [x] **Step 4: Implement** `Gfx`, `Scene`, `place` and `App::rebuild` (scene, region and position from the current monitor list). Techniques from the spike: `ICompositorDesktopInterop`, `WS_EX_NOREDIRECTIONBITMAP`, WARP uploads, `DwmFlush` after the first show. Log `visible_ms` measured from process creation. The dispatcher queue must exist before the compositor.
- [x] **Step 5: Display changes.** `WM_DISPLAYCHANGE` and `WM_DPICHANGED` send `DisplayChanged`: hide the bar, restart a 300 ms one-shot timer, then `DisplaySettled` rebuilds and shows. No monitors: stay hidden and wait for the next change. If any scene call fails, log it, rebuild `Gfx` and `Scene` once, and quit with code 1 if that also fails.
- [x] **Step 6: Run** `pwsh tests/win/place.ps1`. Expected: all `PASS` on both monitors.
- [x] **Step 7: Write and run `tests/win/look.ps1`.** It shows a borderless topmost window filled with a wallpaper from `docs/design/wallpapers` on one monitor, starts Frame above it, captures that monitor and saves a crop at 400%. Compare Sky, Ember and a plain `#151416` ground with `docs/design/frame-native.png` and the canvas: joints seamless, hairline visible on the dark ground, corners slightly square.
- [x] **Step 8: Commit** `show the bar on the chosen monitor`.

### Task 6: Icons

**Files:** Create `src/platform/icons.rs`. Modify `scene/mod.rs`, `app.rs`.

**Interfaces:**
- Consumes: `Sender`, `Pin`, `raster::premultiply`
- Produces:
  - `icons::load(pins: Vec<Pin>, px: i32, dir: PathBuf, generation: u32, to: Sender)`: one worker thread that ends when done
  - `Event::Icon { generation: u32, key: usize, result: Result<Vec<u8>, String> }`
  - `icons::read_cached(dir: &Path, path: &str, px: i32) -> Option<Vec<u8>>`, `icons::write_cached(dir: &Path, path: &str, px: i32, bits: &[u8]) -> io::Result<()>`
  - `Scene::set_icon(&mut self, key: usize, bits: &[u8]) -> Result<()>`, `Scene::set_missing(&mut self, key: usize, name: &str) -> Result<()>`

The worker first sends every cached icon, then asks the shell for each one and sends it again only if it differs, updating the cache. So a changed icon fixes itself without expiry rules. `App` ignores events from an older `generation` (the scale changed meanwhile).

- [x] **Step 1: Write the failing tests:** a written icon reads back the same; a file of the wrong length returns `None`; the same path at 30 and 38 px gives two files; two paths that differ only in case share one file.
- [x] **Step 2: Run** `cargo test icons`. Expected: does not compile. Implement the cache: `data/icons/{fnv1a64 of the lower-case path, hex}-{px}.bgra`, raw bytes, written to a temporary name and renamed. Run again: 4 passed.
- [x] **Step 3: Implement** loading with `IShellItemImageFactory` at exactly `px` and `SIIGBF_ICONONLY`, premultiply, and place at `icon_rect`. When the shell cannot find the item, `set_missing` shows the first letter of the name, 14 / 600, at 40% opacity.
- [x] **Step 4: Check** with a config that has five good pins and one with path `C:\nowhere\gone.exe`, name `Gone`. Expected in the log: five icons, one warning naming the path. On screen: a dimmed `G`. Start twice: `icons_ms` in the log is under 100 the second time.
- [x] **Step 5: Commit** `show app icons from the shell with a cache`.

### Task 7: Hover, press, launch

**Files:** Create `src/model/mod.rs`, `src/model/pointer.rs`, `src/platform/launch.rs`, `tests/win/click.ps1`. Modify `window.rs`, `app.rs`, `scene/mod.rs`.

**Interfaces:**
- Consumes: `Layout::key_at`, `Sender`
- Produces:
  - `pointer::Input { Move(Option<usize>), Leave, Down(Option<usize>), Up(Option<usize>), Cancel }`
  - `pointer::Look { Normal, Hover, Pressed }`
  - `Pointer::on(&mut self, i: Input, at_ms: u32) -> Option<usize>` (the key to launch), `Pointer::look(&self, key: usize) -> Look`
  - `launch::start(key: usize, path: String, to: Sender)` on its own thread; `Event::Launched { key: usize, error: Option<String> }`
  - `Scene::set_look(&mut self, key: usize, l: Look) -> Result<()>`, `Scene::set_light(&mut self, key: usize, on: bool) -> Result<()>`, `Scene::set_dimmed(&mut self, key: usize, on: bool) -> Result<()>`

- [x] **Step 1: Write the failing tests:**

```rust
fn click(p: &mut Pointer, k: usize, t: u32) -> Option<usize> { p.on(Input::Down(Some(k)), t); p.on(Input::Up(Some(k)), t + 50) }
#[test] fn launches_on_release() { let mut p = Pointer::default(); assert_eq!(p.on(Input::Down(Some(2)), 0), None); assert_eq!(p.look(2), Look::Pressed); assert_eq!(p.on(Input::Up(Some(2)), 50), Some(2)); assert_eq!(p.look(2), Look::Hover); }
#[test] fn sliding_off_cancels() { let mut p = Pointer::default(); p.on(Input::Down(Some(2)), 0); p.on(Input::Move(Some(3)), 10); assert_eq!((p.look(2), p.look(3)), (Look::Normal, Look::Normal)); assert_eq!(p.on(Input::Up(Some(3)), 20), None); }
#[test] fn sliding_back_presses_again() { let mut p = Pointer::default(); p.on(Input::Down(Some(2)), 0); p.on(Input::Move(None), 10); p.on(Input::Move(Some(2)), 20); assert_eq!(p.look(2), Look::Pressed); }
#[test] fn a_double_click_counts_once() { let mut p = Pointer::default(); assert_eq!((click(&mut p, 1, 0), click(&mut p, 1, 200), click(&mut p, 1, 700)), (Some(1), None, Some(1))); }
#[test] fn two_apps_in_a_row_both_launch() { let mut p = Pointer::default(); assert_eq!((click(&mut p, 1, 0), click(&mut p, 2, 200)), (Some(1), Some(2))); }
#[test] fn the_clock_may_wrap() { let mut p = Pointer::default(); assert_eq!((click(&mut p, 1, u32::MAX - 60), click(&mut p, 1, 100)), (Some(1), None)); }
#[test] fn losing_capture_launches_nothing() { let mut p = Pointer::default(); p.on(Input::Down(Some(2)), 0); p.on(Input::Cancel, 10); assert_eq!(p.look(2), Look::Normal); assert_eq!(p.on(Input::Up(Some(2)), 20), None); }
```

The 400 ms guard compares release times, with wrapping subtraction.

- [x] **Step 2: Run** `cargo test pointer`. Expected: does not compile. Implement `Pointer`. Run again: 7 passed.
- [x] **Step 3: Wire the mouse.** The window procedure sends `Event::Mouse { kind, x, y, at: u32 }` with `GetMessageTime`; `App` turns positions into keys. Use `TrackMouseEvent` for leave and `SetCapture` on press. `WM_CAPTURECHANGED` and every `DisplayChanged` give `Input::Cancel`. Middle click and Shift + click behave like a click in this phase.
- [x] **Step 4: Show it.** Hover swaps the key image over 120 ms. Pressed moves key and icon down 1 px at once. With Windows animations off (`SPI_GETCLIENTAREAANIMATION`), swap at once.
- [x] **Step 5: Launch** with `ShellExecuteExW` (`SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI`) on a thread with COM. The light under the key comes on at the click and fades over 180 ms after 8 s, by a one-shot timer. On error: light off at once, key dimmed to 40%, warning in the log. A later success removes the dimming.
- [x] **Step 6: Write and run `tests/win/click.ps1`** (own `FRAME_HOME`; pins are Character Map and `C:\nowhere\gone.exe`). Expected, all `PASS`:
  - moving over a key does not change the foreground window
  - pressing without releasing starts nothing and leaves the foreground window alone
  - a click starts exactly one `charmap`, and it becomes the foreground window
  - a click on the missing app shows no dialog, and Character Map can still be launched
- [x] **Step 7: Commit** `launch pinned apps`. If the launched app does not come to the front, record what was tried in TD-1 before moving on; Phase 2 depends on it.

### Task 8: Reserved space and full screen

**Files:** Create `src/platform/appbar.rs`, `tests/win/space.ps1`. Modify `window.rs`, `app.rs`.

**Interfaces:**
- Produces:
  - `AppBar::register(bar: HWND, screen: RECT, height: i32) -> AppBar`, `AppBar::update(&mut self, screen: RECT, height: i32) -> i32` (bottom of the space granted); dropping it removes the reservation
  - `Event::AppBar { code: u32, on: bool }`, `Event::ShellRestarted`
  - `appbar::covers(window: &RECT, monitor: &RECT) -> bool`

`height` is the bar without the hairline row. With `hide_windows_taskbar = true` the bar always sits on the monitor's bottom edge. Otherwise it sits at the bottom of the space granted, above the Windows taskbar.

- [x] **Step 1: Write the failing test** for `covers`: true for equal rects and for one 8 px larger on every side; false for a maximized window that stops 56 px short, and for a full-screen window on the other monitor. Implement it. Run `cargo test appbar`: 1 passed.
- [x] **Step 2: Implement.** `ABN_POSCHANGED` calls `update` and places the bar again. On `ABN_FULLSCREENAPP`, hide the bar if the foreground window covers **its** monitor; show it again when the notice ends. `ShellRestarted` comes from the registered message `TaskbarCreated` and registers again.
- [x] **Step 3: Write and run `tests/win/space.ps1`** on each monitor. Expected, all `PASS`:
  - the work area shrinks by exactly 56 px (100%) or 70 px (125%), and is back to its first value after `--quit`
  - a borderless test window covering the monitor hides the bar within 500 ms; closing it brings the bar back
  - the same window on the other monitor leaves the bar visible
  - after killing Frame, record whether the work area recovers by itself, and write the answer in ARCHITECTURE.md, "Lifecycle and recovery"
- [x] **Step 4: Commit** `reserve space and step aside for full screen`.

### Task 9: Sharing the edge with the Windows taskbar

**Files:** Create `src/platform/taskbar.rs`, `tests/win/taskbar.ps1`. Modify `main.rs`, `app.rs`, `window.rs`.

**Interfaces:**
- Consumes: `Home`, `Config`, `config::save`, `Loaded::may_save`
- Produces:
  - `taskbar::original(note: Option<&str>, current: u32) -> u32`
  - `AutoHide::start(note: PathBuf) -> AutoHide` (works on its own thread), `AutoHide::finish(self)` (waits for that thread, then restores), `taskbar::restore_from_note(note: &Path)`
  - `Guard::new(bar: HWND, screen: RECT, scale: f32) -> Result<Guard>` (strip and hook; dropping it removes both)

- [x] **Step 1: Write the failing test** for `original`: note `"0"` with current 1 gives 0; note `"1"` with current 0 gives 1; no note gives the current value; an unreadable note gives the current value. Implement. Run `cargo test taskbar`: 1 passed.
- [x] **Step 2: Implement `AutoHide`.** Write the note (`data/taskbar.txt`) **before** changing the setting. Restore puts the value back, then deletes the note. The bar is already visible when this starts.
- [x] **Step 3: Implement `Guard`.** A 2 px strip (class `FrameEdge`) across the monitor's bottom edge, directly below the bar in the stacking order, and an `EVENT_OBJECT_LOCATIONCHANGE` hook on the taskbar's process that puts both back on top once the taskbar has slid away. Create it only when auto-hide is on. It hides with the bar for full screen.
- [x] **Step 4: Ask once.** If `hide_windows_taskbar` is absent and `may_save` is true, show a Yes/No message box before the bar is created, then save the answer. Title `Frame`. Text, exactly:

> Hide the Windows taskbar while Frame is running?
>
> Frame sits on the bottom edge of the screen, where the Windows taskbar is. Choose Yes to let the Windows taskbar hide itself. Frame puts your setting back when it quits.
>
> Choose No to keep both. Frame will sit above it.

- [x] **Step 5: Every way out.** `Quit` calls `finish`. `WM_ENDSESSION` with a true `wParam` calls `restore_from_note` inside the window procedure, because Windows may end the process as soon as it returns. `ShellRestarted` creates the guard again.
- [x] **Step 6: Write and run `tests/win/taskbar.ps1`,** building on `prototypes/phase0/selfhide-test.ps1`. Expected, all `PASS`:
  - the setting turns on while running and is restored by `--quit`
  - after a kill it stays on; the next run plus `--quit` restores the first value
  - sending `WM_ENDSESSION` to the bar restores it
  - 8 s after start, the mouse at the bottom edge, on and beside the bar, does not raise the taskbar
  - with `hide_windows_taskbar = false`, the setting never changes and the bar sits above the taskbar
- [ ] **Step 7: Check with the owner present** (Windows key done by script; a real Explorer restart is open)**:** press the Windows key while Frame runs. The Windows taskbar should appear, and Frame should be back on top after it hides. Restart Explorer once: the bar, the reserved space and the guard come back. Record both in TD-7.
- [x] **Step 8: Commit** `share the screen edge with the Windows taskbar`.

### Task 10: Clock and battery

**Files:** Create `src/platform/status.rs`, `src/model/clock.rs`, `assets/InterVariable.ttf`, `assets/Inter-LICENSE.txt`. Modify `scene/gfx.rs`, `scene/mod.rs`, `app.rs`, `window.rs`.

**Interfaces:**
- Produces:
  - `clock::ms_to_next_minute(second: u16, ms: u16) -> u32`
  - `status::time_text() -> String`, `status::battery() -> Option<u8>`
  - `Gfx::text(&self, text: &str, size: f32, weight: f32, tracking_em: f32, max_w: i32) -> Result<TextSurface>`, where `TextSurface { brush: CompositionSurfaceBrush, w: i32, h: i32 }`
  - `Scene::set_clock(&mut self, text: &str) -> Result<()>`, `Scene::set_battery(&mut self, percent: Option<u8>) -> Result<()>`
  - `Event::Minute`, `Event::PowerChanged`

- [x] **Step 1: Font.** Ask the owner before downloading `Inter-4.1.zip` (SIL Open Font License) from `github.com/rsms/inter/releases`. Take only `InterVariable.ttf` and `LICENSE.txt`.
- [x] **Step 2: Write the failing test:** `ms_to_next_minute(0, 0) == 60_020`, `(59, 990) == 30`, `(30, 500) == 29_520`. The extra 20 ms stops the timer from firing just before the change. Implement. Run `cargo test clock`: 1 passed.
- [x] **Step 3: Text.** Load the font from memory (`CreateInMemoryFontFileLoader`), axes `wght` 600 and automatic `opsz`, tabular figures, tracking -0.006 em, size 14 × scale, white, greyscale antialiasing. If Inter fails to load, log it and use Segoe UI Variable Text. Use this for the letters in Task 6 too.
- [x] **Step 4: Clock.** `GetTimeFormatEx` with the user's locale and `TIME_NOSECONDS | TIME_NOTIMEMARKER`, left aligned in `layout.left`. One-shot timer to the next minute. Read again on `WM_TIMECHANGE`, `WM_SETTINGCHANGE` and wake from sleep.
- [x] **Step 5: Battery.** Glyph, 6 px, then the number with `%`, right aligned in `layout.right`. Update from `RegisterPowerSettingNotification` (`GUID_BATTERY_PERCENTAGE_REMAINING`). No battery: show nothing and keep the space, so the keys stay centred.
- [x] **Step 6: Check.** The minute changes within 1 s of the Windows clock. The percentage equals `(Get-CimInstance Win32_Battery).EstimatedChargeRemaining` within 1. Run `look.ps1` at 100% and 125%: digits sharp, `100%` and `12:59` fit in 72 px. Measure private working set with and without Inter; if Inter costs more than 5 MB, stop and report before going on.
- [x] **Step 7: Commit** `add clock and battery`.

### Task 11: Measure and close the phase

**Files:** Create `tests/win/bench.ps1`, `tests/win/latency.ps1`. Modify `docs/PERFORMANCE_BUDGET.md`, `ROADMAP.md`, `ARCHITECTURE.md`, `TECHNICAL_DECISIONS.md`.

- [x] **Step 1: `bench.ps1`,** from `prototypes/phase0/frame-bench.ps1`: seven launches with a warm icon cache; median `visible_ms` and `icons_ms`; then 60 s idle and 20 s measured: private working set, commit, threads, CPU. Expected: inside every budget in Global Constraints.
- [x] **Step 2: `latency.ps1`:** 20 times, move the mouse from the desktop onto a key and poll one pixel of the key until it changes. Report median and worst, and the cost of one poll. Target: median within two frames of that monitor (33 ms at 60 Hz, 14 ms at 144 Hz) plus one poll.
- [x] **Step 3: Sizes.** Run `look.ps1` with `size = "compact"` and `"large"`. Show both to the owner; they are proposals in the spec.
- [ ] **Step 4: With the owner:** unplug and reconnect the second display; change its scale from 100% to 125% and back; sleep and wake. The bar is on the chosen monitor, at the right size, with no stuck key.
- [x] **Step 5: Run every script in `tests/win` once more,** then go through the exit criteria in ROADMAP.md one by one and write the result beside each. Anything not checked is written as not checked.
- [x] **Step 6: Commit** `record phase 1 measurements`.

## For the owner to confirm

1. The first commit on `main` holds the existing `docs/` and `prototypes/`; work then happens on branch `phase-1`.
2. Clock and battery are in Phase 1, display only.
3. Default pins are File Explorer, Edge, Terminal, Notepad and Settings. Others are added in `config.toml`.
4. Inter 4.1 may be downloaded from GitHub (Task 10).
5. A Windows message box asks about the taskbar on first run. A designed one can replace it when panels exist.
