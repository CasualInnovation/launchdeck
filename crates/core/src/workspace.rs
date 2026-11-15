use std::path::{Path, PathBuf};

use crate::state::{ThemeMode, WindowState};

/// A project folder in the active list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: PathBuf,
}

impl Project {
    /// Display name: the folder name, or the whole path for `/`.
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

/// A pinned markdown file (any location).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub path: PathBuf,
}

/// What the user is working with right now: ordered pins, ordered active projects, the selected
/// project and the window size. Operations never touch the files they refer to: unloading a
/// project only removes it from this list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspace {
    pins: Vec<Pin>,
    projects: Vec<Project>,
    selected: Option<PathBuf>,
    pub window: Option<WindowState>,
    /// Colour theme setting (persisted with the rest of the state).
    pub theme: ThemeMode,
    /// Editor command chosen in the settings; `None` means use `$VISUAL` / `$EDITOR`.
    pub editor: Option<String>,
    /// Folder offered by "Add project" and used as the start folder of choosers; `None` means `~/Projects`.
    pub projects_root: Option<PathBuf>,
}

/// What `Workspace::open_path` did with a command-line argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// A folder: added to the active projects (or already there) and selected.
    Project { added: bool },
    /// A markdown file: pinned (or already pinned).
    Pin { added: bool },
    /// Neither: the reason, for a warning.
    Ignored(String),
}

/// Make a path absolute without touching the file system (no symlink resolution).
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    pub fn selected(&self) -> Option<&Project> {
        let sel = self.selected.as_ref()?;
        self.projects.iter().find(|p| &p.path == sel)
    }

    /// Pin a file. Returns false (and changes nothing) if it is already pinned.
    pub fn add_pin(&mut self, path: impl AsRef<Path>) -> bool {
        let path = absolute(path.as_ref());
        if self.pins.iter().any(|p| p.path == path) {
            return false;
        }
        self.pins.push(Pin { path });
        true
    }

    /// Unpin a file. Returns false if it was not pinned.
    pub fn remove_pin(&mut self, path: impl AsRef<Path>) -> bool {
        let path = absolute(path.as_ref());
        let before = self.pins.len();
        self.pins.retain(|p| p.path != path);
        self.pins.len() != before
    }

    /// Handle a path given on the command line: a folder becomes an active, selected project, a
    /// markdown file (`.md` or `.markdown`) becomes a pin, anything else is ignored.
    pub fn open_path(&mut self, path: impl AsRef<Path>) -> Opened {
        let path = absolute(path.as_ref());
        if path.is_dir() {
            let added = self.load_project(&path);
            self.select(&path);
            Opened::Project { added }
        } else if path.is_file() {
            let is_md = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
            if is_md {
                Opened::Pin { added: self.add_pin(&path) }
            } else {
                Opened::Ignored(format!("{} is not a folder or a markdown file", path.display()))
            }
        } else {
            Opened::Ignored(format!("{} does not exist", path.display()))
        }
    }

    /// Add a project to the active list (load). Returns false if it is already there. The first
    /// project added becomes the selected one.
    pub fn load_project(&mut self, path: impl AsRef<Path>) -> bool {
        let path = absolute(path.as_ref());
        if self.projects.iter().any(|p| p.path == path) {
            return false;
        }
        if self.selected.is_none() {
            self.selected = Some(path.clone());
        }
        self.projects.push(Project { path });
        true
    }

    /// Insert a project at `index` (clamped), used to reload a project at its old position.
    pub fn load_project_at(&mut self, path: impl AsRef<Path>, index: usize) -> bool {
        let path = absolute(path.as_ref());
        if !self.load_project(&path) {
            return false;
        }
        let last = self.projects.len() - 1;
        self.move_project(last, index.min(last));
        true
    }

    /// Remove a project from the active list (unload) and return its old position. Nothing on disk
    /// or in running processes is touched. If it was selected, the neighbouring project (the one
    /// that takes its place, else the previous one) is selected instead.
    pub fn unload_project(&mut self, path: impl AsRef<Path>) -> Option<usize> {
        let path = absolute(path.as_ref());
        let idx = self.projects.iter().position(|p| p.path == path)?;
        self.projects.remove(idx);
        if self.selected.as_deref() == Some(path.as_path()) {
            self.selected = self
                .projects
                .get(idx)
                .or_else(|| idx.checked_sub(1).and_then(|i| self.projects.get(i)))
                .map(|p| p.path.clone());
        }
        Some(idx)
    }

    /// Select an active project. Returns false if it is not in the active list.
    pub fn select(&mut self, path: impl AsRef<Path>) -> bool {
        let path = absolute(path.as_ref());
        if self.projects.iter().any(|p| p.path == path) {
            self.selected = Some(path);
            true
        } else {
            false
        }
    }

    /// Move a project from one position to another. Out-of-range indexes are ignored.
    pub fn move_project(&mut self, from: usize, to: usize) {
        if from < self.projects.len() && to < self.projects.len() {
            let p = self.projects.remove(from);
            self.projects.insert(to, p);
        }
    }

    /// Move a pin from one position to another. Out-of-range indexes are ignored.
    pub fn move_pin(&mut self, from: usize, to: usize) {
        if from < self.pins.len() && to < self.pins.len() {
            let p = self.pins.remove(from);
            self.pins.insert(to, p);
        }
    }

    pub(crate) fn from_parts(
        pins: Vec<PathBuf>,
        projects: Vec<PathBuf>,
        selected: Option<PathBuf>,
        window: Option<WindowState>,
    ) -> Self {
        let mut ws = Workspace { window, ..Workspace::default() };
        for p in pins {
            ws.add_pin(p);
        }
        for p in projects {
            ws.load_project(p);
        }
        // `load_project` selects the first project; an explicit (valid) choice overrides it.
        if let Some(sel) = selected {
            ws.select(sel);
        }
        ws
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        self.selected.as_deref()
    }
}
