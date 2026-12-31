use stashmango_lib::gitrun;
use stashmango_lib::graph::{self, CommitNode};
use stashmango_lib::ops;
use stashmango_lib::pathcfg;
use stashmango_lib::prs;
use stashmango_lib::repo_trust;
use stashmango_lib::secret;
use stashmango_lib::store::{self, Profile};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

static HOME_LOCK: Mutex<()> = Mutex::new(());

fn home_lock() -> std::sync::MutexGuard<'static, ()> {
    HOME_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn git() -> PathBuf {
    gitrun::on_path().expect("git en PATH")
}

fn run(git: &Path, cwd: &Path, args: &[&str]) {
    let status = Command::new(git)
        .args(args)
        .current_dir(cwd)
        .status()
        .unwrap();
    assert!(status.success(), "{args:?}");
}

fn repo() -> (PathBuf, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let git = git();
    run(&git, dir.path(), &["init", "-b", "main"]);
    run(&git, dir.path(), &["config", "user.name", "Otro"]);
    run(&git, dir.path(), &["config", "user.email", "otro@example.com"]);
    run(&git, dir.path(), &["config", "core.autocrlf", "false"]);
    (git, dir)
}

fn commit_file(git: &Path, root: &Path, name: &str, body: &str, message: &str) {
    fs::write(root.join(name), body).unwrap();
    run(git, root, &["add", "--", name]);
    run(git, root, &["commit", "-m", message]);
}

#[test]
fn not_a_repo_does_not_write() {
    let git = git();
    let dir = tempfile::tempdir().unwrap();
    let err = ops::open_repo(&git, dir.path()).unwrap_err();
    assert!(err.contains("no es un repositorio"));
    assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
}

#[test]
fn linked_worktree_opens() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    run(&git, dir.path(), &["branch", "otra"]);
    let other = dir.path().join("otra-carpeta");
    ops::add_worktree(&git, dir.path(), &other, "otra").unwrap();
    let info = ops::open_repo(&git, &other).unwrap();
    assert_eq!(info.branch, "otra");
    let list = ops::worktrees(&git, dir.path()).unwrap();
    assert!(list.iter().any(|w| w.branch == "otra"));
    ops::remove_worktree(&git, dir.path(), &other, true).unwrap();
    let list = ops::worktrees(&git, dir.path()).unwrap();
    assert!(!list.iter().any(|w| w.branch == "otra"));
    let again = dir.path().join("segunda");
    let err = ops::add_worktree(&git, dir.path(), &again, "main").unwrap_err();
    assert!(!err.is_empty());
    assert!(dir.path().join("a.txt").exists());
}

#[test]
fn prefers_path_git() {
    assert!(gitrun::on_path().is_some());
}

#[test]
fn path_toggle_appends_once_and_removes_only_that_entry() {
    let current = r"C:\Git\cmd;C:\Windows";
    let dir = r"C:\StashMango\git\cmd";
    let once = pathcfg::insert_path(current, dir, ';');
    let twice = pathcfg::insert_path(&once, dir, ';');
    assert_eq!(once, twice);
    assert!(twice.ends_with(dir));
    assert!(twice.contains(r"C:\Git\cmd"));
    let back = pathcfg::remove_path(&twice, dir, ';');
    assert_eq!(back, current);
    assert!(!pathcfg::local_bin_on_path("/usr/bin", "/home/a/.local/bin"));
    assert!(pathcfg::local_bin_on_path("/home/a/.local/bin:/usr/bin", "/home/a/.local/bin"));
}

#[test]
fn status_splits_groups() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    fs::write(dir.path().join("a.txt"), "dos\n").unwrap();
    fs::write(dir.path().join("nuevo.txt"), "x\n").unwrap();
    run(&git, dir.path(), &["add", "a.txt"]);
    fs::write(dir.path().join("a.txt"), "tres\n").unwrap();
    let files = ops::status(&git, dir.path()).unwrap();
    let a = files.iter().find(|f| f.path == "a.txt").unwrap();
    assert!(a.staged && a.unstaged);
    let nuevo = files.iter().find(|f| f.path == "nuevo.txt").unwrap();
    assert!(nuevo.untracked);
}

#[test]
fn stage_and_unstage_file() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    fs::write(dir.path().join("a.txt"), "dos\n").unwrap();
    ops::stage_file(&git, dir.path(), "a.txt", true).unwrap();
    let files = ops::status(&git, dir.path()).unwrap();
    assert!(files.iter().any(|f| f.path == "a.txt" && f.staged));
    ops::stage_file(&git, dir.path(), "a.txt", false).unwrap();
    let files = ops::status(&git, dir.path()).unwrap();
    assert!(files.iter().any(|f| f.path == "a.txt" && f.unstaged && !f.staged));
}

#[test]
fn stage_one_line() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "a\nb\nc\nd\n", "init");
    fs::write(dir.path().join("a.txt"), "a\nB\nc\nD\n").unwrap();
    let diff = ops::diff_file(&git, dir.path(), "a.txt", false).unwrap();
    assert!(diff.hunks >= 2, "{}", diff.text);
    ops::apply_selection(&git, dir.path(), "a.txt", false, &[0], &[]).unwrap();
    let cached = ops::diff_file(&git, dir.path(), "a.txt", true).unwrap();
    assert!(cached.text.contains("+B"), "{}", cached.text);
    assert!(!cached.text.contains("+D"), "{}", cached.text);
}

