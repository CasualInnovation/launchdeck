//! One active project's view: a tab bar (Notebook) whose first tab is the project's terminal
//! running Claude Code, then shell tabs, edit tabs and rendered markdown documents. Tabs live as
//! long as the project stays active, so switching projects only swaps widgets.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib, Box as GBox, Button, Label, Notebook, Orientation, Widget};
use launchdeck_core::{Branch, Launch};

use crate::markdown_view::{Callbacks, MarkdownTab};
use crate::terminal::{shell, TerminalView};

pub struct ProjectView {
    path: PathBuf,
    notebook: Notebook,
    /// The first tab; created when the project is first shown.
    main: RefCell<Option<TerminalView>>,
    /// Set once the "folder not found" notice replaces the terminal tab.
    missing_shown: Cell<bool>,
    /// Whether the first tab is currently running a plain shell (so its exit is final).
    main_is_shell: Cell<bool>,
    extra_tabs: Cell<u32>,
    /// Open markdown documents by file path.
    docs: RefCell<HashMap<PathBuf, Rc<MarkdownTab>>>,
    branch: RefCell<Option<Branch>>,
    /// Keeps the HEAD watcher alive.
    monitor: RefCell<Option<gio::FileMonitor>>,
}

impl ProjectView {
    /// `on_branch_change` runs when the checked-out branch changes (the header re-reads it).
    pub fn new(path: &Path, on_branch_change: impl Fn() + 'static) -> Rc<Self> {
        let view = Rc::new(ProjectView {
            path: path.to_path_buf(),
            notebook: Notebook::new(),
            main: RefCell::new(None),
            missing_shown: Cell::new(false),
            main_is_shell: Cell::new(false),
            extra_tabs: Cell::new(0),
            docs: RefCell::new(HashMap::new()),
            branch: RefCell::new(launchdeck_core::current_branch(path)),
            monitor: RefCell::new(None),
        });
        view.watch_head(on_branch_change);
        // forget documents whose tab was closed, so their web view is destroyed
        let me = Rc::downgrade(&view);
        view.notebook.connect_page_removed(move |nb, _, _| {
            if let Some(me) = me.upgrade() {
                me.docs.borrow_mut().retain(|_, tab| nb.page_num(tab.widget()).is_some());
            }
        });
        view
    }

    pub fn widget(&self) -> &Notebook {
        &self.notebook
    }

    pub fn branch_label(&self) -> Option<String> {
        self.branch.borrow().as_ref().map(Branch::label)
    }

