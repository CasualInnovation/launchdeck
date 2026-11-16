---
status: doing
depends: [T-09, T-16]
---
# T-26 - Reorder and sort projects and pins

Source: `~/Projects/JOURNAL.md` 2026-11-12: drag and drop to reorder projects and pinned files; sorting by last used and alphabetical, and other common orders.

## Acceptance criteria
- [x] Projects and pins can be reordered by dragging a row onto another one; the new order is saved and restored. Keyboard: Alt+Up / Alt+Down moves the focused project or pin one step (no wrapping).
- [x] A sort button next to each list's `+` rearranges it once by Alphabetical, Last used or Recently added. "Last used" is stamped when a project is selected or a pin opened and, with the time added, is saved in `state.toml` (`[[stamps]]`; old files still load; tested). *Changed from the first draft ("sort modes" that stay active, with dragging disabled): a list that re-sorts while you work makes rows jump under the mouse, and a one-time sort keeps Manual order, dragging and Ctrl+Alt+1..9 trivially consistent. Recorded in `docs/open-decisions.md`.*
- [x] Ctrl+Alt+1..9 and Ctrl+Alt+Up/Down follow the order shown (they use the saved list, which is the shown list).
- [x] Ordering logic is pure code in `launchdeck-core` with unit tests (stable ties, missing times last, no item lost or duplicated, round trip through the state file).

## Status
Built; core tests pass (56 in the state test file, 7 new). Not tried in the running app: the human should drag a project and a pin onto another one, press Alt+Up/Down on a focused row, use both sort buttons, and restart to see the order kept. Known limit: while a drag hovers there is no drop marker; the dragged row moves to the target's position (below it when dragging down, above it when dragging up).

## How to verify
Sandbox run with a virtual mouse: drag the third project to the top, restart, order kept; switch to Alphabetical and Last used and compare with the state file.
