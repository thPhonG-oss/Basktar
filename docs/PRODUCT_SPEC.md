# Product specification

Status: draft for approval, 2026-12-29. Phase 0.

## What this is

A personal, local-only layer on top of Windows 11 whose centre is Frame: a black taskbar of backlit keys that sits on the screen edge and grows into panels. It runs beside the Windows taskbar and never replaces it during the MVP. It is also a learning project, so decisions are written down with their reasons.

Three pillars carry equal weight: performance, resource efficiency, visual quality. When they conflict, the trade-off is written down and brought to the owner rather than settled silently.

**Non-goals:** replacing Explorer, accounts, cloud, telemetry, other operating systems, supporting other people's PCs.

**It has failed if** it leaves the desktop unusable, feels slower than the Windows taskbar, or looks like a copy of Windows 11 or macOS.

## MVP: phases 1 and 2

| In | Out until later |
| --- | --- |
| Black bar on the bottom edge, centred, one chosen monitor, with the light of any of the four scenes. The wallpaper is left alone. | A bar on every monitor (Phase 3) |
| Pinned apps from a settings file | Drag to reorder, settings window |
| Launch, activate, minimize, restore | Live window previews |
| Running and active indicators | Badges, progress, jump lists |
| Tooltips, context menu (open, new window, pin or unpin, close) | Launcher, tray, quick panel, widgets |
| Icon size, bar size, position in the settings file | Switching scenes from the bar, settings window pages |
| Reserved space at the bottom; Windows taskbar on auto-hide while Frame runs, restored on exit | Replacing the Windows taskbar (Phase 5) |
| Clock and battery, display only | Workspace pills, tray arrow, status button |

[DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) describes the whole product. The MVP builds only the left column. Keys and side items for later features stay out until they work: no dead buttons. Clock and battery are in because the Windows ones are hidden most of the time; this is a proposal to confirm with the Phase 1 plan.

The app is DPI-aware per monitor from the first commit, because this PC already mixes 125% and 100%.

## Behaviour

Clicking an app icon (full detail in [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md#input)):

| State | Result |
| --- | --- |
| Not running | Launch |
| Running, one window | Bring it forward; restore it if minimized |
| Active, one window | Minimize |
| Several windows | Show the window list |
| Middle click, or Shift + click | New window |

Other rules:

- The bar never takes keyboard focus from the app in use when clicked.
- One icon per application, not per window.
- Pinned apps keep a fixed order. Unpinned running apps follow, oldest first.
- Apps are only shown if a person could switch to them. The filter is in [ARCHITECTURE.md](ARCHITECTURE.md#window-tracking).

## Known limits to accept

| Limit | Reason |
| --- | --- |
| Elevated windows may refuse to minimize or restore | Windows blocks lower-privilege apps from controlling them. The app will not run elevated to get around it. |
| Some apps group wrongly | Not every app declares an identity. A settings override fixes individual cases. |
| Tray icons of other apps have no public API | See [TECHNICAL_DECISIONS.md](TECHNICAL_DECISIONS.md#td-8-system-tray). Needs its own feasibility check. |
| Reading notifications probably needs package identity | Not confirmed. Check before promising it in Phase 4. |
