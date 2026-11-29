//! A spreadsheet's cells pasted: a new table, or a table's cells filled
//! (`UI_SPEC.md` §51). The clipboard is the harness's own; the data is
//! synthetic, shaped like a spreadsheet's copy (HTML with inline styles and
//! tab-separated text with a trailing newline).

use amipro_document::{Alignment, CellFormat, CellLeader, CellLines, CellSpan, Colour, Table};

use super::*;
use crate::frame_editing::FrameAction;
use crate::page_dialogs::CreateFrameAction;
use crate::paste_special::PasteSpecialAction;
use crate::table_commands::InsertTableAction;

/// `COLORREF`s (`0x00BBGGRR`).
const RED: Colour = 0x0000_00FF;
const BLUE: Colour = 0x00FF_0000;
const YELLOW: Colour = 0x0000_FFFF;
const GREEN: Colour = 0x0000_FF00;
const CYAN: Colour = 0x00FF_FF00;

const ALL_LINES: CellLines = CellLines {
    left: 1,
    right: 1,
    top: 1,
    bottom: 1,
};

/// 4 rows by 3 columns: a heading joined across, a two-line cell, a cell
/// joined down, and every kind of look.
const SHEET_HTML: &str = "<table style=\"border-collapse:collapse;font-family:Calibri,Arial,sans-serif;font-size:11pt\">\
<tr><td style=\"border:1px solid #d4d4d4;white-space:pre-wrap;font-weight:bold;color:#FF0000;background:#FFFF00;text-align:center;\" rowspan=\"1\" colspan=\"3\">Stock &amp; orders</td></tr>\
<tr><td style=\"white-space:pre-wrap;font-style:italic;color:#000000;background:#FFFFFF;\">North<br>Depot</td>\
<td style=\"white-space:pre-wrap;text-align:right;\">1,234</td>\
<td style=\"white-space:pre-wrap;color:#0000FF;text-decoration:underline line-through;\">late</td></tr>\
<tr><td style=\"white-space:pre-wrap;text-align:justify;background-color:#00FFFF;\" rowspan=\"2\">Total</td>\
<td style=\"white-space:pre-wrap;\"></td><td style=\"white-space:pre-wrap;\">  &lt;5&gt; </td></tr>\
<tr><td style=\"white-space:pre-wrap;\">$7.50</td><td style=\"white-space:pre-wrap;\">42%</td></tr>\
</table>";

const SHEET_TEXT: &str =
    "Stock & orders\t\t\n\"North\nDepot\"\t1,234\tlate\nTotal\t\t  <5> \n\t$7.50\t42%\n";

/// 2 by 2, one cell with a fill.
const SQUARE_HTML: &str = "<table><tr><td style=\"font-weight:bold\">a</td>\
<td style=\"background:#00FF00\">b</td></tr><tr><td>c</td><td style=\"text-align:right\">d</td></tr></table>";
const SQUARE_TEXT: &str = "a\tb\nc\td\n";

const TABBED: &str = "p\tq\nr\ts\n";

/// What the clipboard offers.
fn offer(rt: &mut Runtime, text: &str, html: Option<&str>, rtf: Option<&str>) {
    rt.clipboard = Some(text.to_owned());
    rt.clipboard_data = html.map(|html| (html.as_bytes().to_vec(), "text/html".into()));
    rt.clipboard_more = rtf
        .map(|rtf| (rtf.as_bytes().to_vec(), "text/rtf".into()))
        .into_iter()
        .collect();
}

/// Paste as one undo step: Undo returns the document before it, and the
/// history grew by exactly one.
fn paste(s: &mut Scenario, what: &str, text: &str, html: Option<&str>, rtf: Option<&str>) {
    let undo = s.app().history.undo_len();
    let (text, html, rtf) = (
        text.to_owned(),
        html.map(str::to_owned),
        rtf.map(str::to_owned),
    );
    s.edit(what, move |rt| {
        offer(rt, &text, html.as_deref(), rtf.as_deref());
        rt.send(Message::Command(CommandId::Paste));
    });
    let now = s.app().history.undo_len();
    if now != undo + 1 {
        s.fail(what, &format!("{} undo steps, expected one", now - undo));
    }
}

fn expect_said(s: &Scenario, words: &str) {
    // The checker's Undo and Redo replace the status, so ask before them.
    if s.app().status != words {
        s.fail("status", &format!("the status reads {:?}", s.app().status));
    }
}

