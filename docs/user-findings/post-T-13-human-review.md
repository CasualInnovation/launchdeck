# Human verification and tests 2026-11-11

Claude has completed up to T-13 and requested human verification.

## Look and feel and stuff

Opened a project, tried scrolling and typing. Noticed that there's no way to create new folders or files. Had to manually do it through terminal and then open the new file (this file) and start working on my findings.

Overall feel is great, like the style and the way one navigates. 

Claude loads without an issue, and if there's a session available it opens nicely.

Noticed that it isn't possible to close a tab by clicking mouse-3 (middle mouse wheel) on the tab.

Needs a hotkey to swap between read and view of markdown files. The edit button works great but can be quicker if I use keyboard for most things.

At the bottom of the left panel (under projects) it would be nice with a settings button where I can switch dark/light theme and other specific settings of the applications (to be implemented in the future).

Defaulting to $EDITOR is great, but if the user wishes to use something else we should support that. Or if they don't know what editor is their default is should also inform them of that. neovim works great, would other editors break the application (add for verification later on, at this time neovim is the only i use so no rush).

If i close an opened and edited file, it looks like the changes are lost without any way to recover them. Warn the user before closing an editor with unsaved changes. (now i get a swap warning when i open this file since i tried to close without saving).

## Last finds after review fixes.

mouse3 closes tabs, OK.
ctrl + alt + e opens editor. 
  if i click ctrl + alt + e again it switches back to preview.
  if i yet again click ctrl + alt + e nothing happens.

  Would be good if the shortcut seemlessly swapped between the tab for preview and edit. Currently I have to lift ctrl+shift and press them again before I can get back to the editor. 

Attempting to close edit now always warns, regardless of changes in the file or not. If there are no unsaved edits it should allow user to quickly close it without the warning.
