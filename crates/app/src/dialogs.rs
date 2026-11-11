//! Choosers: the fuzzy project list (folders under `~/Projects`) with a Browse button, and the
//! file chooser for pinning markdown.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, gio, Box as GBox, Button, EventControllerKey, FileDialog, FileFilter, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow, SearchEntry, Window};

/// Where project folders are offered from: `$LAUNCHDECK_PROJECTS_DIR`, else `~/Projects`.
pub fn projects_dir() -> PathBuf {
    std::env::var_os("LAUNCHDECK_PROJECTS_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join("Projects")))
        .unwrap_or_else(|| PathBuf::from("."))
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
    let b = GBox::new(Orientation::Vertical, 0);
    b.append(&Label::builder().label(&item.label).xalign(0.0).ellipsize(gtk4::pango::EllipsizeMode::Middle).build());
    b.append(&Label::builder().label(&item.note).xalign(0.0).css_classes(["dim-label", "caption"]).ellipsize(gtk4::pango::EllipsizeMode::Start).build());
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
pub fn choose_project(parent: &impl IsA<Window>, candidates: Vec<Candidate>, on_pick: impl Fn(PathBuf) + 'static) {
    let picker = Picker::open(parent, "Add project", "Type to filter folders…", on_pick);
    let items = candidates
        .into_iter()
        .map(|c| {
            let name = c.path.file_name().map_or_else(|| c.path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let (note, enabled) = match c.state {
                CandidateState::Available => (c.path.display().to_string(), true),
                CandidateState::Active => (format!("already open  ·  {}", c.path.display()), false),
                CandidateState::Unloaded => (format!("unloaded, terminals still running  ·  {}", c.path.display()), true),
            };
            PickerItem { label: name, note, enabled, payload: c.path }
        })
        .collect();
    picker.set_items(items);
    let (weak_win, on_pick) = (Rc::downgrade(&picker), picker.on_pick.clone());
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

/// A small modal asking for a name. `check` validates as the user types (an error is shown under
/// the box and Enter does nothing until it is fine); `on_ok` gets the accepted name.
pub fn ask_name(
    parent: &impl IsA<Window>,
    title: &str,
    prompt: &str,
    check: impl Fn(&str) -> Result<(), String> + 'static,
    on_ok: impl Fn(String) + 'static,
) {
    let win = Window::builder().transient_for(parent).modal(true).title(title).default_width(420).resizable(false).build();
    let heading = Label::builder().label(prompt).xalign(0.0).css_classes(["dim-label", "caption"]).build();
    let entry = gtk4::Entry::builder().hexpand(true).build();
    let error = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).build();
    let root = GBox::new(Orientation::Vertical, 8);
    for w in [heading.upcast_ref::<gtk4::Widget>(), entry.upcast_ref(), error.upcast_ref()] {
        root.append(w);
    }
    for set in [GBox::set_margin_start, GBox::set_margin_end, GBox::set_margin_top, GBox::set_margin_bottom] {
        set(&root, 12);
    }
    win.set_child(Some(&root));
    let check = Rc::new(check);
    let verdict = {
        let (check, error) = (check.clone(), error.clone());
        move |text: &str| match (text.trim().is_empty(), check(text)) {
            (true, _) => {
                error.set_text("");
                false
            }
            (false, Ok(())) => {
                error.set_text("");
                true
            }
            (false, Err(e)) => {
                error.set_text(&e);
                false
            }
        }
    };
    let live = verdict.clone();
    entry.connect_changed(move |e| {
        live(&e.text());
    });
    let w = win.clone();
    entry.connect_activate(move |e| {
        let text = e.text().to_string();
        if verdict(&text) {
            w.close();
            on_ok(text);
        }
    });
    let keys = EventControllerKey::new();
    let w = win.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            w.close();
            return gtk4::glib::Propagation::Stop;
        }
        gtk4::glib::Propagation::Proceed
    });
    win.add_controller(keys);
    win.present();
    entry.grab_focus();
}
