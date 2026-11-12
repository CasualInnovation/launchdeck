---
status: todo
depends: [T-10, T-12]
---
# T-21 - File-type icons in the tree

Source: `~/Projects/JOURNAL.md` (all files share one icon).

## Goal
Files in the tree, quick-open and pins are recognisable by type (`.c`, `.cpp`, `.rs`, `.lua`, `.md`, `.toml`, …) and the icons follow the light/dark theme.

## Acceptance criteria
- [ ] Short comparison of options recorded in `docs/findings.md` before choosing: the installed GTK/Adwaita icon theme (mime-type icons), a bundled open-licence set (licence checked and noted), or a small hand-drawn set. Default pick: the option with the least new dependencies that still distinguishes languages.
- [ ] At least markdown, C/C++, Rust, Lua, shell, JSON/TOML/YAML, images, plain text and a generic fallback have distinct icons; folders keep theirs.
- [ ] Icons are legible in both the Dark and Light themes (recoloured or two variants) and stay aligned with the names (T-18 alignment).
- [ ] The mapping from file name to icon is a pure function in `launchdeck-core` with unit tests; bundled assets (if any) live in `assets/`.

## How to verify
Screenshot of a mixed folder in dark and light; unit tests.
