# Roadmap: launchdeck

Status: **draft, not approved** (2026-11-15; decisions 1-7 and 9 answered 2026-11-22, see `docs/open-decisions.md`; T-14 keep/rewrite/drop still open). Sources: `~/Projects/JOURNAL.md` findings of 2026-11-12 to 2026-11-14 (quoted in `docs/findings.md`), `docs/vision.md`, `docs/architecture.md`, the ADRs.

Stages follow the human's PoC -> MVP -> RC.1 wording. The project's current stage in `CLAUDE.md` is **Prototype**, which is the PoC stage here. Entering MVP changes the stage, so it needs the human's approval (and an amended `docs/vision.md`).

Each stage ends with a **review gate**: the stack is reviewed against what was learned, a refactor list is agreed, ADR statuses are updated, and only then does the next stage start. The review is a short written report (`docs/reviews/<stage>.md`), not new features.

```
Prototype (now)  ->  Gate A  ->  MVP  ->  Gate B  ->  RC.1  ->  Gate C (release)
 T-14 decision        stack      production   stack      hardening,     go / no-go
 keep/rewrite/drop    review     quality,     review     packaging
                                 minimal scope
```

## Stage 1: Prototype (current)

Goal (from the vision): answer whether project-first navigation beats "terminal, `cd`, `claude --resume`". Real on the surface under test, fake elsewhere.

In the queue (all small, none changes the architecture):

| Task | What |
|---|---|
| T-22 | Tab view offset and editor text running off-screen (bug) |
| T-24 | Remove the unload button on project rows |
| T-19 | Pin a markdown file that does not exist yet |
| T-20 | Configurable projects root |
| T-25 | Editor selector of installed editors |
| T-26 | Reorder (drag and drop) and sort projects and pins |
| T-21 | File-type icons |
| T-23 | Second agent tab (opencode) next to Claude Code |
| T-14 | A week of real use, then keep / rewrite / drop |

Still unverified from earlier reviews (carry into T-14): editors other than nvim, changing the editor in settings, trashing a file open in an editor tab or pop-out, key-to-pixel feel measured by hand.

### Gate A: end of Prototype (the T-14 decision)

Stack review. For each item, the evidence is the week of use plus `tools/perf.py`:

| Question | Where it comes from | Possible outcome |
|---|---|---|
| Is VTE good enough day to day (latency, rendering, keys, copy/paste)? | ADR 0002, vision fail condition | Keep, or move `TerminalView` to `alacritty_terminal` |
| Is WebKitGTK worth its memory and first-load cost for read-mode? | ADR 0003/0004, `docs/performance.md` | Keep, or the native-widget pipeline from ADR 0003 |
| Is GTK4 (gtk4-rs) still the right toolkit for the UI that grew (tree, pickers, settings, pop-outs)? | ADR 0001 | Keep; rewrite is only on the table if the first two answers say so |
| Do sessions need to survive closing the app? | ADR 0006 | Stay as is, or tmux-backed sessions |
| Is `state.toml` still enough once ordering, last-used, editors and agent lists are in it? | ADR 0007 | Add a schema version and migration, or move to a small database |

Refactor list to agree at this gate (candidates seen from the code size and layout; confirm by reading before committing to any):
- `crates/app` holds most of the code (`ui.rs` about 800 lines, `tree.rs` about 600, `project.rs` about 500). Move logic that does not need GTK (selection rules, ordering, list models, name validation, editor and agent lookup) into `launchdeck-core` so it is unit-tested; keep `app` as widgets and wiring.
- Make the `TerminalView` and `RenderedDoc` seams real interfaces if the app calls VTE or WebKit directly outside them.
- Replace stringly-typed settings and key handling with typed settings and one table of shortcuts (CLAUDE.md lists them by hand today).
- Decide what the prototype's fakes become (theme re-read only at start, Omarchy-specific paths, `gio trash` shelling out).
- Tests: the app crate has none; the shortcuts and tab flows are checked by hand and by `tools/perf.py`. Decide which flows get automated UI checks.

Exit: the keep / rewrite / drop decision is recorded in `docs/findings.md`, ADRs move from proposed to accepted or superseded, the vision is amended for the MVP (see the scope questions below), and the human approves moving to MVP.

## Stage 2: MVP

Goal: production quality for the one user's daily work, minimal scope. Stage change in `CLAUDE.md`; tests become required for logic, not only for tricky logic.

Candidate features, from the journal and the vision's deferred list. Order and membership are for the human to set; the right column says what must be decided first.

