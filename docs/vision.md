# Vision: launchdeck

Working name. Stage: **Prototype** (test the UX, expect a rewrite). Status: draft, awaiting approval.

## Hypothesis (question this must answer, and pass/fail criteria)

**Question:** Does a project-centred GUI workspace, with a real terminal as its main surface, make running several Claude Code sessions on Linux/Wayland/Hyprland clearly faster and less friction than "open a terminal, `cd`, `claude --resume`"?

Pass if, after using it for real work over about a week:
- Opening a project and reaching a live Claude Code session takes at most 2 keystroke-chords or clicks from the launcher.
- Switching between projects/chats takes at most 1 action and does not lose scrollback or running state.
- The user prefers it over the plain terminal workflow for daily work, in their own words.
- It behaves as a good tiling citizen: it tiles, floats and resizes correctly under Hyprland without special-casing.

Fail (and rethink or drop) if the embedded terminal is noticeably worse than the user's normal terminal (latency, rendering, keybindings, copy/paste), or if the GUI adds friction instead of removing it.

## Problem

Claude Code is used in a terminal, one session per `cd` + `claude`. Opening a project, finding an earlier chat and hopping between several chats is manual. There is no overview of projects and sessions. Existing GUI workspaces that feel right (e.g. Launchpad) are macOS-only. On Omarchy/Hyprland there is no Claude Code workspace built for Wayland and tiling.

## Users

One primary user: the author, on Omarchy (Arch, Hyprland, Wayland), running several projects in `~/Projects/<app>/` and using Claude Code, git and worktrees daily. Secondary (not designed for): other Omarchy/Hyprland users who run CLI coding agents.

## Scope

A full workspace, one window per project, in the spirit of Launchpad. The surface under test is the **launcher/switcher and the terminal-in-GUI experience**. The rest may be basic or stubbed.

Real (the UX under evaluation):
- **Project launcher**: a fuzzy-searchable list of projects from `~/Projects/` (and recent ones). Opens a project window with the keyboard.
- **Embedded terminal**: a real PTY with tabs and split panes. Runs `claude` or any shell command, starts in the project root, with good rendering, input and copy/paste.
- **Session switching**: list and resume earlier Claude Code sessions for the project (`claude --resume` / `--continue`), and switch between open terminals/chats quickly.
- **Wayland and tiling fit**: a native window that tiles, floats and resizes correctly under Hyprland, uses Omarchy's theme/fonts where practical, and is fully keyboard-driven.

Present but basic (usable, not polished):
- **File browser**: a project-root tree with quick-open (fuzzy file search).
- **Git panel**: status, stage, commit, branch/worktree view. Anything beyond the basics may be stubbed or deferred.
- **Editor**: view and make light edits to files with syntax highlighting. Deeper editing may defer to the user's external editor.

Faked or stubbed freely: settings UI, persistence beyond recent projects and window state, onboarding, packaging.

## Non-goals

- Cross-platform support (macOS, Windows). Linux/Wayland/Hyprland only.
- Replacing the user's editor or a full IDE: no LSP, debugger or plugin system.
- Replacing Hyprland's tiling: no custom window manager inside the app beyond tabs and simple splits.
- Supporting a hosted or multi-user mode, accounts, sync or telemetry.
- Re-implementing Claude Code or parsing its chats into a custom chat UI. The terminal remains the chat surface.
- Production hardening, security review, performance tuning or installers (this is a prototype).

## Success criteria

1. Launching a project from the launcher into a running `claude` session works on Hyprland, keyboard-only.
2. Resuming a previous Claude Code session for a project works from inside the app.
3. Terminal quality is acceptable for daily use: 256-colour and truecolour, mouse, scrollback, copy/paste, resize, and Claude Code's TUI renders correctly.
4. Several project windows and several terminals can run at once without a crash or lost session.
5. The window tiles, floats and resizes correctly under Hyprland, on Wayland (not XWayland, if avoidable).
6. After a week of real use the user records findings in `docs/findings.md` and decides to keep, rewrite or drop it.

## Constraints

- **Platform:** Omarchy / Arch Linux, Hyprland, Wayland. Native Wayland preferred.
- **Hardware/budget:** a personal machine only. No budget, no cloud services. No special hardware.
- **Toolchain:** pinned via `mise.toml`, minimal dependencies, simple and boring tech.
- **Toolkit:** deliberately open. To be decided in Architecture with ADRs (options include a Tauri-based port or fork of Launchpad, a new Tauri app, or a native GTK4/VTE app). The Launchpad licence is Apache 2.0, so a fork is possible.
- **Terminal:** must host a real PTY. How is an Architecture decision.
- **Look and feel:** inspired by Launchpad (https://walrusquant.github.io/launchpad/), meaning a compact, dark, terminal-first layout. It must not copy its branding.
- **Privacy:** local only. Never read or transmit `.env` files or secrets. Session data stays on the machine.

## Open questions (for Architecture)

- Toolkit and terminal widget: which gives acceptable terminal latency and rendering on Wayland?
- How to list and resume Claude Code sessions: shell out to `claude --resume`, or read the session store directly?
- Should sessions survive the app closing (e.g. backed by tmux), or is that a later concern?
- Fork Launchpad or start fresh? Depends on how much of it is macOS-specific.
