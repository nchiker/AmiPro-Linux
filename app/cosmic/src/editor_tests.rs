//! The text editor the page surface replaced.

#[cfg(not(feature = "rich-editor-prototype"))]
use std::hint::black_box;
#[cfg(not(feature = "rich-editor-prototype"))]
use std::time::{Duration, Instant};

use crate::test_support::*;
use crate::*;
#[cfg(not(feature = "rich-editor-prototype"))]
use cosmic::iced::advanced::layout;
#[cfg(not(feature = "rich-editor-prototype"))]
use cosmic::iced::advanced::widget::Tree;

/// In the text editor a first look at the clipboard that finds no text
/// is tried once more; Paste reads the clipboard whatever its state.
#[test]
fn the_text_editor_looks_at_the_clipboard_again() {
    let mut app = test_app(
        Document::from_plain_text("Text"),
        DocumentLocation::Untitled,
    );
    let update = |app: &mut AmiProApp, message| {
        cosmic::iced::runtime::task::into_stream(cosmic::Application::update(app, message))
    };
    assert!(
        update(
            &mut app,
            Message::ClipboardAvailability {
                has_text: false,
                retry: true,
            },
        )
        .is_some()
    );
    assert!(
        update(
            &mut app,
            Message::ClipboardAvailability {
                has_text: false,
                retry: false,
            },
        )
        .is_none()
    );
    assert!(!app.command_enabled(CommandId::Paste));
    assert!(update(&mut app, Message::Command(CommandId::Paste)).is_some());
}

#[test]
fn baseline_navigation_does_not_trigger_document_reconciliation() {
    assert!(!standard_action_changes_document(
        &text_editor::Action::Move(text_editor::Motion::Right,)
    ));
    assert!(!standard_action_changes_document(
        &text_editor::Action::Select(text_editor::Motion::Right),
    ));
    assert!(standard_action_changes_document(
        &text_editor::Action::Edit(text_editor::Edit::Insert('x'),)
    ));
}

#[test]
fn baseline_editor_routes_undo_and_redo_shortcuts_to_document_history() {
    let key_press =
        |character: &'static str,
         code: cosmic::iced::keyboard::key::Code,
         modifiers: cosmic::iced::keyboard::Modifiers| text_editor::KeyPress {
            key: cosmic::iced::keyboard::Key::Character(character.into()),
            modified_key: cosmic::iced::keyboard::Key::Character(character.into()),
            physical_key: cosmic::iced::keyboard::key::Physical::Code(code),
            modifiers,
            text: None,
            status: text_editor::Status::Focused { is_hovered: true },
        };

    assert!(matches!(
        standard_editor_key_binding(key_press(
            "z",
            cosmic::iced::keyboard::key::Code::KeyZ,
            cosmic::iced::keyboard::Modifiers::CTRL,
        )),
        Some(text_editor::Binding::Custom(Message::Command(
            CommandId::Undo
        )))
    ));
    assert!(matches!(
        standard_editor_key_binding(key_press(
            "z",
            cosmic::iced::keyboard::key::Code::KeyZ,
            cosmic::iced::keyboard::Modifiers::CTRL | cosmic::iced::keyboard::Modifiers::SHIFT,
        )),
        Some(text_editor::Binding::Custom(Message::Command(
            CommandId::Redo
        )))
    ));

    assert!(matches!(
        standard_editor_key_binding(key_press(
            "c",
            cosmic::iced::keyboard::key::Code::KeyC,
            cosmic::iced::keyboard::Modifiers::CTRL,
        )),
        Some(text_editor::Binding::Custom(Message::Command(
            CommandId::Copy
        )))
    ));
    assert!(matches!(
        standard_editor_key_binding(key_press(
            "x",
            cosmic::iced::keyboard::key::Code::KeyX,
            cosmic::iced::keyboard::Modifiers::CTRL,
        )),
        Some(text_editor::Binding::Custom(Message::Command(
            CommandId::Cut
        )))
    ));
    assert!(matches!(
        standard_editor_key_binding(key_press(
            "v",
            cosmic::iced::keyboard::key::Code::KeyV,
            cosmic::iced::keyboard::Modifiers::CTRL,
        )),
        Some(text_editor::Binding::Custom(Message::Command(
            CommandId::Paste
        )))
    ));
}

