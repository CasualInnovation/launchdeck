# Performance

Budgets are in `docs/architecture.md`. `tools/perf.py` measures them; run it after changes that
could affect speed or memory.

## Running it

```
python3 tools/perf.py            # builds the release binary, runs everything (about a minute)
python3 tools/perf.py --no-build # reuse target/release/launchdeck
python3 tools/perf.py --json     # machine-readable output
```

Needs a Hyprland session with `wtype` and `hyprctl`. The app opens real windows on your desktop for
about a minute and takes keyboard focus while it runs, so leave the machine alone meanwhile. It
runs in a sandbox: a temporary state directory and five throwaway git projects (nothing of yours
is read or written), with `LAUNCHDECK_TIMING=1` so the app prints its own timings:

- `startup: window presented at N ms` and `startup: first terminal output at N ms` (since process start)
- `project switch: X ms to swap, Y ms to next frame`
- `document ready: <file> in N ms (page reports mm:M)` (N is from starting the load, M is the
  time Mermaid took)
- `picker filter` and `quick-open index` (quick-open, not part of the script)

Memory is PSS (proportional set size, shared pages split between processes) summed over the app
and all its child processes, read from `/proc`. A measurement that needs a key press (project
switches, opening documents) counts only if every press registered; otherwise the row fails with
"not measured".

## Not measured by the script

- Key-to-pixel feel compared with your normal terminal (a human check; the budget is "within 5 ms
  of the user's current terminal, absolute < 25 ms").
- Scrolling smoothness of a long document (< 16 ms frame time).
- Behaviour on a very slow disk or with thousands of unloaded-but-running projects.

## Latest result

Release build, 2026-11-11, Hyprland 0.56, GTK 4.24, WebKitGTK 2.54:

| Area | Measured | Budget | Result |
|---|---|---|---|
| Cold start to window shown (median of 3) | 154 ms (max 164) | < 300 ms | pass |
| Cold start to first terminal output (median of 3) | 171 ms (max 181) | < 500 ms | pass |
| Memory, app with one terminal (PSS) | 79 MB | native app < 150 MB | pass |
| Project switch to next frame (10 switches, median / max) | 0.3 / 0.3 ms | < 50 ms | pass |
| First visit of a project, incl. starting its terminal (4 visits, max) | 4.5 ms | < 50 ms | pass |
| Memory, each extra terminal (PSS, from 4 more) | 0.9 MB (79 -> 83 MB) | < 40 MB | pass |
| Idle CPU, 5 projects loaded (10 s) | 0.00 % | < 1 % | pass |
| Markdown: first document, cold web process (~500 lines) | 202 ms | < 500 ms | pass |
| Markdown: second document, web process warm (~500 lines) | 64 ms | < 150 ms | pass |
| Memory, text documents open: WebKit web process | 137 MB (app total 332 MB) | <= 200 MB | pass |
| Mermaid: 6 diagrams, time per diagram | 47 ms (page 463 ms, mermaid run 280 ms) | < 200 ms | pass |
| Memory, Mermaid document open: all WebKit processes | 389 MB (web process 336 MB, app total 539 MB) | <= 450 MB | pass |
| Memory, after closing the documents: WebKit web process | 0 MB (total 195 MB) | gone | pass |

Notes:
- "Each extra terminal" is small because each test terminal prints 30,000 short lines (filling the
  10,000-line scrollback) and then idles; a terminal full of long lines or a TUI such as Claude Code
  will hold more.
- The WebKit network process (about 55 MB) stays after the last document is closed, so "gone" refers
  to the web process; the 195 MB total is the app (about 80 MB) plus the network process plus
  shared libraries counted by PSS.
