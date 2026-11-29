//! Document sessions and the selection's shared state.

use crate::test_support::*;
use crate::*;
use amipro_document::{CharacterFormat, CharacterRun};

#[test]
fn document_sessions_keep_independent_content_history_location_and_scroll() {
    let mut first_document = Document::default();
    first_document.title = "First".into();
    first_document.paragraph_mut(0).text = "alpha".into();
    let mut second_document = Document::default();
    second_document.title = "Second".into();
    second_document.paragraph_mut(0).text = "beta".into();
    let mut sessions = vec![
        DocumentSession::new(
            1,
            first_document,
            DocumentLocation::Native(PathBuf::from("/tmp/first.amipro")),
            "First ready".into(),
        ),
        DocumentSession::new(
            2,
            second_document,
            DocumentLocation::LegacySource(PathBuf::from("/tmp/second.SAM")),
            "Second ready".into(),
        ),
    ];
    sessions[0].push_undo();
    sessions[0].dirty = true;
    sessions[0].editor.move_to(text_editor::Cursor {
        position: text_editor::Position { line: 0, column: 4 },
        selection: Some(text_editor::Position { line: 0, column: 1 }),
    });
    sessions[1].editor.move_to(text_editor::Cursor {
        position: text_editor::Position { line: 0, column: 2 },
        selection: None,
    });
    sessions[0].scroll_offset =
        cosmic::iced::widget::scrollable::AbsoluteOffset { x: 12.0, y: 340.0 };

    assert_eq!(sessions[0].document.plain_text(), "alpha");
    assert_eq!(sessions[1].document.plain_text(), "beta");
    assert_eq!(sessions[0].history.undo_len(), 1);
    assert!(!sessions[1].history.can_undo());
    assert_eq!(sessions[0].editor.cursor().position.column, 4);
    assert_eq!(sessions[0].editor.cursor().selection.unwrap().column, 1);
    assert_eq!(sessions[1].editor.cursor().position.column, 2);
    assert!(sessions[1].editor.cursor().selection.is_none());
    assert_ne!(sessions[0].location, sessions[1].location);
    assert!(sessions[0].dirty);
    assert!(!sessions[1].dirty);
    assert_eq!(sessions[0].scroll_offset.y, 340.0);
    assert_eq!(sessions[1].scroll_offset.y, 0.0);
    assert_eq!(
        session_index_for_path(&sessions, std::path::Path::new("/tmp/first.amipro")),
        Some(0)
    );
    assert_eq!(
        session_index_for_path(&sessions, std::path::Path::new("/tmp/second.SAM")),
        Some(1)
    );
    assert_eq!(sessions[0].tab_label(), "first.amipro •");
    assert_eq!(sessions[1].tab_label(), "second.SAM");
}

#[test]
fn selected_character_trait_respects_direct_overrides() {
    let mut document = Document::default();
    document.paragraph_mut(0).text = "bold plain".into();
    document.paragraph_mut(0).runs.push(CharacterRun {
        start: 0,
        end: 4,
        format: CharacterFormat {
            bold: Some(true),
            ..CharacterFormat::default()
        },
    });
    let paragraph = &document.paragraphs()[0];
    let style = &document.styles()[&StyleId(1)];

    assert!(range_has_character_trait(
        paragraph,
        style,
        0,
        4,
        CharacterAttribute::Bold
    ));
    assert!(!range_has_character_trait(
        paragraph,
        style,
        0,
        paragraph.text.len(),
        CharacterAttribute::Bold
    ));
}

#[test]
fn style_state_is_shared_for_uniform_selection_and_mixed_otherwise() {
    let mut document = Document::default();
    document.push_paragraph("Second", StyleId(1));

    assert_eq!(
        selected_paragraph_style(&document, cursor(1, Some(0))),
        Some(StyleId(1))
    );

    document.paragraph_mut(1).style = StyleId(2);
    assert_eq!(
        selected_paragraph_style(&document, cursor(1, Some(0))),
        None
    );
    assert_eq!(
        selected_paragraph_style(&document, cursor(1, None)),
        Some(StyleId(2))
    );
}

#[test]
fn selected_paragraph_range_is_order_independent_and_bounded() {
    assert_eq!(selected_paragraph_range(3, cursor(0, Some(2))), Some(0..=2));
    assert_eq!(
        selected_paragraph_range(3, cursor(99, Some(1))),
        Some(1..=2)
    );
    assert_eq!(selected_paragraph_range(0, cursor(0, None)), None);
}
