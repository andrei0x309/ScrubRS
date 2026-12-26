mod options_tab;
mod shredder_tab;
mod worker;

use crate::config::{Algorithm, AppConfig, load_config};
use crate::constants::CURRENT_VERSION;
use crate::registry::is_context_menu_installed;
use crate::ssd::{DetectedDrive, detect_all_drives};
use crate::updater::{UpdateStatus, check_for_updates};
use crate::win_utils::capture_window_handle;
use eframe::egui;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tray_icon::TrayIcon;

#[derive(PartialEq, Eq)]
pub enum ActiveTab {
    Shredder,
    Options,
}

#[derive(Default)]
pub struct ProgressState {
    pub progress: f32,
    pub status: String,
    pub done: bool,
}

#[derive(Debug, Clone)]
pub struct QueuedItem {
    pub path: PathBuf,
    pub size_bytes: Option<u64>,
    pub file_count: Option<usize>,
}

pub struct ScrubApp {
    pub tab: ActiveTab,
    pub targets: Arc<Mutex<VecDeque<QueuedItem>>>,
    pub incoming_ipc: Arc<Mutex<Vec<PathBuf>>>,
    pub algorithm: Algorithm,
    pub confirm_before_scrub: bool,
    pub auto_ssd_optimize: bool,
    pub show_confirm_modal: bool,
    pub context_menu_enabled: bool,
    pub options_feedback: String,
    pub is_shredding: Arc<AtomicBool>,
    pub show_cancel_modal: bool,
    pub pause_requested: Arc<AtomicBool>,
    pub cancel_requested: Arc<AtomicBool>,
    pub exit_requested: Arc<AtomicBool>,
    pub state: Arc<Mutex<ProgressState>>,
    pub update_status: Arc<Mutex<UpdateStatus>>,
    pub detected_drives: Arc<Mutex<Option<Vec<DetectedDrive>>>>,
    pub show_requested: Arc<AtomicBool>,
    pub _tray: Option<TrayIcon>,
    pub tray_initialized: bool,
    pub last_taskbar_sync: (crate::win_utils::TaskbarProgressState, u32),
}

impl ScrubApp {
    pub fn new(
        initial_targets: Vec<PathBuf>,
        incoming_ipc: Arc<Mutex<Vec<PathBuf>>>,
        is_shredding: Arc<AtomicBool>,
        cancel_requested: Arc<AtomicBool>,
        exit_requested: Arc<AtomicBool>,
        ctx: egui::Context,
    ) -> Self {
        let saved_cfg: AppConfig = load_config();

        let initial_items: VecDeque<QueuedItem> = initial_targets
            .iter()
            .cloned()
            .map(|path| QueuedItem {
                path,
                size_bytes: None,
                file_count: None,
            })
            .collect();

        let status = if initial_targets.is_empty() {
            "Drag & drop files/folders here or use the buttons above.".to_owned()
        } else {
            format!("Loaded {} item(s) ready to scrub.", initial_targets.len())
        };

        let app = Self {
            tab: ActiveTab::Shredder,
            targets: Arc::new(Mutex::new(initial_items)),
            incoming_ipc,
            algorithm: saved_cfg.algorithm,
            confirm_before_scrub: saved_cfg.confirm_before_scrub,
            auto_ssd_optimize: saved_cfg.auto_ssd_optimize,
            show_confirm_modal: false,
            show_cancel_modal: false,
            pause_requested: Arc::new(AtomicBool::new(false)),
            context_menu_enabled: is_context_menu_installed(),
            options_feedback: String::new(),
            is_shredding,
            cancel_requested,
            exit_requested,
            state: Arc::new(Mutex::new(ProgressState {
                progress: 0.0,
                status,
                done: false,
            })),
            update_status: Arc::new(Mutex::new(UpdateStatus::Idle)),
            detected_drives: Arc::new(Mutex::new(None)),
            show_requested: Arc::new(AtomicBool::new(false)),
            _tray: None,
            tray_initialized: false,
            last_taskbar_sync: (crate::win_utils::TaskbarProgressState::NoProgress, 0),
        };
        app.start_update_check(ctx.clone());
        app.start_drive_scan(ctx);
        app
    }

    pub fn start_update_check(&self, ctx: egui::Context) {
        {
            let Ok(mut status) = self.update_status.lock() else {
                return;
            };
            if matches!(*status, UpdateStatus::Checking) {
                return;
            }
            *status = UpdateStatus::Checking;
        }

        let update_status = Arc::clone(&self.update_status);
        std::thread::spawn(move || {
            let next = match check_for_updates() {
                Ok(info) if info.update_available => UpdateStatus::Available(info),
                Ok(info) => UpdateStatus::UpToDate(info),
                Err(err) => UpdateStatus::Error(err),
            };
            if let Ok(mut guard) = update_status.lock() {
                *guard = next;
            }
            ctx.request_repaint();
        });
    }

    pub fn start_drive_scan(&self, ctx: egui::Context) {
        let drives_arc = Arc::clone(&self.detected_drives);
        std::thread::spawn(move || {
            let drives = detect_all_drives();
            if let Ok(mut guard) = drives_arc.lock() {
                *guard = Some(drives);
            }
            ctx.request_repaint();
        });
    }

    pub fn enqueue_target(&self, path: PathBuf, ctx: &egui::Context) {
        if let Ok(mut queue) = self.targets.lock() {
            if queue.iter().any(|item| item.path == path) {
                return;
            }
            queue.push_back(QueuedItem {
                path: path.clone(),
                size_bytes: None,
                file_count: None,
            });
        }

        let targets_arc = Arc::clone(&self.targets);
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let (bytes, files) = measure_path_size(&path);
            if let Ok(mut queue) = targets_arc.lock() {
                if let Some(entry) = queue.iter_mut().find(|i| i.path == path) {
                    entry.size_bytes = Some(bytes);
                    entry.file_count = Some(files);
                }
            }
            ctx_clone.request_repaint();
        });
    }
}

