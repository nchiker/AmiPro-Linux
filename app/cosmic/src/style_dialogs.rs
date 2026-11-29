//! Ami Pro's Style menu dialogs under Format › Styles ▸ (`UI_SPEC.md` §14,
//! approved 2026-10-13): Create Style, Style Management, Use Another Style
//! Sheet, and Modify Style. Each follows Ami Pro 3.1's dialog (VM
//! screenshots outside Git: `createstyle.png`, `st1mgmt.png`,
//! `st1use2-crop.png`, `modstyle.png`) and applies its change through one
//! editing command, one undo step.

use std::collections::BTreeMap;

use amipro_document::{ParagraphStyle, StyleId, StyleOrigin};
use cosmic::iced::Length;
use cosmic::{Element, widget};

use crate::Message;

/// Create Style's name field, which takes the keyboard when it opens.
pub const CREATE_STYLE_FIELD: &str = "create-style-name";

/// A style's name as the dialogs list it: Ami Pro marks the styles stored
/// in the document with a bullet (Style Management's "Styles in document").
pub fn listed_name(style: &ParagraphStyle) -> String {
    match style.origin {
        StyleOrigin::Document => format!("• {}", style.name),
        StyleOrigin::Sheet | StyleOrigin::Missing => style.name.clone(),
    }
}

/// The styles a dialog lists: every style Ami Pro has (a name defined
/// nowhere is not one), by name.
pub fn listed_styles(styles: &BTreeMap<StyleId, ParagraphStyle>) -> Vec<(StyleId, String)> {
    let mut listed: Vec<_> = styles
        .values()
        .filter(|style| style.origin != StyleOrigin::Missing)
        .map(|style| (style.id, listed_name(style)))
        .collect();
    listed.sort_by_key(|(id, _)| styles[id].name.to_lowercase());
    listed
}

/// Format › Styles › Create Style…: a new style named `name`, based on a
/// listed style or on the caret paragraph (its style with its own
/// paragraph formatting: Ami Pro's "Selected text").
#[derive(Clone, Debug, PartialEq)]
pub struct CreateStyle {
    pub name: String,
    pub styles: Vec<(StyleId, String)>,
    /// The listed style chosen as the base.
    pub based_on: usize,
    pub selected_text: bool,
}

impl CreateStyle {
    /// The dialog over `styles`, offering `current` (the caret paragraph's
    /// style) as the base, as Ami Pro does.
    pub fn new(styles: &BTreeMap<StyleId, ParagraphStyle>, current: Option<StyleId>) -> Self {
        let listed = listed_styles(styles);
        let based_on = current
            .and_then(|current| listed.iter().position(|(id, _)| *id == current))
            .unwrap_or(0);
        Self {
            name: String::new(),
            styles: listed,
            based_on,
            selected_text: false,
        }
    }