/// Paste without the undo check, to read the status bar it leaves.
fn paste_and_status(s: &mut Scenario, text: &str, html: &str, status: &str) {
    let (text, html) = (text.to_owned(), html.to_owned());
    s.act("Paste (status bar)", move |rt| {
        offer(rt, &text, Some(&html), None);
        rt.send(Message::Command(CommandId::Paste));
    });
    expect_said(s, status);
    s.act("Undo", |rt| {
        rt.send(Message::Command(CommandId::Undo));
    });
}

fn tables(s: &Scenario) -> Vec<FrameId> {
    s.document()
        .frame_stack()
        .iter()
        .copied()
        .filter(|id| {
            matches!(
                s.document().frame(*id).unwrap().content,
                FrameContent::Table(_)
            )
        })
        .collect()
}

fn only_table(s: &Scenario) -> FrameId {
    match tables(s)[..] {
        [frame] => frame,
        ref other => s.fail(
            "table",
            &format!(
                "{} tables, expected one; main text {:?}",
                other.len(),
                s.main_text()
            ),
        ),
    }
}

fn expect_no_table(s: &Scenario) {
    if !tables(s).is_empty() {
        s.fail("table", "a table was made");
    }
}

fn table_of(s: &Scenario, frame: FrameId) -> Table {
    match &s.document().frame(frame).unwrap().content {
        FrameContent::Table(table) => table.clone(),
        _ => s.fail("table", "the frame holds no table"),
    }
}

fn format_of(s: &Scenario, frame: FrameId, row: usize, column: usize) -> CellFormat {
    let table = table_of(s, frame);
    table.cells[row * table.columns.len() + column].format
}

fn span_of(s: &Scenario, frame: FrameId, row: usize, column: usize) -> CellSpan {
    let table = table_of(s, frame);
    table.cells[row * table.columns.len() + column].span
}

/// The cell texts, a vector per row.
fn grid(s: &Scenario, frame: FrameId) -> Vec<Vec<String>> {
    let table = table_of(s, frame);
    (0..table.rows.len())
        .map(|row| {
            (0..table.columns.len())
                .map(|column| flow_text(s.app(), cell(s.document(), frame, row, column)))
                .collect()
        })
        .collect()
}

fn texts(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|row| row.iter().map(|text| (*text).to_owned()).collect())
        .collect()
}

/// One paragraph of a cell: its text, alignment, and its runs as
/// (text covered, bold, italic, underline, strikethrough, colour).
#[derive(Debug, PartialEq)]
struct Shown {
    text: String,
    align: Option<Alignment>,
    runs: Vec<(String, bool, bool, bool, bool, Option<Colour>)>,
}

fn shown(s: &Scenario, frame: FrameId, row: usize, column: usize) -> Vec<Shown> {
    let flow = cell(s.document(), frame, row, column);
    s.document()
        .flow(flow)
        .unwrap()
        .paragraphs
        .iter()
        .map(|paragraph| Shown {
            text: paragraph.text.clone(),
            align: paragraph.format.alignment,
            runs: paragraph
                .runs
                .iter()
                .map(|run| {
                    (
                        paragraph.text[run.start..run.end].to_owned(),
                        run.format.bold == Some(true),
                        run.format.italic == Some(true),
                        run.format.underline == Some(true),
                        run.format.strikethrough == Some(true),
                        run.format.colour,
                    )
                })
                .collect(),
        })
        .collect()
}

fn plain(text: &str, align: Option<Alignment>) -> Shown {
    Shown {
        text: text.into(),
        align,
        runs: Vec::new(),
    }
}

