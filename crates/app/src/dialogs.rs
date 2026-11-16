//! Choosers: the fuzzy project list (folders under `~/Projects`) with a Browse button, and the
//! file chooser for pinning markdown.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, gio, Box as GBox, Button, Entry, EventControllerKey, FileDialog, FileFilter, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow, SearchEntry, Window};

/// Where project folders are offered from (the setting, see `settings::projects_root`).
pub fn projects_dir() -> PathBuf {
    crate::settings::projects_root()
}

/// A folder offered in the chooser and what the app already knows about it.
pub struct Candidate {
    pub path: PathBuf,
    pub state: CandidateState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CandidateState {
    Available,
    /// Already in the active list.
    Active,
    /// Unloaded earlier in this session; its terminals are still running and come back with it.
    Unloaded,
}

/// Immediate subfolders of `dir` (not hidden), sorted by name.
pub fn list_folders(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) || e.path().is_dir())
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// One row of a `Picker`.
pub struct PickerItem {
    /// Text that is matched against the query and shown as the row title.
    pub label: String,
    /// Second line (a path, or why the row cannot be picked).
    pub note: String,
    /// Rows that are not enabled are shown dimmed and cannot be picked.
    pub enabled: bool,
    pub payload: PathBuf,
    /// Show a file-type icon (from the label's file name) in front of the row.
    pub file_icon: bool,
}

/// A modal list with a search box: typing filters with `fuzzy_rank`, Up/Down move the selection,
/// Enter picks the selected row, Escape closes. Items can arrive after the window is shown (for
/// example while a project is being indexed).
pub struct Picker {
    win: Window,
    entry: SearchEntry,
    list: ListBox,
    status: Label,
    items: RefCell<Vec<PickerItem>>,
    shown: RefCell<Vec<usize>>,
    on_pick: Rc<dyn Fn(PathBuf)>,
    /// The window's handlers only hold weak references to the picker, so the picker keeps itself
    /// alive until its window is closed (cleared in the close handler, which breaks the cycle).
    keepalive: RefCell<Option<Rc<Picker>>>,
}

/// Most rows put in the list at once: ranking is cheap, widgets are not.
const MAX_ROWS: usize = 300;

impl Picker {
    pub fn open(parent: &impl IsA<Window>, title: &str, placeholder: &str, on_pick: impl Fn(PathBuf) + 'static) -> Rc<Self> {
        let win = Window::builder().transient_for(parent).modal(true).title(title).default_width(560).default_height(480).build();
        let entry = SearchEntry::builder().placeholder_text(placeholder).hexpand(true).build();
        let list = ListBox::new();
        list.set_selection_mode(gtk4::SelectionMode::Single);
        list.add_css_class("picker");
        let status = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).margin_start(12).margin_bottom(6).build();
        let scroller = ScrolledWindow::builder().child(&list).vexpand(true).build();
        let top = GBox::new(Orientation::Horizontal, 8);
        top.append(&entry);
        top.set_margin_start(10);
        top.set_margin_end(10);
        top.set_margin_top(10);
        let root = GBox::new(Orientation::Vertical, 8);
        root.append(&top);
        root.append(&scroller);
        root.append(&status);
        win.set_child(Some(&root));

