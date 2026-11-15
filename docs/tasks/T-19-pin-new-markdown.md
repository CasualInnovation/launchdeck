---
status: done
depends: [T-09, T-15]
---
# T-19 - Pin a markdown file that does not exist yet

Source: `~/Projects/JOURNAL.md` (finding: pinning needs an existing file).

## Goal
Pinning a markdown file no longer requires the file to exist: the human can create it in the place they want while pinning.

## Acceptance criteria
- [x] Creating a new pinned file is a small dialog of our own (folder + name; "Change folder…" opens a folder chooser that can make folders) that starts next to the selected project, else in `~/Projects` (the configurable root once T-20 is done). Ctrl+Alt+Shift+M opens it; Ctrl+Alt+M still opens the existing-file chooser in one action; the pin button opens a small menu with both. (Decision: a separate shortcut, so pinning an existing file stays a single action as the vision requires.)
- [x] The new file gets a `.md` extension if the name has none, missing parent folders are created, and an existing name is never offered for replacing: the name box turns red, the message says the name is taken and Create is disabled (`check_new_markdown` in core, shared with the creation code).
- [x] The file is created empty, pinned and opened in the editor, as T-15 does for a new file. Without a loaded project it is pinned and the app says so in the log.
- [x] Core logic (validation, parent creation) has unit tests; nothing is created if pinning fails.

## Status
Bug found by the human's first try (2026-11-15): Ctrl+Alt+Shift+M opened the old dialog because the key handler lowercases the key before matching, so the Shift variant was unreachable. Fixed by checking for `M` before the lowercase match.

Built; `cargo test --workspace` passes (core: 41 tests, 5 of them new). **Not exercised in the running app**: a scripted run was abandoned because the test window could not be given focus without sending keys to the human's own windows. The human should check: Ctrl+Alt+Shift+M and the pin-button menu, the save dialog (start folder, typing a name without extension, creating a folder), that the new file is pinned and opens in the editor, and the error box when the name exists.

## How to verify
Run in a sandbox with `XDG_STATE_HOME` set to a temp dir: pin a new `notes/todo.md`, check the file exists and the pin is listed and survives a restart.