impl eframe::App for ScrubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !crate::win_utils::is_window_hidden() {
            capture_window_handle();
        }

        if !self.tray_initialized {
            self.tray_initialized = true;
            let ctx_tray = ctx.clone();
            let show_flag = Arc::clone(&self.show_requested);
            let busy_flag = Arc::clone(&self.is_shredding);
            let cancel_flag = Arc::clone(&self.cancel_requested);
            let exit_flag = Arc::clone(&self.exit_requested);

            self._tray = crate::tray::setup_tray(move |action| match action {
                crate::tray::TrayAction::Show => {
                    show_flag.store(true, Ordering::SeqCst);
                    crate::win_utils::show_main_window();
                    ctx_tray.request_repaint();
                }
                crate::tray::TrayAction::Exit => {
                    let should_exit = if busy_flag.load(Ordering::SeqCst) {
                        crate::win_utils::show_main_window();
                        rfd::MessageDialog::new()
                            .set_level(rfd::MessageLevel::Warning)
                            .set_title("ScrubRS - Active Process")
                            .set_description("Files are being shredded. Stop and exit?")
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show()
                            == rfd::MessageDialogResult::Yes
                    } else {
                        true
                    };

                    if should_exit {
                        cancel_flag.store(true, Ordering::SeqCst);
                        exit_flag.store(true, Ordering::SeqCst);
                        std::process::exit(0);
                    }
                }
            });
        }

        if self.exit_requested.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                crate::win_utils::hide_main_window();
            }
            crate::win_utils::set_window_hidden(true);
        }

        let busy = self.is_shredding.load(Ordering::SeqCst);

        let (tb_state, progress_val) = if busy {
            let p = self.state.lock().map(|s| s.progress).unwrap_or(0.0);
            let st = if self.pause_requested.load(Ordering::SeqCst) {
                crate::win_utils::TaskbarProgressState::Paused
            } else {
                crate::win_utils::TaskbarProgressState::Normal
            };
            (st, p)
        } else {
            (crate::win_utils::TaskbarProgressState::NoProgress, 0.0)
        };

        let pct = (progress_val.clamp(0.0, 1.0) * 100.0).round() as u32;
        if self.last_taskbar_sync != (tb_state, pct) {
            self.last_taskbar_sync = (tb_state, pct);
            crate::win_utils::set_taskbar_progress(tb_state, progress_val);
            if let Some(tray) = &self._tray {
                let tip = match tb_state {
                    crate::win_utils::TaskbarProgressState::Normal => {
                        format!("ScrubRS — Scrubbing {pct}%")
                    }
                    crate::win_utils::TaskbarProgressState::Paused => {
                        format!("ScrubRS — Paused ({pct}%)")
                    }
                    crate::win_utils::TaskbarProgressState::NoProgress => "ScrubRS".to_owned(),
                };
                let _ = tray.set_tooltip(Some(&tip));
            }
        }

        if let Ok(mut incoming) = self.incoming_ipc.lock() {
            if !incoming.is_empty() {
                for path in incoming.drain(..) {
                    self.enqueue_target(path, ctx);
                }
                if !busy {
                    self.tab = ActiveTab::Shredder;
                }
            }
        }

        if self.show_requested.swap(false, Ordering::SeqCst) {
            crate::win_utils::show_main_window();
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.request_repaint();
        }

        if crate::win_utils::is_window_hidden() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            return;
        }

        if self.tab == ActiveTab::Shredder && !self.show_confirm_modal {
            ctx.input(|i| {
                for dropped in &i.raw.dropped_files {
                    if let Some(path) = &dropped.path {
                        if path.is_file() || path.is_dir() {
                            self.enqueue_target(path.clone(), ctx);
                        }
                    }
                }
            });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("ScrubRS");
                ui.weak(format!("v{CURRENT_VERSION}"));

                let available_update = self.update_status.lock().ok().and_then(|s| match &*s {
                    UpdateStatus::Available(info) => Some(info.clone()),
                    _ => None,
                });
                if let Some(info) = available_update {
                    if ui
                        .small_button(format!("Update v{} available", info.latest_version))
                        .on_hover_text("Open GitHub releases page")
                        .clicked()
                    {
                        ctx.open_url(egui::OpenUrl::new_tab(info.release_url));
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(!busy && !self.show_confirm_modal, |ui| {
                        if ui
                            .selectable_label(self.tab == ActiveTab::Options, "Options")
                            .clicked()
                        {
                            self.tab = ActiveTab::Options;
                            self.options_feedback.clear();
                        }
                        if ui
                            .selectable_label(self.tab == ActiveTab::Shredder, "Shredder")
                            .clicked()
                        {
                            self.tab = ActiveTab::Shredder;
                        }
                    });
                });
            });

            ui.separator();

            match self.tab {
                ActiveTab::Shredder => shredder_tab::render(self, ui, ctx, busy),
                ActiveTab::Options => options_tab::render(self, ui, ctx),
            }
        });
    }
}

fn measure_path_size(path: &std::path::Path) -> (u64, usize) {
    if path.is_file() {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        return (len, 1);
    }

    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    let mut stack = vec![path.to_path_buf()];

    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(meta) = entry.metadata() {
                    total_bytes = total_bytes.saturating_add(meta.len());
                    total_files += 1;
                }
            }
        }
    }

    (total_bytes, total_files)
}
