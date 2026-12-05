use std::path::{Path, PathBuf};

/// The checked-out state of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Branch {
    /// On a branch, for example `main` or `feature/x`.
    Named(String),
    /// Detached HEAD, with the abbreviated commit id.
    Detached(String),
}

impl Branch {
    pub fn label(&self) -> String {
        match self {
            Branch::Named(n) => n.clone(),
            Branch::Detached(sha) => format!("detached at {sha}"),
        }
    }
}

/// The directory holding this repository's `HEAD`: `<project>/.git`, or, for a worktree or
/// submodule where `.git` is a file containing `gitdir: <path>`, the directory it points to.
/// `None` when the folder is not a git checkout.
pub fn git_dir(project: &Path) -> Option<PathBuf> {
    let dot_git = project.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let text = std::fs::read_to_string(&dot_git).ok()?;
    let target = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
    let target = Path::new(target);
    Some(if target.is_absolute() { target.to_path_buf() } else { project.join(target) })
}

/// Read the current branch from `HEAD` without running git. Handles worktrees (`.git` file) and a
/// detached HEAD. `None` for a non-repository, a missing or unreadable `HEAD`, or unknown content.
pub fn current_branch(project: &Path) -> Option<Branch> {
    let head = std::fs::read_to_string(git_dir(project)?.join("HEAD")).ok()?;
    let head = head.trim();
    if let Some(r) = head.strip_prefix("ref:") {
        let r = r.trim();
        return Some(Branch::Named(r.strip_prefix("refs/heads/").unwrap_or(r).to_owned()));
    }
    (head.len() >= 7 && head.chars().all(|c| c.is_ascii_hexdigit())).then(|| Branch::Detached(head[..7].to_owned()))
}


