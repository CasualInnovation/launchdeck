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

mod git_and_sessions {
    use std::fs;
    use std::path::Path;

    use launchdeck_core::{current_branch, default_launch, git_dir, has_claude_session, Branch, Launch};

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn named_branch_and_nested_names() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join(".git/HEAD"), "ref: refs/heads/main\n");
        assert_eq!(current_branch(d.path()), Some(Branch::Named("main".into())));
        write(&d.path().join(".git/HEAD"), "ref: refs/heads/feature/login-form\n");
        assert_eq!(current_branch(d.path()).unwrap().label(), "feature/login-form");
    }

    #[test]
    fn detached_head_shows_short_sha() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join(".git/HEAD"), "0123456789abcdef0123456789abcdef01234567\n");
        assert_eq!(current_branch(d.path()).unwrap().label(), "detached at 0123456");
    }

    #[test]
    fn worktree_git_file_with_absolute_and_relative_gitdir() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("main-repo/.git/worktrees/wt");
        write(&main.join("HEAD"), "ref: refs/heads/task/x\n");
        let wt = d.path().join("wt");
        write(&wt.join(".git"), &format!("gitdir: {}\n", main.display()));
        assert_eq!(current_branch(&wt), Some(Branch::Named("task/x".into())));
        assert_eq!(git_dir(&wt), Some(main.clone()));

        let rel = d.path().join("rel");
        write(&rel.join(".git"), "gitdir: ../main-repo/.git/worktrees/wt\n");
        assert_eq!(current_branch(&rel), Some(Branch::Named("task/x".into())));
    }

    #[test]
    fn not_a_repository_or_garbage() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(current_branch(d.path()), None);
        write(&d.path().join(".git/HEAD"), "garbage\n");
        assert_eq!(current_branch(d.path()), None);
        write(&d.path().join(".git/HEAD"), "");
        assert_eq!(current_branch(d.path()), None);
        write(&d.path().join(".git/HEAD"), "abc\n");
        assert_eq!(current_branch(d.path()), None, "too short to be a commit id");
    }

    #[test]
    fn session_detection_follows_claudes_directory_naming() {
        let d = tempfile::tempdir().unwrap();
        let projects = d.path().join("projects");
        write(&projects.join("-home-me-my-proj/abc.jsonl"), "{}");
        write(&projects.join("-home-me-empty/memory/note.md"), "x");
        assert!(has_claude_session(Path::new("/home/me/my.proj"), &projects), "dots become dashes");
        assert!(!has_claude_session(Path::new("/home/me/empty"), &projects), "no .jsonl, only memory");
        assert!(!has_claude_session(Path::new("/home/me/none"), &projects));
    }

    #[test]
    fn default_launch_choice() {
        let d = tempfile::tempdir().unwrap();
        let projects = d.path().join("projects");
        write(&projects.join("-p-a/s.jsonl"), "{}");
        let bin = d.path().join("bin/claude");
        write(&bin, "#!/bin/sh\n");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        let path_var = d.path().join("bin").display().to_string();
        assert_eq!(default_launch(Path::new("/p/a"), Some(&projects), &path_var), Launch::Continue);
        assert_eq!(default_launch(Path::new("/p/b"), Some(&projects), &path_var), Launch::New);
        assert_eq!(default_launch(Path::new("/p/a"), None, &path_var), Launch::New);
        assert_eq!(default_launch(Path::new("/p/a"), Some(&projects), "/nonexistent"), Launch::Shell);
    }
}

mod fuzzy {
    use launchdeck_core::{fuzzy_rank, fuzzy_score};

    #[test]
    fn subsequence_and_case() {
        assert!(fuzzy_score("ldk", "launchdeck").is_some());
        assert!(fuzzy_score("LDK", "launchdeck").is_some());
        assert!(fuzzy_score("kdl", "launchdeck").is_none(), "order matters");
        assert!(fuzzy_score("xyz", "launchdeck").is_none());
        assert_eq!(fuzzy_score("", "anything"), Some(0));
        assert!(fuzzy_score("l d", "launchdeck").is_some(), "spaces in the query are ignored");
    }

