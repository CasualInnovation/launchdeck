# launchdeck

A native Linux workspace for moving between the projects and Claude Code sessions you are working on right now. Pinned markdown files and active projects sit in a sidebar; the main view is a terminal per project, with markdown files opening as GitHub-style read-mode tabs (Mermaid included) or in their own tiled window. Built for Wayland and Hyprland (Omarchy) with GTK4, VTE and WebKitGTK (the web view is used only to show markdown).

Status: prototype. See `CLAUDE.md` for where the work stands, `docs/vision.md` for what it is for and `docs/architecture.md` for how it is built.

## Requirements

- Linux with a Wayland session (developed on Hyprland / Omarchy).
- System packages (Arch): `sudo pacman -S gtk4 vte4 webkitgtk-6.0`
- Rust 1.99.1, pinned in `mise.toml`: `mise install` (or any Rust that satisfies it).
- Optional: `claude` on your `PATH` (otherwise project terminals start a plain shell), `git` (branch in the header).
- For `tools/perf.py` only: `python3`, `wtype`, `hyprctl`.

## Build

```
cargo build --workspace            # debug build
cargo build --release -p app       # optimised build: target/release/launchdeck
```

## Run

```
cargo run -p app                               # debug build
cargo run --release -p app                     # what to use when judging speed and feel
cargo run --release -p app -- ~/Projects/foo   # add a project (a folder) ...
cargo run --release -p app -- ~/notes/todo.md  # ... or pin a markdown file
```

`launchdeck <folder|file.md>...` adds folders as projects and `.md` files as pins; they are remembered. The first time a project is opened its terminal runs `claude --continue` if it has a saved Claude Code session, a new `claude` otherwise, or your shell if `claude` is not installed.

Your projects, pins, window size, theme and editor choice are stored in `~/.local/state/launchdeck/state.toml`. Unloading a project only removes it from the view; no files are touched.

### Keys

| Key | Action |
|---|---|
| Ctrl+Alt+Up / Down, Ctrl+Alt+1..9 | previous / next project, project N |
| Ctrl+Alt+B | move focus between sidebar and viewport |
| Ctrl+Alt+F | focus the pinned files (Enter opens, `w` opens in a window, Delete unpins) |
| Ctrl+Alt+N / Ctrl+Alt+M | add a project / pin a markdown file |
| Ctrl+Alt+O | quick-open a file in the current project |
| Ctrl+Alt+T | go to the project's terminal tab |
| Ctrl+Alt+E | switch a document between read view and editor (`$EDITOR`) |
| Ctrl+Alt+W | pop the current document out into its own window, and back |
| Ctrl+Alt+Left / Right | previous / next tab |
| Ctrl+Alt+S | settings (theme, editor) |
| Ctrl+Shift+T / W | new shell tab / close tab (middle-click also closes) |
| Ctrl+Shift+C / V | copy / paste in a terminal |
| In the project tree: Right / Left, Enter, `n`, `Shift+N`, `p`, Delete | expand / collapse, open, new file, new folder, pin a markdown file, unload the project (right-click for a menu) |

The same list is in `CLAUDE.md`.

## Test

```
cargo test --workspace             # unit and integration tests (no display needed)
cargo clippy --workspace           # lints
```

Most tests live in `crates/core/tests/state.rs` (workspace state, launch, git, fuzzy search, project files, create, theme and editor settings) and `crates/markdown/tests/` (rendering and link handling); the GTK code has a few unit tests in `crates/app`.

### Trying the app without touching your own state

```
export XDG_STATE_HOME=$(mktemp -d)                  # a throwaway state file
LAUNCHDECK_TERMINAL_CMD='ls; sleep 999' cargo run -p app -- ~/Projects/foo
```

Environment variables for testing:

| Variable | Effect |
|---|---|
| `XDG_STATE_HOME` | where `launchdeck/state.toml` is kept |
| `LAUNCHDECK_TERMINAL_CMD` | run this command instead of Claude Code in each project terminal |
| `LAUNCHDECK_TIMING=1` | print startup, project switch and document timings |
| `LAUNCHDECK_THEME_DIR` | read the Omarchy theme from this folder instead of `~/.local/state/omarchy/current/theme` |
| `LAUNCHDECK_PROJECTS_DIR` | folder offered by "Add a project" (default `~/Projects`) |
| `LAUNCHDECK_ASSETS` | folder with the markdown CSS and `mermaid.min.js` (default: this repository's `assets/`, so run the binary from a checkout) |
| `LAUNCHDECK_NO_LAUNCH` | do not open external links in the browser |

To stop a running copy use `pkill -x launchdeck` (not `pkill -f`).

### Performance

```
python3 tools/perf.py              # builds release, measures against the budgets, about a minute
```

It opens real windows and takes keyboard focus while it runs, so leave the machine alone. It uses a sandbox state and throwaway projects. Details and the latest results are in `docs/performance.md`.

### What a human should check

Things the automated tests cannot judge (see `docs/tasks/T-14-week-of-use-findings.md`):

1. Typing and scrolling in a project terminal feel as fast as foot (`cargo run --release`).
2. The look in your Omarchy theme, and in Dark / Light from the settings.
3. A real Claude Code session starts and resumes in one of your own projects.
4. Markdown read-mode, Mermaid diagrams, pop-out windows, editing in `$EDITOR`.

Write what you find in `docs/user-findings/`.

## Layout

```
crates/core      toolkit-free state: workspace, persistence, launch, git, search, settings
crates/markdown  markdown to themed HTML (comrak, syntect); no GUI code
crates/app       the GTK4 application (binary `launchdeck`)
assets/          vendored github-markdown-css and mermaid.js
docs/            vision, architecture, decisions (ADRs), tasks, findings, performance
spikes/          throwaway experiments from the first tasks
tools/perf.py    performance measurement
```