/// Delete a range over a break, Undo, type beside objects, Backspace over a
/// floating header, and paste text holding U+FFFC, all through the
/// default editor's message path.
#[test]
fn default_editor_keeps_inline_objects_intact() {
    let original = object_fixture_document();
    let mut app = test_app(original.clone(), DocumentLocation::Untitled);
    let edit = |app: &mut AmiProApp, edit: text_editor::Edit| {
        drop(cosmic::Application::update(
            app,
            Message::Edit(text_editor::Action::Edit(edit)),
        ));
    };
    let command = |app: &mut AmiProApp, command: CommandId| {
        drop(cosmic::Application::update(app, Message::Command(command)));
    };
    let place = |app: &mut AmiProApp, line: usize, column: usize, anchor: Option<usize>| {
        app.editor.move_to(text_editor::Cursor {
            position: text_editor::Position { line, column },
            selection: anchor.map(|column| text_editor::Position { line, column }),
        });
        if anchor.is_none() {
            // `move_to` keeps an existing selection; a click would clear it.
            app.editor.perform(text_editor::Action::ClearSelection);
        }
    };
    assert_eq!(object_counts(&app.document), (2, 2));

    // "a" and the break.
    place(&mut app, 1, 4, Some(0));
    edit(&mut app, text_editor::Edit::Delete);
    assert_editor_matches_model(&app);
    assert_eq!(app.document.paragraphs()[1].text, "b\u{FFFC}c 🙂");
    assert_eq!(object_counts(&app.document), (1, 2));
    assert!(app.dirty);

    command(&mut app, CommandId::Undo);
    assert_eq!(app.document, original, "undo restores the exact root");
    assert_editor_matches_model(&app);
    assert!(!app.dirty);

    // Type between the floating header's placeholder and "c".
    place(&mut app, 1, 8, None);
    edit(&mut app, text_editor::Edit::Insert('x'));
    assert_editor_matches_model(&app);
    assert_eq!(app.document.paragraphs()[1].text, "a\u{FFFC}b\u{FFFC}xc 🙂");
    assert_eq!(object_counts(&app.document), (2, 2));

    edit(&mut app, text_editor::Edit::Backspace);
    edit(&mut app, text_editor::Edit::Backspace);
    assert_editor_matches_model(&app);
    assert_eq!(app.document.paragraphs()[1].text, "a\u{FFFC}bc 🙂");
    assert_eq!(
        object_counts(&app.document),
        (1, 1),
        "the header's flow is gone"
    );
    command(&mut app, CommandId::Undo);
    assert_editor_matches_model(&app);
    assert_eq!(object_counts(&app.document), (2, 2));

    // A pasted placeholder never becomes an object.
    place(&mut app, 0, "Intro é".len(), None);
    edit(
        &mut app,
        text_editor::Edit::Paste(Arc::new("p\u{FFFC}q\nr".into())),
    );
    assert_editor_matches_model(&app);
    assert_eq!(app.document.paragraphs()[0].text, "Intro ép\u{FFFD}q");
    assert_eq!(app.document.paragraphs()[1].text, "r");
    assert_eq!(object_counts(&app.document), (2, 2));
    command(&mut app, CommandId::Undo);
    assert_editor_matches_model(&app);
    assert_eq!(app.document.paragraphs()[0].text, "Intro é");
}

/// V05/V06 through the default editor: a single Backspace or Delete onto
/// a frame anchor does nothing; deleting a selection that holds it deletes
/// the frame, and one Undo restores both.
#[test]
fn default_editor_single_deletes_leave_frame_anchors() {
    let (original, frame) = anchored_frame_document();
    let mut app = test_app(original.clone(), DocumentLocation::Untitled);
    let edit = |app: &mut AmiProApp, edit: text_editor::Edit| {
        drop(cosmic::Application::update(
            app,
            Message::Edit(text_editor::Action::Edit(edit)),
        ));
    };
    let after_anchor = "Anchor\u{FFFC}".len();
    for (column, action) in [
        (after_anchor, text_editor::Edit::Backspace),
        ("Anchor".len(), text_editor::Edit::Delete),
    ] {
        app.editor.move_to(text_editor::Cursor {
            position: text_editor::Position { line: 1, column },
            selection: None,
        });
        app.editor.perform(text_editor::Action::ClearSelection);
        edit(&mut app, action);
        assert_eq!(app.document, original, "the anchor and frame stay");
        assert_editor_matches_model(&app);
        assert!(!app.dirty);
    }

    app.editor.move_to(text_editor::Cursor {
        position: text_editor::Position {
            line: 1,
            column: after_anchor + 1,
        },
        selection: Some(text_editor::Position { line: 1, column: 3 }),
    });
    edit(&mut app, text_editor::Edit::Delete);
    assert_editor_matches_model(&app);
    assert_eq!(app.document.paragraphs()[1].text, "Ancline");
    assert!(app.document.frame(frame).is_none());
    drop(cosmic::Application::update(
        &mut app,
        Message::Command(CommandId::Undo),
    ));
    assert_eq!(app.document, original);
    assert_editor_matches_model(&app);
}

