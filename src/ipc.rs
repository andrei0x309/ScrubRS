use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};


use crate::constants::IPC_ADDR;

pub fn try_forward_to_existing(paths: &[PathBuf]) -> bool {
    let Ok(mut stream) = TcpStream::connect(IPC_ADDR) else {
        return false;
    };
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
    }
    for p in paths {
        let _ = writeln!(stream, "{}", p.display());
    }
    let _ = writeln!(stream, "SHOW");
    let _ = stream.flush();
    true
}

pub fn start_ipc_server<F, E>(
    listener: TcpListener,
    incoming_targets: Arc<Mutex<Vec<PathBuf>>>,
    on_wake: F,
    on_exit: E,
) where
    F: Fn() + Send + 'static,
    E: Fn() + Send + 'static,
{
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let reader = BufReader::new(stream);
            let mut added = false;

            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if trimmed == "EXIT" {
                    on_exit();
                    return;
                } else if trimmed == "SHOW" {
                    on_wake();
                } else if !trimmed.is_empty() {
                    let path = PathBuf::from(trimmed);
                    if path.is_file() || path.is_dir() {
                        if let Ok(mut list) = incoming_targets.lock() {
                            if !list.contains(&path) {
                                list.push(path);
                                added = true;
                            }
                        }
                    }
                }
            }

            if added {
                on_wake();
            }
        }
    });
}