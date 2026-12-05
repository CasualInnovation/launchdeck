---
status: done
depends: [T-06]
---
# T-10 - Project tree and quick-open

## Goal
Active projects expand to show their contents, and a fuzzy quick-open finds files within the active project.

## Acceptance criteria
- [x] Each project in the sidebar expands lazily to a directory tree; `.git`, `target/`, `node_modules/` and other ignored paths are hidden (respecting `.gitignore`).
- [x] Activating a markdown file opens read-mode (T-08); other text files open in `$EDITOR`. Right-click or a keybind pins a markdown file.
- [x] The tree updates when files are added or removed (file watcher), without collapsing expanded nodes.
- [x] A quick-open keybind shows a fuzzy file search scoped to the current project and opens the result.
- [x] A project with 10,000+ files expands and searches without freezing the UI.

## How to verify
Expand a large project (for example one with `node_modules`), show that ignored paths are hidden and the UI stays responsive, create a file in another terminal and watch it appear, and open a file through quick-open.
