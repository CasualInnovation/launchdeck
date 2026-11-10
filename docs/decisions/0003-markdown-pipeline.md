# 0003 Markdown pipeline and editing

Status: proposed (2026-11-10), revised the same day after the human allowed a webview for markdown preview

## Context
Markdown is the primary document format. Read-mode must look like GitHub (headings, tables, task lists, code blocks with highlighting, relative links and images, Mermaid). The vision excludes a web-first stack for the app, but the human allowed a webview for markdown preview only, if it makes this easier. The rest of the UI stays native.

## Options considered
- **comrak → HTML → WebKitGTK (scoped webview).** Real GitHub styling via `github-markdown-css`, Mermaid via bundled `mermaid.js`, text selection and find for free. Costs: WebKitGTK dependency, extra processes and memory, first-view load time, and a security surface to lock down.
- **comrak → block model → native GTK widgets.** No webview, lowest memory, full control. Most work, and GitHub fidelity and Mermaid (via an early-stage Rust renderer) are uncertain.
- Hybrid (native, with a webview only for Mermaid blocks): more complexity than either.

## Decision
Use the webview for read-mode only. `crates/markdown` turns GFM into a themed HTML document: comrak for parsing, syntect for code highlighting (static classes, no JS highlighter), ammonia to sanitise raw HTML, and relative links and images resolved against the file's directory. Mermaid fences become `<pre class="mermaid">` and are drawn by a vendored `mermaid.js`.

Lock-down: assets are vendored (no CDN), a strict Content-Security-Policy allows only the bundled script and local images, navigation to external URLs is intercepted and opened in the user's browser, and the view has no network access. One WebView is created lazily and reused per window. A file watcher (`notify`) reloads on change and keeps the scroll position.

The native-widget pipeline stays the documented fallback if the spike shows the webview is too costly. The `RenderedDoc` seam keeps that switch local to `app`.

Editing is not built in: "Edit" opens `$EDITOR` (in a terminal tab by default).

## Consequences
- GitHub look and all Mermaid diagram types come cheaply, so effort moves to the terminal and navigation UX.
- Memory and startup cost of WebKit is accepted for the prototype and measured in the spike (budgets in `docs/architecture.md`). It counts against the future performance goal, so this is revisited if it cannot be met.
- Superseded by this: the hand-built block-model renderer and the in-process Mermaid renderer (ADR 0004).
- The web stack is confined to one view; the vision's "no web-first" constraint is amended to match.
