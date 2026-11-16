//! The one place colours and fonts come from. Everything is read from the current Omarchy theme
//! (`~/.local/state/omarchy/current/theme/`, or `$LAUNCHDECK_THEME_DIR`), with built-in defaults
//! when a file is missing:
//! - `colors.toml`: palette and mode for the window chrome, the markdown pages and (as a fallback)
//!   the terminal;
//! - `foot.ini`: the terminal's 16 ANSI colours, cursor and selection colours;
//! - `~/.config/foot/foot.ini`: the terminal font.
//!
//! `theme.css` holds the style rules with `{placeholders}` and no colour values of its own.
use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use gtk4::prelude::*;
use gtk4::{gdk, pango};
use launchdeck_core::ThemeMode;
use vte4::{CursorBlinkMode, CursorShape, Terminal, TerminalExt, TerminalExtManual};

const PADDING: i32 = 14;
const TEMPLATE: &str = include_str!("theme.css");

/// Colours of the Omarchy theme as CSS strings (`#rrggbb`).
#[derive(Clone, Debug)]
pub struct Palette {
    pub dark: bool,
    pub accent: String,
    pub selection: String,
    pub muted: String,
    pub bg: String,
    pub bg_dark: String,
    pub bg_light: String,
    pub fg: String,
    pub fg_dim: String,
    pub red: String,
    pub green: String,
    pub yellow: String,
    pub blue: String,
    pub magenta: String,
    pub cyan: String,
}

impl Default for Palette {
    /// Used when no Omarchy theme can be read: a dark palette.
    fn default() -> Self {
        Palette::builtin_dark()
    }
}

impl Palette {
    fn builtin_light() -> Self {
        let s = |v: &str| v.to_owned();
        Palette {
            dark: false,
            accent: s("#1e66f5"),
            selection: s("#ccd0da"),
            muted: s("#9ca0b0"),
            bg: s("#eff1f5"),
            bg_dark: s("#e6e9ef"),
            bg_light: s("#dce0e8"),
            fg: s("#4c4f69"),
            fg_dim: s("#6c6f85"),
            red: s("#d20f39"),
            green: s("#40a02b"),
            yellow: s("#df8e1d"),
            blue: s("#1e66f5"),
            magenta: s("#8839ef"),
            cyan: s("#179299"),
        }
    }

    fn builtin_dark() -> Self {
        let s = |v: &str| v.to_owned();
        Palette {
            dark: true,
            accent: s("#89b4fa"),
            selection: s("#353543"),
            muted: s("#45475a"),
            bg: s("#1e1e2e"),
            bg_dark: s("#171723"),
            bg_light: s("#353543"),
            fg: s("#cdd6f4"),
            fg_dim: s("#9aa1b7"),
            red: s("#f38ba8"),
            green: s("#a6e3a1"),
            yellow: s("#f9e2af"),
            blue: s("#89b4fa"),
            magenta: s("#cba6f7"),
            cyan: s("#94e2d5"),
        }
    }
}

fn theme_dir() -> Option<PathBuf> {
    std::env::var_os("LAUNCHDECK_THEME_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state/omarchy/current/theme")))
}

/// The palette from `colors.toml`; keys that are missing keep their default.
fn load_palette() -> Palette {
    let mut p = Palette::default();
    let Some(text) = theme_dir().and_then(|d| std::fs::read_to_string(d.join("colors.toml")).ok()) else { return p };
    let Ok(table) = text.parse::<toml::Table>() else { return p };
    let get = |k: &str| table.get(k).and_then(|v| v.as_str()).filter(|v| gdk::RGBA::parse(*v).is_ok()).map(str::to_owned);
    p.dark = table.get("mode").and_then(|v| v.as_str()) != Some("light");
    for (key, slot) in [
        ("accent", &mut p.accent),
        ("selection", &mut p.selection),
        ("muted", &mut p.muted),
        ("background", &mut p.bg),
        ("dark_background", &mut p.bg_dark),
        ("lighter_background", &mut p.bg_light),
        ("foreground", &mut p.fg),
        ("dark_foreground", &mut p.fg_dim),
        ("red", &mut p.red),
        ("green", &mut p.green),
        ("yellow", &mut p.yellow),
        ("blue", &mut p.blue),
        ("magenta", &mut p.magenta),
        ("cyan", &mut p.cyan),
    ] {
        if let Some(v) = get(key) {
            *slot = v;
        }
    }
    p
}

