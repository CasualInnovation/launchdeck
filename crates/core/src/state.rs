use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::agent::Agent;
use crate::workspace::{Stamp, Workspace};

/// Current version of the state file format.
const VERSION: u32 = 1;

/// Last window size, restored at start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub width: i32,
    pub height: i32,
}

/// Which colours the application uses: the current Omarchy theme, or a built-in dark or light one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Omarchy,
    Dark,
    Light,
}

/// When a project or pin was added and last used (`state.toml` has one table per entry).
#[derive(Serialize, Deserialize)]
struct StampEntry {
    path: PathBuf,
    #[serde(default)]
    added: u64,
    #[serde(default)]
    last_used: u64,
}

/// An agent in the settings (`[[agents]]` in `state.toml`).
#[derive(Serialize, Deserialize)]
struct AgentEntry {
    name: String,
    command: String,
}

/// On-disk shape of the state file (`state.toml`).
#[derive(Serialize, Deserialize)]
struct StateFile {
    version: u32,
    #[serde(default)]
    pins: Vec<PathBuf>,
    #[serde(default)]
    projects: Vec<PathBuf>,
    selected: Option<PathBuf>,
    window: Option<WindowState>,
    /// Added after version 1 shipped; files without it mean "follow Omarchy".
    #[serde(default)]
    theme: ThemeMode,
    #[serde(default)]
    editor: Option<String>,
    #[serde(default)]
    projects_root: Option<PathBuf>,
    #[serde(default)]
    stamps: Vec<StampEntry>,
    /// Absent: the default agents. Present (even empty): exactly this list.
    #[serde(default)]
    agents: Option<Vec<AgentEntry>>,
}

/// `$XDG_STATE_HOME/launchdeck/state.toml`, falling back to `~/.local/state/launchdeck/state.toml`.
pub fn state_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("launchdeck").join("state.toml")
}

/// Load the workspace from the default state path.
pub fn load() -> Workspace {
    load_from(&state_path())
}

/// Save the workspace to the default state path.
pub fn save(ws: &Workspace) -> std::io::Result<()> {
    save_to(&state_path(), ws)
}

/// Load a workspace. A missing file gives an empty workspace. A file that cannot be read, parsed
/// or has a newer version is copied to `<file>.corrupt` (so a hand-edited file is never lost), a
/// warning is logged, and an empty workspace is returned. Never panics.
pub fn load_from(path: &Path) -> Workspace {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Workspace::new(),
        Err(e) => {
            eprintln!("launchdeck: cannot read {}: {e}", path.display());
            return Workspace::new();
        }
    };
    match toml::from_str::<StateFile>(&text) {
        Ok(f) if f.version <= VERSION => {
            let mut ws = Workspace::from_parts(f.pins, f.projects, f.selected, f.window);
            ws.theme = f.theme;
            ws.editor = f.editor;
            ws.projects_root = f.projects_root;
            ws.agents = f.agents.map(|list| list.into_iter().map(|a| Agent { name: a.name, command: a.command }).collect());
            for e in f.stamps {
                ws.set_stamp(&e.path, Stamp { added: e.added, last_used: e.last_used });
            }
            ws
        }
        Ok(f) => {
            quarantine(path, &format!("unsupported version {} (this build understands {VERSION})", f.version));
            Workspace::new()
        }
        Err(e) => {
            quarantine(path, &e.to_string());
            Workspace::new()
        }
    }
}

fn quarantine(path: &Path, why: &str) {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".corrupt");
    let backup = PathBuf::from(backup);
    match fs::copy(path, &backup) {
        Ok(_) => eprintln!("launchdeck: ignoring {} ({why}); a copy is kept at {}", path.display(), backup.display()),
        Err(e) => eprintln!("launchdeck: ignoring {} ({why}); could not keep a copy: {e}", path.display()),
    }
}

/// Save atomically: write a temporary file in the same directory, flush it, then rename over the
/// target, so a crash never leaves a half-written state file.
pub fn save_to(path: &Path, ws: &Workspace) -> std::io::Result<()> {
    let file = StateFile {
        version: VERSION,
        pins: ws.pins().iter().map(|p| p.path.clone()).collect(),
        projects: ws.projects().iter().map(|p| p.path.clone()).collect(),
        selected: ws.selected_path().map(Path::to_path_buf),
        window: ws.window,
        theme: ws.theme,
        editor: ws.editor.clone(),
        projects_root: ws.projects_root.clone(),
        agents: ws.agents.as_ref().map(|list| list.iter().map(|a| AgentEntry { name: a.name.clone(), command: a.command.clone() }).collect()),
        stamps: ws.stamps_for_save().into_iter().map(|(path, s)| StampEntry { path, added: s.added, last_used: s.last_used }).collect(),
    };
    let text = toml::to_string_pretty(&file).map_err(std::io::Error::other)?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let mut tmp_name = path.file_name().unwrap_or_default().to_owned();
    tmp_name.push(format!(".tmp{}", std::process::id()));
    let tmp = dir.join(tmp_name);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}
