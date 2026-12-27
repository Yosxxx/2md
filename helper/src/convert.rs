//! Turns one local file into Markdown.

use std::fs;
use std::io::Read;
use std::path::Path;

use crate::{archive, email, html, office, pdf, sheets, text};

/// A problem with a message that is safe and useful to show to a person.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem(pub String);

impl<T: Into<String>> From<T> for Problem {
    fn from(message: T) -> Self {
        Self(message.into())
    }
}

pub type Outcome<T = String> = Result<T, Problem>;

/// Called with the percentage that is done. Only for pages that have to be recognized: the rest is quick.
pub type Report<'a> = &'a (dyn Fn(u8) + Sync);

const MEGABYTE: u64 = 1024 * 1024;
const MAX_FILE: u64 = 512 * MEGABYTE;
pub const TOO_LARGE: &str = "This file is too large to convert, or unpacks to something huge.";
pub const DAMAGED: &str = "This file could not be read. It may be damaged or have a password.";
const NO_TEXT: &str = "No text was found in this file.";

/// Documents with many levels, one inside the other, need more than the usual 2 MB.
const STACK: usize = 256 * 1024 * 1024;

pub fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Return the contents of the file as Markdown.
pub fn convert_file(path: &Path, report: Report) -> Outcome {
    // A thread of its own: a library that gives up only ends this file, not the whole program.
    let work = || convert_checked(path, report);
    let done = std::thread::scope(|scope| {
        std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work).map(|thread| thread.join())
    });
    match done {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err(DAMAGED.into()),
        Err(_) => Err("There is not enough memory to convert this file.".into()),
    }
}

fn convert_checked(path: &Path, report: Report) -> Outcome {
    let kind = extension(path);
    let info = fs::metadata(path).map_err(|error| reading_problem(path, &error))?;
    if info.is_dir() {
        return Err("This is a folder. Choose a file inside it.".into());
    }
    if matches!(kind.as_str(), "mp3" | "wav" | "m4a" | "mp4" | "mov" | "avi" | "mkv" | "flac" | "ogg") {
        return Err("Audio and video files are not supported.".into());
    }
    if info.len() == 0 {
        return Err("This file is empty.".into());
    }
    if info.len() > MAX_FILE {
        return Err(TOO_LARGE.into());
    }
    let mut data = Vec::with_capacity(info.len() as usize);
    let file = fs::File::open(path).map_err(|error| reading_problem(path, &error))?;
    file.take(MAX_FILE).read_to_end(&mut data).map_err(|error| reading_problem(path, &error))?;

    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = convert_bytes(&name, data, 0, report)?;
    if text.contains('\0') {
        return Err("This does not look like a document.".into());
    }
    let text = tidy(&text);
    if text.is_empty() { Err(NO_TEXT.into()) } else { Ok(text) }
}

fn reading_problem(path: &Path, error: &std::io::Error) -> Problem {
    use std::io::ErrorKind::*;
    // 32 and 33: another program has the file open and does not share it.
    match (error.kind(), error.raw_os_error()) {
        (NotFound | NotADirectory | InvalidFilename, _) => format!("File not found: {}", path.display()).into(),
        (PermissionDenied, _) | (_, Some(32 | 33)) => {
            "This file is in use or private. Close it in other programs and try again.".into()
        }
        _ => format!("This file could not be read: {error}.").into(),
    }
}

/// People rename files, and programs save web pages and tables of text as ".xls". So the first bytes count
/// more than the ending of the name, when they say clearly what it is.
fn real_kind(kind: &str, data: &[u8]) -> String {
    use anydoc::Format::{Doc, Docx, Epub, Excel, Odp, Ods, Odt, Pdf, Ppt, Pptx, Rtf};
    if matches!(kind, "zip" | "msg" | "csv" | "tsv" | "txt" | "md" | "json" | "xml" | "html" | "htm" | "xhtml" | "ipynb" | "log") {
        return kind.into();
    }
    let found = match anydoc::Format::from_bytes(data) {
        Some(Pdf) => "pdf",
        Some(Docx) => "docx",
        Some(Pptx) => "pptx",
        Some(Excel) => "xlsx",
        Some(Ods) => "ods",
        Some(Doc) => "doc",
        Some(Ppt) => "ppt",
        Some(Rtf) => "rtf",
        Some(Odt) => "odt",
        Some(Odp) => "odp",
        Some(Epub) => "epub",
        _ if image::guess_format(data).is_ok() => "png",
        _ if matches!(kind, "xls" | "xlsx" | "doc" | "docx") && text::looks_like_text(data) => {
            let start = text::decode(&data[..data.len().min(4000)]).trim_start().to_lowercase();
            match start.contains("<html") || start.contains("<table") || start.starts_with("<!doctype html") {
                true => "html",
                false if start.starts_with('<') => kind,
                false if kind.starts_with("xls") => "csv",
                false => "txt",
            }
        }
        _ => kind,
    };
    found.into()
}

/// `depth` counts how many zip files this one is inside.
pub fn convert_bytes(name: &str, data: Vec<u8>, depth: u8, report: Report) -> Outcome {
    let kind = real_kind(&extension(Path::new(name)), &data);
    if data.starts_with(b"PK") {
        archive::refuse_bombs(&data)?;
    }
    match kind.as_str() {
        "pdf" => pdf::convert(data, report),
        "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "gif" | "webp" => pdf::convert_picture(data, report),
        "docx" | "docm" | "dotx" => office::word(data),
        "pptx" | "pptm" | "ppsx" => office::slides(data),
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => sheets::workbook(data),
        "csv" | "tsv" => Ok(sheets::csv(&text::decode(&data))),
        "doc" | "rtf" | "odt" | "ppt" | "odp" | "epub" => office::other(&data, &kind),
        "msg" => email::convert(&data),
        "html" | "htm" | "xhtml" => html::page(&text::decode_html(&data)),
        "ipynb" => text::notebook(&text::decode(&data)),
        "zip" => archive::convert(name, data, depth, report),
        "txt" | "md" | "json" | "xml" | "log" => Ok(text::decode(&data)),
        // Anything else that is plain text, such as a settings file.
        _ if text::looks_like_text(&data) => Ok(text::decode(&data)),
        "" => Err("This kind of file is not supported.".into()),
        _ => Err(format!(".{kind} files are not supported.").into()),
    }
}

/// No spaces at the end of lines, and never more than one empty line. Code keeps its empty lines.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut empty, mut fence) = (0, None::<&str>);
    for line in text.lines() {
        // Two spaces at the end are a line break in Markdown.
        let trimmed = line.trim_end();
        let line = if fence.is_none() && line.ends_with("  ") && !trimmed.is_empty() { &line[..trimmed.len() + 2] } else { trimmed };
        let start = line.trim_start();
        match fence {
            Some(mark) if start.starts_with(mark) && start.trim_matches(mark.chars().next().unwrap_or('`')).is_empty() => fence = None,
            None if start.starts_with("```") => fence = Some(&start[..start.len() - start.trim_start_matches('`').len()]),
            None if start.starts_with("~~~") => fence = Some(&start[..start.len() - start.trim_start_matches('~').len()]),
            _ => {}
        }
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty < 2 || fence.is_some() {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim_start_matches(['\n', '\u{feff}']).trim_end().to_string()
}
