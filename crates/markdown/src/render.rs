use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::{self, Write};
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use comrak::adapters::SyntaxHighlighterAdapter;
use comrak::options::Plugins;
use comrak::plugins::syntect::SyntectAdapter;
use comrak::{markdown_to_html_with_plugins, Options};

/// The page sets `document.title` to `READY_TITLE_PREFIX` followed by the milliseconds Mermaid took
/// (`0` when there is no diagram) once every diagram has been drawn, so the host can tell when the
/// document is ready (for example to take a snapshot or restore a scroll position).
pub const READY_TITLE_PREFIX: &str = "mm:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    Dark,
    Light,
}

/// Visual settings passed in by the host. Colours are CSS colour strings such as `#1e1e2e`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub scheme: ColorScheme,
    /// Colour shown around and behind the document.
    pub page_background: String,
    /// Colour of links and other accents; GitHub's own when `None`.
    pub accent: Option<String>,
}

impl Theme {
    pub fn dark() -> Self {
        Theme { scheme: ColorScheme::Dark, page_background: "#0d1117".into(), accent: None }
    }

    pub fn light() -> Self {
        Theme { scheme: ColorScheme::Light, page_background: "#ffffff".into(), accent: None }
    }
}

/// A rendered document, ready for `WebView::load_html(&html, Some(&base_uri))`.
#[derive(Debug, Clone)]
pub struct Document {
    pub html: String,
    /// Base URI for relative links and images: the document's directory, ending in `/`.
    pub base_uri: String,
    /// True when at least one Mermaid diagram is present (and `mermaid.min.js` is referenced).
    pub has_mermaid: bool,
}

/// Render a markdown file. An unreadable file produces a small error page instead of failing.
/// `assets` is the directory holding `github-markdown-{dark,light}.css` and `mermaid.min.js`.
pub fn render_file(path: &Path, assets: &Path, theme: &Theme) -> Document {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = abs.parent().unwrap_or_else(|| Path::new("/"));
    match std::fs::read_to_string(&abs) {
        Ok(md) => render_str(&md, dir, assets, theme),
        Err(e) => {
            let md = format!("# Cannot open file\n\n`{}`\n\n{e}\n", abs.display());
            render_str(&md, dir, assets, theme)
        }
    }
}

/// Render markdown text; `base_dir` is the directory relative links and images resolve against.
pub fn render_str(md: &str, base_dir: &Path, assets: &Path, theme: &Theme) -> Document {
    let mut opts = Options::default();
    opts.extension.table = true;
    opts.extension.strikethrough = true;
    opts.extension.tasklist = true;
    opts.extension.autolink = true;
    opts.extension.footnotes = true;
    opts.extension.alerts = true;
    opts.extension.header_id_prefix = Some(String::new());
    // `render.unsafe_` stays off: raw HTML is dropped and `javascript:` links are neutralised.

    let theme_name = match theme.scheme {
        ColorScheme::Dark => "base16-ocean.dark",
        ColorScheme::Light => "InspiredGitHub",
    };
    let adapter = Highlighter { inner: SyntectAdapter::new(Some(theme_name)), saw_mermaid: AtomicBool::new(false) };
    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&adapter);
    let body = markdown_to_html_with_plugins(md, &opts, &plugins);
    let has_mermaid = adapter.saw_mermaid.load(Ordering::Relaxed);

    let (css_file, mermaid_theme) = match theme.scheme {
        ColorScheme::Dark => ("github-markdown-dark.css", "dark"),
        ColorScheme::Light => ("github-markdown-light.css", "default"),
    };
    let css = std::fs::read_to_string(assets.join(css_file)).unwrap_or_default();
    let nonce = nonce();
    let mermaid_tag = if has_mermaid {
        format!("<script src=\"{}\"></script>", file_uri(&assets.join("mermaid.min.js")))
    } else {
        String::new()
    };
    let color_scheme = match theme.scheme {
        ColorScheme::Dark => "dark",
        ColorScheme::Light => "light",
    };
    let html = format!(
        r#"<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src file: data:; style-src 'unsafe-inline'; script-src 'nonce-{nonce}' file:;">
<meta name="color-scheme" content="{color_scheme}">
<style>{css}
html {{ color-scheme: {color_scheme}; }}
body {{ margin: 0; background: {bg}; }}
.markdown-body {{ box-sizing: border-box; max-width: 900px; margin: 0 auto; padding: 32px 24px; background: transparent; }}
{accent_css}
.markdown-body pre:has(> code.language-mermaid) {{ background: transparent !important; text-align: center; overflow: visible; }}
.markdown-body pre > code.language-mermaid {{ display: block; padding: 0; background: transparent; white-space: normal; overflow: visible; }}
</style></head><body><article class="markdown-body">{body}</article>
{mermaid_tag}
<script nonce="{nonce}">
(async () => {{
  const t0 = performance.now();
  if (window.mermaid) {{
    mermaid.initialize({{ startOnLoad: false, securityLevel: 'strict', theme: '{mermaid_theme}' }});
    try {{ await mermaid.run({{ querySelector: 'code.language-mermaid', suppressErrors: true }}); }} catch (e) {{}}
  }}
  document.title = '{READY_TITLE_PREFIX}' + (performance.now() - t0).toFixed(0);
}})();
</script></body></html>"#,
        bg = css_color(&theme.page_background),
        accent_css = theme
            .accent
            .as_deref()
            .map(|a| format!(".markdown-body a {{ color: {}; }}", css_color(a)))
            .unwrap_or_default(),
    );
    Document { html, base_uri: dir_uri(base_dir), has_mermaid }
}

