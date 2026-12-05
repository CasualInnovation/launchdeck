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

    /// The program that actually runs, without directory or arguments (`nvim` for
    /// `omarchy-launch-editor --inline` when Omarchy's default editor is nvim).
    pub fn program(&self) -> String {
        effective_program(&self.command, omarchy_state_dir().as_deref())
    }

    /// True for editors that open their own window instead of using the terminal tab.
    pub fn is_graphical(&self) -> bool {
        GRAPHICAL_PROGRAMS.contains(&self.program().as_str())
    }

    /// The command to run: known graphical editors get the flag that makes them wait until the
    /// file is closed (otherwise they return at once and the tab would close under the window).
    pub fn run_command(&self) -> String {
        let program = effective_program(&self.command, omarchy_state_dir().as_deref());
        if !GRAPHICAL_PROGRAMS.contains(&program.as_str()) {
            return self.command.clone();
        }
        let flag = "--wait";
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

/// Graphical editors: they open a window and need `--wait` to keep the tab until the file is closed.
const GRAPHICAL_PROGRAMS: &[&str] = &["code", "codium", "code-oss", "cursor", "zed", "subl", "gedit", "gnome-text-editor"];

/// An editor the settings can offer.
#[derive(Debug, PartialEq, Eq)]
pub struct KnownEditor {
    pub label: &'static str,
    /// The command that is run (and saved as the setting), possibly with arguments.
    pub command: &'static str,
}

/// Editors the selector looks for on `PATH`, terminal ones first. Terminal editors without a known
/// quit sequence (emacs, kakoune) still work: closing their tab asks for confirmation instead.
/// Graphical ones get `--wait` where they need it (see `Editor::run_command`).
pub const KNOWN_EDITORS: &[KnownEditor] = &[
    KnownEditor { label: "Neovim", command: "nvim" },
    KnownEditor { label: "Vim", command: "vim" },
    KnownEditor { label: "Vi", command: "vi" },
    KnownEditor { label: "Helix", command: "hx" },
    KnownEditor { label: "Helix", command: "helix" },
    KnownEditor { label: "Nano", command: "nano" },
    KnownEditor { label: "Micro", command: "micro" },
    KnownEditor { label: "Kakoune", command: "kak" },
    KnownEditor { label: "Emacs (terminal)", command: "emacs -nw" },
    KnownEditor { label: "VS Code", command: "code" },
    KnownEditor { label: "VSCodium", command: "codium" },
    KnownEditor { label: "Cursor", command: "cursor" },
    KnownEditor { label: "Zed", command: "zed" },
    KnownEditor { label: "Sublime Text", command: "subl" },
    KnownEditor { label: "GNOME Text Editor", command: "gnome-text-editor" },
    KnownEditor { label: "Gedit", command: "gedit" },
];

/// The known editors whose program is found in `path_var` (a `PATH`-style string), in list order.
pub fn installed_editors(path_var: &str) -> Vec<&'static KnownEditor> {
    KNOWN_EDITORS.iter().filter(|e| crate::launch::command_exists(program_name(e.command), path_var)).collect()
}

/// What the selector shows for the saved setting.
#[derive(Debug, PartialEq, Eq)]
pub enum EditorChoice {
    /// No setting: whatever `$VISUAL` / `$EDITOR` says.
    Default,
    /// Index into the list of installed editors given to `editor_choice`.
    Installed(usize),
    /// A command that is not in the list (typed by hand earlier).
    Custom(String),
}

/// Map the saved setting to a selector entry. A blank setting is the default; a command that is
/// not installed or not known stays as `Custom` so it is neither lost nor silently replaced.
pub fn editor_choice(setting: Option<&str>, installed: &[&KnownEditor]) -> EditorChoice {
    let Some(command) = setting.map(str::trim).filter(|c| !c.is_empty()) else { return EditorChoice::Default };
    match installed.iter().position(|e| e.command == command) {
        Some(i) => EditorChoice::Installed(i),
        None => EditorChoice::Custom(command.to_owned()),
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
