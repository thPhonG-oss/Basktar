# Performance budget

Status: baseline measured 2026-12-29. Budgets need approval.

## Budgets

Release build, one bar. The baseline is the Frame spike (`frame-bench.ps1`). The brief's limits are the ceiling; the working budgets are tighter because the baseline shows room.

| Metric | Brief | Working budget | Spike baseline |
| --- | --- | --- | --- |
| Private working set, idle | < 80 MB | 25 MB | 7.7 MB |
| Commit, idle | | 40 MB | 13.9 MB |
| CPU over 20 s idle | near zero | < 16 ms | 0 ms over 15 s |
| Launch to visible, warm median | < 1 s | 400 ms | 113 ms, icons 0.8 to 2.8 s |
| Launch after sign-in (true cold) | < 1 s | 1 s | not measured |
| Input to visual response | immediate | next 2 frames | not measured |
| Processes, threads | 1 | 1, up to 20 | 1, 16 |

The thread budget was 14 for the first spike. Frame adds an icon worker, and the shell adds threads while it loads icons, so it is now 20. Which threads remain at idle has not been examined.

A change that breaks a working budget needs a written reason. A change that breaks the brief's limit needs approval.

## Test PC

i5-12450H, 16 GB, Intel UHD (drives the display) plus RTX 2050, Windows 11 26H2 build 26300. Displays: 1920×1080 at 125% and 144 Hz; 1920×1080 at 100%.

## Framework comparison

The same 324×60 bar with six items and hover. Seven launches each, then all left idle together for 20 s.

| Variant | Median ms | First ms | Private WS MB | Working set MB | Commit MB | Threads | CPU ms / 20 s | Exe MB | Crates |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Native, icons via WARP | 213 | 197 | **5.0** | 30.0 | 9.5 | 10 | 0 | 0.21 | 18 |
| Native, icons via Intel GPU | 309 | 363 | 31.4 | 62.2 | 52.0 | 10 | 0 | 0.21 | 18 |
| Native, no icons | 104 | 121 | 1.6 | 13.5 | 2.2 | 7 | 0 | 0.21 | 18 |
| Slint, software renderer | 105 | 528 | 2.4 | 16.9 | 3.1 | 8 | 0 | 8.52 | 234 |
| Slint, FemtoVG | 326 | 1894 | 24.3 | 70.0 | 44.1 | 11 | 31 | 8.11 | 234 |
| egui, glow | 177 | 564 | 29.2 | 77.6 | 49.0 | 11 | 47 | 4.76 | 98 |

Reading it fairly:

- **Only the native variants draw real glass and real icons.** Slint and egui draw flat translucent panels and coloured tiles, so their true cost would be higher.
- The first launch may include a virus scan of a new file. It is not a true cold start.
- "Visible" means the window exists and is shown, not that its first frame has reached the screen.
- Releasing the GPU device after uploading icons saved nothing (31.4 MB either way).
- One session on one PC. Good enough to choose an approach, not to detect small regressions.

**The finding that matters:** most of the memory in a GPU-drawn app this small is the graphics driver, not the app. Using Windows' software device (WARP) for the one-time icon upload avoids loading the driver, and DWM still composites on the GPU. A screen capture of each was pixel-identical.

## Phase 1

The finished phase 1 bar: five apps, clock, battery, Inter built in. Same PC, 2026-12-30.

| Metric | Budget | Result |
| --- | --- | --- |
| Bar visible, median of 7 | 400 ms | 87 ms (71 to 127) |
| Icons after the bar, cached | | 0 to 1 ms |
| Icons on the very first start | | 0.6 s in one run, 2.3 s in others |
| Private working set | 25 MB | 7.4 MB |
| Commit | 40 MB | 13.1 MB |
| CPU over 20 s idle | < 16 ms | 0 ms |
| Threads at idle | 20 | 11 |
| Mouse arrives on a key, key changes on screen, median | 2 frames | 21 ms, of which up to 7 ms is the measuring |

