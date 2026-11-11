//! The settings button at the bottom of the sidebar and the popover it opens.
use gtk4::prelude::*;
use std::cell::RefCell;

use gtk4::{Box as GBox, CheckButton, Entry, Label, MenuButton, Orientation, Popover};
use launchdeck_core::{resolve_editor, Editor, ThemeMode};

thread_local! {
    /// The editor typed into the settings (`None`: use `$VISUAL` / `$EDITOR`).
    static EDITOR_SETTING: RefCell<Option<String>> = const { RefCell::new(None) };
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
/// `on_editor` when they confirm an editor command (an empty one means the default).
pub fn button(current: ThemeMode, on_theme: impl Fn(ThemeMode) + 'static, on_editor: impl Fn(Option<String>) + 'static) -> MenuButton {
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
    let entry = Entry::builder().placeholder_text("Command, or empty for $VISUAL / $EDITOR").width_chars(34).build();
    entry.set_text(EDITOR_SETTING.with(|e| e.borrow().clone()).as_deref().unwrap_or(""));
    let in_use = Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).wrap(true).max_width_chars(40).build();
    in_use.set_text(&editor().describe());
    {
        let in_use = in_use.clone();
        entry.connect_activate(move |e| {
            let text = e.text().trim().to_owned();
            on_editor((!text.is_empty()).then_some(text));
            in_use.set_text(&editor().describe());
        });
    }
    content.append(&entry);
    content.append(&in_use);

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
