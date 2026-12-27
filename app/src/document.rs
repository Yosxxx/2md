//! Markdown as formatted text. A document can contain anything, so links do not open, pictures are not loaded, and
//! HTML is left out.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::lazy::Lazy;
use crate::theme::{CODE, Look, MONO, SANS, TextLook, features};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Style {
    bold: bool,
    italic: bool,
    struck: bool,
    code: bool,
    link: bool,
}

/// One run of text with its styles.
#[derive(Debug, Clone, Default)]
pub struct Text {
    text: String,
    parts: Vec<(usize, Style)>,
}

impl Text {
    fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        self.text.push_str(text);
        match self.parts.last_mut() {
            Some((length, last)) if *last == style => *length += text.len(),
            _ => self.parts.push((text.len(), style)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Block {
    Heading(u8, Text),
    Paragraph(Text),
    /// The number of the first item, for a list with numbers.
    List(Option<u64>, Vec<Vec<Block>>),
    Quote(Vec<Block>),
    Code(String),
    Table(Vec<Vec<Text>>),
    Rule,
}

pub fn parse(source: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut parser = Parser::new_ext(source, options);
    blocks(&mut parser, 0)
}

/// Deeper than this is not a real document, and would take too much memory.
const DEEPEST: usize = 40;

/// Reads until the end of the block that surrounds these.
fn blocks(events: &mut Parser, depth: usize) -> Vec<Block> {
    let mut out = Vec::new();
    // Text of an item in a tight list has no paragraph around it.
    let mut loose = Text::default();
    let mut style = Style::default();
    let mut picture = false;
    while let Some(event) = events.next() {
        let starts_block = matches!(
            &event,
            Event::Start(Tag::Paragraph | Tag::Heading { .. } | Tag::List(_) | Tag::BlockQuote(_) | Tag::CodeBlock(_) | Tag::Table(_) | Tag::HtmlBlock) | Event::Rule
        );
        if starts_block && !loose.text.is_empty() {
            out.push(Block::Paragraph(std::mem::take(&mut loose)));
        }
        match event {
            Event::Start(Tag::Paragraph) => out.push(Block::Paragraph(inline(events, Style::default()))),
            Event::Start(Tag::Heading { level, .. }) => out.push(Block::Heading(level_number(level), inline(events, Style::default()))),
            Event::Start(Tag::List(first)) => {
                let mut items = Vec::new();
                while let Some(event) = events.next() {
                    match event {
                        Event::Start(Tag::Item) => items.push(if depth < DEEPEST { blocks(events, depth + 1) } else { skip(events) }),
                        Event::End(TagEnd::List(_)) => break,
                        _ => {}
                    }
                }
                out.push(Block::List(first, items));
            }
            Event::Start(Tag::BlockQuote(_)) => out.push(Block::Quote(if depth < DEEPEST { blocks(events, depth + 1) } else { skip(events) })),
            Event::Start(Tag::CodeBlock(_)) => {
                let mut code = String::new();
                for event in events.by_ref() {
                    match event {
                        Event::Text(text) => code.push_str(&text),
                        Event::End(TagEnd::CodeBlock) => break,
                        _ => {}
                    }
                }
                out.push(Block::Code(code.trim_end_matches('\n').to_string()));
            }
            Event::Start(Tag::Table(_)) => out.push(Block::Table(table(events))),
            Event::Rule => out.push(Block::Rule),
            Event::End(TagEnd::Item | TagEnd::BlockQuote(_)) => break,
            other => mark(other, &mut loose, &mut style, &mut picture),
        }
    }
    if !loose.text.is_empty() {
        out.push(Block::Paragraph(loose));
    }
    out
}

fn skip(events: &mut Parser) -> Vec<Block> {
    let mut open = 1;
    for event in events.by_ref() {
        match event {
            Event::Start(_) => open += 1,
            Event::End(_) => open -= 1,
            _ => {}
        }
        if open == 0 {
            break;
        }
    }
    Vec::new()
}

fn level_number(level: HeadingLevel) -> u8 {
    level as u8
}

fn table(events: &mut Parser) -> Vec<Vec<Text>> {
    let mut rows: Vec<Vec<Text>> = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::TableHead | Tag::TableRow) => rows.push(Vec::new()),
            Event::Start(Tag::TableCell) => {
                let bold = Style { bold: rows.len() == 1, ..Style::default() };
                let cell = inline(events, bold);
                if let Some(row) = rows.last_mut() {
                    row.push(cell);
                }
            }
            Event::End(TagEnd::Table) => break,
            _ => {}
        }
    }
    rows
}

