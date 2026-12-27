//! What every version must keep doing. The files are in tests/files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use crate::access::{check_allowed, parse_location, places};
use crate::archive::pack;
use crate::convert::{Outcome, convert_file};
use crate::search::{find_files, find_within};
use crate::server::{DocumentReader, PART_SIZE};
use crate::{batch, pdf, sheets, text};

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("files").join(name)
}

fn convert(path: &Path) -> Outcome {
    convert_file(path, &|_| ())
}

fn problem(path: &Path) -> String {
    convert(path).expect_err("should be refused").0
}

/// A folder with one file of each main type.
fn docs() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    for name in ["word.docx", "report.pdf", "book.xlsx", "slides.pptx"] {
        fs::copy(sample(name), folder.path().join(name)).unwrap();
    }
    folder
}

fn file(folder: &TempDir, name: &str, data: impl AsRef<[u8]>) -> PathBuf {
    let path = folder.path().join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, data).unwrap();
    path
}

fn junction(link: &Path, target: &Path) {
    let done = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
    assert!(done.status.success());
}

/// One page for each list of (x, y, size, text). Words are placed apart without a space between them, as
/// many real PDFs do.
fn make_pdf(pages: &[&[(i32, i32, i32, &str)]]) -> Vec<u8> {
    let kids: Vec<String> = (0..pages.len()).map(|number| format!("{} 0 R", 4 + 2 * number)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for (number, page) in pages.iter().enumerate() {
        let line = |(x, y, size, text): &(i32, i32, i32, &str)| {
            format!("BT /F1 {size} Tf {x} {y} Td [({})] TJ ET", text.split_whitespace().collect::<Vec<_>>().join(") -250 ("))
        };
        let stream = page.iter().map(line).collect::<Vec<_>>().join("\n");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>",
            5 + 2 * number
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()));
    }
    let (mut out, mut offsets) = (String::from("%PDF-1.4\n"), Vec::new());
    for (number, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", number + 1));
    }
    let start = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    offsets.iter().for_each(|offset| out.push_str(&format!("{offset:010} 00000 n \n")));
    out.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", objects.len() + 1));
    out.into_bytes()
}

const SENTENCE: &str = "The new schedule would reduce waiting times for most visitors this year.";
const PROSE: &[(i32, i32, i32, &str)] = &[(72, 720, 16, "Background"), (72, 690, 9, SENTENCE), (72, 679, 9, "It also keeps the cost low.")];
const TABLE: &[(i32, i32, i32, &str)] = &[
    (72, 720, 9, "Region"), (222, 720, 9, "Sales"), (372, 720, 9, "Growth"),
    (72, 700, 9, "North"), (222, 700, 9, "007"), (372, 700, 9, "5.1%"),
    (72, 680, 9, "South"), (222, 680, 9, "395"), (372, 680, 9, "2.2%"),
];

// PDFs and pictures

#[test]
fn words_stay_apart_when_another_page_has_a_table() {
    let folder = docs();
    let text = convert(&file(&folder, "a.pdf", make_pdf(&[PROSE, TABLE]))).unwrap();
    assert!(text.contains(&format!("{SENTENCE} It also keeps the cost low.")) && text.contains("# Background\n"), "{text}");
    assert!(text.contains("| Region | Sales | Growth |") && text.contains("| North | 007 | 5.1% |"), "{text}");
}

#[test]
fn lines_that_repeat_on_every_page_are_kept() {
    // It could be the only place with the number of an invoice.
    let page: Vec<_> = [(72, 770, 9, "Invoice 4711")].iter().chain(PROSE).copied().collect();
    let text = convert(&file(&docs(), "a.pdf", make_pdf(&[&page, &page, &page]))).unwrap();
    assert_eq!(text.matches("Invoice 4711").count(), 3);
}

#[test]
fn more_pages_than_the_usual_limit() {
    let words: Vec<String> = (1..=1101).map(|number| format!("Page number {number}")).collect();
    let pages: Vec<Vec<_>> = words.iter().map(|text| vec![(72, 720, 18, text.as_str())]).collect();
    let pages: Vec<&[_]> = pages.iter().map(Vec::as_slice).collect();
    assert!(convert(&file(&docs(), "a.pdf", make_pdf(&pages))).unwrap().contains("Page number 1101"));
}

