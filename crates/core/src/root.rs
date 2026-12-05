//! The folder that holds the user's projects (offered by "Add project" and as the start folder of
//! file choosers). It is a setting; `~/Projects` is only the default.
use std::path::{Path, PathBuf};

/// The projects folder: `env_override` (`$LAUNCHDECK_PROJECTS_DIR`, for tests) wins, then the
/// user's `setting`, then `~/Projects` below `home`. An empty setting counts as unset.
pub fn resolve_projects_root(env_override: Option<&Path>, setting: Option<&Path>, home: Option<&Path>) -> PathBuf {
    let non_empty = |p: &&Path| !p.as_os_str().is_empty();
    env_override
        .filter(non_empty)
        .or(setting.filter(non_empty))
        .map(Path::to_path_buf)
        .or_else(|| home.map(|h| h.join("Projects")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Why `root` cannot be listed, in words for the user, or `None` when it can.
pub fn root_problem(root: &Path) -> Option<String> {
    match std::fs::metadata(root) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(format!("The projects folder {} does not exist.", root.display())),
        Err(e) => Some(format!("The projects folder {} cannot be read: {e}.", root.display())),
        Ok(m) if !m.is_dir() => Some(format!("{} is not a folder.", root.display())),
        Ok(_) => std::fs::read_dir(root).err().map(|e| format!("The projects folder {} cannot be read: {e}.", root.display())),
    }
}
