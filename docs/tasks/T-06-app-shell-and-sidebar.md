---
status: todo
depends: [T-02, T-04]
---
# T-06 - App shell and sidebar

## Goal
The main window layout from `docs/architecture.md`: sidebar with pinned files on top and active projects below, a main viewport, and a tab bar. Data comes from `core`; the viewport is still empty.

## Acceptance criteria
- [ ] Window with a left sidebar (PINNED FILES section, PROJECTS section) and a main area with a tab bar and a stack.
- [ ] Sidebar lists pins and active projects from the saved workspace and updates when the workspace changes.
- [ ] Selecting a project switches the main stack page for that project (placeholder content for now) and is remembered in state.
- [ ] Fully keyboard navigable: move in the sidebar, select, switch project (keybinds documented in `CLAUDE.md`).
- [ ] The app opens and exits cleanly with an empty state file and with a populated one.

## How to verify
Seed a `state.toml` with two projects and three pins, run the app, show a screenshot, switch projects by keyboard, restart and confirm the selection is restored.
