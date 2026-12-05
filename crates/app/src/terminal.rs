//! `TerminalView`: the only place that knows about the VTE widget (docs/decisions/0002). Everything
//! else asks for a terminal that runs a command in a directory and keeps the widget alive.
use gtk4::prelude::*;
use gtk4::{gio, glib};
use vte4::{Format, PtyFlags, Terminal, TerminalExt, TerminalExtManual};

use crate::theme;

#[derive(Clone)]
pub struct TerminalView {
    term: Terminal,
}

impl TerminalView {
    /// A terminal running `argv` in `dir`. When the child exits, `on_exit` runs once (the project
    /// view uses it to start a shell so the tab stays usable).
    pub fn spawn(dir: &str, argv: &[String], on_exit: impl Fn(&TerminalView) + 'static) -> Self {
        let term = Terminal::new();
        term.set_hexpand(true);
        term.set_vexpand(true);
        theme::style_terminal(&term);
        let view = TerminalView { term };
        if crate::timing::enabled() {
            let first = std::rc::Rc::new(std::cell::Cell::new(true));
            view.term.connect_contents_changed(move |_| {
                if first.replace(false) {
                    crate::timing::mark("first terminal output");
                }
            });
        }
        view.run(dir, argv);
        let again = view.clone();
        view.term.connect_child_exited(move |_, _| on_exit(&again));
        view
    }

    /// Start `argv` in the terminal (also used to restart something in the same widget).
    pub fn run(&self, dir: &str, argv: &[String]) {
        let mut env: Vec<String> = std::env::vars().map(|(k, v)| format!("{k}={v}")).collect();
        env.retain(|e| !e.starts_with("TERM=") && !e.starts_with("COLORTERM="));
        env.push("TERM=xterm-256color".into());
        env.push("COLORTERM=truecolor".into());
        let env: Vec<&str> = env.iter().map(String::as_str).collect();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        self.term.spawn_async(
            PtyFlags::DEFAULT,
            Some(dir),
            &argv,
            &env,
            glib::SpawnFlags::SEARCH_PATH,
            || {},
            -1,
            gio::Cancellable::NONE,
            |res| {
                if let Err(e) = res {
                    eprintln!("launchdeck: cannot start terminal command: {e}");
                }
            },
        );
    }

    /// Wrap an existing terminal widget (used to reach the terminal of the current tab).
    pub fn from_widget(term: Terminal) -> Self {
        TerminalView { term }
    }

    pub fn widget(&self) -> &Terminal {
        &self.term
    }

    /// Type `text` into the terminal as if the user had.
    pub fn send(&self, text: &str) {
        self.term.feed_child(text.as_bytes());
    }

    pub fn copy(&self) {
        self.term.copy_clipboard_format(Format::Text);
    }

    pub fn paste(&self) {
        self.term.paste_clipboard();
    }
}

/// The user's login shell.
pub fn shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())
}
