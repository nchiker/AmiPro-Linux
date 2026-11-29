//! `UI_SPEC.md` §53 (without the measurement unit): the one way every
//! blank document is made (default sheet, paper, language), where Save as
//! a Style Sheet starts, and the settings Preferences gained, each the
//! same setting its panel or menu command changes, kept over a restart.
//! Style folders are scratch folders with sheets the app's own writer
//! makes; settings are a scratch configuration; clicks on the dialog's
//! widgets are never run where they could open a desktop chooser
//! (`Runtime::click_unrun`). Run with `AMIPRO_STYLES` unset.

use amipro_document::{NoteInfo, ParagraphStyle, StyleId};
use amipro_editing::proofing::spelling::SpellOptions;
use amipro_formats::SheetOptions;
use cosmic::iced::keyboard::{Key, Modifiers};

use crate::Preferences;
use crate::glossary_panel::GlossaryAction;
use crate::new_document_dialog::NewAction;
use crate::preferences_dialog::{Page, PreferencesAction as A, ViewSetting};
use crate::proofing_panel::{GrammarOption, ProofingAction as P, SpellOption};
use crate::references_panel::{NOTE_COLOURS, ReferenceAction};

use super::*;

const LEGAL: (u8, i32, i32) = (2, 12_240, 20_160);
const LETTER_PAGE: (u8, i32, i32) = (1, 12_240, 15_840);
const A4_PAGE: (u8, i32, i32) = (4, 11_908, 16_833);

/// The paper code, width, and height of the document's page.
fn page_of(document: &Document) -> (u8, i32, i32) {
    let layout = document.document_layout();
    (layout.paper, layout.right.width, layout.right.height)
}

/// A style sheet with its own style (`Sheetling`, 17 point), Legal paper,
/// and contents, written by the app's writer.
fn write_sheet(folder: &Path, name: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let mut document = Document::from_plain_text("THE SHEET'S OWN TEXT\nsecond line");
    let body = document.styles().values().next().unwrap().clone();
    let id = StyleId(document.styles().keys().map(|id| id.0).max().unwrap() + 1);
    document.styles_mut().insert(
        id,
        ParagraphStyle {
            id,
            name: "Sheetling".into(),
            font_size_points: 17.0,
            ..body
        },
    );
    for layout in document.layouts_mut() {
        let layout = std::sync::Arc::make_mut(layout);
        layout.paper = LEGAL.0;
        layout.right.width = LEGAL.1;
        layout.right.height = LEGAL.2;
    }
    let bytes = amipro_formats::style_sheet(
        &document,
        &SheetOptions {
            description: "Scratch default".into(),
            saved_at: 0,
            contents: true,
        },
    );
    assert!(amipro_formats::style_sheet_has_contents(&bytes));
    std::fs::write(folder.join(name), bytes).unwrap();
}

fn sheetling(document: &Document) -> Option<f32> {
    document
        .styles()
        .values()
        .find(|style| style.name == "Sheetling")
        .map(|style| style.font_size_points)
}

/// Preferences open on `page`, one action, and the dialog closed.
fn set(s: &mut Scenario, actions: Vec<A>) {
    s.command_act(CommandId::Preferences);
    s.no_change(&format!("Preferences {actions:?}"), move |rt| {
        for action in actions {
            rt.send(Message::Preferences(action));
        }
        rt.send(Message::Preferences(A::Close));
    });
}

/// A window with a scratch configuration in its own folder.
fn with_settings(name: &'static str) -> (Scenario, PathBuf) {
    let mut s = Scenario::new_document(name);
    let folder = s.clean_folder();
    let (settings, _) = scratch_settings(&folder);
    s.app_mut().settings = Some(settings);
    (s, folder)
}

/// What a blank document made from the scratch sheet must be.
fn assert_from_sheet(s: &Scenario, what: &str, language: u16) {
    let document = s.document();
    assert_eq!(sheetling(document), Some(17.0), "{what}: the sheet's style");
    assert_eq!(page_of(document), LEGAL, "{what}: the sheet's page");
    assert_eq!(s.main_text(), "", "{what}: without the sheet's contents");
    assert_eq!(
        document.style_sheet().map(|link| link.name.to_lowercase()),
        Some("_default.sty".into()),
        "{what}: names its sheet"
    );
    assert_eq!(document.language().number, language, "{what}: language");
    assert!(!s.app().dirty, "{what}: a new document is not changed");
}