With window tracking (phase 2a): visible after 73 ms, 7.8 MB private, 13 threads, still 0 ms of CPU in 20 s idle. Menus and names (2b) add nothing until they are opened: 7.9 MB.

Inter added nothing measurable to the private working set and 0.8 MB to the program.

**The finding that matters:** changing the reserved space stops every window on the desktop for 0.5 to 0.6 s, not only ours. Reserving first made the bar appear after 0.7 s. It now reserves after the bar and its icons are visible.

Not measured: a true cold start after sign-in, and anything on battery.

Scripts: `tests/win/bench.ps1`, `tests/win/latency.ps1`.

## Phase 3a: the launcher

| Metric | Budget | Result |
| --- | --- | --- |
| Alt + Space until the launcher has the keyboard, 8 times | next 2 frames | 0 to 1 ms, once 9 ms |
| Private working set, launcher used 16 times and closed, icons kept on disk | 25 MB | 11.0 MB |
| Commit, same | 40 MB | 16.5 MB |
| Private working set, same, but every icon seen for the first time | 25 MB | **34.5 MB** |
| Threads after use | 20 | 19, or 24 the first time |

**Over budget the first time.** Drawing an icon makes the shell's own icon cache grow inside our process. It levels off at about 37 MB after some ten searches and stays until Frame restarts; asking the heaps to give memory back changes nothing. Later runs take the icons from our own files, asked again after a week, and stay at 11 MB. If this ever matters more, a short-lived helper process could draw the icons. That is not worth a second process yet, and it is well inside the brief's 80 MB.

## Frame spike

Bar, launcher content, seven app icons in two sizes and text, on the 100% monitor. Seven launches, then 15 s idle.

| Metric | Result |
| --- | --- |
| Bar visible, median | 113 ms (93 to 120) |
| All icons shown | 0.8 s in one run, 2.8 s in another, on a worker thread, no cache |
| Private working set | 7.7 MB |
| Commit | 13.9 MB |
| Idle CPU over 15 s | 0 ms |
| CPU while the bar grows | no change |
| Threads | 16, right after icon loading. Check whether they settle. |

Loading icons before showing the bar took over 900 ms. Script: `frame-bench.ps1`.

## What blur costs

DWM does the blur, so it appears in no number above.

| Check | Result |
| --- | --- |
| DWM private memory with and without the bar, 3 rounds | No change beyond about 3 MB of noise |
| DWM CPU, content moving behind the bar, solid → glass, 3 rounds | 21.9 → 25.4, 25.0 → 23.7, 17.1 → 13.8 (% of one core) |
| DWM GPU, same runs | 2.9 → 3.8, 2.9 → 7.5, 4.8 → 3.8 (%) |

The order flips between rounds, so **no cost was detectable above desktop noise**. That does not show that blur is free. Frame is black and uses none. If glass returns, repeat this on an otherwise idle desktop, for longer, and on battery.

## Risks

| Risk | Guard |
| --- | --- |
| The NVIDIA GPU is woken, draining the battery | Never create a default-adapter device; use WARP or the minimum-power adapter |
| Title-change events flood the UI thread | Filter to tracked windows first; count events per minute in debug builds |
| Icons and text grow surface memory | Load at the exact size needed; release when an app leaves the bar |
| Reading over a hundred shortcuts wakes the disk on every opening of the launcher | One worker, after the panel shows; the kept list answers first |
| Animations run at 144 Hz | Short, only after user action, none looping |

## Method

The product: see Phase 1 above. For the early comparisons, from `prototypes/phase0`, in PowerShell:

```powershell
cargo build --release -p native-bar --target-dir target/native
cargo build --release -p slint-bar --target-dir target/slint
cargo build --release -p slint-bar --no-default-features --features software --target-dir target/slint-sw
cargo build --release -p egui-bar --target-dir target/egui
```

Then run:

- `bench.ps1`: startup and idle resources
- `dwmcost.ps1`: DWM while content moves behind the bar
- `dwmmem.ps1`: DWM memory

For regressions, compare medians of at least seven runs, on mains power, with the same apps open.
