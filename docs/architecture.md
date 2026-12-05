# Architecture: launchdeck

Stage: Prototype. Status: **approved** (2026-11-10). Implements `docs/vision.md`. Decisions are recorded in `docs/decisions/`.

## Summary

A native Rust desktop app for Linux/Wayland/Hyprland. GTK4 (gtk4-rs) provides the windows and layout, the VTE widget (vte4) provides the terminal, and a toolkit-free core crate holds projects, pins and state. Markdown read-mode is the one place a webview is used (WebKitGTK, ADR 0003): comrak renders GFM to HTML (spike-verified, see `docs/findings.md`), styled with GitHub CSS, with Mermaid drawn by a bundled mermaid.js. Everything else (sidebar, tabs, terminal, headers) is native GTK. Python is not used.

Chosen from three options (GTK4+VTE, Iced+alacritty_terminal, GPUI+alacritty_terminal). See ADR 0001. Reasoning: the biggest fail condition in the vision is a terminal worse than the user's own, and VTE is the only option that is already a complete terminal. The toolkit-free core keeps a later move to a custom GPU renderer open.

## Components

```
launchdeck (workspace)
├── crates/core      (package `launchdeck-core`, `core` clashes with std) toolkit-free: projects, pins, active list, session launch spec, persistence
├── crates/markdown  (package `launchdeck-markdown`) toolkit-free: comrak → themed, sanitised HTML document (GitHub CSS, syntax-highlighted code, mermaid fences)
├── assets/          vendored, no CDN: github-markdown-css, mermaid.js
└── crates/app       GTK4 shell: windows, sidebar, tab bar, VTE terminals, WebKitGTK markdown view, CSS theme
```

| Component | Responsibility | Depends on |
|---|---|---|
| `core` | `Project`, `Pin`, `Workspace` (ordered pins + active projects), load/save state, build the command for a terminal (`claude`, `claude --resume`, shell) | serde, toml, XDG dirs |
| `markdown` | Parse GFM to HTML (raw HTML dropped, not sanitised); highlight code with syntect (no JS); mark mermaid fences; resolve relative links/images against the file's directory | comrak, syntect |
| `app` | All GTK code. Implements the `TerminalView` and `RenderedDoc` seams; hosts the WebKitGTK view for read-mode and applies the content security policy | gtk4, vte4, webkit6, notify, the crates above |

### Seams (so the shell can be replaced)

- `TerminalView`: spawn in dir with a command, resize, focus, title, cwd, exit status. Only `app` knows about VTE.
- `RenderedDoc`: markdown file in, view out (scroll position, reload, find). Only `app` knows about WebKit.
- `core` and `markdown` never import GTK or WebKit.

## UI structure

```
┌───────────────┬──────────────────────────────────────────┐
│ PINNED FILES  │ [ terminal ] [ vision.md ] [ SKILL.md ] │  ← tab bar (terminal tab always first)
│  vision.md    ├──────────────────────────────────────────┤
│  SKILL.md     │                                          │
│  adr-0001.md  │   main viewport                          │
├───────────────┤   (terminal, or rendered markdown)       │
│ PROJECTS      │                                          │
│ ▾ launchdeck  │                                          │
│    docs/ ...  │                                          │
│ ▸ parts-id    │   header: project · branch               │
└───────────────┴──────────────────────────────────────────┘
```

- One main window per app. Sidebar top: pinned markdown files (any path). Sidebar bottom: active project folders as expandable trees.
- Selecting a project switches the main viewport to that project's terminal tabs (a `Gtk.Stack` page per project, so state and scrollback are kept). The header shows repo and branch (read from `.git/HEAD`, refreshed on file-watch events).
- Opening a file: default adds a read-mode tab next to the terminal; "pop out" opens it in a second `ApplicationWindow` (ADR 0005). Hyprland tiles it as a normal toplevel.
- Unload removes the project from the view and the active list only. Nothing is stopped or deleted.
- Editing: not in the app. "Edit" runs `$EDITOR` (in a new terminal tab by default). See ADR 0003.

## Key flows

1. **Enter project:** user selects a project → show its stack page → if no terminal exists, spawn VTE in the project root running `claude --continue` (or a new session if none exists). Target: under 50 ms to switch when it already exists.
2. **Open pinned markdown:** read file → `markdown` produces an HTML document → the WebKit view loads it (one lazily created, reused view per window) → bundled mermaid.js draws diagrams in place. A file watcher reloads on change and keeps the scroll position.
3. **Persistence:** pins, active projects and window state are saved to `$XDG_STATE_HOME/launchdeck/state.toml` on change and restored at start (ADR 0007).

