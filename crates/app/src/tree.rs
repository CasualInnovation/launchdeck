//! The project list as a tree: each active project is a root row that expands lazily to its folder
//! contents. Built on GTK's `TreeListModel` + `ListView`, so rows are virtualised and directories
//! are read asynchronously (a project with tens of thousands of files does not block the window),
//! and `DirectoryList` watches expanded folders, so files appearing or disappearing update the tree
//! without collapsing anything. See docs/tasks/T-10.
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    gdk, gio, glib, Box as GBox, Button, CustomFilter, CustomSorter, DirectoryList, EventControllerKey, FilterListModel, GestureClick,
    Image, Label, ListItem, ListView, Orientation, Popover, SignalListItemFactory, SingleSelection, SortListModel, TreeExpander, TreeListModel,
    TreeListRow,
};
use launchdeck_core::{EntryKind, ProjectIgnore};

/// What the owner of the tree reacts to. All paths are absolute.
pub struct Callbacks {
    /// A project row was selected (arrow keys, click): show that project.
    pub select_project: Box<dyn Fn(PathBuf)>,
    /// Enter or double-click on a project row: go into the project.
    pub enter_project: Box<dyn Fn(PathBuf)>,
    /// Enter or double-click on a file: `(project root, file)`.
    pub open_file: Box<dyn Fn(PathBuf, PathBuf)>,
    /// Edit a file in `$EDITOR`: `(project root, file)`.
    pub edit_file: Box<dyn Fn(PathBuf, PathBuf)>,
    /// Open a markdown file in its own window: `(project root, file)`.
    pub open_in_window: Box<dyn Fn(PathBuf, PathBuf)>,
    pub pin_file: Box<dyn Fn(PathBuf)>,
    /// Create a file or folder: `(folder to create it in, kind)`.
    pub new_entry: Box<dyn Fn(PathBuf, EntryKind)>,
    pub unload_project: Box<dyn Fn(PathBuf)>,
}

pub struct ProjectTree {
    list: ListView,
    selection: SingleSelection,
    tree: TreeListModel,
    roots: gio::ListStore,
    /// The projects currently shown, in order.
    shown: Rc<RefCell<Vec<PathBuf>>>,
    /// Set while selecting from code, so the selection signal is not treated as user input.
    syncing: Cell<bool>,
    callbacks: Callbacks,
}

fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn file_of(info: &gio::FileInfo) -> Option<gio::File> {
    info.attribute_object("standard::file").and_then(|o| o.downcast::<gio::File>().ok())
}

fn path_of_row(row: &TreeListRow) -> Option<PathBuf> {
    row.item().and_downcast::<gio::FileInfo>().and_then(|i| file_of(&i)).and_then(|f| f.path())
}

fn root_of_row(row: &TreeListRow) -> Option<PathBuf> {
    let mut row = row.clone();
    while let Some(parent) = row.parent() {
        row = parent;
    }
    path_of_row(&row)
}

fn root_info(path: &Path) -> gio::FileInfo {
    let info = gio::FileInfo::new();
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    info.set_name(&name);
    info.set_display_name(&name);
    info.set_file_type(gio::FileType::Directory);
    info.set_attribute_object("standard::file", &gio::File::for_path(path));
    info
}

