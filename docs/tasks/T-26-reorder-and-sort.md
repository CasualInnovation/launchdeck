---
status: todo
depends: [T-09, T-16]
---
# T-26 - Reorder and sort projects and pins

Source: `~/Projects/JOURNAL.md` 2026-11-12: drag and drop to reorder projects and pinned files; sorting by last used and alphabetical, and other common orders.

## Acceptance criteria
- [ ] Projects and pins can be reordered by dragging; the new order is saved and restored. A keyboard way exists too (for example Alt+Up / Alt+Down on a focused row).
- [ ] Sort modes for each list, chosen in settings or a small sort button: Manual (default, the dragged order), Last used, Alphabetical, Recently added. "Last used" is updated when a project is entered or a pin is opened and is saved in `state.toml` (old files still load; test added).
- [ ] While a non-manual sort is active, dragging is disabled or switches the list back to Manual, with the choice visible; Ctrl+Alt+1..9 and Ctrl+Alt+Up/Down follow the order shown.
- [ ] Ordering logic is pure code in `launchdeck-core` with unit tests (stable ties, missing timestamps).

## How to verify
Sandbox run with a virtual mouse: drag the third project to the top, restart, order kept; switch to Alphabetical and Last used and compare with the state file.
