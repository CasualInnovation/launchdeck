# 0001 UI toolkit

Status: accepted (2026-11-23, Gate A: kept after the prototype, see docs/reviews/gate-a-evidence.md)

## Context
Native Rust, Linux/Wayland/Hyprland, no webview. Needs multiple windows (pop-out), good text and IME, a strong terminal, and room for a performance-focused future. The vision's main fail condition is a terminal that feels worse than the user's own.

## Options considered
- **A. GTK4 (gtk4-rs) + VTE.** Mature, Wayland-native, multi-window, good text and IME. VTE is a finished terminal widget. Linux-only in practice (already a non-goal to go beyond). Markdown widgets must be built by hand.
- **B. Iced.** Multi-window, GPU rendering, high ceiling. Terminal and markdown widgets are all community crates or our own work. About 6–10 weeks to terminal parity. Breaking releases are frequent.
- **C. GPUI.** Best raw performance and proven by Zed. Standalone crate lags Zed main, API unstable and thinly documented, mixing versions breaks builds. About 8–12 weeks.
- egui and Slint rejected: egui's immediate mode suits a terminal poorly and its Wayland focus handling is limited. No evidence of terminal or markdown widgets for Slint.

## Decision
GTK4 via gtk4-rs, with `core` and `markdown` kept toolkit-free behind the `TerminalView` and `RenderedDoc` seams so the shell can be replaced.

## Consequences
- Fastest route to testing the hypothesis; the terminal is credible from day one.
- Performance ceiling is bounded by GTK/VTE rendering. If budgets cannot be met, the shell and terminal are rewritten (option B) while `core` and `markdown` carry over.
- Depends on Arch system packages (gtk4, vte, webkitgtk-6.0) in addition to crates. WebKitGTK is used only for markdown read-mode (ADR 0003); GTK4 also makes the WebKit view easy to embed, which Iced and GPUI do not.
- GTK CSS is used to approximate the Launchpad look.
