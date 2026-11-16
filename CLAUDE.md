# launchdeck (other (prototype))

Follows the global human-in-the-loop workflow in `~/.claude/CLAUDE.md` (spec → architecture → tasks → implement → verify → ship, gate at each phase).

## Status
Phase: 4 (Implement): T-01 to T-12 and T-15, T-16 done; T-13 and T-17 done except human checks (key-to-pixel feel; editors other than nvim). Next: T-14, a week of real use by the human, then the keep / rewrite / drop decision. Open bug from the human's review: the second preview-to-edit Ctrl+Alt+E needs the keys released first. Specs, architecture and tasks approved 2026-11-10. Update this line as phases complete.

## Docs
- `docs/vision.md`, `docs/architecture.md`, `docs/decisions/`, `docs/tasks/`, `docs/roadmap.md` (draft), `docs/open-decisions.md` (decisions to go through after the prototype)

## Commands
- Toolchain: `mise install` (Rust pinned in `mise.toml`). System packages: `gtk4`, `vte4`, `webkitgtk-6.0` (installed with pacman by the human).
- Build: `cargo build --workspace`  - Run: `cargo run -p app` (binary `launchdeck`)  - Test: `cargo test --workspace`
- Performance: `python3 tools/perf.py` (see `docs/performance.md`); `LAUNCHDECK_TIMING=1` prints startup, project switch and document timings.
- Check it is native Wayland: `hyprctl clients -j` (window class `dev.launchdeck.Launchdeck`, `xwayland: false`)
- Note: `vte4`/`webkit6` need `gtk4`'s `v4_10`+ feature; the workspace enables `v4_20`.