#[test]
fn commit_with_profile_does_not_change_config() {
    let _lock = home_lock();
    let (git, dir) = repo();
    let home = tempfile::tempdir().unwrap();
    // El mutex de estas pruebas evita la carrera que hace inseguro set_var.
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    fs::write(dir.path().join("a.txt"), "uno\n").unwrap();
    ops::stage_file(&git, dir.path(), "a.txt", true).unwrap();
    ops::commit(&git, dir.path(), "hola", Some("Mango"), Some("mango@example.com"), false).unwrap();
    let author = gitrun::run_ok(&git, dir.path(), &["log", "-1", "--format=%an %ae"], &[], None).unwrap();
    assert_eq!(author.text().trim(), "Mango mango@example.com");
    assert_eq!(ops::local_config(&git, dir.path(), "user.name").unwrap(), "Otro");
    let err = store::validate_identity("Ana", "ana\n@example.com").unwrap_err();
    assert!(err.contains("correo"));
}

#[test]
fn branches_carry_the_remote_commit() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    let bare = tempfile::tempdir().unwrap();
    run(&git, bare.path(), &["init", "--bare"]);
    let remote = bare.path().to_string_lossy().to_string();
    run(&git, dir.path(), &["remote", "add", "origin", &remote]);
    run(&git, dir.path(), &["push", "-u", "origin", "HEAD"]);
    run(&git, dir.path(), &["remote", "set-head", "origin", "main"]);
    let refs = ops::branches(&git, dir.path()).unwrap();
    let main = refs.iter().find(|item| item.name == "main" && !item.remote).unwrap();
    let origin = refs.iter().find(|item| item.name == "origin/main" && item.remote).unwrap();
    assert_eq!(main.sha, origin.sha);
    assert!(refs.iter().any(|item| item.name == "origin/HEAD" && item.remote));
    run(&git, dir.path(), &["commit", "--allow-empty", "-m", "adelante"]);
    let later = ops::branches(&git, dir.path()).unwrap();
    let local = later.iter().find(|item| item.name == "main" && !item.remote).unwrap();
    let remote_main = later.iter().find(|item| item.name == "origin/main" && item.remote).unwrap();
    assert_ne!(local.sha, remote_main.sha);
}

#[test]
fn gitflow_flag_lives_in_the_repo() {
    let (git, dir) = repo();
    let empty = ops::gitflow(&git, dir.path()).unwrap();
    assert!(!empty.enabled);
    assert_eq!(empty.production, "main, master");
    assert_eq!(empty.feature, "feature/");

    run(&git, dir.path(), &["config", "--local", "stashmango.gitflow", "true"]);
    let legacy = ops::gitflow(&git, dir.path()).unwrap();
    assert!(legacy.enabled);
    assert_eq!(legacy.develop, "develop");

    let mut custom = ops::GitFlow::default();
    custom.enabled = true;
    custom.production = "trunk".into();
    custom.feature = "cotizador-web, wip/".into();
    let saved = ops::set_gitflow(&git, dir.path(), custom).unwrap();
    assert_eq!(saved.production, "trunk");
    assert_eq!(saved.feature, "cotizador-web, wip/");
    let loaded = ops::gitflow(&git, dir.path()).unwrap();
    assert!(loaded.enabled);
    assert_eq!(loaded.production, "trunk");
    assert_eq!(loaded.feature, "cotizador-web, wip/");
    assert_eq!(loaded.release, "release/");

    let mut bad = ops::GitFlow::default();
    bad.production = "main\nmaster".into();
    assert!(ops::set_gitflow(&git, dir.path(), bad).is_err());
    let mut glob = ops::GitFlow::default();
    glob.feature = "*".into();
    assert!(ops::set_gitflow(&git, dir.path(), glob).is_err());
}

#[test]
fn hooks_fsmonitor_and_skip_live_in_the_repo() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    assert!(!ops::should_use_fsmonitor(false, 12));
    assert!(ops::should_use_fsmonitor(true, 12));
    assert!(ops::should_use_fsmonitor(false, 3000));
    assert!(!ops::maybe_enable_fsmonitor(&git, dir.path()).unwrap());
    let live = ops::repo_live(&git, dir.path()).unwrap();
    assert!(live.hooks_dir.to_lowercase().contains("hooks"));
    assert!(!live.skip_hooks);
    assert!(!live.fsmonitor);
    assert!(ops::set_skip_hooks(&git, dir.path(), true).unwrap().skip_hooks);
    assert!(ops::set_fsmonitor(&git, dir.path(), true).unwrap().fsmonitor);
    assert_eq!(ops::local_config(&git, dir.path(), "core.fsmonitor").unwrap(), "true");
    assert!(!ops::set_fsmonitor(&git, dir.path(), false).unwrap().fsmonitor);
    let extra = tempfile::tempdir().unwrap();
    fs::write(extra.path().join("pre-commit"), "#!/bin/sh\nexit 0\n").unwrap();
    repo_trust::set_trusted(dir.path(), true).unwrap();
    let named = ops::set_hooks_dir(&git, dir.path(), extra.path().to_str().unwrap()).unwrap();
    assert!(named.hooks.iter().any(|item| item == "pre-commit"));
    assert!(ops::set_hooks_dir(&git, dir.path(), "relativa").is_err());
    assert!(ops::set_hooks_dir(&git, dir.path(), "C:\\hooks\n").is_err());

    fs::write(dir.path().join("a.txt"), "dos\n").unwrap();
    ops::stage_file(&git, dir.path(), "a.txt", true).unwrap();
    let hook = dir.path().join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    ops::set_hooks_dir(&git, dir.path(), "").unwrap();
    let blocked = ops::commit(&git, dir.path(), "con hook", None, None, false);
    if blocked.is_err() {
        ops::commit(&git, dir.path(), "sin hook", None, None, true).unwrap();
    }
}