/// Everything §51 says a new table from [`SHEET_HTML`] holds.
fn expect_sheet(s: &Scenario, frame: FrameId) {
    assert_eq!(
        grid(s, frame),
        texts(&[
            &["Stock & orders", "", ""],
            &["North\nDepot", "1,234", "late"],
            &["Total", "", "  <5> "],
            &["", "$7.50", "42%"],
        ])
    );
    assert_eq!(
        shown(s, frame, 0, 0),
        [Shown {
            text: "Stock & orders".into(),
            align: Some(Alignment::Centre),
            runs: vec![(
                "Stock & orders".into(),
                true,
                false,
                false,
                false,
                Some(RED)
            )],
        }]
    );
    // Two paragraphs, italic, black not recorded.
    let italic = |text: &str| Shown {
        text: text.into(),
        align: None,
        runs: vec![(text.into(), false, true, false, false, None)],
    };
    assert_eq!(shown(s, frame, 1, 0), [italic("North"), italic("Depot")]);
    assert_eq!(
        shown(s, frame, 1, 1),
        [plain("1,234", Some(Alignment::Right))]
    );
    assert_eq!(
        shown(s, frame, 1, 2),
        [Shown {
            text: "late".into(),
            align: None,
            runs: vec![("late".into(), false, false, true, true, Some(BLUE))],
        }]
    );
    assert_eq!(
        shown(s, frame, 2, 0),
        [plain("Total", Some(Alignment::Justify))]
    );
    // Fills: only where the sheet had one; white is not recorded.
    let table = table_of(s, frame);
    let columns = table.columns.len();
    for (index, cell) in table.cells.iter().enumerate() {
        let at = (index / columns, index % columns);
        if cell.span.is_covered() {
            continue;
        }
        let fill = match at {
            (0, 0) => Some(YELLOW),
            (2, 0) => Some(CYAN),
            _ => None,
        };
        assert_eq!(cell.format.fill, fill, "fill of {at:?}");
    }
    // Lines around every cell (Grid).
    for (index, cell) in table.cells.iter().enumerate() {
        assert_eq!(cell.format.lines, ALL_LINES, "lines of cell {index}");
    }
    // The joins.
    assert_eq!(
        span_of(s, frame, 0, 0),
        CellSpan {
            rows: 1,
            columns: 3
        }
    );
    assert!(span_of(s, frame, 0, 1).is_covered());
    assert!(span_of(s, frame, 0, 2).is_covered());
    assert_eq!(
        span_of(s, frame, 2, 0),
        CellSpan {
            rows: 2,
            columns: 1
        }
    );
    assert!(span_of(s, frame, 3, 0).is_covered());
    // The text is in Table Text, and no formulas came.
    for row in 0..4 {
        for column in 0..3 {
            let flow = cell(s.document(), frame, row, column);
            for paragraph in &s.document().flow(flow).unwrap().paragraphs {
                let style = &s.document().styles()[&paragraph.style];
                assert_eq!(style.name, "Table Text", "style of ({row}, {column})");
            }
        }
    }
    assert!(table.cells.iter().all(|cell| cell.formula.is_none()));
}

// ---- 1. Body paste: a new table ----------------------------------------------

#[test]
fn spreadsheet_paste_in_the_text_makes_a_table_with_its_look_and_survives_sam() {
    let mut s = Scenario::new_document("sheet-new");
    s.clean_folder();
    s.type_text("Figures");
    s.enter();
    paste_and_status(&mut s, SHEET_TEXT, SHEET_HTML, "Table pasted");
    paste(
        &mut s,
        "Paste the sheet",
        SHEET_TEXT,
        Some(SHEET_HTML),
        None,
    );
    let frame = only_table(&s);
    expect_sheet(&s, frame);
    assert_eq!(s.main_text().replace('\u{FFFC}', "").trim_end(), "Figures");
    // The columns fit the text column.
    let table = table_of(&s, frame);
    let width: i32 = table.columns.iter().sum();
    assert!((8_000..=9_360).contains(&width), "columns total {width}");

    // Leaving a number's cell does not rewrite it ("numbers as the
    // spreadsheet shows them").
    let main = s.main_flow();
    for (row, column) in [(1, 1), (3, 1), (3, 2), (2, 2)] {
        let flow = cell(s.document(), frame, row, column);
        s.act("caret into a number cell", move |rt| {
            rt.send(Message::Page(PageAction::MoveTo {
                position: at(flow, 0, 0),
                page: 1,
                extend: false,
            }));
        });
    }
    s.act("caret back to the text", move |rt| {
        rt.send(Message::Page(PageAction::MoveTo {
            position: at(main, 0, 0),
            page: 1,
            extend: false,
        }));
    });
    expect_sheet(&s, frame);

    let path = s.save_sam("SHEET.SAM");
    let s = s.reopen(&path);
    let frame = only_table(&s);
    expect_sheet(&s, frame);
}

// ---- 2. Selections and a caret mid-paragraph --------------------------------

