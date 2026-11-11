---
status: todo
depends: [T-13]
---
# T-17 - Choose the editor

## Goal
Let the user pick the editor used by Edit, and tell them what is used by default.

## Acceptance criteria
- [ ] A setting for the editor command; default is `$VISUAL`, then `$EDITOR`, then `nano`.
- [ ] The settings view (T-16) shows which editor is in effect and where it came from.
- [ ] Editors that run in the terminal (neovim, nano, helix, vim, micro) are verified to open, edit, save and close in a tab; findings recorded.
- [ ] GUI editors (for example code, zed) that return immediately are detected and do not close the tab as if they had failed.

## How to verify
Run the app and exercise each criterion; the human confirms the feel.
