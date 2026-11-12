---
status: todo
depends: [T-09, T-16]
---
# T-20 - Configurable projects root

Source: `~/Projects/JOURNAL.md`.

## Goal
`~/Projects` is the default, not a hard-coded location, so someone who keeps repos elsewhere can use the add-project list, the pin chooser and the new-file location.

## Acceptance criteria
- [ ] Settings has a "Projects folder" row (folder chooser plus the current path); empty means `~/Projects`. Saved as `projects_root` in `state.toml` (old files read as the default; test added).
- [ ] The add-project fuzzy list (Ctrl+Alt+N), Browse start folder and the pin chooser use the setting. A missing folder shows a clear message, not an empty list.
- [ ] Changing it applies without a restart; loaded projects and pins are not touched.

## How to verify
Sandbox run: point the root at a temp folder with two repos, check the add list shows exactly those.