    pub fn base(&self) -> Option<StyleId> {
        self.styles.get(self.based_on).map(|(id, _)| *id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CreateAction {
    Name(String),
    BasedOn(usize),
    SelectedText(bool),
    Create,
    /// Create, then open Modify Style on the new style (Ami Pro's Modify).
    Modify,
    Cancel,
}

/// The Create Style dialog. `problem` says why the name cannot be used;
/// Create waits for a name that can.
pub fn create_style_dialog(
    state: &CreateStyle,
    problem: Option<&'static str>,
    modify: bool,
) -> Element<'static, Message> {
    let names: Vec<String> = state.styles.iter().map(|(_, name)| name.clone()).collect();
    let ready = problem.is_none() && !state.name.is_empty();
    let choose = |selected_text| Message::CreateStyle(CreateAction::SelectedText(selected_text));
    let mut controls: Vec<Element<'static, Message>> = vec![
        widget::text::body("New style").into(),
        widget::text_input("Name", state.name.clone())
            .id(widget::Id::new(CREATE_STYLE_FIELD))
            .on_input(|name| Message::CreateStyle(CreateAction::Name(name)))
            .on_submit_maybe(ready.then_some(|_| Message::CreateStyle(CreateAction::Create)))
            .width(Length::Fill)
            .into(),
    ];
    if let Some(problem) = problem.filter(|_| !state.name.is_empty()) {
        controls.push(widget::text::caption(sentence(problem)).into());
    }
    controls.extend([
        widget::text::body("Based on").into(),
        widget::row::with_children(vec![
            widget::radio("Style", false, Some(state.selected_text), choose).into(),
            widget::dropdown(names, Some(state.based_on), |index| {
                Message::CreateStyle(CreateAction::BasedOn(index))
            })
            .width(Length::Fill)
            .into(),
        ])
        .spacing(12)
        .align_y(cosmic::iced::Alignment::Center)
        .into(),
        widget::radio("Selected text", true, Some(state.selected_text), choose).into(),
    ]);
    let mut dialog = widget::dialog()
        .title("Create Style")
        .control(widget::column::with_children(controls).spacing(8))
        .primary_action(
            widget::button::suggested("Create")
                .on_press_maybe(ready.then_some(Message::CreateStyle(CreateAction::Create))),
        )
        .secondary_action(
            widget::button::standard("Cancel").on_press(Message::CreateStyle(CreateAction::Cancel)),
        );
    if modify {
        dialog = dialog.tertiary_action(
            widget::button::standard("Modify…")
                .on_press_maybe(ready.then_some(Message::CreateStyle(CreateAction::Modify))),
        );
    }
    dialog.into()
}

/// A list of names as selectable rows, the chosen one selected, at most
/// `height` tall; names defined nowhere show in the error colour, as Ami
/// Pro shows them red.
fn list<'a>(
    rows: Vec<(StyleId, String)>,
    selected: Option<StyleId>,
    on_select: impl Fn(StyleId) -> Message + 'a,
    empty: &'static str,
    height: f32,
    error: bool,
) -> Element<'a, Message> {
    if rows.is_empty() {
        return widget::container(widget::text::caption(empty))
            .padding(8)
            .height(Length::Fixed(height))
            .into();
    }
    let colour = error.then(|| {
        cosmic::iced::Color::from(cosmic::theme::active().cosmic().destructive_text_color())
    });
    let rows: Vec<Element<'a, Message>> = rows
        .into_iter()
        .map(|(id, name)| {
            let mut label = widget::text::body(name);
            if let Some(colour) = colour {
                label = label.class(cosmic::theme::Text::Color(colour));
            }
            widget::button::custom(label)
                .class(cosmic::theme::Button::ListItem([6.0; 4]))
                .selected(selected == Some(id))
                .padding([4, 8])
                .width(Length::Fill)
                .on_press(on_select(id))
                .into()
        })
        .collect();
    widget::scrollable(widget::column::with_children(rows).spacing(2))
        .height(Length::Fixed(height))
        .into()
}

/// An editing message as a sentence: its first letter in upper case.
pub fn sentence(message: &str) -> String {
    let mut characters = message.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

/// Format › Styles › Style Management… (VM fixture ST1): the styles stored
/// in the document, the style sheet's, and the names defined nowhere.
/// `sheet` is the style sheet as read from its file, for Revert; `None`
/// when the file was not found.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleManagement {
    pub selected: Option<StyleId>,
    pub sheet: Option<amipro_document::StyleSheet>,
}

impl StyleManagement {
    /// The sheet's version of `style`, by name, for Revert.
    pub fn sheet_version(&self, style: &ParagraphStyle) -> Option<&ParagraphStyle> {
        self.sheet
            .as_ref()?
            .styles
            .iter()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&style.name))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ManagementAction {
    Select(StyleId),
    /// `<< Move <<`: a sheet style becomes stored in the document.
    MoveToDocument,
    /// The style sheet's version again, for a sheet style the document
    /// changed.
    Revert,
    /// A document style's paragraphs format as Body Text; a changed sheet
    /// style takes the sheet's version again (ST1).
    Remove,
    Close,
}

