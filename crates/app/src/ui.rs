//! Main window: sidebar (pinned files on top, active projects below) and the main viewport with a
//! per-project tab bar whose first tab is the project's terminal. See docs/architecture.md.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{
    gdk, glib, Application, ApplicationWindow, Box as GBox, EventControllerKey, Label, ListBox, ListBoxRow,
    Orientation, Paned, ScrolledWindow, SelectionMode, Stack,
};
use launchdeck_core::{WindowState, Workspace};

use crate::project::ProjectView;

const DEFAULT_SIZE: (i32, i32) = (1200, 800);
const SIDEBAR_WIDTH: i32 = 280;
const EMPTY_PAGE: &str = "empty"; // project pages are named by absolute path, so this cannot clash

struct App {
    window: ApplicationWindow,
    ws: RefCell<Workspace>,
    pins_list: ListBox,
    projects_list: ListBox,
    header: Label,
    stack: Stack,
    /// One view per active project, kept alive while the project stays active so switching
    /// projects only swaps widgets and never restarts a terminal.
    views: RefCell<HashMap<PathBuf, Rc<ProjectView>>>,
    /// Set while the lists are being changed from code, to ignore selection signals.
    syncing: Cell<bool>,
    timing: bool,
}

pub fn build(app: &Application) {
    let ws = launchdeck_core::load();
    let (w, h) = ws.window.map_or(DEFAULT_SIZE, |s| (s.width, s.height));

    let pins_list = new_list();
    let projects_list = new_list();
    let header = Label::builder().xalign(0.0).use_markup(true).build();
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let sidebar = GBox::new(Orientation::Vertical, 0);
    sidebar.append(&section_title("PINNED FILES"));
    sidebar.append(&scrolled(&pins_list, 120));
    sidebar.append(&section_title("PROJECTS"));
    sidebar.append(&scrolled(&projects_list, 200));
    sidebar.set_width_request(SIDEBAR_WIDTH);

    let main = GBox::new(Orientation::Vertical, 0);
    header.set_margin_start(12);
    header.set_margin_end(12);
    header.set_margin_top(8);
    header.set_margin_bottom(8);
    main.append(&header);
    main.append(&stack);

    let paned = Paned::new(Orientation::Horizontal);
    paned.set_start_child(Some(&sidebar));
    paned.set_end_child(Some(&main));
    paned.set_position(SIDEBAR_WIDTH);
    paned.set_shrink_start_child(false);
    paned.set_resize_start_child(false);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("launchdeck")
        .default_width(w)
        .default_height(h)
        .child(&paned)
        .build();

    let me = Rc::new(App {
        window: window.clone(),
        ws: RefCell::new(ws),
        pins_list,
        projects_list,
        header,
        stack,
        views: RefCell::new(HashMap::new()),
        syncing: Cell::new(false),
        timing: std::env::var_os("LAUNCHDECK_TIMING").is_some(),
    });
    me.stack.add_named(&empty_page(), Some(EMPTY_PAGE));
    me.rebuild();
    me.connect_signals();
    window.present();
    me.focus_viewport();
}

impl App {
    /// Rebuild the sidebar lists from the workspace, add or drop project views, then show the
    /// selected project. Call after the set of pins or projects changes.
    fn rebuild(self: &Rc<Self>) {
        self.syncing.set(true);
        {
            let ws = self.ws.borrow();
            clear(&self.pins_list);
            if ws.pins().is_empty() {
                self.pins_list.append(&hint_row("No pinned files"));
            }
            for pin in ws.pins() {
                self.pins_list.append(&item_row(&file_name(&pin.path), &parent_display(&pin.path)));
            }
            clear(&self.projects_list);
            if ws.projects().is_empty() {
                self.projects_list.append(&hint_row("No active projects"));
            }
            for project in ws.projects() {
                self.projects_list.append(&item_row(&project.name(), &parent_display(&project.path)));
            }

            let mut views = self.views.borrow_mut();
            views.retain(|path, view| {
                let keep = ws.projects().iter().any(|p| &p.path == path);
                if !keep {
                    self.stack.remove(view.widget());
                }
                keep
            });
            for project in ws.projects() {
                views.entry(project.path.clone()).or_insert_with(|| {
                    let me = Rc::downgrade(self);
                    let view = ProjectView::new(&project.path, move || {
                        if let Some(me) = me.upgrade() {
                            me.update_header();
                        }
                    });
                    self.stack.add_named(view.widget(), Some(&project.path.to_string_lossy()));
                    view
                });
            }
        }
        self.syncing.set(false);
        self.show_selected();
    }