        let me = Rc::new(Picker { win, entry, list, status, items: RefCell::new(Vec::new()), shown: RefCell::new(Vec::new()), on_pick: Rc::new(on_pick), keepalive: RefCell::new(None) });
        *me.keepalive.borrow_mut() = Some(me.clone());
        let weak = Rc::downgrade(&me);
        me.win.connect_close_request({
            let weak = weak.clone();
            move |_| {
                if let Some(me) = weak.upgrade() {
                    me.keepalive.borrow_mut().take();
                }
                gtk4::glib::Propagation::Proceed
            }
        });
        me.entry.connect_search_changed({
            let weak = weak.clone();
            move |_| {
                if let Some(me) = weak.upgrade() {
                    me.refill();
                }
            }
        });
        me.entry.connect_activate({
            let weak = weak.clone();
            move |_| {
                if let Some(me) = weak.upgrade() {
                    let row = me.list.selected_row().map_or(0, |r| r.index() as usize);
                    me.pick(row);
                }
            }
        });
        me.list.connect_row_activated({
            let weak = weak.clone();
            move |_, row| {
                if let Some(me) = weak.upgrade() {
                    me.pick(row.index() as usize);
                }
            }
        });
        let win = me.win.clone();
        me.entry.connect_stop_search(move |_| win.close());
        // Up/Down move the selection while the search box keeps the focus
        let keys = EventControllerKey::new();
        let list = me.list.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            let delta = match key {
                gdk::Key::Down => 1,
                gdk::Key::Up => -1,
                _ => return gtk4::glib::Propagation::Proceed,
            };
            let cur = list.selected_row().map_or(-1, |r| r.index());
            if let Some(row) = list.row_at_index((cur + delta).max(0)) {
                list.select_row(Some(&row));
            }
            gtk4::glib::Propagation::Stop
        });
        me.entry.add_controller(keys);
        me.win.present();
        me.entry.grab_focus();
        me
    }

    /// Put a button next to the search box (the project chooser's "Browse...").
    pub fn add_button(&self, label: &str, on_click: impl Fn() + 'static) {
        let b = Button::with_label(label);
        b.connect_clicked(move |_| on_click());
        if let Some(top) = self.entry.parent().and_downcast::<GBox>() {
            top.append(&b);
        }
    }

    pub fn set_items(&self, items: Vec<PickerItem>) {
        *self.items.borrow_mut() = items;
        self.refill();
    }

    pub fn set_status(&self, text: &str) {
        self.status.set_text(text);
    }

    pub fn close(&self) {
        self.win.close();
    }

    fn refill(&self) {
        let started = std::time::Instant::now();
        while let Some(row) = self.list.first_child() {
            self.list.remove(&row);
        }
        let items = self.items.borrow();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        let mut order = launchdeck_core::fuzzy_rank(self.entry.text().as_str(), &labels);
        let total = order.len();
        order.truncate(MAX_ROWS);
        for &i in &order {
            self.list.append(&picker_row(&items[i]));
        }
        if total > MAX_ROWS {
            self.status.set_text(&format!("{total} matches, showing the best {MAX_ROWS}"));
        } else if !items.is_empty() {
            self.status.set_text(&format!("{total} of {} shown", items.len()));
        }
        if std::env::var_os("LAUNCHDECK_TIMING").is_some() {
            eprintln!("picker filter: {:?} over {} items took {} ms", self.entry.text().as_str(), items.len(), started.elapsed().as_millis());
        }
        *self.shown.borrow_mut() = order;
        if let Some(first) = self.list.row_at_index(0) {
            self.list.select_row(Some(&first));
        }
    }

    fn pick(&self, row: usize) {
        let payload = {
            let (shown, items) = (self.shown.borrow(), self.items.borrow());
            match shown.get(row).map(|&i| &items[i]) {
                Some(item) if item.enabled => item.payload.clone(),
                _ => return,
            }
        };
        (self.on_pick)(payload);
        self.win.close();
    }
}

fn picker_row(item: &PickerItem) -> ListBoxRow {
    let text = GBox::new(Orientation::Vertical, 0);
    text.set_hexpand(true);
    text.append(&Label::builder().label(&item.label).xalign(0.0).ellipsize(gtk4::pango::EllipsizeMode::Middle).build());
    text.append(&Label::builder().label(&item.note).xalign(0.0).css_classes(["dim-label", "caption"]).ellipsize(gtk4::pango::EllipsizeMode::Start).build());
    let b = GBox::new(Orientation::Horizontal, 8);
    if item.file_icon {
        b.append(&crate::icons::file_icon(&item.label));
    }
    b.append(&text);
    b.set_margin_start(12);
    b.set_margin_end(12);
    b.set_margin_top(4);
    b.set_margin_bottom(4);
    let row = ListBoxRow::builder().child(&b).build();
    row.set_sensitive(item.enabled);
    row
}

/// The project chooser: folders under `~/Projects` (fuzzy search) and a Browse button for any
/// other folder.
pub fn choose_project(parent: &impl IsA<Window>, root: PathBuf, candidates: Vec<Candidate>, notice: Option<String>, on_pick: impl Fn(PathBuf) + 'static) {
    let picker = Picker::open(parent, "Add project", "Type to filter folders…", on_pick);
    // a problem with the projects folder is shown as the first (disabled) row, not as an empty list
    let notice_row = notice.map(|text| PickerItem { label: "Projects folder".to_owned(), note: format!("{text} Create a project folder with New folder\u{2026}, change the folder in Settings, or use Browse\u{2026}"), enabled: false, payload: PathBuf::new(), file_icon: false });
    let items = notice_row
        .into_iter()
        .chain(candidates.into_iter().map(|c| {
            let name = c.path.file_name().map_or_else(|| c.path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let (note, enabled) = match c.state {
                CandidateState::Available => (c.path.display().to_string(), true),
                CandidateState::Active => (format!("already open  ·  {}", c.path.display()), false),
                CandidateState::Unloaded => (format!("unloaded, terminals still running  ·  {}", c.path.display()), true),
            };
            PickerItem { label: name, note, enabled, payload: c.path, file_icon: false }
        }))
        .collect();
    picker.set_items(items);
    let (weak_win, on_pick) = (Rc::downgrade(&picker), picker.on_pick.clone());
    {
        // a new, empty project folder in the projects folder
        let (weak_win, on_pick, picker_win) = (weak_win.clone(), on_pick.clone(), picker.win.clone());
        picker.add_button("New folder\u{2026}", move || {
            let (weak_win, on_pick) = (weak_win.clone(), on_pick.clone());
            ask_new_folder(&picker_win, &root, move |path| {
                on_pick(path);
                if let Some(p) = weak_win.upgrade() {
                    p.close();
                }
            });
        });
    }
    let parent = parent.clone().upcast::<Window>();
    picker.add_button("Browse…", move || {
        let (weak_win, on_pick) = (weak_win.clone(), on_pick.clone());
        FileDialog::builder().title("Choose a project folder").build().select_folder(Some(&parent), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                on_pick(path);
                if let Some(p) = weak_win.upgrade() {
                    p.close();
                }
            }
        });
    });
}

