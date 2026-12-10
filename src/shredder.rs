use crate::config::Algorithm;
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

#[cfg(windows)]
const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;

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
    cancel: &AtomicBool,
    mut on_progress: F,
) -> io::Result<()>
where
    F: FnMut(f32),
{
    #[cfg(debug_assertions)]
    if algo == Algorithm::DummyTest {
        for step in 1..=50 {
            if cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }
            thread::sleep(Duration::from_millis(1000));
            on_progress(step as f32 / 50.0);
        }
        return Ok(());
    }

    let metadata = fs::metadata(path)?;
    clear_readonly(path)?;
    let len = metadata.len();
    let total_passes = algo.pass_count() as f32;

    let patterns = match algo {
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
    let mut buffer = vec![0u8; 262_144]; // 256 KB buffer for optimal write-through throughput

    for (pass_idx, pattern) in patterns.iter().enumerate() {
        file.seek(SeekFrom::Start(0))?;
        let mut written_total: u64 = 0;

        while written_total < len {
            if cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }

            let chunk_size = ((len - written_total) as usize).min(buffer.len());
            let slice = &mut buffer[..chunk_size];

            match pattern {
                PassPattern::Fixed(b) => slice.fill(*b),
                PassPattern::Random => {
                    getrandom::fill(slice).map_err(|e| io::Error::other(e.to_string()))?;
                }
            }

            file.write_all(slice)?;
            written_total += chunk_size as u64;

            if len > 0 {
                // Scale writing from 0% to 90% of the current pass, leaving 10% for sync_all()
                let write_fraction = (written_total as f32 / len as f32) * 0.90;
                on_progress((pass_idx as f32 + write_fraction) / total_passes);
            }
        }

        file.sync_all()?;
        on_progress((pass_idx as f32 + 1.0) / total_passes);
    }

    drop(file);

    let final_path = obfuscate_name(path).unwrap_or_else(|_| path.to_path_buf());
    fs::remove_file(final_path)?;
    on_progress(1.0);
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
