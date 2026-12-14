use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::constants::IPC_ADDR;

pub fn try_forward_to_existing(paths: &[PathBuf]) -> bool {
    if let Ok(mut stream) = TcpStream::connect(IPC_ADDR) {
        for p in paths {
            let _ = writeln!(stream, "{}", p.display());
        }
        let _ = writeln!(stream, "SHOW");
        return true;
    }
    false
}

pub fn start_ipc_server<F, E>(incoming_targets: Arc<Mutex<Vec<PathBuf>>>, on_wake: F, on_exit: E)
where
    F: Fn() + Send + 'static,
    E: Fn() + Send + 'static,
{
    let Ok(listener) = TcpListener::bind(IPC_ADDR) else {
        return;
    };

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