#[test]
fn history_restores_editor_text_by_delta_and_keeps_it_in_sync() {
    let original = "first paragraph\nsecond 🙂 paragraph\nthird";
    let document = Document::from_plain_text(original);
    let mut app = test_app(document, DocumentLocation::Untitled);
    let edit = |app: &mut AmiProApp, edit: text_editor::Edit| {
        drop(cosmic::Application::update(
            app,
            Message::Edit(text_editor::Action::Edit(edit)),
        ));
    };
    let command = |app: &mut AmiProApp, command: CommandId| {
        drop(cosmic::Application::update(app, Message::Command(command)));
    };
    let assert_in_sync = |app: &AmiProApp, expected: &str| {
        assert_eq!(app.document.plain_text(), expected);
        assert_eq!(app.editor.text(), expected, "visible editor text");
        assert!(app.document.validate().is_ok());
    };

    app.editor.move_to(text_editor::Cursor {
        position: text_editor::Position {
            line: 1,
            column: "second 🙂".len(),
        },
        selection: None,
    });
    edit(
        &mut app,
        text_editor::Edit::Paste(Arc::new(" inserted\nnew line é".into())),
    );
    let pasted = "first paragraph\nsecond 🙂 inserted\nnew line é paragraph\nthird";
    assert_in_sync(&app, pasted);

    app.editor.move_to(text_editor::Cursor {
        position: text_editor::Position { line: 2, column: 3 },
        selection: Some(text_editor::Position { line: 0, column: 5 }),
    });
    edit(&mut app, text_editor::Edit::Delete);
    let joined = "first line é paragraph\nthird";
    assert_in_sync(&app, joined);

    command(&mut app, CommandId::Undo);
    assert_in_sync(&app, pasted);
    command(&mut app, CommandId::Undo);
    assert_in_sync(&app, original);
    command(&mut app, CommandId::Redo);
    assert_in_sync(&app, pasted);
    command(&mut app, CommandId::Redo);
    assert_in_sync(&app, joined);

    command(&mut app, CommandId::Undo);
    command(&mut app, CommandId::Undo);
    edit(&mut app, text_editor::Edit::Insert('!'));
    assert_in_sync(&app, "first paragraph\nsecond 🙂! paragraph\nthird");
}

/// Release-mode end-to-end baseline for the accepted default editor.
#[cfg(not(feature = "rich-editor-prototype"))]
mod default_editor_performance {
    use super::*;

    /// Headless frame pipeline for the real application view: rebuild the
    /// view, diff the retained widget tree, lay out, and record draw
    /// primitives with the tiny-skia renderer (no rasterization/compositor).
    struct FrameHarness {
        renderer: cosmic::Renderer,
        theme: cosmic::Theme,
        tree: Option<Tree>,
        window: cosmic::iced::Size,
    }

    #[derive(Default)]
    struct FrameTimings {
        view: Vec<Duration>,
        layout: Vec<Duration>,
        draw: Vec<Duration>,
    }

    impl FrameHarness {
        fn new(window: cosmic::iced::Size) -> Self {
            Self {
                renderer: cosmic::Renderer::Secondary(iced_tiny_skia::Renderer::new(
                    cosmic::iced::Font::default(),
                    cosmic::iced::Pixels(14.0),
                )),
                theme: cosmic::Theme::default(),
                tree: None,
                window,
            }
        }

        fn frame(&mut self, app: &AmiProApp, timings: &mut FrameTimings) {
            use cosmic::iced::advanced::Renderer as _;

            let started = Instant::now();
            let mut root = cosmic::Application::view(app);
            match &mut self.tree {
                Some(tree) => tree.diff(root.as_widget_mut()),
                None => self.tree = Some(Tree::new(&root)),
            }
            let tree = self.tree.as_mut().unwrap();
            let viewed = Instant::now();
            let node = root.as_widget_mut().layout(
                tree,
                &self.renderer,
                &layout::Limits::new(cosmic::iced::Size::ZERO, self.window),
            );
            let laid_out = Instant::now();
            let viewport = cosmic::iced::Rectangle::with_size(self.window);
            self.renderer.reset(viewport);
            root.as_widget().draw(
                tree,
                &mut self.renderer,
                &self.theme,
                &cosmic::iced::advanced::renderer::Style::default(),
                cosmic::iced::advanced::Layout::new(&node),
                cosmic::iced::mouse::Cursor::Unavailable,
                &viewport,
            );
            let drawn = Instant::now();
            timings.view.push(viewed - started);
            timings.layout.push(laid_out - viewed);
            timings.draw.push(drawn - laid_out);
        }
    }

