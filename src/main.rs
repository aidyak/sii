use clap::{Parser, Subcommand, ValueEnum};
use owo_colors::OwoColorize;
use serde::Deserialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const DEFAULT_SHARED_PATHS: &[&str] = &[".env", "node_modules"];

#[derive(Parser)]
#[command(name = "sii")]
#[command(about = "A tiny git worktree helper", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    List,
    /// Remove worktrees whose latest GitHub pull request has been merged.
    Prune,
    Add {
        path: String,
        branch: String,
        /// Do not link shared files after creating the worktree.
        #[arg(long)]
        no_share: bool,
        /// A path to share instead of the configured defaults. May be repeated.
        #[arg(long, value_name = "PATH", conflicts_with = "no_share")]
        share: Vec<PathBuf>,
    },
    Remove {
        branch: String,
    },
    New {
        branch: String,
        /// Do not link shared files after creating the worktree.
        #[arg(long)]
        no_share: bool,
        /// A path to share instead of the configured defaults. May be repeated.
        #[arg(long, value_name = "PATH", conflicts_with = "no_share")]
        share: Vec<PathBuf>,
    },
    /// Print shell integration code. Load it with: eval "$(sii init zsh)".
    Init {
        shell: Shell,
    },
    /// Create or enter a worktree for a branch (requires shell integration to cd).
    Checkout {
        /// Create a new branch. Accepts an optional start point after the branch name.
        #[arg(short = 'b', value_name = "BRANCH")]
        new_branch: Option<String>,
        /// An existing branch, or the optional start point when -b is used.
        #[arg(value_name = "BRANCH_OR_START_POINT")]
        target: Option<String>,
        /// Do not link shared files after creating the worktree.
        #[arg(long)]
        no_share: bool,
        /// A path to share instead of the configured defaults. May be repeated.
        #[arg(long, value_name = "PATH", conflicts_with = "no_share")]
        share: Vec<PathBuf>,
    },
    /// Link the current worktree's shared files into an existing worktree.
    Sync {
        path: PathBuf,
        /// A path to share instead of the configured defaults. May be repeated.
        #[arg(long, value_name = "PATH")]
        share: Vec<PathBuf>,
    },
}

#[derive(Clone, ValueEnum)]
enum Shell {
    Bash,
    Zsh,
}

#[derive(Debug, Deserialize, Default)]
struct Config {
    #[serde(default)]
    share: ShareConfig,
}

#[derive(Debug, Deserialize, Default)]
struct ShareConfig {
    #[serde(default)]
    paths: Vec<PathBuf>,
}

#[derive(Debug)]
struct Worktree {
    path: String,
    branch: String,
    is_main: bool,
}

fn branch_to_dir_name(branch: &str) -> String {
    // A hex encoding is deliberately unambiguous. In particular, replacing '/'
    // with '-' made `feature/a-b` collide with `feature-a/b`.
    let mut name = String::from("branch-");
    for byte in branch.as_bytes() {
        use std::fmt::Write;
        write!(&mut name, "{byte:02x}").expect("writing to a String cannot fail");
    }
    name
}

