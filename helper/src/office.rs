//! Word, PowerPoint, OpenDocument, RTF and EPUB, read with anydoc.
//!
//! anydoc reads the documents well, so this only prepares the files where it misses something.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

use anydoc::{ConvertError, Format};
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use regex::Regex;

use crate::archive::{pack, unpack};
use crate::convert::{DAMAGED, Outcome, Problem, TOO_LARGE};

fn problem(error: &ConvertError) -> Problem {
    match error {
        ConvertError::Encrypted => "This file has a password. Save a copy without one first.".into(),
        ConvertError::ResourceLimit { .. } => TOO_LARGE.into(),
        _ => DAMAGED.into(),
    }
}

/// `kind` is the ending of the file name. What is inside counts more: people rename files.
pub fn other(data: &[u8], kind: &str) -> Outcome {
    let format = Format::from_bytes(data).or_else(|| Format::from_extension(kind)).ok_or(DAMAGED)?;
    if matches!(format, Format::Excel | Format::Ods) {
        return crate::sheets::workbook(data.to_vec());
    }
    let text = anydoc::to_markdown_bytes(data, format).map_err(|error| problem(&error))?;
    let authors = if format == Format::Epub { authors(data) } else { None };
    Ok(finish(&authors.map_or(text.clone(), |authors| format!("**Author:** {authors}\n\n{text}"))))
}

/// Who wrote a book.
fn authors(data: &[u8]) -> Option<String> {
    let parts = unpack(data, |name| name.to_lowercase().ends_with(".opf")).ok()?;
    let source = String::from_utf8_lossy(&parts.first()?.1).into_owned();
    let names = Regex::new(r"(?s)<dc:creator\b[^>]*>(.*?)</dc:creator>").ok()?;
    let names: Vec<String> = names
        .captures_iter(&source)
        .map(|found| found[1].replace("&amp;", "&").replace("&lt;", "\\<").split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|name| !name.is_empty())
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn is_item(line: &str) -> bool {
    let line = line.trim_start();
    let number = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    line.starts_with("- ") || (number.len() < line.len() && number.starts_with(". "))
}

fn is_row(line: &str) -> bool {
    line.starts_with('|') && line.ends_with('|')
}

/// Leaves out what only costs an AI time: marks for links inside the document, and headings of tables
/// that are empty.
pub fn finish(text: &str) -> String {
    static LINK: OnceLock<Regex> = OnceLock::new();
    static MARK: OnceLock<Regex> = OnceLock::new();
    let link = LINK.get_or_init(|| Regex::new(r"\[((?:[^\[\]\\]|\\.)*)\]\(#[^)\s]*\)").expect("valid"));
    let mark = MARK.get_or_init(|| Regex::new(r#"<a id="[^"]*"></a>"#).expect("valid"));
    let mut out: Vec<String> = Vec::new();
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        if code {
            out.push(line.into());
            continue;
        }
        let line = if line.contains("](#") { link.replace_all(line, "$1") } else { line.into() };
        let line = if line.contains("<a id=") { mark.replace_all(&line, "").into_owned() } else { line.into_owned() };
        // Lists without empty lines between their items.
        let count = out.len();
        if count > 1 && out[count - 1].is_empty() && is_item(&line) && is_item(&out[count - 2]) {
            out.pop();
        }
        // An empty heading and its line of dashes: the first real row takes their place.
        if is_row(&line) && out.len() > 1 && is_row(&out[out.len() - 2]) {
            let (dashes, heading) = (&out[out.len() - 1], &out[out.len() - 2]);
            let first = out.len() == 2 || !is_row(&out[out.len() - 3]);
            if first && heading.chars().all(|letter| "| ".contains(letter)) && !dashes.is_empty() && dashes.chars().all(|letter| "|- ".contains(letter)) {
                let place = out.len() - 2;
                out[place] = line;
                continue;
            }
        }
        out.push(line);
    }
    out.join("\n")
}

type Parts = Vec<(String, Vec<u8>)>;

fn is_picture(name: &str) -> bool {
    name.contains("/media/") || name.contains("/embeddings/")
}

fn text_of<'a>(parts: &'a Parts, name: &str) -> Option<&'a str> {
    parts.iter().find(|(part, _)| part.eq_ignore_ascii_case(name)).and_then(|(_, bytes)| std::str::from_utf8(bytes).ok())
}

