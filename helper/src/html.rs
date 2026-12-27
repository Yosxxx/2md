//! Web pages.

use htmd::HtmlToMarkdown;
use htmd::element_handler::{Element, HandlerResult, Handlers};
use htmd::node::Node;
use htmd::options::{BulletListMarker, NestingDepthLimit, Options};
use regex::Regex;

use crate::convert::{DAMAGED, Outcome};
use crate::{office, sheets, text};

const MAX_SPAN: usize = 200;

/// More levels inside each other than any page needs. Each one makes the next slower.
const MAX_LEVELS: usize = 1000;

pub fn page(html: &str) -> Outcome {
    let boxes = Regex::new(r"(?i)</?(?:div|span|section|article|font|center)\b[^>]*>").map_err(|_| DAMAGED)?;
    let tags = Regex::new(r"<[^>]*>").map_err(|_| DAMAGED)?;
    // With too many levels: without the tags that only place things, or else only the words.
    convert(html).or_else(|_| convert(&boxes.replace_all(html, "\n"))).or_else(|_| Ok(tags.replace_all(html, "\n").into_owned()))
}

/// How many tags are open at the same time, more or less. Counted first, because reading such a page is slow.
fn levels(html: &str) -> usize {
    const SINGLE: [&str; 13] = ["br", "hr", "img", "input", "meta", "link", "p", "li", "td", "th", "tr", "col", "wbr"];
    let (mut now, mut most) = (0usize, 0);
    for part in html.split('<').skip(1) {
        let name = part.split(|letter: char| !letter.is_ascii_alphanumeric()).next().unwrap_or_default();
        if part.starts_with('/') {
            now = now.saturating_sub(1);
        } else if !name.is_empty() && !SINGLE.iter().any(|single| name.eq_ignore_ascii_case(single)) && !part.contains("/>") {
            now += 1;
            most = most.max(now);
        }
    }
    most
}

fn convert(html: &str) -> Outcome {
    // Tags that are never closed count too, so leave room for a page that is only careless.
    if levels(html) > 20 * MAX_LEVELS {
        return Err(DAMAGED.into());
    }
    let converter = HtmlToMarkdown::builder()
        .options(Options { bullet_list_marker: BulletListMarker::Dash, ul_bullet_spacing: 1, ol_number_spacing: 1, nesting_depth_limit: NestingDepthLimit::Error(MAX_LEVELS), ..Default::default() })
        .skip_tags(vec!["script", "style", "noscript", "template", "svg", "title", "head", "iframe", "object"])
        .add_handler(vec!["table"], table)
        .add_handler(vec!["pre"], code)
        .add_handler(vec!["del", "s", "strike"], struck)
        .add_handler(vec!["img"], picture)
        .add_handler(vec!["a"], link)
        .build();
    converter.convert(html).map(|text| office::finish(&text)).map_err(|_| DAMAGED.into())
}

fn children<'a>(node: &Node<'a>) -> Vec<Node<'a>> {
    std::iter::successors(node.first_child(), Node::next_sibling).collect()
}

fn attribute(node: &Node, name: &str) -> Option<String> {
    node.attr(name).map(|value| value.trim().to_string()).filter(|value| !value.is_empty())
}

fn struck(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let inside = handlers.walk_children_content(element.node, element.context);
    let words = inside.trim();
    if words.is_empty() || words.contains("\n\n") {
        return Some(inside.into());
    }
    let place = inside.find(words)?;
    Some(format!("{}~~{words}~~{}", &inside[..place], &inside[place + words.len()..]).into())
}

/// Code as it is, also when its lines are separate pieces.
fn code(_: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let mut inside = String::new();
    raw_text(element.node, &mut inside);
    if inside.trim().is_empty() {
        return None;
    }
    let inside = inside.strip_prefix('\n').unwrap_or(&inside);
    Some(format!("\n\n{}\n\n", text::code_block("", inside)).into())
}

fn raw_text(node: &Node, out: &mut String) {
    if let Some(text) = node.text() {
        out.push_str(&text);
    }
    if node.tag_name() == Some("br") {
        out.push('\n');
    }
    for child in children(node) {
        raw_text(&child, out);
    }
}

