//! Which files of a project the sidebar tree and quick-open show: everything except `.git`,
//! build output and dependency folders, and what the project's `.gitignore` files exclude.
use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::WalkBuilder;

/// Names that are never shown, whatever the `.gitignore` says.
const ALWAYS_HIDDEN: &[&str] = &[".git", "node_modules", "target", ".direnv", "__pycache__"];

/// Decides whether a path inside a project is hidden from the tree. Built from the project's root
/// `.gitignore` and `.git/info/exclude`; nested `.gitignore` files are honoured by
/// `list_project_files` (the quick-open index) but not by this matcher.
pub struct ProjectIgnore {
    root: PathBuf,
    matcher: Gitignore,
}

impl ProjectIgnore {
    pub fn new(root: &Path) -> Self {
        let mut b = GitignoreBuilder::new(root);
        let _ = b.add(root.join(".gitignore"));
        let _ = b.add(root.join(".git/info/exclude"));
        let matcher = b.build().unwrap_or_else(|_| Gitignore::empty());
        ProjectIgnore { root: root.to_path_buf(), matcher }
    }

    /// True if `path` (absolute, inside the project) should not be shown.
    pub fn is_hidden(&self, path: &Path, is_dir: bool) -> bool {
        if path.file_name().is_some_and(|n| ALWAYS_HIDDEN.iter().any(|h| n == *h)) {
            return true;
        }
        let Ok(rel) = path.strip_prefix(&self.root) else { return false };
        self.matcher.matched_path_or_any_parents(rel, is_dir).is_ignore()
    }
}

/// Files of the project as paths relative to `root`, sorted, for the quick-open index: honours
/// nested `.gitignore` files and the built-in hidden names, never follows symlinks, and stops at
/// `limit` entries (so a huge folder cannot stall the app).
pub fn list_project_files(root: &Path, limit: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(false) // dotfiles such as `.claude/` and `.github/` are shown
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .require_git(false) // honour .gitignore even outside a repository
        .parents(false)
        .follow_links(false)
        .filter_entry(|e| !e.file_name().to_str().is_some_and(|n| ALWAYS_HIDDEN.contains(&n)))
        .build();
    for entry in walker.flatten() {
        if out.len() >= limit {
            break;
        }
        if entry.file_type().is_some_and(|t| t.is_file()) {
            if let Ok(rel) = entry.path().strip_prefix(root) {
                out.push(rel.to_path_buf());
            }
        }
    }
    out.sort();
    out
}