pub fn word(data: Vec<u8>) -> Outcome {
    if data.starts_with(b"PK") {
        // If a change went wrong, the untouched file still works.
        if let Some(text) = prepare_word(&data).and_then(|changed| anydoc::to_markdown_bytes(&changed, Format::Docx).ok()) {
            return Ok(finish(&text));
        }
    }
    other(&data, "docx")
}

/// The file with everything changed that anydoc does not read well. None when nothing had to be changed.
fn prepare_word(data: &[u8]) -> Option<Vec<u8>> {
    let mut parts = unpack(data, |name| !name.contains("/embeddings/")).ok()?;
    let mut changed = false;
    for (name, bytes) in &mut parts {
        let name = name.to_lowercase();
        let body = name.starts_with("word/") && name.ends_with(".xml") && ["document", "footnotes", "endnotes"].iter().any(|part| name.contains(part));
        let Some(source) = std::str::from_utf8(bytes).ok().filter(|_| body) else { continue };
        let mut text = source.to_string();
        if let Some(better) = unwrap_rows(&text) {
            text = better;
        }
        text = describe_pictures(&letters_of_symbol_fonts(&text), "docPr");
        if text != source {
            *bytes = text.into_bytes();
            changed = true;
        }
    }
    changed |= nest_lists(&mut parts).is_some();
    if changed { pack(parts.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice()))).ok() } else { None }
}

