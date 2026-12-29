use eframe::egui;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, SW_HIDE,
    SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
};
use windows_sys::core::{GUID, HRESULT};

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static IS_HIDDEN: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarProgressState {
    NoProgress = 0x0,
    Normal = 0x2,
    Paused = 0x8,
}

#[repr(C)]
struct ITaskbarList3Vtbl {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    hr_init: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    add_tab: usize,
    delete_tab: usize,
    activate_tab: usize,
    set_active_alt: usize,
    mark_fullscreen_window: usize,
    set_progress_value: unsafe extern "system" fn(*mut c_void, HWND, u64, u64) -> HRESULT,
    set_progress_state: unsafe extern "system" fn(*mut c_void, HWND, i32) -> HRESULT,
}

#[repr(C)]
struct ITaskbarList3 {
    vtbl: *const ITaskbarList3Vtbl,
}

const CLSID_TASKBAR_LIST: GUID = GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);
const IID_ITASKBAR_LIST3: GUID = GUID::from_u128(0xea1afb91_9e28_4b86_90e9_9e9f8a5eefaf);

pub fn is_window_hidden() -> bool {
    IS_HIDDEN.load(Ordering::SeqCst)
}

pub fn set_window_hidden(hidden: bool) {
    IS_HIDDEN.store(hidden, Ordering::SeqCst);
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
        let attached = fg_thread != 0
            && fg_thread != cur_thread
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

pub fn hide_main_window() {
    IS_HIDDEN.store(true, Ordering::SeqCst);
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            ShowWindow(raw as HWND, SW_HIDE);
        }
    }
}

pub fn set_taskbar_progress(state: TaskbarProgressState, fraction: f32) {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = raw as HWND;

    unsafe {
        let _ = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut obj: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_TASKBAR_LIST,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ITASKBAR_LIST3,
            &mut obj,
        );

        if hr >= 0 && !obj.is_null() {
            let tb = obj as *mut ITaskbarList3;
            let vtbl = &*(*tb).vtbl;
            if (vtbl.hr_init)(obj) >= 0 {
                (vtbl.set_progress_state)(obj, hwnd, state as i32);
                if state != TaskbarProgressState::NoProgress {
                    let completed = (fraction.clamp(0.0, 1.0) * 1000.0).round() as u64;
                    (vtbl.set_progress_value)(obj, hwnd, completed, 1000);
                }
            }
            (vtbl.release)(obj);
        }
    }
}
