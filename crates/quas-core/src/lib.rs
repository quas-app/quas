//! Workspaces: one directory per piece of work, holding a git worktree of
//! each repository the work touches, all on the same branch.
//!
//! There is no state file. The directory layout is the state, described in
//! `docs/formats/workspace-layout.md`.

pub mod agents;
pub mod hooks;
pub mod repos;
mod git;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Environment variable that overrides the directory holding all workspaces.
pub const WORKSPACES_DIR_ENV: &str = "QUAS_WORKSPACES_DIR";

/// What an error is about, so a caller can point at the input to fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorKind {
    /// The workspace name breaks the naming rule or is taken.
    Name,
    /// Git does not accept the branch name.
    Branch,
    /// One of the given repositories cannot be used.
    Repository,
    /// Removing would lose uncommitted changes.
    Uncommitted,
    Other,
}

#[derive(Debug)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self::of(ErrorKind::Other, message)
    }

    pub(crate) fn of(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Serialize)]
pub struct Workspace {
    pub name: String,
    pub path: PathBuf,
    pub repos: Vec<RepoWorktree>,
}

#[derive(Debug, Serialize)]
pub struct RepoWorktree {
    /// Directory name inside the workspace, taken from the repository's directory.
    pub name: String,
    pub path: PathBuf,
    /// The repository the worktree belongs to.
    pub source: PathBuf,
    pub branch: String,
}

/// The directory holding all workspaces.
pub struct Workspaces {
    root: PathBuf,
}