fn picture(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let source = attribute(element.node, "src").unwrap_or_default();
    // The picture itself, written as text, would be thousands of letters that say nothing.
    if source.is_empty() || source.starts_with("data:") {
        let description = attribute(element.node, "alt").unwrap_or_default();
        let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
        return if description.is_empty() { None } else { Some(format!("(Picture: {description})").into()) };
    }
    handlers.fallback(element)
}

fn link(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let target = attribute(element.node, "href").unwrap_or_default().to_lowercase();
    if target.is_empty() || ["#", "javascript:", "data:"].iter().any(|start| target.starts_with(start)) {
        return Some(handlers.walk_children_content(element.node, element.context).into());
    }
    handlers.fallback(element)
}

fn rows<'a>(node: &Node<'a>, out: &mut Vec<Node<'a>>, nested: &mut bool) {
    for child in children(node) {
        match child.tag_name() {
            Some("tr") => {
                *nested |= children(&child).iter().any(has_table);
                out.push(child);
            }
            Some("thead" | "tbody" | "tfoot") => rows(&child, out, nested),
            _ => {}
        }
    }
}

fn has_table(node: &Node) -> bool {
    children(node).iter().any(|child| child.tag_name() == Some("table") || has_table(child))
}

fn table(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let (mut lines, mut nested) = (Vec::new(), false);
    rows(element.node, &mut lines, &mut nested);
    let is_cell = |node: &Node| matches!(node.tag_name(), Some("td" | "th"));
    let width = lines.iter().map(|line| children(line).iter().filter(|cell| is_cell(cell)).count()).max().unwrap_or(0);
    // Only there to place things on the page.
    if nested || width < 2 {
        let caption = children(element.node).into_iter().filter(|part| part.tag_name() == Some("caption"));
        let texts = caption.chain(lines.iter().flat_map(children)).map(|part| handlers.walk_children_content(&part, element.context).trim().to_string());
        let texts: Vec<String> = texts.filter(|text| !text.is_empty()).collect();
        return Some(format!("\n\n{}\n\n", texts.join("\n\n")).into());
    }
    let mut grid: Vec<Vec<Option<String>>> = vec![Vec::new(); lines.len()];
    for (row, line) in lines.iter().enumerate() {
        let mut column = 0;
        for cell in children(line).iter().filter(|cell| is_cell(cell)) {
            while grid[row].get(column).is_some_and(Option::is_some) {
                column += 1;
            }
            let span = |name: &str| attribute(cell, name).and_then(|value| value.parse().ok()).unwrap_or(1usize).clamp(1, MAX_SPAN);
            let text = one_line(&handlers.walk_children_content(cell, element.context));
            for down in 0..span("rowspan").min(lines.len() - row) {
                for right in 0..span("colspan") {
                    let line = &mut grid[row + down];
                    if line.len() <= column + right {
                        line.resize(column + right + 1, None);
                    }
                    let first = (down, right) == (0, 0);
                    line[column + right] = Some(if first { text.clone() } else { String::new() });
                }
            }
        }
    }
    let caption = children(element.node).iter().find(|part| part.tag_name() == Some("caption")).map(|part| handlers.walk_children_content(part, element.context));
    let caption = caption.map(|text| format!("{}\n\n", text.trim())).unwrap_or_default();
    let table = sheets::table(grid.into_iter().map(|line| line.into_iter().map(Option::unwrap_or_default).collect()));
    Some(format!("\n\n{caption}{table}\n\n").into())
}

/// The content of a cell, which has to fit on one line.
fn one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("```"));
    let line = lines.collect::<Vec<_>>().join("<br>").replace("\\<br>", "<br>");
    let mut out = String::with_capacity(line.len());
    let mut escaped = false;
    for letter in line.chars() {
        if letter == '|' && !escaped {
            out.push('\\');
        }
        escaped = letter == '\\' && !escaped;
        out.push(letter);
    }
    out
}
