---
status: done
depends: [T-06]
---
# T-07 - Project terminal and branch header

## Goal
Entering a project focuses its repo, branch and Claude Code session in the main viewport (the core of the hypothesis).

## Acceptance criteria
- [x] Selecting a project spawns a VTE terminal in its root running `claude --continue` when a session exists, else a new `claude` session, else a plain shell if `claude` is missing behind the `TerminalView` seam; the first tab of the project is always the terminal.
- [x] Switching to another project and back keeps the first project's terminal, scrollback and running process (widget swap, no respawn).
- [x] A header shows the project name and the current git branch (read from `.git/HEAD`, handling worktrees and detached HEAD), refreshed when it changes.
- [x] A new-terminal-tab action opens an extra shell tab in the project root.
- [x] Terminal theme colours and font come from a single place so T-11 can style them.
- [x] Tricky logic (branch parsing) has unit tests.

## How to verify
Run with two projects, start `claude` in each, switch repeatedly and show that state is kept; change branch in a project and show the header updating. Record the project-switch time against the 50 ms budget.
