# Phase 3a: Launcher Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Type a few letters and open any installed app, from a search key on the bar or `Alt + Space`.

**Architecture:** The launcher is a window of its own that grows out of the bar and takes the focus, like a menu. An edit control of Windows, never visible, holds the text, so input methods work; Frame draws the text, the caret and the results from its state. Ranking is a pure model. The list of installed apps comes from a worker and is kept on disk, so the launcher never waits for it.

**Spec:** [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md) (Panels, Launcher, Motion, Input), canvas "Frame, live". Decisions: TD-10.

**The rest of Phase 3:** 3b, a bar per monitor (needs a second monitor to test). 3c, the tray (needs a decision, TD-8).

## Global Constraints

Those of phases 1 and 2. In addition:

- What a person types is never logged and never stored. What they open is stored only as a list of at most 30 app IDs in `data/recent.txt`.
- From key press to a changed result: within two frames. Opening shows the cached list at once.
- Icons at launcher size are released when it closes. Budget while open: 40 MB private.

## Review Focus

1. **Vietnamese typed with UniKey** (it deletes and retypes letters), and searching without accents: `ghi chu` finds `Ghi chú`. (Tasks 1 and 2)
2. **Typing at once after the shortcut,** before the opening motion ends: no letter is lost. (Task 4)
3. **An app that was just installed or removed.** (Task 2)
4. **A short bar,** with fewer keys than the launcher is wide. (Task 3)
5. **`Alt + Space` pressed twice, or with a menu open, or over a full screen window.** (Task 5)

### Task 1: Search model

`model/search.rs`: `Entry { id, name }`; `fold(&str) -> String` (lower case, no accents); `Search::new(entries, recent)`, `find(&self, text) -> Vec<usize>`, at most 12.

- [ ] Order: whole name; a word that starts with the text; initials (`vsc`); contained. Within a rank: last used first, then shorter names, then the alphabet. Several words must all match. No text: the last used, then the alphabet.

### Task 2: Installed apps and text input

`platform/installed.rs`: `load(dir, to)` sends the cached list at once and the fresh one when it differs. `platform/typing.rs`: the edit control; `Event::Typed { text, caret, selection }`.

### Task 3: Shape

`LauncherLayout::new(bar, results)`: as wide as the bar, at least 640; 308 above it; six columns; field 50 high. `raster::panel`, `raster::glyph(Search)`. The bar's own window stays on top; the launcher covers the bar's hairline.

### Task 4: Search key and launcher window

The first key of the bar. Rises 340 ms, contents fade 160 ms. Arrow keys move over the grid, Enter opens, Esc clears the text and then closes, a click opens. A running app is brought forward instead of started again. Screen reader: a list whose items are told as they are chosen.

### Task 5: Shortcut

`Alt + Space` through `RegisterHotKey`, after asking once. Settings: `alt_space = true`.

### Task 6: Close

New script `launcher.ps1`, all others, budgets, docs, review.
