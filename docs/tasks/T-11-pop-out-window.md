---
status: todo
depends: [T-08]
---
# T-11 - Pop-out window

## Goal
A markdown file can open in its own window so Hyprland tiles it next to the terminal (ADR 0005).

## Acceptance criteria
- [ ] A "pop out" action on a read-mode tab and on a pin opens the file in a second `ApplicationWindow` in the same process, sharing state with the main window.
- [ ] The window has a stable class and title (for Hyprland rules) and tiles as a normal toplevel on Wayland.
- [ ] The pop-out reloads on file change like a tab, and closing it does not affect the main window.
- [ ] Closing the main window closes pop-outs and quits.
- [ ] Moving a document between a tab and a pop-out works in both directions.

## How to verify
Pop out a document, show Hyprland tiling it next to the terminal (`hyprctl clients`, screenshot), edit the file and see it reload, and close it.
