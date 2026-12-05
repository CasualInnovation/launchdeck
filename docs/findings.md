# Findings

Evidence and learnings recorded as the prototype progresses. Newest first within each section.

## T-13: performance measurement (2026-11-11)

`tools/perf.py` (procedure in `docs/performance.md`) measures the budgets in `docs/architecture.md` on the release build, in a sandbox, two full runs agreeing within noise. Result of the latest run:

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

All automated budgets pass with a wide margin; nothing needs a follow-up from this run. Points worth knowing:
- The earlier T-02 spike reported 123-136 MB for a bare GTK window with two terminals (RSS); the real app measures 79-83 MB PSS with five terminals. RSS counts shared libraries in full and PSS splits them, so compare PSS with PSS.
- With a Mermaid document open all WebKit processes use about 390 MB, the largest cost of the app; it goes away (except the 55 MB network process) when the documents are closed.
- Startup is about 150 ms to the window and 170 ms to the first terminal output.
- A test run showed that a lost first key press of a synthetic keyboard could silently skip a measurement; the script now fails a row when its key presses did not register.

Pending (the human): key-to-pixel feel against the terminal you normally use (foot). Run `cargo run --release -p app`, open a project, type quickly and scroll, and compare with foot side by side; tell me pass or fail. The T-13 acceptance criterion for this stays unchecked until then.

## T-12: theme (2026-11-11)

Everything visual now comes from `theme.rs` and `theme.css`; `grep` finds no colour literal in the app crate outside `theme.rs`, and a test checks that `theme.css` contains none and that no placeholder is left unfilled.

Files read (the exact Omarchy theme files, recorded in `docs/architecture.md`):
- `~/.local/state/omarchy/current/theme/colors.toml`: `mode` (dark or light), `accent`, `selection`, `muted`, `background`, `dark_background`, `lighter_background`, `foreground`, `dark_foreground` and the red, green, yellow, blue, magenta, cyan colours. Used for the window chrome, tabs, dialogs, header, rendered markdown (background, accent link colour, dark or light GitHub styles, Mermaid theme) and as the fallback terminal palette.
- `~/.local/state/omarchy/current/theme/foot.ini`: the terminal's 16 ANSI colours, cursor and selection (as before).
- `~/.config/foot/foot.ini`: the terminal font.
- `$LAUNCHDECK_THEME_DIR` replaces the first directory (a test hook, so a theme can be tried without switching the real Omarchy theme). Missing or invalid values fall back to a built-in dark palette.

Verified by screenshots with the real theme (Catppuccin-style dark, wallpaper `wallhaven-omarchy-21zz2g`) and with a synthetic light theme: sidebar sections, rows with an accent bar on the selected one, tab bar with an accent underline, document bar, project header with the branch in the accent colour, rendered markdown (dark or light, accent links, Mermaid), and the terminal (background and ANSI colours) all change with the theme at the next start. Fixed along the way: the project header did not span the full width, and the tree icons were not vertically centred with their labels.

Not done: following a theme switch while the app is running (it reads the theme at start, as the task says); the picker and file dialogs use the same style sheet but were only checked in the dark theme earlier; fonts other than the terminal's use GTK's default.

## T-11: pop-out window (2026-11-11)

Verified in the app (debug build, Hyprland 0.56, throwaway project with two pinned documents):
- Ctrl+Alt+W on a document tab (or the "Pop out" button) moves the document into its own window: `hyprctl clients` shows a second toplevel of class `dev.launchdeck.Launchdeck`, title `launchdeck: a.md`, `floating: false`, `xwayland: false`, tiled next to the main window (the two split the height). The main window keeps only its terminal tab.
- The same widget (and its web view) is reparented, so nothing reloads: the Mermaid diagrams are still drawn and, when docked back, the document comes back at its old scroll position.
- Appending to the file while it was in the pop-out reloaded it in place (the new text was visible at the bottom).
- "Dock" (button or Ctrl+Alt+W from the pop-out) puts the document back into the tab bar and raises the main window; the pop-out window disappears.
- Closing a pop-out window (Hyprland close) closes that document only; the main window and its tabs are unaffected.
- `w` on a focused pinned file, and "Open in window" in the tree's right-click menu on a markdown file, open it straight in its own window. Opening an already popped-out file raises its window.
- Closing the main window closed the remaining pop-out and ended the app; no WebKit process was left.
- Edit from a pop-out opens `$EDITOR` in the project's tab bar in the main window and raises it.

