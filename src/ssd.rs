use crate::config::Algorithm;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetLogicalDrives, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
    STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedDrive {
    pub letter: char,
    pub kind: DriveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveKind {
    Ssd,
    Hdd,
    Unknown,
}

impl DriveKind {
    pub fn badge(self) -> &'static str {
        match self {
            DriveKind::Ssd => "[SSD]",
            DriveKind::Hdd => "[HDD]",
            DriveKind::Unknown => "",
        }
    }
}

static DRIVE_CACHE: OnceLock<Mutex<HashMap<char, DriveKind>>> = OnceLock::new();

fn drive_cache() -> &'static Mutex<HashMap<char, DriveKind>> {
    DRIVE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Auto-detects whether `target_path` resides on an SSD, HDD, or unknown/network volume.
/// Results are cached per drive letter for fast batch and UI rendering.
pub fn detect_drive_kind(target_path: &Path) -> DriveKind {
    let Some(drive_letter) = extract_drive_letter(target_path) else {
        return DriveKind::Unknown;
    };

    if let Ok(cache) = drive_cache().lock() {
        if let Some(&kind) = cache.get(&drive_letter) {
            return kind;
        }
    }

    let kind = query_seek_penalty(drive_letter);

    if let Ok(mut cache) = drive_cache().lock() {
        cache.insert(drive_letter, kind);
    }

    kind
}

/// Resolves the effective algorithm for a target path when SSD auto-optimization is enabled.
/// On SSDs, multi-pass overwrites (2-Pass / DoD 3-Pass) cause unnecessary flash wear without
/// improving security due to controller wear-leveling, so this downgrades to 1-Pass (Zeros)
/// followed by `sync_all()` + unlink (which triggers Windows NTFS TRIM).
pub fn resolve_effective_algorithm(
    target_path: &Path,
    configured_algo: Algorithm,
    auto_ssd_optimize: bool,
) -> (Algorithm, DriveKind) {
    let kind = detect_drive_kind(target_path);

    if !auto_ssd_optimize || kind != DriveKind::Ssd {
        return (configured_algo, kind);
    }

    let effective = match configured_algo {
        Algorithm::RandomZero2Pass | Algorithm::DoD3Pass => Algorithm::Zero1Pass,
        other => other,
    };

    (effective, kind)
}

fn extract_drive_letter(path: &Path) -> Option<char> {
    // Try canonicalize first to resolve relative paths or symlinks, fall back to raw path
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);

    // Ignore UNC network paths (\\server\share)
    if stripped.starts_with(r"\\") || stripped.starts_with(r"UNC\") {
        return None;
    }

    let mut chars = stripped.chars();
    let letter = chars.next()?;
    if letter.is_ascii_alphabetic() && chars.next() == Some(':') {
        Some(letter.to_ascii_uppercase())
    } else {
        None
    }
}

pub fn finalize_ntfs_erase(file: &mut File, original_len: u64, is_ssd: bool) -> io::Result<()> {
    const MFT_NON_RESIDENT_THRESHOLD: u64 = 4096;

    // 1. Force resident MFT data (< 4 KB) to become non-resident and zero the cluster
    if original_len > 0 && original_len < MFT_NON_RESIDENT_THRESHOLD {
        file.seek(SeekFrom::Start(0))?;
        let zero_cluster = [0u8; MFT_NON_RESIDENT_THRESHOLD as usize];
        file.write_all(&zero_cluster)?;
        file.sync_all()?;
    }

    // 2. Truncate to 0 bytes before closing so NTFS immediately frees clusters / issues TRIM
    if is_ssd || original_len < MFT_NON_RESIDENT_THRESHOLD {
        file.set_len(0)?;
        file.sync_all()?;
    }

    Ok(())
}

fn query_seek_penalty(drive_letter: char) -> DriveKind {
    let volume_path = format!(r"\\.\{drive_letter}:");
    let wide_path: Vec<u16> = volume_path
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = CreateFileW(
            wide_path.as_ptr(),
            0, // Query-only access; does not require administrator privileges
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );

        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return DriveKind::Unknown;
        }

        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };

        let mut descriptor: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut bytes_returned: u32 = 0;

        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const query).cast::<c_void>(),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            (&raw mut descriptor).cast::<c_void>(),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            &raw mut bytes_returned,
            null_mut(),
        );

        CloseHandle(handle);

        if ok != 0 {
            if descriptor.IncursSeekPenalty == 0 {
                DriveKind::Ssd
            } else {
                DriveKind::Hdd
            }
        } else {
            DriveKind::Unknown
        }
    }
}

pub fn detect_all_drives() -> Vec<DetectedDrive> {
    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();

    for i in 0..26u8 {
        if (mask & (1 << i)) != 0 {
            let letter = (b'A' + i) as char;
            let root = PathBuf::from(format!(r"{letter}:\"));
            let kind = detect_drive_kind(&root);
            drives.push(DetectedDrive { letter, kind });
        }
    }

    drives
}
