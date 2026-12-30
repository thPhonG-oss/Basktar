# Roadmap

A phase starts only after the previous one meets its exit criteria. Budgets are in [PERFORMANCE_BUDGET.md](PERFORMANCE_BUDGET.md).

## Phase 0: research (done)

Closed 2026-12-29. The UI stack is native composition (TD-1). The design is Frame, in black (TD-9), specified in [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md).

## Phase 1: visual taskbar

Plan: [phase 1](superpowers/plans/2026-12-29-phase-1-visual-taskbar.md). Small steps, each built and checked on its own:

1. Crate, logging, single instance, clean exit.
2. Bar window placed on the chosen monitor, correct at both scales.
3. Bar shape and curved joints. Growing comes with the first panel, in Phase 3.
4. Design tokens, the light of all four scenes, and the settings file.
5. Pinned apps: icons, hover, press, launch.
6. Reserved space, taskbar auto-hide with restore, and the edge guard (TD-7).
7. Clock and battery.

Exit criteria, as of 2026-12-30:

| Criterion | Result |
| --- | --- |
| Matches [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) at 100% and 125%, over dark and bright wallpapers and a dark ground | Met, compared by eye on enlarged captures |
| After a kill, the next run puts the taskbar setting back | Met |
| Moves correctly when a display is unplugged, reconnected or rescaled | **Not checked.** Needs someone at the desk. |
| Clicking the bar never takes focus from the current app | Met. A launched app comes to the front, except after a double click (see Phase 2). |
| The bottom edge belongs to Frame, and the Windows key still brings the taskbar back | Met |
| Meets the memory, idle CPU and startup budgets | Met |

Also not checked: sleep and wake, a real restart of Explorer (only the notice was simulated), and a true cold start.

## Phase 2: functional taskbar

Split in three. **2a, running apps,** is built ([plan](superpowers/plans/2026-12-30-phase-2a-running-apps.md)): tracking, grouping, the running and active light, and raise, minimize and restore. **2b, names, menus and window lists,** is built too ([plan](superpowers/plans/2026-12-30-phase-2b-menus.md)). **2c, keyboard and screen reader,** is built as well ([plan](superpowers/plans/2026-12-30-phase-2c-keyboard.md)).

To try by hand: Narrator on the bar and its menus, and Alt + B from Notepad, an Office app and a browser, to see that the release of Alt opens no menu there. Also clicking the bar while a hung app is in front. A script cannot, because then its clicks reach no window at all.

1. First, a check that a bar that never activates may activate other windows, including an app that was started with a double click, and drawings for the app menu, window list and tooltip.
2. Window tracking and grouping, tested on the pure model.
3. Running and active states, then activate, minimize and restore.
4. Tooltips, context menu, keyboard access and screen reader support.
5. The sliding light.

Left over from the phase 1 review: recover from a lost drawing device, apply auto-hide again if Explorer restarts without it, keep running when the log cannot be rotated, and a script that rebuilds the bar in a live process.

Exit criteria, as of 2026-12-30:

| Criterion | Result |
| --- | --- |
| A full working day without a wrong, missing or stale icon | **Not checked.** Needs a day of use. |
| Every edge case in [ARCHITECTURE.md](ARCHITECTURE.md#edge-cases-to-test) tested, with limits written down | Partly. Open: store apps in a frame, elevated apps, virtual desktops, a real web app. |
| Survives an Explorer restart, sleep and wake, and a killed app | A killed app: yes. Explorer: only the notice was simulated. Sleep and wake: not checked. |
| Still zero idle CPU with a normal set of apps open | Met |

## Phase 3: desktop integration

Split in three. **3a, the launcher,** is built ([plan](superpowers/plans/2026-12-30-phase-3a-launcher.md)): the search key, `Alt + Space`, search over installed apps, last used apps first. **3b, a bar per monitor,** is written ([plan](superpowers/plans/2026-12-30-phase-3b-monitors.md)) and works on the two halves of one screen; it is **not finished until it has run on two real monitors**. **3c, the tray,** waits for a decision (TD-8).

To try by hand in the launcher: Vietnamese with UniKey, which a script cannot imitate, and Narrator. Windows' accessibility interface reports the field as an edit called "Search apps" and reads its text; that was asked by hand, because the .NET library the scripts use gets it wrong.

Left for later: Windows returns a blank page as the icon of an app whose program was being updated when it was first asked. The fault is in Windows' own icon cache, and Frame shows what it gets.

## Phase 4: quick panel

Clock and calendar, then system information while the panel is open. Quick settings and notifications only where a supported API exists.

## Phase 5: advanced

Remaining scenes and tiling. Replacing the Windows taskbar is considered only after a separate watchdog can restore it following a crash, and that recovery has been tested by killing the app on purpose.