#[test]
fn spreadsheet_paste_replaces_a_selection_in_one_undo_step() {
    let mut s = Scenario::new_document("sheet-selection");
    s.clean_folder();
    s.type_text("Keep this. DROP ME. And this.");
    s.select_main((0, 11), (0, 20));
    paste(
        &mut s,
        "Paste over the selection",
        SQUARE_TEXT,
        Some(SQUARE_HTML),
        None,
    );
    let frame = only_table(&s);
    assert_eq!(grid(&s, frame), texts(&[&["a", "b"], &["c", "d"]]));
    let main = s.main_text().replace('\u{FFFC}', "");
    assert!(!main.contains("DROP ME"), "{main:?}");
    assert!(main.contains("Keep this."), "{main:?}");
    assert!(main.contains("And this."), "{main:?}");
    assert_eq!(caret_cell(s.app()), Some((0, 0)), "the caret after paste");
    let path = s.save_sam("SHSEL.SAM");
    s.reopen(&path);
}

#[test]
fn spreadsheet_paste_replaces_a_selection_across_paragraphs() {
    let mut s = Scenario::new_document("sheet-selection-paragraphs");
    s.type_text("First line");
    s.enter();
    s.type_text("Second line");
    s.enter();
    s.type_text("Third line");
    s.select_main((0, 6), (2, 6));
    paste(
        &mut s,
        "Paste over three paragraphs",
        SQUARE_TEXT,
        Some(SQUARE_HTML),
        None,
    );
    let frame = only_table(&s);
    assert_eq!(grid(&s, frame), texts(&[&["a", "b"], &["c", "d"]]));
    let main = s.main_text().replace('\u{FFFC}', "");
    assert_eq!(main, "First line", "the selection is replaced");
}

#[test]
fn spreadsheet_paste_with_the_caret_inside_a_paragraph() {
    let mut s = Scenario::new_document("sheet-mid");
    s.clean_folder();
    s.type_text("BeforeAfter");
    let main = s.main_flow();
    s.caret(main, 0, 6, 1, false);
    paste(
        &mut s,
        "Paste inside a paragraph",
        SQUARE_TEXT,
        Some(SQUARE_HTML),
        None,
    );
    let frame = only_table(&s);
    assert_eq!(grid(&s, frame), texts(&[&["a", "b"], &["c", "d"]]));
    assert_eq!(s.main_text().replace('\u{FFFC}', ""), "BeforeAfter");
    // The table's anchor is where the caret was.
    let anchor = s.document().paragraphs()[0].text.find('\u{FFFC}');
    assert_eq!(anchor, Some(6), "{:?}", s.main_text());
    assert_eq!(
        shown(&s, frame, 0, 0)[0].runs,
        [("a".to_owned(), true, false, false, false, None)]
    );
    assert_eq!(format_of(&s, frame, 0, 1).fill, Some(GREEN));
    assert_eq!(shown(&s, frame, 1, 1), [plain("d", Some(Alignment::Right))]);
    let path = s.save_sam("SHMID.SAM");
    s.reopen(&path);
}

// ---- 3. Not a table ----------------------------------------------------------

#[test]
fn spreadsheet_paste_leaves_tabbed_text_prose_and_one_cell_as_text() {
    for (name, html) in [
        ("sheet-tabbed-only", None),
        (
            "sheet-prose",
            Some(
                "<p>Intro</p><table><tr><td>p</td><td>q</td></tr><tr><td>r</td><td>s</td></tr></table>",
            ),
        ),
        (
            "sheet-one-cell",
            Some("<table><tr><td>only</td></tr></table>"),
        ),
    ] {
        let mut s = Scenario::new_document(name);
        s.type_text("Here: ");
        paste(&mut s, "Paste", TABBED, html, None);
        expect_no_table(&s);
        let main = s.main_text();
        assert!(
            main.starts_with("Here: p\tq") && main.contains("r\ts"),
            "{name}: {main:?}"
        );
    }
}

// ---- 4. Rich text in the main text -------------------------------------------

#[test]
fn spreadsheet_paste_in_the_text_with_rich_text_is_unchanged() {
    let mut s = Scenario::new_document("sheet-rtf-body");
    s.type_text("Here: ");
    paste(
        &mut s,
        "Paste rich text offered beside HTML",
        SQUARE_TEXT,
        Some(SQUARE_HTML),
        Some("{\\rtf1 {\\b Rich} words}"),
    );
    expect_no_table(&s);
    // The rich text import's own paragraph break (unchanged by §51).
    assert_eq!(s.main_text(), "Here: \nRich words");
    let paragraph = &s.document().paragraphs()[1];
    assert!(
        paragraph.runs.iter().any(|run| {
            run.format.bold == Some(true) && &paragraph.text[run.start..run.end] == "Rich"
        }),
        "{:?}",
        paragraph.runs
    );
}

