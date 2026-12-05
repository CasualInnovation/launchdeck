//! One active project's view: a tab bar (Notebook) whose first tab is the project's terminal
//! running Claude Code, then shell tabs, edit tabs and rendered markdown documents. Tabs live as
//! long as the project stays active, so switching projects only swaps widgets.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib, Box as GBox, Button, Label, Notebook, Orientation, Widget};
use launchdeck_core::Agent;
use launchdeck_core::{Branch, Launch};

use crate::markdown_view::{Callbacks, MarkdownTab};
use crate::terminal::{shell, TerminalView};

/// What closing a tab by hand asks first.
#[derive(Clone)]
enum CloseAsk {
    /// Nothing: the tab closes at once.
    No,
    /// An editor: it is asked to quit itself, or the user is asked when that is not possible.
    Editor,
    /// A running agent (the name is shown): closing ends its session.
    Agent(String),
}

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
    /// The "+" at the end of the tab bar (new shell or agent tab).
    new_tab_button: Button,
    /// How many tabs each agent has had, to number a second tab of the same agent.
    agent_tabs: RefCell<HashMap<String, u32>>,
    /// Agent terminals with the agent's name.
    agent_terms: RefCell<Vec<(vte4::Terminal, String)>>,
    /// Open markdown documents by file path.
    docs: RefCell<HashMap<PathBuf, Rc<MarkdownTab>>>,
    /// Documents shown in their own window instead of a tab.
    popped: RefCell<HashMap<PathBuf, (Rc<MarkdownTab>, gtk4::ApplicationWindow)>>,
    /// Editor tabs by the file they edit.
    /// (the terminal, the keys that quit its editor) by edited file
    edits: RefCell<HashMap<PathBuf, (vte4::Terminal, Option<&'static str>)>>,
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
            new_tab_button: Button::from_icon_name("list-add-symbolic"),
            agent_tabs: RefCell::new(HashMap::new()),
            agent_terms: RefCell::new(Vec::new()),
            docs: RefCell::new(HashMap::new()),
            popped: RefCell::new(HashMap::new()),
            edits: RefCell::new(HashMap::new()),
            branch: RefCell::new(launchdeck_core::current_branch(path)),
            monitor: RefCell::new(None),
        });
        // Without this the tab bar's minimum width is the sum of all tabs (about 300 px each), which makes
        // the view wider than the window: the page appears shifted and terminals and editors get more
        // columns than are visible.
        view.notebook.set_scrollable(true);
        view.new_tab_button.set_has_frame(false);
        view.new_tab_button.set_tooltip_text(Some("New tab: shell or agent (Ctrl+Alt+A)"));
        view.notebook.set_action_widget(&view.new_tab_button, gtk4::PackType::End);
        let me = Rc::downgrade(&view);
        view.new_tab_button.connect_clicked(move |_| {
            if let Some(me) = me.upgrade() {
                me.popup_new_tab_menu();
            }
        });
        view.watch_head(on_branch_change);
        // Tab names shrink as tabs are added (GTK's notebook never does that by itself): refit when a tab
        // comes or goes and when the window is resized.
        view.notebook.connect_page_added(|nb, _, _| fit_tabs_later(nb));
        view.notebook.connect_realize(|nb| {
            fit_tabs_later(nb);
            if let Some(surface) = nb.native().and_then(|n| n.surface()) {
                let weak = nb.downgrade();
                surface.connect_layout(move |_, _, _| {
                    if let Some(nb) = weak.upgrade() {
                        fit_tabs_later(&nb);
                    }
                });
            }
        });
        // forget documents whose tab was closed, so their web view is destroyed
        let me = Rc::downgrade(&view);
        view.notebook.connect_page_removed(move |nb, _, _| {
            if let Some(me) = me.upgrade() {
                me.docs.borrow_mut().retain(|_, tab| nb.page_num(tab.widget()).is_some());
                me.edits.borrow_mut().retain(|_, (term, _)| nb.page_num(term).is_some());
                me.agent_terms.borrow_mut().retain(|(term, _)| nb.page_num(term).is_some());
                fit_tabs_later(nb);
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

    /// Show the "new tab" menu under the "+": a shell and every agent of the settings.
    pub fn popup_new_tab_menu(self: &Rc<Self>) {
        let mut items: Vec<crate::menu::Item> = Vec::new();
        let me = Rc::downgrade(self);
        items.push((
            "Shell".to_owned(),
            Box::new(move || {
                if let Some(me) = me.upgrade() {
                    me.new_shell_tab();
                }
            }),
        ));
        for agent in crate::settings::agents() {
            let me = Rc::downgrade(self);
            items.push((
                agent.name.clone(),
                Box::new(move || {
                    if let Some(me) = me.upgrade() {
                        me.new_agent_tab(&agent);
                    }
                }),
            ));
        }
        crate::menu::popup_once(&self.new_tab_button, items);
    }

    /// A new tab running `agent` in the project root. A command that is not installed leaves a
    /// shell with an explanation. Closing the tab asks first: it ends the agent's session.
    pub fn new_agent_tab(self: &Rc<Self>, agent: &Agent) {
        let launch = launchdeck_core::agent_launch(&agent.command, &std::env::var("PATH").unwrap_or_default(), &shell());
        let n = {
            let mut counts = self.agent_tabs.borrow_mut();
            let n = counts.entry(agent.name.clone()).or_insert(0);
            *n += 1;
            *n
        };
        let label = if n == 1 { agent.name.clone() } else { format!("{} {n}", agent.name) };
        let term = self.new_command_tab(&label, &launch.argv, CloseAsk::Agent(agent.name.clone()));
        self.agent_terms.borrow_mut().push((term, agent.name.clone()));
    }

    /// A new shell tab in the project root, selected.
    pub fn new_shell_tab(self: &Rc<Self>) {
        let n = self.extra_tabs.get() + 1;
        self.extra_tabs.set(n);
        let label = if n == 1 { "shell".to_owned() } else { format!("shell {n}") };
        self.new_command_tab(&label, &[shell()], CloseAsk::No);
    }

    /// A tab running `argv` in the project root; the tab closes when the command exits. With
    /// `ask`, closing it by hand asks first (an editor may hold unsaved changes, an agent a session).
    fn new_command_tab(self: &Rc<Self>, label: &str, argv: &[String], ask: CloseAsk) -> vte4::Terminal {
        self.ensure_started();
        let notebook = self.notebook.clone();
        let view = TerminalView::spawn(&self.path.to_string_lossy(), argv, move |term| {
            if let Some(page) = notebook.page_num(term.widget()) {
                notebook.remove_page(Some(page));
            }
        });
        let (me, w) = (Rc::downgrade(self), view.widget().downgrade());
        let request_close = move || {
            if let (Some(me), Some(w)) = (me.upgrade(), w.upgrade()) {
                me.close_page(w.upcast_ref(), ask.clone());
            }
        };
        let tab = tab_label(label, Some(request_close));
        let page = self.notebook.append_page(view.widget(), Some(&tab));
        self.notebook.set_current_page(Some(page));
        view.widget().grab_focus();
        view.widget().clone()
    }

    /// Open `path` in `$EDITOR` in a tab (or select the tab already editing it).
    pub fn edit_file(self: &Rc<Self>, path: &Path) {
        let existing = self.edits.borrow().get(path).map(|(t, _)| t.clone());
        if let Some(page) = existing.and_then(|t| self.notebook.page_num(&t)) {
            self.notebook.set_current_page(Some(page));
            self.focus_current();
            return;
        }
        let name = path.file_name().map_or_else(|| "edit".to_owned(), |n| format!("edit {}", n.to_string_lossy()));
        let editor = crate::settings::editor();
        // $0 is the command, split into words by the shell so arguments in it work. A graphical editor
        // opens its own window, so the tab says what it is waiting for instead of staying blank.
        let script = if editor.is_graphical() {
            "printf '\\n  Editing %s in %s.\\n  This tab stays open until you close the file there; closing the tab stops waiting.\\n\\n' \"$1\" \"$2\"; exec $0 \"$1\""
        } else {
            "exec $0 \"$1\""
        };
        let argv = ["sh", "-c", script, &editor.run_command(), &path.to_string_lossy(), &editor.program()].map(String::from);
        let term = self.new_command_tab(&name, &argv, CloseAsk::Editor);
        self.edits.borrow_mut().insert(path.to_path_buf(), (term, editor.quit_keys()));
    }

    /// Switch between a document's read view and its editor tab (Ctrl+Alt+E).
    pub fn toggle_edit(self: &Rc<Self>) {
        if let Some(doc) = self.current_document() {
            self.edit_file(&doc);
            return;
        }
        let page = self.notebook.nth_page(self.notebook.current_page());
        let editing = self.edits.borrow().iter().find(|(_, (t, _))| page.as_ref() == Some(t.upcast_ref::<Widget>())).map(|(p, _)| p.clone());
        if let Some(path) = editing {
            self.open_document(&path);
        }
    }

    /// Close a tab. An editor tab is asked to quit the way the editor's own users would: the editor
    /// closes the tab itself when it exits, and refuses (showing its own "unsaved changes" message)
    /// when there is something to lose. For editors without a known quit sequence, ask first.
    fn close_page(self: &Rc<Self>, page: &Widget, ask: CloseAsk) {
        let remove = {
            let (nb, page) = (self.notebook.downgrade(), page.downgrade());
            move || close_page(&nb, &page)
        };
        let agent = match ask {
            CloseAsk::No => return remove(),
            CloseAsk::Agent(name) => Some(name),
            CloseAsk::Editor => None,
        };
        if let Some(name) = agent {
            let Some(window) = self.notebook.root().and_downcast::<gtk4::Window>() else { return remove() };
            let dialog = gtk4::AlertDialog::builder()
                .message(format!("Close the {name} tab?"))
                .detail(format!("{name} is still running in this tab. Closing it ends the process."))
                .buttons(["Cancel", "Close tab"])
                .cancel_button(0)
                .default_button(0)
                .build();
            dialog.choose(Some(&window), gio::Cancellable::NONE, move |answer| {
                if answer == Ok(1) {
                    remove();
                }
            });
            return;
        }
        let quit_keys = self.edits.borrow().values().find(|(t, _)| t.upcast_ref::<Widget>() == page).and_then(|(_, k)| *k);
        if let (Some(term), Some(keys)) = (page.clone().downcast::<vte4::Terminal>().ok().map(TerminalView::from_widget), quit_keys) {
            term.send(keys);
            return;
        }
        let Some(window) = self.notebook.root().and_downcast::<gtk4::Window>() else { return remove() };
        let dialog = gtk4::AlertDialog::builder()
            .message("Close this editor?")
            .detail("The editor is still running. Unsaved changes will be lost.")
            .buttons(["Cancel", "Close editor"])
            .cancel_button(0)
            .default_button(0)
            .build();
        dialog.choose(Some(&window), gio::Cancellable::NONE, move |answer| {
            if answer == Ok(1) {
                remove();
            }
        });
    }

    /// Show a markdown file in read-mode: focus its tab (or window) if it is already open, else
    /// add a tab.
    pub fn open_document(self: &Rc<Self>, path: &Path) {
        self.ensure_started();
        if let Some((tab, win)) = self.popped.borrow().get(path) {
            win.present();
            tab.focus();
            return;
        }
        let existing = self.docs.borrow().get(path).cloned();
        if let Some(tab) = existing {
            if let Some(page) = self.notebook.page_num(tab.widget()) {
                self.notebook.set_current_page(Some(page));
                tab.focus();
                return;
            }
        }
        let tab = self.new_tab(path);
        self.add_doc_tab(&tab);
        tab.focus();
    }

    fn new_tab(self: &Rc<Self>, path: &Path) -> Rc<MarkdownTab> {
        let (open_me, edit_me, win_me) = (Rc::downgrade(self), Rc::downgrade(self), Rc::downgrade(self));
        MarkdownTab::new(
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
                        // an editor tab opened from a pop-out is in the main window: bring it up
                        if let Some(win) = me.notebook.root().and_downcast::<gtk4::Window>() {
                            win.present();
                        }
                    }
                }),
                toggle_window: Box::new(move |p| {
                    if let Some(me) = win_me.upgrade() {
                        me.toggle_window(&p);
                    }
                }),
            },
        )
    }

    /// Append a document's widget to the tab bar and select it.
    fn add_doc_tab(self: &Rc<Self>, tab: &Rc<MarkdownTab>) {
        let (nb, w) = (self.notebook.downgrade(), tab.widget().downgrade());
        let name = tab.path().file_name().map_or_else(|| "document".to_owned(), |n| n.to_string_lossy().into_owned());
        let label = tab_label(&name, Some(move || close_page(&nb, &w)));
        tab.set_in_window(false);
        let page = self.notebook.append_page(tab.widget(), Some(&label));
        self.notebook.set_current_page(Some(page));
        self.docs.borrow_mut().insert(tab.path().to_path_buf(), tab.clone());
    }

    /// Open a document directly in its own window (or raise it if it already has one).
    pub fn open_document_in_window(self: &Rc<Self>, path: &Path) {
        if self.popped.borrow().contains_key(path) {
            self.open_document(path);
            return;
        }
        let existing = self.docs.borrow().get(path).cloned();
        match existing {
            Some(_) => self.pop_out(path),
            None => {
                let tab = self.new_tab(path);
                self.show_in_window(&tab);
            }
        }
    }

    /// Move a document between its tab and its own window.
    pub fn toggle_window(self: &Rc<Self>, path: &Path) {
        if self.popped.borrow().contains_key(path) {
            self.dock(path);
        } else {
            self.pop_out(path);
        }
    }

    /// Take a document out of the tab bar into its own window.
    pub fn pop_out(self: &Rc<Self>, path: &Path) {
        let Some(tab) = self.docs.borrow_mut().remove(path) else { return };
        if let Some(page) = self.notebook.page_num(tab.widget()) {
            self.notebook.remove_page(Some(page));
        }
        self.show_in_window(&tab);
    }

    /// Put a document's widget (not currently in any container) into a new window of the same
    /// application. The window is a normal toplevel, so Hyprland tiles it; its class is the
    /// application id and its title is `launchdeck: <file name>`.
    fn show_in_window(self: &Rc<Self>, tab: &Rc<MarkdownTab>) {
        let Some(app) = gtk4::gio::Application::default().and_downcast::<gtk4::Application>() else { return };
        let name = tab.path().file_name().map_or_else(|| "document".to_owned(), |n| n.to_string_lossy().into_owned());
        let win = gtk4::ApplicationWindow::builder()
            .application(&app)
            .title(format!("launchdeck: {name}"))
            .default_width(900)
            .default_height(1000)
            .build();
        tab.set_in_window(true);
        win.set_child(Some(tab.widget()));
        // Ctrl+Alt+W docks the document again (the main window's shortcuts do not reach this window)
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let (me_keys, path_keys) = (Rc::downgrade(self), tab.path().to_path_buf());
        keys.connect_key_pressed(move |_, key, _, state| {
            let want = gtk4::gdk::ModifierType::CONTROL_MASK | gtk4::gdk::ModifierType::ALT_MASK;
            if state.contains(want) && key.to_lower() == gtk4::gdk::Key::w {
                if let Some(me) = me_keys.upgrade() {
                    me.dock(&path_keys);
                }
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
        win.add_controller(keys);
        let (me, path) = (Rc::downgrade(self), tab.path().to_path_buf());
        win.connect_close_request(move |_| {
            // closing the window closes the document; the main window is not affected
            if let Some(me) = me.upgrade() {
                me.popped.borrow_mut().remove(&path);
            }
            gtk4::glib::Propagation::Proceed
        });
        self.popped.borrow_mut().insert(tab.path().to_path_buf(), (tab.clone(), win.clone()));
        win.present();
        tab.focus();
    }

    /// Put a document from its own window back into the tab bar.
    pub fn dock(self: &Rc<Self>, path: &Path) {
        let Some((tab, win)) = self.popped.borrow_mut().remove(path) else { return };
        win.set_child(None::<&Widget>);
        win.close();
        self.add_doc_tab(&tab);
        if let Some(main) = self.notebook.root().and_downcast::<gtk4::Window>() {
            main.present();
        }
        tab.focus();
    }

    /// `path` (a file, or a folder with everything in it) was moved to the trash: close the
    /// read-mode tabs and windows of the files that went with it, since there is nothing left to
    /// show. Editor tabs stay open: they may hold unsaved text, and closing one asks the editor.
    pub fn forget_path(&self, path: &Path) {
        let tabs: Vec<_> = self.docs.borrow().iter().filter(|(p, _)| p.starts_with(path)).map(|(_, t)| t.widget().clone()).collect();
        for widget in tabs {
            if let Some(page) = self.notebook.page_num(&widget) {
                self.notebook.remove_page(Some(page));
            }
        }
        let windows: Vec<_> = self.popped.borrow().iter().filter(|(p, _)| p.starts_with(path)).map(|(_, (_, w))| w.clone()).collect();
        for w in windows {
            w.close();
        }
    }

    /// Close every pop-out window of this project (the app is quitting).
    pub fn close_windows(&self) {
        let windows: Vec<_> = self.popped.borrow().values().map(|(_, w)| w.clone()).collect();
        for w in windows {
            w.close();
        }
    }

    /// Close the current tab unless it is the terminal (first) tab.
    pub fn close_current_tab(self: &Rc<Self>) {
        let Some(page) = self.notebook.current_page().filter(|&p| p > 0).and_then(|p| self.notebook.nth_page(Some(p))) else { return };
        let ask = if self.edits.borrow().values().any(|(t, _)| t.upcast_ref::<Widget>() == &page) {
            CloseAsk::Editor
        } else if let Some((_, name)) = self.agent_terms.borrow().iter().find(|(t, _)| t.upcast_ref::<Widget>() == &page) {
            CloseAsk::Agent(name.clone())
        } else {
            CloseAsk::No
        };
        self.close_page(&page, ask);
    }

    /// Apply the current theme to every terminal and document of this project.
    pub fn restyle(&self) {
        for i in 0..self.notebook.n_pages() {
            if let Some(term) = self.notebook.nth_page(Some(i)).and_downcast::<vte4::Terminal>() {
                crate::theme::style_terminal(&term);
            }
        }
        for tab in self.docs.borrow().values() {
            tab.restyle();
        }
        for (tab, _) in self.popped.borrow().values() {
            tab.restyle();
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
/// Longest tab name shown in full; longer names end in an ellipsis.
const MAX_TAB_CHARS: usize = 22;
/// Shortest a tab name may get when many tabs are open (then the tab bar scrolls instead).
const MIN_TAB_CHARS: i32 = 5;
/// Rough pixels per character of a tab name, and per tab for its padding and close button.
const TAB_CHAR_PX: i32 = 9;
const TAB_CHROME_PX: i32 = 60;
/// Room kept free at the end of the tab bar for the "+" button.
const TAB_BAR_RESERVED_PX: i32 = 48;

/// Refit the tab names once the widget has its new size (soon, not inside the size change).
fn fit_tabs_later(nb: &Notebook) {
    let weak = nb.downgrade();
    glib::idle_add_local_once(move || {
        if let Some(nb) = weak.upgrade() {
            fit_tabs(&nb);
        }
    });
}

/// Give every tab name the room an equal share of the tab bar allows: full names while they fit,
/// shorter ones (ending in an ellipsis) as tabs are added, never fewer than `MIN_TAB_CHARS`.
fn fit_tabs(nb: &Notebook) {
    let n = nb.n_pages().max(1) as i32;
    let per_tab = (nb.width() - TAB_BAR_RESERVED_PX).max(0) / n;
    let chars = ((per_tab - TAB_CHROME_PX) / TAB_CHAR_PX).clamp(MIN_TAB_CHARS, MAX_TAB_CHARS as i32);
    for i in 0..nb.n_pages() {
        let label = nb.nth_page(Some(i)).and_then(|page| nb.tab_label(&page)).and_then(|tab| tab.first_child()).and_downcast::<Label>();
        if let Some(label) = label {
            let len = label.label().chars().count() as i32;
            label.set_width_chars(len.min(chars));
            label.set_max_width_chars(chars);
        }
    }
}

fn tab_label(text: &str, on_close: Option<impl Fn() + 'static>) -> GBox {
    let b = GBox::new(Orientation::Horizontal, 6);
    // Long names are shortened (the full name is the tooltip) so many tabs fit. The label must ask for
    // its full width up to the limit: an ellipsizing label that asks for nothing gets only "...".
    let chars = text.chars().count().min(MAX_TAB_CHARS) as i32;
    b.append(&Label::builder().label(text).ellipsize(gtk4::pango::EllipsizeMode::End).width_chars(chars).max_width_chars(MAX_TAB_CHARS as i32).tooltip_text(text).build());
    if let Some(on_close) = on_close {
        let close = Button::from_icon_name("window-close-symbolic");
        close.set_has_frame(false);
        close.add_css_class("flat");
        let middle = gtk4::GestureClick::new();
        middle.set_button(gtk4::gdk::BUTTON_MIDDLE);
        let on_close = Rc::new(on_close);
        let again = on_close.clone();
        middle.connect_released(move |_, _, _, _| again());
        b.add_controller(middle);
        close.connect_clicked(move |_| on_close());
        b.append(&close);
    }
    b
}
