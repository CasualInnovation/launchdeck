# 0007 Core crate, persistence and language boundary

Status: accepted (2026-11-23, Gate A: kept after the prototype, see docs/reviews/gate-a-evidence.md)

## Context
The toolkit may be replaced later, and the app must restore pins, active projects and window state. Rust is the main language, Python only if needed.

## Options considered
- State logic inside the GTK app: faster to start, but couples everything to GTK.
- **Toolkit-free `core` crate plus a state file.** Slightly more structure now.
- SQLite for state: more than a handful of pins and paths needs.

## Decision
A Cargo workspace with `core`, `markdown` and `app`. `core` owns `Project`, `Pin`, `Workspace` and (de)serialisation. State is a TOML file at `$XDG_STATE_HOME/launchdeck/state.toml` (fallback `~/.local/state/launchdeck/`), written on change, atomically. Config (theme overrides, `$EDITOR` handling) is separate, in `$XDG_CONFIG_HOME/launchdeck/config.toml`. The app never reads `.env` files or secrets. Rust only; Python is allowed later for tooling, not the app.

## Consequences
- `core` and `markdown` are unit-testable without a display.
- A shell rewrite reuses them.
- Human-readable, hand-editable state; no migration tooling until the format stabilises (state carries a `version` field).
