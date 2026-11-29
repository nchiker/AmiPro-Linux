//! A spreadsheet's copied cells, read from the clipboard's HTML
//! (`docs/Design/UI_SPEC.md` §51).
//!
//! Only HTML that is one table, and nothing else, is read: a web selection
//! with text around a table is not a spreadsheet's copy. The reader is
//! tolerant (end tags may be missing) and bounded.

use std::ops::Range;

use amipro_document::{Alignment, BLACK, CharacterFormat, CharacterRun, Colour, WHITE};

/// The largest HTML read, in bytes.
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// The most places (rows × columns) a table may have.
pub const MAX_PLACES: usize = 10_000;
/// Ami Pro's limits on a table.
const MAX_COLUMNS: usize = 250;
const MAX_ROWS: usize = 4_000;
/// The most elements open at once, and style rules read.
const MAX_DEPTH: usize = 256;
const MAX_RULES: usize = 2_000;

/// A table's cells on a grid of `rows` × `columns`.
#[derive(Clone, Debug, PartialEq)]
pub struct HtmlTable {
    pub rows: usize,
    pub columns: usize,
    /// The cells in reading order; places a spanning cell covers have none.
    pub cells: Vec<HtmlCell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HtmlCell {
    pub row: usize,
    pub column: usize,
    pub row_span: usize,
    pub column_span: usize,
    /// At least one.
    pub paragraphs: Vec<HtmlParagraph>,
    /// Centre, right, or justified; `None` is left.
    pub align: Option<Alignment>,
    pub fill: Option<Colour>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HtmlParagraph {
    pub text: String,
    pub runs: Vec<CharacterRun>,
}

impl HtmlTable {
    pub fn cell(&self, row: usize, column: usize) -> Option<&HtmlCell> {
        self.cells
            .iter()
            .find(|cell| cell.row == row && cell.column == column)
    }
}

/// The text of clipboard bytes: UTF-16 with a byte order mark (some
/// browsers), else UTF-8.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |little: bool| {
        let units = bytes[2..].chunks_exact(2).map(|pair| {
            let pair = [pair[0], pair[1]];
            if little {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            }
        });
        char::decode_utf16(units)
            .map(|unit| unit.unwrap_or('\u{FFFD}'))
            .collect()
    };
    match bytes {
        [0xFF, 0xFE, ..] => wide(true),
        [0xFE, 0xFF, ..] => wide(false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// The table `bytes` hold, when they hold one table of two or more cells
/// and nothing else.
pub fn read(bytes: &[u8]) -> Option<HtmlTable> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let html = decode(bytes);
    let mut reader = Reader::default();
    reader.run(&html)?;
    reader.finish()
}

/// The look text takes from the elements around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    colour: Option<Colour>,
    /// White space is kept as written.
    preserve: bool,
    hidden: bool,
}

/// What a style says about a box.
#[derive(Clone, Copy, Debug, Default)]
struct BoxLook {
    align: Option<Alignment>,
    fill: Option<Colour>,
}

#[derive(Debug)]
struct Open {
    name: String,
    look: Look,
}

struct Rule {
    element: String,
    class: String,
    declarations: String,
}

struct Building {
    cell: HtmlCell,
    /// The paragraph being filled: each character with its look.
    line: Vec<(char, Look)>,
    lines: Vec<Vec<(char, Look)>>,
}

#[derive(Default)]
struct Reader {
    rules: Vec<Rule>,
    open: Vec<Open>,
    tables: usize,
    inside: bool,
    row: usize,
    rows_seen: usize,
    in_row: bool,
    row_look: BoxLook,
    column: usize,
    /// Places taken, per row.
    taken: Vec<Vec<bool>>,
    cell: Option<Building>,
    cells: Vec<HtmlCell>,
    columns: usize,
    places: usize,
}

impl Reader {
    fn look(&self) -> Look {
        self.open
            .last()
            .map_or_else(Look::default, |open| open.look)
    }

