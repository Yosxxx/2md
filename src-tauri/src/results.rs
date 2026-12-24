//! Converted documents. They stay on this side, so the window only loads what it shows.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Document {
    pub source: String,
    pub text: String,
}

#[derive(Default)]
pub struct Results {
    documents: Mutex<HashMap<u32, Document>>,
    next: Mutex<u32>,
}

const GONE: &str = "That result is no longer available. Convert the file again.";

impl Results {
    /// Reserve ids for a new batch and return the first one.
    pub fn reserve(&self, count: usize) -> u32 {
        let mut next = self.next.lock().unwrap();
        let first = *next;
        *next += count as u32;
        first
    }

    pub fn put(&self, id: u32, document: Document) {
        self.documents.lock().unwrap().insert(id, document);
    }

    pub fn with<T>(&self, id: u32, read: impl FnOnce(&Document) -> T) -> Result<T, String> {
        let documents = self.documents.lock().unwrap();
        documents.get(&id).map(read).ok_or_else(|| GONE.into())
    }

    pub fn discard(&self, ids: &[u32]) {
        let mut documents = self.documents.lock().unwrap();
        for id in ids {
            documents.remove(id);
        }
    }
}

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
                return file
                    .write_all(text.as_bytes())
                    .map(|()| path)
                    .map_err(|err| format!("Could not save {name}: {err}"));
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

    #[test]
    fn keeps_and_forgets_documents() {
        let results = Results::default();
        assert_eq!((results.reserve(3), results.reserve(1)), (0, 3));
        let document = Document { source: "a.pdf".into(), text: "hi".into() };
        results.put(1, document);
        assert_eq!(results.with(1, |doc| doc.text.clone()).unwrap(), "hi");
        results.discard(&[1]);
        assert!(results.with(1, |_| ()).is_err());
    }
}