/// Reads the text of one block, until its end.
fn inline(events: &mut Parser, mut style: Style) -> Text {
    let (mut text, mut picture) = (Text::default(), false);
    for event in events.by_ref() {
        if let Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::TableCell) = event {
            break;
        }
        mark(event, &mut text, &mut style, &mut picture);
    }
    text
}

fn mark(event: Event, text: &mut Text, style: &mut Style, picture: &mut bool) {
    match event {
        Event::Start(Tag::Strong) => style.bold = true,
        Event::End(TagEnd::Strong) => style.bold = false,
        Event::Start(Tag::Emphasis) => style.italic = true,
        Event::End(TagEnd::Emphasis) => style.italic = false,
        Event::Start(Tag::Strikethrough) => style.struck = true,
        Event::End(TagEnd::Strikethrough) => style.struck = false,
        Event::Start(Tag::Link { .. }) => style.link = true,
        Event::End(TagEnd::Link) => style.link = false,
        Event::Start(Tag::Image { .. }) => {
            text.push("[Picture", Style { italic: true, ..*style });
            *picture = true;
        }
        Event::End(TagEnd::Image) => {
            text.push("]", Style { italic: true, ..*style });
            *picture = false;
        }
        Event::Text(words) if *picture => {
            text.push(": ", Style { italic: true, ..*style });
            text.push(&words, Style { italic: true, ..*style });
        }
        Event::Text(words) => text.push(&words, *style),
        Event::Code(words) => text.push(&format!("`{words}`"), Style { code: true, ..*style }),
        Event::SoftBreak => text.push(" ", *style),
        Event::HardBreak => text.push("\n", *style),
        Event::TaskListMarker(done) => text.push(if done { "☑ " } else { "☐ " }, *style),
        _ => {}
    }
}

/// What people can select with the mouse. `All` is after Ctrl+A.
#[derive(Clone, Copy, PartialEq)]
pub enum Select {
    Never,
    Some,
    All,
}

/// How large a document is shown: normal, or tiny on the sheet of paper of a tile.
#[derive(Clone, Copy)]
pub struct Scale {
    body: f32,
    line: f32,
    heads: [(f32, f32, f32, f32, f32); 6],
    gap: f32,
    item: f32,
    indent: f32,
    table: (f32, f32, f32, f32),
    code: (f32, f32),
    pad: (f32, f32),
    /// Space above everything, and between a bullet and its text.
    top: f32,
    bullet: f32,
}

pub const NORMAL: Scale = Scale {
    body: 14.,
    line: 24.,
    // Size, height of a line, weight, space above and below.
    heads: [(30., 36., 800., 0., 24.), (20., 28., 700., 32., 16.), (18., 28., 600., 28., 8.), (14., 20., 600., 20., 8.), (14., 24., 400., 16., 16.), (14., 24., 400., 16., 16.)],
    gap: 16.,
    item: 4.,
    indent: 22.,
    table: (12., 18., 12., 8.),
    code: (12., 20.),
    pad: (12., 8.),
    top: 0.,
    bullet: 8.7,
};

