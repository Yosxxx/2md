//! Zip files, and the documents that are zip files inside.

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::convert::{DAMAGED, Outcome, Report, TOO_LARGE, convert_bytes};

const MEGABYTE: u64 = 1024 * 1024;
const MAX_PART: u64 = 512 * MEGABYTE;
const MAX_ALL: u64 = 1024 * MEGABYTE;
const MAX_DEPTH: u8 = 3;

/// Small files that unpack to something huge.
pub fn refuse_bombs(data: &[u8]) -> Outcome<()> {
    let Ok(mut archive) = ZipArchive::new(Cursor::new(data)) else { return Ok(()) };
    let mut all = 0u64;
    for index in 0..archive.len() {
        let Ok(part) = archive.by_index_raw(index) else { continue };
        let (size, packed) = (part.size(), part.compressed_size().max(1));
        all = all.saturating_add(size);
        if size > MAX_PART || all > MAX_ALL || (size > 10 * MEGABYTE && size > packed.saturating_mul(100)) {
            return Err(TOO_LARGE.into());
        }
    }
    Ok(())
}

/// The parts of a document, in order.
pub fn unpack(data: &[u8], wanted: impl Fn(&str) -> bool) -> Outcome<Vec<(String, Vec<u8>)>> {
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|_| DAMAGED)?;
    let mut parts = Vec::new();
    for index in 0..archive.len() {
        let mut part = archive.by_index(index).map_err(|_| DAMAGED)?;
        let name = part.name().map_err(|_| DAMAGED)?.into_owned();
        if part.is_dir() || !wanted(&name) {
            continue;
        }
        let mut bytes = Vec::new();
        // The size in the file can be a lie, so count what comes out.
        part.by_ref().take(MAX_PART + 1).read_to_end(&mut bytes).map_err(|_| DAMAGED)?;
        if bytes.len() as u64 > MAX_PART {
            return Err(TOO_LARGE.into());
        }
        parts.push((name, bytes));
    }
    Ok(parts)
}

pub fn pack<'a>(parts: impl Iterator<Item = (&'a str, &'a [u8])>) -> Outcome<Vec<u8>> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in parts {
        archive.start_file(name, options).map_err(|_| DAMAGED)?;
        archive.write_all(bytes).map_err(|_| DAMAGED)?;
    }
    Ok(archive.finish().map_err(|_| DAMAGED)?.into_inner())
}

pub fn convert(name: &str, data: Vec<u8>, depth: u8, report: Report) -> Outcome {
    if depth >= MAX_DEPTH {
        return Err("Too many zip files inside each other.".into());
    }
    let mut archive = ZipArchive::new(Cursor::new(&data)).map_err(|_| DAMAGED)?;
    let (mut parts, mut skipped, mut left) = (Vec::new(), Vec::new(), MAX_ALL);
    for index in 0..archive.len() {
        // Names in here are only shown, never used as a path.
        let Some(file) = archive.name_for_index(index).and_then(Result::ok).map(|name| name.replace(['\n', '\r'], " ")) else { continue };
        if file.ends_with('/') || file.starts_with("__MACOSX/") || file.ends_with(".DS_Store") {
            continue;
        }
        let mut bytes = Vec::new();
        let read = archive.by_index(index).map(|part| part.take(left.min(MAX_PART) + 1).read_to_end(&mut bytes));
        if bytes.len() as u64 > left.min(MAX_PART) {
            return Err(TOO_LARGE.into());
        }
        left -= bytes.len() as u64;
        // One bad file does not stop the others.
        let text = match read {
            Ok(Ok(_)) if !bytes.is_empty() => convert_bytes(&file, bytes, depth + 1, report).ok(),
            _ => None,
        };
        match text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty() && !text.contains('\0')) {
            Some(text) => parts.push(format!("## File: {file}\n\n{text}")),
            None => skipped.push(file),
        }
    }
    if parts.is_empty() {
        return Err("Nothing in this zip file could be converted.".into());
    }
    if !skipped.is_empty() {
        let more = if skipped.len() > 20 { format!(" and {} more", skipped.len() - 20) } else { String::new() };
        parts.push(format!("[Not converted: {}{more}]", skipped[..skipped.len().min(20)].join(", ")));
    }
    Ok(format!("Content from the zip file `{name}`:\n\n{}", parts.join("\n\n")))
}