/// Ask for a markdown file to pin.
pub fn choose_markdown(parent: &impl IsA<Window>, start_dir: Option<&Path>, on_pick: impl Fn(PathBuf) + 'static) {
    let filter = FileFilter::new();
    filter.set_name(Some("Markdown"));
    filter.add_suffix("md");
    filter.add_suffix("markdown");
    let filters = gio::ListStore::new::<FileFilter>();
    filters.append(&filter);
    let mut builder = FileDialog::builder().title("Pin a markdown file").filters(&filters).default_filter(&filter);
    if let Some(dir) = start_dir {
        builder = builder.initial_folder(&gio::File::for_path(dir));
    }
    builder.build().open(Some(parent), gio::Cancellable::NONE, move |res| {
        if let Some(path) = res.ok().and_then(|f| f.path()) {
            on_pick(path);
        }
    });
}

/// Ask where to create a new markdown file to pin: a folder and a name. A name that is taken
/// turns the box red and disables Create, so an existing file can never be replaced from here
/// (GTK's own save dialog would offer to replace it).
pub fn choose_new_markdown(parent: &impl IsA<Window>, start_dir: Option<&Path>, on_pick: impl Fn(PathBuf) + 'static) {
    use launchdeck_core::{check_new_markdown, CreateError};
    let folder = Rc::new(RefCell::new(start_dir.map(Path::to_path_buf).unwrap_or_else(projects_dir)));
    let win = Window::builder().transient_for(parent).modal(true).title("Create and pin a new markdown file").default_width(520).resizable(false).build();
    let folder_label = Label::builder().xalign(0.0).hexpand(true).ellipsize(gtk4::pango::EllipsizeMode::Start).build();
    let change = Button::with_label("Change folder\u{2026}");
    let entry = Entry::builder().text("notes.md").hexpand(true).build();
    let message = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
    let cancel = Button::with_label("Cancel");
    let create = Button::with_label("Create");
    create.add_css_class("suggested-action");

    let folder_row = GBox::new(Orientation::Horizontal, 8);
    folder_row.append(&Label::new(Some("Folder")));
    folder_row.append(&folder_label);
    folder_row.append(&change);
    let name_row = GBox::new(Orientation::Horizontal, 8);
    name_row.append(&Label::new(Some("Name  ")));
    name_row.append(&entry);
    let buttons = GBox::new(Orientation::Horizontal, 8);
    buttons.set_halign(gtk4::Align::End);
    buttons.append(&cancel);
    buttons.append(&create);
    let root = GBox::new(Orientation::Vertical, 10);
    for m in [&root] {
        m.set_margin_top(14);
        m.set_margin_bottom(14);
        m.set_margin_start(14);
        m.set_margin_end(14);
    }
    root.append(&folder_row);
    root.append(&name_row);
    root.append(&message);
    root.append(&buttons);
    win.set_child(Some(&root));

    // Re-check on every change of the name or the folder; the result is only shown, nothing is created here.
    let validate: Rc<dyn Fn()> = Rc::new({
        let (folder, entry, message, create, folder_label) = (folder.clone(), entry.clone(), message.clone(), create.clone(), folder_label.clone());
        move || {
            folder_label.set_text(&folder.borrow().display().to_string());
            match check_new_markdown(&folder.borrow(), &entry.text()) {
                Ok(target) => {
                    entry.remove_css_class("error");
                    message.set_text(&format!("Creates {}", target.display()));
                    create.set_sensitive(true);
                }
                Err(e) => {
                    // an empty name is just unfinished; anything else is a problem worth showing in red
                    if e == CreateError::Empty {
                        entry.remove_css_class("error");
                    } else {
                        entry.add_css_class("error");
                    }
                    message.set_text(&if e == CreateError::Exists { "That name is taken in this folder.".to_owned() } else { e.to_string() });
                    create.set_sensitive(false);
                }
            }
        }
    });
    validate();
    entry.connect_changed({
        let validate = validate.clone();
        move |_| validate()
    });
    change.connect_clicked({
        let (win, folder, validate) = (win.clone(), folder.clone(), validate.clone());
        move |_| {
            let dialog = FileDialog::builder().title("Folder for the new file").accept_label("Select").initial_folder(&gio::File::for_path(&*folder.borrow())).build();
            let (folder, validate) = (folder.clone(), validate.clone());
            dialog.select_folder(Some(&win), gio::Cancellable::NONE, move |res| {
                if let Some(path) = res.ok().and_then(|f| f.path()) {
                    *folder.borrow_mut() = path;
                    validate();
                }
            });
        }
    });
    let pick = {
        let (win, folder, entry) = (win.clone(), folder.clone(), entry.clone());
        move || {
            if let Ok(target) = check_new_markdown(&folder.borrow(), &entry.text()) {
                on_pick(target);
                win.close();
            }
        }
    };
    create.connect_clicked(move |_| pick());
    entry.connect_activate({
        let create = create.clone();
        move |_| {
            if create.is_sensitive() {
                create.emit_clicked();
            }
        }
    });
    cancel.connect_clicked({
        let win = win.clone();
        move |_| win.close()
    });
    let keys = EventControllerKey::new();
    keys.connect_key_pressed({
        let win = win.clone();
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                win.close();
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        }
    });
    win.add_controller(keys);
    win.present();
    entry.grab_focus();
    entry.select_region(0, 5); // the name without ".md"
}

