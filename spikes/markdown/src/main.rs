//! Throwaway spike (T-03): comrak -> HTML -> WebKitGTK with vendored github-markdown-css and mermaid.js.
//! usage: spike-markdown [--bench] [--views N] [--shot out.png] <file.md>...
//! Default (no flags): open a window showing the first file. Timings and RSS go to stderr.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use comrak::plugins::syntect::SyntectAdapter;
use comrak::{markdown_to_html_with_plugins, options::Plugins, Options};
use gtk4::prelude::*;
use gtk4::{gio, glib, Application, ApplicationWindow, Box as GBox, Orientation};
use webkit6::prelude::*;
use webkit6::{NavigationType, PolicyDecisionType, WebView};

fn assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").canonicalize().unwrap()
}

/// Markdown file -> full HTML document. Raw HTML in the markdown is dropped (comrak `unsafe_` off).
fn render(path: &Path) -> (String, bool) {
    let md = std::fs::read_to_string(path).unwrap_or_else(|e| format!("# Cannot read {path:?}\n\n{e}"));
    let mut opts = Options::default();
    opts.extension.table = true;
    opts.extension.strikethrough = true;
    opts.extension.tasklist = true;
    opts.extension.autolink = true;
    opts.extension.footnotes = true;
    opts.extension.alerts = true;
    opts.extension.header_id_prefix = Some(String::new());
    let adapter = SyntectAdapter::new(Some("base16-ocean.dark"));
    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&adapter);
    let mut body = markdown_to_html_with_plugins(&md, &opts, &plugins);

    // mermaid fences -> <pre class="mermaid"> (content stays HTML-escaped; the parser decodes it)
    let mut has_mermaid = false;
    while let Some(start) = body.find("<pre") {
        let rest = &body[start..];
        let Some(end_rel) = rest.find("</pre>") else { break };
        let block = &rest[..end_rel + 6];
        if !block.contains("language-mermaid") && !block.contains("lang=\"mermaid\"") {
            // skip this <pre> by marking it, restored below
            body.replace_range(start..start + 4, "<PRE");
            continue;
        }
        let inner = block
            .split_once("<code")
            .and_then(|(_, c)| c.split_once('>'))
            .map(|(_, c)| c.trim_end_matches("</pre>").trim_end_matches("</code>"))
            .unwrap_or("");
        let plain = strip_tags(inner);
        let replacement = format!("<pre class=\"mermaid\">{plain}</pre>");
        body.replace_range(start..start + end_rel + 6, &replacement);
        has_mermaid = true;
    }
    let body = body.replace("<PRE", "<pre");

    let assets = assets_dir();
    let nonce = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let css = std::fs::read_to_string(assets.join("github-markdown.css")).unwrap();
    let mermaid_tag = if has_mermaid {
        format!("<script src=\"file://{}/mermaid.min.js\"></script>", assets.display())
    } else {
        String::new()
    };
    let html = format!(
        r#"<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src file: data:; style-src 'unsafe-inline'; script-src 'nonce-{nonce}' file:;">
<meta name="color-scheme" content="dark light">
<style>{css}
body {{ margin: 0; background: #1e1e2e; }}
.markdown-body {{ box-sizing: border-box; max-width: 900px; margin: 0 auto; padding: 32px 24px; }}
pre.mermaid {{ background: transparent; text-align: center; }}
</style></head><body><article class="markdown-body">{body}</article>
{mermaid_tag}
<script nonce="{nonce}">
(async () => {{
  const t0 = performance.now();
  if (window.mermaid) {{
    mermaid.initialize({{ startOnLoad: false, securityLevel: 'strict', theme: 'dark' }});
    try {{ await mermaid.run({{ querySelector: 'pre.mermaid', suppressErrors: true }}); }} catch (e) {{}}
  }}
  document.title = 'mm:' + (performance.now() - t0).toFixed(0);
}})();
</script></body></html>"#
    );
    (html, has_mermaid)
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Sum of RSS and PSS (proportional, shared pages split) over this process and its descendants.
fn rss_tree_kb() -> (u64, usize) {
    let me = std::process::id();
    let mut parent: HashMap<u32, u32> = HashMap::new();
    let mut info: HashMap<u32, (String, u64, u64)> = HashMap::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else { continue };
        let after = stat.rsplit_once(')').map(|x| x.1).unwrap_or("");
        parent.insert(pid, after.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0));
        let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default().trim().to_string();
        let roll = std::fs::read_to_string(e.path().join("smaps_rollup")).unwrap_or_default();
        let field = |k: &str| {
            roll.lines()
                .find(|l| l.starts_with(k))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok()))
                .unwrap_or(0)
        };
        info.insert(pid, (comm, field("Rss:"), field("Pss:")));
    }
    let (mut rss_total, mut pss_total, mut n) = (0, 0, 0);
    for (&pid, (comm, rss, pss)) in &info {
        let mut p = pid;
        for _ in 0..10 {
            if p == me {
                eprintln!("    {comm:<20} rss {:>4} MB  pss {:>4} MB", rss / 1024, pss / 1024);
                rss_total += rss;
                pss_total += pss;
                n += 1;
                break;
            }
            match parent.get(&p) {
                Some(&pp) if pp != 0 => p = pp,
                _ => break,
            }
        }
    }
    eprintln!("    total: rss {} MB, pss {} MB over {n} processes", rss_total / 1024, pss_total / 1024);
    (pss_total, n)
}