#[test]
fn tables_with_merged_headings_become_markdown() {
    let text = "Before\n\n<table>\n<tr>\n<th rowspan=\"2\">Region</th>\n<th colspan=\"2\">2026</th>\n</tr>\n<tr>\n<th>Q1</th>\n<th>Q2</th>\n</tr>\n\
                <tr>\n<td>A|B &lt;x&gt;</td>\n<td colspan=\"2\">007</td>\n</tr>\n</table>\n\nAfter <td>";
    let wanted = "Before\n\n| Region | 2026 | 2026 |\n| --- | --- | --- |\n| Region | Q1 | Q2 |\n| A\\|B \\<x> | 007 |  |\n\nAfter <td>";
    assert_eq!(pdf::plain_tables(text), wanted);
}

#[test]
fn scans_and_pictures_are_read() {
    let text = convert(&sample("scan.pdf")).unwrap();
    for words in ["Yearly Report", "The committee reviewed every proposal in detail", "9.99"] {
        assert!(text.contains(words), "{text}");
    }
    let white = image::RgbImage::from_pixel(300, 200, image::Rgb([255; 3]));
    let folder = docs();
    white.save(folder.path().join("empty.png")).unwrap();
    assert!(problem(&folder.path().join("empty.png")).contains("No text"));
    assert!(problem(&file(&folder, "broken.jpg", b"\xff\xd8 not a picture")).contains("damaged"));
}

#[test]
fn a_page_without_text_says_so() {
    assert!(problem(&file(&docs(), "a.pdf", make_pdf(&[&[]]))).contains("No text"));
}

// Word, slides and others

#[test]
fn word() {
    let text = convert(&sample("word.docx")).unwrap();
    for part in [
        "# Annual Report", "**boldword** and *italicword* and ~~strikeword~~", "Line one\\\nLine two", "\\<div> tag and 2 * 3 * 4 and snake_case_name",
        "1\\. typed by hand", "- Fruit\n  - Apple\n    - Granny\n- Bread", "1. First\n2. Second", "| Pen\\|Ink | 007 | 1.50 |", "|  | R2C1 | R2C2 |",
        "Tracked addedword", "Insidebox text",
    ] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
    assert!(!text.contains("deletedword"));
    let text = convert(&sample("notes.docx")).unwrap();
    for part in ["[^1]: At sea level only.", "[the site](https://a.com/x)", "\\frac{a}{b}", "```\nif x:\n    y = 1\n```", "> Quoted words", "5. five\n6. six"] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
}

#[test]
fn slides() {
    let text = convert(&sample("slides.pptx")).unwrap();
    for part in [
        "<!-- Slide 1 -->\n\n## Quarter Results", "- Sales up", "- Oslo", "**boldpoint** and [linkpoint](https://a.com/x)", "Speaker secret",
        "<!-- Slide 2 -->", "| A\\|B | 007 |", "| Jan | 11 |", "Upperbox\n\nLowerbox\n\nGroupedbox",
    ] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
}

#[test]
fn other_programs() {
    for name in ["notes.odt", "notes.rtf", "notes.epub"] {
        assert!(convert(&sample(name)).unwrap().contains("Water boils"), "{name}");
    }
}

// Sheets

#[test]
fn excel_keeps_values_exact() {
    let wanted = "## Data\n\n| Sales 2026 |  |  |  |  |  |  |\n| --- | --- | --- | --- | --- | --- | --- |\n| Code | Name | Share | Price | Day |  |  |\n\
                  | 007 | A\\|B | 12.5% | $1,234.50 | 2026-03-04 |  |  |\n| 12345678901234567 | NA | 50% | $2.00 | 2026-03-05 14:30:00 |  |  |\n\
                  |  |  |  |  |  | Second | Tbl |\n|  |  |  |  |  | x | y |\n\n## Hid (hidden)\n\n| hiddenvalue |\n| --- |\n| v |";
    assert_eq!(convert(&sample("book.xlsx")).unwrap(), wanted);
}

