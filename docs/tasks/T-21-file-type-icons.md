---
status: doing
depends: [T-10, T-12]
---
# T-21 - File-type icons in the tree

Source: `~/Projects/JOURNAL.md` (all files share one icon).

## Goal
Files in the tree, quick-open and pins are recognisable by type (`.c`, `.cpp`, `.rs`, `.lua`, `.md`, `.toml`, …) and the icons follow the light/dark theme.

## Acceptance criteria
- [x] Short comparison of options recorded in `docs/findings.md` before choosing: the installed GTK/Adwaita icon theme (mime-type icons), a bundled open-licence set (licence checked and noted), or a small hand-drawn set. Default pick: the option with the least new dependencies that still distinguishes languages.
- [x] At least markdown, C/C++, Rust, Lua, shell, JSON/TOML/YAML, images, plain text and a generic fallback have distinct icons; folders keep theirs.
- [x] Icons are legible in both the Dark and Light themes (recoloured or two variants) and stay aligned with the names (T-18 alignment).
- [x] The mapping from file name to icon is a pure function in `launchdeck-core` with unit tests; bundled assets (if any) live in `assets/`.

## Status
Built and unit-tested (`file_kind`: 19 kinds, case and directories ignored). The comparison is in `docs/findings.md`. Not yet looked at in the running app: the human should check the tree, Ctrl+Alt+O quick-open and the pinned files in the dark and light themes (Settings), the colours per group, and the alignment with the names.

## How to verify
Screenshot of a mixed folder in dark and light; unit tests.
