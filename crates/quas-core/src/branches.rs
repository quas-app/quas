//! Workspaces start new branches (F11, ADR 0009): a branch that already
//! exists in a repository, locally or on `origin`, is refused. Each new
//! branch starts from the default branch, or from a chosen one (F12).

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::{git, Error, ErrorKind, Result};

/// Where a new branch of the repository starts: the default branch on
/// `origin` as of the last fetch, or `HEAD` without one.
pub fn base(repo: &Path) -> String {
    if let Ok(head) = git::run(repo, ["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]) {
        return head;
    }
    for candidate in ["origin/main", "origin/master"] {
        if git::succeeds(repo, ["rev-parse", "--verify", "--quiet", candidate]) {
            return candidate.to_owned();
        }
    }
    "HEAD".to_owned()
}

/// Whether the repository has an `origin` remote.
pub fn has_origin(repo: &Path) -> Result<bool> {
    Ok(git::run(repo, ["remote"])?.lines().any(|remote| remote == "origin"))
}

/// Fails when `branch` exists in the repository named `name`, locally or on
/// `origin` as of the last fetch.
pub fn check_new(repo: &Path, name: &str, branch: &str) -> Result<()> {
    let exists = |reference: String| git::succeeds(repo, ["show-ref", "--verify", "--quiet", &reference]);
    let owner = if exists(format!("refs/heads/{branch}")) {
        name.to_owned()
    } else if exists(format!("refs/remotes/origin/{branch}")) {
        format!("origin of {name}")
    } else {
        return Ok(());
    };
    // Says what to change: a workspace always starts a new branch (F11).
    Err(Error::of(
        ErrorKind::Branch,
        format!("{owner} already has a branch named {branch}; choose another name for the new branch"),
    ))
}

/// The revision a new branch starts from when `start` is chosen (F12):
/// `origin/<start>` when `origin` has it, else `start` itself, such as a
/// local branch or a tag. Call after fetching.
pub fn start_point(repo: &Path, name: &str, start: &str) -> Result<String> {
    let remote = format!("origin/{start}");
    for candidate in [remote.as_str(), start] {
        if git::succeeds(repo, ["rev-parse", "--verify", "--quiet", &format!("{candidate}^{{commit}}")]) {
            return Ok(candidate.to_owned());
        }
    }
    Err(Error::of(ErrorKind::Repository, format!("no branch {start} to start from in {name}")))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchEntry {
    /// The name without `origin/`.
    pub name: String,
    /// Unix time of its latest commit, locally or on `origin`.
    pub updated: i64,
    /// Whether it is the branch new branches start from by default.
    pub default: bool,
    /// Whether the repository's own checkout is on it.
    pub current: bool,
}

/// The branches a new branch of the repository can start from: local ones
/// and those on `origin` as of the last fetch, most recently committed first,
/// then by name (F12). Nothing is fetched.
pub fn list(repo: &Path) -> Result<Vec<BranchEntry>> {
    let default = base(repo);
    let default = default.strip_prefix("origin/").unwrap_or(&default).to_owned();
    let current = git::run(repo, ["symbolic-ref", "--short", "--quiet", "HEAD"]).map(|name| name.trim().to_owned()).unwrap_or_default();
    let refs = git::run(
        repo,
        ["for-each-ref", "--format=%(refname)%09%(committerdate:unix)", "refs/heads", "refs/remotes/origin"],
    )?;
    let mut found: HashMap<String, i64> = HashMap::new();
    for line in refs.lines() {
        let Some((refname, time)) = line.split_once('\t') else { continue };
        let name = match refname.strip_prefix("refs/heads/") {
            Some(name) => name,
            None => match refname.strip_prefix("refs/remotes/origin/") {
                // origin/HEAD only points at the default branch.
                Some("HEAD") | None => continue,
                Some(name) => name,
            },
        };
        let time = time.parse().unwrap_or(0);
        let updated = found.entry(name.to_owned()).or_insert(time);
        *updated = (*updated).max(time);
    }
    let mut entries: Vec<BranchEntry> = found
        .into_iter()
        .map(|(name, updated)| BranchEntry { default: name == default, current: name == current, name, updated })
        .collect();
    entries.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

/// Deletes the local `branch` when every commit on it is also on another
/// branch, local or on any remote, so nothing is lost (F13). Returns whether
/// it is gone; a branch that is missing already counts as gone.
pub fn delete_if_contained(repo: &Path, branch: &str) -> bool {
    let own = format!("refs/heads/{branch}");
    let Ok(tip) = git::run(repo, ["rev-parse", "--verify", "--quiet", &own]) else { return true };
    let holders = git::run(
        repo,
        ["for-each-ref", "--format=%(refname)", "--contains", &tip, "refs/heads", "refs/remotes"],
    )
    .unwrap_or_default();
    let elsewhere = holders.lines().any(|holder| holder != own && !holder.ends_with("/HEAD"));
    elsewhere && git::run(repo, ["branch", "-D", branch]).is_ok()
}
