pub const APP_NAME: &str = "ScrubRS";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

// External URLs
pub const REPO_URL: &str = "https://github.com/andrei0x309/ScrubRS";
pub const RELEASES_URL: &str = "https://github.com/andrei0x309/ScrubRS/releases";
pub const PROJECTS_URL: &str = "https://flashsoft.eu/projects";

// GitHub Update Endpoints
pub const API_HOST: &str = "api.github.com";
pub const API_LATEST_RELEASE_PATH: &str = "/repos/andrei0x309/ScrubRS/releases/latest";

pub const RAW_HOST: &str = "raw.githubusercontent.com";
pub const RAW_CARGO_TOML_PATH: &str = "/andrei0x309/ScrubRS/main/Cargo.toml";

// Localhost Single-Instance IPC
pub const IPC_ADDR: &str = "127.0.0.1:49152";

// GUI Window Dimensions
pub const WINDOW_WIDTH: f32 = 520.0;
pub const WINDOW_HEIGHT: f32 = 540.0;
pub const WINDOW_SIZE: [f32; 2] = [WINDOW_WIDTH, WINDOW_HEIGHT];
