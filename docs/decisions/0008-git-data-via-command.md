# 0008 Git data via the git command

Status: proposed (2026-11-23), to be confirmed by the git view spike

## Context
The MVP adds a git view (branch tree, commits, messages, status) that follows the active project. `core/git.rs` already runs `git` for the branch name.

## Options considered
- **Run the `git` command and parse its output** (`git log --format` with controlled separators, `git status --porcelain=v2 -z`, `git branch`).
- **The `git2` crate (libgit2 bindings).** Typed data, no process per call; a C dependency, and behaviour can differ from the installed git (hooks, worktrees, config).

## Decision
Use the `git` command, behind a few functions in `launchdeck-core` (for example commits for a project, capped at N and loaded on demand). Refresh on events (project switch, focus, file change), not on a timer. The spike measures a large repository; if process cost is visible there, move the same functions to `git2`.

## Consequences
- No new dependency; same results as the user's git, including worktrees.
- Output parsing needs tests with fixed sample output.
- The graph layout (lanes, joins) is a pure function in core, independent of how the data was read.