thread_local! {
    static MODE: Cell<ThemeMode> = const { Cell::new(ThemeMode::Omarchy) };
    static PALETTE: RefCell<Option<Palette>> = const { RefCell::new(None) };
    static PROVIDER: RefCell<Option<gtk4::CssProvider>> = const { RefCell::new(None) };
}

/// Choose where the colours come from. Call `apply_to_display` and restyle terminals and
/// documents afterwards to make it visible.
pub fn set_mode(mode: ThemeMode) {
    MODE.with(|m| m.set(mode));
    let p = match mode {
        ThemeMode::Omarchy => load_palette(),
        ThemeMode::Dark => Palette::builtin_dark(),
        ThemeMode::Light => Palette::builtin_light(),
    };
    PALETTE.with(|c| *c.borrow_mut() = Some(p));
}

pub fn mode() -> ThemeMode {
    MODE.with(Cell::get)
}

pub fn palette() -> Palette {
    if PALETTE.with(|c| c.borrow().is_none()) {
        set_mode(mode());
    }
    PALETTE.with(|c| c.borrow().clone().unwrap_or_default())
}

/// The style sheet with the palette filled in.
pub fn stylesheet(p: &Palette) -> String {
    [
        ("{bg_dark}", &p.bg_dark),
        ("{bg_light}", &p.bg_light),
        ("{bg}", &p.bg),
        ("{fg_dim}", &p.fg_dim),
        ("{fg}", &p.fg),
        ("{accent}", &p.accent),
        ("{selection}", &p.selection),
        ("{muted}", &p.muted),
        ("{red}", &p.red),
        ("{green}", &p.green),
        ("{yellow}", &p.yellow),
        ("{blue}", &p.blue),
        ("{magenta}", &p.magenta),
        ("{cyan}", &p.cyan),
    ]
    .iter()
    .fold(TEMPLATE.to_owned(), |css, (key, value)| css.replace(key, value))
}

/// Load the style sheet for the whole application and tell GTK whether the theme is dark or light.
pub fn apply_to_display() {
    let p = palette();
    if let Some(settings) = gtk4::Settings::default() {
        settings.set_gtk_interface_color_scheme(if p.dark { gtk4::InterfaceColorScheme::Dark } else { gtk4::InterfaceColorScheme::Light });
    }
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&stylesheet(&p));
    if let Some(display) = gdk::Display::default() {
        if let Some(old) = PROVIDER.with(|c| c.borrow_mut().take()) {
            gtk4::style_context_remove_provider_for_display(&display, &old);
        }
        gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        PROVIDER.with(|c| *c.borrow_mut() = Some(provider));
    }
}

/// Colours for rendered markdown: the theme's background and accent, dark or light.
pub fn markdown_theme() -> launchdeck_markdown::Theme {
    let p = palette();
    let base = if p.dark { launchdeck_markdown::Theme::dark() } else { launchdeck_markdown::Theme::light() };
    launchdeck_markdown::Theme { page_background: p.bg, accent: Some(p.accent), ..base }
}

struct TerminalColors {
    fg: gdk::RGBA,
    bg: gdk::RGBA,
    cursor_bg: Option<gdk::RGBA>,
    cursor_fg: Option<gdk::RGBA>,
    sel_bg: Option<gdk::RGBA>,
    sel_fg: Option<gdk::RGBA>,
    palette: Vec<gdk::RGBA>,
}

/// Terminal colours: foot's theme file when present, otherwise derived from the palette.
fn terminal_colors() -> TerminalColors {
    let from_theme = if mode() == ThemeMode::Omarchy { from_foot_ini() } else { None };
    from_theme.unwrap_or_else(|| {
        let p = palette();
        let c = |s: &str| gdk::RGBA::parse(s).unwrap_or(gdk::RGBA::BLACK);
        let black = if p.dark { &p.bg_dark } else { &p.fg };
        let ansi = [black, &p.red, &p.green, &p.yellow, &p.blue, &p.magenta, &p.cyan, if p.dark { &p.fg } else { &p.bg_dark }];
        let mut palette: Vec<gdk::RGBA> = ansi.iter().map(|s| c(s)).collect();
        palette.extend(ansi.iter().map(|s| c(s)));
        TerminalColors { fg: c(&p.fg), bg: c(&p.bg), cursor_bg: Some(c(&p.fg)), cursor_fg: Some(c(&p.bg)), sel_bg: Some(c(&p.selection)), sel_fg: None, palette }
    })
}