pub fn style_management_dialog(
    state: &StyleManagement,
    styles: &BTreeMap<StyleId, ParagraphStyle>,
    sheet_name: Option<&str>,
) -> Element<'static, Message> {
    let group = |origin| -> Vec<(StyleId, String)> {
        let mut names: Vec<_> = styles
            .values()
            .filter(|style| style.origin == origin)
            .map(|style| (style.id, style.name.clone()))
            .collect();
        names.sort_by_key(|(_, name)| name.to_lowercase());
        names
    };
    let select = |id| Message::StyleManagement(ManagementAction::Select(id));
    let column = |title: &'static str, rows, empty| -> Element<'static, Message> {
        widget::column::with_children(vec![
            widget::text::heading(title).into(),
            list(rows, state.selected, select, empty, 200.0, false),
        ])
        .spacing(4)
        .width(Length::Fill)
        .into()
    };
    let selected = state.selected.and_then(|id| styles.get(&id));
    let action = |label: &'static str, enabled: bool, action| -> Element<'static, Message> {
        widget::button::standard(label)
            .on_press_maybe(enabled.then_some(Message::StyleManagement(action)))
            .into()
    };
    let from_document = selected.is_some_and(|style| style.origin == StyleOrigin::Document);
    let revertible = selected
        .filter(|style| style.origin == StyleOrigin::Document)
        .is_some_and(|style| state.sheet_version(style).is_some());
    let mut controls: Vec<Element<'static, Message>> = vec![
        widget::text::body(match sheet_name {
            Some(name) => format!("Style sheet: {name}"),
            None => "No style sheet".into(),
        })
        .into(),
        widget::row::with_children(vec![
            column(
                "Styles in document",
                group(StyleOrigin::Document),
                "None stored in the document",
            ),
            column(
                "Styles in style sheet",
                group(StyleOrigin::Sheet),
                "No style sheet styles",
            ),
        ])
        .spacing(16)
        .into(),
    ];
    let missing = group(StyleOrigin::Missing);
    if !missing.is_empty() {
        controls.push(
            widget::column::with_children(vec![
                widget::text::heading("Defined nowhere (formatted as Body Text)").into(),
                list(
                    missing.clone(),
                    state.selected,
                    select,
                    "",
                    (missing.len() as f32 * 30.0).min(120.0),
                    true,
                ),
            ])
            .spacing(4)
            .into(),
        );
    }
    controls.push(
        widget::row::with_children(vec![
            action(
                "<< Move <<",
                selected.is_some_and(|style| style.origin == StyleOrigin::Sheet),
                ManagementAction::MoveToDocument,
            ),
            action("Revert", revertible, ManagementAction::Revert),
            action("Remove", from_document, ManagementAction::Remove),
        ])
        .spacing(8)
        .into(),
    );
    widget::dialog()
        .title("Style Management")
        .control(widget::column::with_children(controls).spacing(12))
        .primary_action(
            widget::button::suggested("Close")
                .on_press(Message::StyleManagement(ManagementAction::Close)),
        )
        .into()
}

/// Format › Styles › Use Another Style Sheet… (ST1B): the style sheets in
/// the style-sheet folders, listed by description as Ami Pro's "List by
/// description" does, or by file name.
#[derive(Clone, Debug, PartialEq)]
pub struct UseStyleSheet {
    /// Each sheet's path and description (its file name when it has none).
    pub sheets: Vec<(std::path::PathBuf, String)>,
    pub selected: Option<usize>,
    pub by_description: bool,
    pub folders: Vec<std::path::PathBuf>,
}

