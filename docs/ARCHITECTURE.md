# Architecture

Status: basis for Phase 1, 2026-12-29. Builds on TD-1 in [TECHNICAL_DECISIONS.md](TECHNICAL_DECISIONS.md).

## Shape

One process, one UI thread, one crate. State lives in a plain Rust model that knows nothing about Windows.

```text
 Windows events ──► platform ──► Event ──► model ──► Change ──► ui ──► DWM draws
 (hooks, messages)  (unsafe)              (pure)               (scene)
                        ▲                    │
                        └──── Command ◄──────┘   launch, activate, minimize
```

```text
src/
  main.rs        startup order and shutdown
  app.rs         owns everything; routes Event -> model -> ui and platform
  model/         pure logic: apps, windows, grouping, click rules. No windows crate.
  platform/      all Win32 and WinRT calls: window, hooks, monitors, icons, launch
  ui/            scene (composition visuals), tokens, taskbar view, hit testing
  config.rs      load, validate and save settings
```

Modules, not crates. `model` can become a crate if it ever needs to be compiled without the rest; until then a boundary that code review can see is enough. The launcher is `app/launcher.rs` with `model/search.rs`, `platform/installed.rs`, `platform/typing.rs` and `ui/scene/launcher.rs`. Quick panel and monitoring get modules when their phase starts.

## Rules

- **`unsafe` stays in `platform` and `ui/scene`.** Everything else is safe Rust.
- **Handles have owners.** Each hook, window and icon handle is wrapped in a type whose `Drop` releases it. An `HWND` belonging to another app is a plain ID that may already be dead.
- **No global mutable state.** `App` is owned by `main`, and the window procedure cannot reach it.
- **Queue, then apply.** Win32 can call the window procedure again while it is still running, so state touched there is unsafe to change. Callbacks and worker threads only post a boxed `Event` to the UI thread's Windows queue; the message loop takes it out and hands it to `App`. The one exception is the end of a Windows session, where the taskbar setting is restored from its note before the procedure returns.
- **No trait layer over Windows.** The model takes events and returns commands, so tests need no mocks.

## Threads

| Thread | Work |
| --- | --- |
| UI | Message loop, hooks, model, scene. Sleeps in `GetMessage` when idle. |
| Worker, started on demand | Launching apps, loading icons and switching taskbar auto-hide, all of which can block for a long time |

Out-of-context hooks deliver events in order, on the thread that registered them, through its message loop ([documented](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook)). That removes the need for locks around window state. There is no async work, so there is no Tokio.

Windows adds threads of its own: the first spike showed 7 to 10 with none created by us, and the Frame spike 16 with its icon worker.

## Window tracking

Take one `EnumWindows` snapshot at startup, after hooks are registered so nothing falls in the gap. It takes about 1 ms, so it happens before the bar is first drawn. Then follow events:

| Need | Event |
| --- | --- |
| Opened, closed | `EVENT_OBJECT_SHOW`, `HIDE`, `DESTROY` |
| Active window | `EVENT_SYSTEM_FOREGROUND` |
| Minimized, restored | `EVENT_SYSTEM_MINIMIZESTART`, `MINIMIZEEND` |
| Virtual desktops, suspended apps | `EVENT_OBJECT_CLOAKED`, `UNCLOAKED` |
| Title | `EVENT_OBJECT_NAMECHANGE`, very noisy: drop anything not already tracked |

A window is shown when it is visible, not cloaked, not a tool window, has no owner, and has a title. `WS_EX_APPWINDOW` overrides the tool and owner rules.

**Measured on this PC:** 248 top-level windows became 6, all real apps. Of the 25 marked visible, 13 were cloaked (including suspended store apps) and 6 were tool windows.

### Identity and grouping

First match wins:

1. Override in the settings file.
2. Application ID set on the window (`SHGetPropertyStoreForWindow`, `System.AppUserModel.ID`).
3. Application ID of the process (`GetApplicationUserModelId`).
4. For `ApplicationFrameWindow`, repeat step 3 with the process of its child `CoreWindow`.
5. Full path of the executable (`QueryFullProcessImageName`).