fn from_foot_ini() -> Option<TerminalColors> {
    let text = std::fs::read_to_string(theme_dir()?.join("foot.ini")).ok()?;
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
    Some(TerminalColors {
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
    let home = std::env::var("HOME").ok()?;
    let text = std::fs::read_to_string(format!("{home}/.config/foot/foot.ini")).ok()?;
    let value = text.lines().find_map(|l| l.strip_prefix("font="))?;
    let (name, rest) = value.split_once(':').unwrap_or((value, ""));
    let size = rest.split(',').find_map(|p| p.strip_prefix("size=")).unwrap_or("10");
    Some(pango::FontDescription::from_string(&format!("{name} {size}")))
}

/// Style a terminal: theme colours and font, block cursor without blinking, padding, scrollback.
pub fn style_terminal(term: &Terminal) {
    term.set_scrollback_lines(10_000);
    term.set_cursor_shape(CursorShape::Block);
    term.set_cursor_blink_mode(CursorBlinkMode::Off);
    term.set_margin_top(PADDING);
    term.set_margin_bottom(PADDING);
    term.set_margin_start(PADDING);
    term.set_margin_end(PADDING);
    let c = terminal_colors();
    let palette: Vec<&gdk::RGBA> = c.palette.iter().collect();
    term.set_colors(Some(&c.fg), Some(&c.bg), &palette);
    term.set_color_cursor(c.cursor_bg.as_ref());
    term.set_color_cursor_foreground(c.cursor_fg.as_ref());
    term.set_color_highlight(c.sel_bg.as_ref());
    term.set_color_highlight_foreground(c.sel_fg.as_ref());
    if let Some(f) = font() {
        term.set_font(Some(&f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `{placeholder}` of the template is replaced (CSS blocks also use braces, so only
    /// `{lowercase_name}` is looked for).
    fn leftover_placeholders(css: &str) -> Vec<String> {
        let mut found = Vec::new();
        for (i, _) in css.match_indices('{') {
            let rest = &css[i + 1..];
            if let Some(end) = rest.find('}') {
                let name = &rest[..end];
                if !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                    found.push(name.to_owned());
                }
            }
        }
        found
    }

    #[test]
    fn the_stylesheet_has_no_unfilled_placeholders() {
        let css = stylesheet(&Palette::default());
        assert!(leftover_placeholders(&css).is_empty(), "{:?}", leftover_placeholders(&css));
        assert!(css.contains("#89b4fa"), "the accent is filled in");
    }

    #[test]
    fn the_template_contains_no_colour_values() {
        // all colours come from the palette: no #rgb, rgb() or rgba() literals in theme.css
        for line in TEMPLATE.lines() {
            let line = line.trim();
            assert!(!line.contains("rgb(") && !line.contains("rgba("), "colour function in theme.css: {line}");
            for (i, _) in line.match_indices('#') {
                let hex: String = line[i + 1..].chars().take_while(char::is_ascii_hexdigit).collect();
                assert!(!(3..=8).contains(&hex.len()) || hex.len() == 5 || hex.len() == 7, "hex colour in theme.css: {line}");
            }
        }
    }

    #[test]
    fn palette_keys_come_from_colors_toml() {
        let dir = std::env::temp_dir().join(format!("launchdeck-theme-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("colors.toml"), "mode = \"light\"\naccent = \"#112233\"\nbackground = \"not a colour\"\n").unwrap();
        // SAFETY: tests in this module run on one thread each and nothing else reads this variable
        unsafe { std::env::set_var("LAUNCHDECK_THEME_DIR", &dir) };
        let p = load_palette();
        unsafe { std::env::remove_var("LAUNCHDECK_THEME_DIR") };
        std::fs::remove_dir_all(&dir).ok();
        assert!(!p.dark);
        assert_eq!(p.accent, "#112233");
        assert_eq!(p.bg, Palette::default().bg, "an invalid colour keeps the default");
    }
}