    /// Show the selected project's page and header, starting its terminal on first use. Does not
    /// rebuild the sidebar, so keyboard focus in the lists survives.
    fn show_selected(&self) {
        self.syncing.set(true);
        let selected = self.ws.borrow().selected().map(|p| p.path.clone());
        match &selected {
            Some(path) => {
                if let Some(view) = self.views.borrow().get(path).cloned() {
                    view.ensure_started();
                }
                self.stack.set_visible_child_name(&path.to_string_lossy());
                let idx = self.ws.borrow().projects().iter().position(|p| &p.path == path);
                if let Some(i) = idx {
                    self.projects_list.select_row(self.projects_list.row_at_index(i as i32).as_ref());
                }
            }
            None => self.stack.set_visible_child_name(EMPTY_PAGE),
        }
        self.syncing.set(false);
        self.update_header();
    }

    fn update_header(&self) {
        let ws = self.ws.borrow();
        let Some(sel) = ws.selected() else {
            self.header.set_markup("<b>launchdeck</b>");
            return;
        };
        let name = glib::markup_escape_text(&sel.name());
        let branch = self.views.borrow().get(&sel.path).and_then(|v| v.branch_label());
        match branch {
            Some(b) => self.header.set_markup(&format!("<b>{name}</b>  <span alpha=\"65%\">\u{2387} {}</span>", glib::markup_escape_text(&b))),
            None => self.header.set_markup(&format!("<b>{name}</b>")),
        }
    }