#[test]
fn csv_separators() {
    for (content, row) in [
        ("a,b\n1,2", "| 1 | 2 |"), ("a;b\n1,5;2", "| 1,5 | 2 |"), ("a\tb\n1\t2", "| 1 | 2 |"), ("a|b\n1|2", "| 1 | 2 |"),
        ("sep=;\na;b\n1;2", "| 1 | 2 |"), ("sep=,\r\na,b\r\n0812,NA", "| 0812 | NA |"), ("a,b\n\"x\ny\",\"<b>\"", "| x y | \\<b> |"),
        ("\u{feff}a,b\n\"say \"\"hi\"\"\",2", "| say \"hi\" | 2 |"),
    ] {
        assert!(sheets::csv(&text::decode(content.as_bytes())).contains(row), "{content}");
    }
    assert!(sheets::csv("sep=;\na;b").starts_with("| a | b |"));
}

// Text

#[test]
fn text_encodings() {
    let words = format!("{}Then a café, a naïve résumé and a señor from Zürich.", "Plain words first. ".repeat(5000));
    let utf16 = |bytes: fn(u16) -> [u8; 2]| words.encode_utf16().flat_map(bytes).collect::<Vec<u8>>();
    let western = encoding_rs::WINDOWS_1252.encode(&words).0.into_owned();
    let marked = [b"\xef\xbb\xbf".as_slice(), words.as_bytes()].concat();
    for data in [words.clone().into_bytes(), marked, utf16(u16::to_le_bytes), utf16(u16::to_be_bytes), [b"\xff\xfe".to_vec(), utf16(u16::to_le_bytes)].concat(), western] {
        assert_eq!(text::decode(&data), words);
    }
    for (words, label) in [("Café", "windows-1252"), ("21.5°C,£3", "windows-1252"), ("名前と住所を書いてください", "shift_jis"), ("Привет, как дела сегодня?", "windows-1251")] {
        let data = encoding_rs::Encoding::for_label(label.as_bytes()).unwrap().encode(words).0.into_owned();
        assert_eq!(text::decode(&data), words);
    }
    assert_eq!(convert(&file(&docs(), "party.txt", "Emoji 😀 body 👨‍👩‍👧")).unwrap(), "Emoji 😀 body 👨‍👩‍👧");
}

#[test]
fn notebooks() {
    let book = r##"{"cells": [{"cell_type": "markdown", "source": ["# Title\n", "Text"]}, {"cell_type": "code", "source": "a = '```'"}], "metadata": {}}"##;
    assert_eq!(convert(&file(&docs(), "a.ipynb", book)).unwrap(), "# Title\nText\n\n````python\na = '```'\n````");
}

#[test]
fn web_pages() {
    let folder = docs();
    let page = "<html><head><title>T</title><style>p{color:red}</style></head><body><script>var a</script><h1>One</h1><p>a <b>bold</b> <a href='https://a.com/x'>link</a></p>\
                <ul><li>a<ul><li>b</li></ul></li></ul><table><tr><th>A</th><th>B</th></tr><tr><td>x|y</td><td>007</td></tr></table></body></html>";
    let text = convert(&file(&folder, "a.html", page)).unwrap();
    for part in ["# One", "a **bold** [link](https://a.com/x)", "x\\|y", "007"] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
    assert!(!text.contains("color:red") && !text.contains("var a"), "{text}");
}

// Files that cannot be read

#[test]
fn problems_are_told_in_plain_words() {
    let folder = docs();
    assert!(problem(folder.path()).contains("This is a folder"));
    assert!(problem(&folder.path().join("nope.pdf")).contains("File not found"));
    assert!(problem(&file(&folder, "empty.pdf", "")).contains("empty"));
    assert!(problem(&file(&folder, "song.mp3", "x")).contains("Audio"));
    assert!(problem(&file(&folder, "program.exe", [b"MZ".as_slice(), &(0..=255).collect::<Vec<u8>>()].concat())).contains(".exe files are not supported"));
    let rubbish = b"\x00\x01\x02 not a document \xff\xfe".repeat(50);
    for name in ["pdf", "docx", "xlsx", "xls", "pptx", "doc", "ppt", "rtf", "odt", "ods", "epub", "msg", "zip", "png"] {
        assert!(problem(&file(&folder, &format!("broken.{name}"), &rubbish)).contains("damaged"), "{name}");
    }
}