impl Workspaces {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `$QUAS_WORKSPACES_DIR`, or `~/quas/workspaces` when unset.
    pub fn from_env() -> Result<Self> {
        if let Some(dir) = std::env::var_os(WORKSPACES_DIR_ENV).filter(|dir| !dir.is_empty()) {
            // Git resolves worktree paths against each source repository, so
            // a relative directory must be made absolute here.
            let dir = Path::new(&dir);
            return Ok(Self::new(std::path::absolute(dir).map_err(|error| io_error(dir, error))?));
        }
        let home = std::env::var_os("HOME").ok_or_else(|| Error::new("HOME is not set"))?;
        Ok(Self::new(Path::new(&home).join("quas").join("workspaces")))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Creates a workspace with a worktree of each repository on `branch`,
    /// which defaults to the workspace name. On failure nothing is left behind.
    pub fn create(&self, name: &str, repos: &[PathBuf], branch: Option<&str>) -> Result<Workspace> {
        self.check_new_name(name)?;
        let dir = self.root.join(name);
        let repos = resolve_repos(repos, &[])?;
        let branch = branch.unwrap_or(name);
        validate_branch(&repos[0].path, branch)?;
        fs::create_dir_all(&dir).map_err(|error| io_error(&dir, error))?;
        if let Err(error) = add_worktrees(&dir, branch, &repos) {
            let _ = fs::remove_dir_all(&dir);
            return Err(error);
        }
        self.get(name)
    }

    /// Checks that `name` can name a new workspace: it follows the naming
    /// rule and no workspace has it yet.
    pub fn check_new_name(&self, name: &str) -> Result<()> {
        validate_name(name)?;
        let dir = self.root.join(name);
        if dir.exists() {
            return Err(Error::of(
                ErrorKind::Name,
                format!("workspace {name} already exists at {}", dir.display()),
            ));
        }
        Ok(())
    }

    /// Adds worktrees of more repositories to an existing workspace, on
    /// `branch` or else the branch its worktrees share. On failure the
    /// workspace is left as it was.
    pub fn add(&self, name: &str, repos: &[PathBuf], branch: Option<&str>) -> Result<Workspace> {
        let workspace = self.get(name)?;
        let taken: Vec<&str> = workspace.repos.iter().map(|repo| repo.name.as_str()).collect();
        let repos = resolve_repos(repos, &taken)?;
        let branch = match branch {
            Some(branch) => branch.to_owned(),
            None => shared_branch(&workspace)?,
        };
        validate_branch(&repos[0].path, &branch)?;
        add_worktrees(&workspace.path, &branch, &repos)?;
        self.get(name)
    }

    pub fn get(&self, name: &str) -> Result<Workspace> {
        validate_name(name)?;
        let dir = self.root.join(name);
        if !dir.is_dir() {
            return Err(Error::new(format!("no workspace named {name}")));
        }
        read_workspace(name, &dir)
    }

    /// All workspaces in the order they were created, oldest first, so a new
    /// one comes last and the others keep their places. The order comes from
    /// the creation time of each workspace directory; workspaces created at
    /// the same time follow by name, and those whose creation time cannot be
    /// read come last, by name.
    pub fn list(&self) -> Result<Vec<Workspace>> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(&self.root, error)),
        };
        let mut workspaces = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| io_error(&self.root, error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() && validate_name(&name).is_ok() {
                let created = entry.metadata().and_then(|metadata| metadata.created()).ok();
                workspaces.push((created, read_workspace(&name, &entry.path())?));
            }
        }
        // Unknown creation times sort last.
        workspaces.sort_by(|(a_created, a), (b_created, b)| {
            (a_created.is_none(), a_created, &a.name).cmp(&(b_created.is_none(), b_created, &b.name))
        });
        Ok(workspaces.into_iter().map(|(_, workspace)| workspace).collect())
    }

    /// Removes the workspace's worktrees and directory. Branches are kept.
    /// Without `force`, refuses when any worktree has uncommitted changes or
    /// the directory holds other entries (`.DS_Store` aside).
    pub fn remove(&self, name: &str, force: bool) -> Result<()> {
        let workspace = self.get(name)?;
        if !force {
            let others = other_entries(&workspace)?;
            if !others.is_empty() {
                return Err(Error::new(format!(
                    "{name} holds {}, which are not worktrees; move them or use --force",
                    others.join(", ")
                )));
            }
        }
        let all: Vec<&RepoWorktree> = workspace.repos.iter().collect();
        remove_worktrees(&all, force)?;
        // Without `force`, only `.DS_Store` can be left by now.
        fs::remove_dir_all(&workspace.path).map_err(|error| io_error(&workspace.path, error))
    }

    /// Removes the worktrees of the named repositories from a workspace and
    /// keeps the rest. Branches are kept. Removing every repository is
    /// refused: that is removing the workspace. Without `force`, refuses when
    /// any of the named worktrees has uncommitted changes. Nothing changes
    /// when a name is not one of the workspace's repositories.
    pub fn remove_repos(&self, name: &str, repos: &[String], force: bool) -> Result<Workspace> {
        let workspace = self.get(name)?;
        if repos.is_empty() {
            return Err(Error::of(ErrorKind::Repository, "no repositories given"));
        }
        let mut chosen: Vec<&RepoWorktree> = Vec::new();
        for repo in repos {
            let found = workspace
                .repos
                .iter()
                .find(|own| &own.name == repo)
                .ok_or_else(|| Error::of(ErrorKind::Repository, format!("{name} has no repository named {repo}")))?;
            if !chosen.iter().any(|picked| picked.name == found.name) {
                chosen.push(found);
            }
        }
        if chosen.len() == workspace.repos.len() {
            return Err(Error::of(
                ErrorKind::Repository,
                format!("that would leave {name} without repositories; remove the workspace instead"),
            ));
        }
        remove_worktrees(&chosen, force)?;
        self.get(name)
    }
}

/// Removes worktrees after checking, unless `force`, that none of them has
/// uncommitted changes.
fn remove_worktrees(repos: &[&RepoWorktree], force: bool) -> Result<()> {
    if !force {
        let dirty: Vec<&str> = repos
            .iter()
            .filter(|repo| has_changes(repo))
            .map(|repo| repo.name.as_str())
            .collect();
        if !dirty.is_empty() {
            return Err(Error::of(
                ErrorKind::Uncommitted,
                format!("uncommitted changes in {}; commit them or use --force", dirty.join(", ")),
            ));
        }
    }
    for repo in repos {
        let mut args = vec!["worktree", "remove"];
        if force {
            args.push("--force");
        }
        let path = repo.path.to_string_lossy();
        args.push(&path);
        git::run(&repo.source, args)?;
    }
    Ok(())
}

