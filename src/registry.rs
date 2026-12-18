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

    let targets = [
        r"Software\Classes\*\shell\ScrubRS",
        r"Software\Classes\Directory\shell\ScrubRS",
    ];

    for key_path in targets {
        if enable {
            let (key, _) = hkcu.create_subkey(key_path)?;
            key.set_value("", &"Scrub with ScrubRS")?;
            key.set_value("Icon", &exe_path.display().to_string())?;
            key.set_value("MultiSelectModel", &"Player")?;
            let (cmd_key, _) = key.create_subkey("command")?;
            cmd_key.set_value("", &command_str)?;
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