// ---- 5. In a table -------------------------------------------------------------

/// A 3 × 3 table in the text holding A1…C3, lines around every cell;
/// (1, 1) filled yellow, (1, 2) filled cyan, and (2, 2) with dot leaders
/// and protection.
fn destination(name: &'static str) -> (Scenario, FrameId) {
    let mut s = Scenario::new_document(name);
    s.clean_folder();
    s.type_text("Destination");
    s.command_act(CommandId::Table);
    s.act("Insert a 3 by 3 table", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::Pick(3, 3)));
        rt.send(Message::InsertTable(InsertTableAction::Insert));
    });
    let frame = only_table(&s);
    for row in 0..3 {
        for column in 0..3 {
            go(&mut s, frame, row, column);
            s.type_text(&format!("{}{}", ['A', 'B', 'C'][column], row + 1));
        }
    }
    select_cells(&mut s, frame, (0, 0), (2, 2));
    s.command_act(CommandId::TableStyleGrid);
    for (cell, colour) in [((1, 1), YELLOW), ((1, 2), CYAN)] {
        go(&mut s, frame, cell.0, cell.1);
        s.command_act(CommandId::TableProperties);
        s.act("fill the cell", move |rt| {
            rt.send(Message::Colour(
                crate::colour_control::ColourAction::Toggle(
                    crate::colour_control::Target::TableFill,
                    amipro_document::WHITE,
                ),
            ));
            rt.send(Message::Colour(
                crate::colour_control::ColourAction::Choose(colour),
            ));
        });
    }
    go(&mut s, frame, 2, 2);
    s.command_act(CommandId::LeaderDots);
    s.command_act(CommandId::ProtectCells);
    for row in 0..3 {
        for column in 0..3 {
            assert_eq!(format_of(&s, frame, row, column).lines, ALL_LINES);
        }
    }
    assert_eq!(format_of(&s, frame, 1, 1).fill, Some(YELLOW));
    assert_eq!(format_of(&s, frame, 1, 2).fill, Some(CYAN));
    assert_eq!(format_of(&s, frame, 2, 2).leader, CellLeader::Dots);
    assert!(format_of(&s, frame, 2, 2).protected);
    (s, frame)
}

fn go(s: &mut Scenario, frame: FrameId, row: usize, column: usize) {
    let flow = cell(s.document(), frame, row, column);
    s.act("caret to a cell", move |rt| {
        rt.send(Message::Page(PageAction::MoveTo {
            position: at(flow, 0, 0),
            page: 1,
            extend: false,
        }));
    });
}

fn select_cells(s: &mut Scenario, frame: FrameId, anchor: (usize, usize), focus: (usize, usize)) {
    s.act("select cells", move |rt| {
        rt.send(Message::Page(PageAction::SelectCells {
            frame,
            anchor,
            focus,
        }));
    });
}

fn square_pasted_keeps_the_destination(name: &'static str, rtf: Option<&str>) {
    let (mut s, frame) = destination(name);
    let before: Vec<CellFormat> = table_of(&s, frame)
        .cells
        .iter()
        .map(|cell| cell.format)
        .collect();
    // a (bold, no fill) lands on (1, 1); b (green) on (1, 2).
    go(&mut s, frame, 1, 1);
    paste(
        &mut s,
        "Paste the HTML in a cell",
        SQUARE_TEXT,
        Some(SQUARE_HTML),
        rtf,
    );
    assert_eq!(only_table(&s), frame);
    assert_eq!(
        grid(&s, frame),
        texts(&[&["A1", "B1", "C1"], &["A2", "a", "b"], &["A3", "c", "d"]])
    );
    assert_eq!(
        shown(&s, frame, 1, 1)[0].runs,
        [("a".to_owned(), true, false, false, false, None)]
    );
    assert_eq!(shown(&s, frame, 2, 2), [plain("d", Some(Alignment::Right))]);
    let mut expected = before;
    expected[5].fill = Some(GREEN);
    let after: Vec<CellFormat> = table_of(&s, frame)
        .cells
        .iter()
        .map(|cell| cell.format)
        .collect();
    assert_eq!(after, expected, "lines, leader, protection, and fills");
    let path = s.save_sam("SHCELL.SAM");
    let s = s.reopen(&path);
    let frame = only_table(&s);
    assert_eq!(
        grid(&s, frame),
        texts(&[&["A1", "B1", "C1"], &["A2", "a", "b"], &["A3", "c", "d"]])
    );
    assert_eq!(format_of(&s, frame, 1, 1).fill, Some(YELLOW));
    assert_eq!(format_of(&s, frame, 1, 2).fill, Some(GREEN));
}

