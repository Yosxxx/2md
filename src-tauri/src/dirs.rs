//! The folders this app reads and writes.
//!
//! Setting DOC2MD_HOME points all of them at another folder, so tests never touch
//! the real Claude settings.

use std::path::PathBuf;

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn test_home() -> Option<PathBuf> {
    from_env("DOC2MD_HOME")
}

pub fn home() -> Option<PathBuf> {
    test_home().or_else(|| from_env("USERPROFILE"))
}

pub fn roaming() -> Option<PathBuf> {
    match test_home() {
        Some(home) => Some(home.join("AppData").join("Roaming")),
        None => from_env("APPDATA"),
    }
}

pub fn local() -> Option<PathBuf> {
    match test_home() {
        Some(home) => Some(home.join("AppData").join("Local")),
        None => from_env("LOCALAPPDATA"),
    }
}

/// Claude Code's folder, when it is not the default one in the user's profile.
pub fn claude_code_config() -> Option<PathBuf> {
    match test_home() {
        Some(home) => Some(home.join(".claude")),
        None => from_env("CLAUDE_CONFIG_DIR"),
    }
}

/// In the profile and not in AppData: Windows shows packaged apps such as Claude
/// Desktop a private copy of AppData, so the two could disagree about its contents.
pub fn settings_file() -> Option<PathBuf> {
    home().map(|home| home.join(".doc2md").join("settings.json"))
}
