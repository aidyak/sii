use std::{fs, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

fn sii(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sii"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn uses_sibling_directory_from_main_and_linked_worktrees() {
    let temp = std::env::temp_dir().join(format!(
        "sii-worktrees-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let root = temp.join("my repo");
    fs::create_dir_all(root.join("nested")).unwrap();
    git(&root, &["init", "--initial-branch=main"]);
    git(
        &root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    );
    // The main worktree must also be found when its HEAD is detached.
    git(&root, &["checkout", "--detach"]);
    let output = sii(
        &root.join("nested"),
        &["checkout", "-b", "one", "--no-share"],
    );
    assert!(output.status.success(), "{output:?}");
    let one = temp.join("my repo-worktrees/branch-6f6e65");
    assert_eq!(
        Path::new(String::from_utf8_lossy(&output.stdout).trim()),
        one.canonicalize().unwrap()
    );
    assert!(!root.join("worktrees").exists());

    let output = sii(&one, &["new", "two", "--no-share"]);
    assert!(output.status.success(), "{output:?}");
    let two = temp.join("my repo-worktrees/branch-74776f");
    assert!(two.is_dir());
    git(&root, &["branch", "three"]);
    let output = sii(&two, &["checkout", "three", "--no-share"]);
    assert!(output.status.success(), "{output:?}");
    assert!(temp.join("my repo-worktrees/branch-7468726565").is_dir());
    assert!(sii(&two, &["remove", "one"]).status.success());
    assert!(!one.exists());

    // Old and custom locations keep working without being moved.
    for path in ["worktrees/legacy", "custom"] {
        let branch = if path == "custom" { "custom" } else { "legacy" };
        git(&root, &["worktree", "add", "-b", branch, path]);
        let output = sii(&two, &["checkout", branch, "--no-share"]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            Path::new(String::from_utf8_lossy(&output.stdout).trim()),
            root.join(path).canonicalize().unwrap()
        );
        assert!(sii(&two, &["remove", branch]).status.success());
        assert!(!root.join(path).exists());
    }
    assert!(!sii(&root, &["remove", "missing"]).status.success());
    fs::write(two.join("untracked.txt"), "keep me").unwrap();
    assert!(!sii(&root, &["remove", "two"]).status.success());
    assert!(two.join("untracked.txt").exists());
    fs::remove_dir_all(temp).unwrap();
}
