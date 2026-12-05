use std::path::{Path, PathBuf};

/// What to start in a project's terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// Start a new Claude Code session.
    New,
    /// Continue the most recent Claude Code session in the project directory.
    Continue,
    /// Show Claude Code's session picker.
    Resume,
    /// A plain interactive shell.
    Shell,
}

/// The argv for a terminal. `shell` is used for `Launch::Shell`.
pub fn terminal_command(launch: Launch, shell: &str) -> Vec<String> {
    match launch {
        Launch::New => vec!["claude".into()],
        Launch::Continue => vec!["claude".into(), "--continue".into()],
        Launch::Resume => vec!["claude".into(), "--resume".into()],
        Launch::Shell => vec![shell.into()],
    }
}

/// True if `name` is an executable file found in one of the directories of `path_var`
/// (a `PATH`-style string), used to fall back to a shell when `claude` is not installed.
pub fn command_exists(name: &str, path_var: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path_var).any(|dir| {
        let candidate = dir.join(name);
        Path::new(&candidate)
            .metadata()
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

/// `~/.claude/projects`, where Claude Code keeps one directory of session files per project.
pub fn claude_projects_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| Path::new(&h).join(".claude/projects"))
}

/// True if Claude Code has saved at least one session (`*.jsonl`) for this project directory.
/// Claude names the directory after the project path with every character other than a letter,
/// digit or `-` replaced by `-` (`/home/me/x` becomes `-home-me-x`). That layout is not a
/// documented interface, so this is only a hint: when it is wrong the caller starts a new
/// session instead of continuing one.
pub fn has_claude_session(project: &Path, projects_dir: &Path) -> bool {
    let name: String = project
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    std::fs::read_dir(projects_dir.join(name))
        .map(|rd| rd.flatten().any(|e| e.path().extension().is_some_and(|x| x == "jsonl")))
        .unwrap_or(false)
}

/// What to start for a project: continue its last Claude Code session if there is one, else a new
/// one, else (no `claude` on `path_var`) a plain shell.
pub fn default_launch(project: &Path, projects_dir: Option<&Path>, path_var: &str) -> Launch {
    if !command_exists("claude", path_var) {
        Launch::Shell
    } else if projects_dir.is_some_and(|d| has_claude_session(project, d)) {
        Launch::Continue
    } else {
        Launch::New
    }
}
