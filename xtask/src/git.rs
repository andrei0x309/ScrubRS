use crate::package::run_cmd;
use std::process::Command;

pub fn ensure_clean_tree() -> Result<(), String> {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .map_err(|e| format!("Failed to run 'git status': {e}"))?;

    if !output.status.success() {
        return Err("'git status' failed. Are you inside a git repository?".to_owned());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    if !stdout.trim().is_empty() {
        return Err(format!(
            "Uncommitted changes detected:\n{}\nCommit your changes before running 'cargo release'.",
            stdout.trim()
        ));
    }
    Ok(())
}

pub fn tag_exists(tag: &str) -> Result<bool, String> {
    let output = Command::new("git")
        .args(["tag", "--list", tag])
        .output()
        .map_err(|e| format!("Failed to check existing git tags: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.lines().any(|line| line.trim() == tag))
}

pub fn commit_version_bump(tag: &str) -> Result<(), String> {
    run_cmd("cargo", &["generate-lockfile"])?;
    run_cmd(
        "git",
        &[
            "add",
            "Cargo.toml",
            "Cargo.lock",
            "installer.iss",
            "CHANGELOG.md",
            "pad.xml",
        ],
    )?;

    let status = Command::new("git")
        .args(["diff", "--cached", "--quiet"])
        .status()
        .map_err(|e| format!("Failed to check staged git diff: {e}"))?;

    if !status.success() {
        run_cmd("git", &["commit", "-m", &format!("Release {tag}")])?;
    }
    Ok(())
}

pub fn tag_and_push(tag: &str) -> Result<(), String> {
    run_cmd("git", &["tag", "-a", tag, "-m", &format!("Release {tag}")])?;
    run_cmd("git", &["push", "origin", "HEAD", "--tags"])
}
