//! What terminal tabs showed, kept across restarts in one file per tab
//! (F23, F24, docs/decisions/0011-terminal-screens-on-disk.md).

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use quas_core::agents::is_session_id;
use serde::{Deserialize, Serialize};

/// How long a file no tab refers to is kept: the app built for release and
/// the one run in development share the directory, not the list of tabs.
pub const UNREFERENCED_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What is kept for one terminal tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    /// When it was kept, in milliseconds since the Unix epoch.
    pub saved_at: u64,
    /// The screen and scrollback, as xterm's serialize addon writes them.
    pub screen: String,
    /// The shell's working directory.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The command the foreground program was started with, to offer again.
    #[serde(default)]
    pub command: Option<String>,
}

/// The file for tab `key`, or None for a key Quas could not have chosen.
fn file(dir: &Path, key: &str) -> Option<PathBuf> {
    is_session_id(key).then(|| dir.join(format!("{key}.json")))
}

/// Writes what is kept for `key`, readable only by the user, replacing
/// what was kept before in one step.
pub fn save(dir: &Path, key: &str, kept: &Kept) -> std::io::Result<()> {
    let Some(path) = file(dir, key) else {
        return Err(std::io::Error::other(format!("not a tab key: {key}")));
    };
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let json = serde_json::to_vec(kept).map_err(std::io::Error::other)?;
    let temporary = path.with_extension("json.tmp");
    let mut out = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temporary)?;
    out.write_all(&json)?;
    out.sync_all()?;
    fs::rename(&temporary, &path)
}

/// What is kept for `key`, with a directory that no longer exists left out.
pub fn load(dir: &Path, key: &str) -> Option<Kept> {
    let mut kept: Kept = serde_json::from_slice(&fs::read(file(dir, key)?).ok()?).ok()?;
    kept.cwd = kept.cwd.filter(|cwd| Path::new(cwd).is_dir());
    Some(kept)
}

pub fn remove(dir: &Path, key: &str) {
    if let Some(path) = file(dir, key) {
        let _ = fs::remove_file(path);
    }
}

/// Deletes the files of tabs not in `keep` that were last written more than
/// `age` ago.
pub fn prune(dir: &Path, keep: &HashSet<String>, age: Duration) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(key) = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(".json")) else {
            continue;
        };
        if keep.contains(key) {
            continue;
        }
        let old = entry.metadata().and_then(|meta| meta.modified()).is_ok_and(|time| now.duration_since(time).unwrap_or_default() >= age);
        if old {
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("quas-kept-{name}-{}", std::process::id())).join("terminals");
        let _ = fs::remove_dir_all(dir.parent().unwrap());
        dir
    }

    fn kept(cwd: Option<&str>) -> Kept {
        Kept { saved_at: 1, screen: "\x1b[32mgreen\x1b[0m\r\n".into(), cwd: cwd.map(Into::into), command: Some("sleep 600".into()) }
    }

    #[test]
    fn saves_privately_and_loads_back() {
        let dir = scratch("save");
        let home = std::env::temp_dir().to_string_lossy().into_owned();
        save(&dir, "4f2a-9c", &kept(Some(&home))).unwrap();
        assert_eq!(load(&dir, "4f2a-9c"), Some(kept(Some(&home))));
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join("4f2a-9c.json")), 0o600);
        remove(&dir, "4f2a-9c");
        assert_eq!(load(&dir, "4f2a-9c"), None);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_directory_gone_is_left_out_and_odd_keys_are_refused() {
        let dir = scratch("odd");
        save(&dir, "77aa", &kept(Some("/no/such/dir"))).unwrap();
        assert_eq!(load(&dir, "77aa").unwrap().cwd, None);
        assert!(save(&dir, "../x", &kept(None)).is_err());
        assert_eq!(load(&dir, "../x"), None);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn prunes_only_old_files_no_tab_refers_to() {
        let dir = scratch("prune");
        for key in ["kept", "recent", "old"] {
            save(&dir, key, &kept(None)).unwrap();
        }
        let keep: HashSet<String> = ["kept".to_owned()].into();
        prune(&dir, &keep, Duration::from_secs(3600));
        assert!(load(&dir, "recent").is_some());
        prune(&dir, &keep, Duration::ZERO);
        assert!(load(&dir, "kept").is_some());
        assert!(load(&dir, "recent").is_none() && load(&dir, "old").is_none());
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
