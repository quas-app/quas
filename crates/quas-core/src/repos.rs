//! Lists directories, so the app can browse to the git repositories a
//! workspace is made from (F10, ADR 0008).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    /// A git repository: it has a `.git` directory.
    Repository,
    /// Any other directory.
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    /// The entry's path; for a repository, with symbolic links resolved, as
    /// git reports a worktree's repository.
    pub path: PathBuf,
    pub kind: EntryKind,
}

/// `path` with a leading `~` standing for the home directory.
pub fn expand_home(path: &str) -> Result<PathBuf> {
    let rest = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest.trim_start_matches('/'),
        _ => return Ok(PathBuf::from(path)),
    };
    let home = std::env::var_os("HOME").ok_or_else(|| Error::new("HOME is not set"))?;
    Ok(Path::new(&home).join(rest))
}

/// The subdirectories of `dir`, hidden ones included, sorted by name ignoring
/// case. Files are left out, and so are linked worktrees, whose `.git` is a
/// file: they belong to a repository listed elsewhere. Symbolic links to
/// directories are followed.
pub fn list(dir: &Path) -> Result<Vec<Entry>> {
    let entries = fs::read_dir(dir).map_err(|error| Error::new(format!("cannot read {}: {error}", dir.display())))?;
    let mut listed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let git = path.join(".git");
        let kind = if git.is_dir() {
            EntryKind::Repository
        } else if git.exists() {
            continue;
        } else {
            EntryKind::Directory
        };
        let path = match kind {
            EntryKind::Repository => path.canonicalize().unwrap_or(path),
            EntryKind::Directory => path,
        };
        listed.push(Entry {
            name: entry.file_name().to_string_lossy().into_owned(),
            path,
            kind,
        });
    }
    listed.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name)));
    Ok(listed)
}

/// Directory names never looked in: what tools fetch, not what the user
/// keeps.
const DEPENDENCIES: [&str; 1] = ["node_modules"];
/// Extensions of macOS packages, directories Finder shows as one file.
const PACKAGES: [&str; 6] = ["app", "bundle", "framework", "photoslibrary", "musiclibrary", "tvlibrary"];

/// Whether a git repository lies anywhere below `dir` (F10-7), looked for
/// until the first one is found. Hidden directories, a repository's own
/// contents, dependencies, macOS packages, links and the directories in
/// `left_out` are not looked in, and linked worktrees do not count. Gives up,
/// as if none were found, once `keep_going` says no one wants the answer.
pub fn holds_repository(dir: &Path, left_out: &[PathBuf], keep_going: &dyn Fn() -> bool) -> bool {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if !keep_going() {
            return false;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            // Not following links, which could lead in circles.
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let package = Path::new(name.as_ref()).extension().is_some_and(|extension| PACKAGES.iter().any(|package| extension == *package));
            if name.starts_with('.') || DEPENDENCIES.contains(&name.as_ref()) || package || left_out.contains(&path) {
                continue;
            }
            let git = path.join(".git");
            if git.is_dir() {
                return true;
            }
            if !git.exists() {
                pending.push(path);
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("quas-repos-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn summary(entries: &[Entry]) -> Vec<(String, EntryKind)> {
        entries.iter().map(|entry| (entry.name.clone(), entry.kind)).collect()
    }

    #[test]
    fn lists_repositories_and_directories_sorted_ignoring_case() {
        let dir = temp_dir("sorted");
        fs::create_dir_all(dir.join("Shared/.git")).unwrap();
        fs::create_dir_all(dir.join("acme")).unwrap();
        fs::create_dir_all(dir.join("api/.git")).unwrap();
        fs::create_dir_all(dir.join(".hidden/.git")).unwrap();
        fs::write(dir.join("notes.txt"), "").unwrap();

        let entries = list(&dir).unwrap();

        assert_eq!(
            summary(&entries),
            vec![
                (".hidden".into(), EntryKind::Repository),
                ("acme".into(), EntryKind::Directory),
                ("api".into(), EntryKind::Repository),
                ("Shared".into(), EntryKind::Repository),
            ]
        );
        assert_eq!(entries[2].path, dir.join("api"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leaves_out_linked_worktrees() {
        let dir = temp_dir("worktrees");
        fs::create_dir_all(dir.join("linked")).unwrap();
        fs::write(dir.join("linked/.git"), "gitdir: elsewhere").unwrap();

        assert_eq!(list(&dir).unwrap(), vec![]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn follows_links_and_resolves_repository_paths() {
        let dir = temp_dir("links");
        fs::create_dir_all(dir.join("real/.git")).unwrap();
        fs::create_dir_all(dir.join("inside")).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("inside/repo")).unwrap();

        let entries = list(&dir.join("inside")).unwrap();

        assert_eq!(summary(&entries), vec![("repo".into(), EntryKind::Repository)]);
        assert_eq!(entries[0].path, dir.join("real"));
        fs::remove_dir_all(dir).unwrap();
    }

    fn always() -> bool {
        true
    }

    #[test]
    fn a_directory_holds_a_repository_at_any_depth() {
        let dir = temp_dir("deep");
        fs::create_dir_all(dir.join("a/b/c/d/e/far/.git")).unwrap();
        fs::create_dir_all(dir.join("empty/x/y")).unwrap();

        assert!(holds_repository(&dir.join("a"), &[], &always));
        assert!(!holds_repository(&dir.join("empty"), &[], &always));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn looking_leaves_out_hidden_dependencies_packages_and_links() {
        let dir = temp_dir("left-out");
        fs::create_dir_all(dir.join("top/.cache/r/.git")).unwrap();
        fs::create_dir_all(dir.join("top/node_modules/r/.git")).unwrap();
        fs::create_dir_all(dir.join("top/Tool.app/Contents/r/.git")).unwrap();
        fs::create_dir_all(dir.join("elsewhere/r/.git")).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("top/link")).unwrap();
        fs::create_dir_all(dir.join("top/linked")).unwrap();
        fs::write(dir.join("top/linked/.git"), "gitdir: elsewhere").unwrap();

        assert!(!holds_repository(&dir.join("top"), &[], &always));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn looking_leaves_out_what_it_is_told_to() {
        let dir = temp_dir("told");
        fs::create_dir_all(dir.join("home/Library/r/.git")).unwrap();

        assert!(holds_repository(&dir.join("home"), &[], &always));
        assert!(!holds_repository(&dir.join("home"), &[dir.join("home/Library")], &always));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn looking_stops_when_told_to() {
        let dir = temp_dir("stops");
        fs::create_dir_all(dir.join("a/b/r/.git")).unwrap();

        assert!(!holds_repository(&dir.join("a"), &[], &|| false));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fails_for_a_missing_directory_or_a_file() {
        let dir = temp_dir("missing");
        fs::write(dir.join("file"), "").unwrap();

        assert!(list(&dir.join("missing")).is_err());
        assert!(list(&dir.join("file")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn expands_a_leading_tilde_only() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());

        assert_eq!(expand_home("~").unwrap(), home);
        assert_eq!(expand_home("~/").unwrap(), home);
        assert_eq!(expand_home("~/repos/").unwrap(), home.join("repos"));
        assert_eq!(expand_home("~other/x").unwrap(), PathBuf::from("~other/x"));
        assert_eq!(expand_home("/tmp/~").unwrap(), PathBuf::from("/tmp/~"));
    }
}
