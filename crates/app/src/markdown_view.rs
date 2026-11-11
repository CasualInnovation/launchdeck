//! `RenderedDoc`: a markdown file shown in a locked-down WebKitGTK view (docs/decisions/0003).
//! The only place that knows about WebKit. All views share one web process (`related-view`) and a
//! view exists only while its tab does, so with no document open there is no web process at all.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gio, glib, Box as GBox, Button, Label, Orientation};
use launchdeck_markdown::{classify_link, render_file, LinkKind, READY_TITLE_PREFIX};
use webkit6::prelude::*;
use webkit6::{NavigationPolicyDecision, NavigationType, PolicyDecisionType, WebView};

use crate::theme;

thread_local! {
    /// Weak handles to the live views, used to find a view to share a web process with.
    static LIVE: RefCell<Vec<glib::WeakRef<WebView>>> = const { RefCell::new(Vec::new()) };
}

/// Where `github-markdown-*.css` and `mermaid.min.js` live: `$LAUNCHDECK_ASSETS`, else the
/// repository's `assets/` directory (fine for development; packaging is out of scope).
fn assets_dir() -> PathBuf {
    std::env::var_os("LAUNCHDECK_ASSETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
}

fn new_webview() -> WebView {
    let related = LIVE.with(|live| {
        let mut live = live.borrow_mut();
        live.retain(|w| w.upgrade().is_some());
        live.iter().find_map(|w| w.upgrade())
    });
    let view = match &related {
        Some(r) => WebView::builder().related_view(r).build(),
        None => WebView::new(),
    };
    LIVE.with(|live| live.borrow_mut().push(view.downgrade()));
    if std::env::var_os("LAUNCHDECK_TIMING").is_some() {
        view.add_weak_ref_notify_local(|| eprintln!("web view finalised"));
    }
    view
}

/// What the owner of the tab has to handle.
pub struct Callbacks {
    /// A link to another local markdown file was clicked: open it as a tab.
    pub open_markdown: Box<dyn Fn(PathBuf)>,
    /// The Edit button: open the file in `$EDITOR`.
    pub edit: Box<dyn Fn(PathBuf)>,
    /// The Pop out / Dock button: move the document between a tab and its own window.
    pub toggle_window: Box<dyn Fn(PathBuf)>,
}

pub struct MarkdownTab {
    path: PathBuf,
    root: GBox,
    window_button: Button,
    view: WebView,
    base_uri: RefCell<String>,
    /// Scroll position to restore once the reloaded page is ready.
    restore_scroll: Cell<Option<f64>>,
    reload_queued: Cell<bool>,
    /// When the current load started (printed on ready with `LAUNCHDECK_TIMING`).
    load_started: Cell<std::time::Instant>,
    /// Keeps the file watcher alive.
    monitor: RefCell<Option<gio::FileMonitor>>,
}

impl MarkdownTab {
    pub fn new(path: &Path, callbacks: Callbacks) -> Rc<Self> {
        let view = new_webview();
        view.set_hexpand(true);
        view.set_vexpand(true);
        if let Some(s) = WebViewExt::settings(&view) {
            s.set_enable_javascript(true); // only the bundled mermaid.js and our own script run (CSP)
            s.set_enable_write_console_messages_to_stdout(false);
            s.set_javascript_can_open_windows_automatically(false);
            s.set_enable_html5_database(false);
            s.set_enable_html5_local_storage(false);
        }

        let bar = GBox::new(Orientation::Horizontal, 8);
        bar.set_margin_start(10);
        bar.set_margin_end(10);
        bar.set_margin_top(4);
        bar.set_margin_bottom(4);
        let title = Label::builder()
            .label(path.display().to_string())
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["dim-label", "caption"])
            .ellipsize(gtk4::pango::EllipsizeMode::Start)
            .build();
        let edit = Button::with_label("Edit");
        let window_button = Button::with_label("Pop out");
        window_button.set_tooltip_text(Some("Show this document in its own window (Ctrl+Alt+W)"));
        bar.append(&title);
        bar.append(&window_button);
        bar.append(&edit);
        bar.add_css_class("doc-bar");
        let root = GBox::new(Orientation::Vertical, 0);
        root.append(&bar);
        root.append(&view);

        let tab = Rc::new(MarkdownTab {
            path: path.to_path_buf(),
            root,
            window_button: window_button.clone(),
            view,
            base_uri: RefCell::new(String::new()),
            restore_scroll: Cell::new(None),
            reload_queued: Cell::new(false),
            load_started: Cell::new(std::time::Instant::now()),
            monitor: RefCell::new(None),
        });

        let p = path.to_path_buf();
        edit.connect_clicked(move |_| (callbacks.edit)(p.clone()));
        let (p, toggle) = (path.to_path_buf(), callbacks.toggle_window);
        window_button.connect_clicked(move |_| toggle(p.clone()));
        let open = callbacks.open_markdown;
        tab.install_policy(open);
        tab.install_ready_handler();
        tab.watch_file();
        tab.load();
        tab
    }

    pub fn widget(&self) -> &GBox {
        &self.root
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The button reads "Dock" while the document is in its own window.
    pub fn set_in_window(&self, in_window: bool) {
        self.window_button.set_label(if in_window { "Dock" } else { "Pop out" });
        self.window_button.set_tooltip_text(Some(if in_window { "Put this document back in the tab bar (Ctrl+Alt+W)" } else { "Show this document in its own window (Ctrl+Alt+W)" }));
    }

    pub fn focus(&self) {
        self.view.grab_focus();
    }

    fn load(&self) {
        self.load_started.set(std::time::Instant::now());
        let doc = render_file(&self.path, &assets_dir(), &theme::markdown_theme());
        *self.base_uri.borrow_mut() = doc.base_uri.clone();
        self.view.load_html(&doc.html, Some(&doc.base_uri));
    }

    /// Render again with the current theme, keeping the scroll position (the page answers the
    /// scroll query with `sy:<pixels>`, which reloads).
    pub fn restyle(&self) {
        self.view.evaluate_javascript("document.title = 'sy:' + window.scrollY", None, None, gio::Cancellable::NONE, |_| {});
    }

    /// Links are handled here and never navigate inside the view.
    fn install_policy(self: &Rc<Self>, open_markdown: Box<dyn Fn(PathBuf)>) {
        let me = Rc::downgrade(self);
        self.view.connect_decide_policy(move |_, decision, ty| {
            if !matches!(ty, PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction) {
                return false;
            }
            let Some(nav) = decision.downcast_ref::<NavigationPolicyDecision>() else { return false };
            let Some(action) = nav.navigation_action() else { return false };
            let new_window = ty == PolicyDecisionType::NewWindowAction;
            if !new_window && action.navigation_type() != NavigationType::LinkClicked {
                return false; // our own load_html and reloads
            }
            let uri = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
            let base = me.upgrade().map(|m| m.base_uri.borrow().clone()).unwrap_or_default();
            match classify_link(&uri, &base) {
                LinkKind::SameDocument if !new_window => return false, // let the view scroll to the anchor
                LinkKind::LocalMarkdown(path) => open_markdown(path),
                LinkKind::External(uri) if std::env::var_os("LAUNCHDECK_NO_LAUNCH").is_some() => {
                    eprintln!("launchdeck: external link (not launched): {uri}"); // test hook
                }
                LinkKind::External(uri) => {
                    if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE) {
                        eprintln!("launchdeck: cannot open {uri}: {e}");
                    }
                }
                LinkKind::SameDocument | LinkKind::Blocked => {}
            }
            decision.ignore();
            true
        });
    }

    /// The page sets its title to `mm:<ms>` when Mermaid is done and answers a scroll query with
    /// `sy:<pixels>`; both are used here instead of a JavaScript return value.
    fn install_ready_handler(self: &Rc<Self>) {
        let me = Rc::downgrade(self);
        self.view.connect_title_notify(move |view| {
            let Some(me) = me.upgrade() else { return };
            let title = view.title().map(|t| t.to_string()).unwrap_or_default();
            if let Some(y) = title.strip_prefix("sy:").and_then(|v| v.parse::<f64>().ok()) {
                me.restore_scroll.set(Some(y));
                me.load();
            } else if title.starts_with(READY_TITLE_PREFIX) {
                if std::env::var_os("LAUNCHDECK_TIMING").is_some() {
                    let name = me.path.file_name().unwrap_or_default().to_string_lossy();
                    eprintln!("document ready: {name} in {} ms (page reports {title})", me.load_started.get().elapsed().as_millis());
                }
                if let Some(y) = me.restore_scroll.take() {
                    view.evaluate_javascript(&format!("window.scrollTo(0, {y})"), None, None, gio::Cancellable::NONE, |_| {});
                }
            }
        });
    }

    /// Reload when the file changes (editors replace files by renaming, so watch the directory).
    fn watch_file(self: &Rc<Self>) {
        let Some(dir) = self.path.parent() else { return };
        let Ok(monitor) = gio::File::for_path(dir).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) else {
            return;
        };
        let name = self.path.file_name().map(|n| n.to_owned());
        let me = Rc::downgrade(self);
        monitor.connect_changed(move |_, file, other, _| {
            let is_ours = |f: Option<&gio::File>| {
                f.and_then(|f| f.basename()).and_then(|b| b.file_name().map(|n| n.to_owned())) == name
            };
            if !(is_ours(Some(file)) || is_ours(other)) {
                return;
            }
            let Some(me) = me.upgrade() else { return };
            if me.reload_queued.replace(true) {
                return;
            }
            // Debounce: an editor save produces several events.
            let me2 = Rc::downgrade(&me);
            glib::timeout_add_local_once(Duration::from_millis(150), move || {
                let Some(me) = me2.upgrade() else { return };
                me.reload_queued.set(false);
                // ask the page for its scroll position; the answer triggers the reload
                me.view.evaluate_javascript("document.title = 'sy:' + window.scrollY", None, None, gio::Cancellable::NONE, |_| {});
            });
        });
        *self.monitor.borrow_mut() = Some(monitor);
    }
}

impl Drop for MarkdownTab {
    fn drop(&mut self) {
        if std::env::var_os("LAUNCHDECK_TIMING").is_some() {
            eprintln!("markdown tab dropped: {}", self.path.display());
        }
    }
}
