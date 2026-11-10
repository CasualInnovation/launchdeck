use std::path::PathBuf;

/// What the app should do when the user clicks a link in a rendered document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkKind {
    /// A `#fragment` link inside the current document: let the view scroll.
    SameDocument,
    /// A link to another local markdown file: open it as a new tab.
    LocalMarkdown(PathBuf),
    /// `http`, `https` or `mailto`: hand to the user's default application.
    External(String),
    /// Anything else (other schemes, other local files): do nothing.
    Blocked,
}

/// Classify a clicked link. `document_uri` is the base URI the document was loaded with, for
/// example `file:///home/me/proj/docs/`.
pub fn classify_link(uri: &str, document_uri: &str) -> LinkKind {
    let (target, fragment) = split_fragment(uri);
    let (doc, _) = split_fragment(document_uri);
    if fragment.is_some() && target == doc {
        return LinkKind::SameDocument;
    }
    let scheme = uri.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("http" | "https" | "mailto") => LinkKind::External(uri.to_owned()),
        Some("file") => {
            let path = target.strip_prefix("file://").unwrap_or(target);
            let path = path.split('?').next().unwrap_or(path);
            let lower = path.to_ascii_lowercase();
            if lower.ends_with(".md") || lower.ends_with(".markdown") {
                LinkKind::LocalMarkdown(PathBuf::from(percent_decode(path)))
            } else {
                LinkKind::Blocked
            }
        }
        _ => LinkKind::Blocked,
    }
}

fn split_fragment(uri: &str) -> (&str, Option<&str>) {
    match uri.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (uri, None),
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
