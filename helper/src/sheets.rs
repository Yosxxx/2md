//! Excel, OpenDocument sheets and CSV files, written straight to Markdown tables.
//!
//! Values stay exact: leading zeros, long numbers and the text "NA". Empty rows and columns are
//! dropped, and nothing that is hidden is left out without saying so.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use calamine::{Data, Reader, Sheet, SheetType, SheetVisible, Sheets, Xlsx};

use crate::convert::{DAMAGED, Outcome, Problem, TOO_LARGE};
use crate::office;

/// One line of text that cannot break the table it is in.
pub fn cell(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        // A tag would be hidden, and a bar would start a new column.
        let tag = letter == '<' && letters.peek().is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?'));
        if letter == '|' || tag {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

/// The first row that is not empty becomes the heading.
pub fn table(rows: impl Iterator<Item = Vec<String>>) -> String {
    let rows: Vec<_> = rows.filter(|row| row.iter().any(|cell| !cell.is_empty())).collect();
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut used = vec![false; width];
    for row in &rows {
        for (column, cell) in row.iter().enumerate() {
            used[column] |= !cell.is_empty();
        }
    }
    let columns: Vec<usize> = (0..width).filter(|column| used[*column]).collect();
    let mut out = String::new();
    for (number, row) in rows.iter().enumerate() {
        out.push('|');
        for column in &columns {
            out.push(' ');
            out.push_str(row.get(*column).map_or("", String::as_str));
            out.push_str(" |");
        }
        out.push('\n');
        if number == 0 {
            out.push('|');
            out.push_str(&" --- |".repeat(columns.len()));
            out.push('\n');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

pub fn workbook(data: Vec<u8>) -> Outcome {
    exact(&data).or_else(|problem| {
        // A second reader that forgives more. It leaves out what is hidden, so say so.
        match anydoc::to_markdown_bytes(&data, None) {
            Ok(text) if !text.trim().is_empty() => Ok(format!("{}\n\n[Hidden sheets, rows and columns are not shown.]", office::finish(text.trim()))),
            Err(anydoc::ConvertError::Encrypted) => Err("This file has a password. Save a copy without one first.".into()),
            Err(anydoc::ConvertError::ResourceLimit { .. }) => Err(TOO_LARGE.into()),
            _ => Err(problem),
        }
    })
}

fn exact(data: &[u8]) -> Outcome {
    let mut book = calamine::open_workbook_auto_from_rs(Cursor::new(data)).map_err(|_| DAMAGED)?;
    let sheets = book.sheets_metadata().to_vec();
    let mut parts = Vec::new();
    for sheet in sheets.iter().filter(|sheet| sheet.typ == SheetType::WorkSheet) {
        let styles = book.worksheet_style(&sheet.name).ok();
        let range = match (book.worksheet_range(&sheet.name), &mut book) {
            (Ok(range), _) => range,
            // A cell far away from the others, which would need a table of billions of cells.
            (Err(_), Sheets::Xlsx(book)) => {
                let table = table(far_apart(book, &sheet.name)?.into_iter());
                parts.push(titled(sheet, &table));
                continue;
            }
            (Err(error), _) => return Err(sheet_problem(error)),
        };
        let (top, left) = range.start().unwrap_or_default();
        let rows = range.rows().enumerate().map(|(row, cells)| {
            let value = |(column, value): (usize, &Data)| {
                if *value == Data::Empty {
                    return String::new();
                }
                let place = (top + row as u32, left + column as u32);
                let style = styles.as_ref().and_then(|styles| styles.get(place));
                let format = style.and_then(|style| style.number_format.as_ref()).map_or("", |format| &format.format_code);
                cell(&shown(value, format))
            };
            cells.iter().enumerate().map(value).collect()
        });
        let table = table(rows);
        parts.push(titled(sheet, &table));
    }
    parts.retain(|part| !part.is_empty());
    Ok(parts.join("\n\n"))
}

fn titled(sheet: &Sheet, table: &str) -> String {
    if table.is_empty() {
        return String::new();
    }
    let hidden = if sheet.visible == SheetVisible::Visible { "" } else { " (hidden)" };
    format!("## {}{hidden}\n\n{table}", cell(&sheet.name))
}

/// The rows and columns that have something in them.
fn far_apart(book: &mut Xlsx<Cursor<&[u8]>>, name: &str) -> Outcome<Vec<Vec<String>>> {
    const MAX_CELLS: usize = 20_000_000;
    let mut cells: BTreeMap<u32, Vec<(u32, String)>> = BTreeMap::new();
    let mut columns = BTreeSet::new();
    let mut reader = book.worksheet_cells_reader(name).map_err(|_| DAMAGED)?;
    while let Some(found) = reader.next_cell().map_err(|_| DAMAGED)? {
        let value = Data::from(found.get_value().clone());
        if value != Data::Empty {
            let (row, column) = found.get_position();
            columns.insert(column);
            cells.entry(row).or_default().push((column, cell(&shown(&value, ""))));
        }
    }
    if cells.len().saturating_mul(columns.len()) > MAX_CELLS {
        return Err(TOO_LARGE.into());
    }
    let place: BTreeMap<u32, usize> = columns.iter().enumerate().map(|(place, column)| (*column, place)).collect();
    let rows = cells.into_values().map(|row| {
        let mut line = vec![String::new(); place.len()];
        row.into_iter().for_each(|(column, value)| line[place[&column]] = value);
        line
    });
    Ok(rows.collect())
}

fn sheet_problem(error: calamine::Error) -> Problem {
    if format!("{error:?}").to_lowercase().contains("toolarge") { TOO_LARGE.into() } else { DAMAGED.into() }
}

fn shown(value: &Data, format: &str) -> String {
    match value {
        Data::Empty => String::new(),
        Data::String(text) => text.clone(),
        Data::Bool(yes) => if *yes { "TRUE" } else { "FALSE" }.into(),
        Data::Int(number) => with_format(*number as f64, &number.to_string(), format),
        Data::Float(number) => with_format(*number, &plain(*number), format),
        Data::DateTime(date) => {
            let serial = date.as_f64();
            if date.is_duration() {
                return duration(serial);
            }
            let Some(moment) = date.as_datetime() else { return plain(serial) };
            if (0.0..1.0).contains(&serial) {
                return moment.format("%H:%M:%S").to_string();
            }
            let text = moment.format("%Y-%m-%d %H:%M:%S").to_string();
            text.strip_suffix(" 00:00:00").unwrap_or(&text).to_string()
        }
        Data::DateTimeIso(text) => text.strip_suffix("T00:00:00").unwrap_or(text).replace('T', " "),
        Data::DurationIso(text) => text.clone(),
        Data::Error(error) => error.to_string(),
    }
}

fn duration(days: f64) -> String {
    let seconds = (days.abs() * 86_400.0).round() as u64;
    let sign = if days < 0.0 { "-" } else { "" };
    format!("{sign}{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// A number without an exponent. Fractions have the 15 digits that Excel shows: 3554.7 and
/// not 3554.7000000000003. Whole numbers keep every digit.
fn plain(number: f64) -> String {
    if !number.is_finite() {
        return String::new();
    }
    if number.abs() >= 1e21 {
        return format!("{number:e}");
    }
    if number.fract() == 0.0 {
        return format!("{}", number as i128);
    }
    format!("{}", format!("{number:.14e}").parse().unwrap_or(number))
}

/// Percentages, money and leading zeros, as people see them in Excel but never rounded.
fn with_format(number: f64, text: &str, format: &str) -> String {
    let sections = sections(format);
    let section = match sections.len() {
        0 => return text.into(),
        1 => &sections[0],
        2.. if number < 0.0 => &sections[1],
        3.. if number == 0.0 => &sections[2],
        _ => &sections[0],
    };
    let Some(first) = section.find(['0', '#', '?']) else { return text.into() };
    let digits: String = section.chars().filter(|letter| "0#?.,%".contains(*letter)).collect();
    if section.chars().all(|letter| letter == '0') && number >= 0.0 && number.fract() == 0.0 {
        return format!("{text:0>width$}", width = section.len());
    }
    let sign = if number < 0.0 { "-" } else { "" };
    if digits.contains('%') {
        return format!("{}%", plain(number * 100.0));
    }
    let money = |part: &str| part.chars().find(|letter| "$€£¥₹₩₽₺₫₴₦฿₱₪¢".contains(*letter));
    let last = section.rfind(['0', '#', '?']).unwrap_or(first);
    let (before, after) = (money(&section[..first]), money(&section[last..]));
    let (Some(symbol), false) = (before.or(after), text.contains('e')) else { return text.into() };
    let decimals = digits.split_once('.').map_or(0, |(_, part)| part.matches(['0', '#']).count());
    let (whole, part) = text.trim_start_matches('-').split_once('.').unwrap_or((text.trim_start_matches('-'), ""));
    let mut amount = if digits.contains(',') { grouped(whole) } else { whole.to_string() };
    if decimals > 0 || !part.is_empty() {
        amount.push('.');
        amount.push_str(&format!("{part:0<decimals$}"));
    }
    if before.is_some() { format!("{sign}{symbol}{amount}") } else { format!("{sign}{amount} {symbol}") }
}

fn grouped(whole: &str) -> String {
    let mut out = String::new();
    for (place, digit) in whole.chars().enumerate() {
        if place > 0 && (whole.len() - place) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The parts of a number format, for positive, negative and zero. Without colours, spacing and fixed
/// text, except the sign of a currency.
fn sections(format: &str) -> Vec<String> {
    if format.is_empty() || format.eq_ignore_ascii_case("general") || format == "@" {
        return Vec::new();
    }
    let mut out = vec![String::new()];
    let mut letters = format.chars();
    while let Some(letter) = letters.next() {
        let last = out.last_mut().expect("never empty");
        match letter {
            ';' => out.push(String::new()),
            '"' => last.extend(letters.by_ref().take_while(|letter| *letter != '"').filter(|letter| !"0#?.,%".contains(*letter))),
            // A space as wide as the next letter, or the next letter repeated.
            '_' | '*' => drop(letters.next()),
            '\\' => last.extend(letters.next().filter(|letter| !"0#?.,%".contains(*letter))),
            // [Red], or [$€-407] with a currency.
            '[' => {
                let inside: String = letters.by_ref().take_while(|letter| *letter != ']').collect();
                if let Some(currency) = inside.strip_prefix('$') {
                    last.push_str(currency.split('-').next().unwrap_or_default());
                }
            }
            _ => last.push(letter),
        }
    }
    out.iter().map(|section| section.trim().to_string()).collect()
}

/// The separator that splits the first lines into the most even columns.
fn delimiter(text: &str) -> u8 {
    let end = text.char_indices().nth(20_000).map_or(text.len(), |(place, _)| place);
    let sample: String = text[..end].lines().take(50).flat_map(|line| [line, "\n"]).collect();
    let mut best = (b',', 0.0, 0);
    for candidate in *b",;\t|" {
        let widths: Vec<usize> = records(&sample, candidate).map(|row| row.len()).collect();
        let Some(first) = widths.first().copied().filter(|width| *width > 1) else { continue };
        let even = widths.iter().filter(|width| **width == first).count() as f64 / widths.len() as f64;
        // The first of equals wins, so a comma wins a tie.
        if (even, first) > (best.1, best.2) {
            best = (candidate, even, first);
        }
    }
    best.0
}

fn records(text: &str, delimiter: u8) -> impl Iterator<Item = Vec<String>> {
    let reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delimiter).from_reader(Cursor::new(text.to_string()));
    reader.into_records().filter_map(Result::ok).map(|record| record.iter().map(cell).collect())
}

pub fn csv(text: &str) -> String {
    // Excel writes the separator on a line of its own in some countries.
    let first = text.lines().next().unwrap_or_default();
    match first.strip_prefix("sep=").map(str::as_bytes) {
        Some([separator]) => table(records(text[first.len()..].trim_start_matches(['\r', '\n']), *separator)),
        _ => table(records(text, delimiter(text))),
    }
}
