use std::env;
use std::io;
use winreg::RegKey;
use winreg::enums::*;

pub fn sync_context_menu_if_installed() {
    if is_context_menu_installed() {
        let _ = set_context_menu(true);
    }
}

pub fn set_context_menu(enable: bool) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let exe_path = env::current_exe()?;
    let command_str = format!("\"{}\" \"%1\"", exe_path.display());
    let bin_command_str = format!("\"{}\" --recycle-bin", exe_path.display());

    let targets = [
        (r"Software\Classes\*\shell\ScrubRS", "Scrub with ScrubRS", command_str.as_str(), true),
        (r"Software\Classes\Directory\shell\ScrubRS", "Scrub with ScrubRS", command_str.as_str(), true),
        (
            r"Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\ScrubRS",
            "Scrub Recycle Bin with ScrubRS",
            bin_command_str.as_str(),
            false,
        ),
    ];

    for (key_path, label, cmd, multi_select) in targets {
        if enable {
            let (key, _) = hkcu.create_subkey(key_path)?;
            key.set_value("", &label)?;
            key.set_value("Icon", &exe_path.display().to_string())?;
            if multi_select {
                key.set_value("MultiSelectModel", &"Player")?;
            }
            let (cmd_key, _) = key.create_subkey("command")?;
            cmd_key.set_value("", &cmd)?;
        } else {
            let _ = hkcu.delete_subkey_all(key_path);
        }
    }
    Ok(())
}

pub fn is_context_menu_installed() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey(r"Software\Classes\*\shell\ScrubRS")
        .is_ok()
}
