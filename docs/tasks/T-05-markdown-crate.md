---
status: done
depends: [T-03]
---
# T-05 - Markdown crate: GFM to themed HTML

## Goal
The production `markdown` crate, built from the spike: markdown file in, safe themed HTML document out. Skip this task's webview parts if T-03 recommends the native fallback (then re-plan).

## Acceptance criteria
- [x] `render(path) -> Html` using comrak (GFM tables, task lists, strikethrough, autolinks, alerts) and syntect code highlighting. Raw HTML in the markdown is dropped (comrak `unsafe_` off); `ammonia` is deferred (see `docs/findings.md`, T-03).
- [x] Mermaid fences become `<pre class="mermaid">`; other fences are highlighted.
- [x] Relative links and images resolve against the file's directory; links to other `.md` files are marked so the app can open them.
- [x] Output embeds or references vendored `assets/` (github-markdown-css, mermaid.js) and a strict CSP meta tag; no CDN URLs anywhere.
- [x] Light and dark theme variables can be passed in.
- [x] Tests cover tables, task lists, mermaid fence, a raw `<script>` and raw `<img>` being dropped, relative image paths, and an empty file. Crate does not depend on GTK or WebKit.

## How to verify
`cargo test -p launchdeck-markdown` passes (and `cargo run -p launchdeck-markdown --example render -- in.md out.html` writes a page); render the project's own `docs/architecture.md` to an HTML file and show it opens correctly in a browser.