/// A worktree whose status cannot be read counts as changed.
fn has_changes(repo: &RepoWorktree) -> bool {
    !git::run(&repo.path, ["status", "--porcelain"]).is_ok_and(|out| out.is_empty())
}

/// Names of the workspace's repositories whose worktrees have uncommitted
/// changes, including untracked files.
pub fn uncommitted(workspace: &Workspace) -> Vec<String> {
    workspace.repos.iter().filter(|repo| has_changes(repo)).map(|repo| repo.name.clone()).collect()
}

/// Names of the entries in a workspace directory that are neither its
/// worktrees nor `.DS_Store`.
fn other_entries(workspace: &Workspace) -> Result<Vec<String>> {
    let dir = &workspace.path;
    let mut others = Vec::new();
    for entry in fs::read_dir(dir).map_err(|error| io_error(dir, error))? {
        let path = entry.map_err(|error| io_error(dir, error))?.path();
        let name = entry_name(&path);
        if name != ".DS_Store" && !workspace.repos.iter().any(|repo| repo.path == path) {
            others.push(name);
        }
    }
    others.sort();
    Ok(others)
}

/// Lowercase letters, digits, `-`, `_` and `.`, starting with a letter or digit.
pub fn validate_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    let valid = matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'));
    if valid {
        Ok(())
    } else {
        Err(Error::of(ErrorKind::Name, format!(
            "invalid workspace name {name:?}: use lowercase letters, digits, '-', '_' and '.', starting with a letter or digit"
        )))
    }
}

/// Asks git whether `branch` is a valid branch name.
fn validate_branch(repo: &Path, branch: &str) -> Result<()> {
    if git::succeeds(repo, ["check-ref-format", "--branch", branch]) {
        Ok(())
    } else {
        Err(Error::of(ErrorKind::Branch, format!("invalid branch name {branch:?}")))
    }
}

/// The branch every worktree of the workspace has checked out.
fn shared_branch(workspace: &Workspace) -> Result<String> {
    let mut branches: Vec<&str> = workspace.repos.iter().map(|repo| repo.branch.as_str()).collect();
    branches.sort_unstable();
    branches.dedup();
    match branches.as_slice() {
        [] => Ok(workspace.name.clone()),
        [branch] => Ok((*branch).to_owned()),
        _ => Err(Error::new(format!(
            "the worktrees of {} are on different branches ({}); choose one with --branch",
            workspace.name,
            branches.join(", ")
        ))),
    }
}

struct SourceRepo {
    name: String,
    path: PathBuf,
}

/// Resolves each path to its repository's top directory and checks that the
/// worktree directory names are unique, before anything is changed.
fn resolve_repos(paths: &[PathBuf], taken: &[&str]) -> Result<Vec<SourceRepo>> {
    if paths.is_empty() {
        return Err(Error::of(ErrorKind::Repository, "no repositories given"));
    }
    let mut repos: Vec<SourceRepo> = Vec::new();
    for path in paths {
        if !path.is_dir() {
            return Err(Error::of(ErrorKind::Repository, format!("{} is not a directory", path.display())));
        }
        let top = git::run(path, ["rev-parse", "--show-toplevel"])
            .map_err(|_| Error::of(ErrorKind::Repository, format!("{} is not inside a git repository", path.display())))?;
        let top = PathBuf::from(top);
        let name = top
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .ok_or_else(|| Error::of(ErrorKind::Repository, format!("cannot name a worktree for {}", top.display())))?;
        if taken.contains(&name.as_str()) || repos.iter().any(|repo| repo.name == name) {
            return Err(Error::of(
                ErrorKind::Repository,
                format!("a repository named {name} is already in the workspace"),
            ));
        }
        repos.push(SourceRepo { name, path: top });
    }
    Ok(repos)
}

