# MVP draft (not approved)

Prepared 2026-11-23. Nothing here is applied: `docs/vision.md`, `CLAUDE.md` (stage) and `docs/tasks/` are unchanged until the human approves. Inputs: the open decisions answered 2026-11-22, the journal entry of 2026-11-22, `docs/reviews/gate-a-evidence.md`.

## 1. Stage change

`CLAUDE.md` stage: Prototype -> **MVP** ("production quality, minimal scope"). Consequences: tests are required for logic, the `app` crate gets automated checks for main flows, the prototype's fakes are decided one by one (task M-05), and the `Prototype` stage text in `CLAUDE.md` is replaced by the MVP text.

## 2. Vision amendment (proposed text)

Hypothesis: add "Answered 2026-11-22: met (journal entry). The project continues as an MVP."

Scope, changes:
- **Layout:** the left sidebar is customizable: it can be collapsed to give the viewport more room, and its groups (Pinned files, Projects) can be collapsed and reordered.
- **Git view (new, replaces "A full git panel is deferred"):** a read-only view that follows the active project: the branch tree, commit messages when a branch or commit is selected, working-tree status. Navigable like the sidebar. Staging, committing and rebasing stay out.
- **Keyboard first (new):** every action is reachable without the mouse, through shortcuts and a context-aware command palette (Ctrl+Shift+P style) listing what is possible where the user is. Shortcuts are configurable in Settings.
- **Settings:** grouped into logical tabs, including a keybinding panel.
- **Agents:** tabs for agents are a general feature (a per-project list, resume per agent).
- **Agent context (new, defined view):** per project, what the agent can use: files, tools, MCP servers and skills, with global versus in-repo marked. It is a fixed view of agent context, not a disk browser.
- **Status bar (new):** agent information, such as token usage, where the source of the numbers is found to be reliable.
- **Viewing:** non-markdown files with highlighting, find in document, copy link, pop-out management; the user can choose file icons.

Non-goals, changes:
- "A file manager or whole-disk browser": unchanged; the agent context view is listed as the exception, as a defined view.
- "A full git client": unchanged (read-only view only).
- "Custom chat UI: the terminal remains the chat surface": unchanged; the status bar shows information beside the terminal and does not replace it.
- "Production hardening, security review, performance tuning or installers": removed from the non-goals for MVP and moved to RC.1 (Gate B decides).

Users: still one primary user. RC.1 is the bridge towards a few other users (a PKGBUILD and desktop entry, no full onboarding).

Success criteria for the MVP (proposed): the human uses it for all daily project work for two weeks without falling back to a plain terminal for navigation; every feature of the MVP is reachable from the keyboard; performance budgets still pass with 8+ projects.

## 3. Task list (proposed order)

Files would be `docs/tasks/M-NN-...` or continue as `T-27...`; the numbering is the human's call. Each task has tests and updates docs.

Refactors first (approved 2026-11-22):
1. **Action table.** One typed table of actions (id, title, default shortcut, where it applies) in `core`; `ui.rs` dispatches from it instead of matching keys by hand; CLAUDE.md keybindings generated or checked from it.
2. **Move non-GTK logic from `app` to `core`.** Selection rules, ordering, list models, name validation, editor and agent lookup; unit tests.
3. **Real `TerminalView` seam.** `vte4::Terminal` leaves `project.rs` and `theme.rs`; the rest of the app uses the interface.
4. **Typed settings.** Replace the thread-local setting cells with one typed settings struct in core.
5. **Decide the fakes.** What theme re-read, Omarchy-specific paths and `gio trash` become; record in ADRs where needed.
6. **UI-flow checks.** Decide which flows get automated checks (tab flows, shortcuts, pin and project operations) and add them, without touching the human's live desktop.

Features, in the human's priority order (git first):
7. **Spike: git view** (confirms ADR 0008): measure `git log` on the largest project, lay out the branch graph in core (pure, tested), draw a prototype in GTK. Output: findings and the ADR status.
8. **Git view** in the app: follows the active project, branch tree, commit message on select, sidebar-like keyboard navigation.
9. **Collapsible sidebar and groups** (collapse, reorder), saved in `state.toml`.
10. **Command palette**, context aware, built on the action table.
11. **Settings in tabs, and a keybinding panel** (needs 1 and 10).
12. **Agent tabs as a general feature** (per-project agent list, resume per agent).
13. **Viewing:** code highlighting for non-markdown files, find in document, copy link, pop-out management.
14. **Icon choice in Settings** (and the bundled-icon-set decision, open-decisions 15).

Needs a decision first, so not scheduled: status bar (where the numbers come from), agent context view (the defined view; the "what is accessible in this session and remembered approvals" idea belongs here), SolidCraft and Godot (waits for your journal example), agent handoff (workflow first).

Carried human checks: T-22 tab shrinking, editors other than nvim and Sublime, key-to-pixel feel, scrolling smoothness, the Ctrl+Alt+E second-press bug (needs exact steps), trashing a file open in an editor tab or pop-out, light theme by eye.

## 4. What needs your approval

1. The stage change to MVP.
2. The amended vision text above (edited as you like).
3. The task list and its order, then I write the task files.
