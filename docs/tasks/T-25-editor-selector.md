---
status: doing
depends: [T-17]
---
# T-25 - Editor selector instead of a command box

Source: `~/Projects/JOURNAL.md` 2026-11-14: the editor setting should be a selector of the editors installed on the machine; the current box is hard to understand.

## Acceptance criteria
- [x] Settings shows a drop-down of the editors found on `PATH` from a known list (at least nvim, vim, vi, hx/helix, nano, micro, emacs in terminal mode), plus "Default (what `$VISUAL`/`$EDITOR` says: <name>)" and "Custom command…" (the old box, shown only for this choice).
- [x] The Omarchy wrapper counts as its underlying editor in the list and in "Default" (as in T-17).
- [x] The choice is saved in `state.toml`; existing `editor` values still work and show as "Custom…" if they match no listed editor.
- [x] Listing installed editors is a pure function in `launchdeck-core` taking the PATH, with unit tests (temp dir with fake executables).
- [x] Each editor in the list has a known quit sequence or falls back to the confirm dialog (from T-17), so the selector never offers a choice that breaks tab closing.

## Status
Built; core logic tested (49 tests in the state test file, 4 new: PATH detection in list order and by program name, the execute bit, mapping a saved setting to Default / Installed / Custom, unique commands). Not seen in the running app. On this machine only nvim and vi are installed, so the drop-down should list "Neovim" and "Vi" plus the Default entry ("Default: nvim ($EDITOR)", since the Omarchy wrapper counts as the editor it starts) and "Custom command…". Choices: a saved command that is no longer installed stays visible as Custom instead of being replaced; picking Custom shows the box and only changes the setting when Enter is pressed; editors without a known quit sequence (emacs, kakoune) and the graphical ones are offered anyway because closing their tab falls back to the confirm dialog (T-17), and graphical ones get `--wait`. Still unverified, as in T-17: that vim, helix, nano, micro, emacs and the graphical editors open, save and close correctly in a tab.

## How to verify
Sandbox with a fake PATH holding two editors: the drop-down lists exactly those; picking one opens files in it.
