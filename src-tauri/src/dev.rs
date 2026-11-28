//! Features for developing Quas in Quas (docs/development.md), compiled only
//! into development builds (docs/decisions/0014-development-only-features.md).

use std::path::Path;

/// Runs a checkout as Quas once this Quas has quit (D1-4, D1-5, D1-7).
const RUN_AS_QUAS: &str = include_str!("../../scripts/run-as-quas.sh");

/// The checkout this Quas was built from: `src-tauri`'s parent, as Cargo
/// saw it at build time, a path on this machine in a development build.
pub fn source() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

/// The window title naming the checkout, with the home directory as `~`,
/// after the product's name, `Quas`, or `Quas Test` for a test Quas (D1-1, D2-2).
pub fn title(product: &str) -> String {
    let source = source().display().to_string();
    let home = std::env::var("HOME").unwrap_or_default();
    let shown = match source.strip_prefix(&home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => format!("~{rest}"),
        _ => source,
    };
    format!("{product} — dev: {shown}")
}

/// Which of `paths` are checkouts of the repository this Quas was built
/// from, by their `origin` (D1-2).
pub fn same_source(paths: Vec<String>) -> Vec<String> {
    let Some(origin) = quas_core::origin(source()) else { return Vec::new() };
    paths.into_iter().filter(|path| quas_core::origin(Path::new(path)).as_ref() == Some(&origin)).collect()
}

/// Whether `dir` holds the checkout this Quas was built from (D1-6).
pub fn holds_source(dir: &Path) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    real(source()).starts_with(real(dir))
}

/// Starts the script that runs `checkout` as Quas, in a session of its own
/// so it outlives this Quas, which the page quits right after (D1-3).
pub fn run_as_quas(checkout: &str) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    // The script goes to bash as an argument, so no file is left behind.
    let mut command = std::process::Command::new("/bin/bash");
    command
        .arg("-c")
        .arg(RUN_AS_QUAS)
        .arg("run-as-quas.sh")
        .arg(checkout)
        .arg(source())
        .arg(std::process::id().to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    // SAFETY: setsid only detaches the child from this process's session,
    // between fork and exec, touching no shared state.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    command.spawn().map(|_| ()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_the_source_in_its_own_directories() {
        assert!(holds_source(source()));
        assert!(holds_source(source().parent().unwrap()));
        assert!(!holds_source(&source().join("src-tauri")));
        assert!(!holds_source(Path::new("/nonexistent/quas")));
    }

    #[test]
    fn names_the_source_in_the_title() {
        assert!(title("Quas").starts_with("Quas — dev: "));
        assert!(title("Quas Test").starts_with("Quas Test — dev: "));
        assert!(title("Quas").ends_with(source().file_name().unwrap().to_str().unwrap()));
    }
}