    /// `None` as soon as the HTML turns out not to be a table alone.
    fn run(&mut self, html: &str) -> Option<()> {
        let mut rest = html;
        while !rest.is_empty() {
            let Some(at) = rest.find('<') else {
                self.text(rest)?;
                break;
            };
            self.text(&rest[..at])?;
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("<!--") {
                rest = after.find("-->").map_or("", |end| &after[end + 3..]);
                continue;
            }
            let second = rest[1..].chars().next();
            if !second.is_some_and(|c| c.is_ascii_alphabetic() || "/!?".contains(c)) {
                self.text("<")?;
                rest = &rest[1..];
                continue;
            }
            let end = tag_end(rest)?;
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            if tag.starts_with(['!', '?']) {
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                self.close(&name_of(name));
                continue;
            }
            let name = name_of(tag);
            if matches!(name.as_str(), "style" | "script" | "title") {
                let (content, after) = raw_content(rest, &name);
                if name == "style" {
                    self.read_rules(content);
                }
                rest = after;
                continue;
            }
            let self_closing = tag.ends_with('/');
            let attributes = attributes(&tag[name.len()..]);
            self.start(&name, &attributes, self_closing)?;
        }
        Some(())
    }

    fn start(&mut self, name: &str, attributes: &[(String, String)], closed: bool) -> Option<()> {
        let attribute = |wanted: &str| {
            attributes
                .iter()
                .find(|(key, _)| key == wanted)
                .map(|(_, value)| value.as_str())
        };
        match name {
            "br" => {
                if let Some(cell) = self.cell.as_mut() {
                    cell.lines.push(std::mem::take(&mut cell.line));
                }
                return Some(());
            }
            "img" | "video" | "iframe" | "object" | "svg" | "input" | "hr" => {
                // A picture beside the table is more than the table.
                return (self.inside || name == "hr").then_some(());
            }
            "meta" | "link" | "col" | "base" | "wbr" => return Some(()),
            "table" => {
                self.tables += 1;
                if self.tables > 1 {
                    return None;
                }
                self.inside = true;
            }
            "tr" if self.inside => {
                self.end_cell();
                self.open_until(&["table", "thead", "tbody", "tfoot"]);
                self.row = self.rows_seen;
                self.rows_seen += 1;
                if self.rows_seen > MAX_ROWS {
                    return None;
                }
                self.in_row = true;
                self.column = 0;
            }
            "td" | "th" if self.inside => {
                self.end_cell();
                self.open_until(&["table", "thead", "tbody", "tfoot", "tr"]);
                if !self.in_row {
                    self.row = self.rows_seen;
                    self.rows_seen += 1;
                    self.in_row = true;
                    self.column = 0;
                }
            }
            // A paragraph or list item in a cell starts a line.
            "p" | "div" | "li" => {
                if let Some(cell) = self.cell.as_mut()
                    && cell.line.iter().any(|(c, _)| !c.is_whitespace())
                {
                    cell.lines.push(std::mem::take(&mut cell.line));
                }
            }
            _ => {}
        }

        // The element's look: its parent's, its tag's, the style rules',
        // and its own style, in that order.
        let mut look = self.look();
        let mut boxed = BoxLook::default();
        match name {
            "b" | "strong" | "th" => look.bold = true,
            "i" | "em" => look.italic = true,
            "u" | "ins" => look.underline = true,
            "s" | "strike" | "del" => look.strike = true,
            "pre" => look.preserve = true,
            _ => {}
        }
        if name == "th" || name == "center" {
            boxed.align = Some(Alignment::Centre);
        }
        if let Some(align) = attribute("align").and_then(alignment) {
            boxed.align = Some(align);
        }
        if let Some(colour) = attribute("bgcolor").and_then(colour) {
            boxed.fill = Some(colour).filter(|colour| *colour != WHITE);
        }
        if name == "font"
            && let Some(value) = attribute("color").and_then(colour)
        {
            look.colour = Some(value);
        }
        let classes: Vec<&str> = attribute("class")
            .map(|classes| classes.split_whitespace().collect())
            .unwrap_or_default();
        // Rules naming only an element first, then those naming a class.
        for by_class in [false, true] {
            for rule in &self.rules {
                let fits = if by_class {
                    !rule.class.is_empty()
                        && classes.iter().any(|class| *class == rule.class)
                        && (rule.element.is_empty() || rule.element == name)
                } else {
                    rule.class.is_empty() && rule.element == name
                };
                if fits {
                    declare(&rule.declarations, &mut look, &mut boxed);
                }
            }
        }
        if let Some(style) = attribute("style") {
            declare(style, &mut look, &mut boxed);
        }

        match name {
            "tr" if self.inside => self.row_look = boxed,
            "td" | "th" if self.inside => {
                let span = |name: &str| {
                    attribute(name)
                        .and_then(|value| value.trim().parse::<usize>().ok())
                        .unwrap_or(1)
                        .max(1)
                };
                self.start_cell(span("rowspan"), span("colspan"), boxed)?;
            }
            // A paragraph's alignment in a cell is the cell's.
            "p" | "div" | "center" => {
                if let (Some(cell), Some(align)) = (self.cell.as_mut(), boxed.align) {
                    cell.cell.align = Some(align);
                }
            }
            _ => {}
        }
        if !closed {
            if self.open.len() >= MAX_DEPTH {
                return None;
            }
            self.open.push(Open {
                name: name.to_owned(),
                look,
            });
        }
        Some(())
    }