#[test]
fn every_blank_document_uses_the_default_sheet_without_its_contents() {
    let (mut s, folder) = with_settings("new-blank-from-sheet");
    let sheets = folder.join("styles");
    // The file's case differs from the preference's, both ways.
    write_sheet(&sheets, "_Default.Sty");
    set(
        &mut s,
        vec![
            A::FolderChosen(Some(sheets.clone())),
            A::DefaultSheet("_dEFAULT.sty".into()),
            // A4 chosen: the sheet's page layout still comes first.
            A::Paper(4),
            A::DefaultLanguage(1),
        ],
    );

    // File › New Document, twice: numbered as before.
    s.command_act(CommandId::NewDocument);
    assert_eq!(s.app().sessions.len(), 2);
    assert_from_sheet(&s, "New Document", 2);
    assert_eq!(s.document().title, "Untitled 2");
    s.command_act(CommandId::NewDocument);
    assert_from_sheet(&s, "second New Document", 2);
    assert_eq!(s.document().title, "Untitled 3");

    // It is typed into and saved as an Ami Pro document without losses.
    s.type_text("Typed on the default sheet.");
    let path = s.save_sam("ONSHEET.SAM");
    let reopened = s.reopen(&path);
    assert_eq!(page_of(reopened.document()), LEGAL);

    // Closing every tab: the replacement for the last one is made the same
    // way.
    while s.app().sessions.len() > 1 {
        s.act("close a tab", |rt| {
            rt.send(Message::Command(CommandId::CloseDocument));
            if rt.app.pending_close.is_some() {
                rt.send(Message::ConfirmCloseDiscard);
            }
        });
    }
    s.type_text("Changed, to be thrown away.");
    s.act("close the last tab", |rt| {
        rt.send(Message::Command(CommandId::CloseDocument));
        rt.send(Message::ConfirmCloseDiscard);
    });
    assert_eq!(s.app().sessions.len(), 1);
    assert!(s.app().location.path().is_none());
    assert_from_sheet(&s, "the replacement of the last tab", 2);
    assert_eq!(s.document().title, "Untitled");
    s.command_act(CommandId::NewDocument);
    assert_eq!(s.document().title, "Untitled 2");

    // The window's first document: `init` cannot run here (it reads the
    // user's configuration), so the function it calls is given the
    // preferences a restart would load.
    let preferences = scratch_settings(&folder).1;
    let first = crate::blank_document::blank_document(&preferences.style_folders, &preferences);
    assert_eq!(sheetling(&first), Some(17.0));
    assert_eq!(page_of(&first), LEGAL);
    assert_eq!(first.plain_text(), "");
    assert_eq!(first.language().number, 2);
    assert_eq!(first.title, "Untitled");
    assert!(first.validate().is_ok());
}

#[test]
fn the_default_sheet_is_the_one_file_new_selects_until_another_is_used() {
    let (mut s, folder) = with_settings("new-blank-selected");
    let sheets = folder.join("styles");
    write_sheet(&sheets, "AAA.STY");
    write_sheet(&sheets, "HOUSE.STY");
    set(
        &mut s,
        vec![
            A::FolderChosen(Some(sheets)),
            A::DefaultSheet("house.sty".into()),
        ],
    );
    s.command_act(CommandId::NewDocument);
    assert_eq!(
        s.document().style_sheet().map(|link| link.name.as_str()),
        Some("HOUSE.STY")
    );
    let selected = |s: &Scenario| {
        let dialog = s.app().new_document_dialog.as_ref().unwrap();
        dialog.selected_sheet().unwrap().name.clone()
    };
    s.command_act(CommandId::NewFromStyleSheet);
    assert_eq!(selected(&s), "HOUSE.STY");
    let other = s
        .app()
        .new_document_dialog
        .as_ref()
        .unwrap()
        .sheets
        .iter()
        .position(|sheet| sheet.name == "AAA.STY")
        .unwrap();
    s.act("use another sheet", move |rt| {
        rt.send(Message::NewDocumentDialog(NewAction::Select(other)));
        rt.send(Message::NewDocumentDialog(NewAction::Create));
    });
    s.command_act(CommandId::NewFromStyleSheet);
    assert_eq!(selected(&s), "AAA.STY");
    s.act("Cancel", |rt| {
        rt.send(Message::NewDocumentDialog(NewAction::Cancel));
    });
    // Blank documents stay on the default.
    s.command_act(CommandId::NewDocument);
    assert_eq!(
        s.document().style_sheet().map(|link| link.name.as_str()),
        Some("HOUSE.STY")
    );
}

