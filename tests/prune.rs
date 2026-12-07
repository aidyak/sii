#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

struct Repository {
    root: PathBuf,
}

impl Repository {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "sii-prune-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("bin")).unwrap();
        let repo = Self { root };
        repo.git(&["init", "--initial-branch=main"]);
        repo.git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ]);
        // Mock only GitHub: all worktree creation/removal uses real Git.
        let gh = repo.root.join("bin/gh");
        fs::write(
            &gh,
            r#"#!/bin/sh
test "$1 $2 $3" = 'pr list --head' || exit 2
test "$5 $6 $7 $8" = '--state all --search sort:created-desc' || exit 2
test "$9" = '--limit' || exit 2
test "${10}" = '1' || exit 2
case "$4" in
  merged|dirty|locked|current) echo MERGED ;;
  open) echo OPEN ;;
  closed) echo CLOSED ;;
  missing) ;;
  error) echo 'authentication failed' >&2; exit 1 ;;
  *) exit 2 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(gh, fs::Permissions::from_mode(0o755)).unwrap();
        repo
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .current_dir(&self.root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn add(&self, branch: &str) {
        self.git(&["worktree", "add", "-b", branch, &format!("trees/{branch}")]);
    }

    fn prune(&self, directory: &str) -> std::process::Output {
        let path = std::env::join_paths(
            std::iter::once(self.root.join("bin"))
                .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_sii"))
            .current_dir(self.root.join(directory))
            .env("PATH", path)
            .arg("prune")
            .output()
            .unwrap()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn removes_only_merged_worktrees_and_keeps_branches() {
    let repo = Repository::new();
    for branch in ["merged", "open", "closed", "missing"] {
        repo.add(branch);
    }
    let output = repo.prune(".");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!repo.root.join("trees/merged").exists());
    for branch in ["open", "closed", "missing"] {
        assert!(repo.root.join(format!("trees/{branch}")).exists());
    }
    repo.git(&["show-ref", "--verify", "refs/heads/merged"]);
}

#[test]
fn protects_dirty_locked_main_and_current_worktrees_and_continues() {
    let repo = Repository::new();
    for branch in ["dirty", "locked", "current", "merged"] {
        repo.add(branch);
    }
    fs::write(repo.root.join("trees/dirty/untracked.txt"), "keep me").unwrap();
    repo.git(&["worktree", "lock", "trees/locked"]);
    let output = repo.prune("trees/current");
    assert!(!output.status.success());
    for branch in ["dirty", "locked", "current"] {
        assert!(repo.root.join(format!("trees/{branch}")).exists());
    }
    assert_eq!(
        fs::read_to_string(repo.root.join("trees/dirty/untracked.txt")).unwrap(),
        "keep me"
    );
    assert!(!repo.root.join("trees/merged").exists());
    assert!(repo.root.join(".git").exists());
}

#[test]
fn github_errors_fail_without_removing_worktree() {
    let repo = Repository::new();
    repo.add("error");
    let output = repo.prune(".");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("authentication failed"));
    assert!(repo.root.join("trees/error").exists());
}

#[test]
fn detached_worktrees_are_skipped() {
    let repo = Repository::new();
    repo.git(&["worktree", "add", "--detach", "trees/detached"]);
    assert!(repo.prune(".").status.success());
    assert!(repo.root.join("trees/detached").exists());
}