    fn start_cell(&mut self, row_span: usize, column_span: usize, look: BoxLook) -> Option<()> {
        let row = self.row;
        while self.is_taken(row, self.column) {
            self.column += 1;
        }
        let column = self.column;
        let row_span = row_span.min(MAX_ROWS);
        let column_span = column_span.min(MAX_COLUMNS);
        if column + column_span > MAX_COLUMNS || row + row_span > MAX_ROWS {
            return None;
        }
        self.places += row_span * column_span;
        if self.places > MAX_PLACES {
            return None;
        }
        for taken_row in row..row + row_span {
            if self.taken.len() <= taken_row {
                self.taken.resize(taken_row + 1, Vec::new());
            }
            let places = &mut self.taken[taken_row];
            if places.len() < column + column_span {
                places.resize(column + column_span, false);
            }
            places[column..column + column_span].fill(true);
        }
        self.column += column_span;
        self.columns = self.columns.max(column + column_span);
        let align = look.align.or(self.row_look.align);
        self.cell = Some(Building {
            cell: HtmlCell {
                row,
                column,
                row_span,
                column_span,
                paragraphs: Vec::new(),
                align,
                fill: look.fill.or(self.row_look.fill),
            },
            line: Vec::new(),
            lines: Vec::new(),
        });
        Some(())
    }

    fn is_taken(&self, row: usize, column: usize) -> bool {
        self.taken
            .get(row)
            .and_then(|places| places.get(column))
            .copied()
            .unwrap_or(false)
    }

    /// Closes the open elements down to one of `keep`.
    fn open_until(&mut self, keep: &[&str]) {
        while self
            .open
            .last()
            .is_some_and(|open| !keep.contains(&open.name.as_str()))
            && self.open.iter().any(|open| open.name == "table")
        {
            self.open.pop();
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "td" | "th" => self.end_cell(),
            "tr" => {
                self.end_cell();
                self.in_row = false;
                self.row_look = BoxLook::default();
            }
            "table" => {
                self.end_cell();
                self.inside = false;
            }
            _ => {}
        }
        if let Some(at) = self.open.iter().rposition(|open| open.name == name) {
            self.open.truncate(at);
        }
    }

    fn text(&mut self, raw: &str) -> Option<()> {
        if raw.is_empty() {
            return Some(());
        }
        let look = self.look();
        let text = entities(raw);
        let blank = text.chars().all(|c| c.is_ascii_whitespace() || c == '\0');
        let Some(cell) = self.cell.as_mut() else {
            // Text outside the cells (a caption included) is more than the
            // table.
            return (blank || look.hidden).then_some(());
        };
        if look.hidden {
            return Some(());
        }
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if look.preserve {
                match c {
                    '\r' if chars.peek() == Some(&'\n') => {}
                    '\r' | '\n' => cell.lines.push(std::mem::take(&mut cell.line)),
                    c if c == '\t' || !c.is_control() => cell.line.push((c, look)),
                    _ => {}
                }
            } else if c.is_ascii_whitespace() {
                if cell.line.last().is_some_and(|(last, _)| *last != ' ') {
                    cell.line.push((' ', look));
                }
            } else if !c.is_control() {
                cell.line.push((c, look));
            }
        }
        Some(())
    }