#[test]
fn without_a_readable_default_sheet_a_new_document_is_plain_on_the_chosen_paper() {
    for (name, paper, expected, broken) in [
        ("new-plain-letter-none", 1_u8, LETTER_PAGE, "none"),
        ("new-plain-a4-none", 4, A4_PAGE, "none"),
        ("new-plain-letter-garbage", 1, LETTER_PAGE, "garbage"),
        ("new-plain-a4-garbage", 4, A4_PAGE, "garbage"),
        ("new-plain-a4-folder", 4, A4_PAGE, "folder"),
        ("new-plain-a4-gone", 4, A4_PAGE, "gone"),
        ("new-plain-a4-unnamed", 4, A4_PAGE, "unnamed"),
    ] {
        let (mut s, folder) = with_settings(name);
        let sheets = folder.join("styles");
        std::fs::create_dir_all(&sheets).unwrap();
        write_sheet(&sheets, "OTHER.STY");
        match broken {
            "garbage" => {
                std::fs::write(sheets.join("_DEFAULT.STY"), b"\x00\x01not a sheet").unwrap()
            }
            "folder" => std::fs::create_dir(sheets.join("_DEFAULT.STY")).unwrap(),
            _ => {}
        }
        let added = if broken == "gone" {
            folder.join("no-such-folder")
        } else {
            sheets
        };
        let mut actions = vec![A::FolderChosen(Some(added)), A::Paper(paper)];
        if broken == "unnamed" {
            actions.push(A::DefaultSheet("  ".into()));
        }
        set(&mut s, actions);
        s.command_act(CommandId::NewDocument);
        let check = |document: &Document, what: &str| {
            assert_eq!(page_of(document), expected, "{name}: {what}");
            assert_eq!(sheetling(document), None, "{name}: {what}");
            for layout in document.layouts() {
                assert_eq!(layout.paper, expected.0, "{name}: {what}");
            }
        };
        check(s.document(), "New Document");
        assert_eq!(s.main_text(), "", "{name}");
        assert!(s.document().style_sheet().is_none(), "{name}");
        assert!(!s.app().dirty, "{name}");
        assert_eq!(s.document().title, "Untitled 2", "{name}");
        assert_eq!(s.document().language().number, 1, "{name}");
        let laid = &s.app().pages.layout().pages;
        assert_eq!(laid.len(), 1, "{name}");

        // The replacement of the last tab too.
        s.act("close both tabs", |rt| {
            rt.send(Message::Command(CommandId::CloseDocument));
            rt.send(Message::Command(CommandId::CloseDocument));
        });
        assert_eq!(s.app().sessions.len(), 1, "{name}");
        check(s.document(), "the replacement tab");
        assert!(!s.app().dirty, "{name}");

        // The first document's function.
        let preferences = scratch_settings(&folder).1;
        let first = crate::blank_document::blank_document(&preferences.style_folders, &preferences);
        check(&first, "the first document");

        // Saved with no loss list, and read back on the same paper.
        let path = s.save_sam("EMPTY.SAM");
        let reopened = s.reopen(&path);
        check(reopened.document(), "reopened, empty");
        s.type_text("Some words.");
        s.save();
        let reopened = s.reopen(&path);
        check(reopened.document(), "reopened, typed");
        assert_eq!(reopened.main_text(), "Some words.", "{name}");
    }
}

#[test]
fn the_default_language_is_chosen_in_preferences_and_american_is_kept_empty() {
    let (mut s, folder) = with_settings("preferences-language");
    use amipro_document::language::AMI_PRO_LANGUAGES;
    for (index, (number, name, locale)) in AMI_PRO_LANGUAGES.iter().enumerate().take(13) {
        set(&mut s, vec![A::DefaultLanguage(index)]);
        let kept = if index == 0 { "" } else { *locale };
        assert_eq!(s.app().preferences.default_language, kept, "{name}");
        assert_eq!(scratch_settings(&folder).1.default_language, kept, "{name}");
        s.command_act(CommandId::NewDocument);
        assert_eq!(s.document().language().number, *number, "{name}");
        assert!(!s.app().dirty, "{name}");
    }
    // Chosen then American again; a place not in the list changes nothing.
    set(&mut s, vec![A::DefaultLanguage(6)]);
    set(&mut s, vec![A::DefaultLanguage(999)]);
    assert_eq!(s.app().preferences.default_language, "de_DE");
    set(&mut s, vec![A::DefaultLanguage(0)]);
    assert_eq!(s.app().preferences.default_language, "");
    assert_eq!(scratch_settings(&folder).1.default_language, "");
}

