## [0.5.1] - 2026-12-30

### 🚀 Features

- Add cargo wix & authors in Cargo.toml
- Add MSI installer support using cargo-wix and update packaging process
- Enhance MSI installer support with WiX and update packaging process
- Update Cargo.toml to include additional metadata and exclude patterns
- Add publishing step to crates.io in release workflow
- Add package manager installation instructions to README
- Update version to 0.5.1 and add recycle bin functionality

### ⚙️ Miscellaneous Tasks

- Add wix to exclude
- Clear dep warning field-offset v0.3.7 -> v0.3.8
## [0.4.2] - 2026-12-26

### 🚀 Features

- Improve window handling by checking visibility before capturing and adding delay for hidden state
- Enhance taskbar progress management and improve window handling
- Enhance release process by ensuring pad XML generation during dry run and version bump
- Include CHANGELOG.md and pad.xml in version bump commit
- Update version to 0.4.1 in Cargo files and add cleanup workflow for old releases
- Update version to 0.4.1 and enhance release process with conditional commit
- Update pad.xml file size information and improve window visibility handling in UI
- Update version to 0.4.2 in installer and pad.xml files

### 🚜 Refactor

- Remove unnecessary fallback for removable flash media in drive type query
## [0.3.6] - 2026-12-23

### 🚀 Features

- Enhance tray icon event handling with left-click support
- Enhance target queue management with size and file count tracking
- Update version to 0.3.6 and enhance changelog configuration
- Update version to 0.3.6, enhance changelog, and improve tray icon handling
## [0.3.5] - 2026-12-18

### 🚀 Features

- Enhance drive detection logic with additional storage queries
- Implement pause functionality during shredding process
- Update version to 0.3.3 and enhance IPC handling with context menu integration
- Update version to 0.3.4 and enhance window management in IPC and win_utils
- Update version to 0.3.5 and simplify exit handling in main.rs

### 🚜 Refactor

- Remove unnecessary calls to show_main_window during exit process

### ⚙️ Miscellaneous Tasks

- Update assets
- Remove unused debug assertions and related imports in shredder.rs
## [0.3.1] - 2026-12-14

### 🚀 Features

- Update version to 0.3.1 and add SSD auto-detection and optimization features
- Add drive bar UI
- Enhance SSD detection and optimization features in UI and documentation
- Implement IPC exit handling and enhance server functionality

### ⚙️ Miscellaneous Tasks

- Update assets to include a 256 icon
- Add `crago pad` command
- Add `PROJECTS_URL`, resize UI and refactor constants in a single file
## [0.2.1] - 2026-12-11

### 🚀 Features

- Write dirrectly to disc to improve progress display
- Add better ui process display
- Update cargo release task to support build workflow

### 🐛 Bug Fixes

- Remove double `AppPublisher`

### ⚙️ Miscellaneous Tasks

- Update installer to use zip compression instead of SolidCompression and lzma2
- Update cargo task to bundle a portable version and also use inno setup 7 as first choice
- Update readme sections `Installation` and `Release & Packaging`
- Bump version
- Add vscode format settings
- Add binary metadata
- Add build workflow
## [0.1.0] - 2026-12-09

### 🚀 Features

- Implement file shredding functionality with multiple algorithms

### 🐛 Bug Fixes

- Installer speed - async propagate the env change
- Increase GUI viewport height for better usability
- Ensure active tab switches to shredder when processing incoming targets

### ⚙️ Miscellaneous Tasks

- Add license and description
- Update readme assets