fn list_worktrees() -> Result<Vec<Worktree>, String> {
    let output = Command::new("git")
        .args(["worktree", "list", "--porcelain", "-z"])
        .output()
        .map_err(|error| format!("failed to run git: {error}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_worktrees(&stdout))
}

fn parse_worktrees(stdout: &str) -> Vec<Worktree> {
    let mut worktrees = Vec::new();

    for (index, block) in stdout.split("\0\0").enumerate() {
        let mut path = None;
        let mut branch = None;

        for line in block.split('\0') {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(p.to_string());
            }
            if let Some(name) = line.strip_prefix("branch refs/heads/") {
                branch = Some(name.to_string());
            }
        }

        if let (Some(path), Some(branch)) = (path, branch) {
            worktrees.push(Worktree {
                path,
                branch,
                is_main: index == 0,
            });
        }
    }

    worktrees
}

fn print_worktrees() -> Result<(), String> {
    let worktrees = list_worktrees()?;

    if worktrees.is_empty() {
        println!("{}", "No worktrees found.".yellow());
    } else {
        println!("{}", "Worktrees:".green().bold());
        for worktree in worktrees {
            println!(
                "  {} {} {}",
                worktree.branch.cyan().bold(),
                "->".dimmed(),
                worktree.path.dimmed(),
            );
        }
    }
    Ok(())
}

fn prune_worktrees() -> Result<(), String> {
    let worktrees = list_worktrees()?;
    let current_root = repository_root()?
        .canonicalize()
        .map_err(|error| format!("could not resolve current worktree: {error}"))?;
    let mut failed = false;
    let mut removed = 0;

    for worktree in worktrees {
        if worktree.is_main
            || Path::new(&worktree.path).canonicalize().ok().as_ref() == Some(&current_root)
        {
            continue;
        }

        let output = Command::new("gh")
            .args([
                "pr",
                "list",
                "--head",
                &worktree.branch,
                "--state",
                "all",
                "--search",
                "sort:created-desc",
                "--limit",
                "1",
                "--json",
                "state",
                "--jq",
                ".[0].state // empty",
            ])
            .output()
            .map_err(|error| format!("failed to run gh (GitHub CLI is required): {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "could not check PR for {}: {}",
                worktree.branch,
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        if String::from_utf8_lossy(&output.stdout).trim() != "MERGED" {
            println!(
                "Skipped: {} (latest PR is not merged or no PR exists)",
                worktree.branch
            );
            continue;
        }

        // Let Git protect dirty, locked, or otherwise unsafe worktrees; never force removal.
        if run_git(&["worktree", "remove", "--", &worktree.path]) == ExitCode::SUCCESS {
            println!("Pruned: {} -> {}", worktree.branch, worktree.path);
            removed += 1;
        } else {
            eprintln!("Could not prune: {}", worktree.branch);
            failed = true;
        }
    }

    println!("Pruned {removed} worktree(s).");
    if failed {
        Err("some worktrees could not be removed".to_string())
    } else {
        Ok(())
    }
}

fn run_git(args: &[&str]) -> ExitCode {
    let status = Command::new("git")
        .args(args)
        .status()
        .expect("Failed to execute git command");

    if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(status.code().unwrap_or(1) as u8)
    }
}

/// Run git while reserving stdout for a machine-readable checkout path.
fn run_git_machine_readable(args: &[&str]) -> ExitCode {
    let output = Command::new("git")
        .args(args)
        .output()
        .expect("Failed to execute git command");

    if !output.stdout.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&output.stdout));
    }
    if !output.stderr.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
    }

    if output.status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(output.status.code().unwrap_or(1) as u8)
    }
}

fn repository_root() -> Result<PathBuf, String> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| format!("failed to run git: {error}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    Ok(PathBuf::from(
        String::from_utf8_lossy(&output.stdout).trim(),
    ))
}

fn configured_paths(root: &Path) -> Result<Vec<PathBuf>, String> {
    let config_path = root.join(".sii.toml");
    if !config_path.exists() {
        return Ok(DEFAULT_SHARED_PATHS.iter().map(PathBuf::from).collect());
    }

    let contents = fs::read_to_string(&config_path)
        .map_err(|error| format!("could not read {}: {error}", config_path.display()))?;
    let config: Config = toml::from_str(&contents)
        .map_err(|error| format!("could not parse {}: {error}", config_path.display()))?;
    Ok(config.share.paths)
}

