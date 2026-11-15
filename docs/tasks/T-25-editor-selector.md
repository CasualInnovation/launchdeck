---
status: todo
depends: [T-17]
---
# T-25 - Editor selector instead of a command box

Source: `~/Projects/JOURNAL.md` 2026-11-14: the editor setting should be a selector of the editors installed on the machine; the current box is hard to understand.

## Acceptance criteria
- [ ] Settings shows a drop-down of the editors found on `PATH` from a known list (at least nvim, vim, vi, hx/helix, nano, micro, emacs in terminal mode), plus "Default (what `$VISUAL`/`$EDITOR` says: <name>)" and "Custom command…" (the old box, shown only for this choice).
- [ ] The Omarchy wrapper counts as its underlying editor in the list and in "Default" (as in T-17).
- [ ] The choice is saved in `state.toml`; existing `editor` values still work and show as "Custom…" if they match no listed editor.
- [ ] Listing installed editors is a pure function in `launchdeck-core` taking the PATH, with unit tests (temp dir with fake executables).
- [ ] Each editor in the list has a known quit sequence or falls back to the confirm dialog (from T-17), so the selector never offers a choice that breaks tab closing.

## How to verify
Sandbox with a fake PATH holding two editors: the drop-down lists exactly those; picking one opens files in it.
