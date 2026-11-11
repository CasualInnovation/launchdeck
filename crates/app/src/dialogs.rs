//! Choosers: the fuzzy project list (folders under `~/Projects`) with a Browse button, and the
//! file chooser for pinning markdown.
use std::path::{Path, PathBuf};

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

/// A modal list of folders with a search box. Typing filters with `fuzzy_rank`, Enter picks the
/// first match, Escape closes. "Browse..." opens a folder chooser for anywhere else.
pub fn choose_project(parent: &impl IsA<Window>, candidates: Vec<Candidate>, on_pick: impl Fn(PathBuf) + 'static) {
    let on_pick = std::rc::Rc::new(on_pick);
    let win = Window::builder().transient_for(parent).modal(true).title("Add project").default_width(520).default_height(480).build();
    let entry = SearchEntry::builder().placeholder_text("Type to filter folders…").hexpand(true).build();
    let list = ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Single);
    let scroller = ScrolledWindow::builder().child(&list).vexpand(true).build();
    let browse = Button::with_label("Browse…");

    let top = GBox::new(Orientation::Horizontal, 8);
    top.append(&entry);
    top.append(&browse);
    let root = GBox::new(Orientation::Vertical, 8);
    for m in [&top, &GBox::new(Orientation::Vertical, 0)] {
        m.set_margin_start(10);
        m.set_margin_end(10);
    }
    top.set_margin_top(10);
    root.append(&top);
    root.append(&scroller);
    win.set_child(Some(&root));

    let candidates = std::rc::Rc::new(candidates);
    let shown: std::rc::Rc<std::cell::RefCell<Vec<usize>>> = Default::default();
    let refill = {
        let (candidates, shown, list, entry) = (candidates.clone(), shown.clone(), list.clone(), entry.clone());
        move || {
            while let Some(row) = list.first_child() {
                list.remove(&row);
            }
            let names: Vec<String> = candidates.iter().map(|c| c.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())).collect();
            let order = launchdeck_core::fuzzy_rank(entry.text().as_str(), &names);
            for &i in &order {
                list.append(&candidate_row(&candidates[i]));
            }
            *shown.borrow_mut() = order;
            if let Some(first) = list.row_at_index(0) {
                list.select_row(Some(&first));
            }
        }
    };
    refill();
    {
        let refill = refill.clone();
        entry.connect_search_changed(move |_| refill());
    }

    let pick_index = {
        let (candidates, shown, on_pick, win) = (candidates.clone(), shown.clone(), on_pick.clone(), win.clone());
        move |row: usize| {
            let Some(&i) = shown.borrow().get(row) else { return };
            if candidates[i].state == CandidateState::Active {
                return; // already open: nothing to add
            }
            on_pick(candidates[i].path.clone());
            win.close();
        }
    };
    {
        let (list, pick) = (list.clone(), pick_index.clone());
        entry.connect_activate(move |_| pick(list.selected_row().map_or(0, |r| r.index() as usize)));
    }
    {
        let pick = pick_index.clone();
        list.connect_row_activated(move |_, row| pick(row.index() as usize));
    }
    {
        let win = win.clone();
        entry.connect_stop_search(move |_| win.close());
    }
    {
        let list = list.clone();
        let keys = EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            // Up/Down move the selection while the search box keeps the focus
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
        entry.add_controller(keys);
    }
    {
        let (win, on_pick) = (win.clone(), on_pick.clone());
        let parent = parent.clone().upcast::<Window>();
        browse.connect_clicked(move |_| {
            let (win, on_pick) = (win.clone(), on_pick.clone());
            FileDialog::builder().title("Choose a project folder").build().select_folder(Some(&parent), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        on_pick(path);
                        win.close();
                    }
                }
            });
        });
    }
    win.present();
    entry.grab_focus();
}

fn candidate_row(c: &Candidate) -> ListBoxRow {
    let b = GBox::new(Orientation::Vertical, 0);
    let name = c.path.file_name().map_or_else(|| c.path.display().to_string(), |n| n.to_string_lossy().into_owned());
    let note = match c.state {
        CandidateState::Available => c.path.display().to_string(),
        CandidateState::Active => format!("already open  ·  {}", c.path.display()),
        CandidateState::Unloaded => format!("unloaded, terminals still running  ·  {}", c.path.display()),
    };
    b.append(&Label::builder().label(name).xalign(0.0).build());
    b.append(&Label::builder().label(note).xalign(0.0).css_classes(["dim-label", "caption"]).build());
    b.set_margin_start(12);
    b.set_margin_end(12);
    b.set_margin_top(4);
    b.set_margin_bottom(4);
    let row = ListBoxRow::builder().child(&b).build();
    if c.state == CandidateState::Active {
        row.set_sensitive(false);
    }
    row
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
