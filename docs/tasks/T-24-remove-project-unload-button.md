---
status: doing
depends: [T-09]
---
# T-24 - Remove the unload button on project rows

Source: `~/Projects/JOURNAL.md` 2026-11-13: the unload icon on a project does not work and should go, so a project is not unloaded by mistake.

## Acceptance criteria
- [x] Project rows no longer have an unload button. Pin rows keep their unpin button unless the human says otherwise (the journal only mentions projects).
- [x] Unloading stays possible on purpose: the Delete key on a project row and a right-click "Unload project" item, both asking first (the confirmation is new for the key).
- [x] Root cause of "does not work" is noted in `docs/findings.md` (the button may be hit-tested wrongly, or it was working and unloading was too easy to trigger); if it is a bug in shared row code that also affects the pin button, fix that too.
- [x] `CLAUDE.md` keybindings text ("the buttons on each row do the same") is updated in the same commit.

## Status
Done in code, build passes; not yet tried by the human. Root cause: the button was created in `tree.rs` (icon and tooltip) but no click handler was ever connected, so it never did anything; the pin rows' button is a different widget (`item_row`) and is wired. The Delete key and the right-click "Unload" now ask first (`ask_unload` in `ui.rs`).

## How to verify
Sandbox run with two projects: no button on project rows; Delete asks, Cancel keeps the project, Confirm unloads it; state file matches.
