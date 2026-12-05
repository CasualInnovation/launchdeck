# Open decisions for the human

Collected 2026-11-15. The agent does not decide these; they are walked through together **when the prototype work is done** (after T-14's week of use, which is also where Gate A of `docs/roadmap.md` sits). Each item says what it blocks and the agent's default if nothing is decided. Add the answer next to each item and move it to `docs/findings.md` or an ADR once decided.

## A. Scope and stage (change the vision or the stage)

1. **Stage names and gates.** Is Prototype = PoC, and is the first gate at the T-14 decision? (`docs/roadmap.md`.) Default: yes. **Decided 2026-11-22: yes.**
2. **Status bar with token usage and other agent information** (journal 2026-11-12). Changes the vision ("terminal remains the chat surface"). Needs: where the numbers come from, and whether it belongs in the MVP. Default: MVP candidate, not started. **Decided 2026-11-22: MVP candidate.** Source of the numbers still to be worked out at Gate A.
3. **Agent context overview per project** (files, tools, MCP servers, skills; global versus in the repo; context in `~/Work`). The vision lists "not a general file browser" as a non-goal. Needs: a defined view, and whether to amend the non-goal. Default: MVP candidate, not started. **Decided 2026-11-22: MVP candidate as a defined view** (amend the non-goal when designed).
4. **SolidCraft and Godot workflow** (journal 2026-11-13). Needs one concrete example per application of what would help. Default: not started. **Decided 2026-11-22: later.** The human adds a concrete example to the journal.
5. **Handoff between agents** (journal 2026-11-12). Needs a convention for handoff files agreed in the workflow first; the app would only display it. Default: not started. **Decided 2026-11-22: later, workflow first.**
6. **Who RC.1 is for.** Other Omarchy users (packaging, onboarding) or a polished personal tool? Default: personal tool with an Arch package. **Decided 2026-11-22:** RC.1 is the first stage between personal tool and other users: a polished personal tool a few others could install; no full onboarding yet.
7. **Which MVP candidates are in, out or later** (the table in `docs/roadmap.md`). **Decided 2026-11-22: in:** agent tabs as a general feature, code viewing with highlighting, find in document / copy link / pop-out management, icon choice in Settings. **Git visualization is the prioritized feature.** Others (onboarding, grown-up Settings, session survival) not yet ruled on.

## B. Architecture (would touch an ADR)

8. **The keep / rewrite / drop decision** (T-14) and, with it, the Gate A stack review: VTE against `alacritty_terminal` (ADR 0002), WebKitGTK read-mode (ADR 0003/0004), GTK4 (ADR 0001), session survival (ADR 0006), the state file (ADR 0007). **Decided 2026-11-23: keep** (Rust, GTK4, VTE, WebKitGTK read-mode, state.toml, sessions as is). ADRs 0001, 0005, 0006, 0007 accepted; ADR 0008 (git via the git command) proposed pending a spike. Evidence in `docs/reviews/gate-a-evidence.md`.
9. **Refactor list at Gate A** (moving logic out of `crates/app` into `core`, real `TerminalView` / `RenderedDoc` seams, typed settings and one shortcut table, tests for UI flows). Agent proposes, human approves. **Decided 2026-11-22: approved as the first MVP tasks**, but they are only written as task files once decision 8 is keep.

## C. Small product choices the agent made and the human may want to reverse

10. **Pin buttons.** T-24 removes the unload button on projects but keeps the unpin button on pins (the journal only mentions projects). **Decided 2026-11-22: keep.**
11. **Trashed file with an open editor tab.** The tab stays open so unsaved text is not lost; read-mode tabs close (T-18). **Decided 2026-11-22: keep.**
12. **Two shortcuts for pinning** (T-19): Ctrl+Alt+M pins an existing file in one action, Ctrl+Alt+Shift+M creates a new one, and the pin button's menu offers both. Alternative: one dialog with both choices (an extra action for the common case). **Decided 2026-11-22: keep.**
13. **Trash instead of delete** (T-18): recoverable, but unsupported on tmpfs such as `/tmp`. **Decided 2026-11-22: keep.**

14. **Sorting is a one-time action** (T-26): the sort buttons rearrange a list once; the lists never re-sort on their own. Alternative: a sort mode that stays active (last used would then move rows while you work, and dragging would have to switch it off). **Decided 2026-11-22: keep one-time.**
15. **File icons need a Nerd Font** (T-21): the icons are Nerd Font glyphs (Omarchy installs one), with the plain icon as fallback. For other users, or a polished release, a bundled icon set (option C in `docs/findings.md`) would remove that dependency. **Decided 2026-11-22: Nerd Font now, decide the bundled set at MVP.**
16. **The "Claude Code" entry of the new-tab menu starts a new session** (`claude`), not a resume; the project's first tab still continues the last session. Closing an agent tab asks first because it ends the session. Agents are plain terminal tabs with no knowledge of their state (no token or status display), which is the scope question in section A. **Decided 2026-11-22: keep fresh session.**

## D. Checks only the human can do (carried into T-14)

17. Key-to-pixel feel (T-13), editors other than nvim and changing the editor in settings (T-17), the second Ctrl+Alt+E from preview to editor needing the keys released (open bug, needs exact steps), agent tabs over longer use (opencode works; other agents, long sessions, editing the agent list), trashing a file that is open in an editor tab or pop-out, T-19's save dialog and menu in the running app, the light theme palette by eye.
