# Phase 2a: Running Apps Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The bar knows which apps are open and which one is in front, shows it with light, and brings windows forward, minimizes and restores them.

**Architecture:** `platform/windows.rs` turns WinEvent hooks into `Change`s. The pure model `model/apps.rs` groups windows into apps, decides what each key shows and what a click means. `App` carries the resulting `Action` out and redraws. The scene keeps its window target and swaps its content, so a change in the row of keys does not flash.

**Tech Stack:** as Phase 1. One more `windows` feature group: `Win32_UI_Shell_PropertiesSystem`, `Win32_Storage_EnhancedStorage`, `Win32_System_Com_StructuredStorage`, `Win32_System_Variant`, `Win32_Storage_Packaging_Appx`.

**Spec:** [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md) (The bar, Light, Motion, Input), [ARCHITECTURE.md](../../ARCHITECTURE.md) (Window tracking), [PRODUCT_SPEC.md](../../PRODUCT_SPEC.md) (Behaviour).

**Next, in 2b and 2c:** tooltip, app menu and window list (they need a drawing first); keyboard and screen reader.

**Checked beforehand on this PC:** a click on a window that never activates may bring another app forward, restore it from minimized, and raise a window that was only just shown. Firefox gives its window an ID of its own (`308046B0AF4A39CB`), so a pin that names an exe must also match by path.

## Global Constraints