    fn end_cell(&mut self) {
        let Some(mut building) = self.cell.take() else {
            return;
        };
        building.lines.push(building.line);
        // Markup's own line breaks around the text are not blank lines.
        let blank = |line: &Vec<(char, Look)>| {
            line.iter()
                .all(|(c, look)| !look.preserve && c.is_ascii_whitespace())
        };
        while building.lines.len() > 1 && building.lines.last().is_some_and(blank) {
            building.lines.pop();
        }
        while building.lines.len() > 1 && building.lines.first().is_some_and(blank) {
            building.lines.remove(0);
        }
        building.cell.paragraphs = building.lines.iter().map(|line| paragraph(line)).collect();
        self.cells.push(building.cell);
    }

    fn read_rules(&mut self, css: &str) {
        let css = without_css_comments(&css.replace("<!--", " ").replace("-->", " "));
        for block in css.split('}') {
            let Some((selectors, declarations)) = block.split_once('{') else {
                continue;
            };
            for selector in selectors.split(',') {
                let selector = selector.trim();
                let (element, class) = selector.split_once('.').unwrap_or((selector, ""));
                let plain = |part: &str| {
                    part.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                };
                if selector.is_empty() || !plain(element) || !plain(class) {
                    continue;
                }
                if self.rules.len() < MAX_RULES {
                    self.rules.push(Rule {
                        element: element.to_ascii_lowercase(),
                        class: class.to_owned(),
                        declarations: declarations.to_owned(),
                    });
                }
            }
        }
    }

    fn finish(mut self) -> Option<HtmlTable> {
        self.end_cell();
        let rows = self.taken.len().min(self.rows_seen);
        if self.tables != 1 || rows == 0 || self.columns == 0 {
            return None;
        }
        if rows * self.columns > MAX_PLACES {
            return None;
        }
        for cell in &mut self.cells {
            cell.row_span = cell.row_span.min(rows - cell.row);
        }
        (self.cells.len() > 1).then_some(HtmlTable {
            rows,
            columns: self.columns,
            cells: self.cells,
        })
    }
}

/// A line's text and the runs its characters' looks make.
fn paragraph(line: &[(char, Look)]) -> HtmlParagraph {
    let mut end = line.len();
    let mut start = 0;
    // Collapsed white space at the ends goes; kept white space stays.
    let loose = |(c, look): &(char, Look)| !look.preserve && *c == ' ';
    while end > 0 && loose(&line[end - 1]) {
        end -= 1;
    }
    while start < end && loose(&line[start]) {
        start += 1;
    }
    let mut out = HtmlParagraph::default();
    let mut spans: Vec<(Range<usize>, CharacterFormat)> = Vec::new();
    for &(c, look) in &line[start..end] {
        let at = out.text.len();
        let c = if c == '\u{FFFC}' { '\u{FFFD}' } else { c };
        out.text.push(c);
        let format = CharacterFormat {
            bold: look.bold.then_some(true),
            italic: look.italic.then_some(true),
            underline: look.underline.then_some(true),
            strikethrough: look.strike.then_some(true),
            colour: look.colour.filter(|colour| *colour != BLACK),
            ..CharacterFormat::default()
        };
        if format.is_empty() {
            continue;
        }
        match spans.last_mut() {
            Some((span, last)) if span.end == at && *last == format => span.end = out.text.len(),
            _ => spans.push((at..out.text.len(), format)),
        }
    }
    out.runs = spans
        .into_iter()
        .map(|(span, format)| CharacterRun {
            start: span.start,
            end: span.end,
            format,
        })
        .collect();
    out
}

