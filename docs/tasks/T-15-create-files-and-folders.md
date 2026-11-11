---
status: done
depends: [T-13]
---
# T-15 - New file and new folder from the sidebar

## Goal
Create a file or folder inside a project from the file tree (right-click menu and a key), then open the new file.

## Acceptance criteria
- [x] Right-click on a folder (or project) offers "New file" and "New folder"; `n` / `Shift+N` do the same for the selected row (a file row uses its folder).
- [x] A name box opens inside the tree, in the target folder (first row), and rejects empty names, absolute paths and `..`, and names that already exist; `a/b.md` creates the missing folders.
- [x] A new file opens in the editor (an empty markdown file has nothing to read); a new folder appears in the tree through the folder monitor.
- [x] Core logic (validation, creation) is in `launchdeck-core` with tests.

## How to verify
Run the app and exercise each criterion; the human confirms the feel.
