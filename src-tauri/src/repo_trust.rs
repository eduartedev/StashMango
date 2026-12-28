use crate::gitrun;
use crate::store;
use std::path::Path;

pub fn repo_key(root: &Path) -> Result<String, String> {
    root.canonicalize()
        .map_err(|_| "No se pudo resolver la ruta del repositorio.".to_string())
        .map(|p| p.to_string_lossy().to_string())
}

pub fn pins_active(git: &Path, root: &Path) -> Result<bool, String> {
    let key = repo_key(root)?;
    match store::repo_config_trusted(&key) {
        Some(true) => return Ok(false),
        Some(false) => return Ok(true),
        None => {}
    }
    Ok(!scan_risky_config(git, root)?.is_empty())
}

pub fn set_trusted(root: &Path, trusted: bool) -> Result<(), String> {
    let key = repo_key(root)?;
    store::set_repo_config_trusted_key(&key, trusted)
}

pub fn ensure_trust_default(root: &Path, risky: &[String]) -> Result<(), String> {
    if risky.is_empty() {
        let key = repo_key(root)?;
        if store::repo_config_trusted(&key).is_none() {
            store::set_repo_config_trusted_key(&key, true)?;
        }
    }
    Ok(())
}

pub fn needs_config_trust_prompt(root: &Path, risky: &[String]) -> Result<bool, String> {
    if risky.is_empty() {
        return Ok(false);
    }
    let key = repo_key(root)?;
    Ok(store::repo_config_trusted(&key) != Some(true))
}

fn local_config_list(git: &Path, root: &Path) -> Result<Vec<(String, String)>, String> {
    let out = gitrun::run(git, root, &["config", "--local", "--list"], &[], None)?;
    if !out.ok() {
        return Ok(Vec::new());
    }
    let mut pairs = Vec::new();
    for line in out.text().lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        pairs.push((key.to_string(), value.to_string()));
    }
    Ok(pairs)
}

fn is_risky_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    if matches!(
        k.as_str(),
        "core.sshcommand"
            | "credential.helper"
            | "core.hookspath"
            | "gpg.program"
            | "gpg.ssh.program"
            | "commit.gpgsign"
            | "tag.gpgsign"
            | "log.showsignature"
            | "diff.external"
            | "merge.tool"
            | "alias.flow"
            | "protocol.ext.allow"
            | "http.extraheader"
            | "include.path"
            | "gitflow.path.hooks"
            | "gitflow.origin"
    ) {
        return true;
    }
    if k.starts_with("diff.") && (k.ends_with(".command") || k.ends_with(".textconv")) {
        return true;
    }
    if k.starts_with("filter.")
        && (k.ends_with(".clean") || k.ends_with(".smudge") || k.ends_with(".process"))
    {
        return true;
    }
    if k.starts_with("mergetool.") && k.ends_with(".cmd") {
        return true;
    }
    if k.starts_with("url.") && k.ends_with(".insteadof") {
        return true;
    }
    if k.starts_with("gitflow.") && k.contains(".finish.") {
        return true;
    }
    k == "core.fsmonitor"
}

fn fsmonitor_risky_value(value: &str) -> bool {
    let v = value.trim().to_ascii_lowercase();
    !v.is_empty() && v != "true" && v != "false"
}

pub fn scan_risky_config(git: &Path, root: &Path) -> Result<Vec<String>, String> {
    let pairs = local_config_list(git, root)?;
    let mut labels = Vec::new();
    for (key, value) in pairs {
        if key.eq_ignore_ascii_case("core.fsmonitor") && !fsmonitor_risky_value(&value) {
            continue;
        }
        if is_risky_key(&key) && !value.trim().is_empty() {
            labels.push(key);
        }
    }
    labels.sort();
    labels.dedup();
    Ok(labels)
}

fn neutral_pin(key: &str) -> String {
    let k = key.to_ascii_lowercase();
    if k == "core.fsmonitor" {
        return format!("{key}=false");
    }
    if k == "commit.gpgsign" || k == "tag.gpgsign" || k == "log.showsignature" {
        return format!("{key}=false");
    }
    if k == "protocol.ext.allow" {
        return format!("{key}=never");
    }
    format!("{key}=")
}

pub fn pin_args(git: &Path, root: &Path) -> Result<Vec<String>, String> {
    if !pins_active(git, root)? {
        return Ok(Vec::new());
    }
    let pairs = local_config_list(git, root)?;
    let mut args = Vec::new();
    for (key, value) in &pairs {
        if key.eq_ignore_ascii_case("core.fsmonitor") && !fsmonitor_risky_value(value) {
            continue;
        }
        if !is_risky_key(key) || value.trim().is_empty() {
            continue;
        }
        args.push("-c".into());
        args.push(neutral_pin(key));
    }
    Ok(args)
}

pub fn local_has_key(git: &Path, root: &Path, key: &str) -> bool {
    let out = gitrun::run(
        git,
        root,
        &["config", "--local", "--get", key],
        &[],
        None,
    );
    matches!(out, Ok(o) if o.ok())
}