/// Adds a worktree of each repository under `dir`. If one fails, the
/// worktrees and branches this call created are removed again.
fn add_worktrees(dir: &Path, branch: &str, repos: &[SourceRepo]) -> Result<()> {
    let mut done: Vec<(&SourceRepo, PathBuf, bool)> = Vec::new();
    for repo in repos {
        let target = dir.join(&repo.name);
        match add_worktree(repo, &target, branch) {
            Ok(created_branch) => done.push((repo, target, created_branch)),
            Err(error) => {
                for (repo, target, created_branch) in done.iter().rev() {
                    let target = target.to_string_lossy();
                    let _ = git::run(&repo.path, ["worktree", "remove", "--force", &target]);
                    if *created_branch {
                        let _ = git::run(&repo.path, ["branch", "-D", branch]);
                    }
                }
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Returns whether the branch was created.
fn add_worktree(repo: &SourceRepo, target: &Path, branch: &str) -> Result<bool> {
    let target_arg = target.to_string_lossy();
    if git::succeeds(&repo.path, ["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]) {
        git::run(&repo.path, ["worktree", "add", &target_arg, branch])?;
        return Ok(false);
    }
    let base = base_commit(&repo.path)?;
    git::run(&repo.path, ["worktree", "add", "--no-track", "-b", branch, &target_arg, &base])?;
    Ok(true)
}

/// The repository's default branch on `origin`, freshly fetched, or `HEAD`
/// when there is no `origin`.
fn base_commit(repo: &Path) -> Result<String> {
    let remotes = git::run(repo, ["remote"])?;
    if !remotes.lines().any(|remote| remote == "origin") {
        return Ok("HEAD".to_owned());
    }
    git::run(repo, ["fetch", "--quiet", "origin"])?;
    if let Ok(head) = git::run(repo, ["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]) {
        return Ok(head);
    }
    for candidate in ["origin/main", "origin/master"] {
        if git::succeeds(repo, ["rev-parse", "--verify", "--quiet", candidate]) {
            return Ok(candidate.to_owned());
        }
    }
    Ok("HEAD".to_owned())
}

/// Reads a workspace from its directory: every subdirectory that is a git
/// worktree counts as one of its repositories.
fn read_workspace(name: &str, dir: &Path) -> Result<Workspace> {
    let mut repos = Vec::new();
    for entry in fs::read_dir(dir).map_err(|error| io_error(dir, error))? {
        let path = entry.map_err(|error| io_error(dir, error))?.path();
        // A linked worktree has a `.git` file pointing at its repository.
        if !path.join(".git").is_file() {
            continue;
        }
        let common_dir = git::run(&path, ["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
        let source = Path::new(&common_dir)
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| Error::new(format!("cannot find the repository of {}", path.display())))?;
        let branch = git::run(&path, ["rev-parse", "--abbrev-ref", "HEAD"])?;
        repos.push(RepoWorktree {
            name: entry_name(&path),
            path,
            source,
            branch,
        });
    }
    repos.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Workspace {
        name: name.to_owned(),
        path: dir.to_path_buf(),
        repos,
    })
}

fn entry_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn io_error(path: &Path, error: std::io::Error) -> Error {
    Error::new(format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_simple_names() {
        for name in ["webhook-retry", "v2", "a.b_c-d", "0day"] {
            assert!(validate_name(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn name_errors_say_they_are_about_the_name() {
        assert_eq!(validate_name("Bad Name").unwrap_err().kind(), ErrorKind::Name);
    }

    #[test]
    fn an_existing_workspace_is_a_name_error() {
        let root = std::env::temp_dir().join(format!("quas-name-test-{}", std::process::id()));
        fs::create_dir_all(root.join("taken")).unwrap();
        let kind = Workspaces::new(&root).check_new_name("taken").unwrap_err().kind();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(kind, ErrorKind::Name);
    }

    #[test]
    fn rejects_names_that_are_not_safe_directory_names() {
        for name in ["", "Upper", "-dash", ".hidden", "_under", "a/b", "a b", "../x", "한글"] {
            assert!(validate_name(name).is_err(), "{name}");
        }
    }
}
