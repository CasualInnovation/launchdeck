//! Main window: sidebar (pinned files on top, active projects below) and the main viewport with a
//! per-project tab bar whose first tab is the project's terminal. See docs/architecture.md.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{
    gdk, glib, Application, ApplicationWindow, Box as GBox, Button, EventControllerKey, Label, ListBox, ListBoxRow,
    Orientation, Paned, ScrolledWindow, SelectionMode, Stack,
};
use launchdeck_core::{Opened, SortKey, WindowState, Workspace};

use crate::dialogs::{self, Candidate, CandidateState};
use crate::project::ProjectView;
use crate::tree::{self, parent_display, ProjectTree};

const DEFAULT_SIZE: (i32, i32) = (1200, 800);
const SIDEBAR_WIDTH: i32 = 280;
/// Prefix of the text a dragged pin row carries, so other text dropped on the list is ignored.
const PIN_DRAG_PREFIX: &str = "launchdeck-pin:";
const EMPTY_PAGE: &str = "empty"; // project pages are named by absolute path, so this cannot clash

struct App {
    window: ApplicationWindow,
    ws: RefCell<Workspace>,
    pins_list: ListBox,
    tree: Rc<ProjectTree>,
    header: Label,
    stack: Stack,
    /// One view per active project, kept alive while the project stays active so switching
    /// projects only swaps widgets and never restarts a terminal.
    views: RefCell<HashMap<PathBuf, Rc<ProjectView>>>,
    /// Views of projects that were unloaded: out of the window but with their terminals and tabs
    /// still alive, so reloading a project in the same session brings everything back.
    parked: RefCell<HashMap<PathBuf, Rc<ProjectView>>>,
    /// Where each unloaded project was in the list, for reloading it in place.
    unload_positions: RefCell<HashMap<PathBuf, usize>>,
    /// Set while the lists are being changed from code, to ignore selection signals.
    syncing: Cell<bool>,
    timing: bool,
    settings: gtk4::MenuButton,
}

