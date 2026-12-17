//! The folders of the user that the CLI reads or writes: their home and where the settings of programs live.

use std::path::PathBuf;

/// The path in the variable, unless it is unset or empty.
pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn home() -> Option<PathBuf> {
    env_path("HOME").or_else(|| env_path("USERPROFILE"))
}

/// The folder of the user's settings: `~/Library/Application Support` on macOS, `%APPDATA%` on Windows, and
/// `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
pub fn config() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        // `%APPDATA%` is enough on its own: a service or a CI job may have it without a user profile.
        return env_path("APPDATA")
            .or_else(|| env_path("USERPROFILE").map(|home| home.join("AppData").join("Roaming")));
    }
    if !cfg!(target_os = "macos") {
        if let Some(dir) = env_path("XDG_CONFIG_HOME") {
            return Some(dir);
        }
    }
    let home = home()?;
    if cfg!(target_os = "macos") {
        Some(home.join("Library").join("Application Support"))
    } else {
        Some(home.join(".config"))
    }
}
