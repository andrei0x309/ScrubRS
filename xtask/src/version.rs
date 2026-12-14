use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BumpKind {
    Patch,
    Minor,
    Major,
}

pub fn prepare_version(bump: Option<BumpKind>) -> Result<String, String> {
    let cargo_toml =
        fs::read_to_string("Cargo.toml").map_err(|e| format!("Failed to read Cargo.toml: {e}"))?;
    let current = extract_version(&cargo_toml)
        .ok_or_else(|| "Could not find [package] version in Cargo.toml".to_owned())?;

    if let Some(kind) = bump {
        let next = bump_semver(&current, kind)?;
        println!("==> Bumping version: {current} -> {next}");
        update_cargo_version(&cargo_toml, &next)?;
        Ok(next)
    } else {
        Ok(current)
    }
}

pub fn sync_installer_version(version: &str) -> Result<(), String> {
    let iss_path = Path::new("installer.iss");
    let content =
        fs::read_to_string(iss_path).map_err(|e| format!("Failed to read installer.iss: {e}"))?;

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

fn bump_semver(current: &str, kind: BumpKind) -> Result<String, String> {
    let core = current.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next().unwrap_or(core);
    let mut parts = core.split('.');

    let major: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("Invalid major version in '{current}'"))?;
    let minor: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("Invalid minor version in '{current}'"))?;
    let patch: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("Invalid patch version in '{current}'"))?;

    if parts.next().is_some() {
        return Err(format!(
            "Unexpected extra version components in '{current}'"
        ));
    }

    let (new_major, new_minor, new_patch) = match kind {
        BumpKind::Patch => (major, minor, patch + 1),
        BumpKind::Minor => (major, minor + 1, 0),
        BumpKind::Major => (major + 1, 0, 0),
    };

    Ok(format!("{new_major}.{new_minor}.{new_patch}"))
}

fn update_cargo_version(cargo_toml: &str, new_version: &str) -> Result<(), String> {
    let mut in_package = false;
    let mut updated = false;

    let new_lines: Vec<String> = cargo_toml
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                in_package = trimmed == "[package]";
                return line.to_owned();
            }
            if in_package && !updated {
                if let Some(rest) = trimmed.strip_prefix("version") {
                    if rest.trim_start().starts_with('=') {
                        updated = true;
                        return format!("version = \"{new_version}\"");
                    }
                }
            }
            line.to_owned()
        })
        .collect();

    if !updated {
        return Err("Failed to locate [package] version line in Cargo.toml".to_owned());
    }

    let mut out = new_lines.join("\n");
    if cargo_toml.ends_with('\n') {
        out.push('\n');
    }
    fs::write("Cargo.toml", out).map_err(|e| format!("Failed to write Cargo.toml: {e}"))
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
