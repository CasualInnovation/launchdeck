# 0004 Mermaid rendering

Status: accepted (2026-11-10, T-03 spike): all six diagram types rendered, about 50 ms per diagram; the 5.5 MB mermaid.js raises web-process memory by 175-250 MB once loaded

## Context
Mermaid diagrams must render in read-mode and not block the UI. With a webview available for markdown (ADR 0003), the reference implementation, `mermaid.js`, can run directly in it.

## Options considered
- **Bundled `mermaid.js` in the markdown webview.** Reference fidelity, all diagram types, no extra process or toolchain. Needs JavaScript enabled in the view, limited by a strict CSP to the vendored script.
- **`mermaid-rs-renderer` (pure Rust, SVG).** Fast and web-free, but "active early development", output may differ from mermaid-cli, and it would still need an SVG display path. Only relevant if the webview is dropped.
- **Sidecar `mmdc`.** Needs Node and headless Chromium. Not needed when a webview exists.

## Decision
Run vendored `mermaid.js` inside the WebKitGTK view, initialised with the app's theme colours. A malformed diagram shows its source with the error message instead of failing the page.

## Consequences
- The separate `mermaid` crate is dropped from the workspace.
- Diagram rendering time is part of the spike measurements.
- If the webview is removed later (ADR 0003 fallback), reopen this decision and evaluate mmdr or `merman`.
