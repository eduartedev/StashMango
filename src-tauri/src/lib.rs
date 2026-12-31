pub mod gitflow_scripts;
pub mod gitrun;
pub mod graph;
pub mod ops;
pub mod repo_trust;
pub mod patch;
pub mod pathcfg;
pub mod prs;
pub mod secret;
pub mod store;
pub mod watch;

use ops::ReplayStep;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State};

struct AppState {
    git: gitrun::Git,
    repo: Mutex<Option<PathBuf>>,
    undo: Mutex<HashMap<PathBuf, String>>,
    watch: Mutex<Option<notify::RecommendedWatcher>>,
}

fn store_undo(map: &mut HashMap<PathBuf, String>, root: &Path, sha: String) {
    map.insert(root.to_path_buf(), sha);
}

fn take_undo(map: &mut HashMap<PathBuf, String>, root: &Path) -> Option<String> {
    map.remove(root)
}

#[derive(Deserialize)]
struct LinePick {
    hunk: usize,
    line: usize,
}

fn repo_path(state: &AppState) -> Result<PathBuf, String> {
    state
        .repo
        .lock()
        .map_err(|_| "El estado de la app está ocupado.".to_string())?
        .clone()
        .ok_or_else(|| "Abre un repositorio primero.".to_string())
}

fn identity(root: &std::path::Path) -> Result<(Option<String>, Option<String>), String> {
    match store::profile_for(root)? {
        Some(profile) if !profile.name.is_empty() && !profile.email.is_empty() => {
            Ok((Some(profile.name), Some(profile.email)))
        }
        _ => Ok((None, None)),
    }
}

fn profile_id_for(root: &std::path::Path) -> Result<String, String> {
    Ok(store::profile_for(root)?
        .map(|profile| profile.id)
        .unwrap_or_else(|| store::DEFAULT_ID.to_string()))
}

#[tauri::command(async)]
fn open_repo(app: AppHandle, state: State<AppState>, path: String) -> Result<ops::RepoInfo, String> {
    let info = ops::open_repo(&state.git.bin, PathBuf::from(&path).as_path())?;
    enter_repo(&app, &state, info)
}

#[tauri::command(async)]
fn set_repo_config_trust(state: State<AppState>, trusted: bool) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    let info = ops::set_repo_config_trusted(&state.git.bin, &root, trusted)?;
    Ok(info)
}

#[tauri::command(async)]
fn recents() -> Result<Vec<store::Recent>, String> {
    store::recents()
}

#[tauri::command(async)]
fn forget_recent(path: String) -> Result<(), String> {
    store::forget(Path::new(&path))
}

fn enter_repo(app: &AppHandle, state: &AppState, info: ops::RepoInfo) -> Result<ops::RepoInfo, String> {
    let root = PathBuf::from(&info.path);
    store::remember(&root, &info.branch)?;
    *state.repo.lock().map_err(|e| e.to_string())? = Some(root.clone());
    if !info.needs_config_trust {
        let _ = ops::maybe_enable_fsmonitor(&state.git.bin, &root);
    }
    let git_dir = ops::git_dir(&state.git.bin, &root).unwrap_or_else(|_| root.join(".git"));
    let mut slot = state.watch.lock().map_err(|e| e.to_string())?;
    *slot = None;
    if let Ok(started) = watch::start(app.clone(), root, git_dir) {
        *slot = Some(started);
    }
    Ok(info)
}

#[tauri::command(async)]
fn init_repo(app: AppHandle, state: State<AppState>, path: String) -> Result<ops::RepoInfo, String> {
    let info = ops::init_repo(&state.git.bin, &path)?;
    enter_repo(&app, &state, info)
}

#[tauri::command(async)]
fn clone_repo(app: AppHandle, state: State<AppState>, url: String, dest: String) -> Result<ops::RepoInfo, String> {
    let info = ops::clone_repo(&state.git.bin, &url, &dest)?;
    enter_repo(&app, &state, info)
}

#[tauri::command(async)]
fn layout() -> Result<store::Columns, String> {
    store::layout()
}

#[tauri::command(async)]
fn save_layout(layout: store::Columns) -> Result<(), String> {
    store::save_layout(&layout)
}

#[tauri::command(async)]
fn templates() -> Result<store::Templates, String> {
    store::templates()
}

