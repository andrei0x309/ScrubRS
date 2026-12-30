use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const DRIVE_FIXED: u32 = 3;

fn current_user_sid() -> Option<String> {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) == 0 {
            return None;
        }

        let mut needed: u32 = 0;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &raw mut needed);
        if needed == 0 {
            CloseHandle(token);
            return None;
        }

        let mut buf = vec![0u8; needed as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast::<c_void>(),
            needed,
            &raw mut needed,
        );
        CloseHandle(token);

        if ok == 0 {
            return None;
        }

        let token_user = &*(buf.as_ptr().cast::<TOKEN_USER>());
        let mut wide_sid: *mut u16 = null_mut();
        if ConvertSidToStringSidW(token_user.User.Sid, &raw mut wide_sid) == 0 || wide_sid.is_null()
        {
            return None;
        }

        let mut len = 0usize;
        while *wide_sid.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(wide_sid, len);
        let sid_str = String::from_utf16_lossy(slice);
        LocalFree(wide_sid as HLOCAL);

        Some(sid_str)
    }
}

/// Collects all files and folders inside the current user's Recycle Bin across all fixed drives.
pub fn collect_recycle_bin_items() -> Vec<PathBuf> {
    let Some(sid) = current_user_sid() else {
        return Vec::new();
    };

    let mask = unsafe { GetLogicalDrives() };
    let mut items = Vec::new();

    for i in 0..26u8 {
        if (mask & (1 << i)) == 0 {
            continue;
        }

        let letter = (b'A' + i) as char;
        let root = format!(r"{letter}:\");
        let wide_root: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();

        let drive_type = unsafe { GetDriveTypeW(wide_root.as_ptr()) };
        if drive_type != DRIVE_FIXED {
            continue;
        }

        let user_bin = PathBuf::from(format!(r"{letter}:\$Recycle.Bin\{sid}"));
        if let Ok(entries) = fs::read_dir(&user_bin) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name();
                let name_str = name.to_string_lossy();

                // Skip desktop.ini so Windows keeps Recycle Bin folder metadata intact
                if name_str.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }

                if path.is_file() || path.is_dir() {
                    items.push(path);
                }
            }
        }
    }

    items
}

const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
const SHCNF_IDLIST: u32 = 0x0000;

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHChangeNotify(wEventId: i32, uFlags: u32, dwItem1: *const c_void, dwItem2: *const c_void);
}

/// Refreshes the Windows Desktop Recycle Bin icon immediately after items in `$Recycle.Bin` are removed.
pub fn refresh_recycle_bin_icon() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, null_mut(), null_mut());
    }
}