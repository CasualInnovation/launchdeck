//! usage: cargo run -p launchdeck-markdown --example render -- <in.md> <out.html> [light]
use std::path::Path;

use launchdeck_markdown::{render_file, Theme};

fn main() {
    let mut args = std::env::args().skip(1);
    let (input, output) = (args.next().expect("input.md"), args.next().expect("output.html"));
    let theme = if args.next().as_deref() == Some("light") { Theme::light() } else { Theme::dark() };
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let doc = render_file(Path::new(&input), &assets.canonicalize().unwrap(), &theme);
    std::fs::write(&output, doc.html).unwrap();
    eprintln!("wrote {output} (base {}, mermaid: {})", doc.base_uri, doc.has_mermaid);
}
