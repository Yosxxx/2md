//! PDFs and pictures, read with liteparse. Pages without text are recognized with PP-OCR, on this computer.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use liteparse::config::ImageMode;
use liteparse::ocr::{OcrEngine, OcrFuture, OcrOptions, OcrResult};
use liteparse::types::{ParsedPage, PdfInput};
use liteparse::{LiteParse, LiteParseConfig, OutputFormat};
use oar_ocr::core::inference::set_ort_environment;
use oar_ocr::oarocr::{OAROCR, OAROCRBuilder, TextRegion};
use regex::Regex;

use crate::convert::{DAMAGED, Outcome, Report};
use crate::sheets;

#[cfg(test)]
fn own_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/helper")
}

#[cfg(not(test))]
fn own_folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|program| program.parent().map(PathBuf::from)).unwrap_or_default()
}

/// Loads the PDF library. The server calls this before it waits for its first message: on Windows, a
/// thread that waits for input blocks the loading of libraries.
pub fn prepare() -> Outcome<()> {
    static LOADED: OnceLock<bool> = OnceLock::new();
    let loaded = LOADED.get_or_init(|| liteparse_pdfium_sys::dynamic::load(&own_folder().join("pdfium.dll")).is_ok());
    if *loaded { Ok(()) } else { Err("A part of 2md is missing (pdfium.dll). Install 2md again.".into()) }
}

/// Only loads the models when a page needs them: that takes a moment and 200 MB of memory.
struct Recognizer {
    done: AtomicU32,
}

type Problem = Box<dyn std::error::Error + Send + Sync>;

fn engine() -> Result<&'static Mutex<OAROCR>, String> {
    static ENGINE: OnceLock<Result<Mutex<OAROCR>, String>> = OnceLock::new();
    let load = || {
        let library = own_folder().join("onnxruntime.dll");
        // Microsoft's library reports how it is used, unless both of these say no.
        // SAFETY: only the library that is loaded next reads this.
        unsafe { std::env::set_var("ORT_DISABLE_TELEMETRY", "1") };
        let settings = ort::init_from(&library).map_err(|error| error.to_string())?.with_telemetry(false);
        let environment = settings.build().map_err(|error| error.to_string())?;
        set_ort_environment(environment).map_err(|error| error.to_string())?;
        let folder = own_folder().join("models");
        let [find, read, letters] = ["find.onnx", "read.onnx", "letters.txt"].map(|name| folder.join(name));
        OAROCRBuilder::new(find, read, letters).image_batch_size(1).build().map(Mutex::new).map_err(|error| error.to_string())
    };
    ENGINE.get_or_init(load).as_ref().map_err(String::clone)
}

/// One page at a time: a second one next to it would double the memory without being faster.
fn read_page(pixels: &[u8], width: u32, height: u32) -> Result<Vec<OcrResult>, Problem> {
    let page = image::RgbImage::from_raw(width, height, pixels.to_vec()).ok_or("not a picture")?;
    let engine = engine()?.lock().map_err(|_| "stopped before")?;
    let mut found = engine.predict(&[page])?;
    Ok(found.pop().map(|page| page.text_regions.into_iter().filter_map(line).collect()).unwrap_or_default())
}

fn line(region: TextRegion) -> Option<OcrResult> {
    let text = region.text?.trim().to_string();
    let confidence = region.confidence.filter(|value| value.is_finite())?.clamp(0.0, 1.0);
    let corners: Vec<[f32; 2]> = region.bounding_box.points.iter().map(|point| [point.x, point.y]).collect();
    if text.is_empty() || corners.is_empty() || corners.iter().flatten().any(|value| !value.is_finite()) {
        return None;
    }
    let edge = |axis: usize, pick: fn(f32, f32) -> f32| corners.iter().map(|corner| corner[axis]).reduce(pick).unwrap_or_default();
    let bbox = [edge(0, f32::min), edge(1, f32::min), edge(0, f32::max), edge(1, f32::max)];
    Some(OcrResult { text, bbox, confidence, polygon: corners.try_into().ok(), words: Vec::new(), rotation: None, faint: false })
}

