//! Toolkit-free workspace state: pinned markdown files, active projects, persistence and the
//! command used to start a terminal for a project. See docs/decisions/0007.
//!
//! The package is named `launchdeck-core` because a crate called `core` clashes with the standard
//! library's `core`.

mod agent;
mod create;
mod editor;
mod files;
mod filetype;
mod fuzzy;
mod git;
mod launch;
mod root;
mod state;
mod workspace;

pub use agent::{agent_launch, clean_agents, default_agents, Agent, AgentLaunch};
pub use create::{check_new_markdown, create_entry, create_markdown_file, markdown_target, validate_name, CreateError, EntryKind};
pub use editor::{editor_choice, installed_editors, resolve_editor, Editor, EditorChoice, EditorSource, KnownEditor, KNOWN_EDITORS};
pub use filetype::{file_kind, FileKind};
pub use files::{list_project_files, ProjectIgnore};
pub use fuzzy::{fuzzy_rank, fuzzy_score};
pub use git::{current_branch, git_dir, Branch};
pub use launch::{
    claude_projects_dir, command_exists, default_launch, has_claude_session, terminal_command, Launch,
};
pub use root::{resolve_projects_root, root_problem};
pub use state::{load, load_from, save, save_to, state_path, ThemeMode, WindowState};
pub use workspace::{Opened, Pin, Project, SortKey, Stamp, Workspace};