pub const TINY: Scale = Scale {
    body: 8.,
    line: 12.4,
    heads: [(11., 13.2, 800., 4., 4.), (10., 14., 700., 4., 4.), (9., 14., 600., 4., 4.), (8., 11.4, 600., 4., 4.), (8., 12.4, 400., 4., 4.), (8., 12.4, 400., 4., 4.)],
    gap: 4.,
    item: 2.3,
    indent: 12.6,
    table: (8., 12., 4., 2.),
    code: (7., 11.7),
    pad: (12., 8.),
    top: 4.,
    bullet: 9.5,
};

/// So many rows of a long table are made together.
const ROWS: usize = 30;

/// The widths of the columns of each table, and how far it is moved sideways. By the place of the table in the document,
/// the width of the document and the size of text.
pub type Tables = Rc<RefCell<HashMap<(usize, Pixels, Pixels), (Rc<Vec<Pixels>>, ScrollHandle)>>>;

/// Draws blocks below each other, with the larger of two spaces between them, like a page in a browser.
pub struct Page<'a> {
    pub look: &'a Look,
    pub scale: Scale,
    pub select: Select,
    pub width: Pixels,
    rem: Pixels,
    order: u64,
}

impl<'a> Page<'a> {
    pub fn new(look: &'a Look, scale: Scale, select: Select, width: Pixels, window: &Window) -> Self {
        Self { look, scale, select, width, rem: window.rem_size(), order: 0 }
    }

    fn colours(&self) -> &TextLook {
        &self.look.text
    }

    fn size(&self, pixels: f32) -> Pixels {
        px(pixels / 16. * f32::from(self.rem))
    }

    fn space(&self, block: &Block, inside: bool) -> (f32, f32) {
        let scale = &self.scale;
        match block {
            Block::Heading(level, _) => {
                let head = scale.heads[usize::from(*level).clamp(1, 6) - 1];
                (head.3, head.4)
            }
            Block::Paragraph(_) if inside => (0., 0.),
            Block::List(..) if inside => (scale.gap / 2., scale.gap / 2.),
            Block::Paragraph(_) | Block::List(..) => (scale.gap, scale.gap),
            Block::Quote(_) => (scale.gap * 1.1667, scale.gap * 1.1667),
            Block::Code(_) => (scale.gap * 1.25, scale.gap * 1.25),
            // Has space of its own, which adds to the space of the text around it.
            Block::Table(_) => (0., 0.),
            Block::Rule => (scale.gap * 2.5, scale.gap * 2.5),
        }
    }

    pub fn show(&mut self, blocks: &[Block], window: &mut Window) -> Div {
        self.column(blocks, self.width, false, false, window)
    }

    /// A long document, of which only the visible part is made. Long tables are cut into parts of some rows.
    pub fn show_part(&mut self, blocks: &[Block], tables: &Tables, mut lazy: Lazy, window: &mut Window) -> Div {
        let mut out = div().flex().flex_col().w(self.width);
        let mut below = 0f32;
        for (number, block) in blocks.iter().enumerate() {
            let gap = self.gap(blocks, number, below, false, false);
            below = self.space(block, false).1;
            let key = (number as u64) << 32;
            self.order = key;
            let Block::Table(rows) = block else {
                out = out.child(lazy.part(key, self.size(gap), None, || self.block(block, self.width, false, window)));
                continue;
            };
            let known = tables.borrow().get(&(number, self.width, self.rem)).cloned();
            let (widths, scroll) = known.unwrap_or_else(|| {
                let new = (Rc::new(self.widths(rows, self.width, window)), ScrollHandle::new());
                tables.borrow_mut().insert((number, self.width, self.rem), new.clone());
                new
            });
            let parts = rows.len().div_ceil(ROWS);
            for part in 0..parts {
                let range = part * ROWS..rows.len().min((part + 1) * ROWS);
                let key = key + range.start as u64 * 1000;
                self.order = key;
                let space = self.size(self.scale.gap * 1.5);
                out = out.child(lazy.part(key, if part == 0 { self.size(gap) } else { px(0.) }, None, || {
                    let table = self.rows(rows, range, &widths);
                    div()
                        .id(("table", key as usize))
                        .w(self.width)
                        .when(part == 0, |this| this.pt(space))
                        .when(part + 1 == parts, |this| this.pb(space))
                        // The parts of one table move sideways together.
                        .overflow_x_scroll()
                        .track_scroll(&scroll)
                        .child(table)
                        .into_any_element()
                }));
            }
        }
        out
    }

