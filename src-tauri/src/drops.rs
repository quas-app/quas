//! Files dropped on a terminal, made readable by the tab's programs (F30-4).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `paths` as a tab's programs can read them: a file in the system's
/// `TemporaryItems`, which only the app it was dropped on may read, such as
/// a screenshot dragged from its thumbnail, copied into a folder of its own
/// under `drops`; any other path, or one that cannot be copied, as it is.
pub fn readable(paths: Vec<String>, drops: &Path) -> Vec<String> {
    paths
        .into_iter()
        .map(|path| match copy_if_private(Path::new(&path), drops) {
            Some(copy) => copy.to_string_lossy().into_owned(),
            None => path,
        })
        .collect()
}

fn copy_if_private(path: &Path, drops: &Path) -> Option<PathBuf> {
    if !path.components().any(|part| part.as_os_str() == "TemporaryItems") || !path.is_file() {
        return None;
    }
    let name = path.file_name()?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos();
    // A folder per file keeps its name, even when two dropped files share
    // one; the count keeps two copies in the same instant apart.
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = drops.join(format!("{}-{stamp}-{count}", std::process::id()));
    fs::create_dir_all(&dir).ok()?;
    let copy = dir.join(name);
    fs::copy(path, &copy).ok()?;
    Some(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder under `target`: macOS keeps anyone from removing a folder
    /// named `TemporaryItems` under the temporary folder, so tests stay out of it.
    fn scratch(name: &str) -> PathBuf {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target");
        let dir = target.join(format!("quas-drops-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_a_file_from_temporary_items_keeping_its_name() {
        let dir = scratch("copy");
        let source = dir.join("TemporaryItems/NSIRD_screencaptureui_x/Screenshot 1.heic");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"image").unwrap();

        let paths = readable(vec![source.to_string_lossy().into_owned()], &dir.join("drops"));

        let copy = PathBuf::from(&paths[0]);
        assert!(copy.starts_with(dir.join("drops")), "{copy:?}");
        assert_eq!(copy.file_name().unwrap(), "Screenshot 1.heic");
        assert_eq!(fs::read(&copy).unwrap(), b"image");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_other_paths_and_what_cannot_be_copied() {
        let dir = scratch("keep");
        let file = dir.join("Desktop/shot.png");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"image").unwrap();
        let folder = dir.join("TemporaryItems/folder");
        fs::create_dir_all(&folder).unwrap();
        let missing = dir.join("TemporaryItems/gone.png");
        let paths: Vec<String> = [&file, &folder, &missing].iter().map(|path| path.to_string_lossy().into_owned()).collect();

        assert_eq!(readable(paths.clone(), &dir.join("drops")), paths);
        assert!(!dir.join("drops").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
