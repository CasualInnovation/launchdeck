//! Creating files and folders inside a project (the sidebar's "New file" / "New folder").
use std::fmt;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Folder,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CreateError {
    Empty,
    /// Absolute path, `..`, or an empty component such as `a//b`.
    NotRelative,
    Exists,
    Io(String),
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateError::Empty => write!(f, "Enter a name."),
            CreateError::NotRelative => write!(f, "Use a name inside this folder (no leading / and no ..)."),
            CreateError::Exists => write!(f, "That already exists."),
            CreateError::Io(e) => write!(f, "{e}"),
        }
    }
}

/// Check `name` without touching the disk: the path it would create below `parent`. A name may
/// contain `/` to create missing folders on the way (`docs/new.md`).
pub fn validate_name(parent: &Path, name: &str) -> Result<PathBuf, CreateError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CreateError::Empty);
    }
    let rel = Path::new(name.trim_end_matches('/'));
    let plain = rel.components().all(|c| matches!(c, Component::Normal(_))) && !name.contains("//");
    if !plain || rel.as_os_str().is_empty() {
        return Err(CreateError::NotRelative);
    }
    let target = parent.join(rel);
    if target.exists() {
        return Err(CreateError::Exists);
    }
    Ok(target)
}

/// Create an empty file or a folder named `name` below `parent` and return its path.
pub fn create_entry(parent: &Path, name: &str, kind: EntryKind) -> Result<PathBuf, CreateError> {
    let target = validate_name(parent, name)?;
    let io = |e: std::io::Error| CreateError::Io(e.to_string());
    match kind {
        EntryKind::Folder => std::fs::create_dir_all(&target).map_err(io)?,
        EntryKind::File => {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir).map_err(io)?;
            }
            // create_new: never truncate a file that appeared since validation
            std::fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(io)?;
        }
    }
    Ok(target)
}

/// Where a new markdown file chosen at `path` ends up: a name without an extension gets `.md`.
pub fn markdown_target(path: &Path) -> PathBuf {
    if path.extension().is_some() {
        path.to_path_buf()
    } else {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".md");
        path.with_file_name(name)
    }
}

/// Check, without touching the disk, where a new markdown file called `name` in `folder` would go
/// (`.md` added when the name has no extension). A name may contain `/` to put the file in
/// folders that do not exist yet.
pub fn check_new_markdown(folder: &Path, name: &str) -> Result<PathBuf, CreateError> {
    let name = name.trim();
    if name.is_empty() || name.ends_with('/') {
        return Err(CreateError::Empty);
    }
    let rel = Path::new(name);
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) || name.contains("//") || !folder.is_absolute() || folder.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(CreateError::NotRelative);
    }
    let target = markdown_target(&folder.join(rel));
    if target.exists() {
        return Err(CreateError::Exists);
    }
    Ok(target)
}

/// Create an empty markdown file at the absolute `path` (pinning a file that does not exist yet).
/// Missing parent folders are created. Nothing is touched when the file already exists.
pub fn create_markdown_file(path: &Path) -> Result<PathBuf, CreateError> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return Err(CreateError::Empty);
    };
    let target = check_new_markdown(parent, name)?;
    create_entry(parent, &target.file_name().unwrap_or_default().to_string_lossy(), EntryKind::File)
}