    /// The space above a block: the larger one of its own and that of the block before it.
    fn gap(&self, blocks: &[Block], number: usize, below: f32, inside: bool, quote: bool) -> f32 {
        if number == 0 {
            return if inside || quote { 0. } else { self.scale.top };
        }
        // Nothing of its own right after a heading.
        let after_heading = matches!(blocks[number - 1], Block::Heading(2..=4, _) | Block::Rule) && self.scale.top == 0.;
        let own = if after_heading { 0. } else { self.space(&blocks[number], inside).0 };
        own.max(below)
    }

    fn column(&mut self, blocks: &[Block], width: Pixels, inside: bool, quote: bool, window: &mut Window) -> Div {
        let mut out = div().flex().flex_col().w(width);
        let mut below = 0f32;
        for (number, block) in blocks.iter().enumerate() {
            let gap = self.gap(blocks, number, below, inside, quote);
            let shown = self.block(block, width, quote, window);
            out = out.child(div().mt(self.size(gap)).child(shown));
            below = self.space(block, inside).1;
        }
        out
    }

    fn block(&mut self, block: &Block, width: Pixels, quote: bool, window: &mut Window) -> AnyElement {
        let scale = self.scale;
        match block {
            Block::Heading(level, text) => {
                let (size, line, weight, ..) = scale.heads[usize::from(*level).clamp(1, 6) - 1];
                let colour = if *level < 5 { self.colours().title } else { self.colours().body };
                self.text(text, size, line, weight, colour).into_any_element()
            }
            Block::Paragraph(text) => {
                let (weight, colour) = if quote { (500., self.colours().quote) } else { (400., self.colours().body) };
                self.text(text, scale.body, scale.line, weight, colour).into_any_element()
            }
            Block::List(first, items) => {
                let indent = self.size(scale.indent);
                let mut out = div().flex().flex_col();
                for (number, item) in items.iter().enumerate() {
                    let sign = match first {
                        Some(first) => div()
                            .absolute()
                            .top_0()
                            .right(self.size(1.))
                            .text_color(self.colours().number)
                            .text_size(self.size(scale.body))
                            .line_height(self.size(scale.line))
                            .child(SharedString::from(format!("{}.", first + number as u64))),
                        None => div().absolute().top(self.size(scale.line / 2. - scale.body * 0.155)).right(self.size(scale.bullet)).size(self.size(scale.body * 0.345)).rounded_full().bg(self.colours().bullet),
                    };
                    let inner = self.size(scale.body * 0.43);
                    let content = self.column(item, width - indent - inner, true, quote, window);
                    // A list inside this one keeps its space below.
                    let after_list = number > 0 && matches!(items[number - 1].last(), Some(Block::List(..)));
                    let gap = if after_list { scale.gap / 2. } else { scale.item };
                    out = out.child(
                        div()
                            .flex()
                            .when(number > 0, |this| this.mt(self.size(gap)))
                            .child(div().relative().flex_none().w(indent).child(sign))
                            .child(div().pl(inner).child(content)),
                    );
                }
                out.into_any_element()
            }
            Block::Quote(blocks) => {
                let (line, inner) = (self.size(scale.body * 0.28), self.size(scale.body * 1.11));
                let content = self.column(blocks, width - line - inner, false, true, window);
                div().flex().border_l(line).border_color(self.colours().quote_line).pl(inner).child(content).into_any_element()
            }
            Block::Code(code) => {
                let mut text = Text::default();
                text.push(code, Style::default());
                let (size, line) = scale.code;
                let colour = self.colours().code;
                div()
                    .w(width)
                    .overflow_hidden()
                    .rounded(self.size(4.))
                    .bg(self.colours().code_back)
                    .px(self.size(scale.pad.0))
                    .py(self.size(scale.pad.1))
                    .child(self.text_in(MONO, &text, size, line, 400., colour))
                    .into_any_element()
            }
            Block::Table(rows) => self.table(rows, width, window).into_any_element(),
            Block::Rule => div().w(width).h(px(1.)).bg(self.colours().line).into_any_element(),
        }
    }

