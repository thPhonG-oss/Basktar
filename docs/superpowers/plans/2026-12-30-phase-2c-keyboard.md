# Phase 2c: Keyboard and Screen Reader Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Everything the bar does with the mouse can be done with the keyboard, and a screen reader can read it.

**Architecture:** `Alt + B` is a registered hotkey. It gives the bar the focus on purpose; the bar still never takes it from a click. Where the focus is, and what a key press means, is a pure model. The bar and the popup answer `WM_GETOBJECT` with UI Automation providers that read a snapshot of names and states, so an assistive tool on another thread never touches live state.

**Spec:** [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md) (Light: keyboard focus; Input).

## Global Constraints

Those of the earlier phase 2 plans. In addition: if another program already owns `Alt + B`, say so in the log and go on without it.

## Review Focus

1. **The row changes while the keyboard is on it:** the focus stays on the same app, or moves to the nearest key if that app is gone.
2. **Esc, a click elsewhere, a launched app, full screen:** the focus outline never stays behind.
3. **A screen reader asks while the bar is being rebuilt:** it gets an answer or an error, never a hang or a crash.
4. **Alt + B while a menu is open, and Alt + B twice.**
5. **Text typed into the focused bar** goes nowhere and does nothing.

### Task 1: Focus model

`model/focus.rs`: `Focus::enter(keys, active)`, `press(Key) -> Option<Do>`, `follow(old, new)`; `Do { Click, NewWindow, Menu, Leave }`.

### Task 2: Hotkey and focus

`RegisterHotKey` with `MOD_NOREPEAT`; the bar takes the focus and gives it back; outline 2 px white, 3 px outside the key (drawn by `raster::outline`, radius grown to match). `keys.ps1`.

### Task 3: UI Automation

`platform/access.rs`: toolbar "Frame" with one button per key, `Name` "Firefox, running" and so on, `Invoke` and `ExpandCollapse` (menu); the popup as a menu with items. Events: focus changed, structure changed, menu opened and closed. Check with the UI Automation client in PowerShell.

### Task 4: Close

All scripts, budgets, docs, review, merge. Phase 2 exit criteria in ROADMAP.