#[test]
fn init_repo_creates_main_and_refuses_twice() {
    let git = git();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("nuevo");
    let info = ops::init_repo(&git, dest.to_str().unwrap()).unwrap();
    assert_eq!(info.branch, "main");
    assert!(dest.join(".git").exists());
    let err = ops::init_repo(&git, dest.to_str().unwrap()).unwrap_err();
    assert!(err.contains("ya es un repositorio"));
}

#[test]
fn clone_repo_copies_local_and_rejects_junk() {
    let (git, src) = repo();
    commit_file(&git, src.path(), "a.txt", "uno\n", "init");
    let dest_root = tempfile::tempdir().unwrap();
    let dest = dest_root.path().join("copia");
    let info = ops::clone_repo(&git, src.path().to_str().unwrap(), dest.to_str().unwrap()).unwrap();
    assert!(dest.join("a.txt").exists());
    assert_eq!(info.branch, "main");
    assert!(ops::clone_source_ok("ext::sh -c whoami").is_err());
    assert!(ops::clone_source_ok("https://github.com/org/repo.git\n").is_err());
    assert!(ops::clone_source_ok("https://user:pass@github.com/org/repo.git").is_err());
    assert!(ops::clone_source_ok("https://github.com/org/repo.git").is_ok());
    assert!(ops::clone_source_ok("git@github.com:org/repo.git").is_ok());
    assert!(ops::clone_repo(&git, "https://github.com/org/repo.git", "relativa").is_err());
}

#[test]
fn invalid_branch_is_rejected() {
    let (git, dir) = repo();
    assert!(ops::create_branch(&git, dir.path(), "HEAD").is_err());
    assert!(ops::create_branch(&git, dir.path(), "rama mala").is_err());
}

#[test]
fn stash_roundtrip() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    fs::write(dir.path().join("a.txt"), "dos\n").unwrap();
    ops::stash_push(&git, dir.path(), "guarda", false).unwrap();
    let text = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    assert_eq!(text, "uno\n");
    ops::stash_pop(&git, dir.path()).unwrap();
    let text = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    assert_eq!(text, "dos\n");
}

#[test]
fn stash_apply_pop_and_drop_target_the_entry() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    fs::write(dir.path().join("a.txt"), "primero\n").unwrap();
    ops::stash_push(&git, dir.path(), "uno", false).unwrap();
    fs::write(dir.path().join("a.txt"), "segundo\n").unwrap();
    ops::stash_push(&git, dir.path(), "dos", false).unwrap();
    assert_eq!(ops::stash_list(&git, dir.path()).unwrap().len(), 2);
    assert!(ops::stash_selector("stash@{0};rm").is_err());
    ops::stash_apply(&git, dir.path(), "stash@{1}").unwrap();
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "primero\n");
    assert_eq!(ops::stash_list(&git, dir.path()).unwrap().len(), 2);
    run(&git, dir.path(), &["checkout", "--", "a.txt"]);
    ops::stash_drop_at(&git, dir.path(), "stash@{1}", true).unwrap();
    assert_eq!(ops::stash_list(&git, dir.path()).unwrap().len(), 1);
    ops::stash_pop_at(&git, dir.path(), "stash@{0}").unwrap();
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "segundo\n");
}

#[test]
fn switch_keeps_safe_local_changes() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    commit_file(&git, dir.path(), "extra.txt", "extra\n", "extra");
    run(&git, dir.path(), &["branch", "otra"]);
    run(&git, dir.path(), &["switch", "otra"]);
    commit_file(&git, dir.path(), "b.txt", "lado\n", "lado");
    run(&git, dir.path(), &["switch", "main"]);
    fs::write(dir.path().join("extra.txt"), "local\n").unwrap();
    fs::write(dir.path().join("nuevo.txt"), "sin seguimiento\n").unwrap();
    ops::switch_branch(&git, dir.path(), "otra").unwrap();
    assert_eq!(ops::info(&git, dir.path()).unwrap().branch, "otra");
    assert_eq!(fs::read_to_string(dir.path().join("extra.txt")).unwrap(), "local\n");
    assert_eq!(
        fs::read_to_string(dir.path().join("nuevo.txt")).unwrap(),
        "sin seguimiento\n"
    );
    assert!(dir.path().join("b.txt").exists());
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn switch_aborts_when_local_changes_clash() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    run(&git, dir.path(), &["branch", "otra"]);
    run(&git, dir.path(), &["switch", "otra"]);
    fs::write(dir.path().join("a.txt"), "otro\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "otro"]);
    run(&git, dir.path(), &["switch", "main"]);
    fs::write(dir.path().join("a.txt"), "local\n").unwrap();
    let err = ops::switch_branch(&git, dir.path(), "otra").unwrap_err();
    assert!(err.contains("choca"), "{err}");
    assert!(err.contains("a.txt"), "{err}");
    assert_eq!(ops::info(&git, dir.path()).unwrap().branch, "main");
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "local\n");
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn switch_aborts_when_untracked_would_overwrite() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    run(&git, dir.path(), &["branch", "otra"]);
    run(&git, dir.path(), &["switch", "otra"]);
    commit_file(&git, dir.path(), "foo.txt", "en otra\n", "foo");
    run(&git, dir.path(), &["switch", "main"]);
    fs::write(dir.path().join("foo.txt"), "local sin seguimiento\n").unwrap();
    let err = ops::switch_branch(&git, dir.path(), "otra").unwrap_err();
    assert!(err.contains("choca"), "{err}");
    assert_eq!(ops::info(&git, dir.path()).unwrap().branch, "main");
    assert_eq!(
        fs::read_to_string(dir.path().join("foo.txt")).unwrap(),
        "local sin seguimiento\n"
    );
}

