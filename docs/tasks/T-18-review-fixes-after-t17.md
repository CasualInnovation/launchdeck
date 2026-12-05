---
status: done
depends: [T-15, T-16, T-17]
---
# T-18 - Fixes from the T-15..T-17 review

Source: `docs/user-findings/post-T-17-human-review.md`.

## Acceptance criteria
- [x] Folder and file icons are vertically centred with their names in the tree.
- [x] New file / folder is typed in the tree itself, in a row inside the target folder (like a code editor's explorer), not in a dialog. Errors show as a red box with a tooltip; Escape or clicking elsewhere cancels; `Backspace`/`Delete` while typing never unload a project.
- [x] Right-click offers "Move to Trash" for files and folders, after a confirmation; trashing is recoverable. A failure is reported, nothing is deleted silently.
- [x] The right-click menu looks like a normal GTK menu (flat items, separators, rounded popover, hover highlight in the theme colours), grouped as open / create / trash.

## How to verify
Run the app, right-click files and folders, press `n` / `Shift+N`. Verified by the agent with a virtual mouse (right-click, menu click, confirm click) and key presses; see `docs/findings.md`.
