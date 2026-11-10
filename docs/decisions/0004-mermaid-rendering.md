# 0004 Mermaid rendering

Status: proposed (2026-11-10), to be confirmed by the spike

## Context
Mermaid diagrams must render in read-mode without a webview and without blocking the UI. The reference tool, `mermaid-cli`, needs Node and headless Chromium.

## Options considered
- **`mermaid-rs-renderer` (mmdr), in-process.** Pure Rust, MIT, claims 23 diagram types and large speed-ups over mermaid-cli. README says "active early development", output may differ from mermaid-cli, no releases. Text becomes glyph outlines (not selectable).
- **`merman` / other Rust crates.** Possibly more complete, not evaluated.
- **Sidecar `mmdc`.** Highest fidelity, but a web stack, slow and heavy.

## Decision
Use mmdr as a library in `crates/mermaid`: mermaid source → SVG → rasterised with resvg → texture. Render off the UI thread and cache by content hash. On failure, show the source block with an error note; never crash. Keep the crate behind a small interface so the engine can change.

## Consequences
- Pass criteria in `docs/architecture.md` (5 of 6 diagram types legible, < 100 ms warm) decide whether this stands. If not, evaluate `merman`, and allow an optional `mmdc` sidecar if installed.
- Diagrams are images: themed colours need to be passed in, and diagram text is not selectable.