#[tauri::command(async)]
fn save_templates(templates: store::Templates) -> Result<store::Templates, String> {
    store::save_templates(&templates)
}

#[tauri::command(async)]
fn preferences() -> Result<store::Preferences, String> {
    store::preferences()
}

#[tauri::command(async)]
fn save_preferences(preferences: store::Preferences) -> Result<store::Preferences, String> {
    store::save_preferences(&preferences)
}

#[tauri::command(async)]
fn refresh(state: State<AppState>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    let info = ops::info(&state.git.bin, &root)?;
    store::remember(&root, &info.branch)?;
    Ok(info)
}

#[tauri::command(async)]
fn log_page(state: State<AppState>, skip: usize, open_lanes: Vec<Option<String>>) -> Result<ops::LogPage, String> {
    let root = repo_path(&state)?;
    ops::log_page(&state.git.bin, &root, skip, open_lanes)
}

#[tauri::command(async)]
fn diff_file(state: State<AppState>, path: String, cached: bool, sha: Option<String>) -> Result<ops::DiffResult, String> {
    let root = repo_path(&state)?;
    ops::preview_file(&state.git.bin, &root, &path, cached, sha.as_deref().unwrap_or(""))
}

#[tauri::command(async)]
fn stage_file(state: State<AppState>, path: String, stage: bool) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::stage_file(&state.git.bin, &root, &path, stage)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn apply_selection(
    state: State<AppState>,
    path: String,
    cached: bool,
    hunks: Vec<usize>,
    lines: Vec<LinePick>,
) -> Result<(), String> {
    let root = repo_path(&state)?;
    let pairs: Vec<(usize, usize)> = lines.into_iter().map(|l| (l.hunk, l.line)).collect();
    ops::apply_selection(&state.git.bin, &root, &path, cached, &hunks, &pairs)
}

