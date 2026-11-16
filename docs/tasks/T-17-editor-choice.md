---
status: doing
depends: [T-13]
---
# T-17 - Choose the editor

## Goal
Let the user pick the editor used by Edit, and tell them what is used by default.

## Acceptance criteria
- [x] A setting for the editor command; default is `$VISUAL`, then `$EDITOR`, then `nano`.
- [x] The settings view (T-16) shows which editor is in effect and where it came from.
- [ ] Editors that run in the terminal (neovim, nano, helix, vim, micro) are verified to open, edit, save and close in a tab; findings recorded. Only nvim is installed here, so only nvim is verified; the others need the human or an install.
- [x] Known GUI editors (code, codium, cursor, zed, subl, gedit) are started with `--wait`, so the tab stays until the file is closed. Sublime Text (`subl --wait`) confirmed by the human on 2026-11-16: it opens in its own window and the tab waits (with a message since the same day). Others not run; unknown GUI editors that return at once still close their tab.

## How to verify
Run the app and exercise each criterion; the human confirms the feel.