#[test]
fn spreadsheet_paste_in_a_cell_keeps_lines_and_fill() {
    square_pasted_keeps_the_destination("sheet-cell", None);
}

#[test]
fn spreadsheet_paste_in_a_cell_uses_the_html_even_when_rich_text_is_offered() {
    square_pasted_keeps_the_destination(
        "sheet-cell-rtf-html",
        Some("{\\rtf1 {\\b everything}\\par in one cell}"),
    );
}

#[test]
fn spreadsheet_paste_status_in_a_cell_reads_cells_pasted() {
    let (mut s, frame) = destination("sheet-cell-status");
    go(&mut s, frame, 0, 0);
    paste_and_status(&mut s, SQUARE_TEXT, SQUARE_HTML, "Cells pasted");
}

#[test]
fn spreadsheet_paste_adds_rows_drops_extra_columns_and_does_not_join() {
    let (mut s, frame) = destination("sheet-cell-grow");
    // The 4 × 3 sheet from (2, 1): two columns fit, three rows are added.
    go(&mut s, frame, 2, 1);
    paste(
        &mut s,
        "Paste past the end",
        SHEET_TEXT,
        Some(SHEET_HTML),
        None,
    );
    assert_eq!(
        grid(&s, frame),
        texts(&[
            &["A1", "B1", "C1"],
            &["A2", "B2", "C2"],
            &["A3", "Stock & orders", ""],
            &["", "North\nDepot", "1,234"],
            &["", "Total", ""],
            &["", "", "$7.50"],
        ])
    );
    for row in 0..6 {
        for column in 0..3 {
            assert_eq!(
                span_of(&s, frame, row, column),
                CellSpan::SINGLE,
                "({row}, {column}) is not joined"
            );
            assert_eq!(
                format_of(&s, frame, row, column).lines,
                ALL_LINES,
                "lines of ({row}, {column}), added rows included"
            );
        }
    }
    assert_eq!(format_of(&s, frame, 2, 1).fill, Some(YELLOW));
    assert_eq!(format_of(&s, frame, 4, 1).fill, Some(CYAN));
    assert_eq!(
        shown(&s, frame, 3, 2),
        [plain("1,234", Some(Alignment::Right))]
    );
    let path = s.save_sam("SHGROW.SAM");
    s.reopen(&path);
}

#[test]
fn spreadsheet_paste_over_selected_cells_repeats_the_block() {
    let (mut s, frame) = destination("sheet-cell-repeat");
    select_cells(&mut s, frame, (0, 0), (2, 1));
    let row = "<table><tr><td>x</td><td><i>y</i></td></tr></table>";
    paste(
        &mut s,
        "Paste a row over six cells",
        "x\ty\n",
        Some(row),
        None,
    );
    assert_eq!(
        grid(&s, frame),
        texts(&[&["x", "y", "C1"], &["x", "y", "C2"], &["x", "y", "C3"]])
    );
    assert_eq!(format_of(&s, frame, 1, 1).fill, Some(YELLOW));
}

#[test]
fn spreadsheet_paste_of_tabbed_text_alone_fills_cells_and_keeps_lines() {
    let (mut s, frame) = destination("sheet-cell-tabbed");
    go(&mut s, frame, 1, 1);
    paste(&mut s, "Paste tabbed text in a cell", TABBED, None, None);
    assert_eq!(
        grid(&s, frame),
        texts(&[&["A1", "B1", "C1"], &["A2", "p", "q"], &["A3", "r", "s"]])
    );
    for row in 0..3 {
        for column in 0..3 {
            assert_eq!(format_of(&s, frame, row, column).lines, ALL_LINES);
        }
    }
    assert_eq!(format_of(&s, frame, 1, 1).fill, Some(YELLOW));
    assert_eq!(format_of(&s, frame, 1, 2).fill, Some(CYAN));
    assert_eq!(format_of(&s, frame, 2, 2).leader, CellLeader::Dots);
    assert!(format_of(&s, frame, 2, 2).protected);
}

