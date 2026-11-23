# 0005 Pop-out windows

Status: accepted (2026-11-23, Gate A: kept after the prototype, see docs/reviews/gate-a-evidence.md)

## Context
A file can open as a tab in the main viewport, or pop out so that Hyprland tiles it next to the terminal. Pop-outs must stay in sync with app state (pins, file changes).

## Options considered
- **Second `ApplicationWindow` in the same process.** Shared state, simple, tiled by Hyprland like any toplevel.
- **Separate process per pop-out.** Isolation, but needs IPC to stay in sync, and a heavier startup.

## Decision
Same process, one `gtk::Application`. A pop-out is an `ApplicationWindow` holding the same `RenderedDoc` view. State lives in one app model and windows re-render on change events. Closing the main window quits the app and closes pop-outs.

## Consequences
- Simple state sharing, low memory.
- A crash in one window takes down the app (acceptable for a prototype).
- Window class/title are set so users can write Hyprland rules for pop-outs.