    #[test]
    fn ranking_prefers_prefix_consecutive_and_word_starts() {
        let items = ["xlaunch", "launchdeck", "casual-launch", "l-a-u-n-c-h", "parts-id"];
        let ranked = fuzzy_rank("launch", &items);
        assert_eq!(ranked.first(), Some(&1), "prefix match first: {ranked:?}");
        assert!(ranked.iter().position(|&i| i == 2) < ranked.iter().position(|&i| i == 3), "word start beats scattered");
        assert!(!ranked.contains(&4), "non-matching items are dropped");
    }

    #[test]
    fn empty_query_keeps_order_and_ties_are_stable() {
        let items = ["b", "a", "c"];
        assert_eq!(fuzzy_rank("", &items), [0, 1, 2]);
        assert_eq!(fuzzy_rank("z", &items), Vec::<usize>::new());
    }

    #[test]
    fn non_ascii_does_not_panic() {
        assert!(fuzzy_score("é", "café-notes").is_some());
        assert!(fuzzy_score("ß", "STRASSE").is_none() || fuzzy_score("ß", "STRASSE").is_some());
    }
}

mod open_path {
    use std::fs;

    use launchdeck_core::{Opened, Workspace};

    #[test]
    fn folders_markdown_and_everything_else() {
        let d = tempfile::tempdir().unwrap();
        let proj = d.path().join("proj");
        fs::create_dir(&proj).unwrap();
        let md = d.path().join("notes.md");
        fs::write(&md, "# x").unwrap();
        let upper = d.path().join("README.MARKDOWN");
        fs::write(&upper, "# x").unwrap();
        let txt = d.path().join("a.txt");
        fs::write(&txt, "x").unwrap();

        let mut ws = Workspace::new();
        assert_eq!(ws.open_path(&proj), Opened::Project { added: true });
        assert_eq!(ws.open_path(&proj), Opened::Project { added: false });
        assert_eq!(ws.selected().unwrap().path, proj);
        assert_eq!(ws.open_path(&md), Opened::Pin { added: true });
        assert_eq!(ws.open_path(&md), Opened::Pin { added: false });
        assert_eq!(ws.open_path(&upper), Opened::Pin { added: true });
        assert!(matches!(ws.open_path(&txt), Opened::Ignored(_)));
        assert!(matches!(ws.open_path(d.path().join("missing")), Opened::Ignored(m) if m.contains("does not exist")));
        assert_eq!(ws.pins().len(), 2);
        assert_eq!(ws.projects().len(), 1);
    }

    #[test]
    fn opening_a_second_folder_selects_it() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        let mut ws = Workspace::new();
        ws.open_path(&a);
        ws.open_path(&b);
        assert_eq!(ws.selected().unwrap().path, b);
    }
}

mod files {
    use std::fs;
    use std::path::{Path, PathBuf};

