use std::fs;
use std::path::Path;
use std::process::Command;

pub fn build_local_artifacts(tag: &str) -> Result<(), String> {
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

    let msi_path = format!("target/installer/ScrubRS-{tag}-x86_64.msi");
    let version = tag.trim_start_matches('v');
    build_msi(&msi_path, version)?;

    let portable_zip = format!("target/installer/ScrubRS-{tag}-windows-x64-portable.zip");
    create_portable_zip(&portable_zip)?;

    println!(
        "\n[Dry Run] Local build & packaging succeeded for {tag}:\n  - {}\n  - {}\n  - {}",
        setup_exe.display(),
        msi_path,
        portable_zip
    );
    Ok(())
}

fn build_msi(dest_msi: &str, version: &str) -> Result<(), String> {
    println!("==> Packaging MSI installer: {dest_msi}");
    let dest_path = Path::new(dest_msi);
    if dest_path.exists() {
        fs::remove_file(dest_path).map_err(|e| format!("Failed to remove existing MSI: {e}"))?;
    }

    run_cmd(
        "wix",
        &[
            "build",
            "-acceptEula",
            "wix7",
            "wix/main.wxs",
            "-arch",
            "x64",
            "-ext",
            "WixToolset.UI.wixext",
            "-d",
            &format!("Version={version}"),
            "-d",
            "CargoTargetBinDir=target\\release",
            "-o",
            dest_msi,
        ],
    )?;

    if !dest_path.exists() {
        return Err(format!("MSI installer was not created at {dest_msi}"));
    }
    Ok(())
}

pub fn run_cmd(program: &str, args: &[&str]) -> Result<(), String> {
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