/// Ask for the name of a new folder inside `root` (a new project). The name is checked as it is
/// typed: a name that is taken turns the box red and disables Create. The folder is created when
/// Create is pressed, and `on_create` gets its path.
fn ask_new_folder(parent: &impl IsA<Window>, root: &Path, on_create: impl Fn(PathBuf) + 'static) {
    use launchdeck_core::{create_entry, validate_name, CreateError, EntryKind};
    let root = root.to_path_buf();
    let win = Window::builder().transient_for(parent).modal(true).title("New project folder").default_width(460).resizable(false).build();
    let entry = Entry::builder().placeholder_text("Folder name").hexpand(true).build();
    let message = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
    let cancel = Button::with_label("Cancel");
    let create = Button::with_label("Create");
    create.add_css_class("suggested-action");
    let buttons = GBox::new(Orientation::Horizontal, 8);
    buttons.set_halign(gtk4::Align::End);
    buttons.append(&cancel);
    buttons.append(&create);
    let content = GBox::new(Orientation::Vertical, 10);
    content.set_margin_top(14);
    content.set_margin_bottom(14);
    content.set_margin_start(14);
    content.set_margin_end(14);
    content.append(&Label::builder().label(format!("Create a folder in {}", root.display())).xalign(0.0).wrap(true).build());
    content.append(&entry);
    content.append(&message);
    content.append(&buttons);
    win.set_child(Some(&content));

    let validate = {
        let (root, entry, message, create) = (root.clone(), entry.clone(), message.clone(), create.clone());
        move || match validate_name(&root, &entry.text()) {
            Ok(target) => {
                entry.remove_css_class("error");
                message.set_text(&format!("Creates {}", target.display()));
                create.set_sensitive(true);
            }
            Err(e) => {
                if e == CreateError::Empty {
                    entry.remove_css_class("error");
                } else {
                    entry.add_css_class("error");
                }
                message.set_text(&if e == CreateError::Exists { "That name is taken in this folder.".to_owned() } else { e.to_string() });
                create.set_sensitive(false);
            }
        }
    };
    validate();
    entry.connect_changed({
        let validate = validate.clone();
        move |_| validate()
    });
    create.connect_clicked({
        let (win, entry, message) = (win.clone(), entry.clone(), message.clone());
        move |_| match create_entry(&root, &entry.text(), EntryKind::Folder) {
            Ok(path) => {
                on_create(path);
                win.close();
            }
            Err(e) => {
                entry.add_css_class("error");
                message.set_text(&e.to_string());
            }
        }
    });
    entry.connect_activate({
        let create = create.clone();
        move |_| {
            if create.is_sensitive() {
                create.emit_clicked();
            }
        }
    });
    cancel.connect_clicked({
        let win = win.clone();
        move |_| win.close()
    });
    let keys = EventControllerKey::new();
    keys.connect_key_pressed({
        let win = win.clone();
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                win.close();
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        }
    });
    win.add_controller(keys);
    win.present();
    entry.grab_focus();
}
