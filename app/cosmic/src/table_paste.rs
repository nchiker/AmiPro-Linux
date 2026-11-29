//! A spreadsheet's cells pasted from the clipboard's HTML
//! (`docs/Design/UI_SPEC.md` §51): over a table's cells, or as a new table.

use amipro_document::Alignment;
use amipro_editing::Command;
use amipro_editing::tables::{
    CellBlock, CellData, CellRange, NewTable, TableEdit, TableStyle, TableTarget,
};
use amipro_exchange::html_table::HtmlTable;
use cosmic::iced::clipboard::mime::AllowedMimeTypes;

use crate::table_commands::one_line;
use crate::{AmiProApp, page_editing};

const HTML_TYPE: &str = "text/html";

/// The clipboard's HTML, read by the toolkit as bytes.
#[derive(Clone, Debug)]
pub(crate) struct ClipboardHtml(pub Vec<u8>);

impl TryFrom<(Vec<u8>, String)> for ClipboardHtml {
    type Error = ();

    fn try_from((bytes, mime): (Vec<u8>, String)) -> Result<Self, ()> {
        (mime == HTML_TYPE && !bytes.is_empty())
            .then_some(Self(bytes))
            .ok_or(())
    }
}

impl AllowedMimeTypes for ClipboardHtml {
    fn allowed() -> std::borrow::Cow<'static, [String]> {
        vec![HTML_TYPE.to_owned()].into()
    }
}

/// The table's cells as a block to paste: their text in Table Text, with
/// the bold, italic, underline, strikethrough, colour, alignment, and fill
/// the HTML gave them. The places a joined cell covers are empty.
fn block_of(table: &HtmlTable, document: &amipro_document::Document) -> CellBlock {
    let mut scratch = document.clone();
    let style = scratch.table_text_style();
    let mut rows = vec![vec![None; table.columns]; table.rows];
    for cell in &table.cells {
        let paragraphs = cell
            .paragraphs
            .iter()
            .map(|source| {
                let mut paragraph = scratch.new_paragraph(&source.text, style);
                paragraph.runs.clone_from(&source.runs);
                paragraph.format.alignment = cell.align.filter(|align| *align != Alignment::Left);
                paragraph
            })
            .collect();
        let mut data = CellData {
            paragraphs,
            keep_look: true,
            ..CellData::default()
        };
        data.format.fill = cell.fill;
        rows[cell.row][cell.column] = Some(data);
    }
    CellBlock {
        rows: rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|cell| {
                        cell.unwrap_or_else(|| CellData {
                            keep_look: true,
                            ..CellData::default()
                        })
                    })
                    .collect()
            })
            .collect(),
        origin: (0, 0),
    }
}

impl AmiProApp {
    /// Pastes a table read from the clipboard's HTML: over the cells at the
    /// caret, or as a new table in the main text (replacing a selection) or
    /// in a selected empty text frame. One undo step. False where no table
    /// can go: the paste is then ordinary.
    pub(crate) fn paste_html_table(&mut self, table: &HtmlTable) -> bool {
        if self.table_at().is_some() {
            let block = block_of(table, &self.document);
            self.paste_block_in_table(block);
            return true;
        }
        let Some(target) = self.table_target() else {
            return false;
        };
        let width = match target {
            TableTarget::Frame(frame) => self.table_room(frame),
            TableTarget::Text(_) if self.frame_selection.is_some() => return false,
            TableTarget::Text(_) => Some(self.caret_column_width()),
        };
        let Some(width) = width else {
            return false;
        };
        let spec = NewTable::fitting(table.columns, table.rows, width, one_line(&self.document));
        let delete = (matches!(target, TableTarget::Text(_)) && !self.page_selection.is_caret())
            .then(|| {
                page_editing::edit_command(
                    &self.document,
                    self.page_selection,
                    &page_editing::PageAction::Delete,
                )
            })
            .flatten();
        let session = &mut self.sessions[self.active_session];
        let mut joined = false;
        let mut target = target;
        if let Some(delete) = delete {
            if !session.execute_page_command(&delete) {
                return true;
            }
            joined = true;
            target = TableTarget::Text(session.page_selection.focus);
        }
        if !session.run_page_command(
            &Command::InsertTable {
                target,
                table: spec,
            },
            joined,
        ) {
            return true;
        }
        let frame = match target {
            TableTarget::Frame(frame) => frame,
            TableTarget::Text(_) => match session.document.frame_stack().last() {
                Some(frame) => *frame,
                None => return true,
            },
        };
        // Lines around every cell, so that it reads as a table; then the
        // cells, then the joins.
        let whole = CellRange {
            rows: 0..table.rows,
            columns: 0..table.columns,
        };
        let block = block_of(table, &session.document);
        let mut edits = vec![
            TableEdit::ApplyStyle(TableStyle::Grid),
            TableEdit::PasteCells {
                at: (0, 0),
                block,
                area: None,
                add_rows: false,
            },
        ];
        edits.extend(
            table
                .cells
                .iter()
                .filter(|cell| cell.row_span > 1 || cell.column_span > 1)
                .map(|cell| {
                    TableEdit::Connect(CellRange {
                        rows: cell.row..(cell.row + cell.row_span).min(whole.rows.end),
                        columns: cell.column
                            ..(cell.column + cell.column_span).min(whole.columns.end),
                    })
                }),
        );
        for edit in edits {
            session.amend_page_command(&Command::EditTable { frame, edit });
        }
        session.status = "Table pasted".into();
        true
    }
}