impl OcrEngine for Recognizer {
    fn name(&self) -> &str {
        "PP-OCR"
    }

    fn recognize<'a, 'b: 'a, 'c: 'a>(&'a self, pixels: &'c [u8], width: u32, height: u32, _: &'b OcrOptions) -> OcrFuture<'a> {
        Box::pin(async move {
            let found = read_page(pixels, width, height)?;
            self.done.fetch_add(1, Ordering::Relaxed);
            Ok(found)
        })
    }
}

fn config(recognize: bool) -> LiteParseConfig {
    LiteParseConfig {
        output_format: OutputFormat::Markdown,
        quiet: true,
        ocr_enabled: recognize,
        image_mode: ImageMode::Off,
        max_pages: 1_000_000,
        // Keep the text exact: lines that repeat on each page, and the quotes as they are.
        keep_headers_footers: true,
        normalize_punctuation: false,
        continue_on_page_error: true,
        ocr_failure_fatal: false,
        ..Default::default()
    }
}

/// Whether the letters make words. Some files have the wrong letters behind what they show.
pub fn is_readable(text: &str) -> bool {
    let letters: Vec<char> = text.chars().filter(|letter| !letter.is_whitespace()).collect();
    let broken = letters.iter().filter(|letter| matches!(**letter, '\u{fffd}' | '\u{e000}'..='\u{f8ff}' | '\0'..='\u{1f}')).count();
    if broken * 3 > letters.len() {
        return false;
    }
    // In languages with Latin letters, about four of ten letters are vowels. For other languages there is no
    // such rule, and the models do not know all of them, so their text stays as it is.
    let latin: Vec<&char> = letters.iter().filter(|letter| letter.is_ascii_alphabetic()).collect();
    let vowels = latin.iter().filter(|letter| "aeiouyAEIOUY".contains(***letter)).count();
    latin.len() < 100 || latin.len() * 2 < letters.len() || vowels * 4 >= latin.len()
}

/// Pages where the text can only be seen, such as a scan. Not pages with text and pictures: reading the
/// pictures takes seconds, and good text could be replaced by a worse guess.
async fn pages_to_recognize(parser: &LiteParse, data: &[u8], read: &[ParsedPage]) -> Vec<u32> {
    use liteparse::stages::ComplexityReason::{AnnotationText, Garbled, InvisibleTextLayer, NoText, Scanned, VectorText};
    let pages = parser.is_complex(PdfInput::Bytes(data.to_vec())).await.unwrap_or_default();
    let only_seen = |page: &&liteparse::stages::PageComplexityStats| {
        let has = |reason| page.reasons.contains(&reason);
        let text = read.iter().find(|other| other.page_number == page.page_number).map_or("", |page| &page.text);
        has(Scanned)
            || has(AnnotationText)
            || (has(NoText) && page.image_block_count > 0)
            || (has(VectorText) && page.text_length < 100)
            || ((has(Garbled) || has(InvisibleTextLayer)) && !is_readable(text))
    };
    pages.iter().filter(only_seen).map(|page| page.page_number as u32).collect()
}

pub fn convert(data: Vec<u8>, report: Report) -> Outcome {
    if !data[..data.len().min(1024)].windows(5).any(|part| part == b"%PDF-") {
        return Err(DAMAGED.into());
    }
    prepare()?;
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|_| DAMAGED)?;
    let result = runtime.block_on(async {
        let quick = LiteParse::new(config(false));
        let mut result = quick.parse_input(PdfInput::Bytes(data.clone())).await?;
        let pages = pages_to_recognize(&quick, &data, &result.pages).await;
        if !pages.is_empty() {
            for page in recognize(&data, &pages, report).await? {
                if let Some(old) = result.pages.iter_mut().find(|old| old.page_number == page.page_number) {
                    *old = page;
                }
            }
        }
        Ok::<_, liteparse::LiteParseError>(result.pages.iter().map(|page| page.markdown.trim()).collect::<Vec<_>>().join("\n\n-----\n\n"))
    });
    match result {
        Ok(text) => Ok(plain_tables(&text)),
        Err(error) if error.to_string().contains("password") => Err("This file has a password. Save a copy without one first.".into()),
        // A second reader that forgives other mistakes in a file.
        Err(_) => anydoc::to_markdown_bytes(&data, anydoc::Format::Pdf).map_err(|_| DAMAGED.into()),
    }
}