#[test]
fn spreadsheet_paste_of_rich_text_with_tabbed_text_fills_cells() {
    let (mut s, frame) = destination("sheet-cell-rtf-tabbed");
    go(&mut s, frame, 1, 1);
    paste(
        &mut s,
        "Paste rich text with tabbed text in a cell",
        TABBED,
        None,
        Some("{\\rtf1 p\\tab q\\par r\\tab s}"),
    );
    assert_eq!(
        grid(&s, frame),
        texts(&[&["A1", "B1", "C1"], &["A2", "p", "q"], &["A3", "r", "s"]])
    );
    assert_eq!(format_of(&s, frame, 1, 1).fill, Some(YELLOW));
    assert_eq!(format_of(&s, frame, 1, 2).lines, ALL_LINES);
}

#[test]
fn spreadsheet_paste_of_rich_text_without_tabs_in_a_cell_is_unchanged() {
    let (mut s, frame) = destination("sheet-cell-rtf-plain");
    go(&mut s, frame, 0, 0);
    paste(
        &mut s,
        "Paste untabbed rich text in a cell",
        "Rich words",
        None,
        Some("{\\rtf1 {\\b Rich} words}"),
    );
    assert_eq!(
        grid(&s, frame),
        texts(&[
            &["Rich words\nA1", "B1", "C1"],
            &["A2", "B2", "C2"],
            &["A3", "B3", "C3"]
        ])
    );
    assert!(
        shown(&s, frame, 0, 0)[0]
            .runs
            .iter()
            .any(|run| run.0 == "Rich" && run.1),
        "{:?}",
        shown(&s, frame, 0, 0)
    );
}

// ---- 6. Frames, headers, footnotes --------------------------------------------

#[test]
fn spreadsheet_paste_goes_into_a_selected_empty_text_frame() {
    let mut s = Scenario::new_document("sheet-frame");
    s.clean_folder();
    s.type_text("Beside a frame");
    s.command_act(CommandId::Frame);
    s.act("Create the frame", |rt| {
        rt.send(Message::CreateFrame(CreateFrameAction::Create));
    });
    let frame = *s.document().frame_stack().last().unwrap();
    s.no_change("select the frame", move |rt| {
        rt.send(Message::Frame(FrameAction::Select {
            frame,
            page: 1,
            extend: false,
        }));
    });
    let frames = s.document().frame_stack().len();
    let placement = s.document().frame(frame).unwrap().placement;
    paste(
        &mut s,
        "Paste into the empty frame",
        SHEET_TEXT,
        Some(SHEET_HTML),
        None,
    );
    assert_eq!(s.document().frame_stack().len(), frames, "no new frame");
    assert_eq!(only_table(&s), frame);
    assert_eq!(s.document().frame(frame).unwrap().placement, placement);
    assert_eq!(s.main_text(), "Beside a frame");
    expect_sheet(&s, frame);
    let path = s.save_sam("SHFRAME.SAM");
    let s = s.reopen(&path);
    let frame = only_table(&s);
    expect_sheet(&s, frame);
}

fn paste_as_text_in_the_callers_flow(s: &mut Scenario, what: &str) {
    let flow = s.app().page_selection.focus.flow;
    assert_ne!(flow, s.main_flow(), "{what}: the caret left the main text");
    let main = s.main_text();
    paste(s, what, SQUARE_TEXT, Some(SQUARE_HTML), None);
    expect_no_table(s);
    let text = flow_text(s.app(), flow);
    assert!(
        text.contains("a\tb") && text.contains("c\td"),
        "{what}: {text:?}"
    );
    assert_eq!(s.main_text(), main, "{what}: the main text is untouched");
}

#[test]
fn spreadsheet_paste_in_frame_text_is_text() {
    let mut s = Scenario::new_document("sheet-frame-text");
    s.type_text("Main");
    s.command_act(CommandId::Frame);
    s.act("Create the frame", |rt| {
        rt.send(Message::CreateFrame(CreateFrameAction::Create));
    });
    let frame = *s.document().frame_stack().last().unwrap();
    s.no_change("select the frame", move |rt| {
        rt.send(Message::Frame(FrameAction::Select {
            frame,
            page: 1,
            extend: false,
        }));
    });
    s.act("type in the frame", |rt| {
        rt.send(Message::Frame(FrameAction::EnterText { at: None }));
    });
    paste_as_text_in_the_callers_flow(&mut s, "Paste in a frame's text");
}

