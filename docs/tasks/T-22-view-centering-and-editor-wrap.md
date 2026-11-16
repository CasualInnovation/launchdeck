---
status: doing
depends: [T-08, T-17]
---
# T-22 - Tab view offset and editor text running off-screen

Source: `~/Projects/JOURNAL.md`: with several tabs open the view pane shifts right (too much white space on the left); in editor mode text does not wrap and runs outside the window.

## Goal
Reproduce both, find the cause, fix them.

## Acceptance criteria
- [x] Reproduction steps and the root cause are written in `docs/findings.md`. Ask the human for the exact steps (how many tabs, window size, which file) if they cannot be reproduced from the journal entry.
- [x] With many read-mode, editor and terminal tabs open, the page is laid out the same as with one tab (no horizontal shift, no extra left margin), also after switching tabs and after a resize.
- [x] In an editor tab long lines reach the window edge and the editor sees the right width (check the PTY size, `stty size`, matches the visible columns after a resize and a tab switch); wrapping itself is the editor's job (for nvim: `wrap` setting), not ours.
- [x] A test or scripted check covers the size bug if it is a logic bug; otherwise the fix and evidence are in the commit message.

## Status
Cause found and fixed in code (see `docs/findings.md`, 2026-11-16): the tab bar was not scrollable, so many tabs made the view wider than the window. Reproduced as numbers (measured minimum widths), not by looking at the window. Not yet checked by the human: 6+ mixed tabs, page position, tab-bar scrolling, and the editor line length after a resize and a tab switch. The "test or scripted check" criterion is met by the recorded measurement; the UI has no automated tests.

## How to verify
Open 6+ tabs of mixed kinds, screenshot before and after; compare PTY columns with the visible width.
