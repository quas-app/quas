use std::path::PathBuf;
use std::process::ExitCode;

use quas_core::{Workspace, Workspaces};

const USAGE: &str = "\
usage: quas <command> [arguments]

commands:
  new <name> [--branch <branch>] <repo>...
                          create a workspace with a worktree of each repository,
                          on <branch> (default: the workspace name)
  add <name> [--branch <branch>] <repo>...
                          add repositories to a workspace, on <branch>
                          (default: the branch its worktrees share)
  list [--json]           list workspaces and their repositories
  path <name>             print a workspace's directory
  rm [--force] <name>     remove a workspace's worktrees (branches are kept)

Workspaces live in $QUAS_WORKSPACES_DIR, or ~/quas/workspaces when it is unset.";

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
            let (force, name) = match rest {
                [name] if name != "--force" => (false, name),
                [flag, name] | [name, flag] if flag == "--force" => (true, name),
                _ => return Err(Failure::Usage("rm needs a workspace name".into())),
            };
            workspaces.remove(name, force).map_err(error)
        }
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(Failure::Usage(format!("unknown command {other}"))),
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