#[test]
fn merge_keeps_safe_local_changes() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    commit_file(&git, dir.path(), "extra.txt", "extra\n", "extra");
    run(&git, dir.path(), &["branch", "lado"]);
    run(&git, dir.path(), &["switch", "lado"]);
    commit_file(&git, dir.path(), "b.txt", "lado\n", "lado");
    run(&git, dir.path(), &["switch", "main"]);
    fs::write(dir.path().join("extra.txt"), "local\n").unwrap();
    let out = ops::merge(&git, dir.path(), "lado", "").unwrap();
    assert!(out.ok(), "{}", out.err_text());
    assert_eq!(fs::read_to_string(dir.path().join("extra.txt")).unwrap(), "local\n");
    assert!(dir.path().join("b.txt").exists());
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn merge_aborts_when_local_changes_clash() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    run(&git, dir.path(), &["branch", "lado"]);
    run(&git, dir.path(), &["switch", "lado"]);
    fs::write(dir.path().join("a.txt"), "lado\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "lado"]);
    run(&git, dir.path(), &["switch", "main"]);
    fs::write(dir.path().join("a.txt"), "local\n").unwrap();
    let err = ops::merge(&git, dir.path(), "lado", "").unwrap_err();
    assert!(err.contains("choca"), "{err}");
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "local\n");
    assert!(!dir.path().join(".git").join("MERGE_HEAD").exists());
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn rebase_keeps_safe_local_changes() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    commit_file(&git, dir.path(), "extra.txt", "extra\n", "extra");
    run(&git, dir.path(), &["branch", "feature"]);
    fs::write(dir.path().join("a.txt"), "main\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "en main"]);
    run(&git, dir.path(), &["switch", "feature"]);
    commit_file(&git, dir.path(), "b.txt", "feat\n", "feat");
    fs::write(dir.path().join("extra.txt"), "local\n").unwrap();
    ops::rebase(&git, dir.path(), "main").unwrap();
    assert_eq!(fs::read_to_string(dir.path().join("extra.txt")).unwrap(), "local\n");
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "main\n");
    assert!(dir.path().join("b.txt").exists());
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn rebase_aborts_when_local_changes_clash() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    run(&git, dir.path(), &["branch", "feature"]);
    fs::write(dir.path().join("a.txt"), "main\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "en main"]);
    run(&git, dir.path(), &["switch", "feature"]);
    fs::write(dir.path().join("a.txt"), "local\n").unwrap();
    let err = ops::rebase(&git, dir.path(), "main").unwrap_err();
    assert!(err.contains("choca"), "{err}");
    assert_eq!(ops::info(&git, dir.path()).unwrap().branch, "feature");
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "local\n");
    assert!(!dir.path().join(".git").join("rebase-merge").exists());
    assert!(ops::stash_list(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn merge_conflict_and_ours() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    run(&git, dir.path(), &["branch", "lado"]);
    fs::write(dir.path().join("a.txt"), "nuestro\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "nuestro"]);
    run(&git, dir.path(), &["switch", "lado"]);
    fs::write(dir.path().join("a.txt"), "suyo\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "suyo"]);
    run(&git, dir.path(), &["switch", "main"]);
    let merged = ops::merge(&git, dir.path(), "lado", "").unwrap();
    assert!(!merged.ok());
    let unmerged = ops::unmerged(&git, dir.path()).unwrap();
    assert!(unmerged.contains("a.txt"));
    assert!(unmerged.lines().any(|l| l.starts_with('1') || l.contains(" 1")));
    ops::resolve_side(&git, dir.path(), "a.txt", true, true).unwrap();
    let unmerged = ops::unmerged(&git, dir.path()).unwrap();
    assert!(!unmerged.contains("a.txt"), "{unmerged}");
}

#[test]
fn rebase_and_cherry_pick() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    run(&git, dir.path(), &["branch", "feature"]);
    fs::write(dir.path().join("a.txt"), "main\n").unwrap();
    run(&git, dir.path(), &["commit", "-am", "en main"]);
    run(&git, dir.path(), &["switch", "feature"]);
    fs::write(dir.path().join("b.txt"), "feat\n").unwrap();
    run(&git, dir.path(), &["add", "b.txt"]);
    run(&git, dir.path(), &["commit", "-m", "feat"]);
    let sha = ops::head_sha(&git, dir.path()).unwrap();
    run(&git, dir.path(), &["switch", "main"]);
    ops::cherry_pick(&git, dir.path(), &sha, "").unwrap();
    assert!(dir.path().join("b.txt").exists());
    run(&git, dir.path(), &["switch", "feature"]);
    ops::rebase(&git, dir.path(), "main").unwrap();
}

#[test]
fn reset_hard_can_return() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "primero");
    let first = ops::head_sha(&git, dir.path()).unwrap();
    commit_file(&git, dir.path(), "a.txt", "dos\n", "segundo");
    let previous = ops::reset_hard(&git, dir.path(), &first, true).unwrap();
    assert_eq!(ops::head_sha(&git, dir.path()).unwrap(), first);
    ops::reset_hard(&git, dir.path(), &previous, true).unwrap();
    let text = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    assert_eq!(text, "dos\n");
    assert!(ops::reset_hard(&git, dir.path(), &first, false).is_err());
}

