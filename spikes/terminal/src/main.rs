//! Throwaway spike (T-02): is the VTE widget good enough? See docs/tasks/T-02.
//! Keys: Ctrl+Shift+T new shell tab, Ctrl+Shift+N pop-out window, Ctrl+Shift+C/V copy/paste,
//! Ctrl+Shift+M print RSS. Env: SPIKE_NO_CLAUDE=1 makes tab 2 a shell. Arg 1: start directory.
use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Application, ApplicationWindow, EventControllerKey, Label, Notebook};
use vte4::{Format, PtyFlags, Terminal, TerminalExt, TerminalExtManual};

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

fn new_terminal(dir: &str, argv: &[&str], tag: &str) -> Terminal {
    let term = Terminal::new();
    term.set_scrollback_lines(10_000);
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
    let keys = EventControllerKey::new();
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
    add_tab(&nb, dir, &[&shell()], "shell");
    if title == "launchdeck-spike" {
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