    #[derive(Default)]
    struct EditTimings {
        update: Vec<Duration>,
        total: Vec<Duration>,
        frame: FrameTimings,
    }

    impl EditTimings {
        fn report(&mut self, label: &str) {
            eprintln!(
                "  {label}: total {}; update {}; view {}; layout {}; draw {}",
                latency_summary(&mut self.total),
                latency_summary(&mut self.update),
                latency_summary(&mut self.frame.view),
                latency_summary(&mut self.frame.layout),
                latency_summary(&mut self.frame.draw),
            );
        }
    }

    /// One message followed by the frame the user would see.
    fn timed_message(
        app: &mut AmiProApp,
        harness: &mut FrameHarness,
        message: Message,
        timings: &mut EditTimings,
    ) {
        let started = Instant::now();
        drop(cosmic::Application::update(app, message));
        let updated = Instant::now();
        harness.frame(app, &mut timings.frame);
        timings.update.push(updated - started);
        timings.total.push(started.elapsed());
    }

    fn byte_column(text: &str, characters: usize) -> usize {
        text.char_indices()
            .nth(characters)
            .map_or(text.len(), |(byte, _)| byte)
    }

    #[test]
    #[ignore = "manual release-mode default-editor end-to-end performance baseline"]
    fn default_editor_typing_performance_baseline() {
        const SAMPLES: usize = 40;
        let window = cosmic::iced::Size::new(1280.0, 800.0);
        let fixture = performance_fixture();
        let last_line = fixture.paragraphs().len() - 1;
        eprintln!(
            "default editor baseline: {} paragraphs, {SAMPLES} samples per operation, {}x{} window",
            fixture.paragraphs().len(),
            window.width,
            window.height
        );
        let cases = [
            ("empty document", Document::default(), 0),
            ("fixture start", fixture.clone(), 0),
            ("fixture middle", fixture.clone(), last_line / 2),
            ("fixture end", fixture, last_line),
        ];
        for (name, document, line) in cases {
            let text = &document.paragraphs()[line].text;
            let column = byte_column(text, text.chars().count() / 2);
            let mut app = test_app(document, DocumentLocation::Untitled);
            let mut harness = FrameHarness::new(window);
            let mut warmup = FrameTimings::default();
            harness.frame(&app, &mut warmup);
            // Bring the edited line into view, as a user scrolling there would.
            drop(cosmic::Application::update(
                &mut app,
                Message::Edit(text_editor::Action::Scroll {
                    lines: i32::try_from(line.saturating_sub(5)).unwrap(),
                }),
            ));
            app.editor.move_to(text_editor::Cursor {
                position: text_editor::Position { line, column },
                selection: None,
            });
            harness.frame(&app, &mut warmup);
            eprintln!("{name} (line {line}):");

            let mut typing = EditTimings::default();
            for _ in 0..SAMPLES {
                timed_message(
                    &mut app,
                    &mut harness,
                    Message::Edit(text_editor::Action::Edit(text_editor::Edit::Insert('e'))),
                    &mut typing,
                );
            }
            typing.report("typing");

            let mut deletion = EditTimings::default();
            for _ in 0..SAMPLES {
                timed_message(
                    &mut app,
                    &mut harness,
                    Message::Edit(text_editor::Action::Edit(text_editor::Edit::Backspace)),
                    &mut deletion,
                );
            }
            deletion.report("backspace");

            let mut replacement = EditTimings::default();
            for _ in 0..SAMPLES {
                let caret = app.editor.cursor().position;
                let text = &app.document.paragraphs()[caret.line].text;
                let preceding = text[..caret.column].chars().count();
                let anchor = byte_column(text, preceding.saturating_sub(3));
                app.editor.move_to(text_editor::Cursor {
                    position: caret,
                    selection: Some(text_editor::Position {
                        line: caret.line,
                        column: anchor,
                    }),
                });
                timed_message(
                    &mut app,
                    &mut harness,
                    Message::Edit(text_editor::Action::Edit(text_editor::Edit::Insert('r'))),
                    &mut replacement,
                );
            }
            replacement.report("selection replacement");

            let mut undo = EditTimings::default();
            for _ in 0..SAMPLES {
                timed_message(
                    &mut app,
                    &mut harness,
                    Message::Command(CommandId::Undo),
                    &mut undo,
                );
            }
            undo.report("undo");

            let mut redo = EditTimings::default();
            for _ in 0..SAMPLES {
                timed_message(
                    &mut app,
                    &mut harness,
                    Message::Command(CommandId::Redo),
                    &mut redo,
                );
            }
            redo.report("redo");
            black_box(&app.document);
        }
    }
}
