//! Small popup menus drawn as flat buttons (the same look as the project tree's menu; GTK's
//! PopoverMenu cut off its last item in this setup).
use gtk4::prelude::*;
use gtk4::{glib, Box as GBox, Button, Label, Orientation, Popover, Widget};

/// A menu entry: label and what to run when it is picked.
pub type Item = (String, Box<dyn Fn()>);

/// A popover with one flat item per entry. It is not attached to anything yet.
pub fn build(items: Vec<Item>) -> Popover {
    let popover = Popover::new();
    popover.add_css_class("menu");
    popover.set_has_arrow(false);
    let menu = GBox::new(Orientation::Vertical, 0);
    for (label, run) in items {
        let b = Button::with_label(&label);
        b.set_has_frame(false);
        b.add_css_class("menu-item");
        if let Some(l) = b.child().and_downcast::<Label>() {
            l.set_xalign(0.0);
        }
        let p = popover.clone();
        b.connect_clicked(move |_| {
            p.popdown();
            run();
        });
        menu.append(&b);
    }
    popover.set_child(Some(&menu));
    popover
}

/// Show a menu under `parent` once; it detaches itself when it closes, so a fresh menu (with a
/// list that may have changed) can be built each time.
pub fn popup_once(parent: &impl IsA<Widget>, items: Vec<Item>) {
    let popover = build(items);
    popover.set_parent(parent);
    popover.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    popover.popup();
}