#[test]
fn zip_files() {
    let folder = docs();
    let word = fs::read(sample("word.docx")).unwrap();
    let inner = pack([("deep.txt", b"deep words".as_slice())].into_iter()).unwrap();
    let mixed = pack([("a/word.docx", word.as_slice()), ("app.exe", b"MZ\0\0\x01".as_slice()), ("inner.zip", inner.as_slice())].into_iter()).unwrap();
    let text = convert(&file(&folder, "mixed.zip", mixed)).unwrap();
    for part in ["`mixed.zip`", "## File: a/word.docx", "Annual Report", "deep words", "[Not converted: app.exe]"] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
    assert!(!text.contains(&*folder.path().to_string_lossy()));
    let useless = pack([("app.exe", b"MZ\0\0\x01".as_slice())].into_iter()).unwrap();
    assert!(problem(&file(&folder, "bad.zip", useless)).contains("Nothing in this zip"));
}

#[test]
fn small_files_that_unpack_to_something_huge() {
    use std::io::Write;
    let folder = docs();
    for name in ["bomb.zip", "bomb.docx", "bomb.xlsx", "bomb.pptx", "bomb.epub"] {
        let mut archive = zip::ZipWriter::new(fs::File::create(folder.path().join(name)).unwrap());
        archive.start_file("extra.xml", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(&vec![b'A'; 60 << 20]).unwrap();
        archive.finish().unwrap();
        assert!(problem(&folder.path().join(name)).contains("too large"), "{name}");
    }
}

#[test]
fn very_long_paths() {
    let folder = docs();
    let mut deep = PathBuf::from(format!(r"\\?\{}", folder.path().display()));
    while deep.as_os_str().len() < 300 {
        deep.push("long folder name ".repeat(3).trim());
    }
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("deep.txt"), "found it").unwrap();
    let shown = crate::access::display(&deep.join("deep.txt"));
    assert_eq!(convert(Path::new(&shown)).unwrap(), "found it");
    let text = find_files(&[folder.path().into(), folder.path().join("gone")], "deep");
    assert!(text.contains(&shown) && text.contains("could not be opened") && text.contains("gone"), "{text}");
    assert_eq!(batch::expand(&[folder.path().to_string_lossy().into()]).unwrap().len(), 5);
}

// What AI apps may read

#[test]
fn private_places_are_refused_whether_they_exist_or_not() {
    let folder = docs();
    let folders = [folder.path().to_path_buf()];
    for name in [
        ".ssh/id.txt", ".env", "AppData/Local/a.txt", "appdata/Roaming/a.txt", "$Recycle.Bin/a.txt", "sub/.git/config", "Windows/a.txt", "Program Files/a.txt",
        "ProgramData/a.txt",
    ] {
        let path = folder.path().join(name);
        let before = check_allowed(&path, &folders).unwrap_err();
        file(&folder, name, "secret");
        assert_eq!(check_allowed(&path, &folders).unwrap_err(), before, "{name}");
        assert!(before.0.contains("cannot be read by AI apps"));
    }
}

#[test]
fn other_ways_to_a_private_place_are_refused() {
    let folder = docs();
    let folders = [folder.path().to_path_buf()];
    file(&folder, "AppData/a.txt", "secret");
    file(&folder, "notes.txt", "fine");
    junction(&folder.path().join("link"), &folder.path().join("AppData"));
    let root = folder.path().display();
    for name in [
        "AppData./a.txt", "AppData /a.txt", "APPDATA/a.txt", "sub/../AppData/a.txt", "AppData::$INDEX_ALLOCATION/a.txt", "AppData:$I30:$INDEX_ALLOCATION/a.txt",
        "notes.txt:hidden", "link/a.txt", "../outside.txt",
    ] {
        assert!(check_allowed(Path::new(&format!("{root}\\{name}")), &folders).is_err(), "{name}");
    }
    assert!(check_allowed(Path::new(&format!(r"\\?\{root}\AppData\a.txt")), &folders).is_err());
    // The short name of ".ssh", on drives that have short names.
    file(&folder, ".ssh/a.txt", "secret");
    let short = folder.path().join("SSH~1").join("a.txt");
    assert!(!short.exists() || check_allowed(&short, &folders).is_err());
    for path in [r"\\server\share\a.pdf", r"\\?\UNC\server\share\a.pdf", r"\\.\pipe\x", r"\\localhost\c$\a.txt", "NUL", r"\\.\C:\a.txt"] {
        assert!(check_allowed(Path::new(path), &folders).is_err(), "{path}");
    }
    let upper = folder.path().join("NOTES.TXT").to_string_lossy().to_uppercase().replace('\\', "/");
    assert!(check_allowed(Path::new(&upper), &folders).is_ok());
}