/// Applies a style attribute's or rule's declarations.
fn declare(declarations: &str, look: &mut Look, boxed: &mut BoxLook) {
    for declaration in declarations.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_ascii_lowercase();
        let value = value.trim_end_matches("!important").trim();
        match name.as_str() {
            "font-weight" => {
                look.bold = value == "bold"
                    || value == "bolder"
                    || value.parse::<u32>().is_ok_and(|weight| weight >= 600);
            }
            "font-style" => look.italic = value == "italic" || value == "oblique",
            "text-decoration" | "text-decoration-line" => {
                if value.starts_with("none") {
                    look.underline = false;
                    look.strike = false;
                }
                look.underline |= value.contains("underline");
                look.strike |= value.contains("line-through");
            }
            "color" => {
                if let Some(value) = colour(value) {
                    look.colour = Some(value);
                }
            }
            "background" | "background-color" => {
                let found = colour(value).or_else(|| value.split_whitespace().find_map(colour));
                if found.is_some() {
                    boxed.fill = found.filter(|colour| *colour != WHITE);
                }
            }
            "text-align" => {
                if let Some(align) = alignment(value) {
                    boxed.align = Some(align);
                }
            }
            "white-space" => look.preserve = value.starts_with("pre"),
            "display" => look.hidden |= value == "none",
            _ => {}
        }
    }
}

fn alignment(value: &str) -> Option<Alignment> {
    match value.trim().to_ascii_lowercase().as_str() {
        "left" | "start" => Some(Alignment::Left),
        "right" | "end" => Some(Alignment::Right),
        "center" | "middle" => Some(Alignment::Centre),
        "justify" => Some(Alignment::Justify),
        _ => None,
    }
}

/// A CSS colour: `#rgb`, `#rrggbb`, `rgb(…)`, or a basic name.
fn colour(value: &str) -> Option<Colour> {
    let value = value.trim().to_ascii_lowercase();
    // A `COLORREF` is `0x00BBGGRR`.
    let make = |r: u32, g: u32, b: u32| r | g << 8 | b << 16;
    if let Some(hex) = value.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let number = u32::from_str_radix(hex, 16).ok()?;
        return match hex.len() {
            3 => Some(make(
                (number >> 8) * 17,
                ((number >> 4) & 0xF) * 17,
                (number & 0xF) * 17,
            )),
            6 => Some(make(number >> 16, (number >> 8) & 0xFF, number & 0xFF)),
            _ => None,
        };
    }
    if let Some(inside) = value
        .strip_prefix("rgb(")
        .or_else(|| value.strip_prefix("rgba("))
    {
        let parts: Vec<f32> = inside
            .trim_end_matches(')')
            .split([',', ' ', '/'])
            .filter(|part| !part.is_empty())
            .map_while(|part| part.parse().ok())
            .collect();
        if parts.len() < 3 || parts.get(3) == Some(&0.0) {
            return None;
        }
        let byte = |value: f32| value.clamp(0.0, 255.0).round() as u32;
        return Some(make(byte(parts[0]), byte(parts[1]), byte(parts[2])));
    }
    let (r, g, b) = match value.as_str() {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "lime" => (0, 255, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "aqua" | "cyan" => (0, 255, 255),
        "fuchsia" | "magenta" => (255, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "navy" => (0, 0, 128),
        "purple" => (128, 0, 128),
        "teal" => (0, 128, 128),
        "orange" => (255, 165, 0),
        _ => return None,
    };
    Some(make(r, g, b))
}

/// Where the tag at the start of `rest` ends: its `>` outside quotes.
fn tag_end(rest: &str) -> Option<usize> {
    let mut quote = None;
    let mut previous = ' ';
    for (at, c) in rest.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            // A quote opens a value only after `=`.
            None if (c == '"' || c == '\'') && previous == '=' => quote = Some(c),
            None if c == '>' => return Some(at),
            None => {}
        }
        if !c.is_whitespace() {
            previous = c;
        }
    }
    None
}

fn name_of(tag: &str) -> String {
    tag.chars()
        .take_while(|c| !c.is_whitespace() && *c != '/')
        .collect::<String>()
        .to_ascii_lowercase()
}

