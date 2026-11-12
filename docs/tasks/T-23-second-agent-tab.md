---
status: todo
depends: [T-07, T-16]
---
# T-23 - Open opencode (or another agent) as a tab beside Claude Code

Source: `~/Projects/JOURNAL.md`.

## Goal
Start a second agent in the project folder as its own terminal tab, next to the Claude Code tab. This stays inside the vision's terminal scope ("runs `claude` or anything else"): it is a terminal tab, not a new chat UI.

## Acceptance criteria
- [ ] A new-tab action (menu on the tab bar `+`, plus a shortcut) offers "Shell", "Claude Code" and "opencode"; the agent tab starts in the project root and keeps its scrollback while the project is parked.
- [ ] The agent commands are a list in settings (name and command; defaults `claude` and `opencode`), saved in `state.toml`; a command that is not installed shows an error in the tab or a message, not a crash.
- [ ] The tab title shows the agent name; closing the tab ends the process after the same confirmation as other running terminals.
- [ ] Core change (list, defaults, old state files) has unit tests.

## How to verify
Sandbox with `LAUNCHDECK_TERMINAL_CMD` and a fake `opencode` script on PATH; check cwd and tab title.
