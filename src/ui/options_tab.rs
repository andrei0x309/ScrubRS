use super::ScrubApp;
use crate::config::{Algorithm, AppConfig, save_config};
use crate::constants::{CURRENT_VERSION, PROJECTS_URL, REPO_URL};
use crate::registry::set_context_menu;
use crate::updater::UpdateStatus;
use eframe::egui;

pub fn render(app: &mut ScrubApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    egui::ScrollArea::vertical().show(ui, |ui| {
    ui.add_space(6.0);
    ui.strong("Default Scrubbing Algorithm");
    ui.add_space(6.0);

    ui.radio_value(&mut app.algorithm, Algorithm::Zero1Pass, "1-Pass (Zeros) - Fastest");
    ui.radio_value(&mut app.algorithm, Algorithm::RandomZero2Pass, "2-Pass (Random + Zeros) - Balanced");
    ui.radio_value(&mut app.algorithm, Algorithm::DoD3Pass, "3-Pass (DoD 5220.22-M) - Legacy standard");

    #[cfg(debug_assertions)]
    ui.radio_value(
        &mut app.algorithm,
        Algorithm::DummyTest,
        "Dummy Test (5s per file - Debug Only, does not delete)",
    );

    ui.add_space(10.0);
    ui.strong("SSD Support & Optimization");
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.checkbox(
            &mut app.auto_ssd_optimize,
            "Auto-detect SSDs & optimize erase (1-Pass + TRIM)",
        );
        ui.colored_label(
            egui::Color32::LIGHT_GREEN,
            "✔ Supported (Windows IOCTL)",
        );
    });
    ui.weak(
        "Automatically detects SSD/NVMe drives and switches multi-pass overwrites to 1-Pass (Zeros) + NTFS TRIM to prevent unnecessary flash wear.",
    );

    ui.add_space(10.0);
    ui.strong("Safety");
    ui.add_space(4.0);
    ui.checkbox(
        &mut app.confirm_before_scrub,
        "Ask for confirmation before scrubbing",
    );

    ui.add_space(8.0);
    if ui.button("Save Preferences").clicked() {
        let cfg = AppConfig {
            algorithm: app.algorithm,
            confirm_before_scrub: app.confirm_before_scrub,
            auto_ssd_optimize: app.auto_ssd_optimize,
        };
        match save_config(cfg) {
            Ok(_) => app.options_feedback = "Preferences saved.".to_owned(),
            Err(e) => app.options_feedback = format!("Failed to save: {e}"),
        }
    }

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(6.0);

    ui.strong("Windows Explorer Context Menu");
    ui.label("Adds 'Scrub with ScrubRS' when right-clicking files or folders.");
    ui.add_space(6.0);

    if !app.context_menu_enabled {
        if ui.button("Enable Context Menu").clicked() {
            match set_context_menu(true) {
                Ok(_) => {
                    app.context_menu_enabled = true;
                    app.options_feedback = "Context menu enabled!".to_owned();
                }
                Err(e) => app.options_feedback = format!("Registry error: {e}"),
            }
        }
    } else if ui.button("Remove Context Menu").clicked() {
        match set_context_menu(false) {
            Ok(_) => {
                app.context_menu_enabled = false;
                app.options_feedback = "Context menu removed.".to_owned();
            }
            Err(e) => app.options_feedback = format!("Registry error: {e}"),
        }
    }

    if !app.options_feedback.is_empty() {
        ui.add_space(10.0);
        ui.colored_label(egui::Color32::LIGHT_GREEN, &app.options_feedback);
    }

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(6.0);

    ui.strong("Updates & About");
    ui.horizontal(|ui| {
        ui.label(format!("Current version: v{CURRENT_VERSION}"));
        ui.hyperlink_to("GitHub Repository", REPO_URL);
    });
    ui.add_space(6.0);

    let update_snapshot = app
        .update_status
        .lock()
        .map(|s| s.clone())
        .unwrap_or(UpdateStatus::Idle);
    let is_checking = matches!(update_snapshot, UpdateStatus::Checking);

    ui.horizontal(|ui| {
        if ui
            .add_enabled(!is_checking, egui::Button::new("Check for Updates"))
            .clicked()
        {
            app.start_update_check(ctx.clone());
        }

        match &update_snapshot {
            UpdateStatus::Idle => {}
            UpdateStatus::Checking => {
                ui.weak("Checking GitHub for updates...");
            }
            UpdateStatus::UpToDate(info) => {
                ui.colored_label(
                    egui::Color32::LIGHT_GREEN,
                    format!("Up to date (v{}).", info.current_version),
                );
            }
            UpdateStatus::Available(info) => {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    format!("New version available: v{}", info.latest_version),
                );
                if ui.button("Open Release").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(info.release_url.clone()));
                }
            }
            UpdateStatus::Error(err) => {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Check failed: {err}"));
            }
        }
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("More projects by andrei0x309:");
        ui.hyperlink_to("flashsoft.eu/projects", PROJECTS_URL);
    });

    });
}
