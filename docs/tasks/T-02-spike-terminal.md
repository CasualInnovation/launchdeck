---
status: doing
depends: [T-01]
---
# T-02 - Spike: VTE terminal feel

## Goal
Decide whether the VTE widget (ADR 0002) is good enough versus the user's current terminal. Throwaway code in `spikes/terminal/`.

## Acceptance criteria
- [x] A bare GTK4 window with two tabs, each a `vte4::Terminal` spawning a shell in a chosen directory; one tab can run `claude`.
- [x] A second window ("pop-out") opens from a keybind and Hyprland tiles it.
- [ ] Checked and written up in `docs/findings.md`: truecolour, mouse inside Claude Code's TUI, scrollback, resize, copy/paste, compose key, Hyprland keybind conflicts.
- [x] Measured: cold start to prompt, RSS per terminal tab, idle CPU, against the budgets in `docs/architecture.md`.
- [ ] Key-to-pixel feel compared with the user's current terminal. **The human judges** and records pass/fail.
- [ ] Recommendation: keep VTE, or switch to `alacritty_terminal` + custom renderer (reopens ADR 0002).

## How to verify
Run the spike, show the findings table and measurements, and ask the human to try it side by side with their terminal and give the verdict.
