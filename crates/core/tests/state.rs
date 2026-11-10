use std::fs;
use std::path::PathBuf;

use launchdeck_core::{
    command_exists, load_from, save_to, terminal_command, Launch, WindowState, Workspace,
};

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn sample() -> Workspace {
    let mut ws = Workspace::new();
    ws.add_pin("/notes/a.md");
    ws.add_pin("/notes/b.md");
    ws.load_project("/work/one");
    ws.load_project("/work/two");
    ws.select("/work/two");
    ws.window = Some(WindowState { width: 1200, height: 800 });
    ws
}

#[test]
fn no_duplicates_and_removal() {
    let mut ws = Workspace::new();
    assert!(ws.add_pin("/a.md"));
    assert!(!ws.add_pin("/a.md"));
    assert!(ws.load_project("/x"));
    assert!(!ws.load_project("/x/"), "trailing slash is the same project");
    assert!(ws.remove_pin("/a.md"));
    assert!(!ws.remove_pin("/a.md"));
    assert!(ws.pins().is_empty());
    assert_eq!(ws.projects().len(), 1);
}

#[test]
fn first_loaded_project_is_selected() {
    let mut ws = Workspace::new();
    ws.load_project("/a");
    ws.load_project("/b");
    assert_eq!(ws.selected().unwrap().path, p("/a"));
    assert!(!ws.select("/not-loaded"));
    assert_eq!(ws.selected().unwrap().path, p("/a"));
}

#[test]
fn unload_selects_neighbour_and_reload_restores_position() {
    let mut ws = Workspace::new();
    for d in ["/a", "/b", "/c"] {
        ws.load_project(d);
    }
    ws.select("/b");
    assert_eq!(ws.unload_project("/b"), Some(1));
    assert_eq!(ws.selected().unwrap().path, p("/c"), "the project that takes its place");
    assert_eq!(ws.unload_project("/c"), Some(1));
    assert_eq!(ws.selected().unwrap().path, p("/a"), "falls back to the previous one");
    assert_eq!(ws.unload_project("/a"), Some(0));
    assert!(ws.selected().is_none());
    assert_eq!(ws.unload_project("/a"), None);

    for d in ["/a", "/c"] {
        ws.load_project(d);
    }
    assert!(ws.load_project_at("/b", 1));
    let order: Vec<_> = ws.projects().iter().map(|x| x.path.clone()).collect();
    assert_eq!(order, [p("/a"), p("/b"), p("/c")]);
}

#[test]
fn unload_does_not_touch_files() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("proj");
    fs::create_dir(&proj).unwrap();
    fs::write(proj.join("keep.txt"), "x").unwrap();
    let mut ws = Workspace::new();
    ws.load_project(&proj);
    ws.unload_project(&proj);
    assert!(proj.join("keep.txt").exists());
}

#[test]
fn reorder_ignores_out_of_range() {
    let mut ws = sample();
    ws.move_project(0, 1);
    assert_eq!(ws.projects()[0].path, p("/work/two"));
    ws.move_project(0, 9);
    ws.move_pin(5, 0);
    assert_eq!(ws.pins()[0].path, p("/notes/a.md"));
}

#[test]
fn round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sub/state.toml");
    let ws = sample();
    save_to(&file, &ws).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("version = 1"), "{text}");
    assert_eq!(load_from(&file), ws);
    assert_eq!(load_from(&file).selected().unwrap().path, p("/work/two"));
}

#[test]
fn missing_file_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load_from(&dir.path().join("nope.toml")), Workspace::new());
}

#[test]
fn corrupt_file_gives_empty_workspace_and_keeps_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("state.toml");
    fs::write(&file, "pins = [ this is not toml").unwrap();
    assert_eq!(load_from(&file), Workspace::new());
    let backup = dir.path().join("state.toml.corrupt");
    assert_eq!(fs::read_to_string(backup).unwrap(), "pins = [ this is not toml");
}

#[test]
fn newer_version_is_not_overwritten_blindly() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("state.toml");
    fs::write(&file, "version = 99\npins = [\"/a.md\"]\n").unwrap();
    assert_eq!(load_from(&file), Workspace::new());
    assert!(dir.path().join("state.toml.corrupt").exists());
}

#[test]
fn selected_must_be_an_active_project() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("state.toml");
    fs::write(&file, "version = 1\nprojects = [\"/a\", \"/b\"]\nselected = \"/gone\"\n").unwrap();
    let ws = load_from(&file);
    assert_eq!(ws.selected().unwrap().path, p("/a"));
}

#[test]
fn save_is_atomic_and_leaves_no_temp_files() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("state.toml");
    save_to(&file, &sample()).unwrap();
    let mut second = sample();
    second.unload_project("/work/one");
    save_to(&file, &second).unwrap();
    assert_eq!(load_from(&file), second);
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["state.toml"], "no leftover temp files");
}

#[test]
fn terminal_commands() {
    assert_eq!(terminal_command(Launch::Continue, "/bin/zsh"), ["claude", "--continue"]);
    assert_eq!(terminal_command(Launch::Resume, "/bin/zsh"), ["claude", "--resume"]);
    assert_eq!(terminal_command(Launch::Shell, "/bin/zsh"), ["/bin/zsh"]);
}

#[test]
fn command_lookup() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("fake-claude");
    fs::write(&exe, "#!/bin/sh\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    let path_var = format!("/nonexistent:{}", dir.path().display());
    assert!(command_exists("fake-claude", &path_var));
    assert!(!command_exists("other", &path_var));
    let plain = dir.path().join("plain");
    fs::write(&plain, "x").unwrap();
    assert!(!command_exists("plain", &path_var), "not executable");
}