    fn text(&mut self, text: &Text, size: f32, line: f32, weight: f32, colour: Hsla) -> Div {
        self.text_in(SANS, text, size, line, weight, colour)
    }

    fn text_in(&mut self, family: &'static str, text: &Text, size: f32, line: f32, weight: f32, colour: Hsla) -> Div {
        let runs = self.runs(text, weight, colour, family);
        self.order += 1;
        let shown = Selectable::new(self.order, self.select, text.text.clone(), runs, self.look.selection);
        div().text_size(self.size(size)).line_height(self.size(line)).child(shown)
    }

    fn runs(&self, text: &Text, weight: f32, colour: Hsla, family: &'static str) -> Vec<TextRun> {
        let title = self.colours().title;
        let run = |(length, style): &(usize, Style)| {
            let strong = style.bold || style.code;
            TextRun {
                len: *length,
                font: Font {
                    family: if style.code { CODE } else { family }.into(),
                    features: features(),
                    fallbacks: None,
                    weight: FontWeight(if strong { weight.max(600.) } else { weight }),
                    style: if style.italic { FontStyle::Italic } else { FontStyle::Normal },
                },
                color: if strong && !style.link { title } else { colour },
                background_color: None,
                underline: style.link.then_some(UnderlineStyle { thickness: px(1.), color: Some(colour.opacity(0.4)), wavy: false }),
                strikethrough: style.struck.then_some(StrikethroughStyle { thickness: px(1.), color: Some(colour) }),
            }
        };
        text.parts.iter().map(run).collect()
    }

    fn table(&mut self, rows: &[Vec<Text>], width: Pixels, window: &mut Window) -> Stateful<Div> {
        let widths = self.widths(rows, width, window);
        let table = self.rows(rows, 0..rows.len(), &widths);
        let space = self.size(if self.scale.top > 0. { self.scale.gap } else { self.scale.gap * 1.5 });
        // A table that is too wide scrolls by itself.
        div().id(("table", self.order as usize)).w(width).py(space).overflow_x_scroll().child(table)
    }

    /// The space on both sides of a cell. The outer cells line up with the text around the table.
    fn side(&self, column: usize, columns: usize) -> (Pixels, Pixels) {
        let (side, tiny) = (self.size(self.scale.table.2), self.scale.top > 0.);
        (if column == 0 && !tiny { px(0.) } else { side }, if column + 1 == columns && !tiny { px(0.) } else { side })
    }

    fn widths(&self, rows: &[Vec<Text>], width: Pixels, window: &Window) -> Vec<Pixels> {
        let size = self.scale.table.0;
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let body = self.colours().body;
        // As in a browser: each column gets its widest line, and what is left over is shared out by that width.
        let mut wide = vec![px(0.); columns];
        let mut narrow = vec![px(0.); columns];
        for (number, row) in rows.iter().enumerate().take(400) {
            for (column, cell) in row.iter().enumerate() {
                let runs = self.runs(cell, if number == 0 { 600. } else { 400. }, body, SANS);
                let line = cell.text.replace('\n', " ");
                let shape = window.text_system().shape_line(line.clone().into(), self.size(size), &runs, None);
                wide[column] = wide[column].max(shape.width());
                let longest = line.split_whitespace().map(str::len).max().unwrap_or(0) as f32 / line.len().max(1) as f32;
                narrow[column] = narrow[column].max((shape.width() * longest).min(self.size(200.)));
            }
        }
        for column in 0..columns {
            let (left, right) = self.side(column, columns);
            wide[column] += left + right + px(1.);
            narrow[column] += left + right + px(1.);
        }
        let sum = |widths: &[Pixels]| widths.iter().fold(px(0.), |sum, width| sum + *width);
        let (most, least) = (sum(&wide), sum(&narrow));
        if self.scale.top > 0. {
            wide.iter().map(|width| (*width).min(self.size(80.))).collect()
        } else if most <= width {
            wide.iter().map(|part| *part + (width - most) * (*part / most.max(px(1.)))).collect()
        } else if least < width {
            let share = (width - least) / (most - least);
            wide.iter().zip(&narrow).map(|(wide, narrow)| *narrow + (*wide - *narrow) * share).collect()
        } else {
            narrow
        }
    }

