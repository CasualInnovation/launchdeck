---
status: done
depends: [T-01]
---
# T-04 - Core: workspace state and persistence

## Goal
The toolkit-free `core` crate (ADR 0007) with pins, active projects and a TOML state file.

## Acceptance criteria
- [x] Types: `Project` (path, name), `Pin` (markdown file path), `Workspace` (ordered pins, ordered active projects, last selected project).
- [x] Operations: add/remove pin, load (add) / unload (remove) project, reorder, and no duplicates. Unload only removes from the list and touches no files.
- [x] State is saved atomically to `$XDG_STATE_HOME/launchdeck/state.toml` (fallback `~/.local/state/launchdeck/`) with a `version` field, and loaded at start; a missing or corrupt file gives an empty workspace plus a logged warning, never a crash.
- [x] A function builds the terminal command for a project (`claude --continue`, `claude --resume`, or a shell) without importing GTK.
- [x] Unit tests cover the operations, round-trip, corrupt file, and atomic write.

## How to verify
`cargo test -p launchdeck-core` passes (the package is named `launchdeck-core`, directory `crates/core`, because a crate named `core` clashes with the standard library); show a saved `state.toml` and the loaded result.