    use launchdeck_core::{list_project_files, ProjectIgnore};

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn project() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        write(&r.join(".gitignore"), "# build\n/dist\n*.log\n!keep.log\nsecret/\n");
        write(&r.join("src/main.rs"), "");
        write(&r.join("src/nested/.gitignore"), "generated.txt\n");
        write(&r.join("src/nested/generated.txt"), "");
        write(&r.join("src/nested/real.txt"), "");
        write(&r.join("docs/readme.md"), "");
        write(&r.join(".claude/skills/x/SKILL.md"), "");
        write(&r.join("dist/out.js"), "");
        write(&r.join("debug.log"), "");
        write(&r.join("keep.log"), "");
        write(&r.join("secret/key.txt"), "");
        write(&r.join("target/debug/app"), "");
        write(&r.join("node_modules/pkg/index.js"), "");
        write(&r.join(".git/HEAD"), "ref: refs/heads/main\n");
        d
    }

    #[test]
    fn tree_hides_git_build_dirs_and_gitignored_paths() {
        let d = project();
        let ig = ProjectIgnore::new(d.path());
        let hidden = |rel: &str, dir: bool| ig.is_hidden(&d.path().join(rel), dir);
        assert!(hidden(".git", true));
        assert!(hidden("target", true));
        assert!(hidden("node_modules", true));
        assert!(hidden("dist", true), "root .gitignore /dist");
        assert!(hidden("dist/out.js", false), "inside an ignored directory");
        assert!(hidden("debug.log", false), "glob pattern");
        assert!(!hidden("keep.log", false), "negation");
        assert!(hidden("secret", true), "trailing slash pattern");
        assert!(!hidden("src", true));
        assert!(!hidden("docs/readme.md", false));
        assert!(!hidden(".claude", true), "dotfolders such as .claude stay visible");
        assert!(!ig.is_hidden(Path::new("/elsewhere/file"), false), "outside the project is not our business");
    }

    #[test]
    fn index_honours_nested_gitignore_and_skips_hidden_names() {
        let d = project();
        let files = list_project_files(d.path(), 1000);
        let names: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
        assert!(names.contains(&"src/main.rs".to_string()), "{names:?}");
        assert!(names.contains(&"src/nested/real.txt".to_string()));
        assert!(names.contains(&".claude/skills/x/SKILL.md".to_string()));
        assert!(names.contains(&"keep.log".to_string()));
        for gone in ["src/nested/generated.txt", "debug.log", "dist/out.js", "secret/key.txt", "target/debug/app", "node_modules/pkg/index.js", ".git/HEAD"] {
            assert!(!names.contains(&gone.to_string()), "{gone} should not be indexed: {names:?}");
        }
        let mut sorted = files.clone();
        sorted.sort();
        assert_eq!(files, sorted, "sorted");
    }

    #[test]
    fn index_respects_the_limit_and_handles_a_large_project() {
        let d = tempfile::tempdir().unwrap();
        for dir in 0..100 {
            for f in 0..120 {
                write(&d.path().join(format!("d{dir}/f{f}.txt")), "");
            }
        }
        let t = std::time::Instant::now();
        let all = list_project_files(d.path(), 1_000_000);
        assert_eq!(all.len(), 12_000);
        assert!(t.elapsed().as_secs() < 5, "indexing 12,000 files took {:?}", t.elapsed());
        assert_eq!(list_project_files(d.path(), 500).len(), 500);
        let _: Vec<PathBuf> = all;
    }

    #[test]
    fn index_of_a_missing_folder_is_empty() {
        assert!(list_project_files(Path::new("/definitely/not/here"), 10).is_empty());
    }
}

