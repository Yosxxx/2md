//! Plain text: which encoding it has, and notebooks.

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, WINDOWS_1252};
use serde_json::Value;

use crate::convert::{DAMAGED, Outcome};

/// Plain letters in UTF-16 have a zero in every second byte.
fn utf16_without_mark(data: &[u8]) -> Option<&'static Encoding> {
    let start = &data[..data.len().min(4000)];
    let zeros = |from: usize| start.iter().skip(from).step_by(2).filter(|byte| **byte == 0).count();
    let (even, odd) = (zeros(0), zeros(1));
    if even.max(odd) * 5 > start.len() && even.min(odd) == 0 {
        return Some(if odd > 0 { UTF_16LE } else { UTF_16BE });
    }
    None
}

/// The encoding that this computer uses for old programs.
fn own_encoding() -> &'static Encoding {
    // SAFETY: takes nothing and only returns a number.
    let page = unsafe { windows_sys::Win32::Globalization::GetACP() };
    let label = match page {
        932 => "shift_jis",
        936 => "gbk",
        949 => "euc-kr",
        950 => "big5",
        874 => "windows-874",
        1250..=1258 => return Encoding::for_label(format!("windows-{page}").as_bytes()).unwrap_or(WINDOWS_1252),
        _ => return WINDOWS_1252,
    };
    Encoding::for_label(label.as_bytes()).unwrap_or(WINDOWS_1252)
}

fn encoding_of(data: &[u8]) -> &'static Encoding {
    if let Some(encoding) = utf16_without_mark(data) {
        return encoding;
    }
    // Single special letters between plain ones, as in "Café", are a Western or Central
    // European encoding. These look alike, and the one of this computer fits best.
    let runs = data.split(u8::is_ascii).filter(|run| !run.is_empty());
    let (mut single, mut all) = (0, 0);
    for run in runs {
        all += 1;
        single += usize::from(run.len() == 1);
    }
    if single * 2 >= all {
        return own_encoding();
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
    detector.feed(data, true);
    detector.guess(None, Utf8Detection::Allow)
}

pub fn decode(data: &[u8]) -> String {
    if let Some((encoding, length)) = Encoding::for_bom(data) {
        return encoding.decode_without_bom_handling(&data[length..]).0.into_owned();
    }
    match std::str::from_utf8(data) {
        // Letters of UTF-16 are valid UTF-8 too, with zeros between them.
        Ok(text) if !text.contains('\0') => text.to_string(),
        _ => encoding_of(data).decode_without_bom_handling(data).0.into_owned(),
    }
}

/// A web page can name its encoding itself.
pub fn decode_html(data: &[u8]) -> String {
    if Encoding::for_bom(data).is_none() && std::str::from_utf8(data).is_err() {
        let start = String::from_utf8_lossy(&data[..data.len().min(2048)]).to_lowercase();
        let named = start.split("charset=").nth(1).map(|rest| {
            rest.trim_start_matches(['"', '\'', ' ']).split(['"', '\'', ' ', ';', '>', '/']).next().unwrap_or_default().to_string()
        });
        if let Some(encoding) = named.and_then(|label| Encoding::for_label(label.as_bytes())) {
            return encoding.decode_without_bom_handling(data).0.into_owned();
        }
    }
    decode(data)
}

pub fn looks_like_text(data: &[u8]) -> bool {
    let start = &data[..data.len().min(8000)];
    let control = |byte: &&u8| **byte < 32 && !matches!(**byte, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b);
    (!start.contains(&0) || utf16_without_mark(data).is_some() || Encoding::for_bom(data).is_some())
        && start.iter().filter(control).count() * 100 <= start.len() * if start.contains(&0) { 100 } else { 1 }
}

/// A fence that is longer than any row of backticks inside the text.
pub fn code_block(language: &str, code: &str) -> String {
    let longest = code.split(|letter| letter != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{}\n{fence}", code.trim_end_matches('\n'))
}

/// Notes and code of a Jupyter notebook, without results.
pub fn notebook(text: &str) -> Outcome {
    let book: Value = serde_json::from_str(text).map_err(|_| DAMAGED)?;
    let language = book.pointer("/metadata/language_info/name").or_else(|| book.pointer("/metadata/kernelspec/language"));
    let language = language.and_then(Value::as_str).unwrap_or("python");
    let old_layout = book.pointer("/worksheets/0/cells");
    let cells = book.get("cells").or(old_layout).and_then(Value::as_array).ok_or(DAMAGED)?;
    let parts = cells.iter().filter_map(|cell| {
        let source = match cell.get("source").or_else(|| cell.get("input"))? {
            Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<String>(),
            Value::String(text) => text.clone(),
            _ => return None,
        };
        if source.trim().is_empty() {
            return None;
        }
        Some(match cell.get("cell_type").and_then(Value::as_str) {
            Some("code") => code_block(language, &source),
            Some("raw") => code_block("", &source),
            _ => source,
        })
    });
    Ok(parts.collect::<Vec<_>>().join("\n\n"))
}