struct Cfg {
    files: Vec<PathBuf>,
    bench: bool,
    views: usize,
    shot: Option<String>,
}

fn parse_args() -> Cfg {
    let mut cfg = Cfg { files: vec![], bench: false, views: 1, shot: None };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bench" => cfg.bench = true,
            "--views" => cfg.views = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--shot" => cfg.shot = it.next(),
            _ => cfg.files.push(PathBuf::from(a)),
        }
    }
    cfg
}

/// Lock-down: links are handled by us, never navigated inside the view.
fn install_policy(wv: &WebView) {
    wv.connect_decide_policy(|_, decision, ty| {
        if ty != PolicyDecisionType::NavigationAction {
            return false;
        }
        let Some(nav) = decision.downcast_ref::<webkit6::NavigationPolicyDecision>() else { return false };
        let Some(mut action) = nav.navigation_action() else { return false };
        if action.navigation_type() != NavigationType::LinkClicked {
            return false;
        }
        let uri = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
        decision.ignore();
        if uri.starts_with("file://") && uri.ends_with(".md") {
            eprintln!("LINK local-md -> would open as a tab: {uri}");
        } else if uri.starts_with("http://") || uri.starts_with("https://") {
            eprintln!("LINK external -> default browser: {uri}");
            if std::env::var("SPIKE_NO_LAUNCH").is_err() {
                let _ = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
            }
        } else {
            eprintln!("LINK blocked: {uri}");
        }
        true
    });
}