mod create {
    use launchdeck_core::{create_entry, CreateError, EntryKind};

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("launchdeck-create-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn creates_a_file_and_a_folder() {
        let d = tmp("basic");
        let f = create_entry(&d, "notes.md", EntryKind::File).unwrap();
        assert!(f.is_file());
        let dir = create_entry(&d, "docs", EntryKind::Folder).unwrap();
        assert!(dir.is_dir());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn nested_names_create_missing_folders() {
        let d = tmp("nested");
        let f = create_entry(&d, "a/b/new.md", EntryKind::File).unwrap();
        assert!(f.is_file() && d.join("a/b").is_dir());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn rejects_bad_and_existing_names_without_touching_anything() {
        let d = tmp("bad");
        std::fs::write(d.join("here.md"), "keep").unwrap();
        for (name, err) in [("", CreateError::Empty), ("   ", CreateError::Empty), ("../x", CreateError::NotRelative), ("/etc/x", CreateError::NotRelative), ("a//b", CreateError::NotRelative), (".", CreateError::NotRelative), ("here.md", CreateError::Exists)] {
            assert_eq!(create_entry(&d, name, EntryKind::File), Err(err), "{name:?}");
        }
        assert_eq!(std::fs::read_to_string(d.join("here.md")).unwrap(), "keep");
        std::fs::remove_dir_all(&d).ok();
    }
}

mod create_markdown {
    use launchdeck_core::{check_new_markdown, create_markdown_file, markdown_target, CreateError, Workspace};
    use std::path::Path;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("launchdeck-newmd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_name_without_extension_gets_md_and_others_are_kept() {
        assert_eq!(markdown_target(Path::new("/a/notes")), Path::new("/a/notes.md"));
        assert_eq!(markdown_target(Path::new("/a/notes.md")), Path::new("/a/notes.md"));
        assert_eq!(markdown_target(Path::new("/a/notes.markdown")), Path::new("/a/notes.markdown"));
    }

    #[test]
    fn creates_the_file_and_missing_parents_empty() {
        let d = tmp("new");
        let f = create_markdown_file(&d.join("deep/er/todo")).unwrap();
        assert_eq!(f, d.join("deep/er/todo.md"));
        assert_eq!(std::fs::metadata(&f).unwrap().len(), 0);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn an_existing_file_is_refused_and_left_alone() {
        let d = tmp("exists");
        std::fs::write(d.join("a.md"), "keep").unwrap();
        assert_eq!(create_markdown_file(&d.join("a.md")), Err(CreateError::Exists));
        assert_eq!(create_markdown_file(&d.join("a")), Err(CreateError::Exists), "a.md is where `a` would go");
        assert_eq!(std::fs::read_to_string(d.join("a.md")).unwrap(), "keep");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn bad_paths_create_nothing() {
        let d = tmp("bad");
        assert_eq!(create_markdown_file(Path::new("relative/x.md")), Err(CreateError::NotRelative));
        assert_eq!(create_markdown_file(&d.join("../escape.md")), Err(CreateError::NotRelative));
        assert_eq!(create_markdown_file(Path::new("/")), Err(CreateError::Empty));
        assert!(!d.parent().unwrap().join("escape.md").exists());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_check_names_the_problem_without_creating_anything() {
        let d = tmp("check");
        std::fs::write(d.join("taken.md"), "keep").unwrap();
        assert_eq!(check_new_markdown(&d, "fresh"), Ok(d.join("fresh.md")));
        assert_eq!(check_new_markdown(&d, " sub/dir/x.md "), Ok(d.join("sub/dir/x.md")));
        assert_eq!(check_new_markdown(&d, "taken.md"), Err(CreateError::Exists));
        assert_eq!(check_new_markdown(&d, "taken"), Err(CreateError::Exists), "taken.md is where `taken` would go");
        assert_eq!(check_new_markdown(&d, ""), Err(CreateError::Empty));
        assert_eq!(check_new_markdown(&d, "dir/"), Err(CreateError::Empty));
        assert_eq!(check_new_markdown(&d, "/etc/x"), Err(CreateError::NotRelative));
        assert_eq!(check_new_markdown(&d, "../x"), Err(CreateError::NotRelative));
        assert!(!d.join("fresh.md").exists() && !d.join("sub").exists());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_created_file_can_be_pinned_once() {
        let d = tmp("pin");
        let f = create_markdown_file(&d.join("p.md")).unwrap();
        let mut ws = Workspace::new();
        assert!(ws.add_pin(&f));
        assert!(!ws.add_pin(&f));
        std::fs::remove_dir_all(&d).ok();
    }
}

mod projects_root {
    use launchdeck_core::{load_from, resolve_projects_root, root_problem, save_to, Workspace};
    use std::path::Path;

    #[test]
    fn order_is_env_then_setting_then_home_projects() {
        let home = Path::new("/home/u");
        assert_eq!(resolve_projects_root(None, None, Some(home)), Path::new("/home/u/Projects"));
        assert_eq!(resolve_projects_root(None, Some(Path::new("/data/code")), Some(home)), Path::new("/data/code"));
        assert_eq!(resolve_projects_root(Some(Path::new("/t")), Some(Path::new("/data/code")), Some(home)), Path::new("/t"));
        assert_eq!(resolve_projects_root(None, Some(Path::new("")), Some(home)), Path::new("/home/u/Projects"), "empty means default");
        assert_eq!(resolve_projects_root(None, None, None), Path::new("."));
    }

    #[test]
    fn problems_are_named_and_a_good_folder_has_none() {
        let d = std::env::temp_dir().join(format!("launchdeck-root-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("file"), "x").unwrap();
        assert_eq!(root_problem(&d), None);
        assert!(root_problem(&d.join("missing")).unwrap().contains("does not exist"));
        assert!(root_problem(&d.join("file")).unwrap().contains("not a folder"));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_setting_is_saved_and_old_files_mean_the_default() {
        let dir = std::env::temp_dir().join(format!("launchdeck-rootstate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("state.toml");
        let mut ws = Workspace::new();
        ws.projects_root = Some("/data/code".into());
        save_to(&file, &ws).unwrap();
        assert_eq!(load_from(&file).projects_root.as_deref(), Some(Path::new("/data/code")));
        std::fs::write(&file, "version = 1\n").unwrap();
        assert_eq!(load_from(&file).projects_root, None);
        std::fs::remove_dir_all(&dir).ok();
    }
}

mod editor_selector {
    use launchdeck_core::{editor_choice, installed_editors, EditorChoice, KNOWN_EDITORS};

    fn fake_path(names: &[&str]) -> (std::path::PathBuf, String) {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("launchdeck-editors-{}-{}", std::process::id(), names.join("-")));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for n in names {
            let f = d.join(n);
            std::fs::write(&f, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = d.display().to_string();
        (d, path)
    }

    #[test]
    fn only_editors_on_the_path_are_listed_in_list_order() {
        let (d, path) = fake_path(&["nano", "nvim", "emacs", "unknown-editor"]);
        let found: Vec<&str> = installed_editors(&path).iter().map(|e| e.command).collect();
        assert_eq!(found, ["nvim", "nano", "emacs -nw"], "emacs is found by its program name");
        assert!(installed_editors("/definitely/not/here").is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_file_without_the_execute_bit_is_not_an_editor() {
        let (d, path) = fake_path(&[]);
        std::fs::write(d.join("vim"), "x").unwrap();
        assert!(installed_editors(&path).is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_setting_maps_to_default_an_installed_editor_or_custom() {
        let (d, path) = fake_path(&["nvim", "nano"]);
        let installed = installed_editors(&path);
        assert_eq!(editor_choice(None, &installed), EditorChoice::Default);
        assert_eq!(editor_choice(Some("  "), &installed), EditorChoice::Default);
        assert_eq!(editor_choice(Some("nano"), &installed), EditorChoice::Installed(1));
        assert_eq!(editor_choice(Some("nvim -u NONE"), &installed), EditorChoice::Custom("nvim -u NONE".into()));
        assert_eq!(editor_choice(Some("hx"), &installed), EditorChoice::Custom("hx".into()), "saved but no longer installed: kept, not replaced");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn every_listed_command_is_unique() {
        let mut commands: Vec<&str> = KNOWN_EDITORS.iter().map(|e| e.command).collect();
        commands.sort();
        commands.dedup();
        assert_eq!(commands.len(), KNOWN_EDITORS.len());
    }
}

mod ordering {
    use launchdeck_core::{load_from, save_to, SortKey, Stamp, Workspace};
    use std::path::{Path, PathBuf};

    fn names(paths: Vec<&Path>) -> Vec<String> {
        paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }
    fn project_names(ws: &Workspace) -> Vec<String> {
        names(ws.projects().iter().map(|p| p.path.as_path()).collect())
    }
    fn pin_names(ws: &Workspace) -> Vec<String> {
        names(ws.pins().iter().map(|p| p.path.as_path()).collect())
    }
    fn sample() -> Workspace {
        let mut ws = Workspace::new();
        for (name, added, used) in [("beta", 30, 0), ("Alpha", 10, 300), ("gamma", 20, 100), ("delta", 20, 100)] {
            ws.load_project(format!("/p/{name}"));
            ws.set_stamp(format!("/p/{name}"), Stamp { added, last_used: used });
        }
        ws
    }

    #[test]
    fn alphabetical_ignores_case() {
        let mut ws = sample();
        ws.sort_projects(SortKey::Alphabetical);
        assert_eq!(project_names(&ws), ["Alpha", "beta", "delta", "gamma"]);
    }

    #[test]
    fn last_used_and_recently_added_put_the_newest_first_and_keep_ties_in_order() {
        let mut ws = sample();
        ws.sort_projects(SortKey::LastUsed);
        assert_eq!(project_names(&ws), ["Alpha", "gamma", "delta", "beta"], "gamma before delta: equal times keep their order; never used (0) last");
        ws.sort_projects(SortKey::RecentlyAdded);
        assert_eq!(project_names(&ws), ["beta", "gamma", "delta", "Alpha"]);
    }

    #[test]
    fn missing_times_sort_last_and_the_sort_does_not_lose_or_duplicate_anything() {
        let mut ws = Workspace::new();
        ws.load_project("/p/new");
        ws.set_stamp("/p/new", Stamp { added: 0, last_used: 0 });
        ws.load_project("/p/old");
        ws.set_stamp("/p/old", Stamp { added: 5, last_used: 0 });
        ws.sort_projects(SortKey::RecentlyAdded);
        assert_eq!(project_names(&ws), ["old", "new"]);
        assert_eq!(ws.projects().len(), 2);
    }

    #[test]
    fn dragging_onto_a_project_puts_it_there_and_unknown_paths_change_nothing() {
        let mut ws = sample();
        assert!(ws.move_project_onto("/p/delta", "/p/beta"));
        assert_eq!(project_names(&ws), ["delta", "beta", "Alpha", "gamma"]);
        assert!(ws.move_project_onto("/p/delta", "/p/gamma"));
        assert_eq!(project_names(&ws), ["beta", "Alpha", "gamma", "delta"]);
        assert!(!ws.move_project_onto("/p/delta", "/p/delta"));
        assert!(!ws.move_project_onto("/p/nope", "/p/beta"));
        assert_eq!(project_names(&ws), ["beta", "Alpha", "gamma", "delta"]);
    }

    #[test]
    fn shifting_moves_one_step_and_stops_at_the_ends() {
        let mut ws = Workspace::new();
        for p in ["/n/a.md", "/n/b.md", "/n/c.md"] {
            ws.add_pin(p);
        }
        assert!(ws.shift_pin("/n/c.md", -1));
        assert_eq!(pin_names(&ws), ["a.md", "c.md", "b.md"]);
        assert!(!ws.shift_pin("/n/a.md", -1));
        assert!(!ws.shift_pin("/n/b.md", 1));
        assert!(ws.move_pin_onto("/n/b.md", "/n/a.md"));
        assert_eq!(pin_names(&ws), ["b.md", "a.md", "c.md"]);
        let mut ws2 = sample();
        assert!(ws2.shift_project("/p/beta", 1));
        assert_eq!(project_names(&ws2), ["Alpha", "beta", "gamma", "delta"]);
    }

    #[test]
    fn order_and_times_survive_a_restart_and_old_files_load() {
        let dir = std::env::temp_dir().join(format!("launchdeck-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("state.toml");
        let mut ws = sample();
        ws.move_project_onto("/p/delta", "/p/beta");
        ws.add_pin("/n/a.md");
        ws.set_stamp("/n/a.md", Stamp { added: 7, last_used: 9 });
        save_to(&file, &ws).unwrap();
        let back = load_from(&file);
        assert_eq!(project_names(&back), project_names(&ws));
        assert_eq!(back.stamp("/p/Alpha"), Stamp { added: 10, last_used: 300 });
        assert_eq!(back.stamp("/n/a.md"), Stamp { added: 7, last_used: 9 });
        std::fs::write(&file, "version = 1\nprojects = [\"/old\"]\n").unwrap();
        let old = load_from(&file);
        assert_eq!(old.projects().len(), 1);
        assert_eq!(old.stamp("/old").last_used, 0);
        std::fs::remove_dir_all(&dir).ok();
        let _ = PathBuf::new();
    }

    #[test]
    fn mark_used_stamps_now_and_makes_it_sort_first() {
        let mut ws = sample();
        ws.mark_used("/p/beta");
        assert!(ws.stamp("/p/beta").last_used > 300);
        ws.sort_projects(SortKey::LastUsed);
        assert_eq!(project_names(&ws)[0], "beta");
    }
}

mod filetype {
    use launchdeck_core::{file_kind, FileKind};

    #[test]
    fn the_requested_languages_and_formats_have_their_own_kind() {
        for (name, kind) in [
            ("README.md", FileKind::Markdown),
            ("main.c", FileKind::C),
            ("util.h", FileKind::C),
            ("main.cpp", FileKind::Cpp),
            ("util.hpp", FileKind::Cpp),
            ("lib.rs", FileKind::Rust),
            ("init.lua", FileKind::Lua),
            ("tool.py", FileKind::Python),
            ("app.js", FileKind::JavaScript),
            ("app.tsx", FileKind::TypeScript),
            ("run.sh", FileKind::Shell),
            ("package.json", FileKind::Json),
            ("Cargo.toml", FileKind::Toml),
            ("ci.yml", FileKind::Yaml),
            ("index.html", FileKind::Html),
            ("style.css", FileKind::Css),
            ("Makefile", FileKind::Make),
            (".gitignore", FileKind::Git),
            ("logo.png", FileKind::Image),
            ("notes.txt", FileKind::Text),
            ("data.bin", FileKind::Generic),
            ("noextension", FileKind::Generic),
        ] {
            assert_eq!(file_kind(name), kind, "{name}");
        }
    }

    #[test]
    fn case_and_directories_in_the_path_do_not_matter() {
        assert_eq!(file_kind("SRC/Main.RS"), FileKind::Rust);
        assert_eq!(file_kind("docs/notes.MD"), FileKind::Markdown);
        assert_eq!(file_kind("a.b/c"), FileKind::Generic, "the dot is in a directory name");
        assert_eq!(file_kind(""), FileKind::Generic);
        assert_eq!(file_kind("archive.tar.gz"), FileKind::Generic);
    }
}

mod agents {
    use launchdeck_core::{agent_launch, clean_agents, default_agents, load_from, save_to, Agent, Workspace};

    fn fake_bin(name: &str) -> (std::path::PathBuf, String) {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("launchdeck-agent-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(name);
        std::fs::write(&f, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = d.display().to_string();
        (d, path)
    }

    #[test]
    fn the_defaults_are_claude_code_and_opencode_until_the_user_changes_them() {
        let ws = Workspace::new();
        let names: Vec<String> = ws.agent_list().into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Claude Code", "opencode"]);
        assert_eq!(ws.agent_list(), default_agents());
    }

    #[test]
    fn half_typed_rows_are_dropped_and_the_rest_trimmed() {
        let cleaned = clean_agents(vec![
            Agent { name: " Aider ".into(), command: " aider --yes ".into() },
            Agent { name: "".into(), command: "x".into() },
            Agent { name: "Nothing".into(), command: "  ".into() },
        ]);
        assert_eq!(cleaned, [Agent { name: "Aider".into(), command: "aider --yes".into() }]);
    }

    #[test]
    fn an_installed_agent_is_run_through_the_shell_so_arguments_work() {
        let (d, path) = fake_bin("opencode");
        let launch = agent_launch("opencode --continue", &path, "/bin/bash");
        assert_eq!(launch.notice, None);
        assert_eq!(launch.argv, ["sh", "-c", "exec $0", "opencode --continue"]);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_missing_agent_explains_itself_and_leaves_a_shell() {
        let launch = agent_launch("nosuchagent --x", "/definitely/not/here", "/bin/bash");
        let notice = launch.notice.expect("notice");
        assert!(notice.contains("`nosuchagent` was not found"), "{notice}");
        assert_eq!(launch.argv[0..3], ["sh", "-c", "printf '\\n  %s\\n\\n' \"$1\"; exec \"$0\""]);
        assert_eq!(launch.argv[3], "/bin/bash");
        assert_eq!(launch.argv[4], notice);
    }

    #[test]
    fn the_list_is_saved_and_old_files_mean_the_defaults() {
        let dir = std::env::temp_dir().join(format!("launchdeck-agents-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("state.toml");
        let mut ws = Workspace::new();
        ws.agents = Some(vec![Agent { name: "Aider".into(), command: "aider".into() }]);
        save_to(&file, &ws).unwrap();
        assert_eq!(load_from(&file).agent_list(), ws.agent_list());
        ws.agents = Some(vec![]);
        save_to(&file, &ws).unwrap();
        assert!(load_from(&file).agent_list().is_empty(), "an empty list stays empty, it is not the defaults");
        std::fs::write(&file, "version = 1\n").unwrap();
        assert_eq!(load_from(&file).agent_list(), default_agents());
        std::fs::remove_dir_all(&dir).ok();
    }
}

mod theme_setting {
    use launchdeck_core::{load_from, save_to, ThemeMode, Workspace};

    #[test]
    fn the_theme_mode_is_saved_and_old_files_mean_omarchy() {
        let dir = std::env::temp_dir().join(format!("launchdeck-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.toml");

        std::fs::write(&path, "version = 1\npins = []\nprojects = []\n").unwrap();
        assert_eq!(load_from(&path).theme, ThemeMode::Omarchy, "a file from before the setting existed");

        let mut ws = Workspace::new();
        ws.theme = ThemeMode::Light;
        save_to(&path, &ws).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("theme = \"light\""));
        assert_eq!(load_from(&path).theme, ThemeMode::Light);
        std::fs::remove_dir_all(&dir).ok();
    }
}

mod editor_choice {
    use launchdeck_core::{load_from, resolve_editor, save_to, EditorSource, Workspace};

    #[test]
    fn setting_beats_visual_beats_editor_beats_nano() {
        assert_eq!(resolve_editor(Some("hx"), Some("vim"), Some("nvim")).source, EditorSource::Setting);
        assert_eq!(resolve_editor(None, Some("vim"), Some("nvim")).command, "vim");
        assert_eq!(resolve_editor(Some("  "), None, Some("nvim")).source, EditorSource::Editor);
        let d = resolve_editor(None, Some(""), None);
        assert_eq!((d.command.as_str(), d.source), ("nano", EditorSource::Default));
        assert!(d.describe().contains("neither $VISUAL nor $EDITOR"));
    }

    #[test]
    fn graphical_editors_wait_and_terminal_editors_know_how_to_quit() {
        let code = resolve_editor(Some("code"), None, None);
        assert_eq!(code.run_command(), "code --wait");
        assert_eq!(resolve_editor(Some("code --wait"), None, None).run_command(), "code --wait");
        assert_eq!(code.quit_keys(), None);
        assert!(code.is_graphical() && resolve_editor(Some("/opt/sublime/subl"), None, None).is_graphical());
        assert!(!resolve_editor(Some("nvim"), None, None).is_graphical() && !resolve_editor(Some("mystery"), None, None).is_graphical());
        let nvim = resolve_editor(Some("/usr/bin/nvim -u NONE"), None, None);
        assert_eq!(nvim.run_command(), "/usr/bin/nvim -u NONE");
        assert_eq!(nvim.quit_keys(), Some("\x1b:q\r"));
        assert_eq!(resolve_editor(Some("mystery"), None, None).quit_keys(), None);
    }

    #[test]
    fn the_editor_setting_is_saved() {
        let dir = std::env::temp_dir().join(format!("launchdeck-editor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.toml");
        let mut ws = Workspace::new();
        assert_eq!(load_from(&path).editor, None);
        ws.editor = Some("hx".into());
        save_to(&path, &ws).unwrap();
        assert_eq!(load_from(&path).editor.as_deref(), Some("hx"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