#[test]
fn save_as_a_style_sheet_starts_in_a_style_folder_else_the_documents_folder() {
    assert!(
        std::env::var_os("AMIPRO_STYLES").is_none(),
        "run with AMIPRO_STYLES unset"
    );
    let (mut s, folder) = with_settings("preferences-sheet-start");
    let documents = folder.join("documents");
    let beside = folder.join("beside");
    let missing = folder.join("missing");
    let first = folder.join("sheets-one");
    let second = folder.join("sheets-two");
    for made in [&documents, &beside, &first, &second] {
        std::fs::create_dir_all(made).unwrap();
    }
    let start = |s: &Scenario| s.app().style_sheet_start_folder();
    // Nothing set: the desktop's own choice.
    assert_eq!(start(&s), None);
    set(&mut s, vec![A::DocumentsChosen(Some(documents.clone()))]);
    assert_eq!(start(&s), Some(documents.clone()), "untitled: Documents");
    // A style folder that is not there does not count.
    set(&mut s, vec![A::FolderChosen(Some(missing))]);
    assert_eq!(start(&s), Some(documents.clone()));
    s.type_text("Saved beside.");
    s.act("save beside", {
        let path = beside.join("HERE.SAM");
        move |rt| {
            let session_id = rt.app.id;
            rt.send(Message::SaveDialogFinished {
                session_id,
                result: crate::FileDialogResult::Selected(path),
                format: Some(crate::SaveFormat::Sam),
            });
        }
    });
    assert_eq!(start(&s), Some(beside.clone()), "the document's folder");
    set(
        &mut s,
        vec![
            A::FolderChosen(Some(first.clone())),
            A::FolderChosen(Some(second)),
        ],
    );
    assert_eq!(start(&s), Some(first), "the first style folder there is");
}

#[test]
fn note_initials_and_colour_and_glossary_completion_are_the_panels_own_settings() {
    let (mut s, folder) = with_settings("preferences-notes-glossary");
    let glossary = folder.join("GLOSSARY.SAM");
    let bytes = amipro_formats::glossary::new_glossary(b"[ver]\r\n\t4\r\n[edoc]\r\n>\r\n");
    let bytes = amipro_formats::glossary::append_record(&bytes, "addr", b"1 Main Street").unwrap();
    std::fs::write(&glossary, bytes).unwrap();
    s.app_mut().preferences.glossary_file = glossary.display().to_string();
    let colour = NOTE_COLOURS
        .into_iter()
        .find(|colour| *colour != NoteInfo::YELLOW)
        .unwrap();

    s.command_act(CommandId::Preferences);
    s.no_change("initials in Preferences", |rt| {
        rt.send(Message::References(ReferenceAction::Initials("PQ".into())));
    });
    assert_eq!(scratch_settings(&folder).1.note_initials, "PQ");
    s.no_change("note colour in Preferences", move |rt| {
        rt.send(Message::References(ReferenceAction::NoteColour(colour)));
    });
    assert_eq!(scratch_settings(&folder).1.note_colour, colour);
    s.no_change("glossary completion in Preferences", |rt| {
        rt.send(Message::Glossary(GlossaryAction::Complete(true)));
    });
    assert!(scratch_settings(&folder).1.complete_glossary);
    assert!(
        s.app().preferences_dialog.is_some(),
        "the dialog stays open"
    );
    s.no_change("Close", |rt| {
        rt.send(Message::Preferences(A::Close));
    });

    s.type_text("A note here.");
    s.command(CommandId::InsertNote);
    let note = s
        .document()
        .paragraphs()
        .iter()
        .flat_map(|paragraph| paragraph.objects.iter())
        .find_map(|object| match object {
            amipro_document::InlineObject::Note { note, .. } => Some(note.clone()),
            _ => None,
        })
        .unwrap_or_else(|| s.fail("note", "no note was inserted"));
    assert_eq!(note.initials.as_deref(), Some("PQ"));
    assert_eq!(note.colour, Some(colour));

    // Completion on: Tab after a record's name takes the record.
    let mut s2 = Scenario::new_document("preferences-notes-glossary");
    s2.app_mut().preferences = scratch_settings(&folder).1;
    s2.app_mut().preferences.glossary_file = glossary.display().to_string();
    s2.type_text("addr");
    s2.act("Tab", |rt| {
        rt.send(Message::Page(PageAction::Insert("\t".into())));
    });
    assert_eq!(s2.main_text(), "1 Main Street");
}

