use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::agent::{default_agents, Agent};
use crate::state::{ThemeMode, WindowState};

/// How a list is sorted when the user asks for it. Sorting rearranges the saved order once; the
/// order can then be adjusted by hand (the lists do not re-sort by themselves while you work).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    /// By name, case-insensitive.
    Alphabetical,
    /// Most recently entered project / opened pin first.
    LastUsed,
    /// Most recently added first.
    RecentlyAdded,
}

/// When a project or pin was added and last used, in seconds since the Unix epoch (0: unknown).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    pub added: u64,
    pub last_used: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn sort_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()).to_lowercase()
}

/// Sort `items` in place by `key`. The sort is stable, so equal items keep their current order;
/// a missing time (0) sorts last for the time-based keys.
fn sort_paths(items: &mut [PathBuf], key: SortKey, stamps: &HashMap<PathBuf, Stamp>) {
    let stamp = |p: &PathBuf| stamps.get(p).copied().unwrap_or_default();
    match key {
        SortKey::Alphabetical => items.sort_by(|a, b| sort_name(a).cmp(&sort_name(b)).then_with(|| a.cmp(b))),
        SortKey::LastUsed => items.sort_by_key(|p| std::cmp::Reverse(stamp(p).last_used)),
        SortKey::RecentlyAdded => items.sort_by_key(|p| std::cmp::Reverse(stamp(p).added)),
    }
}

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
    /// Agents offered by the new-tab menu; `None` means the defaults (`default_agents`).
    pub agents: Option<Vec<Agent>>,
    stamps: HashMap<PathBuf, Stamp>,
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

    /// The agents for the new-tab menu: the saved list, else the defaults.
    pub fn agent_list(&self) -> Vec<Agent> {
        self.agents.clone().unwrap_or_else(default_agents)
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
        self.stamps.entry(path.clone()).or_insert(Stamp { added: now(), last_used: 0 });
        self.pins.push(Pin { path });
        true
    }

    /// Unpin a file. Returns false if it was not pinned.
    pub fn remove_pin(&mut self, path: impl AsRef<Path>) -> bool {
        let path = absolute(path.as_ref());
        let before = self.pins.len();
        self.pins.retain(|p| p.path != path);
        self.stamps.remove(&path);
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
        self.stamps.entry(path.clone()).or_insert(Stamp { added: now(), last_used: 0 });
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
        self.stamps.remove(&path);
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

    /// When `path` (a project or pin) was added and last used.
    pub fn stamp(&self, path: impl AsRef<Path>) -> Stamp {
        self.stamps.get(&absolute(path.as_ref())).copied().unwrap_or_default()
    }

    pub fn set_stamp(&mut self, path: impl AsRef<Path>, stamp: Stamp) {
        self.stamps.insert(absolute(path.as_ref()), stamp);
    }

    /// Record that a project was entered or a pin opened just now.
    pub fn mark_used(&mut self, path: impl AsRef<Path>) {
        let path = absolute(path.as_ref());
        self.stamps.entry(path).or_default().last_used = now();
    }

    /// Rearrange the projects by `key` (once; see `SortKey`).
    pub fn sort_projects(&mut self, key: SortKey) {
        let mut paths: Vec<PathBuf> = self.projects.iter().map(|p| p.path.clone()).collect();
        sort_paths(&mut paths, key, &self.stamps);
        self.projects = paths.into_iter().map(|path| Project { path }).collect();
    }

    /// Rearrange the pins by `key` (once; see `SortKey`).
    pub fn sort_pins(&mut self, key: SortKey) {
        let mut paths: Vec<PathBuf> = self.pins.iter().map(|p| p.path.clone()).collect();
        sort_paths(&mut paths, key, &self.stamps);
        self.pins = paths.into_iter().map(|path| Pin { path }).collect();
    }

    /// Move a project to where another one is (drag and drop). Returns false if either is unknown.
    pub fn move_project_onto(&mut self, path: impl AsRef<Path>, target: impl AsRef<Path>) -> bool {
        let (path, target) = (absolute(path.as_ref()), absolute(target.as_ref()));
        let (Some(from), Some(to)) = (self.projects.iter().position(|p| p.path == path), self.projects.iter().position(|p| p.path == target)) else { return false };
        self.move_project(from, to);
        from != to
    }

    /// Move a pin to where another one is (drag and drop). Returns false if either is unknown.
    pub fn move_pin_onto(&mut self, path: impl AsRef<Path>, target: impl AsRef<Path>) -> bool {
        let (path, target) = (absolute(path.as_ref()), absolute(target.as_ref()));
        let (Some(from), Some(to)) = (self.pins.iter().position(|p| p.path == path), self.pins.iter().position(|p| p.path == target)) else { return false };
        self.move_pin(from, to);
        from != to
    }

    /// Move a project one step up (`-1`) or down (`1`) without wrapping. Returns false at the ends.
    pub fn shift_project(&mut self, path: impl AsRef<Path>, delta: isize) -> bool {
        let path = absolute(path.as_ref());
        let Some(from) = self.projects.iter().position(|p| p.path == path) else { return false };
        let Some(to) = from.checked_add_signed(delta).filter(|&t| t < self.projects.len()) else { return false };
        self.move_project(from, to);
        true
    }

    /// Move a pin one step up (`-1`) or down (`1`) without wrapping. Returns false at the ends.
    pub fn shift_pin(&mut self, path: impl AsRef<Path>, delta: isize) -> bool {
        let path = absolute(path.as_ref());
        let Some(from) = self.pins.iter().position(|p| p.path == path) else { return false };
        let Some(to) = from.checked_add_signed(delta).filter(|&t| t < self.pins.len()) else { return false };
        self.move_pin(from, to);
        true
    }

    /// Stamps of the projects and pins that exist, for saving.
    pub(crate) fn stamps_for_save(&self) -> Vec<(PathBuf, Stamp)> {
        let mut v: Vec<(PathBuf, Stamp)> = self
            .projects
            .iter()
            .map(|p| &p.path)
            .chain(self.pins.iter().map(|p| &p.path))
            .filter_map(|p| self.stamps.get(p).map(|s| (p.clone(), *s)))
            .collect();
        v.dedup_by(|a, b| a.0 == b.0);
        v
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
