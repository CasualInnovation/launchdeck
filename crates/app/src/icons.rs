//! File-type icons. Glyphs from a Nerd Font (Omarchy installs JetBrainsMono Nerd Font) give each
//! kind of file its own shape and a colour from the theme; without such a font every file keeps the
//! generic symbolic icon. Folders keep their own icon and are not handled here.
use std::cell::OnceCell;

use gtk4::prelude::*;
use gtk4::{pango, Image, Label, Widget};
use launchdeck_core::{file_kind, FileKind};

thread_local! {
    static FONT: OnceCell<Option<String>> = const { OnceCell::new() };
}

/// Colour classes; one is set at a time (see `theme.css`).
const CLASSES: [&str; 6] = ["glyph-doc", "glyph-code", "glyph-config", "glyph-web", "glyph-image", "glyph-other"];

/// The Nerd Font family to draw glyphs with, if one is installed.
fn nerd_font() -> Option<String> {
    FONT.with(|cell| {
        cell.get_or_init(|| {
            let names: Vec<String> = Label::new(None)
                .pango_context()
                .font_map()
                .map(|m| m.list_families().iter().map(|f| f.name().to_string()).collect())
                .unwrap_or_default();
            ["JetBrainsMono Nerd Font", "Symbols Nerd Font Mono", "Symbols Nerd Font"]
                .iter()
                .find(|want| names.iter().any(|n| n == *want))
                .map(|s| (*s).to_owned())
                .or_else(|| names.into_iter().find(|n| n.contains("Nerd Font")))
        })
        .clone()
    })
}

/// (glyph, colour class) for a kind of file. Code points are from Nerd Fonts 3 and were checked
/// against the installed JetBrainsMono Nerd Font.
fn look(kind: FileKind) -> (char, &'static str) {
    match kind {
        FileKind::Markdown => ('\u{e73e}', "glyph-doc"),
        FileKind::Text => ('\u{f15c}', "glyph-doc"),
        FileKind::C => ('\u{e61e}', "glyph-code"),
        FileKind::Cpp => ('\u{e61d}', "glyph-code"),
        FileKind::Rust => ('\u{e7a8}', "glyph-code"),
        FileKind::Lua => ('\u{e620}', "glyph-code"),
        FileKind::Python => ('\u{e73c}', "glyph-code"),
        FileKind::JavaScript => ('\u{e74e}', "glyph-code"),
        FileKind::TypeScript => ('\u{e628}', "glyph-code"),
        FileKind::Shell => ('\u{f489}', "glyph-code"),
        FileKind::Json => ('\u{e60b}', "glyph-config"),
        FileKind::Toml => ('\u{e615}', "glyph-config"),
        FileKind::Yaml => ('\u{e6a8}', "glyph-config"),
        FileKind::Make => ('\u{e673}', "glyph-config"),
        FileKind::Git => ('\u{e702}', "glyph-config"),
        FileKind::Html => ('\u{e736}', "glyph-web"),
        FileKind::Css => ('\u{e749}', "glyph-web"),
        FileKind::Image => ('\u{f1c5}', "glyph-image"),
        FileKind::Generic => ('\u{f15b}', "glyph-other"),
    }
}

/// A label that shows file glyphs (hidden until `apply` succeeds).
pub fn glyph_label() -> Label {
    let label = Label::builder().valign(gtk4::Align::Center).width_chars(2).xalign(0.5).visible(false).css_classes(["file-glyph"]).build();
    if let Some(family) = nerd_font() {
        let attrs = pango::AttrList::new();
        attrs.insert(pango::AttrString::new_family(&family));
        label.set_attributes(Some(&attrs));
    }
    label
}

/// Show the glyph for the file called `name` in `label`. Returns false (and hides it) when there
/// is no Nerd Font, so the caller shows the generic icon instead.
pub fn apply(label: &Label, name: &str) -> bool {
    if nerd_font().is_none() {
        label.set_visible(false);
        return false;
    }
    let (glyph, class) = look(file_kind(name));
    for c in CLASSES {
        label.remove_css_class(c);
    }
    label.add_css_class(class);
    label.set_text(&glyph.to_string());
    label.set_visible(true);
    true
}

/// A ready icon for lists that do not recycle rows (pins, quick-open): the glyph, or the
/// generic icon without a Nerd Font.
pub fn file_icon(name: &str) -> Widget {
    let label = glyph_label();
    if apply(&label, name) {
        label.upcast()
    } else {
        let image = Image::from_icon_name("text-x-generic-symbolic");
        image.set_valign(gtk4::Align::Center);
        image.upcast()
    }
}