/// Wraps the syntect adapter so Mermaid fences are left as plain (escaped) text for `mermaid.js`.
struct Highlighter {
    inner: SyntectAdapter,
    saw_mermaid: AtomicBool,
}

fn is_mermaid(lang: Option<&str>) -> bool {
    lang.is_some_and(|l| l.split([',', ' ']).next() == Some("mermaid"))
}

impl SyntaxHighlighterAdapter for Highlighter {
    fn write_highlighted(&self, output: &mut dyn Write, lang: Option<&str>, code: &str) -> fmt::Result {
        if is_mermaid(lang) {
            self.saw_mermaid.store(true, Ordering::Relaxed);
            return escape_into(output, code);
        }
        self.inner.write_highlighted(output, lang, code)
    }

    fn write_pre_tag(&self, output: &mut dyn Write, attributes: HashMap<&'static str, Cow<'_, str>>) -> fmt::Result {
        self.inner.write_pre_tag(output, attributes)
    }

    fn write_code_tag(&self, output: &mut dyn Write, attributes: HashMap<&'static str, Cow<'_, str>>) -> fmt::Result {
        self.inner.write_code_tag(output, attributes)
    }
}

fn escape_into(output: &mut dyn Write, s: &str) -> fmt::Result {
    for c in s.chars() {
        match c {
            '&' => output.write_str("&amp;")?,
            '<' => output.write_str("&lt;")?,
            '>' => output.write_str("&gt;")?,
            '"' => output.write_str("&quot;")?,
            c => output.write_char(c)?,
        }
    }
    Ok(())
}

/// Only characters valid in a CSS colour value, so a theme value cannot break out of the style block.
fn css_color(value: &str) -> String {
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '#' | '(' | ')' | ',' | '.' | '%' | ' ' | '-');
    if value.chars().all(ok) { value.to_owned() } else { "#0d1117".to_owned() }
}

fn nonce() -> String {
    let s = RandomState::new();
    format!("{:016x}{:016x}", s.hash_one(1u8), s.hash_one(2u8))
}

fn file_uri(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = String::from("file://");
    for b in abs.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn dir_uri(dir: &Path) -> String {
    let mut uri = file_uri(dir);
    if !uri.ends_with('/') {
        uri.push('/');
    }
    uri
}
