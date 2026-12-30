use super::ScrubApp;
#[cfg(debug_assertions)]
use crate::config::Algorithm;
use crate::shredder::{clear_readonly, collect_dir_contents, obfuscate_name, shred_file};
use eframe::egui;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

impl ScrubApp {
    pub fn start_shredding(&mut self, ctx: egui::Context) {
        let queue_arc = Arc::clone(&self.targets);
        let algo = self.algorithm;
        let auto_ssd = self.auto_ssd_optimize;
        let is_shredding = Arc::clone(&self.is_shredding);
        let cancel = Arc::clone(&self.cancel_requested);
        let pause = Arc::clone(&self.pause_requested);
        let state = Arc::clone(&self.state);

        cancel.store(false, Ordering::SeqCst);
        pause.store(false, Ordering::SeqCst);
        is_shredding.store(true, Ordering::SeqCst);
        if let Ok(mut s) = state.lock() {
            s.progress = 0.0;
            s.done = false;
            s.status = "Starting scrub...".to_owned();
        }

        thread::spawn(move || {
            let mut completed_files = 0usize;
            let mut all_dirs = Vec::new();

            loop {
                if cancel.load(Ordering::SeqCst) {
                    break;
                }

                let next_item = queue_arc.lock().ok().and_then(|mut q| q.pop_front());
                let Some(queued) = next_item else {
                    break;
                };
                let item = queued.path.clone();

                if item.is_dir() {
                    let mut dir_files = Vec::new();
                    collect_dir_contents(&item, &mut dir_files, &mut all_dirs);
                    if let Ok(mut q) = queue_arc.lock() {
                        for f in dir_files.into_iter().rev() {
                            let len = fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                            q.push_front(super::QueuedItem {
                                path: f,
                                size_bytes: Some(len),
                                file_count: Some(1),
                            });
                        }
                    }
                    continue;
                }

                if !item.is_file() {
                    continue;
                }

                let file_name = item
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let remaining = queue_arc.lock().map(|q| q.len()).unwrap_or(0);
                let total_known = completed_files + 1 + remaining;

                if let Ok(mut s) = state.lock() {
                    s.status = format!(
                        "Scrubbing ({}/{}) [0%]: {file_name}",
                        completed_files + 1,
                        total_known,
                    );
                }
                ctx.request_repaint();

                let res = shred_file(
                    &item,
                    algo,
                    auto_ssd,
                    &cancel,
                    |p| {
                        let rem = queue_arc.lock().map(|q| q.len()).unwrap_or(0);
                        let total = completed_files + 1 + rem;
                        let denom = total.max(1) as f32;
                        let pct = (p.fraction * 100.0).round() as u32;

                        let metrics = if p.flushing {
                            format!("{pct}% • flushing...")
                        } else if p.speed_mbps > 0.1 {
                            format!("{pct}% • {:.1} MB/s", p.speed_mbps)
                        } else {
                            format!("{pct}%")
                        };

                        if let Ok(mut s) = state.lock() {
                            s.progress = (completed_files as f32 + p.fraction) / denom;
                            s.status = format!(
                                "Scrubbing ({}/{}) [{metrics}]: {file_name}",
                                completed_files + 1,
                                total,
                            );
                        }
                        ctx.request_repaint();
                    },
                    &pause,
                );

                match res {
                    Ok(()) => {
                        completed_files += 1;
                    }
                    Err(_) if cancel.load(Ordering::SeqCst) => {
                        if let Ok(mut q) = queue_arc.lock() {
                            q.push_front(queued);
                        }
                        break;
                    }
                    Err(_) => {
                        // Non-cancellation I/O error: skip to next item
                    }
                }
            }

            #[cfg(debug_assertions)]
            let skip_dir_delete = algo == Algorithm::DummyTest;
            #[cfg(not(debug_assertions))]
            let skip_dir_delete = false;

            if !cancel.load(Ordering::SeqCst) && !skip_dir_delete {
                all_dirs.sort_by_key(|b| std::cmp::Reverse(b.components().count()));
                for dir in all_dirs {
                    let _ = clear_readonly(&dir);
                    let target_dir = obfuscate_name(&dir).unwrap_or(dir);
                    let _ = fs::remove_dir(&target_dir);
                }
            }

            if completed_files > 0 {
                crate::recycle_bin::refresh_recycle_bin_icon();
            }

            let was_cancelled = cancel.load(Ordering::SeqCst);
            if let Ok(mut s) = state.lock() {
                if !was_cancelled {
                    s.progress = 1.0;
                }
                s.done = true;
                s.status = if was_cancelled {
                    "Scrubbing cancelled (partially overwritten files kept in queue).".to_owned()
                } else {
                    format!("Finished: processed {completed_files} file(s).")
                };
            }
            pause.store(false, Ordering::SeqCst);
            is_shredding.store(false, Ordering::SeqCst);
            ctx.request_repaint();
        });
    }
}