A window belongs to a key if they share any of these. The one exception is an ID with `!` or `_crx_`, which marks a packaged app or an installed web app: then only the ID counts, or a web app would land on its browser's key. The settings override (1) is not built yet.

For a pin that names an application ID, a worker asks the shell for the executable behind it. That took 180 ms for four pins, too long to wait for at startup.

### Edge cases to test

| Case | State |
| --- | --- |
| Store apps hosted by `ApplicationFrameHost` | Built, **not tested**. The child window can appear late; the title event that follows is used to look again. |
| Browser web apps | Unit tested. Not tried with a real one. |
| Elevated apps | Reading the path should work. If Windows refuses to minimize or raise one, that is logged and nothing else changes. **Not tested.** |
| Hung apps | Tested with a frozen process in front, behind and minimized: the bar answered in about 20 ms. Only calls that do not wait are used. Windows hides a window that hangs and shows a stand-in of class `Ghost`; the app keeps its key, and the stand-in gets none. |
| Reused window handles | A window is dropped on `HIDE` and `DESTROY`, so a reused handle starts as a new window |
| Splash screens and very short windows | Twenty windows in two seconds leave nothing behind. The row changes at most every 30 ms. An empty key waits 400 ms, so a splash screen that closes before the real window opens does not make it blink. |
| Dialogs | Tested. A dialog counts as its owner. Do not use `GA_ROOTOWNER` for that: it stops at owned windows that are not popups, which includes every WinForms dialog. |
| Other virtual desktops | Their windows are cloaked, so they leave the bar until the person returns. **Not tested.** |

### Activation

Windows restricts which process may change the foreground window. A process that received the last input event is one of the allowed cases ([documented](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow)), and a click on the bar should qualify. **Untested** for a window that itself never activates; this is the first thing Phase 2 checks.

Measured: a click on the bar may bring another app forward, restore it, and raise a window that has only just appeared. After a double click Windows leaves a new app behind, because the second click is newer than its start. So Frame raises the first window of an app it launched, unless the person has moved on to something else.

When a foreground event arrives, `GetForegroundWindow` can still name the previous window for a moment. Use the window named in the event. A click asks once more, because by then the answer is settled.

## Bar window

`WS_POPUP` with `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`, `WS_EX_TOPMOST` and `WS_EX_NOREDIRECTIONBITMAP`. The last one skips the normal window bitmap, so only composition draws.

One window per monitor for the bar, plus an invisible 2 px strip on the bottom edge (TD-7). In Phase 1 the window is just the bar, with a region that follows its shape. Panels are windows of their own, so that the bar never has to take the focus for them.

The bar, from back to front: black, keys, light under running apps, one sliding light, icons, text. DWM composes and animates it. Our process only wakes to change a property.

## Launcher

A second window behind the bar's keys, from the top of the panel down to the screen edge. Its region leaves out the solid part of the bar, so the keys stay usable, but covers the bar's hairline, so that the two read as one shape. It opens with one animated clip that starts as the bar and ends as the panel. DWM runs that; the finished picture takes over at the end.

- **Apps** come from the shell folder `AppsFolder`, which is what Start shows. Asking takes most of a second, so the last list is kept in `data\apps.tsv` and shown at once, while a worker asks again. Links to web pages and shortcuts whose program is gone are left out.
- **Which app runs:** an entry matches a key of the bar by its ID, then by its program file. The second only counts for shortcuts without arguments, because several apps may share a program.
- **Typing** goes to an invisible Windows edit control (TD-10). Its messages say only that something changed, never what, so typed text cannot reach the log.
- **The keyboard comes first:** the window takes it before anything is measured or drawn, within about a millisecond, so quick letters do not land in the window from before. If Windows refuses, the launcher does not open. While it is open, `LockSetForegroundWindow` keeps an app that is still starting from taking the keyboard; a click or Alt + Tab lifts that.
- **Icons** are kept on disk for a week before the shell is asked again. Each question makes the shell's own icon cache grow inside our process, and nothing gives that back.
- **Between uses** the window stays, hidden. The scene and the large icons are released.