All constraints of the [phase 1 plan](2026-12-29-phase-1-visual-taskbar.md#global-constraints) hold. In addition:

- Window titles are never written to the log. They can hold private text.
- Another app's window gets only calls that do not wait for it: `ShowWindowAsync`, `SetForegroundWindow`, `GetWindowTextLengthW` and `InternalGetWindowText`. Never `SendMessage`.
- Handles of other windows are plain numbers that may already be dead. A failed call on one is not an error.
- Idle CPU stays under 16 ms in 20 s with six apps open.

## Review Focus

1. **An app that is slow to show its window, or shows a splash first:** its key does not flicker between apps. (Task 2)
2. **An app that hangs:** Frame keeps responding when its key is clicked. (Task 3)
3. **An elevated app:** it appears with the right icon; if Windows refuses to minimize it, nothing else breaks. (Tasks 1 and 3)
4. **Many windows opening and closing quickly, such as a build with consoles:** the row settles, and no key is left behind. (Task 2)
5. **Clicking a key in the moment its app closes:** nothing wrong comes forward, and the next click launches. (Tasks 1 and 4)

---

### Task 1: The model

**Files:** Create `src/model/apps.rs`.

**Interfaces:**
- `WindowId(pub isize)`; `Window { id: WindowId, ids: Vec<String>, name: String, path: String, minimized: bool }`: `ids` are its identities, best first, compared without case; `name` and `path` are for showing and launching the app if it is not pinned
- `Change { Opened(Window), Closed(WindowId), Front(Option<WindowId>), Minimized(WindowId, bool) }`
- `Apps::new(pins: &[Pin], targets: &[Option<String>]) -> Apps`: `targets[i]` is the exe behind a `shell:AppsFolder` pin, if it has one
- `Apps::on(&mut self, c: Change) -> bool`: true if the row of keys changed
- `Apps::keys(&self) -> impl Iterator<Item = Pin>`: pinned apps in order, then the others, oldest first
- `Light { Off, Running, Minimized, Active }`; `Apps::light(&self, key: usize) -> Light`
- `Action { Launch, Raise(WindowId), Minimize(WindowId) }`; `Apps::click(&self, key: usize) -> Action`

Rules: a window belongs to the first app that shares one of its `ids`. A pin has its application ID (after `shell:AppsFolder\`) and its exe path. A window ID containing `_crx_`, or containing `!` when its process has no ID of its own, is an installed web app: it matches by that ID only, never by path. Clicking an app with several windows raises the one used last; if one of them is in front, the next one in turn. (2b replaces this with the window list.)

- [x] **Step 1: Failing tests,** one each: a pinned exe matches a window that has another ID but the same path; a packaged pin matches by ID; case does not matter; an unknown window adds a key after the pins; closing its last window removes the key; closing a pinned app's last window keeps the key, dark; two windows, one key; unpinned apps keep the order in which they opened; `light` for closed, running, all windows minimized, and in front; when the front window belongs to no app, nothing is active; `click` launches when closed, raises when running, restores when minimized, minimizes when in front with one window, and goes to the next window when in front with two; a web app does not join its browser; `Opened` twice for one window counts once; `Closed` and `Front` for unknown windows change nothing.
- [x] **Step 2: Run** `cargo test apps`: does not compile. **Step 3:** implement. **Step 4:** run again: all pass.
- [x] **Step 5: Commit** `model running apps`.

### Task 2: Tracking windows

**Files:** Create `src/platform/windows.rs`, `tests/win/track.ps1`. Modify `Cargo.toml`, `app.rs`, `platform/mod.rs`.

**Interfaces:**
- `windows::Tracker::start(to: Sender) -> Result<Tracker>` (dropping it removes the hooks), `Tracker::snapshot() -> Vec<Window>`, `windows::describe(id: WindowId) -> Option<Window>` (none if a person could not switch to it), `windows::front() -> Option<WindowId>`, `windows::pin_target(path: &str) -> Option<String>`
- `Event::Window(Notice)`; `Notice { Look(WindowId), Gone(WindowId), Front, Minimized(WindowId, bool) }`

- [x] **Step 1: Write `track.ps1`.** With an own `FRAME_HOME`, `FRAME_LOG=debug`, and Character Map and a test window of our own: opening adds exactly one key, closing removes it, minimizing and restoring are reported, the front app is right, a tool window and an owned dialog add nothing, twenty windows opened and closed within two seconds leave the row as it was, and no title appears in the log.
- [x] **Step 2: Run it:** fails.
- [x] **Step 3: Implement.** Hooks as listed in ARCHITECTURE, out of context, without our own process, registered before the snapshot. The callback does nothing but check `idObject`, `idChild` and post a notice; `describe` runs when the notice is handled. `EVENT_OBJECT_NAMECHANGE` is used only for a visible top-level window without a known app, because some apps set their title late.
- [x] **Step 4:** `App` keeps `Apps`, applies notices, and logs `keys <n> front <key>` at debug level.
- [x] **Step 5: Run** `track.ps1`: all pass. Then `bench.ps1` with six apps open: idle CPU inside the budget.
- [x] **Step 6: Commit** `track open windows`.

### Task 3: Raise, minimize, restore

**Files:** Modify `platform/windows.rs`, `app.rs`. Create `tests/win/switch.ps1`.

**Interfaces:** `windows::raise(id: WindowId)`, `windows::minimize(id: WindowId)`.

- [x] **Step 1: Write `switch.ps1`** with real clicks on Character Map's key: closed → starts and is in front; in front → minimized; minimized → restored and in front; behind another window → in front; double click while closed → in front (the limit found in phase 1); a test window that stops answering → the bar still reacts to hovering within 100 ms while its key is clicked.
- [x] **Step 2: Run it:** fails.
- [x] **Step 3: Implement.** After a launch, the first new window of that app within 8 s is raised, and the launch light becomes the running light. If the person has clicked elsewhere since, leave it behind.
- [x] **Step 4: Run** `switch.ps1` and `click.ps1`: all pass. **Step 5: Commit** `switch between windows`.

### Task 4: Light and a row that changes

**Files:** Modify `ui/raster.rs`, `ui/scene/mod.rs`, `app.rs`, `ui/tokens.rs`.

**Interfaces:**
- `raster::ring(l: &Layout, glow: Rgb, halo: Halo) -> Image` with `RING_PAD` px around the key; `tokens::Palette` gains `halo: Halo { rgb: Rgb, alpha: f32 }`
- `Scene::show(&mut self, g: &Gfx, row: &Row) -> Result<()>` swaps the content behind one window target; `Scene::set_active(&mut self, g: &Gfx, key: Option<usize>) -> Result<()>`; `Scene::set_light(&mut self, g: &Gfx, key: usize, light: Light) -> Result<()>`

- [x] **Step 1: Failing tests:** the ring is `glow` 0.6 px outside the key's edge and clear in the key's middle; the halo fades to under 5% at 13 px; the token test also covers `halo`, `ringWidth`, `haloBlur` and `haloSpread`.
- [x] **Step 2: Implement.** One ring for the bar, under the keys, sliding 180 ms with the shared curve. More than four keys away, or from nothing, it fades. Minimized: the strip at 45%.
- [x] **Step 3:** When the row changes, keep icons already loaded, swap the content at once, and move the window so that the bar stays centred. Never reserve space again for this: the height does not change.
- [x] **Step 4: Check** with `look.ps1`: active, running, minimized and closed keys side by side at 100% and 125%, in Ember and Sky. `bench.ps1`: budgets hold.
- [x] **Step 5: Commit** `light the running and active apps`.

### Task 5: Close

- [x] Run every script in `tests/win`. Update ROADMAP, ARCHITECTURE (edge cases with results), PERFORMANCE_BUDGET and README. Review, fix, merge.
