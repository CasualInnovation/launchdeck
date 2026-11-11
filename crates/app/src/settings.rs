//! The settings button at the bottom of the sidebar and the popover it opens.
use gtk4::prelude::*;
use gtk4::{Box as GBox, CheckButton, Label, MenuButton, Orientation, Popover};
use launchdeck_core::ThemeMode;

/// A button that opens the settings popover. `on_theme` runs when the user picks a theme mode.
pub fn button(current: ThemeMode, on_theme: impl Fn(ThemeMode) + 'static) -> MenuButton {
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
