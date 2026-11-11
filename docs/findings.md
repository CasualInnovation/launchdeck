# Findings

Evidence and learnings recorded as the prototype progresses. Newest first within each section.

## T-07: project terminal and branch header (2026-11-11)

Verified with two throwaway git repos (branches `main` and `feature/x`) and a probe command that records its pid and keeps ticking (`LAUNCHDECK_TERMINAL_CMD` test hook, `XDG_STATE_HOME` sandbox, keys sent with `wtype`, screenshots with `grim`):
- A project's terminal starts the first time the project is shown, not at app start (only the selected project had a process at start).
- Switching projects keeps the process: one pid per project after several switches, and the hidden project's counter kept growing (13 to 18 ticks while it was hidden), so nothing is respawned and scrollback stays.
- Project switch, measured with `LAUNCHDECK_TIMING=1`: 0.2-0.3 ms to swap and 0.3-0.4 ms to the next frame; 3.3 ms for the first switch, which also starts that project's terminal. Budget: < 50 ms.
- The header shows `name  branch`; `git checkout -b other` in a project updated its header within a second (directory watch on the git dir, because git replaces `HEAD` by renaming a lock file over it).
- Ctrl+Shift+T opens a shell tab in the project root after the terminal tab; the terminal uses the Omarchy colours and font from `theme.rs`.

Decisions:
- Which command to start (`core::default_launch`): `claude --continue` if Claude Code has a saved session for the project, a new `claude` session if not, a plain shell if `claude` is not on `PATH`. The saved-session check looks for `*.jsonl` files in `~/.claude/projects/<project path with every character other than letters, digits and - replaced by ->`. That layout is Claude Code's own and not a documented interface; if it changes the app starts a new session instead of continuing one. I chose this over `claude --continue || claude` because a nonzero exit after the user quits Claude Code would have started a second session.
- When the terminal tab's command exits, the tab gets a shell (once); closing that shell leaves the tab idle. Extra shell tabs close when their shell exits.
- App shortcuts are listed in `CLAUDE.md`. The sidebar rebuild is separate from selection changes, so arrow-key navigation in the project list keeps focus; Enter or Ctrl+Alt+Up/Down/1..9 also moves focus into the terminal.

Not yet exercised: starting a real Claude Code session from the app (the test hook replaced it). The same code path starts `claude --continue` for a project with a session; try it by adding one of your projects to `state.toml`.

## T-05: markdown crate (2026-11-10)

`crates/markdown` (package `launchdeck-markdown`): `render_file` / `render_str` return a `Document { html, base_uri, has_mermaid }` for `WebView::load_html`, `classify_link` decides what a clicked link does (same-document anchor, local `.md` as a tab, external to the browser, otherwise blocked), and `READY_TITLE_PREFIX` names the title the page sets when diagrams are drawn. 15 tests pass (`cargo test -p launchdeck-markdown`).

Verification: the crate's output for `docs/architecture.md` opens correctly in Chromium (screenshot checked) and the six-diagram sample renders correctly in WebKitGTK through the crate (screenshot checked; the spike now calls the crate). Rendering the diagram sample with headless Chromium and `--virtual-time-budget` showed ER, Gantt and Class diagrams drawn on top of each other, also with the spike's older `pre.mermaid` markup; WebKit does not, so this is an artifact of that screenshot method and not of the HTML. Do not use headless Chromium virtual time to judge Mermaid layout.

Decisions:
- Mermaid fences stay inside syntect's `<pre><code class="language-mermaid">`; the crate's CSS makes that block transparent and `display: block`, and `mermaid.js` is told to render `code.language-mermaid`. The script is referenced only when the document has a diagram.
- GitHub's dark and light stylesheets are separate vendored files (`assets/github-markdown-{dark,light}.css`), so the scheme is forced by the app theme, not by the OS preference. Syntect uses `base16-ocean.dark` or `InspiredGitHub` to match.
- The theme background is validated as a CSS colour so a theme value cannot break out of the style block.
- `comrak` is used without default features; `syntect` is added directly with `default-fancy` (pure-Rust regex) because comrak's `syntect` feature leaves the regex engine to the application.
- The package names are `launchdeck-core` and `launchdeck-markdown`.

