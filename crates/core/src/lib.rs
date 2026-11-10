//! Toolkit-free workspace state: pinned markdown files, active projects, persistence and the
//! command used to start a terminal for a project. See docs/decisions/0007.
//!
//! The package is named `launchdeck-core` because a crate called `core` clashes with the standard
//! library's `core`.

mod launch;
mod state;
mod workspace;

pub use launch::{command_exists, terminal_command, Launch};
pub use state::{load, load_from, save, save_to, state_path, WindowState};
pub use workspace::{Pin, Project, Workspace};
