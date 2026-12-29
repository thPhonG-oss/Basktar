# Phase 2b: Name, Menu and Window List Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Pointing at a key shows the app's name, a right click opens its menu, and a click on an app with several windows lists them.

**Architecture:** One popup window for menu and list, one small window for the name; both are drawn with composition like the bar. What a menu holds and what a key press does is a pure model. The popup takes the focus while it is open, as every Windows menu does, so a click elsewhere or Esc closes it without any global hook. The focus goes back to the window that had it.

**Tech Stack:** as before, plus `toml_edit`, so that pinning an app keeps the comments in a hand-written settings file. The reason goes into TD-6.

**Spec:** [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md) (Name, App menu, Window list, Motion, Input), canvas board "Above a key".

## Global Constraints

Those of [phase 1](2026-12-29-phase-1-visual-taskbar.md#global-constraints) and [phase 2a](2026-12-30-phase-2a-running-apps.md#global-constraints). In addition:

- Window titles are read when the list opens, shown, and forgotten. Never logged, never stored.
- Force close appears only for an app that Windows says hangs, and is never the row under the mouse when the menu opens.
- Nothing is allocated for a popup until it is first opened.

## Review Focus

1. **A right click, then a click outside, on the desktop, or on the bar itself:** the menu closes every time and nothing else happens by accident. (Task 3)
2. **A window that closes while the list is open:** its row goes; choosing never acts on another window. (Task 4)
3. **A very long title, an empty one, one with emoji or right-to-left text:** one line, cut with an ellipsis. (Task 2)
4. **A key at the far end of a full bar, or at 125%:** the menu stays on the screen and still points at its key. (Task 2)
5. **Unpinning an app while it runs, or the last pinned app:** the key moves behind the pins or goes, and the settings file stays valid. (Task 5)

### Task 1: What is in a menu

**Files:** Create `src/model/menu.rs`.

**Interfaces:** `Command { NewWindow, Pin, Unpin, CloseAll, ForceClose, Show(WindowId), CloseOne(WindowId) }`; `Row { Item { text, glyph: Option<Glyph>, command, tone }, Line, Note(String), Window { title, state, command } }`; `Menu { rows, over: Option<usize> }` with `app(pinned, windows: usize, hung) -> Menu`, `list(Vec<(WindowId, String, WindowState)>) -> Menu`, `key(&mut self, Key) -> Option<Command>`, `point(&mut self, Option<usize>)`, `gone(&mut self, WindowId)`.

- [ ] Tests: exact rows for closed, running with one and three windows, pinned and not, hung; arrows skip lines and notes and wrap; Enter chooses, with nothing chosen it does nothing; an empty title shows the app's name; ten rows at most are visible.

### Task 2: Shape and layout

**Files:** Modify `ui/layout.rs`, `ui/raster.rs`, `ui/tokens.rs`, `ui/scene/text.rs`.

- [ ] `PopupLayout::new(rows, width, scale, key_centre, screen)`: body, joints, row rectangles; clamped to the screen with the joint kept. `raster::popup`, `raster::glyph(Plus | Pin | Close)`, `Type::line` with a maximum width and an ellipsis. Tests for each, at 100% and 125%.

### Task 3: The popup window

**Files:** Create `src/platform/popup.rs`, `src/ui/scene/popup.rs`, `tests/win/menu.ps1`. Modify `window.rs`, `app.rs`.

- [ ] Opens on right click, rises 300 ms by a clip, contents fade 160 ms, reduced motion fades 80 ms. Closes on Esc, focus loss, a choice, a second right click, full screen, display change and row change. Test with real clicks.

### Task 4: Window list and close

- [ ] Click on an app with several windows. Close button per row (`WM_CLOSE`, posted). Force close ends the process only if it still hangs at that moment.

### Task 5: Pinning

- [ ] `config::set_pins` with `toml_edit`. Tests: comments and unknown spacing survive; file missing; file broken: the change holds for this run and says so in the log.

### Task 6: Name

- [ ] 400 ms after the mouse rests, at once on the next key; hidden by press, menu, leave. Its window ignores the mouse.

### Task 7: Close

- [ ] All scripts, budgets, docs, review, merge.
