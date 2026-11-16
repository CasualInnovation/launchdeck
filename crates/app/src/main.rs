mod dialogs;
mod icons;
mod markdown_view;
mod menu;
mod project;
mod settings;
mod terminal;
mod timing;
mod tree;
mod theme;
mod ui;

use gtk4::prelude::*;
use gtk4::{gio, glib, Application};

const APP_ID: &str = "dev.launchdeck.Launchdeck";

fn main() -> glib::ExitCode {
    timing::start();
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    // `launchdeck <folder|file.md>...` adds projects and pins; GTK itself gets no arguments
    let args: Vec<String> = std::env::args().skip(1).collect();
    app.connect_activate(move |app| ui::build(app, &args));
    app.run_with_args::<&str>(&[])
}
