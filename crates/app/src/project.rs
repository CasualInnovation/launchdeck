//! One active project's view: a tab bar (Notebook) whose first tab is the project's terminal
//! running Claude Code, plus the git branch shown in the header. Terminals live as long as the
//! project stays active, so switching projects only swaps widgets.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, Label, Notebook, Widget};
use launchdeck_core::{Branch, Launch};

use crate::terminal::{shell, TerminalView};

pub struct ProjectView {
    path: PathBuf,
    notebook: Notebook,
    /// The first tab; created when the project is first shown.
    main: RefCell<Option<TerminalView>>,
    /// Whether the first tab is currently running a plain shell (so its exit is final).
    main_is_shell: Cell<bool>,
    extra_tabs: Cell<u32>,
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
            main_is_shell: Cell::new(false),
            extra_tabs: Cell::new(0),
            branch: RefCell::new(launchdeck_core::current_branch(path)),
            monitor: RefCell::new(None),
        });
        view.watch_head(on_branch_change);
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
        self.notebook.insert_page(view.widget(), Some(&Label::new(Some("terminal"))), Some(0));
        self.notebook.set_current_page(Some(0));
        *self.main.borrow_mut() = Some(view);
    }

    /// A new shell tab in the project root, selected.
    pub fn new_shell_tab(self: &Rc<Self>) {
        self.ensure_started();
        let n = self.extra_tabs.get() + 1;
        self.extra_tabs.set(n);
        let label = if n == 1 { "shell".to_owned() } else { format!("shell {n}") };
        let notebook = self.notebook.clone();
        let view = TerminalView::spawn(&self.path.to_string_lossy(), &[shell()], move |term| {
            // the shell exited: close its tab
            if let Some(page) = notebook.page_num(term.widget()) {
                notebook.remove_page(Some(page));
            }
        });
        let page = self.notebook.append_page(view.widget(), Some(&Label::new(Some(&label))));
        self.notebook.set_current_page(Some(page));
        view.widget().grab_focus();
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

    pub fn focus_current(&self) {
        if let Some(page) = self.notebook.nth_page(self.notebook.current_page()) {
            let w: &Widget = page.upcast_ref();
            w.grab_focus();
        }
    }
}