Hyprland rules: pop-outs share the application class `dev.launchdeck.Launchdeck` with the main window, whose title is exactly `launchdeck`; pop-out titles start with `launchdeck: `. A rule can match `title:^launchdeck: ` to float or place them.

Decisions and notes:
- A project that is unloaded keeps its pop-out windows (they are separate windows of the same process); they close when the app quits.
- The first keypress after starting a new automated `wtype` run was sometimes dropped (Ctrl+Alt+W worked on the second try); this is a property of the test harness, not the app.
- Memory: pop-outs reuse the existing web view, so they cost nothing extra.

## T-10: project tree and quick-open (2026-11-11)

Verified in the app (debug build) with two throwaway projects: `small` (nested folders, `.gitignore` with `*.log` and `build/`, plus `.git`, `node_modules`, `target`) and `big` (27,001 files: 30 folders of 400 files, one folder of 15,000 files, a README, a `node_modules`).
- The tree: each active project is a row that expands lazily (Right or click on the arrow, Left collapses, Enter on a folder toggles). Folders come first, then files by name. `.git`, `node_modules`, `target`, `build/` (from `.gitignore`) and `debug.log` (`*.log`) do not appear; dotfiles such as `.gitignore` do.
- Live updates: creating a file, deleting one and creating a `.log` in expanded folders updated the tree within 2 seconds; the new `.md` appeared, the deleted one went, the ignored `.log` stayed hidden, and no expanded folder collapsed.
- Opening: Enter on `README.md` opened it in a read-mode tab of its project; Enter on `notes.txt` opened it with `$EDITOR` in an `edit notes.txt` tab. The selection stays on the file you opened (a bug where it jumped back to the project row was found and fixed).
- Quick-open (Ctrl+Alt+O) in `big`: the index of 27,001 files was built in 44-46 ms off the main thread; typing `file39` filtered them in 84 ms (12 ms for the empty query) and showed `mod00/file39.rs` first (660 matches, best 300 shown); Enter opened it with `$EDITOR`.
- Responsiveness: expanding the 15,000-file folder by clicking its arrow and switching projects three times right after it took 3.4-4.7 ms to the next frame each time while the folder was loading (rows are virtualised and the folder is read asynchronously).

Design:
- `launchdeck-core`: `ProjectIgnore` (root `.gitignore` and `.git/info/exclude` through the `ignore` crate, plus always-hidden `.git`, `node_modules`, `target`, `.direnv`, `__pycache__`) and `list_project_files` (honours nested `.gitignore` files, 200,000 entry cap); 4 tests including a 12,000-file index under 5 s (it takes about 0.1 s).
- The tree uses GTK's `TreeListModel` and `ListView` with a `DirectoryList` per expanded folder (monitored, filtered by `ProjectIgnore`, sorted folders first). Limitation: the tree applies only the root `.gitignore`; nested `.gitignore` files are honoured by quick-open but not by the tree.
- Right-click on a row gives Unload (project), Open, Edit in $EDITOR and Pin (markdown); `p` on a selected markdown file pins it; Delete on a selected project row unloads it.

Bugs found by testing and fixed: the picker window stopped reacting after its index arrived because nothing kept the picker object alive (its handlers held weak references): it now keeps itself alive until its window closes.

Not verified: right-click menu with a real mouse; a project with many nested `.gitignore` rules; the tree on a very slow disk.

## T-09: add, pin, unload and reload (2026-11-11)

Verified in the app with a throwaway projects folder (`LAUNCHDECK_PROJECTS_DIR`), a sandbox state dir and a probe command that records its pid and keeps ticking:
- `launchdeck <folder> <file.md> <other.txt>` adds the folder as a selected project, pins the markdown file and prints a warning for the rest; the state file was written at once.
- Ctrl+Alt+N opens the project chooser (fuzzy list of folders under `~/Projects`, Browse button for anywhere else); typing `p2` and Enter added `p2` and selected it. Ctrl+Alt+M opens the system file chooser (an `xdg-desktop-portal-gtk` window titled "Pin a markdown file") filtered to markdown.
- Delete in the project list unloaded `p1`: it left the window and `state.toml`, but its terminal process kept running (ticks 57 to 63 while unloaded, still one pid). Reloading it from the chooser put it back at its old position (index 0) with the same terminal (still one pid), as the vision asks ("unload only removes it from the view").
- Delete in the pinned list unpinned a file. Closing the window saved the window size, and a restart restored projects, pins, selection and size.
- A project folder and a pinned file that no longer exist are shown dimmed with "(not found)"; opening the project shows a notice instead of a terminal; the app did not crash.
- Also seen by accident: with a real `claude` command in the project terminal, Claude Code's folder-trust screen rendered correctly in the app's VTE terminal in the Omarchy colours (nothing was sent to it; the process was killed).

