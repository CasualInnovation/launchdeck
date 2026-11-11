//! Which editor "Edit" runs, where that choice came from, and how to ask it to quit.
//! Precedence: the setting in the app, then `$VISUAL`, then `$EDITOR`, then `nano`.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorSource {
    Setting,
    Visual,
    Editor,
    /// Nothing set anywhere.
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// The command as the user wrote it, possibly with arguments (`nvim -u NONE`).
    pub command: String,
    pub source: EditorSource,
}

impl Editor {
    /// Where the choice came from, for the settings view.
    pub fn describe(&self) -> String {
        let from = match self.source {
            EditorSource::Setting => "set here",
            EditorSource::Visual => "from $VISUAL",
            EditorSource::Editor => "from $EDITOR",
            EditorSource::Default => "default: neither $VISUAL nor $EDITOR is set",
        };
        format!("In use: {} ({from})", self.command)
    }

    /// The command to run: known graphical editors get the flag that makes them wait until the
    /// file is closed (otherwise they return at once and the tab would close under the window).
    pub fn run_command(&self) -> String {
        let program = effective_program(&self.command, omarchy_state_dir().as_deref());
        let flag = match program.as_str() {
            "code" | "codium" | "code-oss" | "cursor" | "zed" | "subl" | "gedit" | "gnome-text-editor" => "--wait",
            _ => return self.command.clone(),
        };
        if self.command.split_whitespace().any(|w| w == flag || w == "-w") {
            self.command.clone()
        } else {
            format!("{} {flag}", self.command)
        }
    }

    /// Keys that make this editor quit, letting it ask about unsaved changes itself. `None` for
    /// editors without a known sequence (graphical ones, or unknown).
    pub fn quit_keys(&self) -> Option<&'static str> {
        self.quit_keys_in(omarchy_state_dir().as_deref())
    }

    fn quit_keys_in(&self, omarchy_state: Option<&Path>) -> Option<&'static str> {
        match effective_program(&self.command, omarchy_state).as_str() {
            "nvim" | "vim" | "vi" | "hx" | "helix" => Some("\x1b:q\r"), // Esc, then :q
            "nano" => Some("\x18"),                                     // Ctrl+X
            "micro" => Some("\x11"),                                    // Ctrl+Q
            _ => None,
        }
    }
}

/// The first word of a command without its directory: `/usr/bin/nvim -u x` gives `nvim`.
fn program_name(command: &str) -> &str {
    command.split_whitespace().next().and_then(|w| w.rsplit('/').next()).unwrap_or("")
}

fn omarchy_state_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state/omarchy"))
}

/// The editor that actually runs. Omarchy's `omarchy-launch-editor` is a wrapper that starts the
/// editor chosen in `<omarchy state>/defaults/editor` (nvim when none is set), so that one is
/// what counts.
fn effective_program(command: &str, omarchy_state: Option<&Path>) -> String {
    let program = program_name(command);
    if program != "omarchy-launch-editor" {
        return program.to_owned();
    }
    let chosen = omarchy_state.and_then(|d| std::fs::read_to_string(d.join("defaults/editor")).ok());
    chosen.as_deref().map(program_name).filter(|p| !p.is_empty()).unwrap_or("nvim").to_owned()
}

/// Pick the editor. Blank values count as not set.
pub fn resolve_editor(setting: Option<&str>, visual: Option<&str>, editor: Option<&str>) -> Editor {
    let pick = |v: Option<&str>| v.map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned);
    if let Some(command) = pick(setting) {
        return Editor { command, source: EditorSource::Setting };
    }
    if let Some(command) = pick(visual) {
        return Editor { command, source: EditorSource::Visual };
    }
    if let Some(command) = pick(editor) {
        return Editor { command, source: EditorSource::Editor };
    }
    Editor { command: "nano".into(), source: EditorSource::Default }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_omarchy_wrapper_counts_as_the_editor_it_starts() {
        let dir = std::env::temp_dir().join(format!("launchdeck-omarchy-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("defaults")).unwrap();
        let wrapper = Editor { command: "omarchy-launch-editor --inline".into(), source: EditorSource::Editor };
        assert_eq!(wrapper.quit_keys_in(Some(&dir)), Some("\x1b:q\r"), "no default file: nvim");
        std::fs::write(dir.join("defaults/editor"), "micro\n").unwrap();
        assert_eq!(wrapper.quit_keys_in(Some(&dir)), Some("\x11"));
        std::fs::write(dir.join("defaults/editor"), "code\n").unwrap();
        assert_eq!(wrapper.quit_keys_in(Some(&dir)), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