    fn watch_head(self: &Rc<Self>, on_change: impl Fn() + 'static) {
        let Some(dir) = launchdeck_core::git_dir(&self.path) else { return };
        // Watch the directory: git replaces HEAD by renaming a lock file over it.
        let Ok(monitor) = gio::File::for_path(&dir).monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE) else {
            return;
        };
        let me = Rc::downgrade(self);
        monitor.connect_changed(move |_, file, other, _| {
            let is_head = |f: Option<&gio::File>| f.and_then(|f| f.basename()).is_some_and(|n| n.as_os_str() == "HEAD");
            if !(is_head(Some(file)) || is_head(other)) {
                return;
            }
            let Some(me) = me.upgrade() else { return };
            let now = launchdeck_core::current_branch(&me.path);
            if *me.branch.borrow() != now {
                *me.branch.borrow_mut() = now;
                on_change();
            }
        });
        *self.monitor.borrow_mut() = Some(monitor);
    }

    /// Start the project's terminal the first time it is needed: continue its last Claude Code
    /// session, else start a new one, else a shell when `claude` is not installed.
    pub fn ensure_started(self: &Rc<Self>) {
        if self.main.borrow().is_some() {
            return;
        }
        if !self.path.is_dir() {
            // the folder was moved or deleted: say so instead of failing to start a terminal
            if !self.missing_shown.replace(true) {
                let note = Label::builder()
                    .label(format!("This folder no longer exists:\n{}\n\nUnload it with the \u{d7} button or the Delete key in the sidebar.", self.path.display()))
                    .justify(gtk4::Justification::Center)
                    .wrap(true)
                    .wrap_mode(gtk4::pango::WrapMode::WordChar)
                    .max_width_chars(60)
                    .css_classes(["dim-label"])
                    .build();
                self.notebook.insert_page(&note, Some(&tab_label("terminal", None::<fn()>)), Some(0));
            }
            return;
        }
        let dir = self.path.to_string_lossy().into_owned();
        let argv = match std::env::var("LAUNCHDECK_TERMINAL_CMD") {
            // test hook: run an arbitrary command instead of Claude Code
            Ok(cmd) => vec!["sh".to_owned(), "-c".to_owned(), cmd],
            Err(_) => {
                let path_var = std::env::var("PATH").unwrap_or_default();
                let launch = launchdeck_core::default_launch(&self.path, launchdeck_core::claude_projects_dir().as_deref(), &path_var);
                self.main_is_shell.set(launch == Launch::Shell);
                launchdeck_core::terminal_command(launch, &shell())
            }
        };
        let me = Rc::downgrade(self);
        let view = TerminalView::spawn(&dir, &argv, move |term| {
            // Claude Code (or the test command) ended: keep the tab useful with a shell.
            let Some(me) = me.upgrade() else { return };
            if !me.main_is_shell.replace(true) {
                term.run(&me.path.to_string_lossy(), &[shell()]);
            }
        });
        let label = tab_label("terminal", None::<fn()>);
        self.notebook.insert_page(view.widget(), Some(&label), Some(0));
        self.notebook.set_current_page(Some(0));
        *self.main.borrow_mut() = Some(view);
    }

    /// A new shell tab in the project root, selected.
    pub fn new_shell_tab(self: &Rc<Self>) {
        let n = self.extra_tabs.get() + 1;
        self.extra_tabs.set(n);
        let label = if n == 1 { "shell".to_owned() } else { format!("shell {n}") };
        self.new_command_tab(&label, &[shell()]);
    }

    /// A tab running `argv` in the project root; the tab closes when the command exits.
    fn new_command_tab(self: &Rc<Self>, label: &str, argv: &[String]) {
        self.ensure_started();
        let notebook = self.notebook.clone();
        let view = TerminalView::spawn(&self.path.to_string_lossy(), argv, move |term| {
            if let Some(page) = notebook.page_num(term.widget()) {
                notebook.remove_page(Some(page));
            }
        });
        let (nb, w) = (self.notebook.downgrade(), view.widget().downgrade());
        let tab = tab_label(label, Some(move || close_page(&nb, &w)));
        let page = self.notebook.append_page(view.widget(), Some(&tab));
        self.notebook.set_current_page(Some(page));
        view.widget().grab_focus();
    }

    /// Open `path` in `$EDITOR` in a new tab.
    pub fn edit_file(self: &Rc<Self>, path: &Path) {
        let name = path.file_name().map_or_else(|| "edit".to_owned(), |n| format!("edit {}", n.to_string_lossy()));
        let argv = ["sh", "-c", "exec ${EDITOR:-nano} \"$1\"", "sh", &path.to_string_lossy()].map(String::from);
        self.new_command_tab(&name, &argv);
    }

    /// Show a markdown file in read-mode: focus its tab if it is already open, else add one.
    pub fn open_document(self: &Rc<Self>, path: &Path) {
        self.ensure_started();
        let existing = self.docs.borrow().get(path).cloned();
        if let Some(tab) = existing {
            if let Some(page) = self.notebook.page_num(tab.widget()) {
                self.notebook.set_current_page(Some(page));
                tab.focus();
                return;
            }
        }
        let (open_me, edit_me) = (Rc::downgrade(self), Rc::downgrade(self));
        let tab = MarkdownTab::new(
            path,
            Callbacks {
                open_markdown: Box::new(move |p| {
                    if let Some(me) = open_me.upgrade() {
                        me.open_document(&p);
                    }
                }),
                edit: Box::new(move |p| {
                    if let Some(me) = edit_me.upgrade() {
                        me.edit_file(&p);
                    }
                }),
            },
        );
        let (nb, w) = (self.notebook.downgrade(), tab.widget().downgrade());
        let name = path.file_name().map_or_else(|| "document".to_owned(), |n| n.to_string_lossy().into_owned());
        let label = tab_label(&name, Some(move || close_page(&nb, &w)));
        let page = self.notebook.append_page(tab.widget(), Some(&label));
        self.notebook.set_current_page(Some(page));
        tab.focus();
        self.docs.borrow_mut().insert(path.to_path_buf(), tab);
    }

    /// Close the current tab unless it is the terminal (first) tab.
    pub fn close_current_tab(&self) {
        if let Some(page) = self.notebook.current_page().filter(|&p| p > 0) {
            self.notebook.remove_page(Some(page));
        }
    }

    pub fn show_terminal_tab(&self) {
        self.notebook.set_current_page(Some(0));
        self.focus_current();
    }

    pub fn step_tab(&self, delta: i32) {
        let n = self.notebook.n_pages() as i32;
        if n == 0 {
            return;
        }
        let cur = self.notebook.current_page().unwrap_or(0) as i32;
        self.notebook.set_current_page(Some((cur + delta).rem_euclid(n) as u32));
        self.focus_current();
    }

    /// The terminal widget of the current tab, if the current tab is a terminal.
    pub fn current_terminal(&self) -> Option<TerminalView> {
        let page = self.notebook.nth_page(self.notebook.current_page())?;
        let term = page.downcast::<vte4::Terminal>().ok()?;
        Some(TerminalView::from_widget(term))
    }

    /// The path of the document in the current tab, if it is a rendered markdown tab.
    pub fn current_document(&self) -> Option<PathBuf> {
        let page = self.notebook.nth_page(self.notebook.current_page())?;
        self.docs.borrow().values().find(|t| t.widget().upcast_ref::<Widget>() == &page).map(|t| t.path().to_path_buf())
    }

    pub fn focus_current(&self) {
        let Some(page) = self.notebook.nth_page(self.notebook.current_page()) else { return };
        match self.docs.borrow().values().find(|t| t.widget().upcast_ref::<Widget>() == &page) {
            Some(tab) => tab.focus(),
            None => {
                page.grab_focus();
            }
        }
    }
}

/// Close a tab from its close button. Holds only weak references: a strong one in the button's
/// handler would keep the page, and its web view, alive after the tab is gone.
fn close_page<W: IsA<Widget>>(nb: &glib::WeakRef<Notebook>, page: &glib::WeakRef<W>) {
    let (Some(nb), Some(page)) = (nb.upgrade(), page.upgrade()) else { return };
    if let Some(n) = nb.page_num(&page) {
        nb.remove_page(Some(n));
    }
}

/// Tab title with an optional close button.
fn tab_label(text: &str, on_close: Option<impl Fn() + 'static>) -> GBox {
    let b = GBox::new(Orientation::Horizontal, 6);
    b.append(&Label::new(Some(text)));
    if let Some(on_close) = on_close {
        let close = Button::from_icon_name("window-close-symbolic");
        close.set_has_frame(false);
        close.add_css_class("flat");
        close.connect_clicked(move |_| on_close());
        b.append(&close);
    }
    b
}