## Keybindings (app shortcuts use the capture phase so the terminal cannot swallow them)
- Ctrl+Alt+Up / Ctrl+Alt+Down: previous / next project (wraps). Ctrl+Alt+1..9: project N.
- Ctrl+Alt+N: add a project (fuzzy list of the projects folder, `~/Projects` unless changed in Settings, Browse, or New folder to create one there); Ctrl+Alt+M: pin a markdown file, Ctrl+Alt+Shift+M: create a new markdown file and pin it (the pin button's menu offers both); Delete in the sidebar unloads the focused project (after asking) or unpins the focused file; the project right-click menu has Unload (also asks), the pin rows have an unpin button, project rows have no button. `launchdeck <folder|file.md>...` adds projects and pins from the command line.
- Reordering: drag a project row onto another project, or a pin onto another pin; Alt+Up / Alt+Down moves the focused project or pin one step. The sort buttons beside `+` in both section titles rearrange that list once (Alphabetical, Last used, Recently added).
- Ctrl+Alt+B: move focus between the sidebar and the viewport. In the sidebar: arrow keys, Enter goes into the project.
- Ctrl+Alt+O: quick-open a file in the current project (fuzzy). In the project tree: `n` new file, `Shift+N` new folder (a name box opens inside the tree; Enter creates, Escape cancels), Right/Left expand/collapse, Enter opens (markdown in read-mode, other files in $EDITOR), `p` pins a markdown file, Delete unloads the selected project or (on a file/folder) moves it to the trash after asking, right-click for a menu (open, edit, pin, new file/folder, Move to Trash; trash is recoverable).
- Ctrl+Alt+W: pop the current document out into its own window and back (also the Pop out / Dock button; `w` on a focused pin or "Open in window" in the tree menu open one directly). Pop-out windows are tiled by Hyprland: class `dev.launchdeck.Launchdeck`, title `launchdeck: <file>` (main window title is `launchdeck`).
- Ctrl+Alt+F: focus the pinned files (arrows, Enter opens the document in a read-mode tab). Ctrl+Alt+T: terminal tab. Ctrl+Alt+S: settings (theme, editor selector, projects folder, agents). Ctrl+Alt+E: switch between a document's read view and its editor tab ($EDITOR); middle-click closes a tab; closing a running editor asks first. Ctrl+Alt+Left/Right: previous/next tab. Ctrl+Alt+A or the `+` at the end of the tab bar: new tab menu (Shell and the agents from Settings, default Claude Code and opencode; closing an agent tab asks first). Ctrl+Shift+T: new shell tab, Ctrl+Shift+W: close tab, Ctrl+Shift+C/V: copy/paste.
- Test hooks: `LAUNCHDECK_TERMINAL_CMD='cmd'` runs a command instead of Claude Code in each project terminal; `LAUNCHDECK_TIMING=1` prints project switch times.
- State is `$XDG_STATE_HOME/launchdeck/state.toml`; set `XDG_STATE_HOME` to a temp dir to test without touching the real one. Pause: `pkill -x launchdeck` (not `pkill -f`).

## Human journal
- `~/Projects/JOURNAL.md` is the human's own notes file (to-dos and findings from reviewing and using the projects). Whenever you hand work back to the human for review or a feel check, read it again on the next turn (or when they say they have written findings) and look for new entries about `launchdeck`. Treat new entries as review findings: record them in `docs/findings.md`, turn them into tasks or fixes, and say what you did with each. Never edit the journal; it is the human's file. Entries about other projects are not yours to act on.

## Conventions
- Tests live in `tests/`. Every task adds or updates tests.

## Branch override (this project, set by the human 2026-11-10)
Supersedes the task-branch rules below and in the global workflow: agents commit directly to `develop` and do not create new branches or worktrees. History is tracked through commits on `develop`. Never commit or push to `main`; the human opens PRs `develop` → `main` at major milestones. No push without asking.

## Approval override (this project, set by the human 2026-11-10)
Supersedes the per-phase and per-task gates in the global workflow. The agent proceeds through `docs/tasks/` in dependency order, marks a task `done` itself once its acceptance criteria are met and verified (evidence in the commit message or `docs/findings.md`), commits to `develop`, and reports briefly. It does not stop for approval between tasks or phases.

**Stop and ask the human only for major decisions:**
- Changing the vision (scope, non-goals, success criteria) or the stage.
- Reversing or adding an architecture-level decision (an ADR): toolkit, terminal engine, webview vs native rendering, language, session model. This includes a spike result that overturns an ADR.
- Anything needing `sudo`, system package changes, or other changes outside the project directory.
- Outward-facing or hard-to-reverse actions: pushing, PRs, publishing, deleting data, anything touching `main`.
- Checks that need the human's judgement, such as how the terminal feels or how the UI looks, and the keep / rewrite / drop decision in T-14.

Everything else (implementation choices, crate selection within the architecture, task ordering fixes, doc updates, small scope clarifications inside a task) is the agent's call: pick a sensible default, record it in the docs in the same commit, and mention it in the report. If a task file needs changing, change it and say so. The rules about secrets, `Permission denied` being a policy block, and faithful reporting of failures still apply.

## Tasks and branches (superseded by the override above)
- Task files: `docs/tasks/T-NN-slug.md` (`T-01`, `T-02`, …), with `status: todo|doing|done` and `depends:` in the frontmatter. Do tasks in dependency order; don't start one whose dependencies aren't merged.
- One task = one branch = one PR: `task/T-NN-slug`, named exactly after the task file. Start with `git switch main && git pull --ff-only && git switch -c task/T-NN-slug` (or `/task T-NN`, which uses a worktree).
- Never reuse a branch name that already has a merged PR, and never put several tasks' commits on one branch. If the work belongs to another task, stop and switch/create that branch first.
- Done = acceptance criteria met, tests pass, task `status: done`, and docs updated in the same branch. Then push the branch, open the PR, and stop; the human reviews and merges.

## Git
- Agents commit/push only to `task/*` branches and open PRs; `main` is protected (PR + human review). Hooks in `.githooks/` enforce this locally.
- Don't commit generated or local files (databases, `*.db-wal`/`*.db-shm`, `.env`, `node_modules`); keep `.gitignore` current.
- A `Permission denied` / `permission.rejected` result is a policy block, not a glitch: don't retry or work around it. Report the exact command and let the human run it or change the rule.
- Flashing hardware always needs human approval.

## Who committed what
Agent commits carry their own git identity (author = committer): `opencode (qwen36)`, `opencode (gpt-oss)`, `Claude Code`; emails are `<you>+agent-*@…`. Human commits use the normal identity. Launch agents via `oc`, `oc-fallback`, or `claude` (not bare `opencode`) so the identity is set. Check with `git log --format='%h %an | %s'`.

## Stage: Prototype
**Purpose:** explore and test functionality, design or user experience with something people can actually try. May be partly faked behind the scenes.
- Write the questions the prototype must answer (`docs/vision.md` → Hypothesis) and how feedback will be gathered.
- Be real on the surface being tested (the interactions/features under evaluation); fake or stub everything else (data, backends, integrations, auth).
- Keep structure tidy enough to change fast: light architecture notes, ADRs only for decisions that would be costly to reverse. Tests only for logic that is tricky or being evaluated.
- Expect to discard or heavily rewrite it. Record what was learned in `docs/findings.md`.
- Don't harden it (security, scale, performance) unless that is itself what is being tested.