#[test]
fn only_files_on_this_computer() {
    let wanted = PathBuf::from(r"C:\Users\me\my report 100% é.pdf");
    for link in ["file:///C:/Users/me/my%20report%20100%25%20%C3%A9.pdf", "file://localhost/C:/Users/me/my%20report%20100%25%20%C3%A9.pdf", r#" "C:\Users\me\my report 100% é.pdf" "#] {
        assert_eq!(parse_location(link).unwrap(), wanted);
    }
    for bad in ["https://example.com/a.pdf", "data:text/plain,hi", "file://server/a.pdf", "a.pdf", "  ", "C:a.pdf", "\\a.pdf", "file:///C:/a%00.txt", "file:///C:/%ff"] {
        assert!(parse_location(bad).is_err(), "{bad}");
    }
}

#[test]
fn searching() {
    let folder = docs();
    let folders = [folder.path().to_path_buf()];
    for name in ["app.exe", "~$word.docx", ".hidden.txt", ".git/a.txt", "node_modules/a.txt", "AppData/a.txt", "2026/Invoice March.pdf", "2026/Invoice April.pdf"] {
        file(&folder, name, "x");
    }
    junction(&folder.path().join("circle"), folder.path());
    let count = |name: &str| find_files(&folders, name).lines().filter(|line| line.contains(" (changed ")).count();
    assert_eq!((count(""), count("march INVOICE"), count("*.pdf"), count("REP*"), count("?ord.docx"), count("*")), (6, 1, 3, 1, 1, 6));
    assert!(find_files(&folders, "nothing").contains("No documents match \"nothing\""));
    for number in 0..60 {
        file(&folder, &format!("note {number}.txt"), "x");
    }
    assert!(count("note") == 50 && find_files(&folders, "note").contains("60 documents match"));
    assert!(find_within(&folders, "", Duration::ZERO).contains("took too long"));
}

#[test]
fn long_documents_come_in_parts() {
    // Only this test sets the home folder, and the others do not look at it.
    let folder = docs();
    // SAFETY: no other test reads or writes variables of the environment.
    unsafe { std::env::set_var("TWOMD_HOME", folder.path()) };
    assert_eq!(places(), [folder.path().to_path_buf()]);
    let text: String = (0..12_000).map(|number| format!("line é {number}\n")).collect();
    let path = file(&folder, "long.txt", &text);
    let (reader, path) = (DocumentReader::default(), path.to_string_lossy().into_owned());
    let (mut all, mut offset) = (String::new(), 0);
    loop {
        let part = reader.read(&path, offset).unwrap();
        let Some((body, note)) = part.split_once("\n\n[Showing characters") else {
            all.push_str(&part);
            break;
        };
        assert!(body.chars().count() <= PART_SIZE);
        all.push_str(body);
        offset = note.split("offset=").nth(1).unwrap().split('.').next().unwrap().parse().unwrap();
    }
    assert_eq!(all, text.trim_end());
    for offset in [-1, all.chars().count() as i64, i64::MAX] {
        assert!(reader.read(&path, offset).unwrap_err().0.contains("offset must be between"));
    }
    fs::write(&path, "new ".repeat(30_001)).unwrap();
    assert!(reader.read(&path, PART_SIZE as i64).unwrap_err().0.contains("has changed"));
    assert!(reader.read(&path, 0).unwrap().starts_with("new "));
}