| Feature | Source | Needs first |
|---|---|---|
| Agent tabs as a general feature (per-project agent list, resume for each agent, tab titles) | Journal 2026-11-12 (opencode) | Builds on T-23 |
| Status bar with token usage and other agent info | Journal 2026-11-12 ("agentic first") | Where the numbers come from (Claude Code's data or status line, other agents' data) and a vision amendment: the terminal is currently the only chat surface |
| Agent context overview per project: files, tools, MCP servers and skills; global versus in the repo; context in `~/Work` | Journal 2026-11-12 | A vision amendment: "not a file browser" is a non-goal, so this has to be a defined view, not a disk browser |
| Handoff between agents (a convention for handoff files, surfaced in the app) | Journal 2026-11-12 | Agree the convention in the workflow first; the app only displays it |
| SolidCraft and Godot workflow (for example open the app from a project, show recent renders or files) | Journal 2026-11-13 | A concrete example from the human of what would help; probably one integration at a time |
| **Git information view (status, diff; not a full client). Prioritized by the human 2026-11-22** | Vision, deferred | Amend the non-goal; scope of the first view |
| Plain-text and code viewing with highlighting for non-markdown files | Vision, secondary | Priority |
| Find in document, copy link, better pop-out management | Vision gaps | Priority |
| Choose the file icons in Settings (Nerd Font glyphs now; an icon set or per-kind choices later) | Human review of T-21, 2026-11-16 | Whether to bundle an icon set (`docs/open-decisions.md` item 15) |
| Settings grown up: projects root, editor, agents, sort, theme, shortcuts | T-16, T-20, T-25, T-26 | Layout once more than a popover is needed |
| Onboarding and first-run (nothing loaded, missing `claude`, missing editor) | Vision: faked in the prototype | none |
| Session survival after the app closes | ADR 0006 | Gate A answer |

### Gate B: end of MVP

Stack and architecture review, with real data from MVP use:

- Performance against the budgets in `docs/architecture.md`, re-measured with `tools/perf.py` and 8+ projects loaded (idle CPU, memory per project, project switch, key-to-pixel).
- Dependency review: every crate and system package, licence, maintenance, and whether bindings (`vte4`, `webkit6`) still track the system libraries (the `v4_20` feature workaround from T-01).
- Data review: state file schema, migration path from earlier versions, and where agent usage data would be stored if the status bar needs history.
- Security review of the webview (no network, only the bundled script) and of everything that runs a command (editor, agents, `gio`).
- Refactor list for RC.1: whatever Gate A deferred plus what MVP features added. Typical candidates are splitting `app` into smaller crates (shell, tree, settings), a single event/state model instead of widgets sharing state, and a plugin-like seam for integrations (agents, SolidCraft, Godot) if more than one exists.

Exit: written review, refactors planned as tasks, human approves RC.1 scope.

## Stage 3: RC.1

Goal: a release candidate that others on Omarchy could install. No new features; only hardening and release work.

- Packaging: a PKGBUILD (Arch package) and desktop entry so it shows in the launcher; version number and changelog.
- Hardening: crash handling and recovery (a session or tab that dies, a missing project folder, a broken state file), error messages instead of silent failures, input validation on paths and commands.
- Performance tuning against the budgets; fix regressions found by `tools/perf.py`.
- Accessibility basics (keyboard-only use of every feature, readable contrast in both themes) and documentation (README, keybindings, settings).
- Cleanup tool for inactive projects (the vision lists it as a possible later item).
- Test coverage: automated checks for the main flows; release checklist.

### Gate C: release decision

Stack and risk review once more with a clean checkout: build from scratch on a fresh Arch install, run the full test and perf suites, review open issues. Go / no-go is the human's decision.

## Rules for the gates

- A review gate produces a written report and a task list; no feature work starts in the next stage until the human approves it.
- Refactors found at a gate are tasks like any other (own task file, tests, verified before and after), not drive-by changes.
- Anything that reverses an ADR (toolkit, terminal engine, webview, language, session model) is the human's decision, as in `CLAUDE.md`.

## Questions for the human

1. Do the stage names map as above (Prototype = PoC), and is the first gate at the T-14 decision?
2. Which of the MVP candidates are in, out, or later? Especially the status bar and the agent context overview, which change the vision's scope.
3. What would a SolidCraft and Godot workflow look like in practice (one concrete example each)?
4. Should RC.1 aim at other Omarchy users (packaging, onboarding) or stay a polished personal tool?
