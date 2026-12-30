# Phase 3b: a bar on every monitor

**Goal:** each monitor has its own bar. The main one keeps the clock, the battery, search and the launcher; the others show keys alone.

**Spec:** "Several monitors" in [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md), "Monitors and DPI" in [ARCHITECTURE.md](../../ARCHITECTURE.md).

**State:** the code comes first, on a branch without a pull request. It is not finished until it has run on two real monitors.

## Decisions

- **A window belongs to the monitor that holds its middle.** Pure arithmetic in `model/apps.rs`, so it needs no monitor to test.
- **Pinned apps are on every bar, others only where they have a window.** The light shows that an app runs, wherever it does. The ring shows only on the bar of the monitor with the window in front.
- **A click on a key means the windows on that monitor.** If the app has none there, it means the others. So a key never starts a second copy of an app that is open elsewhere.
- **`Alt + B` goes to the bar of the monitor the person works on.** `Alt + Space` always opens the launcher on the main bar.
- **One setting,** `every_monitor`, on by default. `monitor` still names the main one.
- **Following a window from one monitor to another:** the end of a drag, `HSHELL_MONITORCHANGED` for `Win + Shift + arrow`, and any window that comes to the front.
- **For tests, `FRAME_SPLIT=1` cuts each monitor in two halves** and treats them as monitors. No space is reserved then, because two bars on one real edge would stack.

## Tasks

1. The model: screens, and lights, clicks and lists per screen.
2. `struct Bar`: everything one bar owns. `App` holds a list of them, the main one first.
3. Side windows: made and removed as monitors come and go. Events say which bar they come from.
4. `tests/win/monitors.ps1`, on halves. All other scripts again.
5. **On two real monitors:** both scales, unplug and plug in, a film on one while working on the other, `Win + Shift + arrow`, the space on both, the Windows taskbar on both. Measure how long the desktop stands still when two bars reserve space: one alone takes about 0.6 s.

## Review focus

- A monitor that disappears while a menu, a name, the launcher or the keyboard is on its bar.
- Events from a window that is gone.
- The mouse going straight from one bar to the other.
- The main monitor changing places with another one.
