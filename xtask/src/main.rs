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

    // 3. Bundle portable ZIP archive
    let portable_zip = format!("target/installer/ScrubRS-{tag}-windows-x64-portable.zip");
    create_portable_zip(&portable_zip)?;

    if dry_run {
        println!(
            "\n[Dry Run] Build, installer, and portable zip succeeded for {tag}:\n  - {}\n  - {}\nSkipping GitHub upload.",
            setup_exe.display(),
            portable_zip
        );
        return Ok(());
    }

    // 4. Create GitHub Release and attach both installer and portable zip
    println!("==> Creating GitHub release {tag} via gh...");
    run_cmd(
        "gh",
        &[
            "release",
            "create",
            &tag,
            "target/installer/ScrubRS-Setup.exe",
            &portable_zip,
            "--title",
            &format!("ScrubRS {tag}"),
            "--generate-notes",
        ],
    )?;

    println!("\nDone! Published release {tag}.");
    Ok(())
}

fn create_portable_zip(dest_zip: &str) -> Result<(), String> {
    println!("==> Packaging portable archive: {dest_zip}");
    let dest_path = Path::new(dest_zip);
    if dest_path.exists() {
        fs::remove_file(dest_path)
            .map_err(|e| format!("Failed to remove existing portable zip: {e}"))?;
    }

    // Include ScrubRS.exe plus README.md and LICENSE if present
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
    // Prefer Inno Setup 7, then fall back to Inno Setup 6, then PATH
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