## Performance budgets (targets from the first prototype, measured, not hard gates)

| Area | Budget |
|---|---|
| Cold start to first window / live prompt | < 300 ms / < 500 ms |
| Key-to-pixel in terminal | within 5 ms of the user's current terminal; absolute < 25 ms |
| Project switch | < 50 ms (widget swap, no respawn) |
| Open markdown | < 150 ms for 500 lines with the view warm; first view created lazily, < 500 ms; mermaid diagrams < 200 ms each; never blocks the UI thread |
| Memory (revised after T-02 and T-03, PSS) | native app < 150 MB with the default GTK renderer; < 40 MB per extra terminal (scrollback capped, default 10,000 lines); WebKit web process <= 200 MB while a text document is open, <= 450 MB total after Mermaid has run, and gone when no markdown view is open (views share one web process and are destroyed when unused); the WebKit network process (about 55 MB) stays for the life of the app |
| Idle CPU | < 1% with 5 projects loaded |
| Scrolling a long document | < 16 ms frame time |

## Risks and early spike

Biggest risks, in order: (1) VTE latency/feel versus the user's terminal; (2) WebKitGTK cost (memory, first-load time, Wayland behaviour in pop-outs) and keeping it locked down (no network, scripts limited to the bundled mermaid.js); (3) how Claude Code stores sessions (affects "resume").

**Spike (2 days, throwaway, in `spikes/`, results in `docs/findings.md`):**
- Markdown+Mermaid: render 5–8 real docs and 6 diagram types (flowchart, sequence, state, ER, gantt, class) through comrak → HTML → WebKitGTK with bundled mermaid.js. Measure first-view creation time, warm open time and memory with 1 and 3 views. Pass: matches GitHub's look closely, all 6 diagram types render, a malformed diagram shows an error, network access is blocked, budgets in the table above are met. Fail on cost → fall back to the native-widget pipeline (ADR 0003, alternative).
- Terminal: bare gtk4 window with VTE running `claude`, two tabs, and a pop-out window. Check truecolour, mouse, scrollback, resize, copy/paste, compose key, Hyprland keybind conflicts, feel versus the user's terminal. Fail → move the terminal to Option B (`alacritty_terminal` + custom renderer; `cosmic-term` is the reference).

## Dependencies and toolchain

- Rust 1.92+ pinned in `mise.toml`. System packages from Arch: `gtk4`, `vte4` (the C library for the `vte4` crate), `webkitgtk-6.0`, `libadwaita` only if needed.
- Crates: gtk4, vte4, webkit6, comrak, syntect, notify, serde, toml, directories. Vendored assets: github-markdown-css (MIT), mermaid.js (MIT). Licences: GTK/VTE/WebKitGTK LGPL, bindings MIT, comrak BSD-2. Verify each crate, version and licence in the first task.
- Python: none. Allowed later for tooling only.

## Theming

GTK CSS (`crates/app/src/theme.css`, a template with no colour values) filled from the Omarchy theme by `crates/app/src/theme.rs`, dark and compact, styled after Launchpad's look (not its branding). Files read: `~/.local/state/omarchy/current/theme/colors.toml` (palette and mode: window chrome, markdown pages, fallback terminal palette), `~/.local/state/omarchy/current/theme/foot.ini` (terminal ANSI colours, cursor, selection), `~/.config/foot/foot.ini` (terminal font). `$LAUNCHDECK_THEME_DIR` overrides the theme directory (for testing); a built-in dark palette is the fallback. The settings popover (button at the bottom of the sidebar, Ctrl+Alt+S) chooses Follow Omarchy, Dark or Light; Dark and Light use built-in palettes and ignore the Omarchy files. The choice is stored as `theme` in `state.toml`, and a change is applied at once to the window, every terminal and every open document. With Follow Omarchy the Omarchy theme is read at start (a theme change while running needs a restart).

## Out of scope for this architecture

Session survival after the app closes (ADR 0006), in-app editing, full git panel, cleanup tool for inactive projects, cross-platform support.

## Open items

- Claude Code session store layout (used to list/resume sessions): confirm in the spike. Until then use `claude --continue` / `claude --resume` in the PTY.