#[test]
fn only_unreadable_text_is_recognized_again() {
    let good = "The committee reviewed every proposal in detail and concluded that the new schedule would reduce waiting times for most visitors while keeping the cost low.";
    let cipher: String = good.chars().map(|letter| if letter.is_ascii_lowercase() { char::from(b'a' + (letter as u8 - b'a' + 9) % 26) } else { letter }).collect();
    assert!(pdf::is_readable(good) && !pdf::is_readable(&cipher), "{cipher}");
    assert!(pdf::is_readable("차세대 비대체 토큰 해킹 방지 기술 스마트 데이터") && !pdf::is_readable("\u{fffd}\u{fffd}\u{fffd} a \u{f061}\u{f062}"));
    assert!(pdf::is_readable("") && pdf::is_readable("XJ-900 PWR BGN 123"));
}

#[test]
fn far_too_many_levels_in_a_page() {
    let start = std::time::Instant::now();
    for (open, close, count) in [("<div>", "</div>", 50_000), ("<b>", "</b>", 50_000), ("<ul><li>", "</li></ul>", 30_000), ("<table><tr><td>", "</td></tr></table>", 20_000)] {
        let page = format!("{}deep words{}", open.repeat(count), close.repeat(count));
        assert!(convert(&file(&docs(), "a.html", page)).unwrap().contains("deep words"), "{open}");
    }
    assert!(start.elapsed() < Duration::from_secs(30), "{:?}", start.elapsed());
}

#[test]
fn files_with_the_wrong_name() {
    let folder = docs();
    let word = fs::read(sample("word.docx")).unwrap();
    for name in ["a.pdf", "a.xlsx", "a.doc", "a.unknown", "a"] {
        assert!(convert(&file(&folder, name, &word)).unwrap().contains("Annual Report"), "{name}");
    }
    assert!(convert(&file(&folder, "b.docx", fs::read(sample("report.pdf")).unwrap())).unwrap().contains("Yearly Report"));
    // Many programs save a web page or a table of text and call it Excel.
    let page = "<html><table><tr><td>Code</td><td>B</td></tr><tr><td>007</td><td>x</td></tr></table></html>";
    assert!(convert(&file(&folder, "c.xls", page)).unwrap().contains("| 007 | x |"));
    assert!(convert(&file(&folder, "d.xls", "Name\tCode\nAnna\t007\n")).unwrap().contains("| Anna | 007 |"));
}

/// Black bars on white are enough: only the place of the pages in the file matters here.
#[test]
fn every_page_of_a_tiff_file() {
    let page = |next: u32, start: u32| {
        // A picture of one white dot, with where the next page starts.
        let mut entries = Vec::new();
        for (tag, kind, count, value) in [(256u16, 3u16, 1u32, 1u32), (257, 3, 1, 1), (258, 3, 1, 8), (259, 3, 1, 1), (262, 3, 1, 1), (273, 4, 1, start), (277, 3, 1, 1), (278, 3, 1, 1), (279, 4, 1, 1)] {
            entries.extend([&tag.to_le_bytes()[..], &kind.to_le_bytes(), &count.to_le_bytes(), &value.to_le_bytes()].concat());
        }
        [&9u16.to_le_bytes()[..], &entries, &next.to_le_bytes(), &[255u8, 0]].concat()
    };
    let size = page(0, 0).len() as u32;
    let data = [b"II*\0".as_slice(), &8u32.to_le_bytes(), &page(8 + size, 8 + size - 2), &page(0, 8 + 2 * size - 2)].concat();
    assert_eq!(pdf::tiff_pages(&data).unwrap(), [8, 8 + size]);
    // A file that says the first page comes after the last one must not go on forever.
    let circle = [b"II*\0".as_slice(), &8u32.to_le_bytes(), &page(8, 8 + size - 2)].concat();
    assert_eq!(pdf::tiff_pages(&circle).unwrap(), [8]);
}

#[test]
fn a_cell_far_away_does_not_hide_the_rest() {
    let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>7</v></c></row><row r="1048576"><c r="XFD1048576"><v>8</v></c></row></sheetData></worksheet>"#;
    let folder = docs();
    let mut parts = crate::archive::unpack(&fs::read(sample("book.xlsx")).unwrap(), |_| true).unwrap();
    parts.iter_mut().find(|(name, _)| name == "xl/worksheets/sheet1.xml").unwrap().1 = sheet.into();
    let data = pack(parts.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice()))).unwrap();
    assert!(convert(&file(&folder, "far.xlsx", data)).unwrap().starts_with("## Data\n\n| 7 |  |\n| --- | --- |\n|  | 8 |"));
}