#[test]
fn spreadsheet_paste_in_a_footnote_is_text() {
    let mut s = Scenario::new_document("sheet-footnote");
    s.type_text("Main");
    s.command_act(CommandId::Footnote);
    paste_as_text_in_the_callers_flow(&mut s, "Paste in a footnote");
}

#[test]
fn spreadsheet_paste_in_a_header_is_text() {
    let mut s = Scenario::new_document("sheet-header");
    s.type_text("Main");
    s.command_act(CommandId::GoToHeader);
    paste_as_text_in_the_callers_flow(&mut s, "Paste in a header");
}

// ---- 7. Paste Special ---------------------------------------------------------

fn rows(s: &Scenario) -> Vec<(&'static str, String)> {
    s.app()
        .paste_special
        .as_ref()
        .map(|panel| {
            panel
                .formats
                .iter()
                .map(|format| (format.name(), format.pastes_as()))
                .collect()
        })
        .unwrap_or_default()
}

fn open_paste_special(s: &mut Scenario, html: &str) {
    let html = html.to_owned();
    s.no_change("Edit > Paste Special", move |rt| {
        offer(rt, SQUARE_TEXT, Some(&html), None);
        rt.send(Message::Command(CommandId::PasteSpecial));
    });
}

#[test]
fn spreadsheet_paste_special_html_row_makes_a_table_and_text_row_does_not() {
    let mut s = Scenario::new_document("sheet-special");
    s.type_text("Here: ");
    open_paste_special(&mut s, SQUARE_HTML);
    assert_eq!(
        rows(&s),
        [
            ("Text", "as text".to_owned()),
            ("HTML", "as a table".to_owned())
        ]
    );
    s.act("redraw the panel", |rt| {
        rt.redraw();
    });
    s.edit("Paste the Text row", |rt| {
        rt.send(Message::PasteSpecial(PasteSpecialAction::Paste(Some(0))));
    });
    expect_no_table(&s);
    assert!(
        s.main_text().starts_with("Here: a\tb"),
        "{:?}",
        s.main_text()
    );

    s.caret_to_end();
    open_paste_special(&mut s, SQUARE_HTML);
    let undo = s.app().history.undo_len();
    s.edit("Paste the HTML row", |rt| {
        rt.send(Message::PasteSpecial(PasteSpecialAction::Paste(Some(1))));
    });
    assert_eq!(s.app().history.undo_len(), undo + 1);
    assert!(s.app().paste_special.is_none(), "the panel closes");
    let frame = only_table(&s);
    assert_eq!(grid(&s, frame), texts(&[&["a", "b"], &["c", "d"]]));
    assert_eq!(format_of(&s, frame, 0, 0).lines, ALL_LINES);
    assert_eq!(format_of(&s, frame, 0, 1).fill, Some(GREEN));
}

#[test]
fn spreadsheet_paste_special_html_row_reads_as_text_for_prose() {
    let mut s = Scenario::new_document("sheet-special-prose");
    open_paste_special(&mut s, "<p>Intro</p><table><tr><td>a<td>b</table>");
    assert_eq!(rows(&s)[1], ("HTML", "as text".to_owned()));
}

#[test]
fn spreadsheet_paste_special_rows_in_a_table_cell() {
    let (mut s, frame) = destination("sheet-special-cell");
    go(&mut s, frame, 1, 1);
    open_paste_special(&mut s, SQUARE_HTML);
    s.edit("Paste the HTML row in a cell", |rt| {
        rt.send(Message::PasteSpecial(PasteSpecialAction::Paste(Some(1))));
    });
    assert_eq!(
        grid(&s, frame),
        texts(&[&["A1", "B1", "C1"], &["A2", "a", "b"], &["A3", "c", "d"]])
    );
    assert_eq!(format_of(&s, frame, 1, 1).fill, Some(YELLOW));
    assert_eq!(format_of(&s, frame, 1, 2).lines, ALL_LINES);
}

// ---- 8. Paste as Plain Text ---------------------------------------------------

#[test]
fn spreadsheet_paste_as_plain_text_makes_no_table() {
    let mut s = Scenario::new_document("sheet-plain");
    s.type_text("Here: ");
    s.edit("Paste as Plain Text", |rt| {
        offer(rt, SQUARE_TEXT, Some(SQUARE_HTML), None);
        rt.send(Message::Command(CommandId::PastePlainText));
    });
    expect_no_table(&s);
    let main = s.main_text();
    assert!(
        main.starts_with("Here: a\tb") && main.contains("c\td"),
        "{main:?}"
    );
}