fn validate_shared_path(path: &Path) -> Result<(), String> {
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(format!(
            "shared path must stay within the repository: {}",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn create_link(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, destination)
}

#[cfg(windows)]
fn create_link(source: &Path, destination: &Path) -> std::io::Result<()> {
    if source.is_dir() {
        std::os::windows::fs::symlink_dir(source, destination)
    } else {
        std::os::windows::fs::symlink_file(source, destination)
    }
}

fn share_resources(
    source_root: &Path,
    target: &Path,
    explicit_paths: &[PathBuf],
    machine_readable: bool,
) -> Result<(), String> {
    let paths = if explicit_paths.is_empty() {
        configured_paths(source_root)?
    } else {
        explicit_paths.to_vec()
    };

    for relative_path in paths {
        validate_shared_path(&relative_path)?;
        let source = source_root.join(&relative_path);
        if !source.exists() {
            continue;
        }

        let destination = target.join(&relative_path);
        if destination.exists() || destination.is_symlink() {
            let message = format!(
                "{} {} already exists; leaving it unchanged",
                "Skipped:".yellow(),
                destination.display()
            );
            eprintln!("{message}");
            continue;
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
        }
        create_link(&source, &destination)
            .map_err(|error| format!("could not link {}: {error}", destination.display()))?;
        if machine_readable {
            eprintln!("{} {}", "Linked:".green(), relative_path.display());
        } else {
            println!("{} {}", "Linked:".green(), relative_path.display());
        }
    }

    Ok(())
}

fn path_from_current_dir(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        env::current_dir()
            .map(|directory| directory.join(path))
            .map_err(|error| format!("could not get current directory: {error}"))
    }
}

fn create_worktree(
    git_args: &[&str],
    target: &Path,
    no_share: bool,
    paths: &[PathBuf],
    machine_readable: bool,
) -> ExitCode {
    let exit_code = if machine_readable {
        run_git_machine_readable(git_args)
    } else {
        run_git(git_args)
    };
    if exit_code != ExitCode::SUCCESS || no_share {
        return exit_code;
    }

    let source_root = match repository_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("{} {error}", "Could not share files:".red());
            return ExitCode::FAILURE;
        }
    };
    let target = match path_from_current_dir(target) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{} {error}", "Could not share files:".red());
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = share_resources(&source_root, &target, paths, machine_readable) {
        eprintln!("{} {error}", "Could not share files:".red());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn checkout_target(branch: &str) -> Result<Option<PathBuf>, String> {
    for worktree in list_worktrees()? {
        if worktree.branch == branch {
            return Ok(Some(PathBuf::from(worktree.path)));
        }
    }
    Ok(None)
}

fn default_worktree_path(branch: &str) -> Result<PathBuf, String> {
    // Git lists the main worktree first, even when invoked from a linked worktree.
    let output = Command::new("git")
        .args(["worktree", "list", "--porcelain", "-z"])
        .output()
        .map_err(|error| format!("failed to run git: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let root = stdout
        .split('\0')
        .next()
        .and_then(|line| line.strip_prefix("worktree "))
        .map(Path::new)
        .ok_or("could not resolve main worktree")?;
    let mut name = root
        .file_name()
        .ok_or("main worktree has no directory name")?
        .to_os_string();
    name.push("-worktrees");
    Ok(root.with_file_name(name).join(branch_to_dir_name(branch)))
}

fn local_branch_exists(branch: &str) -> Result<bool, String> {
    let status = Command::new("git")
        .args([
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .status()
        .map_err(|error| format!("failed to run git: {error}"))?;
    Ok(status.success())
}

fn print_shell_integration(shell: Shell) {
    // `command sii` bypasses this function and invokes the executable. The
    // executable prints only the destination path for a successful checkout.
    let script = r#"sii() {
  if [ "$1" = "checkout" ]; then
    local sii_checkout_path
    sii_checkout_path="$(command sii "$@")" || return $?
    cd -- "$sii_checkout_path"
  else
    command sii "$@"
  fi
}"#;
    match shell {
        Shell::Bash | Shell::Zsh => println!("{script}"),
    }
}

fn checkout(
    new_branch: Option<String>,
    target: Option<String>,
    no_share: bool,
    paths: &[PathBuf],
) -> ExitCode {
    let creates_branch = new_branch.is_some();
    let (branch, start_point) = match new_branch {
        Some(branch) => (branch, target),
        None => match target {
            Some(branch) => (branch, None),
            None => {
                eprintln!("{} a branch is required", "Could not checkout:".red());
                return ExitCode::FAILURE;
            }
        },
    };

    if let Some(path) = match checkout_target(&branch) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{} {error}", "Could not checkout:".red());
            return ExitCode::FAILURE;
        }
    } {
        if creates_branch {
            eprintln!(
                "{} branch {branch} already has a worktree at {}",
                "Could not create branch:".red(),
                path.display()
            );
            return ExitCode::FAILURE;
        }
        println!("{}", path.display());
        return ExitCode::SUCCESS;
    }

    if creates_branch {
        match local_branch_exists(&branch) {
            Ok(true) => {
                eprintln!(
                    "{} branch {branch} already exists",
                    "Could not create branch:".red()
                );
                return ExitCode::FAILURE;
            }
            Ok(false) => {}
            Err(error) => {
                eprintln!("{} {error}", "Could not create branch:".red());
                return ExitCode::FAILURE;
            }
        }
    }

    let path = match default_worktree_path(&branch) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{} {error}", "Could not checkout:".red());
            return ExitCode::FAILURE;
        }
    };
    let path_arg = path.to_string_lossy().into_owned();
    let exit_code = if creates_branch {
        let mut args = vec!["worktree", "add", path_arg.as_str(), "-b", branch.as_str()];
        if let Some(start_point) = start_point.as_deref() {
            args.push(start_point);
        }
        create_worktree(&args, &path, no_share, paths, true)
    } else {
        create_worktree(
            &["worktree", "add", path_arg.as_str(), branch.as_str()],
            &path,
            no_share,
            paths,
            true,
        )
    };

    if exit_code == ExitCode::SUCCESS {
        println!("{}", path.display());
    }
    exit_code
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::List | Commands::Prune => {
            let result = match cli.command {
                Commands::List => print_worktrees(),
                _ => prune_worktrees(),
            };
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{} {error}", "Error:".red());
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Add {
            path,
            branch,
            no_share,
            share,
        } => create_worktree(
            &["worktree", "add", &path, &branch],
            Path::new(&path),
            no_share,
            &share,
            false,
        ),
        Commands::Remove { branch } => match checkout_target(&branch) {
            Ok(Some(path)) => run_git(&["worktree", "remove", "--", &path.to_string_lossy()]),
            Ok(None) => {
                eprintln!("No worktree found for branch {branch}");
                ExitCode::FAILURE
            }
            Err(error) => {
                eprintln!("{} {error}", "Could not remove:".red());
                ExitCode::FAILURE
            }
        },
        Commands::New {
            branch,
            no_share,
            share,
        } => {
            let path = match default_worktree_path(&branch) {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("{} {error}", "Could not create worktree:".red());
                    return ExitCode::FAILURE;
                }
            };
            create_worktree(
                &["worktree", "add", &path.to_string_lossy(), "-b", &branch],
                &path,
                no_share,
                &share,
                false,
            )
        }
        Commands::Init { shell } => {
            print_shell_integration(shell);
            ExitCode::SUCCESS
        }
        Commands::Checkout {
            new_branch,
            target,
            no_share,
            share,
        } => checkout(new_branch, target, no_share, &share),
        Commands::Sync { path, share } => {
            let source_root = match repository_root() {
                Ok(root) => root,
                Err(error) => {
                    eprintln!("{} {error}", "Could not share files:".red());
                    return ExitCode::FAILURE;
                }
            };
            let target = match path_from_current_dir(&path) {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("{} {error}", "Could not share files:".red());
                    return ExitCode::FAILURE;
                }
            };
            match share_resources(&source_root, &target, &share, false) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{} {error}", "Could not share files:".red());
                    ExitCode::FAILURE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::branch_to_dir_name;

    #[test]
    fn branch_paths_are_unambiguous() {
        assert_ne!(
            branch_to_dir_name("feature/a-b"),
            branch_to_dir_name("feature-a/b")
        );
        assert_eq!(
            branch_to_dir_name("feature/foo"),
            "branch-666561747572652f666f6f"
        );
    }
}
