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
    CreateFileW, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
    GetLogicalDrives, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DEVICE_TRIM_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY,
    PropertyStandardQuery, STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTrimProperty, VOLUME_DISK_EXTENTS,
};

// CTL_CODE(IOCTL_VOLUME_BASE ('V' = 0x56), 0, METHOD_BUFFERED, FILE_ANY_ACCESS)
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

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

fn query_handle_storage_kind(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<DriveKind> {
    unsafe {
        // 1. Primary check: StorageDeviceSeekPenaltyProperty
        let seek_query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut seek_desc: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut bytes_returned: u32 = 0;

        let seek_ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const seek_query).cast::<c_void>(),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            (&raw mut seek_desc).cast::<c_void>(),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            &raw mut bytes_returned,
            null_mut(),
        );

        if seek_ok != 0 {
            return Some(if seek_desc.IncursSeekPenalty == 0 {
                DriveKind::Ssd
            } else {
                DriveKind::Hdd
            });
        }

        // 2. Fallback 1: StorageDeviceTrimProperty
        let trim_query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceTrimProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut trim_desc: DEVICE_TRIM_DESCRIPTOR = std::mem::zeroed();
        let mut trim_bytes: u32 = 0;

        let trim_ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const trim_query).cast::<c_void>(),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            (&raw mut trim_desc).cast::<c_void>(),
            std::mem::size_of::<DEVICE_TRIM_DESCRIPTOR>() as u32,
            &raw mut trim_bytes,
            null_mut(),
        );

        if trim_ok != 0 && trim_desc.TrimEnabled != 0 {
            return Some(DriveKind::Ssd);
        }

        None
    }
}

fn query_seek_penalty(drive_letter: char) -> DriveKind {
    let volume_path = format!(r"\\.\{drive_letter}:");
    let wide_volume: Vec<u16> = volume_path
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = CreateFileW(
            wide_volume.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );

        if handle != INVALID_HANDLE_VALUE && !handle.is_null() {
            // Try querying the volume handle directly first
            if let Some(kind) = query_handle_storage_kind(handle) {
                CloseHandle(handle);
                return kind;
            }

            // Fallback: Resolve underlying PhysicalDriveN using a buffer large enough for multi-extent volumes
            let mut ext_buf = vec![0u8; 1024];
            let mut extent_bytes: u32 = 0;
            let ext_ok = DeviceIoControl(
                handle,
                IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                null(),
                0,
                ext_buf.as_mut_ptr().cast::<c_void>(),
                ext_buf.len() as u32,
                &raw mut extent_bytes,
                null_mut(),
            );

            CloseHandle(handle);

            if ext_ok != 0 && extent_bytes >= std::mem::size_of::<VOLUME_DISK_EXTENTS>() as u32 {
                let extents = &*(ext_buf.as_ptr().cast::<VOLUME_DISK_EXTENTS>());
                if extents.NumberOfDiskExtents > 0 {
                    let disk_num = extents.Extents[0].DiskNumber;
                    let phys_path = format!(r"\\.\PhysicalDrive{disk_num}");
                    let wide_phys: Vec<u16> = phys_path
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();

                    let phys_handle = CreateFileW(
                        wide_phys.as_ptr(),
                        FILE_READ_ATTRIBUTES,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        null(),
                        OPEN_EXISTING,
                        0,
                        null_mut(),
                    );

                    if phys_handle != INVALID_HANDLE_VALUE && !phys_handle.is_null() {
                        let phys_kind = query_handle_storage_kind(phys_handle);
                        CloseHandle(phys_handle);
                        if let Some(kind) = phys_kind {
                            return kind;
                        }
                    }
                }
            }
        }

        // Fallback: Removable flash media (USB thumb drives / SD cards)
        let root_path = format!(r"{drive_letter}:\");
        let wide_root: Vec<u16> = root_path.encode_utf16().chain(std::iter::once(0)).collect();

        if GetDriveTypeW(wide_root.as_ptr()) == DRIVE_REMOVABLE {
            return DriveKind::Ssd;
        }

        // Final fallback: Classify removable flash media as SSD, and fixed non-reporting disks (e.g. older SATA HDDs) as HDD
        let root_path = format!(r"{drive_letter}:\");
        let wide_root: Vec<u16> = root_path.encode_utf16().chain(std::iter::once(0)).collect();

        match GetDriveTypeW(wide_root.as_ptr()) {
            DRIVE_REMOVABLE => DriveKind::Ssd,
            DRIVE_FIXED => DriveKind::Hdd,
            _ => DriveKind::Unknown,
        }
    }
}

pub fn detect_all_drives() -> Vec<DetectedDrive> {
    if let Ok(mut cache) = drive_cache().lock() {
        cache.clear();
    }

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
