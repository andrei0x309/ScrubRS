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

    println!("==> Preparing release {tag}");

    // 1. Build release executable
    run_cmd("cargo", &["build", "--release", "--package", "ScrubRS"])?;

    // 2. Compile Inno Setup installer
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

    if dry_run {
        println!("\n[Dry Run] Build & installer succeeded for {tag}. Skipping GitHub upload.");
        return Ok(());
    }

    // 3. Create GitHub Release and attach both installer and portable exe
    println!("==> Creating GitHub release {tag} via gh...");
    run_cmd(
        "gh",
        &[
            "release",
            "create",
            &tag,
            "target/installer/ScrubRS-Setup.exe",
            "target/release/ScrubRS.exe",
            "--title",
            &format!("ScrubRS {tag}"),
            "--generate-notes",
        ],
    )?;

    println!("\nDone! Published release {tag}.");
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
    // Check PATH first
    if Command::new("iscc").arg("/?").output().is_ok() {
        return Ok("iscc".to_owned());
    }

    // Fallback to standard Inno Setup 6 install paths
    let candidates = [
        r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        r"C:\Program Files\Inno Setup 6\ISCC.exe",
    ];
    for path in candidates {
        if Path::new(path).exists() {
            return Ok(path.to_owned());
        }
    }

    Err("Inno Setup compiler (ISCC.exe) not found in PATH or Program Files.".to_owned())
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
                    return val.trim().strip_prefix('"')?.split('"').next().map(str::to_owned);
                }
            }
        }
    }
    None
}