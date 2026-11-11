---
status: done
depends: [T-06]
---
# T-09 - Add, pin, unload and reload

## Goal
The user can manage what is active: pin and unpin markdown files, add (load) a project, and unload and reload it, all persisted.

## Acceptance criteria
- [x] Pin a markdown file via a file chooser and via a path argument on the command line (`launchdeck file.md`); unpin from the sidebar.
- [x] Add a project folder (chooser, or `launchdeck ~/Projects/x`); a fuzzy list of folders under `~/Projects/` is offered.
- [x] Unload removes the project from the view only; its terminal process and files are untouched. Reload adds it back at the same position and its terminal is reused if still alive.
- [x] Pins and active projects are restored after a restart (matches the vision's success criterion 1).
- [x] Paths that no longer exist are shown as unavailable and do not crash the app.

## How to verify
Pin two files, add two projects, unload and reload one, restart the app, and show the sidebar before and after plus `state.toml`.