    fn rows(&mut self, rows: &[Vec<Text>], range: Range<usize>, widths: &[Pixels]) -> Div {
        let (size, line, _, above) = self.scale.table;
        let tiny = self.scale.top > 0.;
        let colours = self.colours().clone();
        let mut out = div().flex().flex_col().when(tiny, |this| this.items_start());
        for number in range {
            let (row, head) = (&rows[number], number == 0);
            let mut shown = div().flex().flex_none().when(number + 1 < rows.len() || head, |this| this.border_b_1().border_color(if head { colours.head_line } else { colours.line }));
            for (column, cell) in row.iter().enumerate() {
                let (left, right) = self.side(column, widths.len());
                let (weight, colour) = if head { (600., colours.title) } else { (400., colours.body) };
                let text = self.text(cell, size, line, weight, colour).when(tiny, |this| this.truncate());
                shown = shown.child(
                    div().flex_none().w(widths[column]).overflow_hidden().pl(left).pr(right).pb(self.size(above)).when(!head || tiny, |this| this.pt(self.size(above))).child(text),
                );
            }
            out = out.child(shown);
        }
        out
    }
}

/// Text in several fonts that can be selected together with the text around it. From `SelectableText` of GPUI Base,
/// which only knows one font.
struct Selectable {
    id: ElementId,
    order: u64,
    select: Select,
    text: SharedString,
    styled: StyledText,
    colour: Hsla,
}

impl Selectable {
    fn new(order: u64, select: Select, text: String, runs: Vec<TextRun>, colour: Hsla) -> Self {
        let text = SharedString::from(text);
        Self { id: ("text", order as usize).into(), order, select, styled: StyledText::new(text.clone()).with_runs(runs), text, colour }
    }

    fn paint_selection(layout: &TextLayout, range: Range<usize>, colour: Hsla, window: &mut Window) {
        let (Some(start), Some(end)) = (layout.position_for_index(range.start), layout.position_for_index(range.end)) else { return };
        let (bounds, line) = (layout.bounds(), layout.line_height());
        let mut quad = |from: Point<Pixels>, to: Point<Pixels>| window.paint_quad(fill(Bounds::from_corners(from, to), colour));
        if start.y == end.y {
            quad(start, point(end.x, end.y + line));
            return;
        }
        quad(start, point(bounds.right(), start.y + line));
        if end.y > start.y + line {
            quad(point(bounds.left(), start.y + line), point(bounds.right(), end.y));
        }
        quad(point(bounds.left(), end.y), point(end.x, end.y + line));
    }
}

