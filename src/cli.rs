use crate::config::{Algorithm, load_config};
use crate::constants::CURRENT_VERSION;
use crate::shredder::{clear_readonly, collect_dir_contents, obfuscate_name, shred_file};
use crate::ssd::resolve_effective_algorithm;
use crate::updater::check_for_updates;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

pub fn is_cli_invocation(args: &[String]) -> bool {
    args.iter().any(|a| a.starts_with('-'))
}

pub fn run(args: &[String]) -> ExitCode {
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let cfg = load_config();
    let mut algo = cfg.algorithm;
    let mut auto_ssd = cfg.auto_ssd_optimize;
    let mut skip_confirm = false;
    let mut targets: Vec<PathBuf> = Vec::new();

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("ScrubRS v{CURRENT_VERSION}");
                return ExitCode::SUCCESS;
            }
            "--check-update" => {
                println!("Checking for updates (current: v{CURRENT_VERSION})...");
                return match check_for_updates() {
                    Ok(info) if info.update_available => {
                        println!(
                            "New version available: v{} (current: v{})",
                            info.latest_version, info.current_version
                        );
                        println!("Download: {}", info.release_url);
                        ExitCode::SUCCESS
                    }
                    Ok(info) => {
                        println!("ScrubRS is up to date (v{}).", info.current_version);
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("Failed to check for updates: {e}");
                        ExitCode::FAILURE
                    }
                };
            }
            "--cli" => {}
            "--no-ssd-opt" => auto_ssd = false,
            "--recycle-bin" => {
                let bin_items = crate::recycle_bin::collect_recycle_bin_items();
                if bin_items.is_empty() {
                    println!("Recycle Bin is already empty.");
                    return ExitCode::SUCCESS;
                }
                targets.extend(bin_items);
            }
            "-y" | "--yes" => skip_confirm = true,
            "-a" | "--algo" => {
                let Some(val) = iter.next() else {
                    eprintln!("Error: --algo requires a value (1pass, 2pass, dod3)");
                    return ExitCode::FAILURE;
                };
                algo = match val.to_lowercase().as_str() {
                    "1" | "1pass" | "zero" => Algorithm::Zero1Pass,
                    "2" | "2pass" | "random" => Algorithm::RandomZero2Pass,
                    "3" | "dod" | "dod3" => Algorithm::DoD3Pass,
                    _ => {
                        eprintln!("Unknown algorithm '{val}'. Use: 1pass, 2pass, or dod3");
                        return ExitCode::FAILURE;
                    }
                };
            }
            flag if flag.starts_with('-') => {
                eprintln!("Unknown option: {flag}\nRun 'ScrubRS.exe --help' for usage.");
                return ExitCode::FAILURE;
            }
            path_str => targets.push(PathBuf::from(path_str)),
        }
    }

    if targets.is_empty() {
        eprintln!("Error: No files or folders specified.\nRun 'ScrubRS.exe --help' for usage.");
        return ExitCode::FAILURE;
    }

    if !skip_confirm {
        print!(
            "Permanently scrub {} target(s) using {}? [y/N]: ",
            targets.len(),
            algo.label()
        );
        let _ = io::stdout().flush();

        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err()
            || !matches!(input.trim().to_lowercase().as_str(), "y" | "yes")
        {
            println!("Aborted.");
            return ExitCode::SUCCESS;
        }
    }

    let cancel = AtomicBool::new(false);
    let mut files = Vec::new();
    let mut dirs = Vec::new();

    for target in targets {
        if target.is_dir() {
            collect_dir_contents(&target, &mut files, &mut dirs);
        } else if target.is_file() {
            files.push(target);
        } else {
            eprintln!("Skipping missing path: {}", target.display());
        }
    }

    let mut failed = 0usize;
    let total_files = files.len();

    for (idx, file) in files.iter().enumerate() {
        let name = file.display();
        print!(
            "\x1b[2K\r[{}/{}] Scrubbing {name}... 0%",
            idx + 1,
            total_files
        );

        let _ = io::stdout().flush();
        let never_pause = AtomicBool::new(false);
        let res = shred_file(
            file,
            algo,
            auto_ssd,
            &cancel,
            |p| {
                let pct = (p.fraction * 100.0).round() as u32;
                let metrics = if p.flushing {
                    format!("{pct}% • flushing...")
                } else if p.speed_mbps > 0.1 {
                    format!("{pct}% • {:.1} MB/s", p.speed_mbps)
                } else {
                    format!("{pct}%")
                };

                let (effective_algo, drive_kind) =
                    resolve_effective_algorithm(file, algo, auto_ssd);
                let ssd_note = if drive_kind == crate::ssd::DriveKind::Ssd && effective_algo != algo
                {
                    " [SSD -> 1-Pass]"
                } else {
                    ""
                };
                print!(
                    "\x1b[2K\r[{}/{}] Scrubbing {name}{ssd_note}... {metrics}",
                    idx + 1,
                    total_files
                );

                let _ = io::stdout().flush();
            },
            &never_pause,
        );

        match res {
            Ok(_) => println!(
                "\x1b[2K\r[{}/{}] Scrubbed {name} - OK",
                idx + 1,
                total_files
            ),
            Err(e) => {
                println!("\x1b[2K\r[{}/{}] Failed {name} ({e})", idx + 1, total_files);
                failed += 1;
            }
        }
    }

    dirs.sort_by_key(|b| std::cmp::Reverse(b.components().count()));
    for dir in dirs {
        let _ = clear_readonly(&dir);
        let target_dir = obfuscate_name(&dir).unwrap_or(dir);
        let _ = fs::remove_dir(&target_dir);
    }

    if total_files > failed {
        crate::recycle_bin::refresh_recycle_bin_icon();
    }

    if failed > 0 {
        eprintln!("Completed with {failed} error(s).");
        ExitCode::FAILURE
    } else {
        println!("Done. Scrubbed {} file(s).", files.len());
        ExitCode::SUCCESS
    }
}

fn print_help() {
    println!(
        "\nScrubRS - Secure File & Folder Shredder\n\n\
        USAGE:\n  \
          ScrubRS.exe                       Launch GUI\n  \
          ScrubRS.exe --cli [OPTIONS] <PATHS>...\n\n\
        OPTIONS:\n  \
          --cli                 Run in command-line mode (no GUI)\n  \
          --no-ssd-opt          Disable automatic SSD 1-pass + TRIM optimization\n \
          -a, --algo <ALGO>     Overwrite mode: 1pass, 2pass, dod3 (default: saved config)\n  \
          -y, --yes             Skip confirmation prompt\n  \
          --check-update        Check GitHub for a newer version\n  \
          -V, --version         Print version information\n  \
          -h, --help            Show this help message
           --recycle-bin         Queue all items from the Windows Recycle Bin\n  \
"
    );
}
