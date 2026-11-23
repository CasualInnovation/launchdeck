# Gate A evidence for the keep / rewrite / drop decision (T-14)

Prepared 2026-11-23 for the human. Evidence only; the decision (open-decisions item 8) is the human's. Sources: the human's journal entry of 2026-11-22, `docs/performance.md`, the code as of `b1163ff`, the ADRs, `docs/vision.md`.

## 1. The vision's own pass/fail test

| Criterion (vision, Hypothesis) | Evidence | Status |
|---|---|---|
| Live Claude Code session in a loaded project in at most 1 action | Selecting a project shows its terminal; Ctrl+Alt+1..9, Up/Down | Met (journal: "feel is great, snappy") |
| Switching projects in 1 action, keeping terminals and scrollback | Switch measured 0.3 ms; terminals persist per project | Met |
| Pinned markdown opens rendered in 1 action | Pin Enter / Ctrl+Alt+F | Met |
| File back to terminal in 1 action; pop-out tiles under Hyprland | Ctrl+Alt+W, Ctrl+Alt+E; window class and title set for rules | Met |
| User prefers it to the plain terminal workflow, in their words | Journal 2026-11-22: "PoC is a success, I like this way of organizing my work ... in-line with how my brain works" | Met |
| Fail: terminal noticeably worse than the normal one | Journal 2026-11-12: "feels snappy". Key-to-pixel was never measured by hand (T-13 human check) | No complaint; unmeasured |

The hypothesis is answered yes. Drop is not supported by any evidence. The remaining question is keep versus rewrite.

## 2. Stack questions (Gate A table)

Performance is from `tools/perf.py` on 2026-11-11 (before T-19..T-26). I did not re-run it: it opens real windows and takes keyboard focus for about a minute, and I do not do that on your live desktop. Run it when you are away (`python3 tools/perf.py`) if you want fresh numbers after the T-19..T-26 changes.

| Question | Evidence | Reading |
|---|---|---|
| VTE (ADR 0002, accepted) | Start to first terminal output 171 ms; 0.9 MB per extra terminal; idle CPU 0.00 %; Claude Code, opencode, nvim and Sublime-launching tabs all worked; no terminal complaint in the journal | Keep. No evidence for `alacritty_terminal`, which would mean writing our own rendering and input |
| WebKitGTK read-mode (ADR 0003/0004, accepted) | First document 202 ms, then 64 ms; text docs 137 MB web process; Mermaid doc 389 MB for all WebKit processes (budget 450); web process exits when documents close | Keep for now. Memory is the cost, and only while a document is open. Native rendering would lose Mermaid unless rebuilt. Revisit only if memory matters with many pop-outs |
| GTK4 (ADR 0001, still "proposed") | Everything built so far fits: tree, pickers, drag and drop, popovers, settings, pop-outs. Pain met: popup menus built by hand, drop handlers need idle callbacks, notebook tab sizing needed a manual fit (T-22) | Keep. These are workarounds, not blockers. ADR should move to accepted |
| Session survival (ADR 0006, proposed) | Not raised in the journal. Sessions end with the app; Claude Code resumes itself | Stay as is; tmux only if you start to want it |
| `state.toml` (ADR 0007, proposed) | Holds pins, projects, window, theme, editor, root, stamps, agents. All fields `serde(default)`, old files still load. Version is 1 with no migration code | Keep. Add a migration step when the first incompatible change appears; the wishlist (panel layout, keybinds) adds fields, which the default mechanism handles |

## 3. Code health (what a rewrite would throw away or keep)

- About 5,500 lines of Rust. `launchdeck-core` (toolkit-free, about 1,300 lines) has 63 tests in `crates/core/tests/state.rs` plus 16 for markdown; the `app` crate has none.
- `app` is about 4,100 lines: `ui.rs` 1,061, `tree.rs` 675, `project.rs` 654, `dialogs.rs` 513. These are the files the roadmap's refactor list targets.
- The terminal seam is leaky: `vte4::Terminal` appears directly in `project.rs` (struct fields, downcasts) and `theme.rs`, not only in `terminal.rs`. The markdown seam is clean (`webkit6` only in `markdown_view.rs`).
- `Command::new`/`gio` shell-outs are spread over 8 files (28 in `tree.rs`, mostly tests of paths and trash).
- Omarchy-specific paths: `theme.rs`, `icons.rs`, `settings.rs`, `core/editor.rs`, `core/state.rs`.
- Dependencies are few: `gtk4`, `vte4`, `webkit6`, `toml`, plus the two workspace crates.
- Release binary 7.5 MB; 56 commits on `develop`.

A rewrite would mostly redo the 4,100 `app` lines, since the core crate and the markdown crate are toolkit-free and survive any UI change. That is the main reason keeping is cheap: the parts most likely to be replaced are already behind the core crate.

## 4. What the final journal entry asks for, against the architecture

| Wish | Fits the current stack? | Needs |
|---|---|---|
| Collapse the left panel; reorder and collapse pins/projects groups | Yes (GTK paned and expanders) | Layout state in `state.toml` |
| Command palette, context-aware, everything keyboard-reachable | Yes | One action table (the shortcut-table refactor); today shortcuts are hand-matched in `ui.rs` `on_key` |
| Keybind manager panel | Yes, but only after the shortcut table exists | Typed shortcuts in `core`, stored in state |
| Settings in logical tabs | Yes | Settings is a popover now; becomes a window or page |
| Git panel following the active project, branch tree, commit messages on branch select, left-panel-like UI | Yes | `core/git.rs` is 47 lines (branch name only); needs git data via the `git` CLI or `git2` (new dependency, an ADR-level choice) |
| Know what is accessible in a session; remember approvals | Not an app feature today | Reads agent config or session data; the vision change already marked as an MVP candidate |

Nothing in the wishlist needs a different toolkit or terminal engine. Two things would make the work cheaper: the action table (palette, keybinds and shortcuts all hang off it) and moving logic out of `ui.rs` before it grows further.

## 5. Risks of keeping

1. GTK4/vte4/webkit6 binding versions: the `v4_20` feature workaround from T-01 depends on the system libraries tracking Arch; a pacman update could break the build. Gate B covers this.
2. Untested `app` crate: every UI change is checked by hand. The idle-callback and tab-fit bugs of this session were found by the human, not by tests.
3. Notebook tabs and popovers fight GTK's defaults; a custom tab bar may be needed if tab behavior keeps growing.
4. Memory under many open documents (WebKit).

## 6. Options

- **Keep (evidence favours this).** Fixes the refactors you approved (core extraction, terminal seam, action table with palette and keybinds, UI flow checks), then MVP features in your priority order (git view first). Stage changes to MVP, which needs a vision amendment (git view, status bar, context view).
- **Rewrite.** Only defensible if you want a different stack for a reason not in this evidence (for example, a non-GTK look, or cross-platform). Nothing measured supports it.
- **Drop.** Contradicted by the journal.

Unmeasured: key-to-pixel latency against your usual terminal, scrolling smoothness, and long sessions with many projects. These are quick checks for you if you want them before deciding.