impl UseStyleSheet {
    /// The `.sty` files in `folders`, each read for its description.
    pub fn new(folders: Vec<std::path::PathBuf>) -> Self {
        let mut sheets = Vec::new();
        for folder in &folders {
            let Ok(entries) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let is_sheet = path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("sty"));
                if !is_sheet || sheets.iter().any(|(known, _)| *known == path) {
                    continue;
                }
                let description = std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| amipro_formats::style_sheet_description(&bytes))
                    .unwrap_or_default();
                sheets.push((path, description));
            }
        }
        sheets.sort_by_key(|(path, _)| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        });
        Self {
            sheets,
            selected: None,
            by_description: true,
            folders,
        }
    }

    fn label(&self, index: usize) -> String {
        let (path, description) = &self.sheets[index];
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if self.by_description && !description.is_empty() {
            description.clone()
        } else {
            name
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UseSheetAction {
    Select(usize),
    ByDescription(bool),
    /// Choose a sheet anywhere with the file chooser; its folder joins the
    /// style-sheet folders.
    Browse,
    Apply,
    Cancel,
}

pub fn use_style_sheet_dialog(
    state: &UseStyleSheet,
    current: Option<&str>,
) -> Element<'static, Message> {
    let mut order: Vec<usize> = (0..state.sheets.len()).collect();
    order.sort_by_key(|index| state.label(*index).to_lowercase());
    let rows: Vec<Element<'static, Message>> = order
        .into_iter()
        .map(|index| {
            widget::button::custom(widget::text::body(state.label(index)))
                .class(cosmic::theme::Button::ListItem([6.0; 4]))
                .selected(state.selected == Some(index))
                .padding([4, 8])
                .width(Length::Fill)
                .on_press(Message::UseStyleSheet(UseSheetAction::Select(index)))
                .into()
        })
        .collect();
    let list: Element<'static, Message> = if rows.is_empty() {
        widget::text::caption(if state.folders.is_empty() {
            "No style-sheet folder yet: choose a sheet with Browse…, and its folder is remembered."
        } else {
            "No style sheets in the style-sheet folders."
        })
        .into()
    } else {
        widget::scrollable(widget::column::with_children(rows).spacing(2))
            .height(Length::Fixed(240.0))
            .into()
    };
    let mut controls: Vec<Element<'static, Message>> = vec![
        widget::text::body(format!(
            "Current style sheet: {}",
            current.unwrap_or("none")
        ))
        .into(),
        widget::text::heading("Change to").into(),
        list,
        widget::checkbox(state.by_description)
            .label("List by description")
            .on_toggle(|on| Message::UseStyleSheet(UseSheetAction::ByDescription(on)))
            .into(),
    ];
    if let Some((path, description)) = state.selected.and_then(|index| state.sheets.get(index)) {
        controls.push(
            widget::text::caption(format!(
                "{}{}",
                path.display(),
                if description.is_empty() {
                    String::new()
                } else {
                    format!(": {description}")
                }
            ))
            .into(),
        );
    }
    widget::dialog()
        .title("Use Another Style Sheet")
        .control(widget::column::with_children(controls).spacing(8))
        .primary_action(
            widget::button::suggested("OK").on_press_maybe(
                state
                    .selected
                    .map(|_| Message::UseStyleSheet(UseSheetAction::Apply)),
            ),
        )
        .secondary_action(
            widget::button::standard("Cancel")
                .on_press(Message::UseStyleSheet(UseSheetAction::Cancel)),
        )
        .tertiary_action(
            widget::button::standard("Browse…")
                .on_press(Message::UseStyleSheet(UseSheetAction::Browse)),
        )
        .into()
}

