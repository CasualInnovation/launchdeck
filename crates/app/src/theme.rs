//! The one place terminal colours and font come from (T-12 extends this to the whole app).
//! Reads the Omarchy theme the way foot does: colours from
//! `~/.local/state/omarchy/current/theme/foot.ini`, font from `~/.config/foot/foot.ini`. Falls back
//! to VTE's defaults when a file is missing.
use gtk4::prelude::*;
use gtk4::{gdk, pango};
use vte4::{CursorBlinkMode, CursorShape, Terminal, TerminalExt, TerminalExtManual};

const PADDING: i32 = 14;

struct Colors {
    fg: gdk::RGBA,
    bg: gdk::RGBA,
    cursor_bg: Option<gdk::RGBA>,
    cursor_fg: Option<gdk::RGBA>,
    sel_bg: Option<gdk::RGBA>,
    sel_fg: Option<gdk::RGBA>,
    palette: Vec<gdk::RGBA>,
}

fn home() -> Option<String> {
    std::env::var("HOME").ok()
}

fn colors() -> Option<Colors> {
    let text = std::fs::read_to_string(format!("{}/.local/state/omarchy/current/theme/foot.ini", home()?)).ok()?;
    let rgba = |v: &str| gdk::RGBA::parse(format!("#{}", v.trim())).ok();
    let get = |key: &str| text.lines().find_map(|l| l.trim().strip_prefix(&format!("{key}=")).map(str::to_owned));
    let mut palette = Vec::new();
    for prefix in ["regular", "bright"] {
        for i in 0..8 {
            palette.push(rgba(&get(&format!("{prefix}{i}"))?)?);
        }
    }
    // foot's `cursor=<text colour> <cursor colour>`
    let cursor = get("cursor").unwrap_or_default();
    let mut parts = cursor.split_whitespace();
    let (cursor_fg, cursor_bg) = (parts.next().and_then(rgba), parts.next().and_then(rgba));
    Some(Colors {
        fg: rgba(&get("foreground")?)?,
        bg: rgba(&get("background")?)?,
        cursor_bg,
        cursor_fg,
        sel_bg: get("selection-background").and_then(|v| rgba(&v)),
        sel_fg: get("selection-foreground").and_then(|v| rgba(&v)),
        palette,
    })
}

/// `font=JetBrainsMono Nerd Font:size=9` in foot.ini becomes the Pango font `JetBrainsMono Nerd Font 9`.
fn font() -> Option<pango::FontDescription> {
    let text = std::fs::read_to_string(format!("{}/.config/foot/foot.ini", home()?)).ok()?;
    let value = text.lines().find_map(|l| l.strip_prefix("font="))?;
    let (name, rest) = value.split_once(':').unwrap_or((value, ""));
    let size = rest.split(',').find_map(|p| p.strip_prefix("size=")).unwrap_or("10");
    Some(pango::FontDescription::from_string(&format!("{name} {size}")))
}

/// Style a terminal: Omarchy colours and font, block cursor without blinking, padding, scrollback.
pub fn style_terminal(term: &Terminal) {
    term.set_scrollback_lines(10_000);
    term.set_cursor_shape(CursorShape::Block);
    term.set_cursor_blink_mode(CursorBlinkMode::Off);
    term.set_margin_top(PADDING);
    term.set_margin_bottom(PADDING);
    term.set_margin_start(PADDING);
    term.set_margin_end(PADDING);
    if let Some(c) = colors() {
        let palette: Vec<&gdk::RGBA> = c.palette.iter().collect();
        term.set_colors(Some(&c.fg), Some(&c.bg), &palette);
        term.set_color_cursor(c.cursor_bg.as_ref());
        term.set_color_cursor_foreground(c.cursor_fg.as_ref());
        term.set_color_highlight(c.sel_bg.as_ref());
        term.set_color_highlight_foreground(c.sel_fg.as_ref());
    }
    if let Some(f) = font() {
        term.set_font(Some(&f));
    }
}

/// Colour behind rendered markdown: the terminal background, so documents and terminals match.
pub fn page_background() -> String {
    colors().map_or_else(|| "#0d1117".to_owned(), |c| c.bg.to_string())
}
