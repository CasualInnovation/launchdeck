use std::path::{Path, PathBuf};

use launchdeck_markdown::{classify_link, render_file, render_str, LinkKind, Theme};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").canonicalize().unwrap()
}

fn render(md: &str) -> launchdeck_markdown::Document {
    render_str(md, Path::new("/docs/proj"), &assets(), &Theme::dark())
}

#[test]
fn tables_and_task_lists() {
    let d = render("| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] open\n\n~~gone~~\n");
    assert!(d.html.contains("<table>"), "{}", d.html);
    assert!(d.html.contains(r#"type="checkbox""#));
    assert!(d.html.contains("<del>gone</del>"));
    assert!(!d.has_mermaid);
}

#[test]
fn mermaid_fence_is_left_for_mermaid_js() {
    let d = render("```mermaid\nflowchart LR\n  A --> B & C\n```\n\n```rust\nfn main() {}\n```\n");
    assert!(d.has_mermaid);
    assert!(d.html.contains(r#"<code class="language-mermaid">"#), "{}", d.html);
    assert!(d.html.contains("flowchart LR"));
    assert!(d.html.contains("A --&gt; B &amp; C"), "content is escaped, not highlighted");
    assert!(d.html.contains("mermaid.min.js"));
    assert!(d.html.contains("fn</span>") || d.html.contains("<span"), "rust is highlighted");
}

#[test]
fn script_only_loaded_when_there_are_diagrams() {
    let d = render("# plain\n\n```rust\nlet x = 1;\n```\n");
    assert!(!d.has_mermaid);
    assert!(!d.html.contains("mermaid.min.js"));
}

#[test]
fn raw_html_is_dropped() {
    let d = render("<script>alert(1)</script>\n\n<img src=\"http://example.com/x.png\" onerror=\"x()\">\n\nok\n");
    assert!(!d.html.contains("alert(1)</script>"), "{}", d.html);
    assert!(!d.html.contains("http://example.com/x.png"));
    assert!(!d.html.contains("onerror"));
    assert!(d.html.contains("<p>ok</p>"));
}

#[test]
fn javascript_links_are_neutralised() {
    let d = render("[x](javascript:alert(1))\n");
    assert!(!d.html.contains("javascript:"), "{}", d.html);
}

#[test]
fn relative_paths_resolve_against_the_file_directory() {
    let d = render("![p](pic.png)\n\n[other](other.md)\n");
    assert_eq!(d.base_uri, "file:///docs/proj/");
    assert!(d.html.contains(r#"src="pic.png""#));
    assert!(d.html.contains(r#"href="other.md""#));
}

#[test]
fn base_uri_is_percent_encoded() {
    let d = render_str("x", Path::new("/docs/my proj"), &assets(), &Theme::dark());
    assert_eq!(d.base_uri, "file:///docs/my%20proj/");
}

#[test]
fn empty_file_renders_a_page() {
    let d = render("");
    assert!(d.html.starts_with("<!doctype html>"));
    assert!(d.html.contains(r#"<article class="markdown-body">"#));
}

#[test]
fn missing_file_renders_an_error_page() {
    let d = render_file(Path::new("/definitely/not/here.md"), &assets(), &Theme::dark());
    assert!(d.html.contains("Cannot open file"));
    assert!(d.html.contains("/definitely/not/here.md"));
    assert_eq!(d.base_uri, "file:///definitely/not/");
}

#[test]
fn strict_csp_and_no_remote_urls() {
    let d = render("# hi\n\n```mermaid\nflowchart LR\n A-->B\n```\n");
    assert!(d.html.contains("default-src 'none'"));
    assert!(d.html.contains("script-src 'nonce-"));
    // only the markdown-body CSS and our own script may reference anything; no CDN or http URLs
    // the CSS contains the SVG xmlns inside data: URIs, which is a namespace name, not a request
    let head = d.html.split("<article").next().unwrap().replace("http://www.w3.org/2000/svg", "");
    assert!(!head.contains("http://") && !head.contains("https://cdn"), "{head}");
    let after = d.html.split("</article>").nth(1).unwrap();
    assert!(!after.contains("http://") && !after.contains("https://"), "{after}");
}

#[test]
fn nonce_differs_between_renders() {
    let nonce = |d: &launchdeck_markdown::Document| d.html.split("'nonce-").nth(1).unwrap()[..32].to_owned();
    assert_ne!(nonce(&render("a")), nonce(&render("a")));
}

#[test]
fn dark_and_light_use_different_styles() {
    let dark = render_str("# x", Path::new("/d"), &assets(), &Theme::dark());
    let light = render_str("# x", Path::new("/d"), &assets(), &Theme::light());
    assert!(dark.html.contains("color-scheme: dark"));
    assert!(light.html.contains("color-scheme: light"));
    assert_ne!(dark.html, light.html);
    let custom = Theme { page_background: "#1e1e2e".into(), ..Theme::dark() };
    assert!(render_str("x", Path::new("/d"), &assets(), &custom).html.contains("background: #1e1e2e;"));
}

#[test]
fn accent_colours_links_and_is_validated() {
    let with = Theme { accent: Some("#89b4fa".into()), ..Theme::dark() };
    let d = render_str("[x](a.md)", Path::new("/d"), &assets(), &with);
    assert!(d.html.contains(".markdown-body a { color: #89b4fa; }"), "{}", &d.html[..400]);
    let none = render_str("[x](a.md)", Path::new("/d"), &assets(), &Theme::dark());
    assert!(!none.html.contains(".markdown-body a { color:"), "no accent rule unless asked");
    let evil = Theme { accent: Some("red;} </style><script>x()</script>".into()), ..Theme::dark() };
    assert!(!render_str("x", Path::new("/d"), &assets(), &evil).html.contains("<script>x()"));
}

#[test]
fn theme_colour_cannot_break_out_of_the_style_block() {
    let evil = Theme { page_background: "red;} </style><script>x()</script>".into(), ..Theme::dark() };
    let d = render_str("x", Path::new("/d"), &assets(), &evil);
    assert!(!d.html.contains("<script>x()"), "{}", d.html);
}

#[test]
fn links_are_classified() {
    let base = "file:///docs/proj/";
    assert_eq!(classify_link("file:///docs/proj/#intro", base), LinkKind::SameDocument);
    assert_eq!(
        classify_link("file:///docs/proj/other.md", base),
        LinkKind::LocalMarkdown(PathBuf::from("/docs/proj/other.md"))
    );
    assert_eq!(
        classify_link("file:///docs/my%20proj/a%C3%A9.md#sec", base),
        LinkKind::LocalMarkdown(PathBuf::from("/docs/my proj/aé.md"))
    );
    assert_eq!(classify_link("https://example.com/x", base), LinkKind::External("https://example.com/x".into()));
    assert_eq!(classify_link("mailto:a@b.c", base), LinkKind::External("mailto:a@b.c".into()));
    assert_eq!(classify_link("file:///docs/proj/data.csv", base), LinkKind::Blocked);
    assert_eq!(classify_link("javascript:alert(1)", base), LinkKind::Blocked);
    assert_eq!(classify_link("ftp://host/f.md", base), LinkKind::Blocked);
    assert_eq!(classify_link("file:///docs/proj/", base), LinkKind::Blocked, "same URL without a fragment is not a click target");
}

#[test]
fn renders_the_projects_own_architecture_doc() {
    let md = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/architecture.md");
    let d = render_file(&md, &assets(), &Theme::dark());
    assert!(d.html.contains("Architecture: launchdeck"));
    assert!(d.html.contains("<table>"));
    assert!(d.base_uri.ends_with("/docs/"));
}
