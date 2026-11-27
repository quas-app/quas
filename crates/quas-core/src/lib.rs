//! Workspaces: one directory per piece of work, holding a git worktree of
//! each repository the work touches, all on the same branch.
//!
//! There is no state file. The directory layout is the state, described in
//! `docs/formats/workspace-layout.md`.

pub mod agents;
pub mod branches;
pub mod hooks;
pub mod repos;
pub mod shell;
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

    /// Removes the workspace's worktrees and directory, and the branches
    /// that hold nothing of their own (F13). Returns the branches kept.
    /// Without `force`, refuses when any worktree has uncommitted changes or
    /// the directory holds other entries (`.DS_Store` aside).
    pub fn remove(&self, name: &str, force: bool) -> Result<Vec<KeptBranch>> {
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
        let kept = remove_worktrees(&all, force)?;
        // Without `force`, only `.DS_Store` can be left by now.
        fs::remove_dir_all(&workspace.path).map_err(|error| io_error(&workspace.path, error))?;
        Ok(kept)
    }

    /// Removes the worktrees of the named repositories from a workspace and
    /// keeps the rest. Their branches go as in [`Workspaces::remove`], and
    /// the ones kept are returned with the workspace. Removing every repository is
    /// refused: that is removing the workspace. Without `force`, refuses when
    /// any of the named worktrees has uncommitted changes. Nothing changes
    /// when a name is not one of the workspace's repositories.
    pub fn remove_repos(&self, name: &str, repos: &[String], force: bool) -> Result<(Workspace, Vec<KeptBranch>)> {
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
        let kept = remove_worktrees(&chosen, force)?;
        Ok((self.get(name)?, kept))
    }
}

/// A branch left in its repository after its worktree was removed, because
/// it has commits found on no other branch (F13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptBranch {
    pub repo: String,
    pub branch: String,
}

/// Removes worktrees after checking, unless `force`, that none of them has
/// uncommitted changes. Then deletes each worktree's branch when every commit
/// on it is also on another branch, local or remote, so deleting loses
/// nothing; the others are kept and returned.
fn remove_worktrees(repos: &[&RepoWorktree], force: bool) -> Result<Vec<KeptBranch>> {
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
    let mut kept = Vec::new();
    for repo in repos {
        if repo.branch.is_empty() || repo.branch == "HEAD" {
            continue;
        }
        if !branches::delete_if_contained(&repo.source, &repo.branch) {
            kept.push(KeptBranch {
                repo: repo.name.clone(),
                branch: repo.branch.clone(),
            });
        }
    }
    Ok(kept)
}

/// A worktree whose status cannot be read counts as changed.
fn has_changes(repo: &RepoWorktree) -> bool {
    !git::run(&repo.path, ["status", "--porcelain"]).is_ok_and(|out| out.is_empty())
}

/// What has changed in a worktree, and how its branch stands to its
/// upstream (F38).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct RepoStatus {
    /// Files staged, other than deletions.
    pub staged: u32,
    /// Modified files not staged, conflicts included, other than deletions.
    pub modified: u32,
    /// Files deleted, staged or not.
    pub deleted: u32,
    pub untracked: u32,
    /// The branch's upstream, None before it is pushed.
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

/// The repository the checkout at `path` has as `origin`, written the same
/// way however the remote is: `github.com/gyuwon/quas` for
/// `https://github.com/gyuwon/quas.git` and `git@github.com:gyuwon/quas`.
pub fn origin(path: &Path) -> Option<String> {
    git::run(path, ["remote", "get-url", "origin"]).ok().map(|url| remote_place(&url))
}

/// Host and path of a remote URL, without scheme, user and `.git`, lowercase.
fn remote_place(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url).to_ascii_lowercase();
    let place = url.split("://").last().unwrap_or(&url);
    place.rsplit_once('@').map_or(place, |(_, host)| host).replacen(':', "/", 1)
}

/// Reads the state of the worktree at `path`, without taking git's index
/// lock, so it cannot make a git command running there fail (F38-3).
pub fn repo_status(path: &Path) -> Result<RepoStatus> {
    let output = git::run(path, ["--no-optional-locks", "status", "--porcelain=v2", "--branch"])?;
    Ok(parse_status(&output))
}

