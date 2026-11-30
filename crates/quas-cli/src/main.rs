use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use quas_core::{branches, hooks};
use quas_core::{Workspace, Workspaces};

const USAGE: &str = "\
usage: quas <command> [arguments]

commands:
  new <name> [--branch <branch>] <repo>...
                          create a workspace with a worktree of each repository,
                          on a new <branch> (default: the workspace name)
                          from the repository's default branch
  add <name> [--branch <branch>] <repo>...
                          add repositories to a workspace, on <branch>
                          (default: the branch its worktrees share)
  list [--json]           list workspaces and their repositories
  branches <repo>         list the branches a new branch can start from,
                          most recent first
  path <name>             print a workspace's directory
  rm [--force] <name>     remove a workspace's worktrees, and their branches
                          unless they have commits found on no other branch
  rm [--force] <name> <repo>...
                          remove only these repositories from a workspace
  hook install            add agent status hooks to Claude Code's user settings
  hook uninstall          remove them again
  hook status             tell whether they are installed

A <repo> may be written <repo>@<branch> to start its new branch from <branch>
instead of the default branch.

Workspaces live in $QUAS_WORKSPACES_DIR, or ~/quas/workspaces when it is unset.
Claude Code's settings are $CLAUDE_CONFIG_DIR/settings.json, or
~/.claude/settings.json.";

enum Failure {
    Usage(String),
    Error(String),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(message)) => {
            if !message.is_empty() {
                eprintln!("quas: {message}");
            }
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Err(Failure::Error(message)) => {
            eprintln!("quas: {message}");
            ExitCode::from(1)
        }
    }
}

fn run(args: &[String]) -> Result<(), Failure> {
    let (command, rest) = args.split_first().ok_or_else(|| Failure::Usage(String::new()))?;
    if command == "hook" {
        return hook(rest);
    }
    let workspaces = Workspaces::from_env().map_err(error)?;
    match command.as_str() {
        "new" | "add" => {
            let (name, rest) = rest
                .split_first()
                .ok_or_else(|| Failure::Usage(format!("{command} needs a name and at least one repository")))?;
            let (branch, repos) = take_branch(rest)?;
            if repos.is_empty() {
                return Err(Failure::Usage(format!("{command} needs at least one repository")));
            }
            let workspace = if command == "new" {
                workspaces.create(name, &repos, branch.as_deref())
            } else {
                workspaces.add(name, &repos, branch.as_deref())
            }
            .map_err(error)?;
            println!("{}", workspace.path.display());
            Ok(())
        }
        "branches" => match rest {
            [repo] => {
                for branch in branches::list(Path::new(repo)).map_err(error)? {
                    let mark = if branch.default { "\tdefault" } else if branch.current { "\tcurrent" } else { "" };
                    println!("{}{mark}", branch.name);
                }
                Ok(())
            }
            _ => Err(Failure::Usage("branches needs one repository".into())),
        },
        "list" => {
            let json = match rest {
                [] => false,
                [flag] if flag == "--json" => true,
                _ => return Err(Failure::Usage("list takes only --json".into())),
            };
            let all = workspaces.list().map_err(error)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&all).map_err(error)?);
            } else {
                for workspace in &all {
                    println!("{}", summary(workspace));
                }
            }
            Ok(())
        }
        "path" => match rest {
            [name] => {
                println!("{}", workspaces.get(name).map_err(error)?.path.display());
                Ok(())
            }
            _ => Err(Failure::Usage("path needs a workspace name".into())),
        },
        "rm" => {
            let force = rest.iter().any(|arg| arg == "--force");
            let names: Vec<&String> = rest.iter().filter(|arg| *arg != "--force").collect();
            let Some((name, repos)) = names.split_first() else {
                return Err(Failure::Usage("rm needs a workspace name".into()));
            };
            let kept = if repos.is_empty() {
                workspaces.remove(name, force).map_err(error)?
            } else {
                let repos: Vec<String> = repos.iter().map(|repo| repo.to_string()).collect();
                workspaces.remove_repos(name, &repos, force).map_err(error)?.1
            };
            for branch in kept {
                println!("kept branch {} in {}: it has commits found on no other branch", branch.branch, branch.repo);
            }
            Ok(())
        }
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(Failure::Usage(format!("unknown command {other}"))),
    }
}

/// `quas hook` alone is what the installed hooks run: it forwards the event on
/// stdin to the app and always succeeds, so it can never disturb the agent.
fn hook(args: &[String]) -> Result<(), Failure> {
    let Some(action) = args.first() else {
        let mut input = String::new();
        let _ = std::io::stdin().take(1 << 20).read_to_string(&mut input);
        let socket = std::env::var_os(hooks::SOCKET_ENV).filter(|value| !value.is_empty());
        let terminal = std::env::var(hooks::TERMINAL_ENV).ok().filter(|value| !value.is_empty());
        let _ = hooks::forward(&input, socket.as_deref().map(Path::new), terminal.as_deref());
        return Ok(());
    };
    if args.len() > 1 {
        return Err(Failure::Usage(format!("hook {action} takes no arguments")));
    }
    let settings = hooks::settings_path().map_err(error)?;
    match action.as_str() {
        "install" => {
            let quas = std::env::current_exe().map_err(error)?;
            let changed = hooks::install(&settings, &quas).map_err(error)?;
            println!("{} {}", if changed { "installed in" } else { "already installed in" }, settings.display());
            Ok(())
        }
        "uninstall" => {
            let changed = hooks::uninstall(&settings).map_err(error)?;
            println!("{} {}", if changed { "removed from" } else { "not installed in" }, settings.display());
            Ok(())
        }
        "status" => {
            let installed = hooks::is_installed(&settings).map_err(error)?;
            println!("{} {}", if installed { "installed in" } else { "not installed in" }, settings.display());
            Ok(())
        }
        other => Err(Failure::Usage(format!("unknown hook action {other}"))),
    }
}

/// Splits `--branch <branch>` from the repository paths.
fn take_branch(args: &[String]) -> Result<(Option<String>, Vec<PathBuf>), Failure> {
    let mut branch = None;
    let mut repos = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--branch" {
            let value = args.next().ok_or_else(|| Failure::Usage("--branch needs a branch name".into()))?;
            if branch.replace(value.clone()).is_some() {
                return Err(Failure::Usage("--branch given twice".into()));
            }
        } else {
            repos.push(PathBuf::from(arg));
        }
    }
    Ok((branch, repos))
}

fn summary(workspace: &Workspace) -> String {
    let repos: Vec<&str> = workspace.repos.iter().map(|repo| repo.name.as_str()).collect();
    format!("{}\t{}", workspace.name, repos.join(", "))
}

fn error(error: impl std::fmt::Display) -> Failure {
    Failure::Error(error.to_string())
}