## Menus and names

Menus and window lists share one window, made when first needed. It takes the focus, unlike the bar. So a click elsewhere or Esc closes it, and nothing has to watch the whole desktop. When it closes by itself it gives the focus back first and hides second, because Windows lets a program pass on the focus only while it has it. While it is open, "the window in front" means the one from before.

The name of an app has a small window of its own that never takes the focus.

## Keyboard and screen readers

`Alt + B` is a registered hotkey. It gives the bar the keyboard on purpose, with `SetForegroundWindow`; a click still never does. While the bar or its menu has the keyboard, "the window in front" means the one from before. When the bar lets go, it gives the keyboard back; if that window is closed or minimized by then, the next one gets it, or the desktop. It must never stay with a window of ours that shows nothing. A menu that is open moves along when the row changes. Alt + F4 on the bar only leaves it.

Screen readers use UI Automation (`platform/access.rs`). The bar is a toolbar with a button per key, which can be invoked and expanded to its menu; a menu is a menu with its commands. Their questions can come at any moment, so they are answered from a copy that `App` updates; what they ask for arrives as an ordinary event. The provider hangs on the window as a property, because the window procedure cannot reach `App`.

## Monitors and DPI

- Coordinates are physical pixels. Design tokens are 96-DPI units, multiplied by the monitor's scale at the edge of `ui`.
- A monitor is remembered by device path, not by index, because indexes change when a display is unplugged.
- Handle `WM_DPICHANGED`, `WM_DISPLAYCHANGE` and `WM_SETTINGCHANGE` (work area). If the chosen monitor is gone, move to the primary and return when it comes back.
- One `Bar` (`app/bar.rs`) per monitor. It owns its window, the edge strip, what is drawn, the reserved space, what covers its monitor, and its mouse state. The first in the list is the main bar: its window lives as long as Frame, and takes all events and timers, also those of the other bars.
- There is one launcher, one menu, one name and one keyboard focus. Each notes the place of the bar it stands on. That place is only good until the monitors change, so all of them close before the list of bars does.
- A window belongs to the monitor that holds its middle, or the nearest one with a bar. The model works that out, so it needs no monitor to test. Moves are noticed when a drag ends, when the shell says so (`HSHELL_MONITORCHANGED`, for `Win + Shift + arrow`), and when a window comes to the front. A program that moves its window by itself in the background is noticed late.
- A bar with no keys hides, but keeps its space: giving space back and taking it again would hold up the whole desktop each time.
- `FRAME_SPLIT` names a file. While it exists, each monitor counts as two halves, so tests can have a second monitor that comes and goes. No space is reserved then.

## Lifecycle and recovery

- One instance, enforced with a named mutex.
- Explorer restarts are announced by the registered `TaskbarCreated` message; re-read the work area and re-assert position.
- If the graphics device is lost, recreate it and upload the icons again.
- A panic must not unwind into Windows: release builds abort, after a hook writes the log.
- A bad settings file never prevents startup. Log it, keep the file, use defaults.
- Frame changes one Windows setting: taskbar auto-hide. It writes the old value to disk first, changes it on the worker thread, and restores it on exit. After a crash, the next start reads the note and restores the setting when it exits (TD-7).
- The shell announces full screen windows, but not the end of one that was there before Frame started. So Frame also looks each time another window comes to the front, and remembers which window covers the screen: a film stays uncovered while the person works on another monitor, and the bar comes back when that window goes (tested on two halves of one screen, **not yet** on two monitors).
- Windows holds up every window on the desktop for 0.5 to 0.6 s when reserved space changes, once 1.8 s (measured on an unrelated window). Frame changes it once at start, after the bar and its icons are visible, and once at exit.
- Reserved space at the bottom is released on exit. After a crash Windows takes it back by itself (measured, `tests/win/space.ps1`).
