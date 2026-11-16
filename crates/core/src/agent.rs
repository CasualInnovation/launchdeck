//! Coding agents that can be started in a project's terminal tab (Claude Code, opencode, ...).
use crate::launch::command_exists;

/// An agent the "new tab" menu offers: a name for the tab and the command that starts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    /// The command as typed, possibly with arguments (`opencode --continue`).
    pub command: String,
}

/// The list used until the user changes it in the settings.
pub fn default_agents() -> Vec<Agent> {
    vec![Agent { name: "Claude Code".into(), command: "claude".into() }, Agent { name: "opencode".into(), command: "opencode".into() }]
}

/// Drop entries without a name or a command (half-typed rows) and trim the rest.
pub fn clean_agents(agents: Vec<Agent>) -> Vec<Agent> {
    agents
        .into_iter()
        .map(|a| Agent { name: a.name.trim().to_owned(), command: a.command.trim().to_owned() })
        .filter(|a| !a.name.is_empty() && !a.command.is_empty())
        .collect()
}

/// How to start an agent in a terminal.
#[derive(Debug, PartialEq, Eq)]
pub struct AgentLaunch {
    pub argv: Vec<String>,
    /// Set when the program was not found: the terminal shows this text and then a shell.
    pub notice: Option<String>,
}

/// The argv that runs `command` (the shell splits it into words, so arguments work). When its
/// program is not on `path_var`, the argv prints a notice and starts `shell` instead, so the
/// tab explains itself and stays usable.
pub fn agent_launch(command: &str, path_var: &str, shell: &str) -> AgentLaunch {
    let program = command.split_whitespace().next().unwrap_or("");
    let found = program.contains('/') && std::path::Path::new(program).is_file() || command_exists(program, path_var);
    if found {
        return AgentLaunch { argv: vec!["sh".into(), "-c".into(), "exec $0".into(), command.to_owned()], notice: None };
    }
    let notice = format!("`{program}` was not found on PATH. Install it, or change the command in Settings (Ctrl+Alt+S). This is a plain shell.");
    AgentLaunch { argv: vec!["sh".into(), "-c".into(), "printf '\\n  %s\\n\\n' \"$1\"; exec \"$0\"".into(), shell.to_owned(), notice.clone()], notice: Some(notice) }
}