    fn connect_signals(self: &Rc<Self>) {
        let me = self.clone();
        self.projects_list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            if me.syncing.get() {
                return;
            }
            let path = me.ws.borrow().projects().get(row.index() as usize).map(|p| p.path.clone());
            if let Some(path) = path {
                me.select_project(&path, false);
            }
        });

        // Enter or double-click on a project: go into it.
        let me = self.clone();
        self.projects_list.connect_row_activated(move |_, row| {
            let path = me.ws.borrow().projects().get(row.index() as usize).map(|p| p.path.clone());
            if let Some(path) = path {
                me.select_project(&path, true);
            }
        });

        let me = self.clone();
        self.pins_list.connect_row_activated(move |_, row| {
            let pin = me.ws.borrow().pins().get(row.index() as usize).map(|p| p.path.clone());
            match (pin, me.selected_view()) {
                (Some(pin), Some(view)) => view.open_document(&pin),
                (Some(pin), None) => eprintln!("launchdeck: add a project first, documents open in a project's tab bar ({})", pin.display()),
                _ => {}
            }
        });

        // App shortcuts use the capture phase: the terminal widget would otherwise consume them.
        let keys = EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let me = self.clone();
        keys.connect_key_pressed(move |_, key, _, state| me.on_key(key, state));
        self.window.add_controller(keys);

        let me = self.clone();
        self.window.connect_close_request(move |win| {
            me.ws.borrow_mut().window = Some(WindowState { width: win.default_width(), height: win.default_height() });
            me.save();
            glib::Propagation::Proceed
        });
    }

    fn selected_view(&self) -> Option<Rc<ProjectView>> {
        let path = self.ws.borrow().selected().map(|p| p.path.clone())?;
        self.views.borrow().get(&path).cloned()
    }

    /// Keys (see CLAUDE.md): Ctrl+Alt+Up/Down project, Ctrl+Alt+1..9 project N, Ctrl+Alt+T
    /// terminal tab, Ctrl+Alt+E edit the current document in $EDITOR, Ctrl+Alt+F pinned files, Ctrl+Alt+Left/Right previous/next tab, Ctrl+Alt+B sidebar focus;
    /// Ctrl+Shift+T new shell tab, Ctrl+Shift+W close tab, Ctrl+Shift+C/V copy/paste.
    fn on_key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let ctrl_alt = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK;
        let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        if state.contains(ctrl_alt) {
            return self.on_ctrl_alt(key);
        }
        if state.contains(ctrl_shift) && !state.contains(gdk::ModifierType::ALT_MASK) {
            match key.to_lower() {
                gdk::Key::t => {
                    if let Some(v) = self.selected_view() {
                        v.new_shell_tab();
                    }
                }
                gdk::Key::w => {
                    if let Some(v) = self.selected_view() {
                        v.close_current_tab();
                        v.focus_current();
                    }
                }
                gdk::Key::c => {
                    if let Some(t) = self.selected_view().and_then(|v| v.current_terminal()) {
                        t.copy();
                    }
                }
                gdk::Key::v => {
                    if let Some(t) = self.selected_view().and_then(|v| v.current_terminal()) {
                        t.paste();
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn on_ctrl_alt(self: &Rc<Self>, key: gdk::Key) -> glib::Propagation {
        let count = self.ws.borrow().projects().len();
        let current = {
            let ws = self.ws.borrow();
            ws.selected().and_then(|s| ws.projects().iter().position(|p| p.path == s.path))
        };
        let target = match key {
            gdk::Key::Up if count > 0 => Some(current.map_or(count - 1, |i| (i + count - 1) % count)),
            gdk::Key::Down if count > 0 => Some(current.map_or(0, |i| (i + 1) % count)),
            k => k
                .to_unicode()
                .and_then(|c| c.to_digit(10))
                .and_then(|d| (d >= 1).then(|| d as usize - 1))
                .filter(|&i| i < count),
        };
        if let Some(i) = target {
            let path = self.ws.borrow().projects()[i].path.clone();
            self.select_project(&path, true);
            return glib::Propagation::Stop;
        }
        match key.to_lower() {
            gdk::Key::t => {
                if let Some(v) = self.selected_view() {
                    v.show_terminal_tab();
                }
            }
            gdk::Key::e => {
                if let Some(v) = self.selected_view() {
                    if let Some(doc) = v.current_document() {
                        v.edit_file(&doc);
                    }
                }
            }
            gdk::Key::Left | gdk::Key::Right => {
                if let Some(v) = self.selected_view() {
                    v.step_tab(if key == gdk::Key::Left { -1 } else { 1 });
                }
            }
            gdk::Key::f => {
                // focus the pinned files (not Ctrl+Alt+P: fcitx5 uses it to toggle preedit); arrow keys move, Enter opens the file
                if let Some(row) = self.pins_list.row_at_index(0).filter(|r| r.is_selectable()) {
                    self.pins_list.select_row(Some(&row));
                    row.grab_focus();
                }
            }
            gdk::Key::b => {
                if self.projects_list.has_focus() || self.pins_list.has_focus() || self.projects_list.focus_child().is_some() || self.pins_list.focus_child().is_some() {
                    self.focus_viewport();
                } else if let Some(row) = self.projects_list.selected_row() {
                    row.grab_focus();
                } else {
                    self.projects_list.grab_focus();
                }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    /// Select a project and show it; `enter` also moves keyboard focus into its terminal.
    fn select_project(&self, path: &Path, enter: bool) {
        let started = Instant::now();
        if self.ws.borrow_mut().select(path) {
            self.show_selected();
            self.save();
            if enter {
                self.focus_viewport();
            }
            if self.timing {
                let sync_ms = started.elapsed().as_secs_f64() * 1000.0;
                self.stack.add_tick_callback(move |_, _| {
                    eprintln!("project switch: {sync_ms:.1} ms to swap, {:.1} ms to next frame", started.elapsed().as_secs_f64() * 1000.0);
                    glib::ControlFlow::Break
                });
            }
        }
    }

    fn focus_viewport(&self) {
        if let Some(v) = self.selected_view() {
            v.focus_current();
        }
    }

    fn save(&self) {
        if let Err(e) = launchdeck_core::save(&self.ws.borrow()) {
            eprintln!("launchdeck: cannot save state: {e}");
        }
    }
}

fn new_list() -> ListBox {
    let list = ListBox::new();
    list.set_selection_mode(SelectionMode::Single);
    list.set_activate_on_single_click(false);
    list
}

fn scrolled(list: &ListBox, min_height: i32) -> ScrolledWindow {
    let sw = ScrolledWindow::new();
    sw.set_child(Some(list));
    sw.set_min_content_height(min_height);
    sw.set_vexpand(true);
    sw
}

fn section_title(text: &str) -> Label {
    let l = Label::builder().label(text).xalign(0.0).css_classes(["caption-heading"]).build();
    l.set_margin_start(12);
    l.set_margin_top(10);
    l.set_margin_bottom(4);
    l
}

fn item_row(title: &str, subtitle: &str) -> ListBoxRow {
    let b = GBox::new(Orientation::Vertical, 0);
    b.append(&Label::builder().label(title).xalign(0.0).ellipsize(gtk4::pango::EllipsizeMode::End).build());
    b.append(
        &Label::builder()
            .label(subtitle)
            .xalign(0.0)
            .css_classes(["dim-label", "caption"])
            .ellipsize(gtk4::pango::EllipsizeMode::Start)
            .build(),
    );
    b.set_margin_start(12);
    b.set_margin_end(12);
    b.set_margin_top(4);
    b.set_margin_bottom(4);
    ListBoxRow::builder().child(&b).build()
}

fn hint_row(text: &str) -> ListBoxRow {
    let l = Label::builder().label(text).xalign(0.0).css_classes(["dim-label"]).build();
    l.set_margin_start(12);
    l.set_margin_top(6);
    l.set_margin_bottom(6);
    ListBoxRow::builder().child(&l).selectable(false).activatable(false).build()
}

fn clear(list: &ListBox) {
    while let Some(row) = list.first_child() {
        list.remove(&row);
    }
}

fn empty_page() -> Label {
    Label::builder()
        .label("No active projects.\nAdd one to start (arrives with T-09).")
        .justify(gtk4::Justification::Center)
        .css_classes(["dim-label"])
        .build()
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Parent directory for display, with the home directory shortened to `~`.
fn parent_display(path: &Path) -> String {
    let parent = path.parent().unwrap_or(path);
    match std::env::var_os("HOME").map(PathBuf::from).and_then(|h| parent.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        Some(rel) if rel.as_os_str().is_empty() => "~".into(),
        Some(rel) => format!("~/{}", rel.display()),
        None => parent.display().to_string(),
    }
}