#[test]
fn amend_message_head_and_body() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "primero");
    let sha = ops::head_sha(&git, dir.path()).unwrap();
    ops::amend_message(&git, dir.path(), &sha, "primero\n\nCo-authored-by: Ana <ana@example.com>\n").unwrap();
    let head = ops::head_sha(&git, dir.path()).unwrap();
    let msg = ops::commit_message(&git, dir.path(), &head).unwrap();
    assert!(msg.contains("primero"), "{msg}");
    assert!(msg.contains("Co-authored-by: Ana <ana@example.com>"), "{msg}");
    assert!(ops::amend_message(&git, dir.path(), &sha, "   \n").is_err());
}

#[test]
fn amend_message_rewords_ancestors() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "primero");
    let first = ops::head_sha(&git, dir.path()).unwrap();
    commit_file(&git, dir.path(), "a.txt", "dos\n", "segundo");
    fs::write(dir.path().join("sucio.txt"), "x\n").unwrap();
    assert!(ops::amend_message(&git, dir.path(), &first, "primero reescrito").is_err());
    fs::remove_file(dir.path().join("sucio.txt")).unwrap();
    ops::amend_message(&git, dir.path(), &first, "primero reescrito").unwrap();
    let log = gitrun::run_ok(&git, dir.path(), &["log", "--format=%s"], &[], None).unwrap();
    let text = log.text();
    let subjects: Vec<&str> = text.lines().collect();
    assert!(subjects.contains(&"primero reescrito"), "{subjects:?}");
    assert!(subjects.contains(&"segundo"), "{subjects:?}");
    assert!(!subjects.contains(&"primero"), "{subjects:?}");
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "dos\n");
}

#[test]
fn amend_message_rejects_foreign_commit() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    run(&git, dir.path(), &["branch", "feature"]);
    run(&git, dir.path(), &["switch", "feature"]);
    commit_file(&git, dir.path(), "b.txt", "feat\n", "feat");
    let foreign = ops::head_sha(&git, dir.path()).unwrap();
    run(&git, dir.path(), &["switch", "main"]);
    commit_file(&git, dir.path(), "c.txt", "main\n", "en main");
    assert!(ops::amend_message(&git, dir.path(), &foreign, "otro").is_err());
}

#[test]
fn log_page_reads_history() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "primero");
    commit_file(&git, dir.path(), "a.txt", "dos\n", "segundo");
    let page = ops::log_page(&git, dir.path(), 0, Vec::new()).unwrap();
    assert!(page.commits.len() >= 2, "{:?}", page.commits);
    assert_eq!(page.commits[0].summary, "segundo");
    assert!(!page.commits[0].parents.is_empty());
}

#[test]
fn lanes_continue_across_pages() {
    let mut first = vec![node("c4", &["c2", "c3"]), node("c2", &["c1"])];
    let mut open = Vec::new();
    graph::place(&mut first, &mut open);
    let mut second = vec![node("c3", &["c1"]), node("c1", &[])];
    graph::place(&mut second, &mut open);
    assert_eq!(first[0].lane, 0);
    assert_eq!(first[0].parent_lanes, vec![0, 1]);
    assert_eq!(second[0].lane, 1);
    assert_eq!(second[1].lane, 0);
}

#[test]
fn big_diff_hides_body_and_rejects_escape() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    fs::write(dir.path().join("grande.txt"), vec![b'a'; 1_048_577]).unwrap();
    run(&git, dir.path(), &["add", "grande.txt"]);
    let diff = ops::diff_file(&git, dir.path(), "grande.txt", true).unwrap();
    assert!(diff.too_big);
    assert!(diff.text.is_empty());
    assert!(ops::open_external(dir.path(), "../fuera.txt").is_err());
}

#[test]
fn push_to_local_remote_without_token() {
    let _lock = home_lock();
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    let bare = tempfile::tempdir().unwrap();
    run(&git, bare.path(), &["init", "--bare"]);
    let remote = bare.path().to_string_lossy().to_string();
    run(&git, dir.path(), &["remote", "add", "origin", &remote]);
    run(&git, dir.path(), &["push", "-u", "origin", "HEAD"]);
    let args = ops::push_command_args(Path::new("C:/StashMango/stashmango.exe"));
    let secret = "ghp_supersecreto";
    assert!(args.iter().all(|arg| !arg.contains(secret)));
    let spaced = ops::push_command_args(Path::new("C:/Program Files/StashMango/stashmango.exe"));
    assert!(
        spaced
            .iter()
            .any(|arg| arg == "credential.helper=!'C:/Program Files/StashMango/stashmango.exe'"),
        "{spaced:?}"
    );
    let home = tempfile::tempdir().unwrap();
    // El mutex de estas pruebas evita la carrera que hace inseguro set_var.
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    store::remember(dir.path(), "main").unwrap();
    let json = fs::read_to_string(home.path().join("recents.json")).unwrap();
    assert!(!json.contains(secret));
    assert!(secret::validate_token(secret).is_ok());
    assert!(secret::validate_token("con espacio").is_err());
}

