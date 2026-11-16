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
    gdk, gio, glib, Box as GBox, Button, CustomFilter, CustomSorter, DirectoryList, DragSource, DropTarget, Entry, EventControllerFocus, EventControllerKey,
    FilterListModel, FlattenListModel, GestureClick, Image, Label, ListItem, ListView, Orientation, Popover, SignalListItemFactory,
    SingleSelection, SortListModel, TreeExpander, TreeListModel, TreeListRow,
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
    /// A file or folder was created from the tree: `(project root, new path, kind)`.
    pub created: Box<dyn Fn(PathBuf, PathBuf, EntryKind)>,
    /// Move a file or folder to the trash (the owner asks first): `(path)`.
    pub delete_entry: Box<dyn Fn(PathBuf)>,
    pub unload_project: Box<dyn Fn(PathBuf)>,
    /// A project row was dragged onto another project: `(dragged, onto)`.
    pub move_project: Box<dyn Fn(PathBuf, PathBuf)>,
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
    /// Per expanded folder, the list holding its "new file / folder" name row while one is being typed.
    pending: Rc<RefCell<HashMap<PathBuf, gio::ListStore>>>,
    /// True while a name is being typed in the tree: tree shortcuts must not act on the keys.
    editing: Cell<bool>,
    callbacks: Callbacks,
}