impl ProjectTree {
    pub fn new(callbacks: Callbacks) -> Rc<Self> {
        let roots = gio::ListStore::new::<gio::FileInfo>();
        // ignore rules per project root, read once per project
        let ignores: Rc<RefCell<HashMap<PathBuf, Rc<ProjectIgnore>>>> = Rc::default();
        let shown: Rc<RefCell<Vec<PathBuf>>> = Rc::default();

        let (ig, sh) = (ignores, shown.clone());
        let tree = TreeListModel::new(roots.clone(), false, false, move |item| {
            let info = item.downcast_ref::<gio::FileInfo>()?;
            if info.file_type() != gio::FileType::Directory {
                return None;
            }
            let dir = file_of(info)?;
            let dir_path = dir.path()?;
            // the project this folder belongs to: the longest root that contains it
            let root = sh.borrow().iter().filter(|r| dir_path.starts_with(r)).max_by_key(|r| r.as_os_str().len()).cloned()?;
            let ignore = ig.borrow_mut().entry(root.clone()).or_insert_with(|| Rc::new(ProjectIgnore::new(&root))).clone();

            let list = DirectoryList::new(Some("standard::name,standard::display-name,standard::type,standard::content-type"), Some(&dir));
            list.set_monitored(true);
            let filter = CustomFilter::new(move |obj| {
                let Some(info) = obj.downcast_ref::<gio::FileInfo>() else { return true };
                let Some(path) = file_of(info).and_then(|f| f.path()) else { return true };
                !ignore.is_hidden(&path, info.file_type() == gio::FileType::Directory)
            });
            let filtered = FilterListModel::new(Some(list), Some(filter));
            let sorter = CustomSorter::new(|a, b| {
                let (Some(a), Some(b)) = (a.downcast_ref::<gio::FileInfo>(), b.downcast_ref::<gio::FileInfo>()) else { return Ordering::Equal.into() };
                let dir = |i: &gio::FileInfo| i.file_type() == gio::FileType::Directory;
                // folders first, then by name ignoring case
                dir(b).cmp(&dir(a)).then_with(|| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase())).into()
            });
            Some(SortListModel::new(Some(filtered), Some(sorter)).upcast::<gio::ListModel>())
        });
        let selection = SingleSelection::new(Some(tree.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        let list = ListView::new(Some(selection.clone()), None::<SignalListItemFactory>);
        list.add_css_class("navigation-sidebar");
        list.set_single_click_activate(false);

        let me = Rc::new(ProjectTree {
            list,
            selection,
            tree,
            roots,
            shown,
            syncing: Cell::new(false),
            callbacks,
        });
        me.install_factory();
        me.install_signals();
        me
    }

    pub fn widget(&self) -> &ListView {
        &self.list
    }

    /// True when the keyboard focus is inside the tree.
    pub fn has_focus(&self) -> bool {
        self.list.has_focus() || self.list.focus_child().is_some()
    }

    pub fn focus(&self) {
        self.list.grab_focus();
    }

    /// The selected project row's path, if the tree has focus and a project row is selected.
    pub fn focused_project(&self) -> Option<PathBuf> {
        if !self.has_focus() {
            return None;
        }
        let row = self.selection.selected_item().and_downcast::<TreeListRow>()?;
        (row.depth() == 0).then(|| path_of_row(&row)).flatten()
    }

    /// Replace the project rows. Does nothing when the list is unchanged; otherwise the rows are
    /// rebuilt and the projects that were expanded are expanded again.
    pub fn set_projects(&self, projects: &[PathBuf]) {
        if *self.shown.borrow() == projects {
            return;
        }
        let expanded: Vec<PathBuf> = self
            .rows()
            .filter(|(_, r)| r.depth() == 0 && r.is_expanded())
            .filter_map(|(_, r)| path_of_row(&r))
            .collect();
        self.syncing.set(true);
        *self.shown.borrow_mut() = projects.to_vec();
        let infos: Vec<gio::FileInfo> = projects.iter().map(|p| root_info(p)).collect();
        self.roots.splice(0, self.roots.n_items(), &infos);
        for (_, row) in self.rows() {
            if row.depth() == 0 && path_of_row(&row).is_some_and(|p| expanded.contains(&p)) {
                row.set_expanded(true);
            }
        }
        self.syncing.set(false);
    }

    /// Select a project's row (without reporting it as user input). If the selection is already
    /// inside that project (the row itself or one of its files), it is left where it is, so
    /// opening a file does not move the selection away from it.
    pub fn select_project(&self, path: &Path) {
        let inside = self.selection.selected_item().and_downcast::<TreeListRow>().and_then(|r| root_of_row(&r));
        if inside.as_deref() == Some(path) {
            return;
        }
        let Some(pos) = self.rows().find(|(_, r)| r.depth() == 0 && path_of_row(r).as_deref() == Some(path)).map(|(i, _)| i) else {
            return;
        };
        self.syncing.set(true);
        self.selection.set_selected(pos);
        self.syncing.set(false);
    }

    /// Visible rows with their positions.
    fn rows(&self) -> impl Iterator<Item = (u32, TreeListRow)> + '_ {
        (0..self.tree.n_items()).filter_map(|i| self.tree.item(i).and_downcast::<TreeListRow>().map(|r| (i, r)))
    }

