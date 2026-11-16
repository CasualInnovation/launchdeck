//! The settings button at the bottom of the sidebar and the popover it opens.
use gtk4::prelude::*;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use gtk4::{gio, Box as GBox, Button, CheckButton, DropDown, Entry, FileDialog, Label, MenuButton, Orientation, Popover, Window};
use launchdeck_core::{editor_choice, installed_editors, resolve_editor, Editor, EditorChoice, EditorSource, ThemeMode};

thread_local! {
    /// The editor typed into the settings (`None`: use `$VISUAL` / `$EDITOR`).
    static EDITOR_SETTING: RefCell<Option<String>> = const { RefCell::new(None) };
}

thread_local! {
    /// The projects folder chosen in the settings (`None`: `~/Projects`).
    static ROOT_SETTING: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub fn set_projects_root_setting(setting: Option<PathBuf>) {
    ROOT_SETTING.with(|r| *r.borrow_mut() = setting);
}

/// The folder "Add project" lists and the choosers start in: `$LAUNCHDECK_PROJECTS_DIR` (tests),
/// else the setting, else `~/Projects`.
pub fn projects_root() -> PathBuf {
    let env = std::env::var_os("LAUNCHDECK_PROJECTS_DIR").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let setting = ROOT_SETTING.with(|r| r.borrow().clone());
    launchdeck_core::resolve_projects_root(env.as_deref(), setting.as_deref(), home.as_deref())
}

pub fn set_editor_setting(setting: Option<String>) {
    EDITOR_SETTING.with(|e| *e.borrow_mut() = setting);
}

/// The editor "Edit" runs now.
pub fn editor() -> Editor {
    let setting = EDITOR_SETTING.with(|e| e.borrow().clone());
    resolve_editor(setting.as_deref(), std::env::var("VISUAL").ok().as_deref(), std::env::var("EDITOR").ok().as_deref())
}

/// A button that opens the settings popover. `on_theme` runs when the user picks a theme mode,
/// `on_editor` when they confirm an editor command (an empty one means the default), `on_root`
/// when they pick another projects folder or reset it (`None`).
pub fn button(current: ThemeMode, on_theme: impl Fn(ThemeMode) + 'static, on_editor: impl Fn(Option<String>) + 'static, on_root: impl Fn(Option<PathBuf>) + 'static) -> MenuButton {
    let content = GBox::new(Orientation::Vertical, 4);
    for set in [GBox::set_margin_start, GBox::set_margin_end, GBox::set_margin_top, GBox::set_margin_bottom] {
        set(&content, 10);
    }
    content.append(&Label::builder().label("THEME").xalign(0.0).css_classes(["dim-label", "caption"]).build());

    let on_theme = std::rc::Rc::new(on_theme);
    let first = CheckButton::with_label("Follow Omarchy");
    let mut group = vec![(ThemeMode::Omarchy, first.clone())];
    for (mode, label) in [(ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")] {
        let b = CheckButton::with_label(label);
        b.set_group(Some(&first));
        group.push((mode, b));
    }
    for (mode, b) in &group {
        b.set_active(*mode == current);
        let (mode, on_theme) = (*mode, on_theme.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                on_theme(mode);
            }
        });
        content.append(b);
    }

    content.append(&Label::builder().label("EDITOR").xalign(0.0).margin_top(8).css_classes(["dim-label", "caption"]).build());
    // Entries: the default ($VISUAL / $EDITOR), every known editor found on PATH, a custom command.
    let installed = installed_editors(&std::env::var("PATH").unwrap_or_default());
    let default = resolve_editor(None, std::env::var("VISUAL").ok().as_deref(), std::env::var("EDITOR").ok().as_deref());
    let default_from = match default.source {
        EditorSource::Visual => "$VISUAL",
        EditorSource::Editor => "$EDITOR",
        _ => "nothing set",
    };
    let mut names = vec![format!("Default: {} ({default_from})", default.program())];
    names.extend(installed.iter().map(|e| e.label.to_owned()));
    names.push("Custom command\u{2026}".to_owned());
    let custom_index = (names.len() - 1) as u32;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let dropdown = DropDown::from_strings(&names);
    let entry = Entry::builder().placeholder_text("Command, e.g. nvim -u NONE").width_chars(34).build();
    let in_use = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).wrap(true).max_width_chars(40).build();
    let current = EDITOR_SETTING.with(|e| e.borrow().clone());
    match editor_choice(current.as_deref(), &installed) {
        EditorChoice::Default => dropdown.set_selected(0),
        EditorChoice::Installed(i) => dropdown.set_selected(i as u32 + 1),
        EditorChoice::Custom(command) => {
            dropdown.set_selected(custom_index);
            entry.set_text(&command);
        }
    }
    entry.set_visible(dropdown.selected() == custom_index);
    in_use.set_text(&editor().describe());
    let on_editor = std::rc::Rc::new(on_editor);
    {
        let (entry, in_use, on_editor) = (entry.clone(), in_use.clone(), on_editor.clone());
        dropdown.connect_selected_notify(move |d| {
            let index = d.selected();
            entry.set_visible(index == custom_index);
            if index == custom_index {
                entry.grab_focus();
                return;
            }
            let command = (index > 0).then(|| installed[index as usize - 1].command.to_owned());
            on_editor(command);
            in_use.set_text(&editor().describe());
        });
    }
    {
        let in_use = in_use.clone();
        entry.connect_activate(move |e| {
            let text = e.text().trim().to_owned();
            on_editor((!text.is_empty()).then_some(text));
            in_use.set_text(&editor().describe());
        });
    }
    content.append(&dropdown);
    content.append(&entry);
    content.append(&in_use);

    content.append(&Label::builder().label("PROJECTS FOLDER").xalign(0.0).margin_top(8).css_classes(["dim-label", "caption"]).build());
    let root_label = Label::builder().xalign(0.0).hexpand(true).ellipsize(gtk4::pango::EllipsizeMode::Start).max_width_chars(28).build();
    let show_root = {
        let root_label = root_label.clone();
        move || {
            let custom = ROOT_SETTING.with(|r| r.borrow().is_some());
            let root = projects_root();
            root_label.set_text(&root.display().to_string());
            root_label.set_tooltip_text(Some(&if custom { root.display().to_string() } else { format!("{} (default)", root.display()) }));
        }
    };
    show_root();
    let on_root = std::rc::Rc::new(on_root);
    let change = Button::with_label("Change\u{2026}");
    let reset = Button::with_label("Default");
    reset.set_tooltip_text(Some("Use ~/Projects again"));
    let apply = {
        let (on_root, show_root) = (on_root.clone(), show_root.clone());
        move |root: Option<PathBuf>| {
            set_projects_root_setting(root.clone());
            on_root(root);
            show_root();
        }
    };
    {
        let apply = apply.clone();
        reset.connect_clicked(move |_| apply(None));
    }
    {
        let content = content.clone();
        change.connect_clicked(move |_| {
            let parent = content.root().and_downcast::<Window>();
            let start = projects_root();
            let dialog = FileDialog::builder().title("Projects folder").accept_label("Select").initial_folder(&gio::File::for_path(&start)).build();
            let apply = apply.clone();
            dialog.select_folder(parent.as_ref(), gio::Cancellable::NONE, move |res| {
                if let Some(path) = res.ok().and_then(|f| f.path()).filter(|p: &PathBuf| p != Path::new("")) {
                    apply(Some(path));
                }
            });
        });
    }
    let root_row = GBox::new(Orientation::Horizontal, 6);
    root_row.append(&root_label);
    root_row.append(&change);
    root_row.append(&reset);
    content.append(&root_row);

    let popover = Popover::new();
    popover.set_child(Some(&content));
    let button = MenuButton::new();
    button.set_icon_name("emblem-system-symbolic");
    button.set_tooltip_text(Some("Settings"));
    button.set_has_frame(false);
    button.set_halign(gtk4::Align::Start);
    button.set_popover(Some(&popover));
    button.set_direction(gtk4::ArrowType::Up);
    popover.set_halign(gtk4::Align::Start);
    button
}
