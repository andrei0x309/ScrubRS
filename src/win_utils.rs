use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
};

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static IS_HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn is_window_hidden() -> bool {
    IS_HIDDEN.load(Ordering::SeqCst)
}

pub fn hide_main_window() {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        IS_HIDDEN.store(true, Ordering::SeqCst);
        unsafe {
            ShowWindow(raw as HWND, SW_HIDE);
        }
    }
}

pub fn show_main_window() {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        IS_HIDDEN.store(false, Ordering::SeqCst);
        let hwnd = raw as HWND;
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn capture_window_handle() {
    if MAIN_HWND.load(Ordering::SeqCst) != 0 {
        return;
    }
    let title: Vec<u16> = "ScrubRS\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if !hwnd.is_null() {
        MAIN_HWND.store(hwnd as isize, Ordering::SeqCst);
    }
}

pub fn load_window_icon() -> Option<egui::IconData> {
    let icon_bytes = include_bytes!("../assets/icon.ico");
    let image = image::load_from_memory(icon_bytes).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}