Decisions:
- Unloaded projects stay in memory ("parked") with their terminals and tabs until the app exits; they are offered in the chooser marked "unloaded, terminals still running". This matches the vision's note that a cleanup tool for inactive projects can come later. A reload after a restart appends at the end, because only the active list is saved.
- Fuzzy matching lives in `launchdeck-core` (`fuzzy_score`, `fuzzy_rank`, 4 tests) so T-10's quick-open reuses it; `Workspace::open_path` (command-line handling) has 2 tests.
- Every row has a button to remove it (unload or unpin) and the keyboard equivalent is Delete.

Not verified: mouse use of the new buttons and the real double-click (virtual-mouse clicks on rows were unreliable in earlier tests; keyboard paths were used), and the Browse folder chooser (a portal window like the file chooser).

Mistake to avoid: one screenshot of the whole desktop was taken by accident (it captured other windows); it was deleted unread by the tools. Screenshots must use the app window's geometry only.

## T-08: markdown read-mode tab (2026-11-11)

Verified end to end in the app (throwaway project and state dir, keys by `wtype`, clicks by a virtual mouse, screenshots by `grim`, memory as PSS from `/proc`). Debug build.

- Opening: Ctrl+Alt+F focuses the pinned files, Enter opens the document in a tab after the terminal tab; the tab has a bar with the path and an Edit button; Ctrl+Alt+T returns to the terminal tab, Ctrl+Alt+Left/Right step through tabs.
- Rendering: six Mermaid diagram types, malformed diagram (error graphic), table, task list, code, image and alert all render in the app's WebKit view with the Omarchy background.
- Reload: appending to the open file reloaded it in place within about 150 ms and kept the scroll position (the page answers a scroll query through its title, and the position is restored when the reloaded page reports ready).
- Lock-down: clicking `http://` link: handled by the app, not navigated (`launched` in normal use, logged under the `LAUNCHDECK_NO_LAUNCH` test hook); `[local](b.md)` opens `b.md` as a new tab; `javascript:` link does nothing; a remote image and a raw `<script>` made no request (logging server received 0 requests).
- Edit: the button and Ctrl+Alt+E open the file with `$EDITOR` in a new terminal tab (`edit a.md`) in the project root; the tab closes when the editor exits. `$EDITOR` is split on spaces by the shell, so `omarchy-launch-editor --inline` works; quoting inside the variable does not.

Timings (document ready, from starting the load): 6-diagram page, first open with a cold web process: 710 ms (Mermaid 278 ms, about 46 ms per diagram); plain page opened while a web process is alive (second view shares it): 64 ms; plain page after all views were closed (cold web process again): 229 ms.

Memory (PSS): app 135 MB; with a Mermaid document open the web process adds 266 MB and the network process 53 MB (456 MB total); after closing the document tab the web process exits and the total returns to 195 MB (app 137 MB, network process 58 MB). The network process stays alive for the life of the app, so the floor with no document is about 55 MB above the app, not zero.

Bug found and fixed: the tab's close button handler held a strong reference to the page, so the web view (and its 266 MB web process) lived on after the tab closed. Close handlers must hold weak references (`glib::WeakRef`). The web view now finalises when its tab closes; `LAUNCHDECK_TIMING=1` prints `markdown tab dropped` and `web view finalised`.

Other findings:
- Ctrl+Alt+P is taken by fcitx5 (toggles preedit), so the pinned files shortcut is Ctrl+Alt+F. The user's input method grabs some Ctrl+Alt combinations; check new shortcuts against it.
- A mouse double-click on a pin row did not activate it reliably in automated tests; Enter does. Real double-click not verified; T-09 and T-10 should add a visible open action.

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

## Human review after T-13 (2026-11-11)

Source: `docs/user-findings/post-T-13-human-review.md`.

Verdicts: T-12 look **pass** ("overall feel is great, like the style and the way one navigates"). T-13 key-to-pixel feel: no complaint recorded, treated as pass. Claude Code loads and resumes sessions without issues.