impl Element for Selectable {
    /// What is selected in this text. It is kept from one picture of the window to the next.
    type RequestLayoutState = Option<TextSelectionHandle>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let handle = id.filter(|_| self.select != Select::Never).map(|id| {
            window.with_element_state(id, |known: Option<(TextSelectionHandle, Subscription)>, window| {
                let known = known.unwrap_or_else(|| {
                    let handle = TextSelectionHandle::new(self.text.clone(), cx);
                    let refresh = handle.refresh_window_on_change(window, cx);
                    (handle, refresh)
                });
                (known.0.clone(), known)
            })
        });
        (self.styled.request_layout(id, inspector, window, cx).0, handle)
    }

    fn prepaint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, handle: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        self.styled.prepaint(id, inspector, bounds, &mut (), window, cx);
        if let Some(handle) = handle {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            window.set_cursor_style(CursorStyle::IBeam, &hitbox);
            let place = TextSelectionRegistration::new(hitbox, bounds).with_text_bounds(vec![bounds]).with_rendered_element(handle, window, cx).with_document_order(self.order);
            handle.register(place, window, cx);
            if handle.has_local_selection(cx) != (self.select == Select::All) {
                handle.set_local_selection(self.select == Select::All, cx);
            }
        }
    }

    fn paint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, handle: &mut Self::RequestLayoutState, _: &mut (), window: &mut Window, cx: &mut App) {
        if let Some(handle) = handle {
            let layout = self.styled.layout().clone();
            if self.select == Select::All {
                // This is what Ctrl+C takes, as long as no part of it is selected.
                handle.set_fallback_copy_text(self.text.clone(), cx);
                Self::paint_selection(&layout, 0..self.text.len(), self.colour, window);
            } else {
                let run = TextSelectionRun::new(self.text.clone(), layout.clone(), bounds).with_document_order(self.order);
                for range in handle.update_runs(&[run], cx).ranges().iter().flatten().cloned() {
                    Self::paint_selection(&layout, range, self.colour, window);
                }
            }
        }
        self.styled.paint(id, inspector, bounds, &mut (), &mut (), window, cx);
    }
}

/// Text without any style, that can be selected.
pub fn plain(order: u64, select: Select, text: &str, look: &Look) -> impl IntoElement + use<> {
    let run = TextRun { len: text.len(), font: font(MONO), color: look.foreground, background_color: None, underline: None, strikethrough: None };
    Selectable::new(order, select, text.to_string(), vec![run], look.selection)
}

#[cfg(test)]
mod tests {
    // GPUI has a `test` of its own.
    use core::prelude::v1::test;

    use super::*;

    fn words(blocks: &[Block]) -> String {
        blocks
            .iter()
            .map(|block| match block {
                Block::Heading(level, text) => format!("h{level}({})", text.text),
                Block::Paragraph(text) => format!("p({})", text.text),
                Block::List(first, items) => format!("list{}({})", first.map_or(String::new(), |first| first.to_string()), items.iter().map(|item| words(item)).collect::<Vec<_>>().join("|")),
                Block::Quote(blocks) => format!("quote({})", words(blocks)),
                Block::Code(code) => format!("code({code})"),
                Block::Table(rows) => format!("table({})", rows.iter().map(|row| row.iter().map(|cell| cell.text.clone()).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("|")),
                Block::Rule => "rule".into(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn reads_all_kinds_of_blocks() {
        let text = "# One\n\nA **b** `c` [d](https://e) <b>f</b> ![g](h.png)\n\n- a\n  - b\n- c\n\n5. five\n\n> q\n\n```\nx\n  y\n```\n\n| A | B |\n| --- | --- |\n| a\\|b | |\n\n---\n<script>bad</script>\n";
        assert_eq!(words(&parse(text)), "h1(One) p(A b `c` d f [Picture: g]) list(p(a) list(p(b))|p(c)) list5(p(five)) quote(p(q)) code(x\n  y) table(A,B|a|b,) rule");
    }

    #[test]
    fn far_too_deep_lists_end() {
        assert!(!parse(&"- ".repeat(5000)).is_empty());
        assert!(!parse(&"> ".repeat(5000)).is_empty());
    }

    #[test]
    fn the_lengths_of_the_parts_fit_the_text() {
        for block in parse("é **日本** *x* 🙂 `a`  \nb") {
            if let Block::Paragraph(text) = block {
                assert_eq!(text.parts.iter().map(|(length, _)| length).sum::<usize>(), text.text.len());
            }
        }
    }
}
