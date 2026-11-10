use std::path::Path;

/// What to start in a project's terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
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