| # | Finding | Handling |
|---|---|---|
| 1 | No way to create files or folders in a project | T-15 |
| 2 | Middle-click does not close a tab | Fixed (`project.rs` `tab_label`) |
| 3 | Needs a hotkey to swap between read view and editor | Fixed: Ctrl+Alt+E toggles; an existing editor tab is reused |
| 4 | Settings button under the project list (dark/light theme, future settings) | T-16 |
| 5 | Editor other than `$EDITOR`; tell users what their default is; check other editors work | T-17 (only neovim verified so far) |
| 6 | Closing an edited file loses changes (editor killed, swap file left) | Fixed: closing a running editor tab asks first |

Fixes 2, 3 and 6 are verified by build and unit tests only; the middle-click and the confirm dialog need a human try.

### Second review round (same day)

- Closing an editor tab asked every time. Now the editor is asked to quit with its own keys (`Esc :q` for nvim/vim/vi/helix, Ctrl+X for nano, Ctrl+Q for micro), so a clean file closes at once and a modified one shows the editor's own prompt (verified with nvim: clean closes, modified shows "Save changes?"). Unknown editors still get the confirm dialog. Limitation: it relies on the editor being in normal mode and on its quit sequence; T-17 should verify each editor.
- "A third Ctrl+Alt+E does nothing": not reproduced. Scripted presses (nvim and `less`, modifiers released and held, 4 presses) toggled edit/read every time. Needs the exact steps from the human.
- Detail from the human: the failure is specifically the second switch from preview to edit; the Ctrl+Alt keys must be released and pressed again first. Parked, to revisit after T-15..T-17.

### T-15 new file / folder (2026-11-11)

`launchdeck-core::create_entry` / `validate_name` (3 new tests, 32 in total). The sidebar's right-click menu and `n` / `Shift+N` open a name dialog that shows errors while typing ("That already exists."). Run with a sandbox project: `n` on the project row, typed `sub/made.md`, Enter created `sub/made.md` and opened it in nvim; an existing name showed the error and did nothing. The new-folder path and the mouse menu were not exercised.

### T-16 settings button (2026-11-11)

Settings button under the project list (also Ctrl+Alt+S) with Follow Omarchy / Dark / Light. The choice is saved as `theme` in `state.toml` (old files read as Omarchy; test added, 33 core tests). Run in a sandbox: Down+Down+Space switched to Light at once, chrome, terminal and the open markdown page all changed, and `theme = "light"` was in the state file; the next start came up light. The popover first opened clipped at the window edge; it now opens upward. Not covered: a live change of the Omarchy theme itself (needs a restart), the dark palette next to a real Omarchy theme by eye, and a mouse click on the button. The built-in light palette is a plain Catppuccin-style one; the human should judge it.

### T-17 editor choice (2026-11-11)

- Found: the human's `$EDITOR` is `omarchy-launch-editor --inline`, a wrapper that execs the editor named in `~/.local/state/omarchy/defaults/editor` (nvim if none). The quit-key table did not know the wrapper, so closing an editor tab always showed the dialog in their real setup (what they reported). The wrapper now counts as the editor it starts (unit-tested with temp state dirs).
- With the human's real environment in a sandboxed app: a clean file closed at once without a dialog; a modified one stayed open showing nvim's "Save changes?" prompt.
- Resolution order: setting, `$VISUAL`, `$EDITOR`, `nano`. Settings popover has an Editor box (Enter confirms; empty means default) and shows "In use: <command> (<source>)". Saved as `editor` in `state.toml`; typing `nvim -u NONE` showed "In use: nvim -u NONE (set here)".
- Not verified: vim, vi, helix, nano, micro (not installed here; their quit keys are from their documented behaviour) and GUI editors. The wrapper without `--inline` opens a separate terminal window and the tab would end at once.

### T-18 review fixes after T-15..T-17 (2026-11-11)

Human review: `docs/user-findings/post-T-17-human-review.md`.

