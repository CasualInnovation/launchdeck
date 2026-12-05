# 0006 Session handling

Status: accepted (2026-11-23, Gate A: kept after the prototype, see docs/reviews/gate-a-evidence.md)

## Context
Entering a project should focus its Claude Code session. The user chose that sessions need not survive closing the app. Unload only removes a project from the view.

## Options considered
- **Run `claude --continue` / `claude --resume` inside the VTE PTY.** No dependency on Claude's storage format.
- **Read Claude's session store to list sessions.** Better UI (a session picker), but the layout is unverified and may change.
- **Back terminals with tmux/dtach.** Sessions survive the app closing, at the cost of more moving parts.

## Decision
Spawn `claude --continue` (or `--resume` for a picker) in the project's PTY. Closing the app ends its terminals; the user resumes next time. tmux/dtach backing is deferred. Reading the session store is investigated in the spike and adopted only if stable.

## Consequences
- Simple and robust now.
- Unload leaves any running terminal alone; a future cleanup tool handles inactive projects.
- Session survival can be added later behind `TerminalView` without changing `core`.
