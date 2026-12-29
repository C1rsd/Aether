pub mod db;
pub mod desktop;
pub mod engine;
pub mod hooks;
pub mod media;
pub mod power;
pub mod resolutions;
pub mod sddm;

use std::path::PathBuf;

pub fn default_data_dir() -> PathBuf {
    std::env::var("WALLPIN_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let base = std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
                        .join(".local/share")
                });
            base.join("wallpin")
        })
}