#[test]
fn the_proofing_pages_settings_are_the_panels_and_commands_own() {
    let (mut s, folder) = with_settings("preferences-proofing");
    s.command_act(CommandId::Preferences);
    s.no_change("the Proofing page", |rt| {
        rt.send(Message::Preferences(A::Page(Page::Proofing)));
    });
    let send = |s: &mut Scenario, message: Message| {
        let what = format!("{message:?}");
        s.no_change(&what, move |rt| {
            rt.send(message);
        });
    };
    let before = s.app().preferences.spell_as_you_type;
    for expected in [!before, before, !before] {
        send(&mut s, Message::Command(CommandId::SpellAsYouType));
        assert_eq!(scratch_settings(&folder).1.spell_as_you_type, expected);
        assert_eq!(
            crate::menu_check(s.app(), CommandId::SpellAsYouType),
            Some(expected),
            "the menu's check mark"
        );
    }
    for on in [true, false, true] {
        send(&mut s, Message::Proofing(P::GrammarAsYouType(on)));
        assert_eq!(s.app().preferences.grammar_as_you_type, on);
        assert_eq!(scratch_settings(&folder).1.grammar_as_you_type, on);
    }
    // Each spelling option, both ways, leaving the others.
    type Read = fn(&SpellOptions) -> bool;
    let spelling: [(SpellOption, Read); 6] = [
        (SpellOption::FromBeginning, |o| o.from_beginning),
        (SpellOption::OtherStreams, |o| o.other_streams),
        (SpellOption::RepeatedWords, |o| o.repeated_words),
        (SpellOption::WordsWithNumbers, |o| o.words_with_numbers),
        (SpellOption::InitialCaps, |o| o.initial_caps),
        (SpellOption::UserAlternatives, |o| o.user_alternatives),
    ];
    for (which, read) in spelling {
        let was = s.app().preferences.spell_options;
        let value = read(&SpellOptions::from_bits(was));
        send(&mut s, Message::Proofing(P::SpellOption(which, !value)));
        let kept = scratch_settings(&folder).1.spell_options;
        assert_eq!(read(&s.app().spell_options()), !value);
        assert_eq!(read(&SpellOptions::from_bits(kept)), !value);
        assert_eq!((kept ^ was).count_ones(), 1, "only that option");
    }
    for which in [
        GrammarOption::Statistics,
        GrammarOption::Explanations,
        GrammarOption::FromBeginning,
        GrammarOption::OtherStreams,
    ] {
        let was = s.app().preferences.grammar_options;
        let on = was & which.bit() == 0;
        send(&mut s, Message::Proofing(P::GrammarOption(which, on)));
        let kept = scratch_settings(&folder).1.grammar_options;
        assert_eq!(kept, was ^ which.bit());
    }
    // The Proofing panel's "make default" and the page share the language.
    send(&mut s, Message::Preferences(A::DefaultLanguage(1)));
    assert_eq!(scratch_settings(&folder).1.default_language, "en_GB");
}

#[test]
fn the_view_pages_outline_styles_switch_is_the_menus_and_changes_outline_mode() {
    let (mut s, folder) = with_settings("preferences-outline-styles");
    s.type_text("A line of the outline.");
    s.enter();
    s.type_text("Another.");
    s.command_act(CommandId::OutlineMode);
    assert!(s.app().outline.is_some());
    let drawn = |s: &Scenario| format!("{:?}", s.app().pages.layout().pages);
    let own = drawn(&s);
    let switch = |s: &mut Scenario, on: bool| {
        set(
            s,
            vec![A::Page(Page::View), A::View(ViewSetting::OutlineStyles, on)],
        );
    };
    switch(&mut s, true);
    assert!(s.app().preferences.outline_styles);
    assert!(s.app().outline_styles);
    assert_eq!(
        crate::menu_check(s.app(), CommandId::UseOutlineStyles),
        Some(true)
    );
    assert!(scratch_settings(&folder).1.outline_styles);
    let styled = drawn(&s);
    assert_ne!(styled, own, "Outline mode is drawn in the outline styles");
    // Sending the value it has does not flip it.
    switch(&mut s, true);
    assert!(s.app().preferences.outline_styles);
    assert_eq!(drawn(&s), styled);
    switch(&mut s, false);
    assert!(!scratch_settings(&folder).1.outline_styles);
    assert_eq!(drawn(&s), own);
    // The menu command changes what the page shows too.
    s.command_act(CommandId::UseOutlineStyles);
    assert!(s.app().preferences.outline_styles);
    assert_eq!(drawn(&s), styled);
}

