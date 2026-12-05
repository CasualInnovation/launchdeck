//! Markdown to themed HTML for read-mode. See docs/decisions/0003 and 0004.
//!
//! Input is a markdown file, output is a complete HTML document meant for a locked-down web view:
//! GitHub-style CSS embedded, code highlighted by syntect, Mermaid fences left for the vendored
//! `mermaid.js`, a strict Content-Security-Policy, and no network references. Raw HTML inside the
//! markdown is dropped. This crate does not depend on any GUI toolkit.

mod link;
mod render;

pub use link::{classify_link, LinkKind};
pub use render::{render_file, render_str, ColorScheme, Document, Theme, READY_TITLE_PREFIX};
