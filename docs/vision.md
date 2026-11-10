# Vision: launchdeck

Working name. Stage: **Prototype** (test the UX, expect a rewrite). Status: **approved** (2026-11-10).

## Hypothesis (question this must answer, and pass/fail criteria)

**Question:** If the app is built around navigating between the projects you are working on right now, with pinned markdown on top, those projects below, and a terminal as the main viewport, is it clearly faster and less friction than "open a terminal, `cd`, `claude --resume`, open docs elsewhere"?

Pass if, after about a week of real use:
- Going from anywhere to a live Claude Code session in a given project takes at most 1 action (click or key) once the project is loaded.
- Switching between active projects takes 1 action and keeps each project's terminals, scrollback and branch context.
- A pinned markdown file opens rendered (read-mode) in at most 1 action.
- Going from a file back to the terminal takes 1 action, and a popped-out file tiles correctly under Hyprland.
- The user prefers it to their plain terminal workflow, in their own words.

Fail (rethink or drop) if the embedded terminal is noticeably worse than the user's normal one (latency, rendering, keybindings, copy/paste), or the sidebar and tabs add friction instead of removing it.

## Problem

Work happens across several repos at once, each with a Claude Code session, plus a handful of markdown files being read or edited (specs, ADRs, tasks, agent skills, CLAUDE.md, docs). Today that means separate terminals, manual `cd`, `claude --resume`, and docs open in other tools. There is no single view of "what I am working on now" and no fast way to move between it. Existing GUI workspaces that get this right (e.g. Launchpad) are macOS-only, and none is built for Wayland, Hyprland and tiling.

## Users

One primary user: the author, on Omarchy (Arch, Hyprland, Wayland), working in `~/Projects/<app>/` with Claude Code, git and worktrees, and writing docs in markdown. Other Omarchy/Hyprland users who run CLI coding agents are secondary and not designed for.

## Scope

### Layout

- **Left sidebar, top: pinned markdown files.** The user pins any `.md` file they are currently working with (spec, ADR, task, agent skill, CLAUDE.md, notes), from any location.
- **Left sidebar, below: active project folders.** Each is a pinned project folder that can be expanded to show its contents (file tree). Only active projects are listed; this is not a general file browser of the disk.
- **Main viewport: the terminal.** It is the default surface and has tabs at the top. Opening a file adds a tab beside the terminal, so there is always a way back to the terminal.

### Projects: active, load, unload

