//! Converted documents: their names, and saving them without replacing a file.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub fn markdown_name(source: &str) -> String {
    let stem = Path::new(source).file_stem().unwrap_or_default().to_string_lossy();
    format!("{stem}.md")
}

/// Save into a folder without ever replacing a file: report.md, report (2).md, ...
pub fn save_new(folder: &Path, source: &str, text: &str) -> Result<PathBuf, String> {
    let name = markdown_name(source);
    let stem = name.trim_end_matches(".md");
    for number in 1..10_000 {
        let path = match number {
            1 => folder.join(&name),
            _ => folder.join(format!("{stem} ({number}).md")),
        };
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                return file.write_all(text.as_bytes()).map(|()| path).map_err(|err| format!("Could not save {name}: {err}"));
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(format!("Could not save {name}: {err}")),
        }
    }
    Err(format!("Could not save {name}: there are too many files with that name."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_replaces_a_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("report.md"), "mine").unwrap();
        for text in ["one", "two"] {
            save_new(dir.path(), "C:\\a\\report.pdf", text).unwrap();
        }
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(read("report.md"), "mine");
        assert_eq!(read("report (2).md"), "one");
        assert_eq!(read("report (3).md"), "two");
    }
}
