<div align="center">
  <img src="assets/icon-128.webp" alt="ScrubRS Logo" width="120" />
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
- **Interactive Queue & Size Summary:** Remove individual queued items with per-row `×` buttons and inspect live item counts, recursive file counts, and total data size (`KB` / `MB` / `GB`) calculated asynchronously in the background.
- **Confirmation Prompt:** Built-in safety confirmation modal before permanent deletion (enabled by default, toggleable in **Options**).
- **Dual GUI & CLI Modes:** Run interactively via the desktop UI or execute headless batch scrubs directly from PowerShell or Command Prompt.
- **Windows Explorer Context Menu:** Toggleable **"Scrub with ScrubRS"** right-click entry for files and folders (stored per-user in `HKCU`).
- **System Tray & Single-Instance IPC:** Minimizes to the system tray when closed (left-click to restore UI, right-click for menu) and routes new targets from Explorer to the active instance over localhost (`127.0.0.1:49152`).
- **Automatic SSD Detection & Wear Optimization:**
  - Automatically queries Windows storage properties (`StorageDeviceSeekPenaltyProperty`) to identify `[SSD]` and `[HDD]` drives asynchronously.
  - Converts multi-pass algorithms (`2-Pass` / `DoD 3-Pass`) to a wear-safe **1-Pass (Zeros) + NTFS TRIM** erase on SSDs (toggleable in **Options** or via `--no-ssd-opt` in CLI).
- **NTFS Small-File (`$MFT`) Sanitization:** Expands resident files (`< 4 KB`) to force non-resident cluster allocation and zeroing, then truncates before unlinking so NTFS releases clusters immediately.

## Installation

### Installers & Portable ZIP

1. Grab `ScrubRS-Setup.exe`, `ScrubRS-vX.Y.Z-x86_64.msi`, or `ScrubRS-vX.Y.Z-windows-x64-portable.zip` on [Releases](https://github.com/andrei0x309/ScrubRS/releases).
2. **Setup Wizard (`.exe`):** Run `ScrubRS-Setup.exe` for a per-user or system-wide install with optional shortcuts, right-click menu support, and `PATH` configuration.
3. **Windows Installer (`.msi`):** Run `ScrubRS-vX.Y.Z-x86_64.msi` for native Windows Installer deployment (supports custom feature selection and silent `msiexec` installs).
4. **Portable Archive (`.zip`):** Extract the `.zip` anywhere and launch `ScrubRS.exe` without installing.

### Build from Source

**Prerequisites:**

- [Rust toolchain](https://rust-lang.org/tools/install/) (`x86_64-pc-windows-msvc`)

**Commands:**

```powershell
git clone https://github.com/andrei0x309/ScrubRS.git
cd ScrubRS
cargo build --release
```

The compiled executable will be generated at `target\release\ScrubRS.exe`.

## Demo & Screenshots

https://github.com/user-attachments/assets/e8fdf51a-a1f7-4184-a914-5b427ca1c1a9

| Shredder Tab | Options Tab | Explorer Context Menu |
| :---: | :---: | :---: |
| ![Shredder Tab](assets/screenshots/gui_main.webp?v=2) | ![Options Tab](assets/screenshots/gui_options.webp?v=2) | ![Explorer Context Menu](assets/screenshots/context.webp) |

## Usage

### GUI Mode

1. **Queue Targets:** Drag and drop files or folders into the **Shredder** tab, click **+ Add Files / + Add Folder**, or right-click items in Windows Explorer and select **Scrub with ScrubRS**. Use the `×` button next to any item to remove it individually, and check the footer summary for total file counts and size.
2. **Configure Preferences:** Open the **Options** tab to set your default overwrite algorithm, toggle the confirmation prompt, or enable/remove the Explorer context menu.
3. **Scrub:** Click **Scrub Now** and confirm the prompt to permanently destroy all queued items.
4. **System Tray:** Closing the window minimizes ScrubRS to the system tray. **Left-click** the tray icon to immediately restore the window, or **right-click** it to choose **Show UI** or **Exit App**.

### Command-Line (CLI) Mode

If you enabled the **Add to PATH** option during installation (or added `target\release` to your `PATH`), you can run `ScrubRS` directly from any terminal:

```text
USAGE:
  ScrubRS.exe                       Launch GUI
  ScrubRS.exe --cli [OPTIONS] <PATHS>...

OPTIONS:
  --cli                 Run in command-line mode (no GUI)
  -a, --algo <ALGO>     Overwrite mode: 1pass, 2pass, dod3 (default: saved config)
  --no-ssd-opt          Disable automatic SSD 1-pass + TRIM optimization
  -y, --yes             Skip confirmation prompt
  --check-update        Check GitHub for a newer version
  -V, --version         Print version information
  -h, --help            Show this help message
```

**Examples:**

```powershell
# Scrub a file using your saved default algorithm (with confirmation prompt)
ScrubRS.exe --cli secret.txt

# Scrub a folder using 3-pass DoD 5220.22-M without prompting
ScrubRS.exe -a dod3 -y .\sensitive_folder
```

> **Warning:** ScrubRS permanently erases data and bypasses the Recycle Bin. Deleted files and folders cannot be recovered.

## Release & Packaging

1. Install [Inno Setup 7](https://jrsoftware.org/inno-setup/downloads), the [.NET 8+ SDK](https://dotnet.microsoft.com/download) with [WiX Toolset v7](https://wixtoolset.org/) (`dotnet tool install --global wix` and `wix extension add -g WixToolset.UI.wixext`), and the [GitHub CLI](https://cli.github.com/).
2. Run `cargo release --dry-run` to build `ScrubRS.exe`, `ScrubRS-Setup.exe`, `ScrubRS-vX.Y.Z-x86_64.msi`, and the portable archive locally.
3. Run `cargo release` to publish the tagged release on GitHub.

<!--

## Package Managers

### Cargo (crates.io)

```powershell
cargo install ScrubRS
```

### WinGet

```powershell
winget install andrei0x309.ScrubRS
```

-->

## Changelog

[Changelog](CHANGELOG.md)

## License

[License](LICENSE)
