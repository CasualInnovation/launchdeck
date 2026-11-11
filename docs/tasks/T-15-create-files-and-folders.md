---
status: todo
depends: [T-13]
---
# T-15 - New file and new folder from the sidebar

## Goal
Create a file or folder inside a project from the file tree (right-click menu and a key), then open the new file.

## Acceptance criteria
- [ ] Right-click on a folder (or project) offers "New file" and "New folder"; a key does the same for the selected row.
- [ ] A name prompt rejects empty names, names with `/`, and names that already exist.
- [ ] The tree shows the new entry selected; a new `.md` file opens in read-mode, other files in the editor.
- [ ] Core logic (validation, creation) is in `launchdeck-core` with tests.

## How to verify
Run the app and exercise each criterion; the human confirms the feel.