/// Tests of the running app that exercise this module.
#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use crate::*;

    #[test]
    fn save_as_a_style_sheet_writes_a_new_sheet_and_links_the_document_sd1() {
        let directory = std::env::temp_dir().join(format!(
            "amipro-save-sheet-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("REPORT.SAM");
        let mut app = test_app(
            Document::from_plain_text("Text"),
            DocumentLocation::LegacySource(source.clone()),
        );
        assert!(app.command_enabled(CommandId::SaveAsStyleSheet));
        send_message(&mut app, Message::Command(CommandId::SaveAsStyleSheet));
        assert_eq!(app.save_sheet.as_deref(), Some(""));
        assert!(cosmic::Application::dialog(&app).is_some());
        send_message(
            &mut app,
            Message::SaveSheet(SaveSheetAction::Description("Report <sheet>".into())),
        );
        send_message(&mut app, Message::SaveSheet(SaveSheetAction::Choose));
        assert_eq!(
            app.save_sheet, None,
            "the dialog closes for the file chooser"
        );
        // The portal returns a name without an extension: .STY is added.
        let session_id = app.id;
        send_message(
            &mut app,
            Message::SheetDialogFinished {
                contents: false,
                session_id,
                description: "Report <sheet>".into(),
                result: FileDialogResult::Selected(directory.join("REPORT")),
            },
        );
        let written = directory.join("REPORT.STY");
        let bytes = std::fs::read(&written).unwrap();
        let sheet = amipro_formats::read_style_sheet(&bytes, "REPORT.STY").unwrap();
        assert_eq!(sheet.styles.len(), app.document.styles().len());
        assert!(String::from_utf8_lossy(&bytes).contains("[desc]\r\n\tReport <<sheet>\r\n"));
        // Ami Pro links a saved document to the sheet it wrote (SD1).
        assert_eq!(
            app.document.style_sheet().map(|link| link.name.as_str()),
            Some("REPORT.STY")
        );
        assert!(
            app.document
                .styles()
                .values()
                .all(|style| style.origin == amipro_document::StyleOrigin::Sheet)
        );
        assert!(app.dirty);
        assert!(app.status.starts_with("Saved style sheet"));
        // One undo step takes the link back; the sheet stays written.
        send_message(&mut app, Message::Command(CommandId::Undo));
        assert_eq!(app.document.style_sheet(), None);
        assert!(written.exists());
        // An existing file is never replaced.
        send_message(
            &mut app,
            Message::SheetDialogFinished {
                contents: false,
                session_id,
                description: "Again".into(),
                result: FileDialogResult::Selected(written.clone()),
            },
        );
        assert_eq!(std::fs::read(&written).unwrap(), bytes);
        assert!(app.status.contains("already exists"));
        // A dialog says so, and offers the file chooser again with the
        // same description and With contents.
        let problem = app.save_problem.take().expect("a dialog says why");
        assert!(
            problem.title.ends_with("already exists"),
            "{}",
            problem.title
        );
        assert_eq!(
            problem.retry,
            SaveRetry::StyleSheet {
                description: "Again".into(),
                contents: false
            }
        );
        // Neither is a SAM.
        send_message(
            &mut app,
            Message::SheetDialogFinished {
                contents: false,
                session_id,
                description: String::new(),
                result: FileDialogResult::Selected(source.clone()),
            },
        );
        assert!(!source.exists());
        assert!(app.status.contains("ends in .sty"));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn create_style_bases_a_new_style_on_a_style_or_the_caret_paragraph() {
        use style_dialogs::CreateAction;
        let mut document =
            Document::with_paragraphs([("Body", StyleId(1)), ("Heading", StyleId(2))]);
        document.paragraph_mut(1).format.indents = Some(amipro_document::Indents {
            all: 720,
            first: 0,
            rest: 0,
            right: 0,
        });
        let mut app = test_app(document, DocumentLocation::Untitled);
        app.editor.move_to(text_editor::Cursor {
            position: text_editor::Position { line: 1, column: 2 },
            selection: None,
        });
        let heading = app.document.styles()[&StyleId(2)].clone();
        let count = app.document.styles().len();
        send_message(&mut app, Message::Command(CommandId::CreateStyle));
        let state = app.create_style.clone().unwrap();
        assert_eq!(
            state.base(),
            Some(StyleId(2)),
            "the caret paragraph's style"
        );
        // A taken name, letter case aside, is refused before Create.
        send_message(
            &mut app,
            Message::CreateStyle(CreateAction::Name(heading.name.to_uppercase())),
        );
        assert!(cosmic::Application::dialog(&app).is_some());
        send_message(&mut app, Message::CreateStyle(CreateAction::Create));
        assert_eq!(app.document.styles().len(), count);
        send_message(
            &mut app,
            Message::CreateStyle(CreateAction::Name("Mine".into())),
        );
        send_message(&mut app, Message::CreateStyle(CreateAction::Create));
        assert_eq!(app.create_style, None);
        let mine = app
            .document
            .styles()
            .values()
            .find(|style| style.name == "Mine")
            .unwrap()
            .clone();
        assert_eq!(mine.font_size_points, heading.font_size_points);
        assert_eq!(mine.indents, heading.indents);
        assert_eq!(mine.origin, amipro_document::StyleOrigin::Document);
        assert_eq!(
            app.document.paragraphs()[1].style,
            StyleId(2),
            "kept, as in Ami Pro"
        );
        // Selected text: the caret paragraph's own indents join the style,
        // in the same undo step.
        send_message(&mut app, Message::Command(CommandId::CreateStyle));
        send_message(
            &mut app,
            Message::CreateStyle(CreateAction::Name("From text".into())),
        );
        send_message(
            &mut app,
            Message::CreateStyle(CreateAction::SelectedText(true)),
        );
        send_message(&mut app, Message::CreateStyle(CreateAction::Create));
        let from_text = app
            .document
            .styles()
            .values()
            .find(|style| style.name == "From text")
            .unwrap();
        assert_eq!(from_text.indents.all, 720);
        send_message(&mut app, Message::Command(CommandId::Undo));
        assert!(
            !app.document
                .styles()
                .values()
                .any(|style| style.name == "From text")
        );
        assert!(
            app.document
                .styles()
                .values()
                .any(|style| style.name == "Mine")
        );
    }

    #[test]
    fn save_as_a_style_sheet_writes_its_contents_by_default() {
        let directory = scratch_directory("sheet-contents");
        let mut app = test_app(
            Document::from_plain_text("The sheet's own text"),
            DocumentLocation::LegacySource(directory.join("MEMO.SAM")),
        );
        let session_id = app.id;
        send_message(&mut app, Message::Command(CommandId::SaveAsStyleSheet));
        assert!(
            app.save_sheet_contents,
            "Ami Pro's default is With contents"
        );
        // Turned off and on again: what the dialog has when Save… is
        // pressed goes with the chosen file.
        send_message(
            &mut app,
            Message::SaveSheet(SaveSheetAction::Contents(false)),
        );
        assert!(!app.save_sheet_contents);
        send_message(
            &mut app,
            Message::SaveSheet(SaveSheetAction::Contents(true)),
        );
        send_message(&mut app, Message::SaveSheet(SaveSheetAction::Choose));
        for (name, contents) in [("WITH", true), ("WITHOUT", false)] {
            send_message(
                &mut app,
                Message::SheetDialogFinished {
                    session_id,
                    description: String::new(),
                    contents,
                    result: FileDialogResult::Selected(directory.join(name)),
                },
            );
            let bytes = std::fs::read(directory.join(format!("{name}.STY"))).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            // A new document made from the sheet starts with its text.
            let made = amipro_formats::import_sam(&bytes, None, "From sheet")
                .unwrap()
                .document;
            if contents {
                assert!(
                    text.contains("[edoc]\r\nThe sheet's own text\r\n"),
                    "{text}"
                );
                assert!(text.contains("[Embedded]\r\n"));
                assert_eq!(made.plain_text(), "The sheet's own text");
            } else {
                assert!(text.ends_with("[edoc]\r\n"), "{text}");
                assert_eq!(made.plain_text(), "");
            }
        }
        // Opening the dialog again starts with contents on.
        send_message(&mut app, Message::Command(CommandId::SaveAsStyleSheet));
        send_message(
            &mut app,
            Message::SaveSheet(SaveSheetAction::Contents(false)),
        );
        send_message(&mut app, Message::SaveSheet(SaveSheetAction::Cancel));
        send_message(&mut app, Message::Command(CommandId::SaveAsStyleSheet));
        assert!(app.save_sheet_contents);
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// A style sheet file whose Body Text is set in `font` and whose second
    /// style is named `second` at 24 pt.
    fn write_sheet(path: &std::path::Path, font: &str, second: &str, description: &str) {
        let mut styles = amipro_document::default_styles();
        styles.get_mut(&StyleId(1)).unwrap().font_family = font.into();
        let style = styles.get_mut(&StyleId(2)).unwrap();
        style.name = second.into();
        style.font_size_points = 24.0;
        let sheet = amipro_formats::style_sheet(
            &Document::empty("sheet", styles),
            &amipro_formats::SheetOptions {
                contents: false,
                description: description.into(),
                saved_at: 0,
            },
        );
        std::fs::write(path, sheet).unwrap();
    }

    #[test]
    fn style_management_reverts_removes_and_moves_styles_st1() {
        use amipro_document::StyleOrigin;
        use style_dialogs::ManagementAction;
        let directory = scratch_directory("management");
        write_sheet(&directory.join("SHEET.STY"), "Arial", "Title", "Sheet");
        let mut styles = amipro_document::default_styles();
        let style = |id: u64, name: &str, size: f32, origin| {
            let mut style = styles[&StyleId(1)].clone();
            style.id = StyleId(id);
            style.name = name.into();
            style.font_size_points = size;
            style.origin = origin;
            style
        };
        let changed_title = style(2, "Title", 30.0, StyleOrigin::Document);
        let mine = style(4, "Mine", 12.0, StyleOrigin::Document);
        let bullet = style(5, "Bullet", 12.0, StyleOrigin::Sheet);
        styles.get_mut(&StyleId(1)).unwrap().origin = StyleOrigin::Sheet;
        for style in [changed_title, mine, bullet] {
            styles.insert(style.id, style);
        }
        styles.remove(&StyleId(3));
        let mut document = Document::empty("ST1", styles);
        for id in [1, 2, 4, 5] {
            document.push_paragraph("para", StyleId(id));
        }
        document.set_style_sheet(Some(amipro_document::StyleSheetLink {
            name: "sheet.sty".into(),
            layout_from_sheet: true,
        }));
        document.validate().unwrap();
        let mut app = test_app(
            document,
            DocumentLocation::LegacySource(directory.join("ST1.SAM")),
        );
        send_message(&mut app, Message::Command(CommandId::StyleManagement));
        let state = app.style_management.clone().unwrap();
        assert!(state.sheet.is_some(), "found beside the document, any case");
        assert!(cosmic::Application::dialog(&app).is_some());
        let origin = |app: &AmiProApp, id: u64| app.document.styles()[&StyleId(id)].origin;
        // Revert: the changed Title is the sheet's again.
        send_message(
            &mut app,
            Message::StyleManagement(ManagementAction::Select(StyleId(2))),
        );
        send_message(&mut app, Message::StyleManagement(ManagementAction::Revert));
        assert_eq!(origin(&app, 2), StyleOrigin::Sheet, "{}", app.status);
        assert_eq!(app.document.styles()[&StyleId(2)].font_size_points, 24.0);
        // Remove: Mine is defined nowhere and formats as Body Text.
        send_message(
            &mut app,
            Message::StyleManagement(ManagementAction::Select(StyleId(4))),
        );
        send_message(&mut app, Message::StyleManagement(ManagementAction::Remove));
        assert_eq!(origin(&app, 4), StyleOrigin::Missing);
        // << Move <<: Bullet is stored in the document.
        send_message(
            &mut app,
            Message::StyleManagement(ManagementAction::Select(StyleId(5))),
        );
        send_message(
            &mut app,
            Message::StyleManagement(ManagementAction::MoveToDocument),
        );
        assert_eq!(origin(&app, 5), StyleOrigin::Document);
        // Each was one undo step.
        send_message(&mut app, Message::Command(CommandId::Undo));
        send_message(&mut app, Message::Command(CommandId::Undo));
        assert_eq!(origin(&app, 4), StyleOrigin::Document);
        send_message(&mut app, Message::StyleManagement(ManagementAction::Close));
        assert_eq!(app.style_management, None);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn use_another_style_sheet_lists_sheets_by_description_and_applies_one_st1b() {
        use style_dialogs::UseSheetAction;
        let directory = scratch_directory("use-sheet");
        write_sheet(&directory.join("A.STY"), "Arial", "Title", "Zulu sheet");
        write_sheet(
            &directory.join("B.STY"),
            "Courier New",
            "Heading",
            "Alpha sheet",
        );
        std::fs::write(directory.join("NOTES.TXT"), b"not a sheet").unwrap();
        // A document made from a style sheet: its styles are the sheet's.
        let mut document = Document::default();
        for style in document.styles_mut().values_mut() {
            style.origin = amipro_document::StyleOrigin::Sheet;
        }
        document.set_style_sheet(Some(amipro_document::StyleSheetLink {
            name: "OLD.STY".into(),
            layout_from_sheet: true,
        }));
        let mut app = test_app(document, DocumentLocation::Untitled);
        app.preferences.style_folders = vec![directory.clone()];
        send_message(&mut app, Message::Command(CommandId::UseAnotherStyleSheet));
        let state = app.use_sheet.clone().unwrap();
        assert_eq!(state.sheets.len(), 2);
        assert!(
            state
                .sheets
                .iter()
                .any(|(_, description)| description == "Alpha sheet")
        );
        assert!(cosmic::Application::dialog(&app).is_some());
        let b = state
            .sheets
            .iter()
            .position(|(path, _)| path.ends_with("B.STY"))
            .unwrap();
        send_message(&mut app, Message::UseStyleSheet(UseSheetAction::Select(b)));
        send_message(&mut app, Message::UseStyleSheet(UseSheetAction::Apply));
        assert_eq!(app.use_sheet, None);
        assert_eq!(
            app.document.style_sheet().map(|link| link.name.as_str()),
            Some("B.STY")
        );
        let body = app
            .document
            .styles()
            .values()
            .find(|style| style.name == "Body Text")
            .unwrap();
        assert_eq!(body.font_family, "Courier New");
        send_message(&mut app, Message::Command(CommandId::Undo));
        assert_eq!(
            app.document.style_sheet().map(|link| link.name.as_str()),
            Some("OLD.STY")
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn styles_panel_rows_apply_create_rename_and_remove_styles() {
        use amipro_document::StyleOrigin;
        let mut document = Document::with_paragraphs([("One", StyleId(1)), ("Two", StyleId(1))]);
        document.styles_mut().get_mut(&StyleId(2)).unwrap().origin = StyleOrigin::Document;
        let mut app = test_app(document, DocumentLocation::Untitled);
        let name = |app: &AmiProApp, id: u64| app.document.styles()[&StyleId(id)].name.clone();
        // As the panel's right-click menu does: the right press marks the
        // row, then the entry acts on it.
        let row = |app: &mut AmiProApp, id: u64, action| {
            send_message(app, Message::StyleRowContext(Some(StyleId(id))));
            send_message(app, Message::StyleRowMenu(action));
            assert_eq!(app.rail.context_style, None);
        };
        // Apply: the caret paragraph takes the style.
        row(&mut app, 2, StyleRowAction::Apply);
        assert_eq!(app.document.paragraphs()[0].style, StyleId(2));
        // Create Style Based on This: the dialog starts from the row's style.
        row(&mut app, 3, StyleRowAction::CreateBasedOn);
        assert_eq!(app.create_style.as_ref().unwrap().base(), Some(StyleId(3)));
        send_message(
            &mut app,
            Message::CreateStyle(style_dialogs::CreateAction::Cancel),
        );
        // Rename: the dialog refuses a taken name, then renames.
        let taken = name(&app, 1);
        row(&mut app, 2, StyleRowAction::Rename);
        send_message(&mut app, Message::RenameStyle(RenameAction::Name(taken)));
        send_message(&mut app, Message::RenameStyle(RenameAction::Rename));
        assert!(app.rename_style.is_some(), "a taken name is refused");
        send_message(
            &mut app,
            Message::RenameStyle(RenameAction::Name("Renamed".into())),
        );
        assert!(cosmic::Application::dialog(&app).is_some());
        send_message(&mut app, Message::RenameStyle(RenameAction::Rename));
        assert_eq!(app.rename_style, None);
        assert_eq!(name(&app, 2), "Renamed");
        // Remove: a document style is defined nowhere and formats as Body
        // Text; undo brings it back.
        row(&mut app, 2, StyleRowAction::Remove);
        assert_eq!(
            app.document.styles()[&StyleId(2)].origin,
            StyleOrigin::Missing
        );
        send_message(&mut app, Message::Command(CommandId::Undo));
        assert_eq!(
            app.document.styles()[&StyleId(2)].origin,
            StyleOrigin::Document
        );
        // The panel marks the document style with Ami Pro's bullet.
        assert_eq!(
            style_dialogs::listed_name(&app.document.styles()[&StyleId(2)]),
            "• Renamed"
        );
        let _ = cosmic::Application::view(&app);
    }

    #[test]
    fn save_as_a_style_sheet_detaches_an_untitled_document_ss2() {
        let directory =
            std::env::temp_dir().join(format!("amipro-save-sheet-untitled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir(&directory).unwrap();
        let mut app = test_app(Document::default(), DocumentLocation::Untitled);
        send_message(&mut app, Message::Command(CommandId::SaveAsStyleSheet));
        send_message(&mut app, Message::SaveSheet(SaveSheetAction::Cancel));
        assert_eq!(app.save_sheet, None);
        let session_id = app.id;
        send_message(
            &mut app,
            Message::SheetDialogFinished {
                contents: false,
                session_id,
                description: String::new(),
                result: FileDialogResult::Selected(directory.join("NEW.sty")),
            },
        );
        assert!(directory.join("NEW.sty").exists());
        assert_eq!(app.document.style_sheet(), None);
        assert!(
            app.document
                .styles()
                .values()
                .all(|style| style.origin == amipro_document::StyleOrigin::Document)
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_styles_filter_keeps_matching_names_in_order() {
        let document = Document::with_paragraphs([("One", StyleId(1)), ("Two", StyleId(2))]);
        let names = |filter: &str| -> Vec<String> {
            filtered_styles(&document, filter)
                .into_iter()
                .map(|style| style.name.clone())
                .collect()
        };
        let all = names("");
        assert!(all.len() >= 2);
        assert_eq!(names("  "), all);
        let heading: Vec<String> = all
            .iter()
            .filter(|name| name.to_lowercase().contains("head"))
            .cloned()
            .collect();
        assert_eq!(names("HEAD"), heading);
        assert!(names("no such style").is_empty());
    }
}