#[test]
fn push_without_upstream_asks_for_remote() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    run(&git, dir.path(), &["checkout", "-b", "feature/nueva"]);
    let bare = tempfile::tempdir().unwrap();
    run(&git, bare.path(), &["init", "--bare"]);
    let remote = bare.path().to_string_lossy().to_string();
    run(&git, dir.path(), &["remote", "add", "origin", &remote]);
    let res = ops::sync(&git, dir.path(), "push", None, None, None, None, true).unwrap();
    match res {
        ops::SyncResult::NeedsUpstream { branch, remotes } => {
            assert_eq!(branch, "feature/nueva");
            assert_eq!(remotes, vec!["origin".to_string()]);
        }
        ops::SyncResult::Done { .. } => panic!("debió pedir el remoto"),
    }
    let done = ops::sync(&git, dir.path(), "push", None, None, None, Some("origin"), true).unwrap();
    assert!(matches!(done, ops::SyncResult::Done { .. }));
    let refs = ops::branches(&git, dir.path()).unwrap();
    assert!(refs.iter().any(|item| item.name == "origin/feature/nueva" && item.remote));
}

#[test]
fn git_credential_rejects_unknown_host_without_echoing_it() {
    let git = git();
    let err = ops::git_credential_password(&git, "evil.example").unwrap_err();
    assert_eq!(err, "Ese servicio no está soportado.");
    assert!(!err.contains("evil"));
    assert!(!err.contains("ghp_"));
}

#[test]
fn remote_parser_knows_the_three_forges() {
    let gh = prs::parse_remote("git@github.com:eduartedev/StashMango.git").unwrap();
    assert_eq!(gh.forge, "github");
    assert_eq!(gh.owner, "eduartedev");
    let gl = prs::parse_remote("https://gitlab.com/grupo/equipo/app.git").unwrap();
    assert_eq!(gl.forge, "gitlab");
    assert_eq!(gl.name, "app");
    let bb = prs::parse_remote("https://bitbucket.org/ws/repo").unwrap();
    assert_eq!(bb.forge, "bitbucket");
}

#[test]
fn default_profile_is_present_and_tokens_stay_out_of_the_file() {
    let _lock = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let file = store::profiles().unwrap();
    assert_eq!(file.profiles[0].id, "default");
    assert_eq!(file.profiles[0].label, "default");
    assert!(store::delete_profile("default").is_err());
    store::save_profile(Profile {
        id: "default".into(),
        label: "default".into(),
        name: "Mango".into(),
        email: "mango@example.com".into(),
    })
    .unwrap();
    let again = store::profile_for(Path::new("C:/repos/sin-enlace")).unwrap();
    assert_eq!(again.unwrap().email, "mango@example.com");
    store::set_repo_profile(Path::new("C:/repos/sin-enlace"), None).unwrap();
    assert!(store::profile_for(Path::new("C:/repos/sin-enlace")).unwrap().is_none());
    let account = secret::token_account("default", "github.com").unwrap();
    let other = secret::token_account("otro", "github.com").unwrap();
    assert_eq!(account, "default@github.com");
    assert_ne!(account, other);
    let json = fs::read_to_string(home.path().join("profiles.json")).unwrap();
    assert!(!json.contains("ghp_"));
    assert!(!json.contains("token"));
}

#[test]
fn layout_roundtrip_keeps_closed_columns() {
    let _lock = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let fresh = store::layout().unwrap();
    assert!(fresh.side && fresh.detail);
    store::save_layout(&store::Columns {
        side: false,
        detail: true,
        side_width: 9000,
        detail_width: 400,
        refs_width: 10,
        graph_width: 4000,
        graph_columns: vec!["hash".into(), "nope".into(), "refs".into()],
    })
    .unwrap();
    let again = store::layout().unwrap();
    assert!(!again.side && again.detail);
    assert_eq!(again.side_width, 480);
    assert_eq!(again.detail_width, 400);
    assert_eq!(again.refs_width, 140);
    assert_eq!(again.graph_width, 720);
    assert_eq!(again.graph_columns, vec!["refs".to_string(), "hash".to_string()]);
    fs::write(home.path().join("layout.json"), r#"{"side":false,"detail":true}"#).unwrap();
    let partial = store::layout().unwrap();
    assert!(!partial.side && partial.detail);
    assert_eq!(partial.side_width, 268);
    assert_eq!(
        partial.graph_columns,
        vec!["refs".to_string(), "graph".to_string(), "message".to_string(), "date".to_string()]
    );
    let json = fs::read_to_string(home.path().join("layout.json")).unwrap();
    assert!(json.contains("\"side\":false"));
    assert!(!json.contains("token"));
    fs::write(home.path().join("layout.json"), "{").unwrap();
    let broken = store::layout().unwrap();
    assert!(broken.side && broken.detail);
}

#[test]
fn profile_roundtrip_has_no_token_field() {
    let _lock = home_lock();
    let home = tempfile::tempdir().unwrap();
    // El mutex de estas pruebas evita la carrera que hace inseguro set_var.
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    store::save_profile(Profile {
        id: "1".into(),
        label: "Personal".into(),
        name: "Mango".into(),
        email: "mango@example.com".into(),
    })
    .unwrap();
    let json = fs::read_to_string(home.path().join("profiles.json")).unwrap();
    assert!(!json.contains("token"));
    assert!(json.contains("mango@example.com"));
}

#[test]
fn templates_roundtrip_keeps_merge_text() {
    let _lock = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let fresh = store::templates().unwrap();
    assert_eq!(fresh.merge, "Merge branch '{branch}' into {current}");
    let mut saved = store::Templates::default();
    saved.commit = "WIP: ".into();
    store::save_templates(&saved).unwrap();
    let loaded = store::templates().unwrap();
    assert_eq!(loaded.commit, "WIP: ");
    fs::write(home.path().join("templates.json"), "{").unwrap();
    let broken = store::templates().unwrap();
    assert_eq!(broken.merge, "Merge branch '{branch}' into {current}");
}

#[test]
fn merge_uses_custom_message() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    run(&git, dir.path(), &["branch", "lado"]);
    run(&git, dir.path(), &["switch", "lado"]);
    fs::write(dir.path().join("b.txt"), "extra\n").unwrap();
    run(&git, dir.path(), &["add", "b.txt"]);
    run(&git, dir.path(), &["commit", "-m", "lado"]);
    run(&git, dir.path(), &["switch", "main"]);
    ops::merge(&git, dir.path(), "lado", "Merge branch 'lado' into main").unwrap();
    let log = gitrun::run_ok(&git, dir.path(), &["log", "-1", "--format=%s"], &[], None).unwrap();
    assert_eq!(log.text().trim(), "Merge branch 'lado' into main");
}