## T-03: markdown and Mermaid in WebKitGTK (2026-11-10)

Spike: `spikes/markdown` (release). comrak 0.59 (GFM extensions, syntect highlighting, alerts) -> HTML -> `webkit6` view, vendored `assets/github-markdown.css` 5.9.0 and `assets/mermaid.min.js` 12.3.0 (5.5 MB, loaded only for documents that contain a mermaid fence), CSP meta tag, nonce for the one inline script. Run: `cargo run --release -p spike-markdown -- [--bench] [--views N] [--shot out.png] file.md...` (`SPIKE_RELATED=1` makes extra views share the first view's web process).

Rendering (screenshot checked): all six Mermaid types (flowchart, sequence, state, ER, gantt, class) render with the dark theme; the malformed diagram shows mermaid's error graphic with the parse message (not the source text); tables, task lists, strikethrough, inline and fenced code with highlighting, relative images and `> [!NOTE]` alerts render in GitHub style. Not verified: side-by-side against github.com, which the human can judge by running the spike.

Lock-down (tested against a local logging server on 127.0.0.1:8765): 0 requests received. Raw `<script>` and raw `<img>` in the markdown are dropped by comrak (raw HTML off); a markdown image pointing at the server was blocked by the CSP; the `javascript:` link was neutralised by comrak and blocked by the policy handler. Clicking (virtual mouse): an `http://` link is routed to the default browser, a link to another `.md` file is routed to "open as tab", neither navigates inside the view.

Timings (release, Hyprland):

| Metric | Budget | Result |
|---|---|---|
| Create first WebView | first view < 500 ms | 41-75 ms |
| First page load to ready (cold) | | 187-197 ms |
| Open a document, view already warm | < 150 ms for 500 lines | 5-31 ms (comrak + syntect 1-6 ms), incl. a 773-line file at 18 ms |
| Page with 6 Mermaid diagrams, first time | < 200 ms per diagram | 449-597 ms total (mermaid run 300-312 ms, about 50 ms per diagram, plus loading the 5.5 MB script) |
| Same page again | | 229 ms (mermaid run 188 ms) |

Memory (PSS, proportional share, summed over the app and its WebKit child processes):

| Case | App | WebKitWebProcess | WebKitNetworkProcess | Total |
|---|---|---|---|---|
| 1 view, plain markdown | 131 MB | 126 MB | 48 MB | 307 MB |
| 1 view, after rendering mermaid | 120 MB | 300-372 MB | 53 MB | 475-553 MB |
| 3 views, separate processes (default) | 137 MB | 3 x 89-145 MB | 44 MB | 566 MB |
| 3 views sharing a process (`related-view`) | 132 MB | 146 MB | 47 MB | 327 MB |

Verdict against the T-03 criteria:
- Looks close to GitHub, all six diagram types render, malformed diagram handled, network blocked, links routed: pass.
- Time budgets: pass.
- Memory: **miss.** The WebKit processes cost about 175 MB PSS idle and 350-420 MB once mermaid.js has run, against a target of < 150 MB. Plain markdown alone is 175 MB because of the web and network processes, so the cost is not mermaid-specific.
- Mitigations measured or planned: views must share one web process (`related-view`: 2 extra views cost +20 MB instead of +260 MB); create the view lazily and destroy it when no markdown tab or pop-out is open, so there is no cost while the user is only in terminals (to be measured in T-08); load mermaid.js only for documents that contain diagrams (already done).
- Recommendation: keep the scoped webview (ADR 0003 stands) with those mitigations, and revise the budget to "WebKit <= 200 MB while a text document is open, <= 450 MB after Mermaid, 0 when no document is open". If that is not acceptable for the long-term performance goal, the native-widget pipeline is the documented fallback (ADR 0003, Alternative 2).

Decisions taken in the spike (agent's call, within the architecture):
- Raw HTML inside markdown is dropped (comrak `unsafe_` off) instead of sanitised with `ammonia`; that keeps the crate list smaller and is safe by default. GitHub allows a subset of raw HTML; add `ammonia` later only if the user needs it.
- Code highlighting uses syntect inline styles for now; class-based output plus a theme stylesheet is a T-05 option.
- Colour theme variables for the page come from T-12; the spike hard-codes a dark page.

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
