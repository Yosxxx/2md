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
    let stem = Path::new(source).file_stem().unwrap_or_default().to_string_lossy();
    write_new(folder, &stem, text)
}

/// Save where the user said in the dialog of Windows. That asks before it replaces a file, but only for the name that
/// was typed. When we add ".md" to it, nobody was asked, so a file with that name stays as it is.
pub fn save_as(path: &Path, text: &str) -> Result<PathBuf, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if ["md", "markdown", "txt"].contains(&ending.as_str()) {
        return std::fs::write(path, text).map(|()| path.to_path_buf()).map_err(|err| format!("Could not save {name}: {err}"));
    }
    write_new(path.parent().unwrap_or(Path::new("")), &name, text)
}

fn write_new(folder: &Path, stem: &str, text: &str) -> Result<PathBuf, String> {
    for number in 1..10_000 {
        let path = folder.join(match number {
            1 => format!("{stem}.md"),
            _ => format!("{stem} ({number}).md"),
        });
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                return file.write_all(text.as_bytes()).map(|()| path).map_err(|err| format!("Could not save {stem}.md: {err}"));
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(format!("Could not save {stem}.md: {err}")),
        }
    }
    Err(format!("Could not save {stem}.md: there are too many files with that name."))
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

    /// Windows asks before replacing "report", but not for the "report.md" that we make of it.
    #[test]
    fn a_name_without_an_ending_replaces_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("report.md"), "mine").unwrap();
        assert_eq!(save_as(&path("report"), "new").unwrap(), path("report (2).md"));
        assert_eq!(std::fs::read_to_string(path("report.md")).unwrap(), "mine");
        assert_eq!(save_as(&path("budget 2026.12"), "new").unwrap(), path("budget 2026.12.md"));
        // This one was typed in full, so Windows asked.
        assert_eq!(save_as(&path("report.md"), "new").unwrap(), path("report.md"));
        assert_eq!(std::fs::read_to_string(path("report.md")).unwrap(), "new");
        assert_eq!(save_as(&path("notes.TXT"), "new").unwrap(), path("notes.TXT"));
    }
}
