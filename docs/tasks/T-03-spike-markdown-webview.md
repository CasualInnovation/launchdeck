---
status: todo
depends: [T-01]
---
# T-03 - Spike: markdown and Mermaid in WebKitGTK

## Goal
Decide whether the scoped webview (ADR 0003/0004) gives a GitHub-like read-mode at acceptable cost. Throwaway code in `spikes/markdown/`.

## Acceptance criteria
- [ ] 5–8 real files from `~/Projects/*/docs` (with tables, task lists, long code blocks, relative images) and 6 Mermaid diagrams (flowchart, sequence, state, ER, gantt, class) render via comrak → HTML → a WebKitGTK view with vendored `github-markdown-css` and `mermaid.js`.
- [ ] A malformed diagram shows its source plus the error, and does not break the page.
- [ ] Lock-down works: a page that tries a network request or an external script is blocked; external links open in the default browser.
- [ ] Measured: first-view creation time, warm open time for a 500-line file, mermaid time per diagram, WebKit RSS with 1 and 3 views, against the budgets in `docs/architecture.md`.
- [ ] Visual comparison with GitHub's rendering is noted in `docs/findings.md`.
- [ ] Recommendation: keep the webview, or fall back to the native-widget pipeline (reopens ADR 0003).

## How to verify
Run the spike, show screenshots of each sample and the measurements table, and ask the human to judge how close it looks to GitHub.