#[test]
fn preview_file_covers_untracked_image_and_commit() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "hola\n", "init");
    let sha = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    fs::write(dir.path().join("nuevo.txt"), "sin seguimiento\n").unwrap();
    let untracked = ops::preview_file(&git, dir.path(), "nuevo.txt", false, "").unwrap();
    assert_eq!(untracked.kind, "text");
    assert!(untracked.text.contains("sin seguimiento"), "{}", untracked.text);

    fs::write(dir.path().join("pic.png"), TINY_PNG).unwrap();
    let image = ops::preview_file(&git, dir.path(), "pic.png", false, "").unwrap();
    assert_eq!(image.kind, "image");
    assert_eq!(image.media, "image/png");
    assert!(!image.data.is_empty());

    let commit = ops::preview_file(&git, dir.path(), "a.txt", false, &sha).unwrap();
    assert_eq!(commit.kind, "diff");
    assert_eq!(commit.sha, sha);
    assert!(commit.text.contains("hola") || commit.text.contains("a.txt"), "{}", commit.text);
}

const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
    0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
    0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
    0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn node(id: &str, parents: &[&str]) -> CommitNode {
    CommitNode {
        id: id.into(),
        parents: parents.iter().map(|p| (*p).to_string()).collect(),
        summary: id.into(),
        author: String::new(),
        email: String::new(),
        time: 0,
        refs: String::new(),
        lane: 0,
        parent_lanes: Vec::new(),
    }
}

#[test]
fn replay_refuses_dirty_worktree() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "init");
    let base = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    commit_file(&git, dir.path(), "a.txt", "dos\n", "segundo");
    let head = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    fs::write(dir.path().join("a.txt"), "cambios sin guardar\n").unwrap();
    let err = ops::replay(
        &git,
        dir.path(),
        &base,
        &[ops::ReplayStep {
            sha: head.clone(),
            action: "pick".into(),
            message: None,
        }],
    )
    .unwrap_err();
    assert!(err.contains("cambios"), "{err}");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "cambios sin guardar\n"
    );
    let now = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None).unwrap();
    assert_eq!(now.text().trim(), head);
}

#[test]
fn replay_rolls_back_when_a_pick_conflicts() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "base\n", "init");
    let base = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    commit_file(&git, dir.path(), "a.txt", "A\n", "A");
    let sha_a = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    run(&git, dir.path(), &["checkout", "-b", "otra", &base]);
    commit_file(&git, dir.path(), "a.txt", "B\n", "B");
    let sha_b = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    run(&git, dir.path(), &["checkout", "main"]);
    let saved = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None)
        .unwrap()
        .text()
        .trim()
        .to_string();
    assert_eq!(saved, sha_a);
    let step = |sha: &str| ops::ReplayStep {
        sha: sha.to_string(),
        action: "pick".into(),
        message: None,
    };
    let err = ops::replay(&git, dir.path(), &base, &[step(&sha_b), step(&sha_a)]).unwrap_err();
    assert!(!err.is_empty());
    let now = gitrun::run_ok(&git, dir.path(), &["rev-parse", "HEAD"], &[], None).unwrap();
    assert_eq!(now.text().trim(), saved);
    assert!(ops::status(&git, dir.path()).unwrap().is_empty());
}

#[test]
fn amend_message_rolls_back_when_rewrite_fails() {
    let _lock = home_lock();
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "uno\n", "primero");
    let first = ops::head_sha(&git, dir.path()).unwrap();
    commit_file(&git, dir.path(), "a.txt", "dos\n", "segundo");
    let saved = ops::head_sha(&git, dir.path()).unwrap();
    run(&git, dir.path(), &["config", "commit.gpgsign", "true"]);
    run(&git, dir.path(), &["config", "gpg.program", "stashmango-gpg-missing"]);
    repo_trust::set_trusted(dir.path(), true).unwrap();
    assert!(ops::amend_message(&git, dir.path(), &first, "primero reescrito").is_err());
    assert_eq!(ops::head_sha(&git, dir.path()).unwrap(), saved);
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "dos\n");
    assert!(ops::status(&git, dir.path()).unwrap().is_empty());
    let log = gitrun::run_ok(&git, dir.path(), &["log", "--format=%s"], &[], None).unwrap();
    let text = log.text();
    let subjects: Vec<&str> = text.lines().collect();
    assert!(subjects.contains(&"primero"), "{subjects:?}");
    assert!(!subjects.contains(&"primero reescrito"), "{subjects:?}");
}

#[test]
fn check_branch_and_remote_reject_flag_like_names() {
    let (git, dir) = repo();
    for name in ["--abort", "--force", "-p"] {
        assert!(ops::check_branch(&git, dir.path(), name).is_err(), "{name}");
    }
    for remote in ["--evil", "-p"] {
        let err = ops::sync(&git, dir.path(), "push", None, None, None, Some(remote), true).unwrap_err();
        assert!(err.contains("remoto"), "{err}");
    }
}

