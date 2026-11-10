---
status: todo
depends: [T-07, T-08]
---
# T-12 - Theme: Launchpad-style look with Omarchy colours

## Goal
A compact, dark, terminal-first look that follows the Omarchy theme, applied to GTK widgets, the terminal and the markdown view.

## Acceptance criteria
- [ ] One GTK CSS file styles the sidebar, tab bar, headers and dialogs in a compact, dark style (inspired by, not copying, Launchpad's branding).
- [ ] Colours and fonts are read from the current Omarchy theme/config, with hard-coded defaults as fallback; the exact files are recorded in `docs/architecture.md`.
- [ ] The same palette feeds the VTE terminal and the markdown view (light/dark variables).
- [ ] Switching the Omarchy theme and restarting the app changes the look.
- [ ] No hard-coded colours remain outside the theme module.

## How to verify
Screenshot the app under two different Omarchy themes, and show the terminal, sidebar and a rendered markdown file in each. The human judges the look.
