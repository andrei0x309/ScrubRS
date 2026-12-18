use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, SW_HIDE,
    SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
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
    if raw == 0 {
        return;
    }

    IS_HIDDEN.store(false, Ordering::SeqCst);
    let hwnd = raw as HWND;

    unsafe {
        let fg_hwnd = GetForegroundWindow();
        let fg_thread = if !fg_hwnd.is_null() {
            GetWindowThreadProcessId(fg_hwnd, std::ptr::null_mut())
        } else {
            0
        };
        let cur_thread = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != cur_thread
            && AttachThreadInput(cur_thread, fg_thread, 1) != 0;

        ShowWindow(hwnd, SW_SHOW);
        ShowWindow(hwnd, SW_RESTORE);
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);

        if attached {
            AttachThreadInput(cur_thread, fg_thread, 0);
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
