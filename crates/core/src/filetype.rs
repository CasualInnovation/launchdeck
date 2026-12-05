//! What kind of file a name is, for the icon shown next to it (tree, quick-open, pins).
use std::path::Path;

/// A kind of file with its own icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Markdown,
    C,
    Cpp,
    Rust,
    Lua,
    Python,
    JavaScript,
    TypeScript,
    Shell,
    Json,
    Toml,
    Yaml,
    Html,
    Css,
    Make,
    Git,
    Image,
    Text,
    /// Anything else.
    Generic,
}

/// The kind of the file called `name` (a file name or a path; only the last part counts). Names
/// without a known extension are `Generic`, and the match ignores case.
pub fn file_kind(name: &str) -> FileKind {
    let path = Path::new(name);
    let file = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    match file.as_str() {
        "makefile" | "gnumakefile" => return FileKind::Make,
        ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitkeep" => return FileKind::Git,
        "readme" | "license" | "copying" | "authors" | "notice" => return FileKind::Text,
        _ => {}
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "md" | "markdown" => FileKind::Markdown,
        "c" | "h" => FileKind::C,
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => FileKind::Cpp,
        "rs" => FileKind::Rust,
        "lua" => FileKind::Lua,
        "py" | "pyi" => FileKind::Python,
        "js" | "mjs" | "cjs" | "jsx" => FileKind::JavaScript,
        "ts" | "tsx" => FileKind::TypeScript,
        "sh" | "bash" | "zsh" | "fish" => FileKind::Shell,
        "json" | "jsonc" => FileKind::Json,
        "toml" => FileKind::Toml,
        "yml" | "yaml" => FileKind::Yaml,
        "html" | "htm" => FileKind::Html,
        "css" | "scss" => FileKind::Css,
        "mk" => FileKind::Make,
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "bmp" | "ico" => FileKind::Image,
        "txt" | "log" | "text" => FileKind::Text,
        _ => FileKind::Generic,
    }
}
