# Technical decisions

Each claim is marked **measured** (on this PC), **documented** (by Microsoft), **inferred**, or **untested**.

## TD-1: UI stack

**Status: decided 2026-12-29.** No UI framework. Win32 window, Windows.UI.Composition for the scene, Direct2D and DirectWrite for icons and text, through the `windows` crate.

| | Native composition | Slint 1.19 | egui 0.38 |
| --- | --- | --- | --- |
| Blurred glass, custom corners | Yes, measured | No: transparent but sharp, measured | No: transparent but sharp, measured |
| Idle private memory | 5 MB | 2 to 24 MB | 29 MB |
| Idle CPU over 20 s | 0 ms | 0 to 31 ms | 47 ms |
| Animation | Runs inside DWM, no repaint by us | App redraws each frame | App redraws each frame |
| Crates | 18 | 234 | 98 |
| Ready-made controls and text input | None | Good | Good |
| Accessibility | Written by us | Built in | Built in |
| Code for the same bar | About 280 lines, much `unsafe` | 18 lines | 21 lines |

**Why:** the first reason was glass, which only this route drew. Frame is black, so that reason no longer decides it. What remains:

- The bar grows, and the light slides, inside DWM. Our process does no work while it happens (measured in the Frame spike). Slint and egui redraw every frame.
- The hard parts of Frame are already proven on this route: joints, growing by clip, click-through, reserved space.
- It keeps memory low and teaches the most about Windows.

Slint has **not** been tried with the Frame design. It could probably draw a flat black bar with far less code (inferred), but the owner's priority is how fast the app runs, not how fast it is built (2026-12-29), so that does not count in its favour.

**What it costs:** slower development, more `unsafe`, and hand-written layout, hit testing and accessibility. That is reasonable for a bar with one row of icons and poor value for a form-heavy window.

**Limits on this decision:** it covers the taskbar. The launcher needs a real text box, including Vietnamese input, so Phase 3 chooses again between a native edit control and Slint. A Slint window could also sit above a separate native glass window (inferred, untested).

Others considered:

- **windows-reactor** (Microsoft): built on WinUI 3, needs the Windows App Runtime, still described as a preview. Conflicts with "no unnecessary runtime dependencies".
- **windows-composition and windows-canvas** (Microsoft): safe wrappers over this same stack. Version 0.101 has no host backdrop or clipping, which glass needs. Worth revisiting, since adopting them later would remove `unsafe`.
- **Iced, GPUI, Floem:** not prototyped. They draw their own GPU surface like Slint and egui, so the same glass limit is expected (inferred).
- **Tauri and other web views:** excluded by the brief.

## TD-2: Glass

**Status: parked.** Frame Black needs no glass. If glass returns: use the host backdrop brush, enabled with `DWMWA_USE_HOSTBACKDROPBRUSH`.

![Host backdrop, DWM Acrylic, Slint and egui over the same test card](design/glass-comparison.png)

| Method | Result on this PC |
| --- | --- |
| Host backdrop brush | Real blur, any corner radius, works on a window that never activates, correct at 125% and 100%. Measured. |
| DWM Acrylic (`DWMSBT_TRANSIENTWINDOW`) | Flat grey on a window that never activates; only the small system corners. Telling the window it was active did not help in the one form tried. Measured. |
| Mica | Not tried. It shows the wallpaper, not what is behind the bar. |
| `SetWindowCompositionAttribute` | Rejected: undocumented. |

**Untested:** behaviour with transparency effects off, on energy saver, in high contrast, and over full-screen video. Each needs checking if glass returns.

## TD-3: Upload icons with WARP

**Status: proposed.** 5 MB against 31 MB, with pixel-identical output (measured). Icons are drawn once and then composited by DWM on the GPU. Reverse this if text or animation ever needs frequent redrawing.

## TD-4: One crate, one UI thread, no async runtime

**Status: proposed.** Reasons in [ARCHITECTURE.md](ARCHITECTURE.md).

## TD-5: Settings in TOML

**Status: proposed.** One file in `%APPDATA%`, read with `serde` and `toml`, written to a temporary file and then renamed. There is no data to query, so SQLite has nothing to do yet.

## TD-6: Dependencies

**Status: proposed.** `windows`, `serde`, `toml`, `tracing`, `tracing-subscriber`. Anything else needs a reason here.

- `toml_edit` (added 2026-12-30): pinning an app changes the settings file, and must keep the comments a person wrote in it. `toml` cannot do that.
- `windows-core` (named 2026-12-30): already part of `windows`. The code generated for our own COM objects, needed for screen readers, refers to it by name.

## TD-7: Screen space

**Status: decided.** Frame reserves 56 px at the bottom and nothing on the other sides, so maximized windows stop at the bar. To reach the real bottom edge, the Windows taskbar has to auto-hide.

Tested on the second monitor by turning auto-hide on for a few seconds and restoring it (`autohide-test.ps1`):

| Check | Without a guard | With a guard |
| --- | --- | --- |
| Frame reaches the bottom of the screen | Yes | Yes |
| Mouse at the bottom edge | The Windows taskbar slides up over the keys | Nothing happens |
| Which one is on top afterwards | The Windows taskbar, from then on | Frame |

The guard has two parts. An empty window along the bottom edge takes the mouse, so the hidden taskbar never feels it. It is 2 px high, so it blocks almost nothing. A hook on the taskbar's position puts Frame back on top once the taskbar has slid away. It runs on events only.

What follows from this:

- With the guard on, the mouse can no longer call up the Windows taskbar on that monitor. The Windows key does (tested, `winkey.ps1`): the taskbar comes up over Frame, and Frame is back on top once it has gone down.
- Until Frame has its own tray, tray icons are reached through the Windows taskbar.
- If Frame crashes, its windows disappear and the edge works as usual. At worst the taskbar stays on auto-hide, which is still usable.

**Decided 2026-12-29: Frame switches it on and off itself.** It turns auto-hide on when it starts and restores the previous setting when it quits, after asking once on first run. This is a deliberate, narrow exception to "do not hide the Windows taskbar in the MVP": the taskbar still exists, and the setting can be turned off.

Tested, first in the spike and again in the product (`tests/win/taskbar.ps1`):

| Case | Result |
| --- | --- |
| Normal exit | Setting restored |
| Frame killed | Taskbar stays on auto-hide; the mouse at the edge brings it up as usual |
| Next start after a kill | The original setting is read from a note on disk, and restored on exit |
| Signing out or shutting down (`WM_ENDSESSION`) | Setting restored before Windows ends the process |
| 2 px guard, once settled | The mouse at the edge no longer wakes the taskbar |

Two details to respect:

- Write the original setting to disk **before** changing it. After a crash, trust the note over the current state.
- Windows took about 2 s to accept the change and kept the taskbar up for another 2 to 3 s. Do this on the worker thread, and let the bar appear first.

## TD-9: Visual identity

**Status: decided 2026-12-29. Frame, in black, without a border around the screen.** A black bar of backlit keys that sits on the bottom edge and grows out of it, and one scene that recolours everything. An earlier version framed the whole screen with 10 px of black; the owner dropped it because it cost screen space. The glass version stays on the canvas for reference.

It needs no blur, so TD-2 (glass) is parked. TD-3 (software upload) still applies.

Checked with a Rust spike in `prototypes/phase0/frame`:

![Frame running natively on Windows](design/frame-native.png)

| Question | Result |
| --- | --- |
| Can the bar grow smoothly without work on our side? | Yes. The bar window is always as tall as the open launcher and an animated clip shows part of it. DWM runs it; our CPU time did not change while it grew. A window region keeps the hidden part from taking clicks. |
| Are the curved joints seamless? | Yes, at 100% and 125% |
| Can we colour the edge of other apps' windows? | Yes with `DWMWA_BORDER_COLOR`, tested on Character Map. Exactly 1 px and no halo, so the design uses a plain 1 px edge. |
| Can we place other apps' windows with exact gaps? | Yes at 100%, after correcting for invisible borders. At 125%, two windows moved from the other monitor ended 1 to 2 px off, so measure again after the move. |
| Can we reserve space at the bottom? | Yes, with one registered app bar. The work area returned to normal on exit. |

What the spike taught us:

- **The Windows taskbar gets in the way.** Reserved space stacks above it, so with it visible Frame cannot touch the bottom edge. Auto-hide plus a small guard solves this; see TD-7.
- **Windows with a fixed size must not be tiled.** Forcing Character Map to a new width cut off its buttons. Respect each window's minimum and resizable flag.
- **A background process cannot raise another app's window.** It can place one directly below another, which is enough for tiling.
- **Icons are slow**, about 55 ms each from the shell. Load them on the worker thread, show the bar first, and cache them on disk.
- **Some icons have straight alpha** and need premultiplying, or their edges turn white.

Still untested: full-screen apps, the Windows key with Frame running, unplugging a monitor, and colouring windows that draw their own frame.

## TD-8: System tray

**Status: open, needs the owner's decision before Phase 3c.** There is no public way to list other apps' tray icons; `Shell_NotifyIcon` only manages your own.

What Windows 11 offers, looked at on 2026-12-30:

- The registry key `HKCU\Control Panel\NotifyIconSettings` holds a picture and the program file of every tray icon that ever appeared (70 on this PC). Undocumented. It does not say which are there now, and gives no way to click them.
- While the Windows taskbar shows, its tray buttons can be found and pressed through UI Automation. While it hides itself, as it does when Frame runs, they are not there.
- The flyout with the hidden icons is a real window of Windows and does everything. Whether Frame can open it while the taskbar hides itself is not known yet. The first attempt with `Win + B` was inconclusive.

Options: open the real flyout from Frame's arrow (honest, and all functions work, but it looks like Windows); draw our own panel from the registry (looks right, but can only do part of what an icon does); pose as the tray and intercept its messages, as some projects do (undocumented, and could disturb the real taskbar).

## TD-10: Text input in the launcher

**Status: decided 2026-12-30.** An edit control of Windows that is never shown holds the text and has the focus; Frame draws what is in it. Tested in a throwaway program: it takes typing, accented letters, deletion and caret keys although it is invisible and its window has no bitmap. Input methods such as UniKey see an ordinary edit control.

Rejected: a visible edit control, because it cannot be drawn on a composition window without a bitmap and would not match the design; Slint for this one window, because it would add a second way of drawing for a single text field; handling characters ourselves, because it would get input methods wrong.

## Sources

- [SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook)
- [SetForegroundWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow)
- [CreateHostBackdropBrush](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.compositor.createhostbackdropbrush)
- [DWM_SYSTEMBACKDROP_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type)
- [Shell_NotifyIcon](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw)
- [Hidden notification icons, The Old New Thing](https://devblogs.microsoft.com/oldnewthing/20250929-00/?p=111637)
- [App capability declarations](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations)
- [windows-rs](https://github.com/microsoft/windows-rs)
