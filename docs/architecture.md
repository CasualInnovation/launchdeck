# Architecture: launchdeck

Stage: Prototype. Status: **draft, awaiting approval**. Implements `docs/vision.md`. Decisions are recorded in `docs/decisions/`.

## Summary

A native Rust desktop app for Linux/Wayland/Hyprland. GTK4 (gtk4-rs) provides the windows and layout, the VTE widget (vte4) provides the terminal, and a toolkit-free core crate holds projects, pins and state. Markdown is parsed with comrak and drawn with native GTK widgets. Mermaid diagrams are rendered to SVG in-process and rasterised. No webview anywhere. Python is not used.

Chosen from three options (GTK4+VTE, Iced+alacritty_terminal, GPUI+alacritty_terminal). See ADR 0001. Reasoning: the biggest fail condition in the vision is a terminal worse than the user's own, and VTE is the only option that is already a complete terminal. The toolkit-free core keeps a later move to a custom GPU renderer open.

## Components

```
launchdeck (workspace)
├── crates/core      toolkit-free: projects, pins, active list, session launch spec, persistence
├── crates/markdown  toolkit-free: comrak → block model (headings, tables, code, images, mermaid blocks)
├── crates/mermaid   thin wrapper: mermaid source → SVG (mmdr), cache by content hash, error → fallback block
└── crates/app       GTK4 shell: windows, sidebar, tab bar, VTE terminals, markdown widgets, CSS theme
```

| Component | Responsibility | Depends on |
|---|---|---|
| `core` | `Project`, `Pin`, `Workspace` (ordered pins + active projects), load/save state, build the command for a terminal (`claude`, `claude --resume`, shell) | serde, toml, XDG dirs |
| `markdown` | Parse GFM to a small block model; resolve relative links/images; extract mermaid fences | comrak |
| `mermaid` | Render mermaid to SVG off the UI thread; cache on disk/memory by content hash; never panic on bad input | mermaid-rs-renderer, resvg |
| `app` | All GTK code. Implements the `TerminalView` and `RenderedDoc` seams | gtk4, vte4, syntect, notify, the crates above |

### Seams (so the shell can be replaced)

- `TerminalView`: spawn in dir with a command, resize, focus, title, cwd, exit status. Only `app` knows about VTE.
- `RenderedDoc`: block model in, widget out. Only `app` knows about GTK widgets.
- `core` and `markdown` never import GTK.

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
2. **Open pinned markdown:** read file → `markdown` parses → `app` builds widgets → mermaid blocks show a placeholder, then swap to the SVG texture when rendered off-thread. A file watcher re-renders on change.
3. **Persistence:** pins, active projects and window state are saved to `$XDG_STATE_HOME/launchdeck/state.toml` on change and restored at start (ADR 0007).

## Performance budgets (targets from the first prototype, measured, not hard gates)

| Area | Budget |
|---|---|
| Cold start to first window / live prompt | < 300 ms / < 500 ms |
| Key-to-pixel in terminal | within 5 ms of the user's current terminal; absolute < 25 ms |
| Project switch | < 50 ms (widget swap, no respawn) |
| Open markdown | < 100 ms for 500 lines; mermaid < 150 ms cold, < 20 ms cached; never blocks the UI thread |
| Memory | app < 100 MB RSS; < 40 MB per extra terminal (scrollback capped, default 10,000 lines) |
| Idle CPU | < 1% with 5 projects loaded |
| Scrolling a long document | < 16 ms frame time |

## Risks and early spike

Biggest risks, in order: (1) markdown rendering quality and mermaid fidelity (hand-built, early-stage renderer); (2) VTE latency/feel versus the user's terminal; (3) how Claude Code stores sessions (affects "resume").

**Spike (2 days, throwaway, in `spikes/`, results in `docs/findings.md`):**
- Markdown+Mermaid: render 5–8 real docs and 6 diagram types (flowchart, sequence, state, ER, gantt, class) through comrak → mmdr → resvg. Pass: at least 5 of 6 types legible with theme colours, < 100 ms warm per diagram, malformed diagram shows an error block. Fail → evaluate `merman` or an optional sidecar (ADR 0004).
- Terminal: bare gtk4 window with VTE running `claude`, two tabs, and a pop-out window. Check truecolour, mouse, scrollback, resize, copy/paste, compose key, Hyprland keybind conflicts, feel versus the user's terminal. Fail → move the terminal to Option B (`alacritty_terminal` + custom renderer; `cosmic-term` is the reference).

## Dependencies and toolchain

- Rust 1.92+ pinned in `mise.toml`. System packages from Arch: `gtk4`, `vte4` (the C library for the `vte4` crate), `libadwaita` only if needed.
- Crates: gtk4, vte4, comrak, syntect, mermaid-rs-renderer, resvg, notify, serde, toml, directories. Licences: GTK/VTE LGPL, bindings MIT, comrak BSD-2, resvg MPL-2.0, mmdr MIT. Verify each in the first task.
- Python: none. Allowed later for tooling only.

## Theming

GTK CSS, dark and compact, styled after Launchpad's look (not its branding). Colours and fonts are read from the Omarchy theme/config where practical, with hard-coded defaults as fallback (ADR 0007 covers the config file).

## Out of scope for this architecture

Session survival after the app closes (ADR 0006), in-app editing, full git panel, cleanup tool for inactive projects, cross-platform support.

## Open items

- Claude Code session store layout (used to list/resume sessions): confirm in the spike. Until then use `claude --continue` / `claude --resume` in the PTY.
- The exact Omarchy theme files to read.
