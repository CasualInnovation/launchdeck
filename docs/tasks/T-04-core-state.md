---
status: todo
depends: [T-01]
---
# T-04 - Core: workspace state and persistence

## Goal
The toolkit-free `core` crate (ADR 0007) with pins, active projects and a TOML state file.

## Acceptance criteria
- [ ] Types: `Project` (path, name), `Pin` (markdown file path), `Workspace` (ordered pins, ordered active projects, last selected project).
- [ ] Operations: add/remove pin, load (add) / unload (remove) project, reorder, and no duplicates. Unload only removes from the list and touches no files.
- [ ] State is saved atomically to `$XDG_STATE_HOME/launchdeck/state.toml` (fallback `~/.local/state/launchdeck/`) with a `version` field, and loaded at start; a missing or corrupt file gives an empty workspace plus a logged warning, never a crash.
- [ ] A function builds the terminal command for a project (`claude --continue`, `claude --resume`, or a shell) without importing GTK.
- [ ] Unit tests cover the operations, round-trip, corrupt file, and atomic write.

## How to verify
`cargo test -p core` passes; show a saved `state.toml` and the loaded result.
