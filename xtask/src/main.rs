use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) != Some("release") {
        eprintln!("Usage: cargo release [--dry-run]");
        return ExitCode::FAILURE;
    }
    let dry_run = args.iter().any(|a| a == "--dry-run");

    if let Err(err) = run_release(dry_run) {
        eprintln!("\nError: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run_release(dry_run: bool) -> Result<(), String> {
    let cargo_toml =
        fs::read_to_string("Cargo.toml").map_err(|e| format!("Failed to read Cargo.toml: {e}"))?;
    let version = extract_version(&cargo_toml)
        .ok_or_else(|| "Could not find [package] version in Cargo.toml".to_owned())?;
    let tag = format!("v{version}");

    // Always keep AppVersion in installer.iss synced with Cargo.toml
    sync_installer_version(&version)?;

    if dry_run {
        println!("==> [Dry Run] Building local release artifacts for {tag}...");
        run_cmd("cargo", &["build", "--release", "--package", "ScrubRS"])?;

        let iscc = find_iscc()?;
        run_cmd(&iscc, &["installer.iss"])?;

        let setup_exe = Path::new("target/installer/ScrubRS-Setup.exe");
        let raw_exe = Path::new("target/release/ScrubRS.exe");

        if !setup_exe.exists() {
            return Err(format!("Installer not found at {}", setup_exe.display()));
        }
        if !raw_exe.exists() {
            return Err(format!("Binary not found at {}", raw_exe.display()));
        }

        let portable_zip = format!("target/installer/ScrubRS-{tag}-windows-x64-portable.zip");
        create_portable_zip(&portable_zip)?;

        println!(
            "\n[Dry Run] Local build & packaging succeeded for {tag}:\n  - {}\n  - {}",
            setup_exe.display(),
            portable_zip
        );
        return Ok(());
    }

    println!("==> Preparing GitHub Actions release for {tag}");

    // Ensure working tree is clean so we don't tag uncommitted code
    ensure_clean_git_tree()?;

    // Verify tag doesn't already exist locally
    if git_tag_exists(&tag)? {
        return Err(format!(
            "Git tag '{tag}' already exists. Bump 'version' in Cargo.toml first."
        ));
    }

    // Create annotated tag and push branch + tag to trigger .github/workflows/release.yml
    run_cmd("git", &["tag", "-a", &tag, "-m", &format!("Release {tag}")])?;
    run_cmd("git", &["push", "origin", "HEAD", "--tags"])?;

    println!("\nDone! Pushed tag {tag}. GitHub Actions will build and publish the release shortly:");
    println!("  https://github.com");
    Ok(())
}

fn sync_installer_version(version: &str) -> Result<(), String> {
    let iss_path = Path::new("installer.iss");
    let content = fs::read_to_string(iss_path)
        .map_err(|e| format!("Failed to read installer.iss: {e}"))?;

    let mut updated = false;
    let new_lines: Vec<String> = content
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("AppVersion=") {
                let target = format!("AppVersion={version}");
                if line.trim() != target {
                    updated = true;
                }
                target
            } else {
                line.to_owned()
            }
        })
        .collect();

    if updated {
        let mut out = new_lines.join("\r\n");
        out.push_str("\r\n");
        fs::write(iss_path, out)
            .map_err(|e| format!("Failed to update AppVersion in installer.iss: {e}"))?;
        println!("==> Synced installer.iss AppVersion={version}");
    }
    Ok(())
}

fn ensure_clean_git_tree() -> Result<(), String> {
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
            "Uncommitted changes detected:\n{}\nCommit your changes (including Cargo.toml & installer.iss) before running 'cargo release'.",
            stdout.trim()
        ));
    }
    Ok(())
}

fn git_tag_exists(tag: &str) -> Result<bool, String> {
    let output = Command::new("git")
        .args(["tag", "--list", tag])
        .output()
        .map_err(|e| format!("Failed to check existing git tags: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.lines().any(|line| line.trim() == tag))
}

fn create_portable_zip(dest_zip: &str) -> Result<(), String> {
    println!("==> Packaging portable archive: {dest_zip}");
    let dest_path = Path::new(dest_zip);
    if dest_path.exists() {
        fs::remove_file(dest_path)
            .map_err(|e| format!("Failed to remove existing portable zip: {e}"))?;
    }

    let mut items = vec!["'target\\release\\ScrubRS.exe'"];
    if Path::new("README.md").exists() {
        items.push("'README.md'");
    }
    if Path::new("LICENSE").exists() {
        items.push("'LICENSE'");
    }

    let ps_cmd = format!(
        "Compress-Archive -Path {} -DestinationPath '{}' -Force",
        items.join(", "),
        dest_zip.replace('/', "\\")
    );

    run_cmd("powershell", &["-NoProfile", "-Command", &ps_cmd])?;

    if !dest_path.exists() {
        return Err(format!("Portable zip was not created at {dest_zip}"));
    }
    Ok(())
}

fn run_cmd(program: &str, args: &[&str]) -> Result<(), String> {
    println!("> {} {}", program, args.join(" "));
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("Failed to execute '{program}': {e}"))?;

    if !status.success() {
        return Err(format!("'{program}' exited with status {status}"));
    }
    Ok(())
}

fn find_iscc() -> Result<String, String> {
    let candidates = [
        r"C:\Program Files\Inno Setup 7\ISCC.exe",
        r"C:\Program Files (x86)\Inno Setup 7\ISCC.exe",
        r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        r"C:\Program Files\Inno Setup 6\ISCC.exe",
    ];
    for path in candidates {
        if Path::new(path).exists() {
            return Ok(path.to_owned());
        }
    }

    if Command::new("iscc").arg("/?").output().is_ok() {
        return Ok("iscc".to_owned());
    }

    Err("Inno Setup compiler (ISCC.exe) not found in Program Files or PATH.".to_owned())
}

fn extract_version(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = trimmed.strip_prefix("version") {
                if let Some(val) = rest.trim_start().strip_prefix('=') {
                    return val
                        .trim()
                        .strip_prefix('"')?
                        .split('"')
                        .next()
                        .map(str::to_owned);
                }
            }
        }
    }
    None
}
