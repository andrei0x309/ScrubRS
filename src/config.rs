use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    Zero1Pass,
    RandomZero2Pass,
    DoD3Pass,
    #[cfg(debug_assertions)]
    DummyTest,
}

impl Algorithm {
    pub fn label(&self) -> &'static str {
        match self {
            Algorithm::Zero1Pass => "1-Pass (Zeros - Fast)",
            Algorithm::RandomZero2Pass => "2-Pass (Random + Zeros)",
            Algorithm::DoD3Pass => "3-Pass (DoD 5220.22-M)",
            #[cfg(debug_assertions)]
            Algorithm::DummyTest => "Dummy Test (5s/file - No Delete)",
        }
    }

    pub fn pass_count(&self) -> usize {
        match self {
            Algorithm::Zero1Pass => 1,
            Algorithm::RandomZero2Pass => 2,
            Algorithm::DoD3Pass => 3,
            #[cfg(debug_assertions)]
            Algorithm::DummyTest => 1,
        }
    }

    pub fn to_id(self) -> &'static str {
        match self {
            Algorithm::Zero1Pass => "1pass",
            Algorithm::RandomZero2Pass => "2pass",
            Algorithm::DoD3Pass => "dod3",
            #[cfg(debug_assertions)]
            Algorithm::DummyTest => "dummy",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id.trim() {
            "1pass" => Algorithm::Zero1Pass,
            "2pass" => Algorithm::RandomZero2Pass,
            "dod3" => Algorithm::DoD3Pass,
            #[cfg(debug_assertions)]
            "dummy" => Algorithm::DummyTest,
            _ => Algorithm::Zero1Pass,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AppConfig {
    pub algorithm: Algorithm,
    pub confirm_before_scrub: bool,
    pub auto_ssd_optimize: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            algorithm: Algorithm::Zero1Pass,
            confirm_before_scrub: true,
            auto_ssd_optimize: true,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("ScrubRS").join("config.txt"))
}

pub fn load_config() -> AppConfig {
    let mut cfg = AppConfig::default();
    let Some(content) = config_path().and_then(|p| fs::read_to_string(p).ok()) else {
        return cfg;
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("algorithm=") {
            cfg.algorithm = Algorithm::from_id(val);
        } else if let Some(val) = trimmed.strip_prefix("confirm=") {
            cfg.confirm_before_scrub = val.trim() != "false";
        } else if let Some(val) = trimmed.strip_prefix("auto_ssd=") {
            cfg.auto_ssd_optimize = val.trim() != "false";
        } else if !trimmed.is_empty() && !trimmed.contains('=') {
            cfg.algorithm = Algorithm::from_id(trimmed);
        }
    }

    cfg
}

pub fn save_config(cfg: AppConfig) -> io::Result<()> {
    let path = config_path().ok_or_else(|| io::Error::other("No config directory found"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = format!(
        "algorithm={}\nconfirm={}\nauto_ssd={}\n",
        cfg.algorithm.to_id(),
        cfg.confirm_before_scrub,
        cfg.auto_ssd_optimize
    );
    fs::write(path, content)
}