    fn install_factory(self: &Rc<Self>) {
        let factory = SignalListItemFactory::new();
        factory.connect_setup(|_, obj| {
            let item = obj.downcast_ref::<ListItem>().expect("list item");
            let expander = TreeExpander::new();
            let icon = Image::new();
            icon.set_valign(gtk4::Align::Center);
            let title = Label::builder().xalign(0.0).hexpand(true).valign(gtk4::Align::Center).ellipsize(gtk4::pango::EllipsizeMode::End).build();
            let note = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).ellipsize(gtk4::pango::EllipsizeMode::Start).build();
            let text = GBox::new(Orientation::Vertical, 0);
            text.append(&title);
            text.append(&note);
            let content = GBox::new(Orientation::Horizontal, 6);
            content.append(&icon);
            content.append(&text);
            expander.set_child(Some(&content));
            expander.set_hexpand(true);
            let unload = Button::from_icon_name("window-close-symbolic");
            unload.set_has_frame(false);
            unload.set_focusable(false);
            unload.set_valign(gtk4::Align::Center);
            unload.set_tooltip_text(Some("Unload (keeps its terminals running)"));
            let row = GBox::new(Orientation::Horizontal, 2);
            row.append(&expander);
            row.append(&unload);
            item.set_child(Some(&row));
        });
        factory.connect_bind(|_, obj| {
            let item = obj.downcast_ref::<ListItem>().expect("list item");
            let Some(tree_row) = item.item().and_downcast::<TreeListRow>() else { return };
            let Some(info) = tree_row.item().and_downcast::<gio::FileInfo>() else { return };
            let Some(row) = item.child().and_downcast::<GBox>() else { return };
            let expander = row.first_child().and_downcast::<TreeExpander>().expect("expander");
            let unload = row.last_child().and_downcast::<Button>().expect("button");
            let content = expander.child().and_downcast::<GBox>().expect("content");
            let icon = content.first_child().and_downcast::<Image>().expect("icon");
            let text = content.last_child().and_downcast::<GBox>().expect("text");
            let title = text.first_child().and_downcast::<Label>().expect("title");
            let note = text.last_child().and_downcast::<Label>().expect("note");

            expander.set_list_row(Some(&tree_row));
            let path = file_of(&info).and_then(|f| f.path()).unwrap_or_default();
            let is_dir = info.file_type() == gio::FileType::Directory;
            let is_root = tree_row.depth() == 0;
            unload.set_visible(is_root);
            note.set_visible(is_root);
            for l in [&title, &note] {
                l.remove_css_class("dim-label");
            }
            if is_root {
                let missing = !path.is_dir();
                title.set_text(&if missing { format!("{}  (not found)", info.display_name()) } else { info.display_name().to_string() });
                if missing {
                    title.add_css_class("dim-label");
                }
                note.set_text(&parent_display(&path));
                icon.set_visible(false);
            } else {
                title.set_text(&info.display_name());
                icon.set_visible(true);
                icon.set_icon_name(Some(if is_dir { "folder-symbolic" } else { "text-x-generic-symbolic" }));
            }
            if !is_root && !is_dir && is_markdown(&path) {
                icon.set_icon_name(Some("text-x-generic-symbolic"));
            }
        });
        self.list.set_factory(Some(&factory));
    }

    fn install_signals(self: &Rc<Self>) {
        // selection of a project row (arrow keys, click)
        let me = Rc::downgrade(self);
        self.selection.connect_selected_notify(move |sel| {
            let Some(me) = me.upgrade() else { return };
            if me.syncing.get() {
                return;
            }
            let Some(row) = sel.selected_item().and_downcast::<TreeListRow>() else { return };
            if row.depth() == 0 {
                if let Some(path) = path_of_row(&row) {
                    (me.callbacks.select_project)(path);
                }
            }
        });

        // Enter or double-click
        let me = Rc::downgrade(self);
        self.list.connect_activate(move |_, pos| {
            let Some(me) = me.upgrade() else { return };
            let Some(row) = me.tree.item(pos).and_downcast::<TreeListRow>() else { return };
            let Some(path) = path_of_row(&row) else { return };
            if row.depth() == 0 {
                (me.callbacks.enter_project)(path);
            } else if row.is_expandable() {
                row.set_expanded(!row.is_expanded());
            } else if let Some(root) = root_of_row(&row) {
                (me.callbacks.open_file)(root, path);
            }
        });

        // Left/Right collapse and expand, Delete unloads a project, `p` pins a markdown file
        let keys = EventControllerKey::new();
        let me = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(me) = me.upgrade() else { return glib::Propagation::Proceed };
            if !(state - gdk::ModifierType::SHIFT_MASK).is_empty() {
                return glib::Propagation::Proceed;
            }
            let Some(row) = me.selection.selected_item().and_downcast::<TreeListRow>() else { return glib::Propagation::Proceed };
            match key {
                gdk::Key::Right if row.is_expandable() => row.set_expanded(true),
                gdk::Key::Left if row.is_expanded() => row.set_expanded(false),
                gdk::Key::Left => {
                    if let Some(parent) = row.parent() {
                        let pos = parent.position();
                        me.selection.set_selected(pos);
                    }
                }
                gdk::Key::n | gdk::Key::N => {
                    let kind = if key == gdk::Key::N { EntryKind::Folder } else { EntryKind::File };
                    if let Some(dir) = folder_for_new(&row) {
                        (me.callbacks.new_entry)(dir, kind);
                    }
                }
                gdk::Key::p => {
                    if let Some(path) = path_of_row(&row).filter(|p| is_markdown(p)) {
                        (me.callbacks.pin_file)(path);
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.list.add_controller(keys);

        // right-click: a small menu for the row under the pointer
        let click = GestureClick::new();
        click.set_button(3);
        let me = Rc::downgrade(self);
        click.connect_pressed(move |gesture, _, x, y| {
            let Some(me) = me.upgrade() else { return };
            let Some(widget) = gesture.widget() else { return };
            let Some(row) = me.row_at(&widget, x, y) else { return };
            me.show_menu(&widget, &row, x, y);
        });
        self.list.add_controller(click);
    }

    /// The tree row under a point of the list (walks up from the picked widget to its row).
    fn row_at(&self, list: &gtk4::Widget, x: f64, y: f64) -> Option<TreeListRow> {
        let mut w = list.pick(x, y, gtk4::PickFlags::DEFAULT)?;
        let target = loop {
            if let Some(expander) = w.downcast_ref::<TreeExpander>() {
                break expander.list_row();
            }
            if let Some(expander) = w.first_child().and_downcast::<TreeExpander>() {
                break expander.list_row();
            }
            w = w.parent()?;
        };
        target
    }

    fn show_menu(self: &Rc<Self>, widget: &gtk4::Widget, row: &TreeListRow, x: f64, y: f64) {
        let Some(path) = path_of_row(row) else { return };
        let root = root_of_row(row).unwrap_or_default();
        let is_root = row.depth() == 0;
        let is_file = !row.is_expandable() && !is_root;
        self.selection.set_selected(row.position());

        let menu = GBox::new(Orientation::Vertical, 0);
        let popover = Popover::new();
        popover.set_parent(widget);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.set_has_arrow(false);
        let add = |label: &str, action: Box<dyn Fn()>| {
            let b = Button::with_label(label);
            b.set_has_frame(false);
            b.set_halign(gtk4::Align::Start);
            let p = popover.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                action();
            });
            menu.append(&b);
        };
        let me = Rc::downgrade(self);
        if is_root {
            let (p, m) = (path.clone(), me.clone());
            add("Unload", Box::new(move || if let Some(me) = m.upgrade() { (me.callbacks.unload_project)(p.clone()) }));
        }
        if is_file {
            let (p, r, m) = (path.clone(), root.clone(), me.clone());
            add("Open", Box::new(move || if let Some(me) = m.upgrade() { (me.callbacks.open_file)(r.clone(), p.clone()) }));
            let (p, r, m) = (path.clone(), root.clone(), me.clone());
            add("Edit in $EDITOR", Box::new(move || if let Some(me) = m.upgrade() { (me.callbacks.edit_file)(r.clone(), p.clone()) }));
            if is_markdown(&path) {
                let (p, r, m) = (path.clone(), root.clone(), me.clone());
                add("Open in window", Box::new(move || if let Some(me) = m.upgrade() { (me.callbacks.open_in_window)(r.clone(), p.clone()) }));
                let (p, m) = (path.clone(), me.clone());
                add("Pin", Box::new(move || if let Some(me) = m.upgrade() { (me.callbacks.pin_file)(p.clone()) }));
            }
        }
        if let Some(dir) = folder_for_new(row) {
            for (label, kind) in [("New file…", EntryKind::File), ("New folder…", EntryKind::Folder)] {
                let (d, m) = (dir.clone(), me.clone());
                add(label, Box::new(move || if let Some(me) = m.upgrade() { (me.callbacks.new_entry)(d.clone(), kind) }));
            }
        }
        if menu.first_child().is_none() {
            return;
        }
        popover.set_child(Some(&menu));
        popover.connect_closed(|p| p.unparent());
        popover.popup();
    }
}

/// Where "new file / folder" on this row creates things: the folder itself, or a file's folder.
fn folder_for_new(row: &TreeListRow) -> Option<PathBuf> {
    let path = path_of_row(row)?;
    if row.is_expandable() || row.depth() == 0 {
        path.is_dir().then_some(path)
    } else {
        path.parent().map(Path::to_path_buf)
    }
}

/// Parent directory for display, with the home directory shortened to `~`.
pub fn parent_display(path: &Path) -> String {
    let parent = path.parent().unwrap_or(path);
    match std::env::var_os("HOME").map(PathBuf::from).and_then(|h| parent.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        Some(rel) if rel.as_os_str().is_empty() => "~".into(),
        Some(rel) => format!("~/{}", rel.display()),
        None => parent.display().to_string(),
    }
}
