mod markdown_view;
mod project;
mod terminal;
mod theme;
mod ui;

use gtk4::prelude::*;
use gtk4::{gio, glib, Application};

const APP_ID: &str = "dev.launchdeck.Launchdeck";

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(ui::build);
    app.run_with_args::<&str>(&[])
}
