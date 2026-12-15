use super::ScrubApp;
use crate::ssd::{DriveKind, detect_drive_kind};
use eframe::egui;
use std::sync::atomic::Ordering;

pub fn render(app: &mut ScrubApp, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
    let item_count: usize = app.targets.lock().map(|q| q.len()).unwrap_or(0);
    let has_items = item_count > 0;
    let modal_open = app.show_confirm_modal || app.show_cancel_modal;

    ui.horizontal(|ui| {
        if ui
            .add_enabled(!busy && !modal_open, egui::Button::new("+ Add Files"))
            .clicked()
        {
            if let Some(picked) = rfd::FileDialog::new().pick_files() {
                for path in picked {
                    app.enqueue_target(path);
                }
            }
        }

        if ui
            .add_enabled(!busy && !modal_open, egui::Button::new("+ Add Folder"))
            .clicked()
        {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                app.enqueue_target(folder);
            }
        }

        if ui
            .add_enabled(
                !busy && has_items && !modal_open,
                egui::Button::new("Clear"),
            )
            .clicked()
        {
            if let Ok(mut q) = app.targets.lock() {
                q.clear();
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak(format!("Mode: {}", app.algorithm.label()));
        });
    });

    ui.separator();

    egui::ScrollArea::vertical()
        .max_height(190.0)
        .show(ui, |ui| {
            if let Ok(queue) = app.targets.lock() {
                if queue.is_empty() {
                    ui.weak("No files or folders queued.");
                } else {
                    for path in queue.iter() {
                        let type_tag = if path.is_dir() { "[DIR]" } else { "[FILE]" };
                        let drive_badge = detect_drive_kind(path).badge();
                        if drive_badge.is_empty() {
                            ui.label(format!("{type_tag} {}", path.display()));
                        } else {
                            ui.label(format!("{type_tag} {drive_badge} {}", path.display()));
                        }
                    }
                }
            }
        });

    ui.separator();

    let (progress, status, done) = app
        .state
        .lock()
        .map(|s| (s.progress, s.status.clone(), s.done))
        .unwrap_or((0.0, String::new(), false));

    if busy || done {
        ui.add(egui::ProgressBar::new(progress).show_percentage());
        ui.add_space(4.0);
    }

    ui.horizontal(|ui| {
        if busy {
            if ui
                .add_enabled(
                    !app.show_cancel_modal,
                    egui::Button::new("Cancel").fill(egui::Color32::from_rgb(160, 40, 40)),
                )
                .clicked()
            {
                app.pause_requested.store(true, Ordering::SeqCst);
                app.show_cancel_modal = true;
            }
        } else {
            let can_shred = has_items && !modal_open;
            if ui
                .add_enabled(can_shred, egui::Button::new("Scrub Now"))
                .clicked()
            {
                if app.confirm_before_scrub {
                    app.show_confirm_modal = true;
                } else {
                    app.start_shredding(ctx.clone());
                }
            }
        }
        ui.label(status);
    });

    egui::TopBottomPanel::bottom("drives_footer")
        .show_separator_line(true)
        .show_inside(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak("Drives:");
                let snapshot = app.detected_drives.lock().ok().and_then(|g| g.clone());

                match snapshot {
                    None => {
                        ui.weak("Scanning...");
                    }
                    Some(ref drives) => {
                        let known_drives: Vec<_> = drives
                            .iter()
                            .filter(|d| d.kind != DriveKind::Unknown)
                            .collect();

                        if known_drives.is_empty() {
                            ui.weak("None detected");
                        } else {
                            for d in known_drives {
                                let (label, color) = match d.kind {
                                    DriveKind::Ssd => (
                                        format!("{}: [SSD]", d.letter),
                                        egui::Color32::from_rgb(110, 210, 140),
                                    ),
                                    DriveKind::Hdd => {
                                        (format!("{}: [HDD]", d.letter), egui::Color32::LIGHT_GRAY)
                                    }
                                    DriveKind::Unknown => unreachable!(),
                                };
                                ui.colored_label(color, label);
                            }
                        }
                    }
                }

                let is_scanning = snapshot.is_none();

                if ui
                    .add_enabled(!is_scanning, egui::Button::new("↻").small())
                    .on_hover_text("Re-scan connected drives")
                    .clicked()
                {
                    if let Ok(mut guard) = app.detected_drives.lock() {
                        *guard = None;
                    }
                    app.start_drive_scan(ctx.clone());
                }
            });
            ui.add_space(2.0);
        });

    if app.show_confirm_modal {
        let ssd_item_count: usize = app
            .targets
            .lock()
            .map(|q| {
                q.iter()
                    .filter(|p| detect_drive_kind(p) == DriveKind::Ssd)
                    .count()
            })
            .unwrap_or(0);

        let will_optimize_ssd = app.auto_ssd_optimize
            && ssd_item_count > 0
            && matches!(
                app.algorithm,
                crate::config::Algorithm::RandomZero2Pass | crate::config::Algorithm::DoD3Pass
            );

        egui::Window::new("Confirm Permanent Deletion")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(format!(
                    "Permanently scrub {item_count} queued item(s) using {}?",
                    app.algorithm.label()
                ));

                if will_optimize_ssd {
                    ui.add_space(4.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(110, 210, 140),
                        format!(
                            "SSD Optimization: {ssd_item_count} item(s) on [SSD] will use 1-Pass (Zeros) + TRIM to prevent NAND wear."
                        ),
                    );
                }

                ui.add_space(4.0);
                ui.colored_label(
                    egui::Color32::LIGHT_RED,
                    "This bypasses the Recycle Bin and cannot be undone.",
                );
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new("Yes, Scrub Permanently")
                                .fill(egui::Color32::from_rgb(160, 40, 40)),
                        )
                        .clicked()
                    {
                        app.show_confirm_modal = false;
                        app.start_shredding(ctx.clone());
                    }

                    if ui.button("Cancel").clicked() {
                        app.show_confirm_modal = false;
                    }
                });
            });
    }

    if app.show_cancel_modal {
        egui::Window::new("Cancel Scrubbing?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label("Are you sure you want to stop scrubbing now?");
                ui.add_space(4.0);
                ui.colored_label(
                    egui::Color32::from_rgb(240, 190, 80),
                    "Any file currently being overwritten will remain on disk in a corrupted state and stay in your queue so you can resume scrubbing later.",
                );
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new("Yes, Stop Now")
                                .fill(egui::Color32::from_rgb(160, 40, 40)),
                        )
                        .clicked()
                    {
                        app.cancel_requested.store(true, Ordering::SeqCst);
                        app.pause_requested.store(false, Ordering::SeqCst);
                        app.show_cancel_modal = false;
                    }

                    if ui.button("Continue Scrubbing").clicked() {
                        app.pause_requested.store(false, Ordering::SeqCst);
                        app.show_cancel_modal = false;
                    }
                });
            });
    }
}
