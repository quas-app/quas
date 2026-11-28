//! What runs in a terminal, read from the system: a process's working
//! directory and command line (F24).

use std::path::PathBuf;

use quas_core::shell;

/// The working directory of process `pid`.
#[cfg(target_os = "macos")]
pub fn cwd(pid: i32) -> Option<PathBuf> {
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;

    // SAFETY: proc_pidinfo writes at most `size` bytes into `info`, which is
    // plain data, and the path it holds ends with a zero byte.
    unsafe {
        let mut info: libc::proc_vnodepathinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as libc::c_int;
        let read = libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut info).cast(), size);
        if read != size {
            return None;
        }
        let path = CStr::from_ptr(info.pvi_cdir.vip_path.as_ptr().cast::<libc::c_char>());
        let path = PathBuf::from(OsStr::from_bytes(path.to_bytes()));
        path.is_absolute().then_some(path)
    }
}

#[cfg(target_os = "linux")]
pub fn cwd(pid: i32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The arguments process `pid` was started with.
#[cfg(target_os = "macos")]
pub fn argv(pid: i32) -> Option<Vec<String>> {
    let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    // SAFETY: the first call only reports the size; the second writes at
    // most `size` bytes into a buffer of that size.
    unsafe {
        if libc::sysctl(name.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
        let mut buffer = vec![0u8; size];
        if libc::sysctl(name.as_mut_ptr(), 3, buffer.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
        buffer.truncate(size);
        shell::procargs(&buffer)
    }
}

#[cfg(target_os = "linux")]
pub fn argv(pid: i32) -> Option<Vec<String>> {
    let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    Some(bytes.split(|&byte| byte == 0).filter(|word| !word.is_empty()).map(|word| String::from_utf8_lossy(word).into_owned()).collect())
}

/// The first line of the file at `path` when it starts with `#!`.
pub fn shebang(path: &str) -> Option<String> {
    use std::io::Read;
    let mut start = [0u8; 256];
    let read = std::fs::File::open(path).and_then(|mut file| file.read(&mut start)).ok()?;
    let start = &start[..read];
    if !start.starts_with(b"#!") {
        return None;
    }
    let line = start.split(|&byte| byte == b'\n').next()?;
    Some(String::from_utf8_lossy(line).into_owned())
}

/// The command offered for the program `pid` runs (F24-4).
pub fn offered_command(pid: i32) -> Option<String> {
    shell::offered_command(&argv(pid)?, shebang)
}

/// The foreground process group of the terminal process `pid` runs on,
/// as a terminal's own master would tell it (F26, F43).
#[cfg(target_os = "macos")]
pub fn terminal_group(pid: i32) -> Option<i32> {
    // SAFETY: proc_pidinfo writes at most `size` bytes into `info`, which is plain data.
    unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let read = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size);
        (read == size).then_some(info.e_tpgid as i32).filter(|&group| group > 0)
    }
}

#[cfg(not(target_os = "macos"))]
pub fn terminal_group(_pid: i32) -> Option<i32> {
    None
}

/// The processes whose controlling terminal is `tty`, such as `/dev/ttys003`:
/// whatever runs on a terminal, the jobs a shell left behind included (F7-8).
#[cfg(target_os = "macos")]
pub fn on_tty(tty: &std::path::Path) -> Vec<i32> {
    use std::os::unix::fs::MetadataExt;
    /// libproc.h's PROC_TTY_ONLY, which the libc crate does not have.
    const PROC_TTY_ONLY: u32 = 3;
    let Ok(device) = std::fs::metadata(tty).map(|metadata| metadata.rdev() as u32) else {
        return Vec::new();
    };
    let mut pids = vec![0i32; 4096];
    let size = (pids.len() * std::mem::size_of::<i32>()) as libc::c_int;
    // SAFETY: proc_listpids writes at most `size` bytes of pids into the buffer.
    let bytes = unsafe { libc::proc_listpids(PROC_TTY_ONLY, device, pids.as_mut_ptr().cast(), size) };
    pids.truncate(bytes.max(0) as usize / std::mem::size_of::<i32>());
    pids.retain(|&pid| pid > 0);
    pids
}

#[cfg(not(target_os = "macos"))]
pub fn on_tty(_tty: &std::path::Path) -> Vec<i32> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn reads_a_running_process() {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let mut child = Command::new("sleep").arg("30").current_dir(&dir).spawn().unwrap();
        let pid = child.id() as i32;
        let found = (argv(pid), cwd(pid));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(found.0, Some(vec!["sleep".to_owned(), "30".to_owned()]));
        assert_eq!(found.1.map(|path| path.canonicalize().unwrap()), Some(dir));
    }

    #[test]
    fn a_shebang_is_the_first_line() {
        let path = std::env::temp_dir().join(format!("quas-shebang-{}", std::process::id()));
        std::fs::write(&path, "#!/usr/bin/env node\nconsole.log(1)\n").unwrap();
        assert_eq!(shebang(path.to_str().unwrap()).as_deref(), Some("#!/usr/bin/env node"));
        std::fs::write(&path, "plain").unwrap();
        assert_eq!(shebang(path.to_str().unwrap()), None);
        std::fs::remove_file(&path).unwrap();
    }
}