#[test]
fn every_new_setting_is_kept_over_a_restart() {
    let (mut s, folder) = with_settings("preferences-restart");
    let glossary = folder.join("KEPT.SAM");
    std::fs::write(
        &glossary,
        amipro_formats::glossary::new_glossary(b"[ver]\r\n\t4\r\n[edoc]\r\n>\r\n"),
    )
    .unwrap();
    let defaults = Preferences::default();
    assert_eq!(scratch_settings(&folder).1.paper, 1, "Letter by default");
    s.command_act(CommandId::Preferences);
    let bits = SpellOptions {
        from_beginning: true,
        ..SpellOptions::default()
    };
    let chosen = glossary.clone();
    s.no_change("change each setting", move |rt| {
        for message in [
            Message::Preferences(A::Paper(4)),
            Message::Preferences(A::DefaultLanguage(2)),
            Message::References(ReferenceAction::Initials("RS".into())),
            Message::References(ReferenceAction::NoteColour(NOTE_COLOURS[2])),
            Message::Glossary(GlossaryAction::Complete(true)),
            Message::GlossaryFile {
                new: false,
                path: Some(chosen),
            },
            Message::Command(CommandId::SpellAsYouType),
            Message::Proofing(P::GrammarAsYouType(true)),
            Message::Proofing(P::SpellOption(SpellOption::FromBeginning, true)),
            Message::Proofing(P::GrammarOption(GrammarOption::FromBeginning, true)),
            Message::Preferences(A::View(ViewSetting::OutlineStyles, true)),
            Message::Preferences(A::Close),
        ] {
            rt.send(message);
        }
    });
    let kept = scratch_settings(&folder).1;
    assert_eq!(kept.paper, 4);
    assert_eq!(kept.default_language, "fr_FR");
    assert_eq!(kept.note_initials, "RS");
    assert_eq!(kept.note_colour, NOTE_COLOURS[2]);
    assert!(kept.complete_glossary);
    assert_eq!(kept.glossary_file, glossary.display().to_string());
    assert_eq!(kept.spell_as_you_type, !defaults.spell_as_you_type);
    assert!(kept.grammar_as_you_type);
    assert_eq!(kept.spell_options, bits.bits());
    assert_eq!(
        kept.grammar_options,
        defaults.grammar_options | GrammarOption::FromBeginning.bit()
    );
    assert!(kept.outline_styles);

    // The restarted window's new document is on that paper and language.
    let mut restarted = Scenario::new_document("preferences-restart");
    restarted.app_mut().preferences = kept;
    restarted.command_act(CommandId::NewDocument);
    assert_eq!(page_of(restarted.document()), A4_PAGE);
    assert_eq!(restarted.document().language().number, 3);

    // And back to Letter.
    set(&mut s, vec![A::Paper(1)]);
    assert_eq!(scratch_settings(&folder).1.paper, 1);
}

#[test]
fn a_preference_that_cannot_be_saved_says_the_settings_could_not_be_saved() {
    use std::os::unix::fs::PermissionsExt;
    fn all_modes(folder: &Path, mode: u32) {
        if let Ok(entries) = std::fs::read_dir(folder) {
            let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    all_modes(&entry.path(), mode);
                }
            }
        }
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    // A scratch folder left read-only by an interrupted run.
    let config = Scenario::new_document("preferences-unsaved")
        .folder()
        .join("config");
    if config.exists() {
        all_modes(&config, 0o700);
    }
    let (mut s, folder) = with_settings("preferences-unsaved");
    set(&mut s, vec![A::Paper(4)]);
    s.command_act(CommandId::Preferences);
    all_modes(&folder.join("config"), 0o500);
    s.expect_status("could not be saved");
    s.no_change("a change that cannot be written", |rt| {
        rt.send(Message::Preferences(A::Paper(1)));
    });
    all_modes(&folder.join("config"), 0o700);
    assert!(
        s.app()
            .status
            .starts_with("The settings could not be saved"),
        "{:?}",
        s.app().status
    );
}

// ---- The dialog itself ----------------------------------------------------