/// The content of a `style`, `script`, or `title` element, and what
/// follows its end tag.
fn raw_content<'a>(rest: &'a str, name: &str) -> (&'a str, &'a str) {
    let end = format!("</{name}");
    let found = rest
        .as_bytes()
        .windows(end.len())
        .position(|window| window.eq_ignore_ascii_case(end.as_bytes()));
    match found {
        Some(at) => {
            let after = &rest[at..];
            (
                &rest[..at],
                after.find('>').map_or("", |close| &after[close + 1..]),
            )
        }
        None => (rest, ""),
    }
}

fn without_css_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        rest = rest[at + 2..]
            .find("*/")
            .map_or("", |end| &rest[at + 2 + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// A tag's attributes, names in lower case.
fn attributes(mut rest: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() || out.len() >= 64 {
            return out;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(rest.len());
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let Some(after) = rest.strip_prefix('=') else {
            if end == 0 {
                return out;
            }
            out.push((name, String::new()));
            continue;
        };
        let after = after.trim_start();
        let (value, next) = match after.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let inner = &after[1..];
                inner
                    .find(quote)
                    .map_or((inner, ""), |at| (&inner[..at], &inner[at + 1..]))
            }
            _ => {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            }
        };
        out.push((name, entities(value)));
        rest = next;
    }
}