fn main() -> glib::ExitCode {
    let t_start = Instant::now();
    let cfg = Rc::new(parse_args());
    if cfg.files.is_empty() {
        eprintln!("usage: spike-markdown [--bench] [--views N] [--shot out.png] <file.md>...");
        return glib::ExitCode::FAILURE;
    }
    let app = Application::builder()
        .application_id("dev.launchdeck.SpikeMarkdown")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        if let Some(s) = gtk4::Settings::default() {
            #[allow(deprecated)]
            s.set_gtk_application_prefer_dark_theme(true);
        }
        let boxed = GBox::new(Orientation::Vertical, 0);
        let win = ApplicationWindow::builder()
            .application(app)
            .title("markdown-spike")
            .default_width(1000)
            .default_height(800)
            .child(&boxed)
            .build();
        let t_wv = Instant::now();
        let mut views: Vec<WebView> = vec![WebView::new()];
        for _ in 1..cfg.views.max(1) {
            // SPIKE_RELATED=1: views share the first view's web process (the `related-view` property)
            let v = if std::env::var("SPIKE_RELATED").is_ok() {
                WebView::builder().related_view(&views[0]).build()
            } else {
                WebView::new()
            };
            views.push(v);
        }
        eprintln!("create {} webview(s): {} ms (process start +{} ms)", views.len(), t_wv.elapsed().as_millis(), t_start.elapsed().as_millis());
        for v in &views {
            v.set_vexpand(true);
            v.set_hexpand(true);
            install_policy(v);
            boxed.append(v);
        }
        win.present();

        let idx = Rc::new(Cell::new(0usize));
        let pending = Rc::new(Cell::new(views.len()));
        let t_load = Rc::new(RefCell::new(Instant::now()));
        let results: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![]));

        for (vi, wv) in views.iter().enumerate() {
            let (cfg, app, idx, pending, t_load, results) =
                (cfg.clone(), app.clone(), idx.clone(), pending.clone(), t_load.clone(), results.clone());
            let wv2 = wv.clone();
            wv.connect_title_notify(move |wv| {
                let title = wv.title().map(|t| t.to_string()).unwrap_or_default();
                let Some(ms) = title.strip_prefix("mm:") else { return };
                let i = idx.get();
                let total = t_load.borrow().elapsed().as_millis();
                let name = cfg.files[i.min(cfg.files.len() - 1)].file_name().unwrap().to_string_lossy().to_string();
                if vi == 0 {
                    results.borrow_mut().push(format!("{name}: total {total} ms (mermaid script {ms} ms)"));
                    eprintln!("{name}: load -> ready {total} ms (mermaid run {ms} ms)");
                }
                let finish = {
                    let (cfg, app, results, wv2) = (cfg.clone(), app.clone(), results.clone(), wv2.clone());
                    move || {
                        let (kb, n) = rss_tree_kb();
                        let _ = (kb, n);
                        let quit = {
                            let app = app.clone();
                            move || {
                                glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || app.quit());
                            }
                        };
                        if let Some(path) = cfg.shot.clone() {
                            wv2.snapshot(webkit6::SnapshotRegion::FullDocument, webkit6::SnapshotOptions::NONE, gio::Cancellable::NONE, move |res| {
                                match res {
                                    Ok(tex) => {
                                        let _ = tex.save_to_png(&path);
                                        eprintln!("snapshot saved: {path} ({}x{})", tex.width(), tex.height());
                                    }
                                    Err(e) => eprintln!("snapshot failed: {e}"),
                                }
                                quit();
                            });
                        } else {
                            quit();
                        }
                        let _ = &results;
                    }
                };
                if cfg.bench && i + 1 < cfg.files.len() && vi == 0 {
                    idx.set(i + 1);
                    let t = Instant::now();
                    let (html, _) = render(&cfg.files[i + 1]);
                    eprintln!("  comrak+syntect {} ms", t.elapsed().as_millis());
                    *t_load.borrow_mut() = Instant::now();
                    wv.load_html(&html, Some(&base_uri(&cfg.files[i + 1])));
                } else if cfg.bench || cfg.shot.is_some() || cfg.views > 1 {
                    pending.set(pending.get().saturating_sub(1));
                    if pending.get() == 0 {
                        glib::timeout_add_local_once(std::time::Duration::from_millis(800), finish);
                    }
                }
            });
        }

        let t = Instant::now();
        let (html, has_mm) = render(&cfg.files[0]);
        eprintln!("comrak+syntect {} ms (mermaid blocks: {has_mm})", t.elapsed().as_millis());
        *t_load.borrow_mut() = Instant::now();
        for wv in &views {
            wv.load_html(&html, Some(&base_uri(&cfg.files[0])));
        }
    });
    app.run_with_args::<&str>(&[])
}

fn base_uri(p: &Path) -> String {
    let abs = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    format!("file://{}/", abs.parent().unwrap().display())
}
