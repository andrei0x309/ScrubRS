<div align="center">
  <img src="assets/logo.webp" alt="ScrubRS Logo" width="120" />
  <h1>ScrubRS</h1>
  <p>A fast, lightweight Windows file and folder shredder built in Rust with <code>egui</code>.</p>
</div>

ScrubRS securely overwrites file contents, obfuscates file/directory names, and removes them permanently (bypassing the Windows Recycle Bin) via GUI or CLI.

## Features

- **Multiple Overwrite Algorithms:**
  - **1-Pass (Zeros):** Fast single-pass overwrite using `0x00`.
  - **2-Pass (Random + Zeros):** Balanced overwrite using cryptographically random bytes followed by `0x00` (Default).
  - **3-Pass (DoD 5220.22-M):** Legacy three-pass overwrite standard (`0x00`, `0xFF`, and random bytes).
- **Name & Folder Obfuscation:** Renames files and directories to random 24-character hex `.tmp` names before unlinking to obscure metadata.
- **Read-Only Bypass:** Automatically strips Windows read-only attributes from files and folders prior to overwriting and deletion.
- **Confirmation Prompt:** Built-in safety confirmation modal before permanent deletion (enabled by default, toggleable in **Options**).
- **Dual GUI & CLI Modes:** Run interactively via the desktop UI or execute headless batch scrubs directly from PowerShell or Command Prompt.
- **Windows Explorer Context Menu:** Toggleable **"Scrub with ScrubRS"** right-click entry for files and folders (stored per-user in `HKCU`).
- **System Tray & Single-Instance IPC:** Minimizes to the system tray when closed and routes new targets from Explorer to the active instance over localhost (`127.0.0.1:49152`).

## Installation

### Windows Installer (Recommended)
1. Download `ScrubRS-Setup.exe` from the [Releases page](https://github.com/andrei0x309/ScrubRS/releases).
2. Run the setup wizard. During installation, you can optionally:
   - Create a desktop shortcut
   - Add **Scrub with ScrubRS** to the Windows Explorer right-click menu
   - Add `ScrubRS` to your user `PATH` so it can be invoked from any terminal

### Build from Source
**Prerequisites:**
- [Rust toolchain](https://rust-lang.org) (`x86_64-pc-windows-msvc`)

**Commands:**
```powershell
git clone https://github.com/andrei0x309/ScrubRS.git
cd ScrubRS
cargo build --release
```
The compiled executable will be generated at `target\release\ScrubRS.exe`.

## Demo & Screenshots

https://github.com/user-attachments/assets/8d12b246-f265-45aa-b188-0fc5adeedf77

| Shredder Tab | Options Tab | Explorer Context Menu |
| :---: | :---: | :---: |
| ![Shredder Tab](assets/screenshots/gui_main.webp) | ![Options Tab](assets/screenshots/gui_options.webp) | ![Explorer Context Menu](assets/screenshots/context.webp) |

## Usage

### GUI Mode
1. **Queue Targets:** Drag and drop files or folders into the **Shredder** tab, click **+ Add Files / + Add Folder**, or right-click items in Windows Explorer and select **Scrub with ScrubRS**.
2. **Configure Preferences:** Open the **Options** tab to set your default overwrite algorithm, toggle the confirmation prompt, or enable/remove the Explorer context menu.
3. **Scrub:** Click **Scrub Now** and confirm the prompt to permanently destroy all queued items.
4. **System Tray:** Closing the window minimizes ScrubRS to the system tray. Right-click the tray icon and choose **Show UI** to restore or **Exit App** to quit completely.

### Command-Line (CLI) Mode
If you enabled the **Add to PATH** option during installation (or added `target\release` to your `PATH`), you can run `ScrubRS` directly from any terminal:

```text
USAGE:
  ScrubRS.exe                       Launch GUI
  ScrubRS.exe --cli [OPTIONS] <PATHS>...

OPTIONS:
  --cli                 Run in command-line mode (no GUI)
  -a, --algo <ALGO>     Overwrite mode: 1pass, 2pass, dod3 (default: saved config)
  -y, --yes             Skip confirmation prompt
  -h, --help            Show help message
```

**Examples:**
```powershell
# Scrub a file using your saved default algorithm (with confirmation prompt)
ScrubRS.exe --cli secret.txt

# Scrub a folder using 3-pass DoD 5220.22-M without prompting
ScrubRS.exe -a dod3 -y .\sensitive_folder
```

> **Warning:** ScrubRS permanently erases data and bypasses the Recycle Bin. Deleted files and folders cannot be recovered.

## Building the Installer

1. Install [Inno Setup 6](https://jrsoftware.org).
2. Build the release binary:
   ```powershell
   cargo build --release
   ```
3. Compile `installer.iss` via the Inno Setup Compiler or command line:
   ```powershell
   iscc installer.iss
   ```
   The output installer will be created at `target\installer\ScrubRS-Setup.exe`.