pub fn build(app: &Application, args: &[String]) {
    let mut ws = launchdeck_core::load();
    crate::theme::set_mode(ws.theme);
    crate::theme::apply_to_display();
    let mut changed = false;
    for arg in args {
        match ws.open_path(arg) {
            Opened::Project { added } | Opened::Pin { added } => changed |= added,
            Opened::Ignored(why) => eprintln!("launchdeck: {why}"),
        }
    }
    if !args.is_empty() {
        changed = true; // opening a folder also selects it
    }
    let (w, h) = ws.window.map_or(DEFAULT_SIZE, |s| (s.width, s.height));

    let pins_list = new_list();
    let tree_holder = ScrolledWindow::new();
    let header = Label::builder().xalign(0.0).use_markup(true).hexpand(true).css_classes(["project-header"]).build();
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let editor_slot: Rc<RefCell<Option<Box<dyn Fn(Option<String>)>>>> = Rc::default();
    let settings_slot: Rc<RefCell<Option<Box<dyn Fn(launchdeck_core::ThemeMode)>>>> = Rc::default();
    let root_slot: Rc<RefCell<Option<Box<dyn Fn(Option<PathBuf>)>>>> = Rc::default();
    let agents_slot: Rc<RefCell<Option<Box<dyn Fn(Vec<launchdeck_core::Agent>)>>>> = Rc::default();
    let pin_button = section_button("Pin a markdown file (Ctrl+Alt+M), or create a new one (Ctrl+Alt+Shift+M)");
    let add_button = section_button("Add a project (Ctrl+Alt+N)");
    let sort_pins_button = sort_button("Sort the pinned files");
    let sort_projects_button = sort_button("Sort the projects");
    let sidebar = GBox::new(Orientation::Vertical, 0);
    sidebar.append(&section_title("PINNED FILES", &[&sort_pins_button, &pin_button]));
    sidebar.append(&scrolled(&pins_list, 120));
    sidebar.append(&section_title("PROJECTS", &[&sort_projects_button, &add_button]));
    sidebar.append(&tree_scroller(&tree_holder));
    let settings_holder = GBox::new(Orientation::Horizontal, 0);
    crate::settings::set_editor_setting(ws.editor.clone());
    crate::settings::set_projects_root_setting(ws.projects_root.clone());
    crate::settings::set_agents(ws.agent_list());
    let settings_button = crate::settings::button(
        ws.theme,
        {
            let slot = settings_slot.clone();
            move |mode| {
                if let Some(f) = slot.borrow().as_ref() {
                    f(mode);
                }
            }
        },
        {
            let slot = editor_slot.clone();
            move |editor| {
                if let Some(f) = slot.borrow().as_ref() {
                    f(editor);
                }
            }
        },
        {
            let slot = root_slot.clone();
            move |root| {
                if let Some(f) = slot.borrow().as_ref() {
                    f(root);
                }
            }
        },
        {
            let slot = agents_slot.clone();
            move |list| {
                if let Some(f) = slot.borrow().as_ref() {
                    f(list);
                }
            }
        },
    );
    settings_holder.append(&settings_button);
    settings_holder.set_margin_start(6);
    settings_holder.set_margin_top(2);
    settings_holder.set_margin_bottom(6);
    sidebar.append(&settings_holder);
    sidebar.set_width_request(SIDEBAR_WIDTH);
    sidebar.add_css_class("sidebar");

    let main = GBox::new(Orientation::Vertical, 0);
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

    let me = Rc::new_cyclic(|weak: &std::rc::Weak<App>| {
        // the tree reports clicks and keys through these; they reach the App through a weak handle
        let (w1, w2, w3, w4, w5, w6, w7, w8, w9, w10) = (weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone());
        let tree = ProjectTree::new(tree::Callbacks {
            select_project: Box::new(move |p| {
                if let Some(me) = w1.upgrade() {
                    me.select_project(&p, false);
                }
            }),
            enter_project: Box::new(move |p| {
                if let Some(me) = w2.upgrade() {
                    me.select_project(&p, true);
                }
            }),
            open_file: Box::new(move |root, file| {
                if let Some(me) = w3.upgrade() {
                    me.open_file(&root, &file);
                }
            }),
            edit_file: Box::new(move |root, file| {
                if let Some(me) = w4.upgrade() {
                    me.edit_file(&root, &file);
                }
            }),
            open_in_window: Box::new(move |root, file| {
                if let Some(me) = w7.upgrade() {
                    me.open_file_in_window(&root, &file);
                }
            }),
            pin_file: Box::new(move |file| {
                if let Some(me) = w5.upgrade() {
                    me.pin(&file);
                }
            }),
            created: Box::new(move |root, path, kind| {
                if let Some(me) = w8.upgrade() {
                    if kind == launchdeck_core::EntryKind::File {
                        me.edit_file(&root, &path);
                    }
                }
            }),
            delete_entry: Box::new(move |path| {
                if let Some(me) = w9.upgrade() {
                    me.ask_trash(&path);
                }
            }),
            unload_project: Box::new(move |p| {
                if let Some(me) = w6.upgrade() {
                    me.ask_unload(&p);
                }
            }),
            // Changing the rows inside the drop handler would destroy the row that is still being
            // dragged and leave the drag unfinished (the window then ignores the mouse and keys), so
            // the move runs once the drop has completed.
            move_project: Box::new(move |dragged, onto| {
                let weak = w10.clone();
                glib::idle_add_local_once(move || {
                    if let Some(me) = weak.upgrade() {
                        me.move_project_onto(&dragged, &onto);
                    }
                });
            }),
        });
        tree_holder.set_child(Some(tree.widget()));
        App {
            window: window.clone(),
            ws: RefCell::new(ws),
            pins_list,
            tree,
            header,
            stack,
            views: RefCell::new(HashMap::new()),
            parked: RefCell::new(HashMap::new()),
            unload_positions: RefCell::new(HashMap::new()),
            syncing: Cell::new(false),
            timing: std::env::var_os("LAUNCHDECK_TIMING").is_some(),
            settings: settings_button.clone(),
        }
    });
    {
        let weak = Rc::downgrade(&me);
        let pin_menu = pin_menu(&pin_button, weak.clone());
        pin_button.connect_clicked(move |_| pin_menu.popup());
        for (button, projects) in [(&sort_pins_button, false), (&sort_projects_button, true)] {
            let weak = weak.clone();
            let items: Vec<(&str, Box<dyn Fn()>)> = [("Alphabetical", SortKey::Alphabetical), ("Last used", SortKey::LastUsed), ("Recently added", SortKey::RecentlyAdded)]
                .into_iter()
                .map(|(label, key)| {
                    let weak = weak.clone();
                    let run: Box<dyn Fn()> = Box::new(move || {
                        if let Some(me) = weak.upgrade() {
                            me.sort_list(projects, key);
                        }
                    });
                    (label, run)
                })
                .collect();
            let menu = flat_menu(button, items);
            button.connect_clicked(move |_| menu.popup());
        }
        let weak = Rc::downgrade(&me);
        add_button.connect_clicked(move |_| {
            if let Some(me) = weak.upgrade() {
                me.ask_add_project();
            }
        });
    }
    {
        let weak = Rc::downgrade(&me);
        *settings_slot.borrow_mut() = Some(Box::new(move |mode| {
            if let Some(me) = weak.upgrade() {
                me.set_theme(mode);
            }
        }));
        let weak = Rc::downgrade(&me);
        *root_slot.borrow_mut() = Some(Box::new({
            let weak = weak.clone();
            move |root| {
                if let Some(me) = weak.upgrade() {
                    me.ws.borrow_mut().projects_root = root;
                    me.save();
                }
            }
        }));
        let weak = Rc::downgrade(&me);
        *agents_slot.borrow_mut() = Some(Box::new(move |list| {
            if let Some(me) = weak.upgrade() {
                me.ws.borrow_mut().agents = Some(list);
                me.save();
            }
        }));
        let weak = Rc::downgrade(&me);
        *editor_slot.borrow_mut() = Some(Box::new(move |editor| {
            if let Some(me) = weak.upgrade() {
                crate::settings::set_editor_setting(editor.clone());
                me.ws.borrow_mut().editor = editor;
                me.save();
            }
        }));
    }
    me.stack.add_named(&empty_page(), Some(EMPTY_PAGE));
    if changed {
        me.save();
    }
    me.rebuild();
    me.connect_signals();
    window.present();
    crate::timing::mark("window presented");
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
                let missing = !pin.path.is_file();
                let (weak, path) = (Rc::downgrade(self), pin.path.clone());
                let (weak_drop, onto) = (weak.clone(), path.clone());
                let row = item_row(&file_name(&pin.path), &parent_display(&pin.path), missing, "Unpin", move || {
                    if let Some(me) = weak.upgrade() {
                        me.unpin(&path);
                    }
                });
                // drag a pinned file onto another one to reorder
                let dragged_path = pin.path.clone();
                let drag = gtk4::DragSource::new();
                drag.set_actions(gdk::DragAction::MOVE);
                drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&format!("{PIN_DRAG_PREFIX}{}", dragged_path.display()).to_value())));
                drag.connect_drag_begin(|source, _| {
                    if let Some(widget) = source.widget() {
                        source.set_icon(Some(&gtk4::WidgetPaintable::new(Some(&widget))), 0, 0);
                    }
                });
                row.add_controller(drag);
                let drop = gtk4::DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
                drop.connect_drop(move |_, value, _, _| {
                    let Some(dragged) = value.get::<String>().ok().and_then(|s| s.strip_prefix(PIN_DRAG_PREFIX).map(PathBuf::from)) else { return false };
                    // after the drop has completed, see the project drop in `App::new`
                    let (weak, onto) = (weak_drop.clone(), onto.clone());
                    glib::idle_add_local_once(move || {
                        if let Some(me) = weak.upgrade() {
                            me.move_pin_onto(&dragged, &onto);
                        }
                    });
                    true
                });
                row.add_controller(drop);
                self.pins_list.append(&row);
            }
            let paths: Vec<PathBuf> = ws.projects().iter().map(|p| p.path.clone()).collect();
            self.tree.set_projects(&paths);

            let mut views = self.views.borrow_mut();
            // unloaded projects leave the window but keep running (parked)
            views.retain(|path, view| {
                let keep = ws.projects().iter().any(|p| &p.path == path);
                if !keep {
                    self.stack.remove(view.widget());
                    self.parked.borrow_mut().insert(path.clone(), view.clone());
                }
                keep
            });
            for project in ws.projects() {
                views.entry(project.path.clone()).or_insert_with(|| {
                    let view = self.parked.borrow_mut().remove(&project.path).unwrap_or_else(|| {
                        let me = Rc::downgrade(self);
                        ProjectView::new(&project.path, move || {
                            if let Some(me) = me.upgrade() {
                                me.update_header();
                            }
                        })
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
                self.tree.select_project(path);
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
            Some(b) => self.header.set_markup(&format!("<b>{name}</b>  <span foreground=\"{}\">\u{2387} {}</span>", crate::theme::palette().accent, glib::markup_escape_text(&b))),
            None => self.header.set_markup(&format!("<b>{name}</b>")),
        }
    }

    fn connect_signals(self: &Rc<Self>) {
        let me = self.clone();
        self.pins_list.connect_row_activated(move |_, row| {
            let pin = me.ws.borrow().pins().get(row.index() as usize).map(|p| p.path.clone());
            if let Some(pin) = &pin {
                me.ws.borrow_mut().mark_used(pin);
                me.save();
            }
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
            // closing the main window ends the app, and with it every pop-out window
            for view in me.views.borrow().values().chain(me.parked.borrow().values()) {
                view.close_windows();
            }
            glib::Propagation::Proceed
        });
    }

    fn selected_view(&self) -> Option<Rc<ProjectView>> {
        let path = self.ws.borrow().selected().map(|p| p.path.clone())?;
        self.views.borrow().get(&path).cloned()
    }

    /// Keys (see CLAUDE.md): Ctrl+Alt+Up/Down project, Ctrl+Alt+1..9 project N, Ctrl+Alt+T
    /// terminal tab, Ctrl+Alt+E edit the current document in $EDITOR, Ctrl+Alt+W pop the current document out into its own window (and back), Ctrl+Alt+F pinned files, Ctrl+Alt+O quick-open, Ctrl+Alt+Left/Right previous/next tab, Ctrl+Alt+B sidebar focus;
    /// Ctrl+Shift+T new shell tab, Ctrl+Shift+W close tab, Ctrl+Shift+C/V copy/paste.
    fn on_key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let ctrl_alt = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK;
        let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        if state.contains(ctrl_alt) {
            return self.on_ctrl_alt(key);
        }
        if state.contains(gdk::ModifierType::ALT_MASK) && !state.contains(gdk::ModifierType::CONTROL_MASK) && matches!(key, gdk::Key::Up | gdk::Key::Down) {
            return if self.shift_focused(if key == gdk::Key::Up { -1 } else { 1 }) { glib::Propagation::Stop } else { glib::Propagation::Proceed };
        }
        if state.is_empty() && matches!(key, gdk::Key::Delete | gdk::Key::BackSpace | gdk::Key::w) {
            let pin_path = || Self::focused_row(&self.pins_list).and_then(|i| self.ws.borrow().pins().get(i).map(|p| p.path.clone()));
            if key == gdk::Key::w {
                // `w` on a pinned file opens it in its own window
                if let (Some(pin), Some(view)) = (pin_path(), self.selected_view()) {
                    view.open_document_in_window(&pin);
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }
            // Delete in the sidebar unloads a project or unpins a file
            if let Some(path) = self.tree.focused_project() {
                self.ask_unload(&path);
                return glib::Propagation::Stop;
            }
            if let Some(path) = pin_path() {
                self.unpin(&path);
                return glib::Propagation::Stop;
            }
            return glib::Propagation::Proceed;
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
        // Shift matters for this one only; everything else below ignores it
        if key == gdk::Key::M {
            self.ask_new_pin_file();
            return glib::Propagation::Stop;
        }
        match key.to_lower() {
            gdk::Key::t => {
                if let Some(v) = self.selected_view() {
                    v.show_terminal_tab();
                }
            }
            gdk::Key::w => {
                if let Some(v) = self.selected_view() {
                    if let Some(doc) = v.current_document() {
                        v.toggle_window(&doc);
                    }
                }
            }
            gdk::Key::e => {
                if let Some(v) = self.selected_view() {
                    v.toggle_edit();
                }
            }
            gdk::Key::Left | gdk::Key::Right => {
                if let Some(v) = self.selected_view() {
                    v.step_tab(if key == gdk::Key::Left { -1 } else { 1 });
                }
            }
            gdk::Key::a => {
                // the "new tab" menu: a shell or one of the agents
                if let Some(v) = self.selected_view() {
                    v.popup_new_tab_menu();
                }
            }
            gdk::Key::n => self.ask_add_project(),
            gdk::Key::s => self.settings.popup(),
            gdk::Key::o => self.quick_open(),
            gdk::Key::m => self.ask_pin_file(),
            gdk::Key::f => {
                // focus the pinned files (not Ctrl+Alt+P: fcitx5 uses it to toggle preedit); arrow keys move, Enter opens the file
                if let Some(row) = self.pins_list.row_at_index(0).filter(|r| r.is_selectable()) {
                    self.pins_list.select_row(Some(&row));
                    row.grab_focus();
                }
            }
            gdk::Key::b => {
                if self.tree.has_focus() || self.pins_list.has_focus() || self.pins_list.focus_child().is_some() {
                    self.focus_viewport();
                } else {
                    self.tree.focus();
                }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    /// Open a file from the project tree or quick-open: markdown in read-mode, anything else in
    /// `$EDITOR`, always in the tab bar of the project it belongs to.
    fn open_file(self: &Rc<Self>, root: &Path, file: &Path) {
        self.select_project(root, false);
        let Some(view) = self.views.borrow().get(root).cloned() else { return };
        let is_md = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
        if is_md {
            view.open_document(file);
        } else {
            view.edit_file(file);
        }
    }

    fn open_file_in_window(self: &Rc<Self>, root: &Path, file: &Path) {
        self.select_project(root, false);
        if let Some(view) = self.views.borrow().get(root).cloned() {
            view.open_document_in_window(file);
        }
    }

    fn edit_file(self: &Rc<Self>, root: &Path, file: &Path) {
        self.select_project(root, false);
        if let Some(view) = self.views.borrow().get(root).cloned() {
            view.edit_file(file);
        }
    }

    /// Ask, then move a file or folder to the trash (it can be restored from there).
    fn ask_trash(self: &Rc<Self>, path: &Path) {
        let name = file_name(path);
        let what = if path.is_dir() { "folder and everything in it" } else { "file" };
        let dialog = gtk4::AlertDialog::builder()
            .message(format!("Move \u{201c}{name}\u{201d} to the trash?"))
            .detail(format!("The {what} goes to the trash; you can restore it from there."))
            .buttons(["Cancel", "Move to Trash"])
            .cancel_button(0)
            .default_button(0)
            .build();
        let path = path.to_path_buf();
        let window = self.window.clone();
        let me = Rc::downgrade(self);
        dialog.choose(Some(&self.window), gtk4::gio::Cancellable::NONE, move |answer| {
            if answer == Ok(1) {
                match gtk4::gio::File::for_path(&path).trash(gtk4::gio::Cancellable::NONE) {
                    Ok(()) => {
                        if let Some(me) = me.upgrade() {
                            for view in me.views.borrow().values().chain(me.parked.borrow().values()) {
                                view.forget_path(&path);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("launchdeck: cannot move {} to the trash: {e}", path.display());
                        // nothing was deleted: say so instead of failing silently
                        gtk4::AlertDialog::builder()
                            .message("Could not move it to the trash")
                            .detail(format!("{e}\n\nNothing was deleted."))
                            .build()
                            .show(Some(&window));
                    }
                }
            }
        });
    }

    /// Fuzzy file search in the current project. The index is built off the main thread, so the
    /// window opens at once and fills in when the walk is done.
    fn quick_open(self: &Rc<Self>) {
        let Some(root) = self.ws.borrow().selected().map(|p| p.path.clone()) else { return };
        let me = Rc::downgrade(self);
        let open_root = root.clone();
        let picker = dialogs::Picker::open(&self.window, &format!("Open file in {}", file_name(&root)), "Type to find a file…", move |file| {
            if let Some(me) = me.upgrade() {
                me.open_file(&open_root, &file);
            }
        });
        picker.set_status("Indexing…");
        let walk_root = root.clone();
        glib::spawn_future_local(async move {
            let started = Instant::now();
            let files = gtk4::gio::spawn_blocking(move || launchdeck_core::list_project_files(&walk_root, 200_000)).await.unwrap_or_default();
            let items = files
                .into_iter()
                .map(|rel| {
                    let note = rel.parent().map_or_else(String::new, |p| p.display().to_string());
                    dialogs::PickerItem {
                        label: rel.display().to_string(),
                        note: if note.is_empty() { ".".into() } else { note },
                        enabled: true,
                        payload: root.join(&rel),
                        file_icon: true,
                    }
                })
                .collect::<Vec<_>>();
            if std::env::var_os("LAUNCHDECK_TIMING").is_some() {
                eprintln!("quick-open index: {} files in {} ms", items.len(), started.elapsed().as_millis());
            }
            picker.set_items(items);
        });
    }

    fn ask_add_project(self: &Rc<Self>) {
        let ws = self.ws.borrow();
        let parked = self.parked.borrow();
        let state_of = |path: &Path| {
            if ws.projects().iter().any(|p| p.path == path) {
                CandidateState::Active
            } else if parked.contains_key(path) {
                CandidateState::Unloaded
            } else {
                CandidateState::Available
            }
        };
        let root = dialogs::projects_dir();
        let folders = dialogs::list_folders(&root);
        let notice = launchdeck_core::root_problem(&root).or_else(|| folders.is_empty().then(|| format!("There are no folders in {} yet.", root.display())));
        let mut candidates: Vec<Candidate> = folders
            .into_iter()
            .map(|path| Candidate { state: state_of(&path), path })
            .collect();
        // unloaded projects from elsewhere (added with Browse) are offered too
        for path in parked.keys() {
            if !candidates.iter().any(|c| &c.path == path) {
                candidates.push(Candidate { path: path.clone(), state: CandidateState::Unloaded });
            }
        }
        drop((ws, parked));
        let me = Rc::downgrade(self);
        dialogs::choose_project(&self.window, root, candidates, notice, move |path| {
            if let Some(me) = me.upgrade() {
                me.add_project(&path);
            }
        });
    }

    fn ask_pin_file(self: &Rc<Self>) {
        let root = dialogs::projects_dir();
        let start = self.ws.borrow().selected().map(|p| p.path.clone()).or_else(|| root.is_dir().then_some(root));
        let me = Rc::downgrade(self);
        dialogs::choose_markdown(&self.window, start.as_deref(), move |path| {
            if let Some(me) = me.upgrade() {
                me.pin(&path);
            }
        });
    }

    /// Create a new markdown file where the user chooses, pin it and open it in the editor (an
    /// empty file has nothing to read). Nothing is pinned when the file cannot be created.
    fn ask_new_pin_file(self: &Rc<Self>) {
        let start = self.ws.borrow().selected().map(|p| p.path.clone()).and_then(|p| p.parent().map(Path::to_path_buf)).filter(|p| p.is_dir()).unwrap_or_else(dialogs::projects_dir);
        let me = Rc::downgrade(self);
        dialogs::choose_new_markdown(&self.window, Some(&start), move |path| {
            if let Some(me) = me.upgrade() {
                me.create_and_pin(&path);
            }
        });
    }

    fn create_and_pin(self: &Rc<Self>, path: &Path) {
        match launchdeck_core::create_markdown_file(path) {
            Ok(file) => {
                self.pin(&file);
                match self.selected_view() {
                    Some(view) => view.edit_file(&file),
                    None => eprintln!("launchdeck: pinned {}; add a project to open it", file.display()),
                }
            }
            Err(e) => {
                eprintln!("launchdeck: cannot create {}: {e}", path.display());
                gtk4::AlertDialog::builder().message("Could not create the file").detail(format!("{e}\n\nNothing was pinned.")).build().show(Some(&self.window));
            }
        }
    }

    /// Add (or reload) a project and go into it. A reloaded project returns to the position it
    /// was unloaded from.
    fn add_project(self: &Rc<Self>, path: &Path) {
        let index = self.unload_positions.borrow_mut().remove(path);
        {
            let mut ws = self.ws.borrow_mut();
            match index {
                Some(i) => ws.load_project_at(path, i),
                None => ws.load_project(path),
            };
            ws.select(path);
        }
        self.save();
        self.rebuild();
        self.focus_viewport();
    }

    fn pin(self: &Rc<Self>, path: &Path) {
        if self.ws.borrow_mut().add_pin(path) {
            self.save();
            self.rebuild();
        }
    }

    fn unpin(self: &Rc<Self>, path: &Path) {
        if self.ws.borrow_mut().remove_pin(path) {
            self.save();
            self.rebuild();
        }
    }

    fn move_project_onto(self: &Rc<Self>, dragged: &Path, onto: &Path) {
        if self.ws.borrow_mut().move_project_onto(dragged, onto) {
            self.save();
            self.rebuild();
            self.tree.focus_project(dragged);
        }
    }

    fn move_pin_onto(self: &Rc<Self>, dragged: &Path, onto: &Path) {
        if self.ws.borrow_mut().move_pin_onto(dragged, onto) {
            self.save();
            self.rebuild();
        }
    }

    /// Rearrange a list once (the sort buttons); it can be adjusted by hand afterwards.
    fn sort_list(self: &Rc<Self>, projects: bool, key: SortKey) {
        if projects {
            self.ws.borrow_mut().sort_projects(key);
        } else {
            self.ws.borrow_mut().sort_pins(key);
        }
        self.save();
        self.rebuild();
    }

    /// Alt+Up / Alt+Down: move the focused project or pinned file one step. Returns false when
    /// nothing was focused (the key then goes on).
    fn shift_focused(self: &Rc<Self>, delta: isize) -> bool {
        if let Some(path) = self.tree.focused_project() {
            if self.ws.borrow_mut().shift_project(&path, delta) {
                self.save();
                self.rebuild();
                self.tree.focus_project(&path);
            }
            return true;
        }
        let Some(index) = Self::focused_row(&self.pins_list) else { return false };
        let Some(path) = self.ws.borrow().pins().get(index).map(|p| p.path.clone()) else { return false };
        if self.ws.borrow_mut().shift_pin(&path, delta) {
            self.save();
            self.rebuild();
            let moved = (index as isize + delta) as i32;
            if let Some(row) = self.pins_list.row_at_index(moved) {
                self.pins_list.select_row(Some(&row));
                row.grab_focus();
            }
        }
        true
    }

    /// Ask first: unloading by mistake loses the project's place in the list (its terminals keep running).
    fn ask_unload(self: &Rc<Self>, path: &Path) {
        let dialog = gtk4::AlertDialog::builder()
            .message(format!("Unload \u{201c}{}\u{201d}?", file_name(path)))
            .detail("It leaves the project list. Its terminals keep running and no files are touched; add it again to bring it back.")
            .buttons(["Cancel", "Unload"])
            .cancel_button(0)
            .default_button(0)
            .build();
        let path = path.to_path_buf();
        let me = Rc::downgrade(self);
        dialog.choose(Some(&self.window), gtk4::gio::Cancellable::NONE, move |answer| {
            if let (Ok(1), Some(me)) = (answer, me.upgrade()) {
                me.unload(&path);
            }
        });
    }

    /// Remove a project from the window. Its terminals keep running and no files are touched; a
    /// later reload (same session) brings the same terminals back at the same position.
    fn unload(self: &Rc<Self>, path: &Path) {
        let index = self.ws.borrow_mut().unload_project(path);
        if let Some(i) = index {
            self.unload_positions.borrow_mut().insert(path.to_path_buf(), i);
            self.save();
            self.rebuild();
        }
    }

    /// Index of the focused row of a sidebar list, if the focus is inside it.
    fn focused_row(list: &ListBox) -> Option<usize> {
        let mut i = 0;
        while let Some(row) = list.row_at_index(i) {
            if row.has_focus() || row.focus_child().is_some() {
                return Some(i as usize);
            }
            i += 1;
        }
        None
    }

    /// Select a project and show it; `enter` also moves keyboard focus into its terminal.
    fn select_project(&self, path: &Path, enter: bool) {
        let started = Instant::now();
        if self.ws.borrow_mut().select(path) {
            self.ws.borrow_mut().mark_used(path);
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

    /// Switch the colour theme now: window chrome, every terminal, every open document.
    fn set_theme(self: &Rc<Self>, mode: launchdeck_core::ThemeMode) {
        if self.ws.borrow().theme == mode {
            return;
        }
        self.ws.borrow_mut().theme = mode;
        crate::theme::set_mode(mode);
        crate::theme::apply_to_display();
        for view in self.views.borrow().values().chain(self.parked.borrow().values()) {
            view.restyle();
        }
        self.update_header();
        self.save();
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

fn tree_scroller(sw: &ScrolledWindow) -> ScrolledWindow {
    sw.set_min_content_height(200);
    sw.set_vexpand(true);
    sw.clone()
}

fn scrolled(list: &ListBox, min_height: i32) -> ScrolledWindow {
    let sw = ScrolledWindow::new();
    sw.set_child(Some(list));
    sw.set_min_content_height(min_height);
    sw.set_vexpand(true);
    sw
}

fn section_title(text: &str, buttons: &[&Button]) -> GBox {
    let l = Label::builder().label(text).xalign(0.0).hexpand(true).build();
    let b = GBox::new(Orientation::Horizontal, 0);
    b.append(&l);
    for button in buttons {
        b.append(*button);
    }
    b.add_css_class("sidebar-section");
    b.set_margin_start(12);
    b.set_margin_end(6);
    b.set_margin_top(6);
    b.set_margin_bottom(2);
    b
}

/// The popover under the pin button: pin an existing file or create a new one.
fn pin_menu(button: &Button, app: std::rc::Weak<App>) -> gtk4::Popover {
    let item = |label: &'static str, run: fn(&Rc<App>)| -> (&'static str, Box<dyn Fn()>) {
        let app = app.clone();
        let action: Box<dyn Fn()> = Box::new(move || {
            if let Some(app) = app.upgrade() {
                run(&app);
            }
        });
        (label, action)
    };
    flat_menu(button, vec![item("Pin Existing File\u{2026}  Ctrl+Alt+M", App::ask_pin_file), item("Create New File\u{2026}  Ctrl+Alt+Shift+M", App::ask_new_pin_file)])
}

/// A popover under `button` with one flat menu item per entry (the same look as the tree's menu).
fn flat_menu(button: &Button, items: Vec<(&str, Box<dyn Fn()>)>) -> gtk4::Popover {
    let popover = crate::menu::build(items.into_iter().map(|(label, run)| (label.to_owned(), run)).collect());
    popover.set_parent(button);
    popover
}

fn sort_button(tooltip: &str) -> Button {
    let b = Button::from_icon_name("view-sort-ascending-symbolic");
    b.set_has_frame(false);
    b.set_tooltip_text(Some(tooltip));
    b
}

fn section_button(tooltip: &str) -> Button {
    let b = Button::from_icon_name("list-add-symbolic");
    b.set_has_frame(false);
    b.set_tooltip_text(Some(tooltip));
    b
}

/// A sidebar row: title, a dimmer second line, and a button on the right that removes it. A
/// path that no longer exists is dimmed and says so.
fn item_row(title: &str, subtitle: &str, missing: bool, remove_tip: &str, on_remove: impl Fn() + 'static) -> ListBoxRow {
    let icon_name = title.to_owned();
    let text = GBox::new(Orientation::Vertical, 0);
    let title = if missing { format!("{title}  (not found)") } else { title.to_owned() };
    let t = Label::builder().label(title).xalign(0.0).hexpand(true).ellipsize(gtk4::pango::EllipsizeMode::End).build();
    let s = Label::builder().label(subtitle).xalign(0.0).css_classes(["dim-label", "caption"]).ellipsize(gtk4::pango::EllipsizeMode::Start).build();
    if missing {
        t.add_css_class("dim-label");
    }
    text.append(&t);
    text.append(&s);
    text.set_hexpand(true);
    let remove = Button::from_icon_name("window-close-symbolic");
    remove.set_has_frame(false);
    remove.set_valign(gtk4::Align::Center);
    remove.set_tooltip_text(Some(remove_tip));
    remove.set_focusable(false);
    remove.connect_clicked(move |_| on_remove());
    let b = GBox::new(Orientation::Horizontal, 6);
    b.append(&crate::icons::file_icon(&icon_name));
    b.append(&text);
    b.append(&remove);
    b.set_margin_start(12);
    b.set_margin_end(6);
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
