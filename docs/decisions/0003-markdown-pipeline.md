# 0003 Markdown pipeline and editing

Status: proposed (2026-11-10)

## Context
Markdown is the primary document format. Read-mode must look like GitHub (headings, tables, task lists, code blocks with highlighting, relative links and images, Mermaid) with no webview. Only egui has a ready markdown viewer crate; with GTK the renderer is ours.

## Options considered
- **comrak → block model → native GTK widgets.** Full GFM, we control layout and theme. Most work.
- **pulldown-cmark → widgets.** Lighter parser, but fewer GFM features out of the box.
- **Render to HTML in a webview.** Easiest GitHub fidelity, but ruled out by the vision.

## Decision
comrak parses GFM into a small toolkit-free block model (`crates/markdown`); `app` maps blocks to GTK widgets (Pango-marked-up text, grid for tables, syntect-highlighted code, pictures for images). Mermaid fences are handled by ADR 0004. A file watcher (`notify`) re-renders on change.

Editing is not built in: "Edit" opens `$EDITOR` (in a terminal tab by default).

## Consequences
- The block model is reusable if the toolkit changes.
- The renderer is the largest piece of prototype work and may look less polished than GitHub at first. "GitHub-like" for the prototype means the element set above, not pixel parity.
- Long documents must scroll at 60 fps, so widgets may need virtualising for very large files (revisit if the spike shows a problem).