async fn recognize(data: &[u8], pages: &[u32], report: Report<'_>) -> Result<Vec<ParsedPage>, liteparse::LiteParseError> {
    let recognizer = Arc::new(Recognizer { done: AtomicU32::new(0) });
    let numbers = pages.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let parser = LiteParse::new(LiteParseConfig { target_pages: Some(numbers), ..config(true) }).with_ocr_engine(recognizer.clone());
    let work = parser.parse_input(PdfInput::Bytes(data.to_vec()));
    tokio::pin!(work);
    let mut last = 0;
    loop {
        tokio::select! {
            result = &mut work => return Ok(result?.pages),
            () = tokio::time::sleep(std::time::Duration::from_millis(300)) => {
                let percent = (recognizer.done.load(Ordering::Relaxed) as usize * 100 / pages.len()).min(99) as u8;
                if percent > last {
                    last = percent;
                    report(percent);
                }
            }
        }
    }
}

pub fn convert_picture(data: Vec<u8>, report: Report) -> Outcome {
    let size = image::ImageReader::new(std::io::Cursor::new(&data)).with_guessed_format().ok().and_then(|picture| picture.into_dimensions().ok());
    let (width, height) = size.ok_or(DAMAGED)?;
    if u64::from(width) * u64::from(height) > 200_000_000 {
        return Err("This picture is too large to read.".into());
    }
    let page = liteparse::image_pdf::image_to_pdf(data, false).map_err(|_| DAMAGED)?;
    let text = convert(page, report)?;
    if text.trim().is_empty() { Err("No text was found in this picture.".into()) } else { Ok(text) }
}

/// Turn tables with merged cells from HTML, which the viewer hides, into Markdown. HTML that is part
/// of the text of a document looks different.
pub fn plain_tables(text: &str) -> String {
    static TABLE: OnceLock<Regex> = OnceLock::new();
    let table = TABLE.get_or_init(|| Regex::new(r"(?ms)^<table>\n<tr>\n.*?\n</table>$").expect("valid"));
    table.replace_all(text, |found: &regex::Captures| table_from_html(&found[0])).into_owned()
}

fn table_from_html(html: &str) -> String {
    static CELL: OnceLock<Regex> = OnceLock::new();
    let pattern = CELL.get_or_init(|| Regex::new(r"(?s)<(th|td)([^>]*)>(.*?)</(?:th|td)>").expect("valid"));
    let mut grid: Vec<Vec<Option<String>>> = Vec::new();
    for (row, line) in html.split("<tr>").skip(1).enumerate() {
        let mut column = 0;
        for cell in pattern.captures_iter(line) {
            let span = |name: &str| {
                let value = cell[2].split(&format!("{name}=\"")).nth(1).and_then(|rest| rest.split('"').next()?.parse().ok());
                value.unwrap_or(1usize).clamp(1, 1000)
            };
            let place = |grid: &mut Vec<Vec<Option<String>>>, row: usize, column: usize| {
                grid.resize_with(grid.len().max(row + 1), Vec::new);
                let length = grid[row].len().max(column + 1);
                grid[row].resize(length, None);
            };
            place(&mut grid, row, column);
            while grid[row][column].is_some() {
                column += 1;
                place(&mut grid, row, column);
            }
            let text = cell[3].replace("<br>", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
            let text = sheets::cell(&text);
            for down in 0..span("rowspan") {
                for right in 0..span("colspan") {
                    place(&mut grid, row + down, column + right);
                    // A heading counts for all its columns. A value is shown once, so nobody adds it up twice.
                    let shown = &cell[1] == "th" || (down, right) == (0, 0);
                    grid[row + down][column + right] = Some(if shown { text.clone() } else { String::new() });
                }
            }
        }
    }
    sheets::table(grid.into_iter().map(|row| row.into_iter().map(Option::unwrap_or_default).collect()))
}