/// Clicks all over the open dialog, from the bottom up, at each scroll
/// position of its page, without running anything: what the widgets send.
fn sweep(rt: &mut Runtime, positions: usize) -> std::collections::BTreeSet<String> {
    use cosmic::iced::mouse::{Button, Event as Mouse, ScrollDelta};
    let mut found = std::collections::BTreeSet::new();
    let size = rt.window;
    let centre = cosmic::iced::Point::new(size.width / 2.0, size.height / 2.0);
    let wheel = |rt: &mut Runtime, y: f32| {
        rt.events(&[(
            cosmic::iced::Event::Mouse(Mouse::WheelScrolled {
                delta: ScrollDelta::Pixels { x: 0.0, y },
            }),
            centre,
        )]);
        rt.redraw();
    };
    wheel(rt, 5_000.0);
    for _ in 0..positions {
        // One interface per scroll position: building it for each click
        // takes minutes in debug.
        let mut ui = cosmic::iced::runtime::user_interface::UserInterface::build(
            cosmic::ApplicationExt::view_main(&rt.app),
            rt.window,
            rt.cache.take().expect("the interface's cache"),
            &mut rt.renderer,
        );
        let mut y = size.height / 2.0 + 300.0;
        while y > size.height / 2.0 - 280.0 {
            let mut x = size.width / 2.0 - 250.0;
            // Short of the page's scroll bar, where a click would jump.
            while x < size.width / 2.0 + 206.0 {
                let point = cosmic::iced::Point::new(x, y);
                let mut messages = Vec::new();
                for event in [
                    Mouse::CursorMoved { position: point },
                    Mouse::ButtonPressed(Button::Left),
                    Mouse::ButtonReleased(Button::Left),
                ] {
                    ui.update(
                        &[cosmic::iced::Event::Mouse(event)],
                        cosmic::iced::mouse::Cursor::Available(point),
                        &mut rt.renderer,
                        &mut cosmic::iced::advanced::clipboard::Null,
                        &mut messages,
                    );
                }
                for message in messages {
                    if let cosmic::Action::App(message) = message {
                        found.insert(format!("{message:?}"));
                    }
                }
                x += 14.0;
            }
            y -= 11.0;
        }
        rt.cache = Some(ui.into_cache());
        wheel(rt, -260.0);
    }
    wheel(rt, 5_000.0);
    found
}

fn dialog_on(name: &'static str, page: Page) -> Scenario {
    let mut s = Scenario::new_document(name);
    s.command_act(CommandId::Preferences);
    s.no_change("the page", move |rt| {
        rt.send(Message::Preferences(A::Page(page)));
    });
    s
}

fn assert_sends(found: &std::collections::BTreeSet<String>, wanted: &[Message]) {
    let missing: Vec<String> = wanted
        .iter()
        .map(|message| format!("{message:?}"))
        .filter(|message| !found.contains(message))
        .collect();
    assert!(
        missing.is_empty(),
        "not sent: {missing:#?}\nsent: {found:#?}"
    );
}

#[test]
fn the_proofing_pages_checkboxes_and_switches_send_what_they_say_when_clicked() {
    let mut s = dialog_on("preferences-click-proofing", Page::Proofing);
    let found = sweep(&mut s.rt, 4);
    let options = SpellOptions::default();
    let mut wanted = vec![
        Message::Command(CommandId::SpellAsYouType),
        Message::Proofing(P::GrammarAsYouType(true)),
    ];
    for (which, now) in [
        (SpellOption::FromBeginning, options.from_beginning),
        (SpellOption::OtherStreams, options.other_streams),
        (SpellOption::RepeatedWords, options.repeated_words),
        (SpellOption::WordsWithNumbers, options.words_with_numbers),
        (SpellOption::InitialCaps, options.initial_caps),
        (SpellOption::UserAlternatives, options.user_alternatives),
    ] {
        wanted.push(Message::Proofing(P::SpellOption(which, !now)));
    }
    for which in [
        GrammarOption::Statistics,
        GrammarOption::Explanations,
        GrammarOption::FromBeginning,
        GrammarOption::OtherStreams,
    ] {
        let now = s.app().preferences.grammar_options & which.bit() != 0;
        wanted.push(Message::Proofing(P::GrammarOption(which, !now)));
    }
    assert_sends(&found, &wanted);
}

