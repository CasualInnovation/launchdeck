# Findings

Evidence and learnings recorded as the prototype progresses. Newest first within each section.

## T-01: toolchain and dependencies (2026-11-10)

Environment: Rust 1.99.1 (pinned in `mise.toml`), GTK 4.24.1, VTE 0.84.1, WebKitGTK 6.0 (2.54.1). Terminal in use: foot.

| Crate | Version | Licence | MSRV |
|---|---|---|---|
| gtk4 | 0.11.5 | MIT | 1.92 |
| vte4 | 0.10.0 | MIT | n/a |
| webkit6 | 0.6.1 | MIT | n/a |
| comrak | 0.59.0 | BSD-2-Clause | 1.89 |
| syntect | 5.3.0 | MIT | n/a |
| ammonia | 4.2.4 | MIT OR Apache-2.0 | 1.85 |
| notify | 8.2.2 (stable; 9.0.0-rc.8 is a release candidate) | CC0-1.0 | 1.88 |
| serde | 1.0.229 | MIT OR Apache-2.0 | 1.56 |
| toml | 1.2.1 | MIT OR Apache-2.0 | 1.85 |
| directories | 6.0.0 | MIT OR Apache-2.0 | n/a |

No licence problems found. Use `notify` 8.x, not the 9.0 release candidate.

Findings:
- `vte4` 0.10 and `webkit6` 0.6 reference `gtk::Accessible`, which `gtk4` only exposes with its `v4_10` feature, and neither crate enables it. The build fails with `cannot find type Accessible in crate gtk` until the workspace enables a `gtk4` version feature. The workspace enables `v4_20` (the system has 4.24).
- With that feature, the workspace builds, and an app that constructs a `vte4::Terminal` and a `webkit6::WebView` starts and opens a window.
- `hyprctl clients -j` shows the window as class `dev.launchdeck.Launchdeck`, title `launchdeck`, `xwayland: false`, so it is native Wayland.
