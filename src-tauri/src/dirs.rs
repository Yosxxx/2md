//! The folders this app reads and writes.
//!
//! Setting DOC2MD_HOME points all of them at another folder, so tests never touch
//! the real settings of any AI app.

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

/// Some AI apps let people move their folder with an environment variable.
pub fn app_home(variable: &str, default: &str) -> Option<PathBuf> {
    match test_home() {
        Some(home) => Some(home.join(default)),
        None => from_env(variable).or_else(|| Some(home()?.join(default))),
    }
}

pub fn has_own_folder(variable: &str) -> bool {
    test_home().is_some() || from_env(variable).is_some()
}

/// In the profile and not in AppData: Windows shows packaged apps such as Claude
/// Desktop a private copy of AppData, so the two could disagree about its contents.
pub fn settings_file() -> Option<PathBuf> {
    home().map(|home| home.join(".doc2md").join("settings.json"))
}
