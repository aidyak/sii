use clap::{Parser, Subcommand};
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
    /// Link the current worktree's shared files into an existing worktree.
    Sync {
        path: PathBuf,
        /// A path to share instead of the configured defaults. May be repeated.
        #[arg(long, value_name = "PATH")]
        share: Vec<PathBuf>,
    },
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
}

fn branch_to_dir_name(branch: &str) -> String {
    branch.replace("/", "-")
}

fn list_worktrees() -> Vec<Worktree> {
    let output = Command::new("git")
        .args(["worktree", "list", "--porcelain"])
        .output()
        .expect("failed to run git");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut worktrees = Vec::new();

    for block in stdout.split("\n\n") {
        let mut path = None;
        let mut branch = None;

        for line in block.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(p.to_string());
            }
            if let Some(name) = line.strip_prefix("branch refs/heads/") {
                branch = Some(name.to_string());
            }
        }

        if let (Some(path), Some(branch)) = (path, branch) {
            worktrees.push(Worktree { path, branch });
        }
    }

    worktrees
}

fn print_worktrees() {
    let worktrees = list_worktrees();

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
            eprintln!(
                "{} {} already exists; leaving it unchanged",
                "Skipped:".yellow(),
                destination.display()
            );
            continue;
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
        }
        create_link(&source, &destination)
            .map_err(|error| format!("could not link {}: {error}", destination.display()))?;
        println!("{} {}", "Linked:".green(), relative_path.display());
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
) -> ExitCode {
    let exit_code = run_git(git_args);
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
    if let Err(error) = share_resources(&source_root, &target, paths) {
        eprintln!("{} {error}", "Could not share files:".red());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::List => {
            print_worktrees();
            ExitCode::SUCCESS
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
        ),
        Commands::Remove { branch } => {
            let dir_name = branch_to_dir_name(&branch);
            let path = format!("worktrees/{}", dir_name);
            run_git(&["worktree", "remove", &path])
        }
        Commands::New {
            branch,
            no_share,
            share,
        } => {
            let dir_name = branch_to_dir_name(&branch);
            let path = format!("worktrees/{}", dir_name);
            create_worktree(
                &["worktree", "add", &path, "-b", &branch],
                Path::new(&path),
                no_share,
                &share,
            )
        }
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
            match share_resources(&source_root, &target, &share) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{} {error}", "Could not share files:".red());
                    ExitCode::FAILURE
                }
            }
        }
    }
}
