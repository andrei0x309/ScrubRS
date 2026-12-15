use crate::config::Algorithm;
use crate::ssd::{DriveKind, finalize_ntfs_erase, resolve_effective_algorithm};
use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(debug_assertions)]
use std::thread;
#[cfg(debug_assertions)]
use std::time::Duration;
use std::time::Instant;

#[cfg(windows)]
const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;

#[derive(Debug, Clone, Copy)]
pub struct ShredProgress {
    pub fraction: f32,
    pub speed_mbps: f64,
    pub flushing: bool,
}

enum PassPattern {
    Fixed(u8),
    Random,
}

pub fn clear_readonly(path: &Path) -> io::Result<()> {
    let metadata = fs::metadata(path)?;
    let mut perms = metadata.permissions();
    if perms.readonly() {
        perms.set_readonly(false);
        fs::set_permissions(path, perms)?;
    }
    Ok(())
}

pub fn collect_dir_contents(dir: &Path, files: &mut Vec<PathBuf>, dirs: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_dir_contents(&path, files, dirs);
            } else if path.is_file() {
                files.push(path);
            }
        }
    }
    dirs.push(dir.to_path_buf());
}

pub fn shred_file<F>(
    path: &Path,
    algo: Algorithm,
    auto_ssd_optimize: bool,
    cancel: &AtomicBool,
    mut on_progress: F,
    pause: &AtomicBool,
) -> io::Result<()>
where
    F: FnMut(ShredProgress),
{
    let (effective_algo, drive_kind) = resolve_effective_algorithm(path, algo, auto_ssd_optimize);

    #[cfg(debug_assertions)]
    if algo == Algorithm::DummyTest {
        for step in 1..=50 {
            while pause.load(Ordering::SeqCst) {
                if cancel.load(Ordering::SeqCst) {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
                }
                thread::sleep(Duration::from_millis(50));
            }
            if cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }
            thread::sleep(Duration::from_millis(1000));
            on_progress(ShredProgress {
                fraction: step as f32 / 50.0,
                speed_mbps: 0.0,
                flushing: false,
            });
        }
        return Ok(());
    }

    let metadata = fs::metadata(path)?;
    clear_readonly(path)?;
    let len = metadata.len();
    let total_passes = effective_algo.pass_count() as f32;

    let patterns = match effective_algo {
        Algorithm::Zero1Pass => vec![PassPattern::Fixed(0x00)],
        Algorithm::RandomZero2Pass => vec![PassPattern::Random, PassPattern::Fixed(0x00)],
        Algorithm::DoD3Pass => vec![
            PassPattern::Fixed(0x00),
            PassPattern::Fixed(0xFF),
            PassPattern::Random,
        ],
        #[cfg(debug_assertions)]
        Algorithm::DummyTest => unreachable!(),
    };

    let mut open_opts = OpenOptions::new();
    open_opts.write(true);
    #[cfg(windows)]
    open_opts.custom_flags(FILE_FLAG_WRITE_THROUGH);

    let mut file = open_opts.open(path)?;
    let mut buffer = vec![0u8; 262_144];
    let start_time = Instant::now();
    let mut cumulative_bytes: u64 = 0;

    for (pass_idx, pattern) in patterns.iter().enumerate() {
        file.seek(SeekFrom::Start(0))?;
        let mut written_in_pass: u64 = 0;

        while written_in_pass < len {
            while pause.load(Ordering::SeqCst) {
                if cancel.load(Ordering::SeqCst) {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
                }
                thread::sleep(Duration::from_millis(50));
            }
            if cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }

            let chunk_size = ((len - written_in_pass) as usize).min(buffer.len());
            let slice = &mut buffer[..chunk_size];

            match pattern {
                PassPattern::Fixed(b) => slice.fill(*b),
                PassPattern::Random => {
                    getrandom::fill(slice).map_err(|e| io::Error::other(e.to_string()))?;
                }
            }

            file.write_all(slice)?;
            written_in_pass += chunk_size as u64;
            cumulative_bytes += chunk_size as u64;

            if len > 0 {
                let elapsed = start_time.elapsed().as_secs_f64();
                let speed_mbps = if elapsed > 0.05 {
                    (cumulative_bytes as f64 / 1_048_576.0) / elapsed
                } else {
                    0.0
                };
                let write_fraction = (written_in_pass as f32 / len as f32) * 0.90;
                on_progress(ShredProgress {
                    fraction: (pass_idx as f32 + write_fraction) / total_passes,
                    speed_mbps,
                    flushing: false,
                });
            }
        }

        // Notify UI right before sync_all() blocks for disk flush
        let elapsed = start_time.elapsed().as_secs_f64().max(0.001);
        let speed_mbps = (cumulative_bytes as f64 / 1_048_576.0) / elapsed;
        on_progress(ShredProgress {
            fraction: (pass_idx as f32 + 0.90) / total_passes,
            speed_mbps,
            flushing: true,
        });

        file.sync_all()?;

        on_progress(ShredProgress {
            fraction: (pass_idx as f32 + 1.0) / total_passes,
            speed_mbps,
            flushing: false,
        });
    }

    finalize_ntfs_erase(&mut file, len, drive_kind == DriveKind::Ssd)?;

    drop(file);

    let final_path = obfuscate_name(path).unwrap_or_else(|_| path.to_path_buf());
    fs::remove_file(final_path)?;
    on_progress(ShredProgress {
        fraction: 1.0,
        speed_mbps: 0.0,
        flushing: false,
    });
    Ok(())
}

pub fn obfuscate_name(path: &Path) -> io::Result<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut rand_bytes = [0u8; 12];
    getrandom::fill(&mut rand_bytes).map_err(|e| io::Error::other(e.to_string()))?;

    let random_name: String = rand_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let new_path = parent.join(format!("{random_name}.tmp"));
    fs::rename(path, &new_path)?;
    Ok(new_path)
}
