---
status: doing
depends: [T-09, T-16]
---
# T-20 - Configurable projects root

Source: `~/Projects/JOURNAL.md`.

## Goal
`~/Projects` is the default, not a hard-coded location, so someone who keeps repos elsewhere can use the add-project list, the pin chooser and the new-file location.

## Acceptance criteria
- [x] Settings has a "Projects folder" row (folder chooser plus the current path); empty means `~/Projects`. Saved as `projects_root` in `state.toml` (old files read as the default; test added).
- [x] The add-project fuzzy list (Ctrl+Alt+N), Browse start folder and the pin chooser use the setting. A missing folder shows a clear message, not an empty list.
- [x] The Add project dialog has a "New folder…" button that creates a folder with a checked name (taken names turn red and disable Create) in the projects folder and adds it as a project; the empty-folder message points to it (human request 2026-11-16).
- [x] Changing it applies without a restart; loaded projects and pins are not touched.

## Status
Built and unit-tested (core: 45 tests in the state test file, 3 new: lookup order, problem messages, saved setting with old files reading as default). Not exercised in the running app yet: the human should open Settings (Ctrl+Alt+S), press Change… under PROJECTS FOLDER, pick a folder and open Add project (Ctrl+Alt+N); also try a folder that does not exist (rename it) and an empty folder to see the message row. Decisions: `$LAUNCHDECK_PROJECTS_DIR` still wins over the setting (test hook); the pin chooser starts in the selected project, else in the projects folder.

## How to verify
Sandbox run: point the root at a temp folder with two repos, check the add list shows exactly those.
