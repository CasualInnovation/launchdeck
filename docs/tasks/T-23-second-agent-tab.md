---
status: done
depends: [T-07, T-16]
---
# T-23 - Open opencode (or another agent) as a tab beside Claude Code

Source: `~/Projects/JOURNAL.md`.

## Goal
Start a second agent in the project folder as its own terminal tab, next to the Claude Code tab. This stays inside the vision's terminal scope ("runs `claude` or anything else"): it is a terminal tab, not a new chat UI.

## Acceptance criteria
- [x] A new-tab action (menu on the tab bar `+`, plus a shortcut) offers "Shell", "Claude Code" and "opencode"; the agent tab starts in the project root and keeps its scrollback while the project is parked.
- [x] The agent commands are a list in settings (name and command; defaults `claude` and `opencode`), saved in `state.toml`; a command that is not installed shows an error in the tab or a message, not a crash.
- [x] The tab title shows the agent name; closing the tab ends the process after the same confirmation as other running terminals.
- [x] Core change (list, defaults, old state files) has unit tests.

## Status
Built. Core: `Agent`, `default_agents` (Claude Code = `claude`, opencode = `opencode`), `clean_agents`, `agent_launch`, saved as `[[agents]]` in `state.toml` (absent = defaults; an empty list stays empty), 5 new tests (63 in the state test file). App: a `+` at the end of every project's tab bar and Ctrl+Alt+A open a menu with Shell and every agent; Settings has an AGENTS section (name, command, remove, Add agent, Defaults). Run outside the window: the generated command started a fake `opencode` in the project folder with its arguments, and a missing program printed the explanation and left a shell. Closing an agent tab by hand (also Ctrl+Shift+W) asks first ("Close the <name> tab? ... Closing it ends the process"). Not yet tried in the running app by the human: the menu, the tab titles ("opencode", then "opencode 2"), the settings rows, and what a real opencode session looks like in the tab. The tab keeps its scrollback while the project is parked like every other tab of the project.

Human check (2026-11-16): opencode works as a tab; more testing is wanted over the coming weeks (other agents, long sessions, the settings rows), recorded in `docs/open-decisions.md` section D.

## How to verify
Sandbox with `LAUNCHDECK_TERMINAL_CMD` and a fake `opencode` script on PATH; check cwd and tab title.
