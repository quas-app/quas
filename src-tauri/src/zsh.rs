//! Quas's zsh integration: startup files that load the user's own, then
//! report each command line as it starts and ends (F24-4, F24-5,
//! docs/decisions/0012-zsh-integration.md).

use std::fs;
use std::path::Path;

use portable_pty::CommandBuilder;

/// Helpers every file uses, defined by `.zshenv`, which zsh reads first.
/// `__quas_enter` sets `ZDOTDIR` to the user's before one of their files is
/// sourced; `__quas_leave` notes it, in case that file changed it, and sets
/// Quas's again for the next file zsh looks for.
const ZSHENV: &str = r#"# Quas's zsh integration (docs/decisions/0012-zsh-integration.md).
__quas_dir=$ZDOTDIR
__quas_user=${QUAS_USER_ZDOTDIR-__quas_unset}
unset QUAS_USER_ZDOTDIR
__quas_enter() { if [[ $__quas_user == __quas_unset ]]; then unset ZDOTDIR; else ZDOTDIR=$__quas_user; fi }
__quas_leave() { __quas_user=${ZDOTDIR-__quas_unset}; ZDOTDIR=$__quas_dir }
__quas_source() { [[ -r ${ZDOTDIR:-$HOME}/$1 ]] && source ${ZDOTDIR:-$HOME}/$1 }
__quas_finish() {
  __quas_enter
  unset -f __quas_enter __quas_leave __quas_source __quas_finish
  unset __quas_dir __quas_user
}
__quas_enter; __quas_source .zshenv; __quas_leave
"#;

const ZPROFILE: &str = r#"# Quas's zsh integration (docs/decisions/0012-zsh-integration.md).
__quas_enter; __quas_source .zprofile; __quas_leave
"#;

const ZSHRC: &str = r#"# Quas's zsh integration (docs/decisions/0012-zsh-integration.md).
# /etc/zshrc, run just before, found Quas's directory in ZDOTDIR: keep the
# history where it would be without Quas.
__quas_enter
[[ $HISTFILE == $__quas_dir/.zsh_history ]] && HISTFILE=${ZDOTDIR:-$HOME}/.zsh_history
__quas_source .zshrc; __quas_leave
# The command line as typed, as it starts, and none once it has ended.
__quas_preexec() { print -rn -- $'\e]6973;command;'"$(print -rn -- "${1:-$3}" | base64 | tr -d '\n')"$'\a' }
__quas_precmd() { print -rn -- $'\e]6973;command;\a' }
autoload -Uz add-zsh-hook
add-zsh-hook preexec __quas_preexec
add-zsh-hook precmd __quas_precmd
[[ -o login ]] || __quas_finish
"#;

const ZLOGIN: &str = r#"# Quas's zsh integration (docs/decisions/0012-zsh-integration.md).
__quas_enter; __quas_source .zlogin; __quas_leave
__quas_finish
"#;

/// Writes the startup files into `dir`, replacing older ones.
pub fn write(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    for (name, text) in [(".zshenv", ZSHENV), (".zprofile", ZPROFILE), (".zshrc", ZSHRC), (".zlogin", ZLOGIN)] {
        fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// Makes `command`, the user's shell, start with the files in `dir` when
/// it is zsh. Other shells are left as they are.
pub fn apply(command: &mut CommandBuilder, shell: &str, dir: &Path) {
    if Path::new(shell).file_name().is_none_or(|name| name != "zsh") {
        return;
    }
    match std::env::var_os("ZDOTDIR") {
        Some(user) => command.env("QUAS_USER_ZDOTDIR", user),
        None => command.env_remove("QUAS_USER_ZDOTDIR"),
    }
    command.env("ZDOTDIR", dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::{size, PtySession};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    #[test]
    fn loads_the_users_files_and_reports_command_lines() {
        let base = std::env::temp_dir().join(format!("quas-zsh-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let ours = base.join("quas");
        let user = base.join("user");
        write(&ours).unwrap();
        fs::create_dir_all(&user).unwrap();
        fs::write(user.join(".zshenv"), "export FROM_ENV=env\n").unwrap();
        fs::write(user.join(".zshrc"), "alias later='echo ran-later'\nPROMPT='> '\n").unwrap();
        fs::write(user.join(".zlogin"), "export FROM_LOGIN=login\n").unwrap();

        let mut command = CommandBuilder::new("/bin/zsh");
        command.args(["-l", "-i"]);
        command.env("HOME", &base);
        command.env("QUAS_USER_ZDOTDIR", &user);
        command.env("ZDOTDIR", &ours);
        let (sender, receiver) = mpsc::channel();
        let mut session = PtySession::spawn(command, size(200, 24), move |bytes| {
            let _ = sender.send(bytes.to_vec());
        }, |_| {})
        .unwrap();
        session.write(b"later; echo \"[$ZDOTDIR|$FROM_ENV|$FROM_LOGIN|${__quas_dir-gone}|${HISTFILE:t}:${HISTFILE:h:t}]\"\n").unwrap();

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = String::new();
        // HISTFILE is the user's when /etc/zshrc sets one, as on macOS.
        let history = if std::fs::read_to_string("/etc/zshrc").is_ok_and(|text| text.contains("HISTFILE")) { ".zsh_history:user" } else { ":" };
        let done = format!("[{}|env|login|gone|{history}]", user.display());
        while !output.contains(&done) {
            let wait = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(wait) {
                Ok(bytes) => output.push_str(&String::from_utf8_lossy(&bytes)),
                Err(_) => panic!("no {done:?} in {output:?}"),
            }
        }
        fs::remove_dir_all(&base).unwrap();
        assert!(output.contains("ran-later"), "{output:?}");
        // The line as typed, reported base64-encoded.
        let typed = "later; echo \"[$ZDOTDIR|$FROM_ENV|$FROM_LOGIN|${__quas_dir-gone}|${HISTFILE:t}:${HISTFILE:h:t}]\"";
        let started = format!("\x1b]6973;command;{}\x07", encode(typed));
        assert!(output.contains(&started), "{output:?}");
        assert!(output.contains("\x1b]6973;command;\x07"), "{output:?}");
    }

    /// Standard base64, for checking what the hooks wrote.
    fn encode(text: &str) -> String {
        const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in text.as_bytes().chunks(3) {
            let bytes = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = (u32::from(bytes[0]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2]);
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }
}
