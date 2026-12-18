#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod config;
mod constants;
mod ipc;
mod registry;
mod shredder;
mod ssd;
mod tray;
mod ui;
mod updater;
mod win_utils;

use eframe::egui;
use ipc::{start_ipc_server, try_forward_to_existing};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tray::{TrayAction, setup_tray};
use ui::ScrubApp;
use win_utils::{load_window_icon, show_main_window};

use constants::{APP_NAME, WINDOW_SIZE};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    // 1. Handle headless CLI mode immediately without touching the GUI IPC port
    if cli::is_cli_invocation(&args) {
        return cli::run(&args);
    }

    // 2. Collect valid file/folder paths passed via Explorer or drag-and-drop
    let initial_targets: Vec<PathBuf> = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file() || p.is_dir())
        .collect();

    // 3. Either forward targets to an existing GUI instance OR become the single primary instance
    let listener = loop {
        if try_forward_to_existing(&initial_targets) {
            return ExitCode::SUCCESS;
        }
        if let Ok(l) = std::net::TcpListener::bind(crate::constants::IPC_ADDR) {
            break l;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };

    if let Err(e) = run_gui(initial_targets, listener) {
        eprintln!("GUI error: {e}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn run_gui(initial_targets: Vec<PathBuf>, listener: std::net::TcpListener) -> eframe::Result {
    registry::sync_context_menu_if_installed();
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(WINDOW_SIZE);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: false,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            let incoming_ipc = Arc::new(Mutex::new(Vec::new()));
            let is_shredding = Arc::new(AtomicBool::new(false));
            let cancel_requested = Arc::new(AtomicBool::new(false));
            let exit_requested = Arc::new(AtomicBool::new(false));

            let ctx_ipc = cc.egui_ctx.clone();
            let ctx_ipc_exit = cc.egui_ctx.clone();
            let exit_flag_ipc = Arc::clone(&exit_requested);
            let cancel_flag_ipc = Arc::clone(&cancel_requested);

            start_ipc_server(
                listener,
                Arc::clone(&incoming_ipc),
                move || {
                    show_main_window();
                    ctx_ipc.request_repaint();
                },
                move || {
                    cancel_flag_ipc.store(true, Ordering::SeqCst);
                    exit_flag_ipc.store(true, Ordering::SeqCst);
                    show_main_window();
                    ctx_ipc_exit.send_viewport_cmd(egui::ViewportCommand::Close);
                    ctx_ipc_exit.request_repaint();
                },
            );

            let ctx_tray = cc.egui_ctx.clone();
            let busy_flag = Arc::clone(&is_shredding);
            let cancel_flag = Arc::clone(&cancel_requested);
            let exit_flag = Arc::clone(&exit_requested);

            let tray = setup_tray(move |action| match action {
                TrayAction::Show => {
                    show_main_window();
                    ctx_tray.request_repaint();
                }
                TrayAction::Exit => {
                    let should_exit = if busy_flag.load(Ordering::SeqCst) {
                        show_main_window();
                        MessageDialog::new()
                            .set_level(MessageLevel::Warning)
                            .set_title("ScrubRS - Active Process")
                            .set_description("Files are being shredded. Stop and exit?")
                            .set_buttons(MessageButtons::YesNo)
                            .show()
                            == MessageDialogResult::Yes
                    } else {
                        true
                    };

                    if should_exit {
                        cancel_flag.store(true, Ordering::SeqCst);
                        exit_flag.store(true, Ordering::SeqCst);
                        show_main_window();
                        ctx_tray.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx_tray.request_repaint();
                    }
                }
            });

            Ok(Box::new(ScrubApp::new(
                initial_targets,
                incoming_ipc,
                is_shredding,
                cancel_requested,
                exit_requested,
                tray,
                cc.egui_ctx.clone(),
            )))
        }),
    )
}
