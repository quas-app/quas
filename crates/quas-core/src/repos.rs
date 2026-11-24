//! Finds the git repositories a workspace can be made from.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{Error, Result};

/// Environment variable listing the directories to search, separated by `:`.
pub const REPO_ROOTS_ENV: &str = "QUAS_REPO_ROOTS";

/// How many directory levels below a root are searched. 3 covers layouts
/// such as `~/repos/<owner>/<repo>`.
pub const MAX_DEPTH: usize = 3;

/// Directory names never searched: dependencies and build output.
const SKIPPED: &[&str] = &["node_modules", "target", "build", "dist", "vendor"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repo {
    /// Name of the repository's directory.
    pub name: String,
    pub path: PathBuf,
}

/// `$QUAS_REPO_ROOTS`, or `~/repos` when it is unset or empty.
pub fn roots_from_env() -> Result<Vec<PathBuf>> {
    if let Some(value) = std::env::var_os(REPO_ROOTS_ENV) {
        let roots: Vec<PathBuf> = std::env::split_paths(&value).filter(|path| !path.as_os_str().is_empty()).collect();
        if !roots.is_empty() {
            return Ok(roots);
        }
    }
    let home = std::env::var_os("HOME").ok_or_else(|| Error::new("HOME is not set"))?;
    Ok(vec![Path::new(&home).join("repos")])
}

/// Every git repository under `roots`, at most [`MAX_DEPTH`] levels down,
/// sorted by name, ignoring case, and then by path. Linked worktrees, such
/// as the ones inside workspaces, are not repositories of their own and are
/// left out, and so is anything below `excluded`. Missing roots are ignored.
pub fn discover(roots: &[PathBuf], excluded: Option<&Path>) -> Vec<Repo> {
    let excluded = excluded.and_then(|path| path.canonicalize().ok());
    let mut repos = Vec::new();
    for root in roots {
        walk(root, 0, excluded.as_deref(), &mut repos);
    }
    repos.sort_by(|a, b| {
        a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path))
    });
    repos.dedup_by(|a, b| a.path == b.path);
    repos
}

fn walk(dir: &Path, depth: usize, excluded: Option<&Path>, repos: &mut Vec<Repo>) {
    if excluded.is_some_and(|excluded| dir.canonicalize().is_ok_and(|dir| dir.starts_with(excluded))) {
        return;
    }
    // A repository's own `.git` is a directory; a linked worktree's is a file.
    if dir.join(".git").is_dir() {
        if let Some(name) = dir.file_name() {
            repos.push(Repo {
                name: name.to_string_lossy().into_owned(),
                path: dir.to_path_buf(),
            });
        }
        return;
    }
    if depth == MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SKIPPED.contains(&name.as_ref()) {
            continue;
        }
        // Do not follow symbolic links, which could loop or leave the roots.
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(&entry.path(), depth + 1, excluded, repos);
        }
    }
}