/// The text with the common named and numbered character references read.
fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest
            .char_indices()
            .take(12)
            .find(|(_, c)| *c == ';')
            .map(|(end, _)| end);
        let read = end.and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{A0}'),
                _ => name.strip_prefix('#').and_then(|number| {
                    let value = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => number.parse().ok(),
                    };
                    value.and_then(char::from_u32).filter(|c| *c != '\0')
                }),
            };
            c.map(|c| (c, end))
        });
        match read {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(table: &HtmlTable) -> Vec<String> {
        table
            .cells
            .iter()
            .map(|cell| {
                let lines: Vec<&str> = cell
                    .paragraphs
                    .iter()
                    .map(|line| line.text.as_str())
                    .collect();
                format!("{},{} {}", cell.row, cell.column, lines.join("|"))
            })
            .collect()
    }

    /// The shape Gridcraft 0.19.1 copies (`range_html`).
    const GRIDCRAFT: &str = "<table style=\"border-collapse:collapse;font-family:Calibri,Carlito,Arial,sans-serif;font-size:11pt\"><tr><td style=\"border:1px solid #d4d4d4;padding:2px 4px;white-space:pre-wrap;font-weight:bold;color:#FF0000;background:#FFFF00;text-align:center;\" rowspan=\"1\" colspan=\"2\">Sales &amp; costs</td></tr><tr><td style=\"border:1px solid #d4d4d4;padding:2px 4px;white-space:pre-wrap;font-style:italic;color:#000000;\">East<br>Coast</td><td style=\"border:1px solid #d4d4d4;padding:2px 4px;white-space:pre-wrap;text-align:right;\">10</td></tr><tr><td style=\"white-space:pre-wrap;\"></td><td style=\"white-space:pre-wrap;\">  &lt;5&gt; </td></tr></table>";

    #[test]
    fn a_gridcraft_copy_keeps_its_cells_and_look() {
        let table = read(GRIDCRAFT.as_bytes()).expect("a table");
        assert_eq!((table.rows, table.columns), (3, 2));
        assert_eq!(
            texts(&table),
            [
                "0,0 Sales & costs",
                "1,0 East|Coast",
                "1,1 10",
                "2,0 ",
                "2,1   <5> "
            ]
        );
        let head = table.cell(0, 0).unwrap();
        assert_eq!((head.row_span, head.column_span), (1, 2));
        assert_eq!(head.align, Some(Alignment::Centre));
        assert_eq!(head.fill, Some(0x0000_FFFF));
        let run = &head.paragraphs[0].runs[0];
        assert_eq!((run.start, run.end), (0, "Sales & costs".len()));
        assert_eq!(run.format.bold, Some(true));
        assert_eq!(run.format.colour, Some(0x0000_00FF));
        // Black is the style's own colour.
        let east = &table.cell(1, 0).unwrap().paragraphs[0].runs[0];
        assert_eq!(east.format.italic, Some(true));
        assert_eq!(east.format.colour, None);
        assert_eq!(table.cell(1, 1).unwrap().align, Some(Alignment::Right));
        assert!(table.cell(1, 1).unwrap().paragraphs[0].runs.is_empty());
    }

    #[test]
    fn class_rules_tags_and_missing_end_tags_are_read() {
        let html = "<html><head><meta charset=utf-8><style><!-- td {color:black} .xl65 {font-weight:700; background:#0000ff} --></style></head><body><!--StartFragment--><table><col width=64><tbody>\n <tr>\n  <td class=xl65>\n   One\n  two </td>\n  <td><b>B</b> plain <u>u</u><s>s</s><font color=red>r</font></td>\n <tr><td rowspan=2>tall<td align=right>1\n <tr><td bgcolor='#ffffff'><span style='display:none'>x</span>2\n</table><!--EndFragment--></body></html>";
        let table = read(html.as_bytes()).expect("a table");
        assert_eq!((table.rows, table.columns), (3, 2));
        assert_eq!(
            texts(&table),
            [
                "0,0 One two",
                "0,1 B plain usr",
                "1,0 tall",
                "1,1 1",
                "2,1 2"
            ]
        );
        assert_eq!(table.cell(0, 0).unwrap().fill, Some(0x00FF_0000));
        let runs = &table.cell(0, 1).unwrap().paragraphs[0].runs;
        assert_eq!(runs.len(), 4, "{runs:?}");
        assert_eq!(runs[3].format.colour, Some(0x0000_00FF));
        assert_eq!(table.cell(2, 1).unwrap().fill, None);
    }

    #[test]
    fn only_a_table_alone_is_read() {
        let two = "<tr><td>a</td><td>b</td></tr>";
        assert!(read(format!("<div>\n<table>{two}</table>\n</div>").as_bytes()).is_some());
        for html in [
            format!("<p>Before</p><table>{two}</table>"),
            format!("<table>{two}</table> after"),
            format!("<table>{two}</table><table>{two}</table>"),
            format!("<table><caption>Title</caption>{two}</table>"),
            format!("<img src=x><table>{two}</table>"),
            "<table><tr><td><table><tr><td>a<td>b</table></td></tr></table>".into(),
            "<table><tr><td>one cell</td></tr></table>".into(),
            "<table></table>".into(),
            "<p>a\tb</p>".into(),
            String::new(),
        ] {
            assert_eq!(read(html.as_bytes()), None, "{html}");
        }
    }

    #[test]
    fn sizes_are_bounded_and_damage_does_not_panic() {
        let wide = format!("<table><tr>{}</tr></table>", "<td>x".repeat(251));
        assert_eq!(read(wide.as_bytes()), None);
        let long = format!("<table>{}</table>", "<tr><td>x".repeat(4_001));
        assert_eq!(read(long.as_bytes()), None);
        let many = format!("<table>{}</table>", "<tr><td colspan=250>x".repeat(41));
        assert_eq!(read(many.as_bytes()), None);
        let huge = "<table><tr><td colspan=99999999 rowspan=99999999>a<td>b</table>";
        assert_eq!(read(huge.as_bytes()), None);
        let deep = format!("<table><tr><td>{}", "<span>".repeat(1_000));
        assert_eq!(read(deep.as_bytes()), None);
        for html in [
            "<table><tr><td style='",
            "<table><tr><td>&#xFFFFFFFF;<td>&#0;&é",
            "<table><tr><td>a<td>b<!--",
            "<table><style>",
            "<",
            "<table><tr><td a = \"é>",
        ] {
            let _ = read(html.as_bytes());
        }
        // A row span past the last row is cut at it.
        let table = read(b"<table><tr><td rowspan=5>a<td>b<tr><td>c</table>").unwrap();
        assert_eq!(table.rows, 2);
        assert_eq!(table.cell(0, 0).unwrap().row_span, 2);
    }

    #[test]
    fn utf16_with_a_mark_is_read() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "<table><tr><td>é<td>ü</table>".encode_utf16() {
            bytes.extend(unit.to_le_bytes());
        }
        assert_eq!(texts(&read(&bytes).unwrap()), ["0,0 é", "0,1 ü"]);
    }
}
