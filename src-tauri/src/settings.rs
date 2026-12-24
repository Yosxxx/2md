//! The folders AI apps may read. The helper reads the same file on every request.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::files;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub allowed_folders: Vec<String>,
    /// Settings from a newer version, kept as they are.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

pub fn load(path: &Path) -> Result<Settings, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(err) => return Err(format!("Could not read {}: {err}", path.display())),
    };
    files::parse_json(&bytes)
        .and_then(serde_json::from_value)
        .map_err(|_| {
            format!("The list of folders is damaged and cannot be read. ({})", path.display())
        })
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(settings).map_err(|err| err.to_string())?;
    files::write_atomic(path, &text)
        .map_err(|err| format!("Could not save {}: {err}", path.display()))
}

/// Start again with an empty list. The damaged file is kept next to it.
pub fn reset(path: &Path) -> Result<Settings, String> {
    fs::rename(path, path.with_file_name("settings.damaged.json"))
        .map_err(|err| format!("Could not replace {}: {err}", path.display()))?;
    Ok(Settings::default())
}

pub fn add_folder(path: &Path, folder: &str) -> Result<Settings, String> {
    let mut settings = load(path)?;
    let known = settings
        .allowed_folders
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(folder));
    if !known {
        settings.allowed_folders.push(folder.to_string());
        save(path, &settings)?;
    }
    Ok(settings)
}

pub fn remove_folder(path: &Path, folder: &str) -> Result<Settings, String> {
    let mut settings = load(path)?;
    settings.allowed_folders.retain(|existing| existing != folder);
    save(path, &settings)?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_means_no_folders() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(&dir.path().join("none.json")).unwrap(), Settings::default());
    }

    #[test]
    fn adds_once_and_removes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        add_folder(&path, "C:\\Docs").unwrap();
        let settings = add_folder(&path, "c:\\docs").unwrap();
        assert_eq!(settings.allowed_folders, ["C:\\Docs"]);
        assert!(remove_folder(&path, "C:\\Docs").unwrap().allowed_folders.is_empty());
        assert!(load(&path).unwrap().allowed_folders.is_empty());
    }

    #[test]
    fn damaged_file_is_reported_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{oops").unwrap();
        assert!(add_folder(&path, "C:\\Docs").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{oops");
        reset(&path).unwrap();
        assert_eq!(add_folder(&path, "C:\\Docs").unwrap().allowed_folders, ["C:\\Docs"]);
    }

    #[test]
    fn keeps_settings_it_does_not_know() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"theme": "dark", "allowedFolders": []}"#).unwrap();
        add_folder(&path, "C:\\Docs").unwrap();
        assert_eq!(load(&path).unwrap().other["theme"], "dark");
    }
}