#[test]
fn the_language_dropdown_chooses_the_default_language_when_clicked() {
    use cosmic::iced::mouse::Button;
    let mut s = dialog_on("preferences-click-language", Page::Proofing);
    s.rt.redraw();
    // Open the dropdown (at the row's right end), then click an item below.
    let mut chosen = None;
    'search: for step in 0..40 {
        let y = 120.0 + step as f32 * 8.0;
        for below in [36.0, 68.0, 100.0] {
            let x = Runtime::WINDOW.width / 2.0 + 190.0;
            let mut sent =
                s.rt.click_unrun(Button::Left, cosmic::iced::Point::new(x, y));
            sent.extend(s.rt.click_unrun(Button::Left, cosmic::iced::Point::new(x, y + below)));
            chosen = sent.into_iter().find(|message| {
                matches!(message, Message::Preferences(A::DefaultLanguage(index)) if *index > 0)
            });
            if chosen.is_some() {
                break 'search;
            }
        }
    }
    let Some(Message::Preferences(A::DefaultLanguage(index))) = chosen else {
        s.fail("dropdown", "no language could be chosen by clicking");
    };
    s.no_change("choose it", move |rt| {
        rt.send(Message::Preferences(A::DefaultLanguage(index)));
    });
    let locale = amipro_document::language::AMI_PRO_LANGUAGES[index].2;
    assert_eq!(s.app().preferences.default_language, locale);
}

#[test]
fn the_other_pages_new_controls_send_what_they_say_when_clicked() {
    let mut s = dialog_on("preferences-click-general", Page::General);
    let found = sweep(&mut s.rt, 4);
    let mut wanted = vec![
        Message::Preferences(A::Paper(1)),
        Message::Preferences(A::Paper(4)),
        Message::Glossary(GlossaryAction::Complete(true)),
    ];
    wanted.extend(
        NOTE_COLOURS.map(|colour| Message::References(ReferenceAction::NoteColour(colour))),
    );
    assert_sends(&found, &wanted);

    let mut s = dialog_on("preferences-click-folders", Page::Folders);
    assert_sends(
        &sweep(&mut s.rt, 4),
        &[Message::Glossary(GlossaryAction::ChooseFile)],
    );

    let mut s = dialog_on("preferences-click-view", Page::View);
    assert_sends(
        &sweep(&mut s.rt, 4),
        &[Message::Preferences(A::View(
            ViewSetting::OutlineStyles,
            true,
        ))],
    );
}

#[test]
fn the_initials_field_takes_typing_through_the_window() {
    use cosmic::iced::mouse::Button;
    let mut s = dialog_on("preferences-type-initials", Page::General);
    s.app_mut().preferences.note_initials = String::new();
    s.rt.redraw();
    // The field is at the right of its row, wherever the page is scrolled
    // to: click down the right edge, scrolling, until a key reaches it.
    let x = Runtime::WINDOW.width / 2.0 + 190.0;
    let centre = cosmic::iced::Point::new(Runtime::WINDOW.width / 2.0, 400.0);
    for _ in 0..4 {
        let mut y = 130.0;
        while y < 640.0 {
            let clicked =
                s.rt.click_unrun(Button::Left, cosmic::iced::Point::new(x, y));
            if clicked.is_empty() {
                window_key(&mut s.rt, Key::Character("Z".into()), Modifiers::empty());
                if s.app().preferences.note_initials.contains('Z') {
                    return;
                }
            }
            y += 10.0;
        }
        s.rt.events(&[(
            cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::WheelScrolled {
                delta: cosmic::iced::mouse::ScrollDelta::Pixels { x: 0.0, y: -200.0 },
            }),
            centre,
        )]);
    }
    s.fail("initials", "typing in the dialog never reached the field");
}

#[test]
fn every_preferences_page_draws_at_the_smallest_window_in_light_and_dark() {
    let mut s = Scenario::new_document("preferences-draw");
    s.command_act(CommandId::Preferences);
    let mut drawn = Vec::new();
    for (page, name) in Page::ALL {
        s.no_change(name, move |rt| {
            rt.send(Message::Preferences(A::Page(page)));
        });
        for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
            let pixels = render_window(s.app(), (900, 640), &theme, false);
            assert_eq!(pixels.len(), 900 * 640 * 3, "{name}");
            assert!(!drawn.contains(&pixels), "{name} draws as another does");
            drawn.push(pixels);
        }
        // Through the window too: Close is reachable at that size.
        s.rt.window = cosmic::iced::Size::new(900.0, 640.0);
        s.rt.redraw();
        let found = sweep(&mut s.rt, 1);
        assert!(
            found.contains(&format!("{:?}", Message::Preferences(A::Close))),
            "{name}: Close is not reachable at 900 x 640: {found:#?}"
        );
        s.rt.window = Runtime::WINDOW;
    }
    assert_eq!(drawn.len(), 10);
}