/// Prefix of the text a dragged project row carries, so other text dropped on the tree is ignored.
const DRAG_PREFIX: &str = "launchdeck-project:";
const PENDING: &str = "launchdeck::pending";
const PENDING_DIR: &str = "launchdeck::dir";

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

        let pending: Rc<RefCell<HashMap<PathBuf, gio::ListStore>>> = Rc::default();
        let (ig, sh, pend) = (ignores, shown.clone(), pending.clone());
        let tree = TreeListModel::new(roots.clone(), false, false, move |item| {
            let info = item.downcast_ref::<gio::FileInfo>()?;
            if info.file_type() != gio::FileType::Directory || info.attribute_string(PENDING).is_some() {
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
            let sorted = SortListModel::new(Some(filtered), Some(sorter));
            // the name row being typed (if any) comes first, then the folder's entries
            let store = gio::ListStore::new::<gio::FileInfo>();
            pend.borrow_mut().insert(dir_path, store.clone());
            let parts = gio::ListStore::new::<gio::ListModel>();
            parts.append(&store);
            parts.append(&sorted);
            Some(FlattenListModel::new(Some(parts)).upcast::<gio::ListModel>())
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
            pending,
            editing: Cell::new(false),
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
        if !self.has_focus() || self.editing.get() {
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

    /// Select a project's row and put keyboard focus on the tree, also when the selection was
    /// already inside that project (after the projects were reordered).
    pub fn focus_project(&self, path: &Path) {
        if let Some(pos) = self.rows().find(|(_, r)| r.depth() == 0 && path_of_row(r).as_deref() == Some(path)).map(|(i, _)| i) {
            self.syncing.set(true);
            self.selection.set_selected(pos);
            self.syncing.set(false);
            self.list.grab_focus();
        }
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
        let tree = Rc::downgrade(self);
        factory.connect_setup(move |_, obj| {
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
            let entry = Entry::builder().hexpand(true).visible(false).valign(gtk4::Align::Center).build();
            content.set_valign(gtk4::Align::Center);
            text.set_valign(gtk4::Align::Center);
            let glyph = crate::icons::glyph_label();
            content.append(&icon);
            content.append(&glyph);
            content.append(&text);
            content.append(&entry);
            expander.set_child(Some(&content));
            expander.set_hexpand(true);
            let row = GBox::new(Orientation::Horizontal, 2);
            row.append(&expander);
            item.set_child(Some(&row));

            // Drag a project row onto another project to reorder. The bind step puts "root:<path>"
            // (project row) or "in:<path>" (a file or folder inside that project) in the widget name.
            let drag = DragSource::new();
            drag.set_actions(gdk::DragAction::MOVE);
            drag.connect_prepare(|source, _, _| {
                let name = source.widget()?.widget_name();
                let path = name.strip_prefix("root:")?;
                Some(gdk::ContentProvider::for_value(&format!("{DRAG_PREFIX}{path}").to_value()))
            });
            drag.connect_drag_begin(|source, _| {
                if let Some(widget) = source.widget() {
                    source.set_icon(Some(&gtk4::WidgetPaintable::new(Some(&widget))), 0, 0);
                }
            });
            row.add_controller(drag);
            let drop = DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
            let weak_tree = tree.clone();
            drop.connect_drop(move |target, value, _, _| {
                let Some(tree) = weak_tree.upgrade() else { return false };
                let dragged = value.get::<String>().ok().and_then(|s| s.strip_prefix(DRAG_PREFIX).map(PathBuf::from));
                let name = target.widget().map(|w| w.widget_name().to_string()).unwrap_or_default();
                let onto = name.strip_prefix("root:").or_else(|| name.strip_prefix("in:")).map(PathBuf::from);
                match (dragged, onto) {
                    (Some(dragged), Some(onto)) => {
                        (tree.callbacks.move_project)(dragged, onto);
                        true
                    }
                    _ => false,
                }
            });
            row.add_controller(drop);

            // the name box of a new file / folder: Enter creates, Escape or leaving cancels
            let (weak_item, weak_tree) = (item.downgrade(), tree.clone());
            entry.connect_activate(move |e| {
                if let (Some(item), Some(tree)) = (weak_item.upgrade(), weak_tree.upgrade()) {
                    tree.commit_pending(&item, e);
                }
            });
            entry.connect_changed(|e| {
                e.remove_css_class("error");
                e.set_tooltip_text(None);
            });
            let keys = EventControllerKey::new();
            let (weak_item, weak_tree) = (item.downgrade(), tree.clone());
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    if let (Some(item), Some(tree)) = (weak_item.upgrade(), weak_tree.upgrade()) {
                        tree.cancel_pending(&item);
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            entry.add_controller(keys);
            let focus = EventControllerFocus::new();
            let (weak_item, weak_tree) = (item.downgrade(), tree.clone());
            focus.connect_leave(move |c| {
                if let (Some(item), Some(tree), Some(entry)) = (weak_item.upgrade(), weak_tree.upgrade(), c.widget().and_downcast::<Entry>()) {
                    glib::idle_add_local_once(move || tree.cancel_pending_if_unfocused(&item, &entry));
                }
            });
            entry.add_controller(focus);
        });
        factory.connect_bind(|_, obj| {
            let item = obj.downcast_ref::<ListItem>().expect("list item");
            let Some(tree_row) = item.item().and_downcast::<TreeListRow>() else { return };
            let Some(info) = tree_row.item().and_downcast::<gio::FileInfo>() else { return };
            let Some(row) = item.child().and_downcast::<GBox>() else { return };
            row.set_widget_name("");
            let expander = row.first_child().and_downcast::<TreeExpander>().expect("expander");
            let content = expander.child().and_downcast::<GBox>().expect("content");
            let icon = content.first_child().and_downcast::<Image>().expect("icon");
            let glyph = icon.next_sibling().and_downcast::<Label>().expect("glyph");
            let text = glyph.next_sibling().and_downcast::<GBox>().expect("text");
            let title = text.first_child().and_downcast::<Label>().expect("title");
            let note = text.last_child().and_downcast::<Label>().expect("note");
            let entry = content.last_child().and_downcast::<Entry>().expect("entry");

            expander.set_list_row(Some(&tree_row));
            let pending = info.attribute_string(PENDING);
            text.set_visible(pending.is_none());
            entry.set_visible(pending.is_some());
            if let Some(kind) = pending {
                glyph.set_visible(false);
                icon.set_visible(true);
                icon.set_icon_name(Some(if kind == "folder" { "folder-symbolic" } else { "text-x-generic-symbolic" }));
                entry.set_text("");
                entry.set_placeholder_text(Some(if kind == "folder" { "Folder name" } else { "File name" }));
                entry.remove_css_class("error");
                glib::idle_add_local_once(move || {
                    entry.grab_focus();
                });
                return;
            }
            let path = file_of(&info).and_then(|f| f.path()).unwrap_or_default();
            let is_dir = info.file_type() == gio::FileType::Directory;
            let is_root = tree_row.depth() == 0;
            if let Some(root) = root_of_row(&tree_row) {
                row.set_widget_name(&format!("{}:{}", if is_root { "root" } else { "in" }, root.display()));
            }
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
                glyph.set_visible(false);
            } else {
                title.set_text(&info.display_name());
                icon.set_icon_name(Some(if is_dir { "folder-symbolic" } else { "text-x-generic-symbolic" }));
                // files get a glyph for their kind; folders (and files when no Nerd Font is installed) the plain icon
                let glyph_shown = !is_dir && crate::icons::apply(&glyph, &info.display_name());
                if !glyph_shown {
                    glyph.set_visible(false);
                }
                icon.set_visible(!glyph_shown);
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
            if me.editing.get() || !(state - gdk::ModifierType::SHIFT_MASK).is_empty() {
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
                // Delete on a file or folder moves it to the trash (after asking); on a project it unloads
                // (handled by the window's key handler before this one)
                gdk::Key::Delete if row.depth() > 0 => {
                    if let Some(path) = path_of_row(&row) {
                        (me.callbacks.delete_entry)(path);
                    }
                }
                gdk::Key::n | gdk::Key::N => {
                    let kind = if key == gdk::Key::N { EntryKind::Folder } else { EntryKind::File };
                    if let Some(dir) = folder_for_new(&row) {
                        me.begin_new(&dir, kind);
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

    /// Start typing the name of a new file or folder inside `dir`, in a row of its own at the top of
    /// that folder (like a code editor's explorer).
    pub fn begin_new(&self, dir: &Path, kind: EntryKind) {
        if self.editing.get() {
            return;
        }
        let Some((_, row)) = self.rows().find(|(_, r)| path_of_row(r).as_deref() == Some(dir) && (r.depth() == 0 || r.is_expandable())) else { return };
        row.set_expanded(true); // creates the folder's model (and its slot for the name row)
        let Some(store) = self.pending.borrow().get(dir).cloned() else { return };
        let info = gio::FileInfo::new();
        info.set_display_name("");
        info.set_file_type(if kind == EntryKind::Folder { gio::FileType::Directory } else { gio::FileType::Regular });
        info.set_attribute_string(PENDING, if kind == EntryKind::Folder { "folder" } else { "file" });
        info.set_attribute_string(PENDING_DIR, &dir.to_string_lossy());
        info.set_attribute_object("standard::file", &gio::File::for_path(dir.join(".launchdeck-new")));
        self.editing.set(true);
        store.remove_all();
        store.append(&info);
        // the new row is the first child of the folder
        self.syncing.set(true);
        self.selection.set_selected(row.position() + 1);
        self.syncing.set(false);
        self.list.scroll_to(row.position() + 1, gtk4::ListScrollFlags::NONE, None);
    }

    /// The folder and kind of the name row shown in a list item, if it is one.
    fn pending_of(item: &ListItem) -> Option<(PathBuf, EntryKind)> {
        let info = item.item().and_downcast::<TreeListRow>()?.item().and_downcast::<gio::FileInfo>()?;
        let kind = if info.attribute_string(PENDING)? == "folder" { EntryKind::Folder } else { EntryKind::File };
        Some((PathBuf::from(info.attribute_string(PENDING_DIR)?.as_str()), kind))
    }

    fn end_pending(&self, dir: &Path) {
        if let Some(store) = self.pending.borrow().get(dir) {
            store.remove_all();
        }
        self.editing.set(false);
        self.list.grab_focus();
    }

    fn commit_pending(&self, item: &ListItem, entry: &Entry) {
        let Some((dir, kind)) = Self::pending_of(item) else { return };
        let name = entry.text().to_string();
        match launchdeck_core::create_entry(&dir, &name, kind) {
            Ok(path) => {
                self.end_pending(&dir);
                if let Some(root) = self.shown.borrow().iter().filter(|r| dir.starts_with(r)).max_by_key(|r| r.as_os_str().len()).cloned() {
                    (self.callbacks.created)(root, path, kind);
                }
            }
            Err(launchdeck_core::CreateError::Empty) => self.end_pending(&dir),
            Err(e) => {
                entry.add_css_class("error");
                entry.set_tooltip_text(Some(&e.to_string()));
            }
        }
    }

    fn cancel_pending(&self, item: &ListItem) {
        if let Some((dir, _)) = Self::pending_of(item) {
            self.end_pending(&dir);
        }
    }

    /// Focus left the name box. While the folder is still loading, the list rebinds rows and the
    /// box loses focus for a moment: then it takes the focus back. Focus that went to another
    /// control (another row, the terminal) cancels the new entry.
    fn cancel_pending_if_unfocused(&self, item: &ListItem, entry: &Entry) {
        let Some((dir, _)) = Self::pending_of(item) else { return };
        if entry.has_focus() || entry.root().and_downcast::<gtk4::Window>().is_some_and(|w| !w.is_active()) {
            return;
        }
        let elsewhere = entry.root().and_then(|r| r.focus()).is_some_and(|f| f != *self.list.upcast_ref::<gtk4::Widget>() && !f.is_ancestor(&self.list));
        let on_other_row = entry.root().and_then(|r| r.focus()).is_some_and(|f| f.is_ancestor(&self.list) && !f.is_ancestor(entry));
        if elsewhere || on_other_row {
            self.end_pending(&dir);
        } else {
            entry.grab_focus();
        }
    }

    fn show_menu(self: &Rc<Self>, widget: &gtk4::Widget, row: &TreeListRow, x: f64, y: f64) {
        if self.editing.get() {
            return;
        }
        let Some(path) = path_of_row(row) else { return };
        let root = root_of_row(row).unwrap_or_default();
        let is_root = row.depth() == 0;
        let is_file = !row.is_expandable() && !is_root;
        self.selection.set_selected(row.position());

        // Menu items in sections, drawn as flat buttons in a popover. (GTK's PopoverMenu puts its items in
        // a scroll window that cut off the last item in this setup.)
        type Item = (&'static str, Box<dyn Fn(&ProjectTree)>);
        let mut open: Vec<Item> = Vec::new();
        let mut make: Vec<Item> = Vec::new();
        let mut danger: Vec<Item> = Vec::new();
        if is_root {
            let p = path.clone();
            open.push(("Unload", Box::new(move |t| (t.callbacks.unload_project)(p.clone()))));
        }
        if is_file {
            let (p, r) = (path.clone(), root.clone());
            open.push(("Open", Box::new(move |t| (t.callbacks.open_file)(r.clone(), p.clone()))));
            let (p, r) = (path.clone(), root.clone());
            open.push(("Edit in Editor", Box::new(move |t| (t.callbacks.edit_file)(r.clone(), p.clone()))));
            if is_markdown(&path) {
                let (p, r) = (path.clone(), root.clone());
                open.push(("Open in Window", Box::new(move |t| (t.callbacks.open_in_window)(r.clone(), p.clone()))));
                let p = path.clone();
                open.push(("Pin", Box::new(move |t| (t.callbacks.pin_file)(p.clone()))));
            }
        }
        if let Some(dir) = folder_for_new(row) {
            let d = dir.clone();
            make.push(("New File\u{2026}", Box::new(move |t| t.begin_new(&d, EntryKind::File))));
            make.push(("New Folder\u{2026}", Box::new(move |t| t.begin_new(&dir, EntryKind::Folder))));
        }
        if !is_root {
            let p = path.clone();
            danger.push(("Move to Trash", Box::new(move |t| (t.callbacks.delete_entry)(p.clone()))));
        }

        let popover = Popover::new();
        popover.add_css_class("menu");
        let menu = GBox::new(Orientation::Vertical, 0);
        let me = Rc::downgrade(self);
        for section in [open, make, danger].into_iter().filter(|s| !s.is_empty()) {
            if menu.first_child().is_some() {
                menu.append(&gtk4::Separator::new(Orientation::Horizontal));
            }
            for (label, run) in section {
                let b = Button::with_label(label);
                b.set_has_frame(false);
                b.add_css_class("menu-item");
                if let Some(l) = b.child().and_downcast::<Label>() {
                    l.set_xalign(0.0);
                }
                let (p, me) = (popover.clone(), me.clone());
                b.connect_clicked(move |_| {
                    p.popdown();
                    if let Some(me) = me.upgrade() {
                        run(&me);
                    }
                });
                menu.append(&b);
            }
        }
        if menu.first_child().is_none() {
            return;
        }
        popover.set_child(Some(&menu));
        popover.set_parent(widget);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.set_has_arrow(false);
        popover.set_halign(gtk4::Align::Start);
        popover.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });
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