#[test]
fn relative_paths_reject_escape_and_dot_git() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "x\n", "init");
    for bad in ["../a.txt", "C:temp", ".git/config"] {
        assert!(ops::stage_file(&git, dir.path(), bad, true).is_err(), "{bad}");
    }
    #[cfg(windows)]
    {
        assert!(ops::stage_file(&git, dir.path(), r"/Windows/win.ini", true).is_err());
    }
}

#[test]
fn remote_parser_rejects_spoofed_hosts() {
    assert!(prs::parse_remote("https://evil.example?@github.com/o/r").is_none());
    assert!(prs::parse_remote("https://evil.example#@github.com/o/r").is_none());
}

#[test]
fn http_agent_does_not_follow_redirects() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let body = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: 0\r\n\r\n";
        let _ = stream.write_all(body.as_bytes());
    });
    let url = format!("http://127.0.0.1:{port}/");
    let code = prs::probe_get(&url).unwrap();
    assert_eq!(code, 302);
}

#[test]
fn repo_trust_pins_until_accepted() {
    let _lock = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let (git, dir) = repo();
    run(
        &git,
        dir.path(),
        &["config", "--local", "core.sshCommand", "ssh"],
    );
    let risky = repo_trust::scan_risky_config(&git, dir.path()).unwrap();
    assert!(!risky.is_empty(), "{risky:?}");
    let opened = ops::open_repo(&git, dir.path()).unwrap();
    assert!(!opened.risky_config.is_empty());
    assert!(opened.needs_config_trust);
    assert!(repo_trust::pins_active(&git, dir.path()).unwrap());
    let pins = repo_trust::pin_args(&git, dir.path()).unwrap();
    assert!(!pins.is_empty(), "{pins:?}");
    repo_trust::set_trusted(dir.path(), true).unwrap();
    assert!(!repo_trust::pins_active(&git, dir.path()).unwrap());
    ops::set_repo_config_trusted(&git, dir.path(), true).unwrap();
}

#[test]
fn init_rejects_destination_inside_work_tree() {
    let (git, dir) = repo();
    commit_file(&git, dir.path(), "a.txt", "x\n", "init");
    let nested = dir.path().join("hijo");
    fs::create_dir_all(&nested).unwrap();
    let err = ops::init_repo(&git, nested.to_str().unwrap()).unwrap_err();
    assert!(err.contains("work tree"), "{err}");
}

#[test]
fn askpass_file_is_private_and_removed() {
    let path = ops::write_askpass_file_for_test("secret").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    assert!(path.exists());
    fs::remove_file(&path).unwrap();
}

#[test]
fn forget_removes_only_that_recent() {
    let _guard = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    store::remember(first.path(), "main").unwrap();
    store::remember(second.path(), "dev").unwrap();
    store::forget(first.path()).unwrap();
    let list = store::recents().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].path, stored_path_key(second.path()));
    assert_eq!(list[0].branch, "dev");
    assert!(second.path().exists());
}

#[test]
fn forget_unknown_path_is_noop() {
    let _guard = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let dir = tempfile::tempdir().unwrap();
    store::remember(dir.path(), "main").unwrap();
    store::forget(Path::new("C:/no/existe/este/repo")).unwrap();
    assert_eq!(store::recents().unwrap().len(), 1);
}

#[test]
fn forget_persists_across_reads() {
    let _guard = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let gone = tempfile::tempdir().unwrap();
    let kept = tempfile::tempdir().unwrap();
    store::remember(gone.path(), "main").unwrap();
    store::remember(kept.path(), "main").unwrap();
    store::forget(gone.path()).unwrap();
    let json = fs::read_to_string(home.path().join("recents.json")).unwrap();
    assert!(!json.contains(&gone.path().canonicalize().unwrap().to_string_lossy().to_string()));
    let gone_text = stored_path_key(gone.path());
    assert!(store::recents().unwrap().iter().all(|item| item.path != gone_text));
    store::remember(gone.path(), "otra").unwrap();
    assert_eq!(store::recents().unwrap().len(), 2);
}

#[test]
fn remember_stores_path_without_verbatim_prefix() {
    let _guard = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let dir = tempfile::tempdir().unwrap();
    store::remember(dir.path(), "main").unwrap();
    let stored = store::recents().unwrap()[0].path.clone();
    assert!(!stored.contains("?"), "{stored}");
    assert!(!stored.contains('\\'), "{stored}");
    let canonical = dir.path().canonicalize().unwrap();
    let expected = canonical.to_string_lossy().replace('\\', "/");
    let expected = expected.trim_start_matches("//?/").to_string();
    assert_eq!(stored, expected);
}

fn stored_path_key(path: &Path) -> String {
    let canon = path.canonicalize().unwrap();
    let text = canon.to_string_lossy().replace('\\', "/");
    text.trim_start_matches("//?/").to_string()
}

#[test]
fn forget_reports_error_and_keeps_recent_when_write_fails() {
    let _guard = home_lock();
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("STASHMANGO_HOME", home.path()); }
    let dir = tempfile::tempdir().unwrap();
    store::remember(dir.path(), "main").unwrap();
    let file = home.path().join("recents.json");
    let mut perms = fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&file, perms.clone()).unwrap();
    assert!(store::forget(dir.path()).is_err());
    let mut writable = perms.clone();
    writable.set_readonly(false);
    fs::set_permissions(&file, writable).unwrap();
    assert_eq!(store::recents().unwrap().len(), 1);
}
