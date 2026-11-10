# Findings

Evidence and learnings recorded as the prototype progresses. Newest first within each section.

## T-02: VTE terminal spike (2026-11-10, measurements by the agent; feel check pending the human)

Spike: `spikes/terminal` (release build). Two `vte4::Terminal` tabs spawning `$SHELL` with `TERM=xterm-256color`, `COLORTERM=truecolor`, scrollback 10,000, Ctrl+Shift+T new tab, Ctrl+Shift+N pop-out window, Ctrl+Shift+C/V copy/paste, Ctrl+Shift+M prints RSS. Run: `cargo run --release -p spike-terminal [dir]` (add `SPIKE_NO_CLAUDE=1` to use a shell instead of `claude` in tab 2).

Measured (2 terminals, nothing running, Hyprland on Wayland):

| Metric | Budget | Result |
|---|---|---|
| Process start to window presented | < 300 ms | 183-196 ms |
| Start to first terminal output (shell prompt) | < 500 ms | 194-204 ms (default renderer) |
| Idle CPU | < 1% | 0.0% |
| RSS, 2 tabs, default GSK renderer | app < 100 MB + < 40 MB per extra terminal | 123-136 MB total |
| RSS, 2 tabs, `GSK_RENDERER=cairo` | | 95 MB |
| RSS, 2 tabs, `GSK_RENDERER=gl` | | 222 MB |
| Pop-out window | tiles on Hyprland, native Wayland | Yes: second toplevel, `xwayland: false`, `floating: false`, tiled below the first |

Notes:
- Memory is dominated by the GTK renderer, not VTE: the GSK renderer choice changes RSS from 95 MB (cairo) to 222 MB (gl). Default (Vulkan/ngl) is 123-136 MB, so the "app < 100 MB" budget is a little optimistic for a GTK app; propose raising it to 150 MB for the native shell. Cairo is the lowest-memory option but is CPU-rendered, so scrolling smoothness must be checked before using it.
- A pop-out adds only about 13 MB.
- Keyboard-driven checks (copy/paste, mouse in Claude Code's TUI, compose key, Hyprland keybind conflicts) and key-to-pixel feel versus foot need the human. (An earlier note here blamed `hyprctl dispatch sendshortcut`; the real cause was the dispatch syntax: Hyprland 0.56 uses Lua, so use `hyprctl dispatch 'hl.dsp.send_shortcut({mods="",key="...",window="class:..."})'` and `hl.dsp.cursor.move({x=,y=})`.) Pop-out was verified with the `SPIKE_AUTOPOP=1` env flag.
- Spawn needs an explicit environment: the spike copies the process environment and sets `TERM`/`COLORTERM` itself.

Human feedback round 1 and fixes (2026-11-10):
- Look did not match foot: the spike used VTE defaults. Fixed by reading the Omarchy theme the way foot does (`~/.local/state/omarchy/current/theme/foot.ini` for colours, cursor, selection; `~/.config/foot/foot.ini` for the font, `JetBrainsMono Nerd Font` size 9, 14 px padding, block cursor without blinking). T-12 should read the same files (and `colors.toml`) for the whole app.
- Ctrl+Shift+C sent Ctrl+C to Claude Code and Ctrl+Shift+N did nothing: the VTE widget consumes those keys in the bubble phase and forwards them to the PTY, so a window-level key controller never sees them. Fixed by installing the controller in the Capture phase. Verified with `wtype`: Ctrl+Shift+N opens the second window, and Ctrl+Shift+C no longer interrupts a running `cat`. Lesson for the app: app shortcuts must use capture-phase controllers or GTK shortcut controllers with the global/managed scope.
- Mouse in Claude Code's `/` menu: **not a VTE problem.** Tested with a virtual mouse (`/dev/uinput`, writable by the user) clicking inside the window: VTE forwards clicks correctly when an app enables mouse tracking (it delivered `ESC[<0;37;25M`; foot delivered the same for the same click), and drag-selection fills the PRIMARY selection when no app has enabled mouse tracking. Recording Claude Code's output in a pty showed it only sets private modes 1004 (focus events), 2004 (bracketed paste), 2031 (colour-scheme notifications) and 25 (cursor), and never 1000/1002/1003/1006, so in this configuration it does not ask for mouse events and a click on the menu does nothing in any terminal. Not verified: whether Claude Code has a setting that enables mouse support (check its docs; the app needs no change either way).
- Human verdict (2026-11-10): keybinds work, look and feel is good. T-02 closed; ADR 0002 (VTE) accepted.

Superseded pending list: try `cargo run --release -p spike-terminal` side by side with foot, run `claude` in tab 2, and record: truecolour (for example a gradient test), mouse and scrolling in Claude Code, selection, copy/paste, compose key, any Hyprland keybind clashes, and the overall feel (pass / fail versus foot).

## T-01: toolchain and dependencies (2026-11-10)

Environment: Rust 1.99.1 (pinned in `mise.toml`), GTK 4.24.1, VTE 0.84.1, WebKitGTK 6.0 (2.54.1). Terminal in use: foot.

| Crate | Version | Licence | MSRV |
|---|---|---|---|
| gtk4 | 0.11.5 | MIT | 1.92 |
| vte4 | 0.10.0 | MIT | n/a |
| webkit6 | 0.6.1 | MIT | n/a |
| comrak | 0.59.0 | BSD-2-Clause | 1.89 |
| syntect | 5.3.0 | MIT | n/a |
| ammonia | 4.2.4 | MIT OR Apache-2.0 | 1.85 |
| notify | 8.2.2 (stable; 9.0.0-rc.8 is a release candidate) | CC0-1.0 | 1.88 |
| serde | 1.0.229 | MIT OR Apache-2.0 | 1.56 |
| toml | 1.2.1 | MIT OR Apache-2.0 | 1.85 |
| directories | 6.0.0 | MIT OR Apache-2.0 | n/a |

No licence problems found. Use `notify` 8.x, not the 9.0 release candidate.

Findings:
- `vte4` 0.10 and `webkit6` 0.6 reference `gtk::Accessible`, which `gtk4` only exposes with its `v4_10` feature, and neither crate enables it. The build fails with `cannot find type Accessible in crate gtk` until the workspace enables a `gtk4` version feature. The workspace enables `v4_20` (the system has 4.24).
- With that feature, the workspace builds, and an app that constructs a `vte4::Terminal` and a `webkit6::WebView` starts and opens a window.
- `hyprctl clients -j` shows the window as class `dev.launchdeck.Launchdeck`, title `launchdeck`, `xwayland: false`, so it is native Wayland.
