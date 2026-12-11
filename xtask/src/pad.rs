use crate::pad_template;
use crate::version;
use std::fs;
use std::path::Path;

pub fn generate_pad_xml() -> Result<(), String> {
    let ver = version::prepare_version(None)?;
    let (bytes, kb, mb) = installer_sizes();
    let (year, month, day) = current_date_ymd();

    let xml = pad_template::render_pad_xml(&pad_template::PadData {
        version: &ver,
        year: &year,
        month: &month,
        day: &day,
        size_bytes: bytes,
        size_kb: kb,
        size_mb: &mb,
    });

    fs::write("pad.xml", xml).map_err(|e| format!("Failed to write pad.xml: {e}"))?;
    println!("==> Generated pad.xml for ScrubRS v{ver} ({mb} MB)");
    Ok(())
}

fn installer_sizes() -> (u64, u64, String) {
    let path = Path::new("target/installer/ScrubRS-Setup.exe");
    let bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(4_500_000);
    let kb = bytes / 1024;
    let mb = format!("{:.2}", bytes as f64 / 1_048_576.0);
    (bytes, kb, mb)
}

fn current_date_ymd() -> (String, String, String) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    // Civil date from Unix epoch days (Howard Hinnant algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (format!("{year:04}"), format!("{m:02}"), format!("{d:02}"))
}