/// Rows and cells of a table can be wrapped, for example in a control to repeat a row. Then they would
/// be missing, so take the wrapping away.
fn unwrap_rows(source: &str) -> Option<String> {
    if !["<w:sdt", "<w:customXml", "<w:ins", "<w:smartTag"].iter().any(|tag| source.contains(tag)) {
        return None;
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().check_end_names = false;
    // For each open tag: its name, and whether it is left out.
    let mut open: Vec<(Vec<u8>, bool)> = Vec::new();
    let (mut out, mut skip) = (String::with_capacity(source.len()), None::<usize>);
    loop {
        let before = reader.buffer_position() as usize;
        let event = reader.read_event().ok()?;
        let after = reader.buffer_position() as usize;
        let slice = &source[before..after];
        let in_table = |open: &[(Vec<u8>, bool)]| open.iter().rev().find(|(_, left_out)| !left_out).is_some_and(|(name, _)| name == b"tbl" || name == b"tr");
        match event {
            Event::Start(tag) => {
                let name = tag.local_name().as_ref().to_vec();
                let wrapping = matches!(name.as_slice(), b"sdt" | b"sdtContent" | b"customXml" | b"smartTag") && in_table(&open);
                let settings = matches!(name.as_slice(), b"sdtPr" | b"sdtEndPr" | b"customXmlPr" | b"smartTagPr") && in_table(&open);
                if settings && skip.is_none() {
                    skip = Some(open.len());
                }
                if skip.is_none() && !wrapping {
                    out.push_str(slice);
                }
                open.push((name, wrapping || settings));
            }
            Event::End(_) => {
                let (_, left_out) = open.pop()?;
                if skip.is_none() && !left_out {
                    out.push_str(slice);
                }
                if skip == Some(open.len()) {
                    skip = None;
                }
            }
            Event::Eof => break,
            _ => {
                if skip.is_none() {
                    out.push_str(slice);
                }
            }
        }
    }
    Some(out)
}

/// Letters in the fonts Symbol and Wingdings have numbers of their own.
fn letters_of_symbol_fonts(source: &str) -> String {
    if !source.contains("<w:sym ") {
        return source.into();
    }
    static SIGN: OnceLock<Regex> = OnceLock::new();
    let sign = SIGN.get_or_init(|| Regex::new(r"<w:sym\b[^>]*/>").expect("valid"));
    sign.replace_all(source, |found: &regex::Captures| {
        let letter = attribute(&found[0], "w:font").zip(attribute(&found[0], "w:char")).and_then(|(font, number)| {
            let place = u32::from_str_radix(&number, 16).ok()? & 0xFF;
            match font.to_lowercase().as_str() {
                "symbol" => symbol(place),
                font if font.starts_with("wingdings") => wingding(font, place),
                _ => None,
            }
        });
        letter.map_or_else(|| found[0].to_string(), |letter| format!("<w:t>{letter}</w:t>"))
    })
    .into_owned()
}

/// The encoding of the font Symbol.
fn symbol(place: u32) -> Option<char> {
    const FIRST: &str = "!∀#∃%&∋()∗+,−./0123456789:;<=>?≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_‾αβχδεφγηιϕκλμνοπθρστυϖωξψζ{|}∼";
    const SECOND: &str = "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓◊〈®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪";
    let letter = if place >= 0xA0 { SECOND.chars().nth(place as usize - 0xA0) } else { FIRST.chars().nth((place as usize).checked_sub(0x21)?) };
    letter.filter(|letter| !matches!(letter, '<' | '&'))
}

fn wingding(font: &str, place: u32) -> Option<char> {
    let known: &[(u32, char)] = match font {
        "wingdings" => &[
            (0x4A, '☺'), (0x4C, '☹'), (0x6C, '●'), (0x6E, '■'), (0x6F, '□'), (0x71, '❑'), (0x72, '❒'), (0x75, '◆'), (0x76, '❖'), (0x9F, '•'), (0xA7, '▪'),
            (0xA8, '◻'), (0xAB, '★'), (0xD8, '➢'), (0xDF, '←'), (0xE0, '→'), (0xE1, '↑'), (0xE2, '↓'), (0xE8, '➔'), (0xF0, '⇨'), (0xFB, '✗'), (0xFC, '✓'),
            (0xFD, '☒'), (0xFE, '☑'),
        ],
        "wingdings 2" => &[(0x4F, '✗'), (0x50, '✓'), (0x51, '☒'), (0x52, '☑'), (0xA3, '□')],
        "wingdings 3" => &[(0x7D, '▶'), (0x5B, '←'), (0x5D, '→')],
        _ => &[],
    };
    known.iter().find(|(number, _)| *number == place).map(|(_, letter)| *letter)
}

/// The description of a picture is all that is left of it. Without a word before it, it looks like a
/// part of the text.
fn describe_pictures(source: &str, tag: &str) -> String {
    if !source.contains("descr=\"") {
        return source.into();
    }
    let Ok(description) = Regex::new(&format!(r#"(<(?:\w+:)?{tag}\b[^>]*?\bdescr=")([^"]*\S[^"]*)""#)) else { return source.into() };
    description.replace_all(source, r#"$1 (Picture: $2) ""#).into_owned()
}

/// Word has a style for each level: "List Bullet 2" is one deeper than "List Bullet". They are
/// separate lists in the file, so without this all of them would be on the first level.
fn nest_lists(parts: &mut Parts) -> Option<()> {
    let styles = text_of(parts, "word/styles.xml")?;
    let style = Regex::new(r#"(?s)<w:style\b[^>]*?w:styleId="([^"]+)"[^>]*>(.*?)</w:style>"#).ok()?;
    let name = Regex::new(r#"<w:name w:val="(?i:List (Bullet|Number)(?: ([2-5]))?)"\s*/>"#).ok()?;
    let number = Regex::new(r#"<w:numId w:val="(\d+)"\s*/>"#).ok()?;
    // The list of the first level, for bullets and for numbers.
    let mut first: HashMap<String, String> = HashMap::new();
    let mut deeper: HashMap<String, (String, u8)> = HashMap::new();
    for found in style.captures_iter(styles) {
        let Some(list) = name.captures(&found[2]) else { continue };
        let kind = list[1].to_lowercase();
        match list.get(2).and_then(|level| level.as_str().parse::<u8>().ok()) {
            Some(level) => drop(deeper.insert(found[1].to_string(), (kind, level - 1))),
            None => {
                if let Some(id) = number.captures(&found[2]) {
                    first.insert(kind, id[1].to_string());
                }
            }
        }
    }
    let document = text_of(parts, "word/document.xml")?;
    let paragraph = Regex::new(r#"(?s)<w:pPr>(\s*<w:pStyle w:val="([^"]+)"\s*/>)(.*?)</w:pPr>"#).ok()?;
    let mut changed = false;
    let document = paragraph
        .replace_all(document, |found: &regex::Captures| {
            let list = deeper.get(&found[2]).and_then(|(kind, level)| Some((first.get(kind)?, level)));
            match list {
                Some((id, level)) if !found[3].contains("<w:numPr") => {
                    changed = true;
                    format!(r#"<w:pPr>{}<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{id}"/></w:numPr>{}</w:pPr>"#, &found[1], &found[3])
                }
                _ => found[0].to_string(),
            }
        })
        .into_owned();
    if !changed {
        return None;
    }
    // The first list may describe only one level, so add the others.
    let numbering = text_of(parts, "word/numbering.xml")?;
    let instance = Regex::new(r#"(?s)<w:num\b[^>]*w:numId="(\d+)"[^>]*>.*?<w:abstractNumId w:val="(\d+)"\s*/>"#).ok()?;
    let kinds: HashMap<String, &str> = instance
        .captures_iter(numbering)
        .filter_map(|found| Some((found[2].to_string(), first.iter().find(|(_, id)| **id == found[1])?.0.as_str())))
        .collect();
    let list = Regex::new(r#"(?s)(<w:abstractNum\b[^>]*w:abstractNumId="(\d+)"[^>]*>)(.*?)</w:abstractNum>"#).ok()?;
    let numbering = list
        .replace_all(numbering, |found: &regex::Captures| {
            let Some(kind) = kinds.get(&found[2]) else { return found[0].to_string() };
            let format = if *kind == "bullet" { "bullet" } else { "decimal" };
            let mut levels = String::new();
            for level in (1..5).filter(|level| !found[3].contains(&format!(r#"w:ilvl="{level}""#))) {
                let sign = if format == "bullet" { "•".to_string() } else { format!("%{}.", level + 1) };
                levels.push_str(&format!(
                    r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{sign}"/><w:lvlJc w:val="left"/></w:lvl>"#
                ));
            }
            let body = found[3].replace("singleLevel", "multilevel");
            format!("{}{body}{levels}</w:abstractNum>", &found[1])
        })
        .into_owned();
    for (name, bytes) in parts {
        match name.to_lowercase().as_str() {
            "word/document.xml" => *bytes = document.clone().into_bytes(),
            "word/numbering.xml" => *bytes = numbering.clone().into_bytes(),
            _ => {}
        }
    }
    Some(())
}

/// Each slide on its own, so its number can be shown.
pub fn slides(data: Vec<u8>) -> Outcome {
    let split = if data.starts_with(b"PK") { one_by_one(&data) } else { None };
    split.map_or_else(|| other(&data, "pptx"), Ok)
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let rest = tag.split(&format!(" {name}=")).nth(1)?;
    let quote = rest.chars().next()?;
    rest[1..].split(quote).next().map(str::to_string)
}

fn one_by_one(data: &[u8]) -> Option<String> {
    let parts = unpack(data, |name| !is_picture(name)).ok()?;
    let main = "ppt/presentation.xml";
    let presentation = text_of(&parts, main)?;
    let list = Regex::new(r"(?s)<p:sldIdLst>.*?</p:sldIdLst>").ok()?.find(presentation)?;
    let entry = Regex::new(r"(?s)<p:sldId\b[^>]*?(?:/>|>.*?</p:sldId>)").ok()?;
    let relation = Regex::new(r"<Relationship\b[^>]*>").ok()?;
    let targets = |source: &str| -> HashMap<String, String> {
        let all = relation.find_iter(source).filter_map(|tag| Some((attribute(tag.as_str(), "Id")?, attribute(tag.as_str(), "Target")?)));
        all.collect()
    };
    let relations = targets(text_of(&parts, "ppt/_rels/presentation.xml.rels")?);

    let own = |name: &str| ["ppt/slides/", "ppt/notesSlides/"].iter().any(|folder| name.starts_with(folder));
    let shared: Vec<(&str, &[u8])> = parts.iter().filter(|(name, _)| !own(name) && name != main).map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    let mut out = Vec::new();
    for (number, slide) in entry.find_iter(list.as_str()).enumerate() {
        let target = relations.get(&attribute(slide.as_str(), "r:id")?)?;
        let file = target.trim_start_matches("/ppt/").trim_start_matches("./");
        let path = format!("ppt/{file}");
        let source = text_of(&parts, &path)?;
        let hidden = Regex::new(r#"<p:sld\b[^>]*\bshow="(?:0|false)""#).ok()?.is_match(source);
        let ordered = describe_pictures(&top_to_bottom(source).unwrap_or_else(|| source.to_string()), "cNvPr");
        let ordered = if hidden { ordered.replacen(r#"show="0""#, "", 1).replacen(r#"show="false""#, "", 1) } else { ordered };
        let links = format!("ppt/slides/_rels/{}.rels", file.rsplit('/').next()?);
        let notes: Vec<String> = text_of(&parts, &links)
            .map(|source| targets(source).into_values().filter_map(|target| Some(format!("ppt/notesSlides/{}", target.split("notesSlides/").nth(1)?))).collect())
            .unwrap_or_default();
        let single = presentation.replacen(list.as_str(), &format!("<p:sldIdLst>{}</p:sldIdLst>", slide.as_str()), 1);
        let needed = parts.iter().filter(|(name, _)| {
            *name == links || notes.iter().any(|note| name == note || *name == note.replace("notesSlides/", "notesSlides/_rels/") + ".rels")
        });
        let all = shared.iter().copied().chain(needed.map(|(name, bytes)| (name.as_str(), bytes.as_slice())));
        let all = all.chain([(main, single.as_bytes()), (path.as_str(), ordered.as_bytes())]);
        let text = anydoc::to_markdown_bytes(&pack(all).ok()?, Format::Pptx).ok()?;
        let mark = if hidden { " (hidden)" } else { "" };
        out.push(format!("<!-- Slide {}{mark} -->\n\n{}", number + 1, finish(text.trim())));
    }
    (!out.is_empty()).then(|| out.join("\n\n"))
}

/// The shapes of a slide are saved from back to front. People read from top to bottom.
fn top_to_bottom(slide: &str) -> Option<String> {
    let mut reader = Reader::from_str(slide);
    let (mut depth, mut tree) = (0usize, None);
    let mut shapes: Vec<(Range<usize>, Option<(i64, i64)>, bool)> = Vec::new();
    let mut start = 0;
    loop {
        let before = reader.buffer_position() as usize;
        let event = reader.read_event().ok()?;
        let after = reader.buffer_position() as usize;
        let inside = tree.is_some_and(|tree| depth > tree);
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                let empty = matches!(event, Event::Empty(_));
                let name = tag.local_name();
                if tree == Some(depth) {
                    start = before;
                    shapes.push((before..after, None, false));
                } else if inside && name.as_ref() == b"off" {
                    // Only the first: a group has more of them inside.
                    let value = |wanted: &str| {
                        let attribute = tag.try_get_attribute(wanted).ok()??;
                        attribute.normalized_value(XmlVersion::Implicit1_0).ok()?.parse::<i64>().ok()
                    };
                    let shape = shapes.last_mut()?;
                    if shape.1.is_none() {
                        shape.1 = Some((value("y")?, value("x")?));
                    }
                } else if inside && name.as_ref() == b"ph" {
                    let kind = tag.try_get_attribute("type").ok().flatten().map(|kind| kind.value.to_vec());
                    shapes.last_mut()?.2 |= matches!(kind.as_deref(), Some(b"title" | b"ctrTitle"));
                }
                if !empty {
                    if tree.is_none() && name.as_ref() == b"spTree" {
                        tree = Some(depth + 1);
                    }
                    depth += 1;
                }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1)?;
                if tree == Some(depth) {
                    shapes.last_mut()?.0 = start..after;
                } else if tree.is_some_and(|tree| depth + 1 == tree) {
                    break;
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
    // The first two describe the group itself. Shapes without a place, such as most titles and texts of
    // a layout, stay in front in their own order.
    let shapes = shapes.get(2..)?;
    let (first, last) = (shapes.first()?.0.start, shapes.last()?.0.end);
    let mut order: Vec<_> = shapes.iter().collect();
    order.sort_by_key(|(_, place, title)| (!title, place.map_or((i64::MIN, i64::MIN), |(y, x)| (y / 100_000, x))));
    let sorted: String = order.iter().map(|(range, ..)| &slide[range.clone()]).collect();
    Some(format!("{}{sorted}{}", &slide[..first], &slide[last..]))
}
