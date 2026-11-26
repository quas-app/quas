//! Shell words: quoting them, and the command line a terminal tab offers
//! to run again after a restart (F24).

/// Quotes a word for a POSIX shell.
pub fn quote(word: &str) -> String {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:@".contains(c)) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// The arguments in a macOS `KERN_PROCARGS2` buffer: the argument count,
/// the executable's path, padding, then the arguments, each ending in a
/// zero byte, followed by the environment, which is left out.
pub fn procargs(buffer: &[u8]) -> Option<Vec<String>> {
    let count = i32::from_ne_bytes(buffer.get(..4)?.try_into().ok()?);
    let count = usize::try_from(count).ok()?;
    let mut rest = &buffer[4..];
    // The executable's path, then the zero bytes padding it.
    let end = rest.iter().position(|&byte| byte == 0)?;
    rest = &rest[end..];
    let start = rest.iter().position(|&byte| byte != 0)?;
    rest = &rest[start..];
    let mut words = Vec::with_capacity(count);
    for _ in 0..count {
        let end = rest.iter().position(|&byte| byte == 0)?;
        words.push(String::from_utf8_lossy(&rest[..end]).into_owned());
        rest = &rest[end + 1..];
    }
    Some(words)
}

/// The command line to offer for a program started with `argv`, or None
/// when there is nothing to offer or a word has a control character, which
/// typing could turn into running it. `shebang` gives the first line of a
/// file when it starts with `#!`: a script started through it, which shows
/// as its interpreter followed by the script's path, is offered as the
/// script with its arguments.
pub fn offered_command(argv: &[String], shebang: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut words = argv;
    if let [interpreter, script, ..] = argv {
        let name = interpreter.rsplit('/').next().unwrap_or(interpreter);
        let started_by_line = script.starts_with('/')
            && shebang(script).is_some_and(|line| line.split(|c: char| c.is_whitespace() || c == '/').any(|word| word == name));
        if started_by_line {
            words = &argv[1..];
        }
    }
    if words.is_empty() || words.iter().any(|word| word.chars().any(char::is_control)) {
        return None;
    }
    Some(words.iter().map(|word| quote(word)).collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn quoting_protects_shell_characters() {
        assert_eq!(quote("claude"), "claude");
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), r"'it'\''s'");
    }

    #[test]
    fn procargs_reads_the_arguments_only() {
        let mut buffer = 2i32.to_ne_bytes().to_vec();
        buffer.extend(b"/bin/sleep\0\0\0\0sleep\0");
        buffer.extend(b"600\0PATH=/bin\0");
        assert_eq!(procargs(&buffer), Some(words(&["sleep", "600"])));
        assert_eq!(procargs(&buffer[..10]), None);
    }

    #[test]
    fn commands_are_offered_quoted() {
        let none = |_: &str| None;
        assert_eq!(offered_command(&words(&["sleep", "600"]), none).as_deref(), Some("sleep 600"));
        assert_eq!(offered_command(&words(&["grep", "a b", "it's"]), none).as_deref(), Some(r"grep 'a b' 'it'\''s'"));
        assert_eq!(offered_command(&words(&["echo", "x\ny"]), none), None);
        assert_eq!(offered_command(&[], none), None);
    }

    #[test]
    fn a_script_started_through_its_line_is_offered_without_the_interpreter() {
        let npm = |path: &str| (path == "/opt/homebrew/bin/npm").then(|| "#!/usr/bin/env node".to_owned());
        let argv = words(&["node", "/opt/homebrew/bin/npm", "run", "dev"]);
        assert_eq!(offered_command(&argv, npm).as_deref(), Some("/opt/homebrew/bin/npm run dev"));
        // A script given to an interpreter by hand stays as typed.
        let argv = words(&["node", "server.js"]);
        assert_eq!(offered_command(&argv, npm).as_deref(), Some("node server.js"));
        let argv = words(&["python3", "/opt/homebrew/bin/npm"]);
        assert_eq!(offered_command(&argv, npm).as_deref(), Some("python3 /opt/homebrew/bin/npm"));
    }
}
