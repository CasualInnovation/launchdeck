//! Throwaway spike (T-02): is the VTE widget good enough? See docs/tasks/T-02.
//! Keys: Ctrl+Shift+T new shell tab, Ctrl+Shift+N pop-out window, Ctrl+Shift+C/V copy/paste,
//! Ctrl+Shift+M print RSS. Env: SPIKE_NO_CLAUDE=1 makes tab 2 a shell. Arg 1: start directory.
use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Application, ApplicationWindow, EventControllerKey, Label, Notebook};
use vte4::{CursorBlinkMode, CursorShape, Format, PtyFlags, Terminal, TerminalExt, TerminalExtManual};

static START: OnceLock<Instant> = OnceLock::new();

fn ms() -> u128 {
    START.get().map_or(0, |s| s.elapsed().as_millis())
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(0)
}


/// Omarchy theme as foot sees it: ~/.local/state/omarchy/current/theme/foot.ini plus the font
/// from ~/.config/foot/foot.ini. Falls back to VTE defaults when a file is missing.
struct Theme {
    fg: gdk::RGBA,
    bg: gdk::RGBA,
    cursor_bg: Option<gdk::RGBA>,
    cursor_fg: Option<gdk::RGBA>,
    sel_bg: Option<gdk::RGBA>,
    sel_fg: Option<gdk::RGBA>,
    palette: Vec<gdk::RGBA>,
    font: Option<String>,
}

fn theme() -> Option<Theme> {
    let home = std::env::var("HOME").ok()?;
    let colors = std::fs::read_to_string(format!("{home}/.local/state/omarchy/current/theme/foot.ini")).ok()?;
    let rgba = |v: &str| gdk::RGBA::parse(format!("#{}", v.trim())).ok();
    let get = |key: &str| {
        colors.lines().find_map(|l| l.trim().strip_prefix(&format!("{key}=")).map(str::to_owned))
    };
    let mut palette = Vec::new();
    for prefix in ["regular", "bright"] {
        for i in 0..8 {
            palette.push(rgba(&get(&format!("{prefix}{i}"))?)?);
        }
    }
    let mut cur = get("cursor").unwrap_or_default();
    let cursor_fg = rgba(cur.split_whitespace().next().unwrap_or(""));
    let cursor_bg = rgba(cur.split_whitespace().nth(1).unwrap_or(""));
    cur.clear();
    let font = std::fs::read_to_string(format!("{home}/.config/foot/foot.ini")).ok().and_then(|c| {
        let f = c.lines().find_map(|l| l.strip_prefix("font="))?.to_owned();
        let (name, rest) = f.split_once(':').unwrap_or((&f, ""));
        let size = rest.split(',').find_map(|p| p.strip_prefix("size=")).unwrap_or("10");
        Some(format!("{name} {size}"))
    });
    Some(Theme {
        fg: rgba(&get("foreground")?)?,
        bg: rgba(&get("background")?)?,
        cursor_bg,
        cursor_fg,
        sel_bg: get("selection-background").and_then(|v| rgba(&v)),
        sel_fg: get("selection-foreground").and_then(|v| rgba(&v)),
        palette,
        font,
    })
}

fn apply_theme(term: &Terminal) {
    term.set_cursor_shape(CursorShape::Block);
    term.set_cursor_blink_mode(CursorBlinkMode::Off);
    if std::env::var("SPIKE_NO_MARGIN").is_err() {
        term.set_margin_top(14);
        term.set_margin_bottom(14);
        term.set_margin_start(14);
        term.set_margin_end(14);
    }
    let Some(t) = theme() else { return };
    let pal: Vec<&gdk::RGBA> = t.palette.iter().collect();
    term.set_colors(Some(&t.fg), Some(&t.bg), &pal);
    term.set_color_cursor(t.cursor_bg.as_ref());
    term.set_color_cursor_foreground(t.cursor_fg.as_ref());
    term.set_color_highlight(t.sel_bg.as_ref());
    term.set_color_highlight_foreground(t.sel_fg.as_ref());
    if let Some(f) = &t.font {
        term.set_font(Some(&gtk4::pango::FontDescription::from_string(f)));
    }
}

