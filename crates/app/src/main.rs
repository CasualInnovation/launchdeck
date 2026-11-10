use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Label};

const APP_ID: &str = "dev.launchdeck.Launchdeck";

fn main() -> gtk4::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| {
        // Constructing these proves vte4 and webkit6 link and initialise.
        let _terminal = vte4::Terminal::new();
        let _webview = webkit6::WebView::new();
        eprintln!(
            "gtk {}.{}.{}",
            gtk4::major_version(),
            gtk4::minor_version(),
            gtk4::micro_version()
        );
        let window = ApplicationWindow::builder()
            .application(app)
            .title("launchdeck")
            .default_width(900)
            .default_height(600)
            .child(&Label::new(Some("launchdeck")))
            .build();
        window.present();
    });
    app.run()
}
