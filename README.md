# Frame

A black taskbar of backlit keys for Windows 11, written in Rust. It sits on the bottom edge of the screen, so it reads as part of the machine. Personal and local: no account, no network, no telemetry.

![The design, drawn natively on Windows](docs/design/frame-native.png)

**State:** early. The first key, or `Alt + Space` if you allow it, opens a launcher: type a few letters, with or without accents, and press Enter. The bar shows pinned and running apps, with a light under those that run and a ring around the one in front. A click opens, raises or minimizes; an app with several windows shows a list. A right click opens a menu to pin, close or, if it hangs, end an app. It tells the time and battery, reserves its own space, and shares the edge with the Windows taskbar. `Alt + B` brings the keyboard to the bar: arrows move, Enter opens, `Shift + F10` shows the menu, Esc leaves. Screen readers can read and use it. The picture above is the design prototype, which shows more than that.

## Run

Needs Rust 1.101 or later and the MSVC build tools.

```powershell
cargo run --release
```

To quit:

```powershell
cargo run --release -- --quit
```

The first run asks two things: whether the Windows taskbar should hide itself while Frame runs, and whether `Alt + Space` may open the launcher. Frame puts the taskbar setting back when it quits. If Frame is ever killed, the taskbar still comes up with the Windows key, and the next run of Frame restores the setting when it quits.

## Settings

`%APPDATA%\Frame\config.toml`, read at start. Every line is optional.

```toml
monitor = "primary"           # where the main bar is; or a monitor id from the log
every_monitor = true          # a bar with keys alone on each other monitor
scene = "auto"                # sky, dune, tide, ember; auto follows Windows light and dark
size = "auto"                 # compact, regular, large
hide_windows_taskbar = true
alt_space = true              # Alt + Space opens the launcher

[[pinned]]
name = "Firefox"
path = 'C:\Program Files\Mozilla Firefox\firefox.exe'

[[pinned]]
name = "Notepad"
path = 'shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App'
```

`Get-StartApps` in PowerShell lists the ids that go after `shell:AppsFolder\`. A file with a mistake is never overwritten; the reason is in `%LOCALAPPDATA%\Frame\frame.log`.

## Check

```powershell
cargo test
```

`tests/win/*.ps1` check behaviour on a real desktop, against a release build. They move the mouse and, for some, the taskbar setting, and put both back.

## Documents

[Product](docs/PRODUCT_SPEC.md), [design system](docs/DESIGN_SYSTEM.md), [architecture](docs/ARCHITECTURE.md), [decisions](docs/TECHNICAL_DECISIONS.md), [performance](docs/PERFORMANCE_BUDGET.md), [roadmap](docs/ROADMAP.md).

The [Inter](https://github.com/rsms/inter) typeface is included under the [SIL Open Font License](assets/Inter-LICENSE.txt).
