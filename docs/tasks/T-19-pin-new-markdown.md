---
status: todo
depends: [T-09, T-15]
---
# T-19 - Pin a markdown file that does not exist yet

Source: `~/Projects/JOURNAL.md` (finding: pinning needs an existing file).

## Goal
Pinning a markdown file no longer requires the file to exist: the human can create it in the place they want while pinning.

## Acceptance criteria
- [ ] The pin chooser (Ctrl+Alt+M) offers "New file…" next to the existing choices; the location starts at `~/Projects` (a configurable root once T-20 is done) and can be changed.
- [ ] The new file gets a `.md` extension if the name has none, missing parent folders are created, and an existing name is refused with a visible error (same validation as `create_entry`).
- [ ] The file is created empty, pinned and opened (read-mode tab, or the editor when empty, whichever T-15 does for a new file).
- [ ] Core logic (validation, parent creation) has unit tests; nothing is created if pinning fails.

## How to verify
Run in a sandbox with `XDG_STATE_HOME` set to a temp dir: pin a new `notes/todo.md`, check the file exists and the pin is listed and survives a restart.
