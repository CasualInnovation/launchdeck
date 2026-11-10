---
status: todo
depends: [T-05, T-06]
---
# T-08 - Markdown read-mode tab

## Goal
Opening a pinned markdown file shows it rendered in a tab next to the terminal, with a one-action way back to the terminal.

## Acceptance criteria
- [ ] Activating a pin opens (or focuses) a read-mode tab for that file in the current project's tab bar; the terminal tab stays first and reachable by one keybind.
- [ ] The tab hosts a lazily created, reused WebKitGTK view that loads the HTML from the `markdown` crate behind the `RenderedDoc` seam.
- [ ] The view is locked down: no network, only the bundled script, external links open in the default browser, links to other local `.md` files open as new tabs.
- [ ] The file is watched (`notify`); on change the view reloads and keeps its scroll position.
- [ ] Mermaid diagrams render; a malformed one shows its source and error.
- [ ] "Edit" opens the file in `$EDITOR` in a new terminal tab.
- [ ] Open time and WebKit memory are measured against the budgets.

## How to verify
Open `docs/architecture.md` (with its diagrams) from the sidebar, edit it in another window and see it reload in place, and switch back to the terminal with one keybind. Show the measurements.