/// Parses `git status --porcelain=v2 --branch`.
fn parse_status(output: &str) -> RepoStatus {
    let mut status = RepoStatus::default();
    for line in output.lines() {
        if let Some(upstream) = line.strip_prefix("# branch.upstream ") {
            status.upstream = Some(upstream.to_owned());
        } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
            for count in counts.split_whitespace() {
                if let Some(ahead) = count.strip_prefix('+') {
                    status.ahead = ahead.parse().unwrap_or(0);
                } else if let Some(behind) = count.strip_prefix('-') {
                    status.behind = behind.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            let xy = line.as_bytes();
            let (x, y) = (xy.get(2).copied().unwrap_or(b'.'), xy.get(3).copied().unwrap_or(b'.'));
            if x == b'D' || y == b'D' {
                status.deleted += 1;
            } else {
                if x != b'.' {
                    status.staged += 1;
                }
                if y != b'.' {
                    status.modified += 1;
                }
            }
        } else if line.starts_with("u ") {
            status.modified += 1;
        } else if line.starts_with("? ") {
            status.untracked += 1;
        }
    }
    status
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
    /// Where the new branch starts, when not the default branch (F12).
    start: Option<String>,
}

/// Splits `<path>@<branch>` into the repository path and the branch its new
/// branch starts from (F12). A path that is an existing directory is taken
/// whole, so directories with `@` in their names still work.
fn split_start(spec: &Path) -> (PathBuf, Option<String>) {
    if spec.is_dir() {
        return (spec.to_path_buf(), None);
    }
    let text = spec.to_string_lossy();
    for (at, _) in text.match_indices('@') {
        let (path, start) = (&text[..at], &text[at + 1..]);
        if !start.is_empty() && Path::new(path).is_dir() {
            return (PathBuf::from(path), Some(start.to_owned()));
        }
    }
    (spec.to_path_buf(), None)
}

/// Resolves each path to its repository's top directory and checks that the
/// worktree directory names are unique, before anything is changed.
fn resolve_repos(paths: &[PathBuf], taken: &[&str]) -> Result<Vec<SourceRepo>> {
    if paths.is_empty() {
        return Err(Error::of(ErrorKind::Repository, "no repositories given"));
    }
    let mut repos: Vec<SourceRepo> = Vec::new();
    for spec in paths {
        let (path, start) = split_start(spec);
        let path = &path;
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
        repos.push(SourceRepo { name, path: top, start });
    }
    Ok(repos)
}

/// Adds a worktree of each repository under `dir`, each on a new `branch`
/// from the repository's default base, after fetching `origin`. A branch that
/// already exists in any repository is refused before anything is created.
/// If a worktree fails, the worktrees and branches this call created are
/// removed again.
fn add_worktrees(dir: &Path, branch: &str, repos: &[SourceRepo]) -> Result<()> {
    let mut bases = Vec::new();
    for repo in repos {
        if branches::has_origin(&repo.path)? {
            git::run(&repo.path, ["fetch", "--quiet", "origin"])?;
        }
        branches::check_new(&repo.path, &repo.name, branch)?;
        bases.push(match &repo.start {
            Some(start) => branches::start_point(&repo.path, &repo.name, start)?,
            None => branches::base(&repo.path),
        });
    }
    let mut done: Vec<(&SourceRepo, PathBuf)> = Vec::new();
    for (repo, base) in repos.iter().zip(&bases) {
        let target = dir.join(&repo.name);
        let target_arg = target.to_string_lossy().into_owned();
        if let Err(error) = git::run(&repo.path, ["worktree", "add", "--no-track", "-b", branch, &target_arg, base]) {
            for (repo, target) in done.iter().rev() {
                let target = target.to_string_lossy();
                let _ = git::run(&repo.path, ["worktree", "remove", "--force", &target]);
                let _ = git::run(&repo.path, ["branch", "-D", branch]);
            }
            return Err(error);
        }
        done.push((repo, target));
    }
    Ok(())
}

/// Why `branch` cannot be the new branch of worktrees of `repos`, judged by
/// what each repository knows without fetching, or nothing when it can. For
/// checking as the user types; creating checks again after fetching.
pub fn branch_problem(repos: &[PathBuf], branch: &str) -> Option<Error> {
    let repos = resolve_repos(repos, &[]).ok()?;
    if let Err(error) = validate_branch(&repos[0].path, branch) {
        return Some(error);
    }
    repos.iter().find_map(|repo| branches::check_new(&repo.path, &repo.name, branch).err())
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
    fn writes_a_remote_the_same_way_however_it_is_given() {
        for url in [
            "https://github.com/gyuwon/quas.git",
            "https://github.com/gyuwon/quas",
            "git@github.com:gyuwon/quas.git",
            "ssh://git@github.com/gyuwon/quas.git",
            "https://github.com/Gyuwon/Quas/\n",
        ] {
            assert_eq!(remote_place(url), "github.com/gyuwon/quas", "{url}");
        }
        assert_eq!(remote_place("git@github.com:someone/quas.git"), "github.com/someone/quas");
        assert_eq!(remote_place("https://gitlab.com/gyuwon/quas"), "gitlab.com/gyuwon/quas");
    }

    #[test]
    fn parses_the_state_of_a_worktree() {
        let output = "# branch.oid abc\n# branch.head retry\n# branch.upstream origin/retry\n# branch.ab +2 -1\n\
1 M. N... 100644 100644 100644 a b staged.rs\n\
1 .M N... 100644 100644 100644 a b modified.rs\n\
1 MM N... 100644 100644 100644 a b both.rs\n\
2 R. N... 100644 100644 100644 a b R100 new.rs\told.rs\n\
u UU N... 100644 100644 100644 100644 a b c conflict.rs\n\
1 D. N... 100644 000000 000000 a b removed.rs\n\
1 .D N... 100644 100644 000000 a b gone.rs\n\
? new.txt\n? other.txt";
        let status = parse_status(output);
        assert_eq!(
            status,
            RepoStatus {
                staged: 3,
                modified: 3,
                deleted: 2,
                untracked: 2,
                upstream: Some("origin/retry".into()),
                ahead: 2,
                behind: 1,
            }
        );
        assert_eq!(parse_status("# branch.oid abc\n# branch.head retry"), RepoStatus::default());
    }

    #[test]
    fn reads_a_real_worktree_without_its_lock() {
        let dir = std::env::temp_dir().join(format!("quas-status-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| git::run(&dir, args).unwrap();
        git(&["init", "-q", "-b", "main"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-q", "--allow-empty", "-m", "init"]);
        fs::write(dir.join("a.txt"), "a").unwrap();
        fs::write(dir.join("b.txt"), "b").unwrap();
        git(&["add", "a.txt"]);
        let status = repo_status(&dir).unwrap();
        assert_eq!((status.staged, status.modified, status.untracked, status.upstream), (1, 0, 1, None));
        assert!(!dir.join(".git/index.lock").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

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
