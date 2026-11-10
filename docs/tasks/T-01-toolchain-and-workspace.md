---
status: todo
depends: []
---
# T-01 - Toolchain and workspace

## Goal
A buildable Cargo workspace with pinned toolchain and the system libraries in place, proven by an empty GTK4 window.

## Acceptance criteria
- [ ] `mise.toml` pins Rust (1.92+) and the build works via `mise install`.
- [ ] Workspace has `crates/core`, `crates/markdown`, `crates/app` (empty libs / a binary), `assets/`, `spikes/`, and a `.gitignore` entry for `target/`.
- [ ] System packages `vte4` and `webkitgtk-6.0` are installed (**human installs with pacman; the agent has no sudo**). gtk4 4.24 is already present.
- [ ] Crate versions and licences for gtk4, vte4, webkit6, comrak, syntect, ammonia, notify, serde, toml, directories are checked and recorded in `docs/findings.md` (any licence problem or missing version is flagged).
- [ ] `cargo run -p app` opens a blank GTK4 window on Wayland (native, not XWayland).
- [ ] `CLAUDE.md` "Commands" section is filled in.

## How to verify
Run `mise install && cargo build --workspace && cargo run -p app`; confirm the window with `hyprctl clients` (class set, not XWayland). Show the output and the findings entry.