- The user adds a project to the active list, and can **unload** it and **reload** it later. Unload only **removes the project from the view**. It does not stop processes or delete anything. A separate tool to clean up inactive projects may come later and is out of scope here.
- Entering a project focuses it: its **repo and current branch** are shown, and its **Claude Code session** is the terminal in the main viewport (resume the project's session, or start a new one).
- Switching projects is one action and keeps each loaded project's terminals and scrollback.

### Markdown first

- **Read-mode** for markdown renders like GitHub: headings, tables, task lists, code blocks with syntax highlighting, relative links and images. It includes **Mermaid** diagrams.
- Files opened from the sidebar open in read-mode by default. Light editing (toggle to a plain text editor with a save) is secondary, and the user's external editor is acceptable for heavier edits.
- Non-markdown files can be viewed as plain text with highlighting. They are secondary.

### Opening a file: two modes

- **Focus in the main viewport:** the file becomes a tab, and the tab bar returns to the terminal.
- **Pop out:** the file opens in its own app window, so Hyprland tiles it next to the terminal. This is a real window, not an in-app split.

### Terminal

- A real PTY that starts in the project root. It runs `claude` or anything else, with good rendering (truecolour, mouse, scrollback, resize), input and copy/paste. Tabs for multiple terminals per project are included, and in-app split panes are optional because Hyprland can tile windows.

### Present but basic or stubbed

- Git: the repo and branch in the project header, and a basic status indicator. A full git panel (stage, commit, rebase, ...) is deferred.
- Fuzzy quick-open for files within the active project.
- Persistence of pins, active projects and window state across restarts.
- Settings UI, packaging and onboarding are faked or absent.

## Non-goals

- Cross-platform support (macOS, Windows). Linux/Wayland/Hyprland only.
- A general file manager or whole-disk browser. Only pinned files and active projects are shown.
- A full IDE or code editor: no LSP, debugger, plugin system or heavy editing.
- A full git client, in this prototype.
- A cleanup tool for inactive projects (possible later).
- A web-first stack (Electron, Tauri, or a browser UI) for the app itself. A webview only for the markdown preview is allowed. See Constraints.
- A custom chat UI for Claude Code. The terminal remains the chat surface.
- Replacing Hyprland's tiling with an in-app window manager.
- Multi-user, hosted mode, accounts, sync or telemetry.
- Production hardening, security review, performance tuning or installers.

## Success criteria

1. Pinning a markdown file and a project, then quitting and restarting the app, restores both.
2. Entering a loaded project puts a live `claude` session (new or resumed) in the main viewport, on the project's current branch, in one action.
3. Unloading a project removes it from the view, and reloading it brings it back.
4. A pinned markdown file renders in read-mode like GitHub, including a Mermaid diagram, and the tab bar returns to the terminal in one action.
5. Pop-out opens a file in its own window that tiles correctly under Hyprland.
6. The terminal is acceptable for daily use, including Claude Code's TUI.
7. Several projects and terminals can run at once without a crash or lost session.
8. After a week of real use the user records findings in `docs/findings.md` and decides to keep, rewrite or drop it.

## Constraints

- **Platform:** Omarchy / Arch Linux, Hyprland, Wayland (native, not XWayland, where possible).
- **Hardware/budget:** a personal machine only. No budget, no cloud services, no special hardware.
- **Toolchain:** pinned via `mise.toml`, minimal dependencies, simple and boring tech.
- **Language and stack:** **Rust is the main language**, with Python only where it is needed. **No web-first stack**: no Electron, no Tauri or other webview as the app's UI foundation. The one exception, allowed by the human on 2026-11-10: a webview scoped to the markdown preview (read-mode) only, if it makes rendering GitHub-style markdown and Mermaid easier. The sidebar, tabs, terminal and windows stay native. This is intended to become a real application with strong performance and speed requirements later (startup, input latency, rendering, memory), so the prototype's foundation must be able to meet them. The specific native toolkit and terminal widget are decided in Architecture with ADRs.
- **Look and feel:** inspired by Launchpad (https://walrusquant.github.io/launchpad/): compact, dark, terminal-first, using Omarchy's theme and fonts where practical. It must not copy Launchpad's branding. It is a visual reference only: it is a Tauri/webview app, so it is not a code base to fork.
- **Privacy:** local only. Never read or transmit `.env` files or secrets.

## Open questions (for Architecture)

- Native Rust toolkit and terminal widget: which gives the best terminal latency and rendering on Wayland? Candidates include GTK4 with VTE, Iced, egui, Slint or a custom GPU renderer, each with a terminal-emulation crate such as `alacritty_terminal`.
- GitHub-style markdown and Mermaid: resolved in Architecture (ADR 0003/0004) by a webview scoped to read-mode. The remaining risk is its memory and startup cost, which needs an early spike.
- Do sessions survive the app closing (e.g. backed by tmux), or is that a later concern? Unload itself does not affect sessions.
- What are the initial performance budgets (startup time, keystroke-to-pixel latency, memory per project) that should be measured from the prototype onwards?
- How to list and resume Claude Code sessions: shell out to `claude --resume`, or read the session store?
- How to implement the pop-out: a second window of the same app process (and how it is tiled and tracked), and how it stays in sync with the main window.
- Does the app edit markdown, or only render it and hand editing to `$EDITOR`?
