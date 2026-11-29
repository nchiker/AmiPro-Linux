//! Helpers the tests in several modules share.

use std::path::PathBuf;
use std::time::Duration;

use crate::*;

pub(crate) fn test_app(document: Document, location: DocumentLocation) -> AmiProApp {
    let mut app = AmiProApp {
        core: cosmic::Core::default(),
        #[cfg(feature = "page-surface")]
        shift: false,
        #[cfg(feature = "page-surface")]
        control: false,
        #[cfg(feature = "page-surface")]
        last_find: None,
        #[cfg(feature = "page-surface")]
        spelling: spelling::Spelling::default(),
        #[cfg(feature = "page-surface")]
        field_variables: std::collections::BTreeMap::new(),
        sessions: vec![DocumentSession::new(1, document, location, "Ready".into())],
        tab_model: segmented_button::SingleSelectModel::default(),
        active_session: 0,
        next_session_id: 2,
        pending_close: None,
        import_dialog: None,
        close_after_save: None,
        styles_visible: false,
        rail: RailState::default(),
        workspace: WorkspaceState::default(),
        preferences: Preferences::default(),
        settings: None,
        #[cfg(feature = "page-surface")]
        updates: updates_panel::UpdatesState::default(),
        #[cfg(feature = "page-surface")]
        help: help_panel::HelpState::default(),
        #[cfg(feature = "page-surface")]
        update_backend: Arc::new(updates::OfflineBackend),
        #[cfg(feature = "page-surface")]
        recovery: recovery_panel::RecoveryState::default(),
        toolbar_editor: None,
        preferences_dialog: None,
        new_document_dialog: None,
        revert_pending: false,
        password_dialog: None,
        clean_screen: false,
        #[cfg(feature = "page-surface")]
        special_character: false,
        #[cfg(feature = "page-surface")]
        font_families: Vec::new(),
        #[cfg(feature = "page-surface")]
        fast_format_ask: None,
        about: About::default(),
        show_about: false,
        help_drawer: None,
        quit_requested: false,
        clipboard_has_text: None,
        #[cfg(feature = "page-surface")]
        clipboard_has_image: None,
        #[cfg(feature = "page-surface")]
        cell_clipboard: None,
        #[cfg(feature = "page-surface")]
        draw_memory: None,
        #[cfg(feature = "page-surface")]
        draw_clipboard: None,
        page_keyboard: 0,
        #[cfg(feature = "page-surface")]
        page_surface: false,
    };
    app.sync_tab_model();
    app
}

/// A scratch directory for one test.
pub(crate) fn scratch_directory(label: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "amipro-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    directory
}

pub(crate) fn send_message(app: &mut AmiProApp, message: Message) {
    drop(cosmic::Application::update(app, message));
}

pub(crate) fn cursor(position_line: usize, selection_line: Option<usize>) -> text_editor::Cursor {
    text_editor::Cursor {
        position: text_editor::Position {
            line: position_line,
            column: 0,
        },
        selection: selection_line.map(|line| text_editor::Position { line, column: 0 }),
    }
}

/// Inline objects in the main flow, and flows other than frame text (the
/// main flow plus floating headers' flows).
pub(crate) fn object_counts(document: &Document) -> (usize, usize) {
    (
        document
            .paragraphs()
            .iter()
            .map(|paragraph| paragraph.objects.len())
            .sum(),
        document.flows().count() - document.frames().count(),
    )
}

pub(crate) fn assert_editor_matches_model(app: &AmiProApp) {
    assert_eq!(
        app.editor.text(),
        app.document.plain_text(),
        "visible editor text"
    );
    app.document.validate().unwrap();
}

/// "Lead é 🙂" / "Anchor\u{FFFC} line" with a With para above frame, made
/// through the create command.
pub(crate) fn anchored_frame_document() -> (Document, amipro_document::FrameId) {
    use amipro_editing::{Command, NewFrameContent, TextPosition, apply};
    let document = Document::from_plain_text("Lead é 🙂\nAnchor line");
    let applied = apply(
        &document,
        &Command::CreateFrame {
            placement: amipro_document::Placement::BelowParagraph {
                x_offset: 0,
                size: amipro_document::Size {
                    width: 2_880,
                    height: 1_440,
                },
            },
            style: amipro_document::FrameStyle {
                wrap: amipro_document::Wrap::NoWrapAround,
                ..amipro_document::FrameStyle::default()
            },
            content: NewFrameContent::Text,
            anchor: Some(TextPosition {
                flow: document.main_flow_id(),
                paragraph: 1,
                byte: "Anchor".len(),
            }),
            layout: None,
        },
    )
    .unwrap();
    let frame = *applied.report.frames.iter().next().unwrap();
    applied.document.validate().unwrap();
    (applied.document, frame)
}

/// Private SAM named by `AMIPRO_PERF_SAM`, or a synthetic 350-paragraph
/// document when the corpus is unavailable.
pub(crate) fn performance_fixture() -> Document {
    if let Some(path) = std::env::var_os("AMIPRO_PERF_SAM") {
        amipro_formats::import_sam_path(path).unwrap().document
    } else {
        Document::from_plain_text(
            &(0..350)
                .map(|index| {
                    format!(
                        "paragraph {index:03} cafe 🙂 with enough representative text for editing"
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}

pub(crate) fn latency_summary(samples: &mut [Duration]) -> String {
    samples.sort_unstable();
    let percentile =
        |numerator: usize| samples[(samples.len() - 1) * numerator / 100].as_secs_f64() * 1_000.0;
    format!(
        "median {:.3} ms, p95 {:.3} ms, worst {:.3} ms",
        percentile(50),
        percentile(95),
        samples.last().unwrap().as_secs_f64() * 1_000.0,
    )
}

pub(crate) fn object_fixture_document() -> Document {
    use amipro_document::{BreakKind, HeaderFooterKind, PageSides};
    use amipro_editing::{Command, TextPosition, apply};

    let document = Document::with_paragraphs([
        ("Intro é", StyleId(1)),
        ("abc 🙂", StyleId(2)),
        ("Tail", StyleId(1)),
    ]);
    let at = |byte| TextPosition {
        flow: document.main_flow_id(),
        paragraph: 1,
        byte,
    };
    let document = apply(
        &document,
        &Command::InsertBreak {
            at: at(1),
            kind: BreakKind::Page,
            centre: false,
            layout: None,
        },
    )
    .unwrap()
    .document;
    let document = apply(
        &document,
        &Command::InsertFloatingHeaderFooter {
            at: at(5),
            kind: HeaderFooterKind::Header,
            pages: PageSides::All,
        },
    )
    .unwrap()
    .document;
    document.validate().unwrap();
    document
}