#[tauri::command(async)]
fn commit(state: State<AppState>, message: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    let (name, email) = identity(&root)?;
    let skip_hooks = ops::local_config(&state.git.bin, &root, "stashmango.skipHooks")? == "true";
    ops::commit(
        &state.git.bin,
        &root,
        &message,
        name.as_deref(),
        email.as_deref(),
        skip_hooks,
    )?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn branches(state: State<AppState>) -> Result<Vec<ops::BranchRef>, String> {
    let root = repo_path(&state)?;
    ops::branches(&state.git.bin, &root)
}

#[tauri::command(async)]
fn repo_gitflow(state: State<AppState>) -> Result<ops::GitFlow, String> {
    let root = repo_path(&state)?;
    ops::gitflow(&state.git.bin, &root)
}

#[tauri::command(async)]
fn set_repo_gitflow(state: State<AppState>, flow: ops::GitFlow) -> Result<ops::GitFlow, String> {
    let root = repo_path(&state)?;
    ops::set_gitflow(&state.git.bin, &root, flow)
}

#[tauri::command(async)]
fn gitflow_init(state: State<AppState>) -> Result<ops::GitFlow, String> {
    let root = repo_path(&state)?;
    let flow = ops::gitflow(&state.git.bin, &root)?;
    ops::gitflow_init(&state.git.bin, &root, &flow)?;
    ops::gitflow(&state.git.bin, &root)
}

#[tauri::command(async)]
fn gitflow_ensure(state: State<AppState>) -> Result<bool, String> {
    let root = repo_path(&state)?;
    if ops::gitflow_cli(&state.git.bin, &root) {
        return Ok(false);
    }
    ops::gitflow_install(&state.git.bin, &root)?;
    #[cfg(windows)]
    let _ = pathcfg::set_user_path(&ops::gitflow_dir(), true);
    #[cfg(not(windows))]
    let _ = ops::link_gitflow_bin();
    Ok(true)
}

#[tauri::command(async)]
fn gitflow_start(state: State<AppState>, kind: String, name: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::gitflow_start(&state.git.bin, &root, &kind, &name)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn gitflow_finish(
    state: State<AppState>,
    kind: String,
    name: String,
    message: String,
) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::gitflow_finish(&state.git.bin, &root, &kind, &name, &message)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn repo_live(state: State<AppState>) -> Result<ops::RepoLive, String> {
    let root = repo_path(&state)?;
    ops::repo_live(&state.git.bin, &root)
}

#[tauri::command(async)]
fn set_repo_skip_hooks(state: State<AppState>, skip: bool) -> Result<ops::RepoLive, String> {
    let root = repo_path(&state)?;
    ops::set_skip_hooks(&state.git.bin, &root, skip)
}

#[tauri::command(async)]
fn set_repo_hooks_dir(state: State<AppState>, path: String) -> Result<ops::RepoLive, String> {
    let root = repo_path(&state)?;
    ops::set_hooks_dir(&state.git.bin, &root, &path)
}

#[tauri::command(async)]
fn create_branch(state: State<AppState>, name: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::create_branch(&state.git.bin, &root, &name)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn repo_log(state: State<AppState>, limit: Option<usize>) -> Result<String, String> {
    let root = repo_path(&state)?;
    ops::log_text(&state.git.bin, &root, limit.unwrap_or(300))
}

#[tauri::command(async)]
fn create_branch_at(state: State<AppState>, name: String, sha: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::create_branch_at(&state.git.bin, &root, &name, &sha)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn checkout_commit(state: State<AppState>, sha: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::checkout_commit(&state.git.bin, &root, &sha)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn switch_branch(state: State<AppState>, name: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::switch_branch(&state.git.bin, &root, &name)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn delete_branch(state: State<AppState>, name: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::delete_branch(&state.git.bin, &root, &name)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn create_tag(state: State<AppState>, name: String, message: Option<String>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::create_tag(&state.git.bin, &root, &name, message.as_deref())?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn resolve_ref(state: State<AppState>, name: String) -> Result<String, String> {
    let root = repo_path(&state)?;
    ops::resolve_ref(&state.git.bin, &root, &name)
}

#[tauri::command(async)]
fn branch_shas(state: State<AppState>) -> Result<Vec<(String, String)>, String> {
    let root = repo_path(&state)?;
    ops::branch_shas(&state.git.bin, &root)
}

#[tauri::command(async)]
fn worktrees(state: State<AppState>) -> Result<Vec<ops::Worktree>, String> {
    let root = repo_path(&state)?;
    ops::worktrees(&state.git.bin, &root)
}

#[tauri::command(async)]
fn add_worktree(state: State<AppState>, path: String, branch: String) -> Result<Vec<ops::Worktree>, String> {
    let root = repo_path(&state)?;
    let path = ops::normalize_worktree_path(PathBuf::from(path).as_path(), false)?;
    ops::add_worktree(&state.git.bin, &root, &path, &branch)?;
    ops::worktrees(&state.git.bin, &root)
}

#[tauri::command(async)]
fn remove_worktree(state: State<AppState>, path: String, confirm: bool) -> Result<Vec<ops::Worktree>, String> {
    let root = repo_path(&state)?;
    let path = ops::normalize_worktree_path(PathBuf::from(path).as_path(), true)?;
    ops::remove_worktree(&state.git.bin, &root, &path, confirm)?;
    ops::worktrees(&state.git.bin, &root)
}

#[tauri::command(async)]
fn stash_list(state: State<AppState>) -> Result<Vec<String>, String> {
    let root = repo_path(&state)?;
    ops::stash_list(&state.git.bin, &root)
}

#[tauri::command(async)]
fn stash_refs(state: State<AppState>) -> Result<Vec<ops::StashRef>, String> {
    let root = repo_path(&state)?;
    ops::stash_refs(&state.git.bin, &root)
}

#[tauri::command(async)]
fn stash_push(state: State<AppState>, message: String, staged: Option<bool>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::stash_push(&state.git.bin, &root, &message, staged.unwrap_or(false))?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn stash_apply(state: State<AppState>, id: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::stash_apply(&state.git.bin, &root, &id)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn stash_pop(state: State<AppState>, id: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::stash_pop_at(&state.git.bin, &root, &id)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn stash_drop(state: State<AppState>, id: String, confirm: bool) -> Result<Vec<String>, String> {
    let root = repo_path(&state)?;
    ops::stash_drop_at(&state.git.bin, &root, &id, confirm)?;
    ops::stash_list(&state.git.bin, &root)
}

#[tauri::command(async)]
fn merge(state: State<AppState>, branch: String, message: Option<String>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    let out = ops::merge(&state.git.bin, &root, &branch, message.as_deref().unwrap_or(""))?;
    if !out.ok() && !merge_keeps_conflict(&out.err_text()) {
        return Err(out.err_text());
    }
    ops::info(&state.git.bin, &root)
}

fn merge_keeps_conflict(err: &str) -> bool {
    let err = err.to_lowercase();
    err.contains("conflict") || err.contains("automatic merge failed")
}

#[tauri::command(async)]
fn rebase_branch(state: State<AppState>, upstream: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::rebase(&state.git.bin, &root, &upstream)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn replay(state: State<AppState>, base: String, steps: Vec<ReplayStep>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::replay(&state.git.bin, &root, &base, &steps)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn cherry_pick(state: State<AppState>, sha: String, message: Option<String>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::cherry_pick(&state.git.bin, &root, &sha, message.as_deref().unwrap_or(""))?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn reset_hard(state: State<AppState>, target: String, confirm: bool) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    let previous = ops::reset_hard(&state.git.bin, &root, &target, confirm)?;
    let mut undo = state.undo.lock().map_err(|e| e.to_string())?;
    store_undo(&mut undo, &root, previous);
    drop(undo);
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn undo_reset(state: State<AppState>) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    let mut undo = state.undo.lock().map_err(|e| e.to_string())?;
    let previous = take_undo(&mut undo, &root).ok_or("No hay un commit anterior en esta sesión.")?;
    if let Err(err) = ops::reset_hard(&state.git.bin, &root, &previous, true) {
        store_undo(&mut undo, &root, previous);
        return Err(err);
    }
    drop(undo);
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn conflict_text(state: State<AppState>, path: String) -> Result<ops::ConflictText, String> {
    let root = repo_path(&state)?;
    ops::conflict_text(&state.git.bin, &root, &path)
}

#[tauri::command(async)]
fn resolve_side(state: State<AppState>, path: String, ours: bool, confirm: bool) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::resolve_side(&state.git.bin, &root, &path, ours, confirm)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn write_result(state: State<AppState>, path: String, text: String) -> Result<(), String> {
    let root = repo_path(&state)?;
    ops::write_result(&state.git.bin, &root, &path, &text)
}

#[tauri::command(async)]
fn mark_resolved(state: State<AppState>, path: String) -> Result<ops::RepoInfo, String> {
    let root = repo_path(&state)?;
    ops::mark_resolved(&state.git.bin, &root, &path)?;
    ops::info(&state.git.bin, &root)
}

#[tauri::command(async)]
fn network(
    state: State<AppState>,
    action: String,
    passphrase: Option<String>,
    push_remote: Option<String>,
    interactive: Option<bool>,
) -> Result<ops::SyncResult, String> {
    let root = repo_path(&state)?;
    let url = ops::remote_url(&state.git.bin, &root)?;
    let host = prs::parse_remote(&url).map(|remote| remote.host);
    let repo_profile = profile_id_for(&root)?;
    let profile_id = match host.as_deref() {
        Some(h) if !secret::has_token(&repo_profile, h) => store::profiles()
            .map(|file| file.profiles)
            .unwrap_or_default()
            .into_iter()
            .map(|profile| profile.id)
            .find(|id| secret::has_token(id, h))
            .unwrap_or(repo_profile),
        _ => repo_profile,
    };
    let helper = if host.as_deref().is_some_and(|item| secret::has_token(&profile_id, item)) {
        std::env::current_exe().ok()
    } else {
        None
    };
    ops::sync(
        &state.git.bin,
        &root,
        &action,
        passphrase.as_deref(),
        helper.as_deref(),
        Some(&profile_id),
        push_remote.as_deref(),
        interactive.unwrap_or(true),
    )
}

#[tauri::command(async)]
fn remote(state: State<AppState>) -> Result<String, String> {
    let root = repo_path(&state)?;
    ops::remote_url(&state.git.bin, &root)
}

#[tauri::command(async)]
fn save_token(profile_id: String, host: String, token: String) -> Result<(), String> {
    secret::save_token(&profile_id, &host, &token)
}

#[tauri::command(async)]
fn has_token(profile_id: String, host: String) -> Result<bool, String> {
    Ok(secret::has_token(&profile_id, &host))
}

#[tauri::command(async)]
fn clear_token(profile_id: String, host: String) -> Result<(), String> {
    secret::clear_token(&profile_id, &host)
}

#[tauri::command(async)]
fn fill_git_token(state: State<AppState>, host: String) -> Result<String, String> {
    ops::git_credential_password(&state.git.bin, &host)
}

fn token_for(root: &std::path::Path, host: &str) -> Result<String, String> {
    let profile_id = profile_id_for(root)?;
    secret::read_token(&profile_id, host)?.ok_or("Falta un token de este perfil para ese host.".into())
}

#[tauri::command(async)]
fn list_prs(state: State<AppState>) -> Result<Vec<prs::PullRequest>, String> {
    let root = repo_path(&state)?;
    let url = ops::remote_url(&state.git.bin, &root)?;
    let remote = prs::parse_remote(&url).ok_or("El remoto no es GitHub, GitLab ni Bitbucket.")?;
    let token = token_for(&root, &remote.host)?;
    prs::list_prs(&url, &token)
}

#[tauri::command(async)]
fn create_pr(state: State<AppState>, title: String, head: String, base: String) -> Result<prs::PullRequest, String> {
    let root = repo_path(&state)?;
    let url = ops::remote_url(&state.git.bin, &root)?;
    let remote = prs::parse_remote(&url).ok_or("El remoto no es GitHub, GitLab ni Bitbucket.")?;
    let token = token_for(&root, &remote.host)?;
    prs::create_pr(&url, &token, &title, &head, &base)
}

#[tauri::command(async)]
fn merge_pr(state: State<AppState>, number: u64) -> Result<(), String> {
    let root = repo_path(&state)?;
    let url = ops::remote_url(&state.git.bin, &root)?;
    let remote = prs::parse_remote(&url).ok_or("El remoto no es GitHub, GitLab ni Bitbucket.")?;
    let token = token_for(&root, &remote.host)?;
    prs::merge_pr(&url, &token, number)
}

#[tauri::command(async)]
fn pr_diff(state: State<AppState>, number: u64) -> Result<String, String> {
    let root = repo_path(&state)?;
    let url = ops::remote_url(&state.git.bin, &root)?;
    let remote = prs::parse_remote(&url).ok_or("El remoto no es GitHub, GitLab ni Bitbucket.")?;
    let token = token_for(&root, &remote.host)?;
    prs::pr_diff(&url, &token, number)
}

#[tauri::command(async)]
fn profiles() -> Result<store::ProfilesFile, String> {
    store::profiles()
}

#[tauri::command(async)]
fn save_profile(profile: store::Profile) -> Result<store::ProfilesFile, String> {
    store::save_profile(profile)
}

#[tauri::command(async)]
fn delete_profile(id: String) -> Result<store::ProfilesFile, String> {
    store::delete_profile(&id)
}

#[tauri::command(async)]
fn set_repo_profile(state: State<AppState>, profile_id: Option<String>) -> Result<(), String> {
    let root = repo_path(&state)?;
    store::set_repo_profile(&root, profile_id.as_deref())
}

#[tauri::command(async)]
fn active_profile(state: State<AppState>) -> Result<Option<store::Profile>, String> {
    let root = repo_path(&state)?;
    store::profile_for(&root)
}

#[tauri::command(async)]
fn open_external(state: State<AppState>, path: String) -> Result<(), String> {
    let root = repo_path(&state)?;
    ops::open_external(&root, &path)
}

#[tauri::command(async)]
fn mergetool(state: State<AppState>, path: String) -> Result<(), String> {
    let root = repo_path(&state)?;
    ops::mergetool(&state.git.bin, &root, &path)
}

#[tauri::command(async)]
fn commit_files(state: State<AppState>, sha: String) -> Result<Vec<String>, String> {
    let root = repo_path(&state)?;
    ops::commit_files(&state.git.bin, &root, &sha)
}

#[tauri::command(async)]
fn commit_message(state: State<AppState>, sha: String) -> Result<String, String> {
    let root = repo_path(&state)?;
    ops::commit_message(&state.git.bin, &root, &sha)
}

#[tauri::command(async)]
fn amend_message(state: State<AppState>, sha: String, message: String) -> Result<(), String> {
    let root = repo_path(&state)?;
    ops::amend_message(&state.git.bin, &root, &sha, &message)
}

#[tauri::command(async)]
fn set_external_git(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let dir = gitrun::bundled_dir().ok_or("No hay Git portable en esta compilación.")?;
        return pathcfg::set_user_path(&dir, enabled);
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        let home = std::env::var("HOME").map_err(|_| "No hay carpeta de usuario.".to_string())?;
        let local = std::path::PathBuf::from(home).join(".local/bin");
        let path = std::env::var("PATH").unwrap_or_default();
        if !pathcfg::local_bin_on_path(&path, &local.to_string_lossy()) {
            return Err("Agrega ~/.local/bin al PATH y reinicia. StashMango no reescribe el archivo de la shell.".into());
        }
        let link = local.join("git");
        if enabled {
            let bin = gitrun::bundled_bin().ok_or("No hay Git portable en esta compilación.")?;
            if link.exists() {
                std::fs::remove_file(&link).map_err(|e| e.to_string())?;
            }
            std::os::unix::fs::symlink(&bin, &link).map_err(|e| e.to_string())?;
        } else if link.symlink_metadata().is_ok() {
            std::fs::remove_file(&link).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

pub fn credential(action: &str) {
    if action != "get" {
        return;
    }
    use std::io::Read;
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if let Ok(answer) = secret::credential_get(&input) {
        print!("{answer}");
    }
}

#[cfg(test)]
mod tests {
    use super::{merge_keeps_conflict, store_undo, take_undo};
    use std::collections::HashMap;
    use std::path::PathBuf;

    #[test]
    fn undo_stays_with_its_repo() {
        let mut map = HashMap::new();
        let first = PathBuf::from("uno");
        let second = PathBuf::from("dos");
        store_undo(&mut map, &first, "aaa".into());
        store_undo(&mut map, &second, "bbb".into());
        assert_eq!(take_undo(&mut map, &first).as_deref(), Some("aaa"));
        assert_eq!(map.get(&second).map(String::as_str), Some("bbb"));
        assert!(take_undo(&mut map, &first).is_none());
    }

    #[test]
    fn merge_only_swallows_a_real_conflict() {
        assert!(merge_keeps_conflict(
            "CONFLICT (content): Merge conflict in a.txt"
        ));
        assert!(merge_keeps_conflict(
            "Automatic merge failed; fix conflicts and then commit the result."
        ));
        assert!(!merge_keeps_conflict(
            "fatal: refusing to merge unrelated histories"
        ));
        assert!(!merge_keeps_conflict(
            "error: Your local changes to the following files would be overwritten by merge"
        ));
    }
}

pub fn askpass() {
    if let Ok(path) = std::env::var("STASHMANGO_SSH_PASS_FILE") {
        if let Ok(pass) = std::fs::read_to_string(path) {
            print!("{pass}");
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            git: gitrun::resolve().expect("Git no está instalado o la ruta no es absoluta."),
            repo: Mutex::new(None),
            undo: Mutex::new(HashMap::new()),
            watch: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            open_repo,
            recents,
            forget_recent,
            init_repo,
            clone_repo,
            layout,
            save_layout,
            templates,
            save_templates,
            preferences,
            save_preferences,
            refresh,
            log_page,
            diff_file,
            stage_file,
            apply_selection,
            commit,
            branches,
            repo_gitflow,
            set_repo_gitflow,
            gitflow_init,
            gitflow_ensure,
            gitflow_start,
            gitflow_finish,
            repo_live,
            set_repo_skip_hooks,
            set_repo_hooks_dir,
            create_branch,
            create_branch_at,
            create_tag,
            delete_branch,
            resolve_ref,
            branch_shas,
            repo_log,
            checkout_commit,
            switch_branch,
            worktrees,
            add_worktree,
            remove_worktree,
            stash_list,
            stash_refs,
            stash_push,
            stash_apply,
            stash_pop,
            stash_drop,
            merge,
            rebase_branch,
            replay,
            cherry_pick,
            reset_hard,
            undo_reset,
            conflict_text,
            resolve_side,
            write_result,
            mark_resolved,
            network,
            remote,
            save_token,
            has_token,
            clear_token,
            fill_git_token,
            list_prs,
            create_pr,
            merge_pr,
            pr_diff,
            profiles,
            save_profile,
            delete_profile,
            set_repo_profile,
            active_profile,
            open_external,
            mergetool,
            commit_files,
            commit_message,
            amend_message,
            set_external_git,
            set_repo_config_trust
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
