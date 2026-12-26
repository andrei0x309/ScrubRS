mod git;
mod package;
mod pad;
mod pad_template;
mod version;

use std::env;
use std::process::ExitCode;
use version::BumpKind;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("release") => run_release_cli(&args[1..]),
        Some("pad") => run_pad_cli(),
        _ => {
            print_usage();
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  cargo release [--bump <patch|minor|major>] [--dry-run]");
    eprintln!("  cargo pad [--email <email>] [--out <path>]");
}

fn run_pad_cli() -> ExitCode {
    if let Err(err) = pad::generate_pad_xml() {
        eprintln!("\nError: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run_release_cli(args: &[String]) -> ExitCode {
    let mut dry_run = false;
    let mut bump: Option<BumpKind> = None;
    let mut idx = 0;

    while idx < args.len() {
        match args[idx].as_str() {
            "--dry-run" => dry_run = true,
            "--bump" => {
                let Some(val) = args.get(idx + 1) else {
                    eprintln!("Error: --bump requires one of: patch, minor, major");
                    return ExitCode::FAILURE;
                };
                bump = match val.as_str() {
                    "patch" => Some(BumpKind::Patch),
                    "minor" => Some(BumpKind::Minor),
                    "major" => Some(BumpKind::Major),
                    other => {
                        eprintln!(
                            "Error: invalid bump level '{other}'. Use patch, minor, or major."
                        );
                        return ExitCode::FAILURE;
                    }
                };
                idx += 1;
            }
            "--help" | "-h" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("Error: unknown option '{other}'");
                print_usage();
                return ExitCode::FAILURE;
            }
        }
        idx += 1;
    }

    if let Err(err) = run_release(dry_run, bump) {
        eprintln!("\nError: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run_release(dry_run: bool, bump: Option<BumpKind>) -> Result<(), String> {
    if !dry_run {
        git::ensure_clean_tree()?;
    }

    let version = version::prepare_version(bump)?;
    let tag = format!("v{version}");
    version::sync_installer_version(&version)?;

    if dry_run {
        package::build_local_artifacts(&tag)?;
        pad::generate_pad_xml()?;
        return Ok(());
    }

    println!("==> Preparing GitHub Actions release for {tag}");
    if git::tag_exists(&tag)? {
        return Err(format!(
            "Git tag '{tag}' already exists. Run with '--bump patch' (or minor/major) to increment."
        ));
    }

    if bump.is_some() {
        package::run_cmd("git-cliff", &["-o", "CHANGELOG.md", "--tag", &tag])?;
        pad::generate_pad_xml()?;
        git::commit_version_bump(&tag)?;
    }

    git::tag_and_push(&tag)?;
    println!(
        "\nDone! Pushed tag {tag}. GitHub Actions will build and publish the release shortly."
    );
    Ok(())
}