fn apply_css() {
    let Some(t) = theme() else { return };
    let css = format!(
        "window, notebook, notebook > stack {{ background: {bg}; color: {fg}; }} \
         notebook > header {{ background: {bg}; }} notebook > header tab {{ color: {fg}; }}",
        bg = t.bg,
        fg = t.fg
    );
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&css);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn new_terminal(dir: &str, argv: &[&str], tag: &str) -> Terminal {
    let term = Terminal::new();
    term.set_scrollback_lines(10_000);
    apply_theme(&term);
    term.set_hexpand(true);
    term.set_vexpand(true);
    let mut env: Vec<String> = std::env::vars().map(|(k, v)| format!("{k}={v}")).collect();
    env.retain(|e| !e.starts_with("TERM=") && !e.starts_with("COLORTERM="));
    env.push("TERM=xterm-256color".into());
    env.push("COLORTERM=truecolor".into());
    let env_refs: Vec<&str> = env.iter().map(String::as_str).collect();
    let tag_spawn = tag.to_owned();
    term.spawn_async(
        PtyFlags::DEFAULT,
        Some(dir),
        argv,
        &env_refs,
        glib::SpawnFlags::SEARCH_PATH,
        || {},
        -1,
        gio::Cancellable::NONE,
        move |res| eprintln!("[{:>5} ms] {tag_spawn}: spawn {:?}", ms(), res.map(|p| p.0)),
    );
    let first = Rc::new(Cell::new(true));
    let tag_draw = tag.to_owned();
    term.connect_contents_changed(move |_| {
        if first.replace(false) {
            eprintln!("[{:>5} ms] {tag_draw}: first output", ms());
        }
    });
    term
}

fn shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())
}

fn add_tab(nb: &Notebook, dir: &str, argv: &[&str], name: &str) {
    let term = new_terminal(dir, argv, name);
    let page = nb.append_page(&term, Some(&Label::new(Some(name))));
    nb.set_current_page(Some(page));
    term.grab_focus();
}

fn current_terminal(nb: &Notebook) -> Option<Terminal> {
    nb.nth_page(nb.current_page()).and_downcast::<Terminal>()
}

fn attach_keys(win: &ApplicationWindow, nb: &Notebook, app: &Application, dir: &str) {
    // Capture phase: the terminal widget would otherwise consume Ctrl+Shift+C/N and send them to the PTY.
    let keys = EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let (nb, app, dir) = (nb.clone(), app.clone(), dir.to_owned());
    keys.connect_key_pressed(move |_, key, _, state| {
        let want = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        if !state.contains(want) {
            return glib::Propagation::Proceed;
        }
        match key.to_lower() {
            gdk::Key::t => add_tab(&nb, &dir, &[&shell()], "shell"),
            gdk::Key::n => open_window(&app, &dir, "pop-out"),
            gdk::Key::c => {
                if let Some(t) = current_terminal(&nb) {
                    t.copy_clipboard_format(Format::Text);
                }
            }
            gdk::Key::v => {
                if let Some(t) = current_terminal(&nb) {
                    t.paste_clipboard();
                }
            }
            gdk::Key::m => eprintln!("[{:>5} ms] RSS {} kB", ms(), rss_kb()),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    win.add_controller(keys);
}

fn open_window(app: &Application, dir: &str, title: &str) {
    let nb = Notebook::new();
    let win = ApplicationWindow::builder()
        .application(app)
        .title(title)
        .default_width(900)
        .default_height(600)
        .child(&nb)
        .build();
    match std::env::var("SPIKE_CMD") {
        Ok(cmd) if title == "launchdeck-spike" => add_tab(&nb, dir, &["bash", "-c", &cmd], "cmd"),
        _ => add_tab(&nb, dir, &[&shell()], "shell"),
    }
    if title == "launchdeck-spike" && std::env::var("SPIKE_CMD").is_err() {
        let claude = std::env::var("SPIKE_NO_CLAUDE").is_err();
        let argv: Vec<String> = if claude { vec!["claude".into()] } else { vec![shell()] };
        let argv_refs: Vec<&str> = argv.iter().map(String::as_str).collect();
        add_tab(&nb, dir, &argv_refs, if claude { "claude" } else { "shell 2" });
    }
    attach_keys(&win, &nb, app, dir);
    win.present();
    eprintln!("[{:>5} ms] window presented, RSS {} kB", ms(), rss_kb());
}

fn main() -> glib::ExitCode {
    START.set(Instant::now()).ok();
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| std::env::current_dir().unwrap().display().to_string());
    let app = Application::builder()
        .application_id("dev.launchdeck.SpikeTerminal")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        apply_css();
        open_window(app, &dir, "launchdeck-spike");
        if std::env::var("SPIKE_AUTOPOP").is_ok() {
            let (app, dir) = (app.clone(), dir.clone());
            glib::timeout_add_local_once(std::time::Duration::from_secs(1), move || {
                open_window(&app, &dir, "pop-out")
            });
        }
    });
    app.run_with_args::<&str>(&[])
}
