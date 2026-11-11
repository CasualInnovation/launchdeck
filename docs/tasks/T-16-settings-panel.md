---
status: todo
depends: [T-13]
---
# T-16 - Settings button

## Goal
A settings button at the bottom of the sidebar that switches dark/light theme and is the home for later settings.

## Acceptance criteria
- [ ] A button under the project list opens a settings popover or dialog.
- [ ] It switches dark/light; the choice is persisted in state and overrides the Omarchy mode (with an "Follow Omarchy" option).
- [ ] Terminal, sidebar and markdown change without a restart (also fixes "theme read at start only").
- [ ] Settings are stored in the existing state file and documented in `docs/architecture.md`.

## How to verify
Run the app and exercise each criterion; the human confirms the feel.