- Icon/name misalignment: the name box was top-aligned beside a centred icon; both are now centred (checked in a screenshot).
- New file / folder is now a name box inside the tree (a placeholder row at the top of the target folder, a `FlattenListModel` of the pending row plus the folder's entries). Run: `n` on a folder created `docs/notes.md` and opened it in nvim; an existing name gave a red box; Escape removed the row; Backspace did not unload the project. Found and fixed on the way: while a folder was still loading, the list rebinds rows and the box lost focus and cancelled itself; it now takes the focus back unless focus went to another control. The old dialog is gone.
- Delete: right-click "Move to Trash" (files and folders, never the project root) asks first and uses the desktop trash (`gio` trash), so it is recoverable. With a real mouse: right-click, the menu item and the confirm button worked and the file was in `~/.local/share/Trash` (I removed my test item and the empty Trash folder I created). Trash is not supported on `/tmp` (tmpfs): the error is shown in a dialog and nothing is deleted. Closing an editor or document tab of a file that was trashed is not done; the tab stays.
- Menu look: Omarchy ships Nautilus with Adwaita-dark, whose menus are plain GTK popover menus with flat items. A first attempt with `GtkPopoverMenu` cut off its last item on this machine (also with no custom CSS), so the menu is a popover of flat buttons with separators styled to match. Not compared side by side with Nautilus or Chromium; Chromium draws its own menus and will always differ.
- Not verified by the human yet (from their notes): changing the editor in the settings.
- Not verified at all: Delete on a file that is open in a tab, folders with symlinks, trashing across mounts other than `/home`.

### Second check of T-18 (2026-11-11)

Human: menu feels better; red box and Escape work; Nautilus's menu differs, but many apps draw their own menus, so it only has to look good (no change). Asked: (1) what happens to a trashed file's open tab, (2) Delete on a selected file should delete it.

- Decision (1): a read-mode tab or pop-out window of a trashed file (or of any file inside a trashed folder) closes, since a preview holds no data. An editor tab stays open: it may hold unsaved text, and closing it goes through the editor's own save/discard question (see the editor-close handling), so nothing is lost silently. Pins are left and show "(not found)".
- Done (2): Delete on a selected file or folder in the tree asks, then moves it to the trash (project rows still unload).
- Run (home directory test folder, real mouse): opened `a.md` in a tab, selected it in the tree, Delete, confirmed: the file went to the trash and its tab closed. Not run: a trashed file open in an editor tab, a pop-out window of a trashed file, a trashed folder containing open documents.

## Journal triage (2026-11-12)

Source: `~/Projects/JOURNAL.md`, findings section. Handled by the agent (new tasks, in the order I suggest doing them):

| Journal finding | Handling |
|---|---|
| View shifts right with several tabs; editor text runs outside the window | T-22 (bug, reproduce first) |
| Pinned markdown must already exist | T-19 |
| Change the projects root in settings | T-20 |
| One icon for every file type | T-21 |
| opencode as a tab beside Claude Code | T-23 (a terminal tab, so inside the vision) |
| "Feels snappy but still a prototype" | Noted; material for T-14, no action |
| Try the app for a while | T-14 (human) |

Not turned into tasks, because each changes scope or the architecture and needs the human's decision (see the questions in the report):

- Status bar with token usage and other agent info (the terminal is the chat surface; usage means reading the agent's data or output, and "agentic first" changes the vision).
- Overview of the files, tools, MCP servers and skills an agent uses per project, global vs. in the repo, with context in `~/Work` (new feature; sidebar is limited to pins and active projects, and "not a file browser" is a non-goal).
- Handoff between agents (a workflow question first; the app could surface handoff files later).

### Journal triage, second round (2026-11-15)

New journal entries (2026-11-12 reorder request, 2026-11-13 and 2026-11-14):

| Journal finding | Handling |
|---|---|
| Unload button on projects does not work, remove it | T-24 |
| Editor setting should be a selector of installed editors | T-25 |
| Drag and drop reorder; sort by last used, alphabetical, etc. | T-26 |
| Split features into stages (PoC -> MVP -> RC.1) | Needs the human's decision (stage definitions are a vision matter) |
| Better workflow for SolidCraft and Godot | Needs the human's decision (new scope; belongs with the earlier agent-context overview question) |

`~/Projects/PERSONAL-PLANNING.md` was read as the human asked; it holds ideas for other projects and nothing for launchdeck, so nothing was taken from it.

### T-19 pin a new markdown file (2026-11-15)

Core: `create_markdown_file` / `markdown_target` (adds `.md` to a name without an extension, creates missing parent folders, refuses an existing file, never writes outside an absolute path without `..`); 5 new tests, 41 in the state test file. App: `choose_new_markdown` (a GTK save dialog, so the user can make folders and pick the location), Ctrl+Alt+Shift+M, and a two-item menu on the pin button; failure shows an alert and pins nothing.

Not verified in the running app. A scripted run was started in a sandbox (temp state dir, own project), but the window could not be focused without risking key presses reaching the human's other windows (the human's own launchdeck and a full-screen browser were open), so it was stopped; no keys are sent to the desktop while the human is using it. The task stays `doing` until the human has tried it. The `wtype`/`hyprctl focuswindow` approach in `docs/performance.md` is only safe when the machine is idle.

### First human try of T-19 and the unload button (2026-11-15)

- Ctrl+Alt+Shift+M showed the existing-file dialog. Cause: `on_ctrl_alt` matches `key.to_lower()`, so the `Key::M` arm could never run; the shortcut is now checked before that match. Not yet confirmed in the running app. The human also reported the `+` button showing the file dialog; the code opens a two-item menu from it, so it is not known whether the menu appeared and the first item was chosen. To be re-checked after the rebuild.
- The project unload button never worked: it was created without a click handler (T-24 root cause). It is removed; unloading is Delete or right-click "Unload", both asking first.
- A release instance started before a rebuild keeps running the old code; after changes, quit and start it again. Two instances share one `state.toml` (last save wins), so avoid editing pins or projects in both.

### Human check of T-19 and T-24 (2026-11-15)

Human, after the fixes: Ctrl+Alt+Shift+M opens the save dialog and allows creating a new folder in `~/Projects`; Ctrl+Alt+M still opens the existing-file dialog; the `+` next to pinned files shows the two-item menu and both options work; the unload icon is gone. T-19 and T-24 are `done`. Not yet reported: the unload confirmation (Delete / right-click Unload) and the error box for an existing name.

### T-19 follow-up: no replace prompt (2026-11-15)

Human: the new-file dialog asked whether to replace an existing file; that risks data loss and must not be offered. The prompt came from GTK's save dialog, which cannot be switched off, so the dialog is now our own (`dialogs::choose_new_markdown`): folder row with "Change folder…", a name box, and a live check (`launchdeck_core::check_new_markdown`, 42 tests in the state test file). A taken name (also `a` when `a.md` exists) turns the box red, says "That name is taken in this folder." and disables Create and Enter; empty names only disable Create; `..` and absolute names are refused. The dialog never writes anything; the file is created by `create_markdown_file`, which refuses existing files and uses `create_new`. Not yet seen in the running app. While testing, a bug in my first version of the check wrote an empty `/tmp/escape.md`; I removed it and the test now covers `..` in the folder.

### T-20 projects folder setting (2026-11-15)

Human check of the T-19 dialog: red state looks good, an available name creates the file. T-20: `projects_root` is saved in `state.toml` (absent in old files, which mean `~/Projects`); `launchdeck_core::resolve_projects_root` (env test hook, then setting, then `~/Projects`) and `root_problem` (missing, not a folder, unreadable) are pure and tested. Settings has a PROJECTS FOLDER row with Change… (folder chooser) and Default; it applies at once because the folder is read each time Add project opens. A missing or empty folder shows a disabled first row in the Add project list ("The projects folder ... does not exist. Change it in Settings, or use Browse…") instead of an empty list. The pin chooser starts in the selected project, else the projects folder. Not yet seen in the running app.

### Add project: empty projects folder (2026-11-16)

Human: with an empty folder the Add project dialog only offered to switch (the T-20 message pointed to Settings and Browse); they want to be able to add something there. Read as: create a new project folder in the projects folder. Added a "New folder…" button to the dialog: a name box checked with `validate_name` (taken name: red box, Create disabled), `create_entry` creates the folder, the project is added and entered. Works for any projects folder, also a missing one (the folder is created with it). Not seen in the running app yet. Open question for the human: if "that location" meant the file tree of a newly added, empty project, that tree still only has its project row; New file / New folder are in its right-click menu and on `n` / `Shift+N`.

### Human check of T-20 (2026-11-16)

Human: the New folder… button fixes the empty case in both places they meant, the `+` on projects (Add project) and a newly chosen, empty projects folder. Changing the projects folder in Settings worked. T-20 is `done`.

### T-25 editor selector (2026-11-16)

The Editor box in Settings is now a drop-down: "Default: <program> (<$VISUAL|$EDITOR>)", every editor from `KNOWN_EDITORS` found on `PATH` (`installed_editors`), and "Custom command…" (shows the old box). `editor_choice` maps the saved `editor` value (format unchanged, old files work) to an entry. Terminal editors listed: nvim, vim, vi, hx, helix, nano, micro, kak, emacs -nw; graphical: code, codium, cursor, zed, subl, gnome-text-editor, gedit. Here only nvim and vi exist, so nothing else was run. Not seen in the running app; the T-17 checks for the other editors remain open for the human.

### Sublime Text as the editor (2026-11-16)

Human installed Sublime Text and chose it in Settings: the file opens in a new Sublime window, and launchdeck shows an extra, blank tab. That is by design (`subl --wait` keeps running until the file is closed, so the tab stays), but a blank tab looks like a bug. The tab now prints "Editing <file> in <program>. This tab stays open until you close the file there; closing the tab stops waiting." before running the editor (graphical editors only, via `Editor::is_graphical`; the snippet was run with a stand-in command, also with a space in the path). Verified by the human: the `subl` entry is offered and opens the file for editing; first confirmation for a graphical editor (T-17/T-25). Not yet seen: the new message in the tab, and what happens to the tab when the Sublime window is closed first (expected: the process ends and the tab closes).

### Human check of T-25 (2026-11-16)

Human: Sublime is offered and works; the tab closes by itself when Sublime is closed; switching the default editor in Settings takes effect without restarting. T-25 is `done`. Terminal editors other than nvim and the other graphical editors are still unverified (T-17).

### T-26 reorder and sort (2026-11-16)

Core: `Workspace` keeps a `Stamp { added, last_used }` per project and pin (set on add, `mark_used` on selecting a project or opening a pin; dropped when removed), `sort_projects` / `sort_pins` (stable; names case-insensitive; missing times last), `move_*_onto` (drag and drop) and `shift_*` (Alt+Up/Down); stamps are saved as `[[stamps]]` in `state.toml` and old files load. App: drag a project row (the drop also works on a file row inside a project) or a pin row onto another, Alt+Up/Down, and a sort button beside each `+` with a three-item menu. Sorting is a one-time action (see `docs/open-decisions.md` item 14). Built, 56 core tests pass; not tried in the running app, so no drop highlight or drag icon check yet.

### T-26 first human try: reordering a project froze the window (2026-11-16)

Human: moving and sorting pinned files work; after dragging a project, the window stops responding (no typing in the terminal, no clicking projects or pins). Not reproduced here (no safe way to run a drag on the human's desktop). Likely cause: the drop handler rebuilt the project list while the drop was still in progress, destroying the row that was being dragged, which leaves the drag unfinished and the window ignoring input. Change: both drop handlers now run the move in an idle callback after the drop completes (`glib::idle_add_local_once`). Unconfirmed; if it still freezes, the next step is the stderr output of `cargo run --release -p app` from a terminal (a panic message or GTK warning), and Alt+Up/Down reordering still works as a fallback.

### Human check of T-26 (2026-11-16)

Human, after deferring the reorder until the drop completed: drag and drop and sorting work for projects and pins, and Alt+Up/Down works. The freeze is fixed (cause confirmed: rebuilding the list inside the drop handler). T-26 is `done`. Not mentioned: whether "Last used" and "Recently added" gave the order expected, and a restart keeping the order.

### T-21 file-type icons (2026-11-16)

Options compared (checked on this machine, icon theme Yaru-purple, JetBrainsMono Nerd Font installed by Omarchy):

| Option | Coverage | Dark / light | Cost |
|---|---|---|---|
| A. Installed icon theme (mime icons) | Yaru has coloured PNGs for C, C++, Lua, Python, JavaScript, JSON, shell, Makefile, HTML; none for Rust, Markdown, TOML or YAML | Raster, not recoloured; looks different per theme and machine | No new dependency, but gaps exactly where this project lives |
| B. Nerd Font glyphs | Every kind needed; all 21 code points checked in the installed font | A glyph is text, so the theme's colours apply and both themes work | No assets and no crates; needs the font, otherwise the plain icon stays |
| C. Bundled open-licence set (e.g. Material Icon Theme, MIT) | Best, and no font needed | Needs per-theme colours | Dozens of vendored SVGs and licence notices |
| D. Hand-drawn SVGs | Whatever is drawn | Own work | Most effort for a prototype |

Chosen: B (least new dependencies that still tells languages apart), with the generic symbolic icon as fallback when no Nerd Font family is found. C is worth revisiting before packaging for other people (`docs/open-decisions.md` item 15).

Built: `launchdeck_core::file_kind` (pure, 58 tests in the state test file, 2 new) maps a name to one of 19 kinds; `crates/app/src/icons.rs` draws the glyph with the Nerd Font family, coloured by group from the palette (docs/text blue, code green, config yellow, web magenta, images cyan, other dim), in the tree, the pinned files and the quick-open list. Folders keep their icon. The tree row alignment is unchanged (glyph and name are both centred). Not seen yet: the actual look in dark and light, which needs the human's eyes.

### T-22 view shifted right with several tabs, editor text outside the window (2026-11-16)

Cause, measured: the per-project tab bar was a `Notebook` that is not scrollable, and a GTK notebook that is not scrollable asks for the sum of all its tabs as its minimum width. A throwaway GTK program (no window, only `Notebook::measure`, tabs like "edit some-longer-file-name-N.md" with a close button) gave: 1 tab 318 px, 3 tabs 930 px, 6 tabs 1852 px, 10 tabs 3081 px; scrollable, 366 px for any number of tabs; scrollable with names cut at 22 characters, 145 px. With a few tabs the view therefore became wider than the window: the markdown page (centered in its view with `margin: 0 auto`) looked shifted right with empty space on the left, and terminals and editors were given more columns than were visible, so editor text ran past the window edge. One cause for both symptoms (the editor's own wrapping was never the problem).

Fix: `set_scrollable(true)` on the notebook, and tab names ellipsized at 22 characters with the full name as tooltip. Not yet seen in the running app; the human should open six or more tabs (documents, editors, shell tabs) and check the page position, the arrows that scroll the tab bar, and a long line in an editor tab. The measuring program was not added to the repository (it needs a display to initialise GTK).

### T-23 agent tabs (2026-11-16)

Journal request: opencode as a tab beside Claude Code. Done as a list of agents (name + command) instead of one hard-coded tool: defaults Claude Code and opencode, editable in Settings, saved as `[[agents]]`. The `+` on the tab bar and Ctrl+Alt+A show the menu (Shell first). `launchdeck_core::agent_launch` runs the command through `sh -c 'exec $0'` so arguments work; if the program is not on `PATH` the tab prints an explanation and stays a shell. Checked outside the window with a fake `opencode` script (started in the project folder, arguments passed) and with a missing program. Closing an agent tab asks first. Not seen in the running app yet.

### T-22 follow-up: tab names cut to "te..." / "..." (2026-11-16)

Human: with the scrollable tab bar the first tab said "te..." and the others only "..." although there was room. Cause: my fix made the tab label ellipsize with a maximum of 22 characters but no minimum, and an ellipsizing label with no minimum reports almost nothing as its needed width (measured: 13 px, only the "..."), which is what the notebook then gave it. Fix: the label also asks for `width_chars` equal to its name, up to the 22-character limit (measured now: "terminal" 72 px, "edit notes.md" 117 px, a 45-character name 198 px, which is cut at 22 characters). Not yet seen in the running app.

### Human review of T-21, T-22, T-23 (2026-11-16)

- T-21: looks good; `done`. Wish for the next stage: an option to change the icons in Settings (added to the MVP candidates in `docs/roadmap.md`).
- T-22: names now show in full and the tab bar scrolls, but tabs never shrink when many are open. Cause: a GTK notebook gives each tab its natural width and only scrolls. Added `fit_tabs` (project.rs): each tab name gets an equal share of the tab bar, `chars = (share - 60 px) / 9 px` clamped to 5..22 characters, refitted when a tab is added or removed and when the window is resized (surface layout), so names shorten with an ellipsis before the bar starts to scroll. By that formula a 920 px wide tab bar shows full names up to 3 tabs, about 9 characters at 6 tabs and 5 characters from about 8 tabs, then scrolls. The constants (9 px per character, 60 px per tab) are estimates. Not seen in the running app; resizing the sidebar divider does not trigger a refit until the next tab change or window resize.
- T-23: opencode works as a tab; `done`, with more testing wanted later (see `docs/open-decisions.md` D).

## 2026-11-22: open decisions walked through
Answers are in `docs/open-decisions.md`. Decided: stages and gate placement as drafted; status bar and agent context view are MVP candidates; SolidCraft/Godot and handoff wait for the human; RC.1 is the bridge between personal tool and other users; MVP list gains agent tabs, code viewing, find/copy link/pop-out management, icon choice, and git visualization as the priority; small choices 10-16 kept as built; refactor list approved as first MVP tasks. Open: the keep/rewrite/drop decision (T-14), which the human wants to analyze and discuss first.

## 2026-11-23: T-14 decision: keep
The human decided to keep the prototype and move towards an MVP. Hypothesis: met (journal 2026-11-22). Stack kept: Rust, GTK4, VTE, WebKitGTK for markdown and Mermaid, `state.toml`. A native git branch tree is drawn with GTK, not WebKit; git data comes from the `git` command (ADR 0008, proposed, spike to confirm). ADRs 0001, 0005, 0006, 0007 accepted. Not yet measured by the human: key-to-pixel feel, scrolling smoothness; `tools/perf.py` not re-run since 2026-11-11. The MVP draft (vision amendment, tasks) is in `docs/reviews/mvp-draft.md` and is not applied.
