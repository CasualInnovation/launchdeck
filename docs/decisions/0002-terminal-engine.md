# 0002 Terminal engine

Status: accepted (2026-11-10, T-02 spike: measurements in docs/findings.md, human judged look and feel good)

## Context
The terminal is the main viewport and hosts Claude Code's TUI: truecolour, mouse, bracketed paste, scrollback, resize, IME, possibly newer keyboard protocols. It must not feel worse than the user's current terminal.

## Options considered
- **VTE widget (`vte4`).** Complete widget (PTY, selection, mouse, scrollback, IME, copy/paste). Latency reported near the fastest terminals on recent versions, though one comparison still favoured wezterm. Rendering path is not under our control.
- **`alacritty_terminal` + custom renderer.** Full control and a higher ceiling, but selection, mouse, IME, paste and keyboard handling are our work. `cosmic-term` shows it can be done.
- **`libghostty-vt`.** Newest and least proven: VT state only, needs Zig, narrow platform listing, licence not verified.
- `wezterm-term` rejected: no maintenance evidence.

## Decision
Use the VTE widget, spawned via `spawn_async` in the project root, behind the `TerminalView` seam.

## Consequences
- A working, tested terminal immediately; effort goes to the UX under test.
- The spike (feel versus the user's terminal, Claude Code TUI behaviour) decides whether this stands. If it fails, replace `TerminalView` with an `alacritty_terminal` implementation.
- Scrollback is capped (default 10,000 lines) to bound memory.
