//! Choices about the look of the window, and other small things that the app keeps.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{dirs, files};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum View {
    #[default]
    List,
    Tiles,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
    pub view: View,
}

fn read_from(path: &Path) -> Preferences {
    std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

impl Preferences {
    /// Without a file, or with a damaged one, everything is as for people who never chose.
    pub fn load() -> Self {
        dirs::own().map(|folder| read_from(&folder.join("window.json"))).unwrap_or_default()
    }

    /// Only the look, so a problem with it is no reason for a message.
    pub fn save(&self) {
        if let (Some(folder), Ok(text)) = (dirs::own(), serde_json::to_vec_pretty(self)) {
            let _ = files::write_atomic(&folder.join("window.json"), &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_missing_and_damaged_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("window.json");
        assert_eq!(read_from(&path), Preferences::default());
        for (text, wanted) in [
            ("{oops", Preferences::default()),
            (r#"{"theme": "dark"}"#, Preferences { theme: Theme::Dark, view: View::List }),
            (r#"{"theme": "light", "view": "tiles", "later": 1}"#, Preferences { theme: Theme::Light, view: View::Tiles }),
        ] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(read_from(&path), wanted);
        }
    }
}
