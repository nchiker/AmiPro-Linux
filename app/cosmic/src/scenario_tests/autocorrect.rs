//! AutoCorrect (`UI_SPEC.md` §52): words put right as they are typed, one
//! key a message as the window's keys arrive, with Ctrl+Z and Redo, what is
//! left alone, and its Preferences page. Typing steps are `act`, not
//! `edit`: the checker's own Undo and Redo would come between the keys and
//! the word being typed. Settings are none or a scratch configuration, and
//! the glossary is a scratch one.

use cosmic::iced::keyboard::{Key, Modifiers, key::Named};

use super::*;
use crate::preferences_dialog::{AutoAction, Page, PreferencesAction as A};
use crate::table_commands::InsertTableAction;
use amipro_editing::autocorrect::Rules;

/// Keys as the page surface sends them: a message each, `\n` as Enter.
fn keys(rt: &mut Runtime, text: &str) {
    for character in text.chars() {
        rt.send(Message::Page(if character == '\n' {
            PageAction::ParagraphBreak
        } else {
            PageAction::Insert(character.to_string())
        }));
    }
}

fn typed(s: &mut Scenario, text: &str) {
    let owned = text.to_owned();
    s.act(&format!("key {text:?}"), move |rt| keys(rt, &owned));
}

fn backspace(s: &mut Scenario, times: usize) {
    s.act(&format!("Backspace x{times}"), move |rt| {
        for _ in 0..times {
            rt.send(Message::Page(PageAction::Backspace));
        }
    });
}

fn undo(s: &mut Scenario) {
    s.act("Undo", |rt| {
        rt.send(Message::Command(CommandId::Undo));
    });
}

fn redo(s: &mut Scenario) {
    s.act("Redo", |rt| {
        rt.send(Message::Command(CommandId::Redo));
    });
}

fn expect(s: &Scenario, what: &str, wanted: &str) {
    if s.main_text() != wanted {
        let now = s.main_text();
        s.fail(what, &format!("the text is {now:?}, expected {wanted:?}"));
    }
}

fn expect_flow(s: &Scenario, flow: FlowId, wanted: &str) {
    let now = flow_text(s.app(), flow);
    if now != wanted {
        s.fail("flow", &format!("{flow:?} holds {now:?}, not {wanted:?}"));
    }
}

fn expect_caret(s: &Scenario, what: &str, paragraph: usize, byte: usize) {
    let focus = s.app().page_selection.focus;
    if !s.app().page_selection.is_caret() || (focus.paragraph, focus.byte) != (paragraph, byte) {
        s.fail(
            what,
            &format!("the caret is at {focus:?}, expected {paragraph}:{byte}"),
        );
    }
}

fn expect_status_is(s: &Scenario, what: &str, wanted: &str) {
    if s.app().status != wanted {
        s.fail(what, &format!("the status reads {:?}", s.app().status));
    }
}

fn rules(s: &mut Scenario, rules: Rules) {
    s.app_mut().preferences.autocorrect = rules;
}

fn smart() -> Rules {
    Rules {
        sentence_capital: true,
        quotes: true,
        ..Rules::default()
    }
}

fn undo_len(s: &Scenario) -> usize {
    s.app().history.undo_len()
}

/// (text, bold, italic) of each run of main paragraph 0.
fn runs(s: &Scenario) -> Vec<(String, bool, bool)> {
    let paragraph = s.document().paragraphs()[0].clone();
    paragraph
        .runs
        .iter()
        .map(|run| {
            (
                paragraph.text[run.start..run.end].to_owned(),
                run.format.bold == Some(true),
                run.format.italic == Some(true),
            )
        })
        .collect()
}

fn bold_text(s: &Scenario) -> String {
    runs(s)
        .into_iter()
        .filter(|run| run.1)
        .map(|run| run.0)
        .collect()
}

// ---- Space, punctuation, Enter -------------------------------------------

#[test]
fn autocorrect_fixes_a_word_on_space_punctuation_and_enter_keeping_case() {
    let mut s = Scenario::new_document("autocorrect-delimiters");
    s.clean_folder();
    typed(&mut s, "teh");
    expect(&s, "no delimiter yet", "teh");
    typed(&mut s, " ");
    expect(&s, "space", "the ");
    expect_caret(&s, "space", 0, 4);
    expect_status_is(&s, "space", "AutoCorrect: teh → the; Ctrl+Z to undo");
    // Typing goes on after it, and the next word is corrected too.
    typed(&mut s, "Teh adn ");
    expect(&s, "going on", "the The and ");
    expect_caret(&s, "going on", 0, 12);
    let mut wanted = String::from("the The and ");
    for delimiter in ['.', ',', ';', ':', '!', '?', ')'] {
        typed(&mut s, &format!("TEH{delimiter} "));
        wanted.push_str(&format!("THE{delimiter} "));
        expect(&s, "punctuation", &wanted);
        expect_caret(&s, "punctuation", 0, wanted.len());
    }
    // A replacement longer than the word, and one in brackets.
    typed(&mut s, "(alot ");
    wanted.push_str("(a lot ");
    expect(&s, "longer", &wanted);
    expect_caret(&s, "longer", 0, wanted.len());
    // Enter finishes a word.
    typed(&mut s, "recieve\n");
    wanted.push_str("receive\n");
    expect(&s, "Enter", &wanted);
    expect_caret(&s, "Enter", 1, 0);
    expect_status_is(
        &s,
        "Enter",
        "AutoCorrect: recieve → receive; Ctrl+Z to undo",
    );
    typed(&mut s, "dont stop.");
    wanted.push_str("don't stop.");
    expect(&s, "second paragraph", &wanted);
    // Other characters do not finish a word.
    typed(&mut s, " teh-");
    wanted.push_str(" teh-");
    expect(&s, "a hyphen is no delimiter", &wanted);
    let path = s.save_sam("DELIM.SAM");
    s.reopen(&path);
}

#[test]
fn autocorrect_leaves_numbers_addresses_paths_and_real_words() {
    let mut s = Scenario::new_document("autocorrect-left-alone");
    let text = "teh2 me@teh /teh a/teh C:\\teh www.teh http://teh tEh x_teh the ";
    typed(&mut s, text);
    expect(&s, "left alone", text);
}

#[test]
fn autocorrect_two_capitals_leaves_plurals_and_units() {
    let mut s = Scenario::new_document("autocorrect-two-capitals");
    typed(&mut s, "THe WOrd IDs PCs MHz GHz NASA OK McKay ");
    expect(
        &s,
        "two capitals",
        "The Word IDs PCs MHz GHz NASA OK McKay ",
    );
}

// ---- Undo -------------------------------------------------------------------

#[test]
fn autocorrect_ctrl_z_puts_back_the_word_keeps_the_space_and_redo_reapplies() {
    let mut s = Scenario::new_document("autocorrect-undo");
    let before = undo_len(&s);
    typed(&mut s, "teh ");
    expect(&s, "corrected", "the ");
    let corrected = undo_len(&s);
    if corrected < before + 2 {
        s.fail("steps", "the correction is not a step of its own");
    }
    undo(&mut s);
    expect(&s, "first Ctrl+Z", "teh ");
    expect_caret(&s, "first Ctrl+Z", 0, 4);
    assert_eq!(undo_len(&s), corrected - 1);
    redo(&mut s);
    expect(&s, "Redo", "the ");
    expect_caret(&s, "Redo", 0, 4);
    undo(&mut s);
    expect(&s, "again", "teh ");
    // The second Ctrl+Z undoes the typing.
    undo(&mut s);
    expect(&s, "second Ctrl+Z", "");
    assert_eq!(undo_len(&s), before, "typing and correction: two steps");
    redo(&mut s);
    expect(&s, "Redo typing", "teh ");
    expect_caret(&s, "Redo typing", 0, 4);
    redo(&mut s);
    expect(&s, "Redo correction", "the ");
    expect_caret(&s, "Redo correction", 0, 4);
}

#[test]
fn autocorrect_does_not_correct_again_after_ctrl_z() {
    let mut s = Scenario::new_document("autocorrect-not-again");
    typed(&mut s, "teh ");
    undo(&mut s);
    typed(&mut s, " . ");
    expect(&s, "more delimiters", "teh  . ");
    backspace(&mut s, 4);
    typed(&mut s, ", ");
    expect(&s, "delimiter replaced", "teh, ");
    // The next word typed is corrected as usual.
    typed(&mut s, "adn ");
    expect(&s, "next word", "teh, and ");
    expect_caret(&s, "next word", 0, 9);
}

#[test]
fn autocorrect_ctrl_z_after_enter_keeps_the_new_paragraph() {
    let mut s = Scenario::new_document("autocorrect-undo-enter");
    typed(&mut s, "teh\n");
    expect(&s, "Enter", "the\n");
    undo(&mut s);
    expect(&s, "Ctrl+Z", "teh\n");
    expect_caret(&s, "Ctrl+Z", 1, 0);
    typed(&mut s, "adn ");
    expect(&s, "typing on", "teh\nand ");
    expect_caret(&s, "typing on", 1, 4);
}

// ---- What counts as typed ---------------------------------------------------

#[test]
fn autocorrect_follows_backspace_inside_the_word_being_typed() {
    let mut s = Scenario::new_document("autocorrect-backspace");
    typed(&mut s, "one tej");
    backspace(&mut s, 1);
    typed(&mut s, "h ");
    expect(&s, "fixed after Backspace", "one the ");
    expect_caret(&s, "fixed after Backspace", 0, 8);
    typed(&mut s, "adnx");
    backspace(&mut s, 1);
    typed(&mut s, "\n");
    expect(&s, "Backspace then Enter", "one the and\n");
}

#[test]
fn autocorrect_leaves_a_word_of_the_document_the_caret_was_moved_to() {
    let mut s = Scenario::new(
        "autocorrect-moved-to",
        Document::from_plain_text("teh\nan te\nzz"),
    );
    let main = s.main_flow();
    s.caret(main, 0, 3, 1, false);
    typed(&mut s, " ");
    expect(&s, "space after an old word", "teh \nan te\nzz");
    // Enter after an old word.
    s.caret(main, 2, 2, 1, false);
    typed(&mut s, "\n");
    expect(&s, "Enter after an old word", "teh \nan te\nzz\n");
    // Finishing an old word by typing leaves it too: only part was typed.
    s.caret(main, 1, 5, 1, false);
    typed(&mut s, "h ");
    expect(&s, "a word half typed", "teh \nan teh \nzz\n");
    // Backspace first, in old text, then a space.
    s.caret(main, 0, 4, 1, false);
    backspace(&mut s, 1);
    typed(&mut s, " ");
    expect(&s, "Backspace in old text", "teh \nan teh \nzz\n");
}

/// §52: "a word the caret was moved into is left alone (only a word just
/// typed is checked)". Here the word was typed, but the caret then left it
/// for another paragraph and was put back: it is a word the caret was moved
/// to.
#[test]
fn autocorrect_leaves_a_typed_word_the_caret_left_and_came_back_to() {
    let mut s = Scenario::new(
        "autocorrect-came-back",
        Document::from_plain_text("\nSecond paragraph."),
    );
    let main = s.main_flow();
    s.caret(main, 0, 0, 1, false);
    typed(&mut s, "teh");
    s.caret(main, 1, 6, 1, false);
    s.caret(main, 0, 3, 1, false);
    typed(&mut s, " ");
    expect(&s, "space after coming back", "teh \nSecond paragraph.");
}

#[test]
fn autocorrect_leaves_pasted_text() {
    let mut s = Scenario::new_document("autocorrect-paste");
    s.edit("Paste a sentence", |rt| {
        rt.clipboard = Some("teh adn THe ".into());
        rt.send(Message::Command(CommandId::Paste));
    });
    expect(&s, "pasted", "teh adn THe ");
    // A pasted word, then a typed delimiter.
    s.act("Paste a word", |rt| {
        rt.clipboard = Some("teh".into());
        rt.send(Message::Command(CommandId::Paste));
    });
    typed(&mut s, " ");
    expect(&s, "space after a paste", "teh adn THe teh ");
    // A pasted single delimiter does not finish a typed word.
    typed(&mut s, "adn");
    s.act("Paste a space", |rt| {
        rt.clipboard = Some(" ".into());
        rt.send(Message::Command(CommandId::Paste));
    });
    expect(&s, "pasted space", "teh adn THe teh adn ");
    // Typing after it goes on being corrected.
    typed(&mut s, "hte ");
    expect(&s, "typed after", "teh adn THe teh adn the ");
}

// ---- Formatting ---------------------------------------------------------------

#[test]
fn autocorrect_keeps_the_words_formatting() {
    let mut s = Scenario::new_document("autocorrect-formatting");
    s.clean_folder();
    s.command_act(CommandId::Bold);
    typed(&mut s, "teh ");
    expect(&s, "bold teh", "the ");
    assert_eq!(bold_text(&s), "the ", "{:?}", runs(&s));
    typed(&mut s, "THe ");
    expect(&s, "bold THe", "the The ");
    assert_eq!(bold_text(&s), "the The ", "{:?}", runs(&s));
    // Bold off before the space: the word stays bold, the space is not.
    typed(&mut s, "alot");
    s.command_act(CommandId::Bold);
    typed(&mut s, " ");
    expect(&s, "longer bold word", "the The a lot ");
    assert_eq!(bold_text(&s), "the The a lot", "{:?}", runs(&s));
    typed(&mut s, "adn ");
    expect(&s, "plain", "the The a lot and ");
    assert_eq!(bold_text(&s), "the The a lot", "{:?}", runs(&s));
    let path = s.save_sam("FORMAT.SAM");
    s.reopen(&path);
}

/// The characters a correction changes keep their own formatting: here
/// only the first capital of `THe` is italic, and the `H` made small is
/// not.
#[test]
fn autocorrect_a_changed_letter_does_not_take_its_neighbours_formatting() {
    let mut s = Scenario::new_document("autocorrect-mixed-format");
    s.command_act(CommandId::Italic);
    typed(&mut s, "T");
    s.command_act(CommandId::Italic);
    typed(&mut s, "He");
    let italic = |s: &Scenario| -> String {
        runs(s)
            .into_iter()
            .filter(|run| run.2)
            .map(|run| run.0)
            .collect()
    };
    assert_eq!(italic(&s), "T", "the fixture: {:?}", runs(&s));
    typed(&mut s, " ");
    expect(&s, "corrected", "The ");
    assert_eq!(italic(&s), "T", "after the correction: {:?}", runs(&s));
}

// ---- Protected text, tables, other flows ---------------------------------

#[test]
fn autocorrect_leaves_protected_text() {
    let mut s = Scenario::new_document("autocorrect-protected");
    let main = s.main_flow();
    let protected = |s: &Scenario| crate::page_editing::protected_stretches(s.document(), main, 0);
    // Protected Text chosen at the caret covers the next key: a word with
    // a protected letter, first or last, is left as it is.
    s.command_act(CommandId::ProtectedText);
    typed(&mut s, "teh ");
    assert_eq!(protected(&s), vec![0..1], "the fixture's protected letter");
    expect(&s, "first letter protected", "teh ");
    typed(&mut s, "ad");
    s.command_act(CommandId::ProtectedText);
    if s.app().character_state(CharacterAttribute::Protected) != ToggleState::On {
        s.command_act(CommandId::ProtectedText);
    }
    typed(&mut s, "n");
    assert_eq!(protected(&s), vec![0..1, 6..7], "{:?}", protected(&s));
    typed(&mut s, " ");
    expect(&s, "last letter protected", "teh adn ");
    typed(&mut s, "hte ");
    expect(&s, "unprotected after", "teh adn the ");
}

fn only_table_frame(s: &Scenario) -> FrameId {
    s.document()
        .frame_stack()
        .iter()
        .copied()
        .find(|id| {
            matches!(
                s.document().frame(*id).unwrap().content,
                FrameContent::Table(_)
            )
        })
        .unwrap_or_else(|| s.fail("table", "no table"))
}

#[test]
fn autocorrect_works_in_a_table_cell_and_leaves_a_formula_cell() {
    let mut s = Scenario::new_document("autocorrect-table");
    s.clean_folder();
    s.act("Insert a 2 by 2 table", |rt| {
        rt.send(Message::Command(CommandId::Table));
        rt.send(Message::InsertTable(InsertTableAction::Pick(2, 2)));
        rt.send(Message::InsertTable(InsertTableAction::Insert));
    });
    let frame = only_table_frame(&s);
    let first = cell(s.document(), frame, 0, 0);
    let second = cell(s.document(), frame, 0, 1);
    s.caret(first, 0, 0, 1, false);
    typed(&mut s, "teh ");
    expect_flow(&s, first, "the ");
    expect_caret(&s, "cell", 0, 4);
    typed(&mut s, "adn\n");
    expect_flow(&s, first, "the and\n");
    expect_caret(&s, "cell Enter", 1, 0);
    undo(&mut s);
    expect_flow(&s, first, "the adn\n");
    expect_caret(&s, "cell Ctrl+Z", 1, 0);
    // Tab is not one of the finishing keys.
    s.caret(second, 0, 0, 1, false);
    typed(&mut s, "teh");
    s.act("Tab", |rt| {
        rt.send(Message::Page(PageAction::CellStep { forward: true }));
    });
    expect_flow(&s, second, "teh");
    typed(&mut s, " ");
    let third = cell(s.document(), frame, 1, 0);
    expect_flow(&s, third, " ");
    expect_flow(&s, second, "teh");

    // A formula cell refuses typing, so nothing there changes.
    let formula = cell(s.document(), frame, 1, 1);
    s.caret(formula, 0, 0, 1, false);
    s.act("put a formula in the cell", |rt| {
        rt.app
            .apply_formula(crate::table_formula::FormulaChange::Set("1+1".into()));
    });
    let held = flow_text(s.app(), formula);
    s.caret(formula, 0, held.len(), 1, false);
    s.expect_status("formula");
    let steps = undo_len(&s);
    s.no_change("type in the formula cell", |rt| keys(rt, " teh \n"));
    expect_flow(&s, formula, &held);
    assert_eq!(undo_len(&s), steps);
}

#[test]
fn autocorrect_works_in_a_text_frame_a_header_and_a_footnote() {
    use crate::page_dialogs::CreateFrameAction;
    let mut s = Scenario::new_document("autocorrect-flows");
    s.clean_folder();
    typed(&mut s, "Main text.");
    let main = s.main_flow();

    s.command(CommandId::Footnote);
    let footnote = s.app().page_selection.focus.flow;
    assert_ne!(footnote, main);
    typed(&mut s, "teh note\nadn ");
    expect_flow(&s, footnote, "the note\nand ");
    expect_caret(&s, "footnote", 1, 4);
    undo(&mut s);
    expect_flow(&s, footnote, "the note\nadn ");

    s.caret(main, 0, 0, 1, false);
    s.command_act(CommandId::GoToHeader);
    let header = s.app().page_selection.focus.flow;
    assert!(header != main && header != footnote);
    typed(&mut s, "teh head ");
    expect_flow(&s, header, "the head ");
    expect_caret(&s, "header", 0, 9);

    s.caret(main, 0, 0, 1, false);
    s.act("Insert a frame", |rt| {
        rt.send(Message::Command(CommandId::Frame));
        rt.send(Message::CreateFrame(CreateFrameAction::Create));
    });
    let frame = *s.document().frame_stack().last().unwrap();
    let FrameContent::Text(flow) = s.document().frame(frame).unwrap().content else {
        s.fail("frame", "not a text frame");
    };
    s.caret(flow, 0, 0, 1, false);
    typed(&mut s, "teh box. ");
    expect_flow(&s, flow, "the box. ");
    expect_caret(&s, "frame", 0, 9);
    expect(&s, "main untouched", "Main text.\u{FFFC}");
}

// ---- Language, glossary, switched off ---------------------------------------

#[test]
fn autocorrect_built_ins_are_english_only_and_the_users_work_everywhere() {
    let mut s = Scenario::new_document("autocorrect-language");
    s.app_mut()
        .preferences
        .autocorrect_list
        .own
        .insert("brb".into(), "be right back".into());
    s.edit("set French", |rt| {
        drop(
            rt.app
                .set_document_language(amipro_document::Language::ami_pro(3)),
        );
    });
    assert_eq!(s.document().language().number, 3);
    typed(&mut s, "teh Brb THe ");
    expect(&s, "French", "teh Be right back The ");
}

fn scratch_records(name: &str) -> std::path::PathBuf {
    let path = scratch_glossary(name);
    let bytes = amipro_formats::glossary::append_record(
        &std::fs::read(&path).unwrap(),
        "teh",
        b"The Example Heading",
    )
    .unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn autocorrect_leaves_a_glossary_record_name_for_ctrl_k() {
    let mut s = Scenario::new_document("autocorrect-glossary");
    let path = scratch_records("scenario-autocorrect-glossary");
    s.app_mut().preferences.glossary_file = path.display().to_string();
    typed(&mut s, "adn teh");
    typed(&mut s, " ");
    expect(&s, "record name kept", "and teh ");
    backspace(&mut s, 1);
    s.command(CommandId::InsertGlossary);
    expect(&s, "Ctrl+K", "and The Example Heading");
}

#[test]
fn autocorrect_switched_off_changes_nothing() {
    let mut s = Scenario::new_document("autocorrect-off");
    rules(
        &mut s,
        Rules {
            enabled: false,
            ..smart()
        },
    );
    let text = "teh THe \"a\" -- yes. no ";
    typed(&mut s, text);
    expect(&s, "off", text);
    // Each rule's own switch.
    rules(
        &mut s,
        Rules {
            replace: false,
            ..Rules::default()
        },
    );
    typed(&mut s, "teh THe ");
    expect(&s, "no list", &format!("{text}teh The "));
    rules(
        &mut s,
        Rules {
            two_capitals: false,
            ..Rules::default()
        },
    );
    typed(&mut s, "teh WOrd ");
    expect(&s, "no two capitals", &format!("{text}teh The the WOrd "));
}

// ---- Sentence capitals, quotes, dashes -------------------------------------

#[test]
fn autocorrect_sentence_capital_quotes_and_dashes_are_off_until_switched_on() {
    let mut s = Scenario::new_document("autocorrect-optional");
    s.clean_folder();
    let plain = "yes. no \"a\" 'b' -- ";
    typed(&mut s, plain);
    expect(&s, "off by default", plain);
    typed(&mut s, "\n");
    rules(&mut s, smart());
    typed(
        &mut s,
        "hello. there! how? \"fine,\" i don't know -- 'ok' dont ",
    );
    let wanted = format!("{plain}\nHello. There! How? “Fine,” i don’t know — ‘ok’ don’t ");
    expect(&s, "on", &wanted);
    expect_caret(&s, "on", 1, wanted.len() - plain.len() - 1);
    // A third hyphen types as it is.
    typed(&mut s, "---");
    expect(&s, "three hyphens", &format!("{wanted}—-"));
    typed(&mut s, "\nnext");
    typed(&mut s, "\n");
    expect(&s, "a new paragraph", &format!("{wanted}—-\nNext\n"));
    let path = s.save_sam("QUOTES.SAM");
    let reopened = s.reopen(&path);
    assert!(reopened.main_text().contains("“Fine,”"));
    assert!(reopened.main_text().contains('—'));
}

#[test]
fn autocorrect_ctrl_z_gives_back_the_straight_quote_and_the_hyphens() {
    let mut s = Scenario::new_document("autocorrect-quote-undo");
    rules(
        &mut s,
        Rules {
            quotes: true,
            ..Rules::default()
        },
    );
    typed(&mut s, "say \"");
    expect(&s, "curly", "say “");
    expect_caret(&s, "curly", 0, "say “".len());
    undo(&mut s);
    expect(&s, "Ctrl+Z", "say \"");
    expect_caret(&s, "Ctrl+Z", 0, 5);
    redo(&mut s);
    expect(&s, "Redo", "say “");
    expect_caret(&s, "Redo", 0, "say “".len());
    undo(&mut s);
    typed(&mut s, "hi ");
    expect(&s, "typing on", "say \"hi ");

    typed(&mut s, "--");
    expect(&s, "dash", "say \"hi —");
    expect_caret(&s, "dash", 0, "say \"hi —".len());
    undo(&mut s);
    expect(&s, "Ctrl+Z dash", "say \"hi --");
    expect_caret(&s, "Ctrl+Z dash", 0, 10);
    typed(&mut s, " ");
    expect(&s, "no dash again", "say \"hi -- ");
    typed(&mut s, "don'");
    expect(&s, "apostrophe", "say \"hi -- don’");
    typed(&mut s, "t ");
    expect(&s, "don't", "say \"hi -- don’t ");
}

/// A hyphen of the document, not just typed, is not taken into a dash.
#[test]
fn autocorrect_dash_does_not_take_a_hyphen_the_caret_was_moved_to() {
    let mut s = Scenario::new("autocorrect-old-hyphen", Document::from_plain_text("a -"));
    rules(&mut s, smart());
    let main = s.main_flow();
    s.caret(main, 0, 3, 1, false);
    typed(&mut s, "-");
    expect(&s, "old hyphen", "a --");
}

// ---- Real keys through the window -------------------------------------------

fn real_key(rt: &mut Runtime, key: Key, modifiers: Modifiers) {
    window_key(rt, key, modifiers);
}

/// Each character as the window delivers it.
fn real_keys(s: &mut Scenario, text: &str) {
    let owned = text.to_owned();
    s.act(&format!("window keys {text:?}"), move |rt| {
        for character in owned.chars() {
            let key = match character {
                '\n' => Key::Named(Named::Enter),
                _ => Key::Character(character.to_string().into()),
            };
            real_key(rt, key, Modifiers::empty());
        }
    });
}

#[test]
fn autocorrect_with_real_key_events_through_the_window() {
    let mut s = Scenario::new_document("autocorrect-window-keys");
    s.clean_folder();
    s.act("the page takes the keyboard", |rt| {
        rt.app.page_keyboard += 1;
        rt.redraw();
    });
    real_keys(&mut s, "teh adn. THe\nrecieve ");
    expect(&s, "window keys", "the and. The\nreceive ");
    expect_caret(&s, "window keys", 1, 8);
    s.act("Ctrl+Z", |rt| {
        real_key(rt, Key::Character("z".into()), Modifiers::CTRL);
    });
    expect(&s, "Ctrl+Z", "the and. The\nrecieve ");
    expect_caret(&s, "Ctrl+Z", 1, 8);
    real_keys(&mut s, "hte");
    s.act("window Backspace", |rt| {
        real_key(rt, Key::Named(Named::Backspace), Modifiers::empty());
    });
    real_keys(&mut s, "e ");
    expect(&s, "Backspace", "the and. The\nrecieve the ");
    let path = s.save_sam("KEYS.SAM");
    s.reopen(&path);
}

// ---- Preferences ------------------------------------------------------------

fn pref(s: &mut Scenario, what: &str, action: A) {
    s.no_change(what, move |rt| {
        rt.send(Message::Preferences(action));
    });
}

fn auto_action(s: &mut Scenario, what: &str, action: AutoAction) {
    pref(s, what, A::AutoCorrect(action));
}

fn open_page(s: &mut Scenario) {
    s.command_act(CommandId::AutoCorrect);
    let state = s.app().preferences_dialog.as_ref();
    assert_eq!(state.map(|state| state.page), Some(Page::AutoCorrect));
}

fn state(s: &Scenario) -> crate::preferences_dialog::PreferencesState {
    s.app()
        .preferences_dialog
        .clone()
        .expect("Preferences open")
}

fn render_small(s: &Scenario) {
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        let rgb = render_window(s.app(), (900, 640), &theme, false);
        assert_eq!(rgb.len(), 900 * 640 * 3);
    }
}

#[test]
fn autocorrect_preferences_page_adds_removes_switches_and_persists() {
    let mut s = Scenario::new_document("autocorrect-preferences");
    let folder = s.clean_folder();
    let (settings, _) = scratch_settings(&folder);
    s.app_mut().settings = Some(settings);
    s.rt.window = cosmic::iced::Size::new(900.0, 640.0);
    typed(&mut s, "omw ");
    s.select_main((0, 0), (0, 3));
    open_page(&mut s);
    assert_eq!(
        state(&s).auto_typed,
        "omw",
        "the selected word is filled in"
    );
    assert!(cosmic::Application::dialog(s.app()).is_some());
    render_small(&s);

    // The Add button's action.
    auto_action(&mut s, "with", AutoAction::Replacement("on my way".into()));
    auto_action(&mut s, "Add", AutoAction::Add);
    assert_eq!(
        s.app().preferences.autocorrect_list.own.get("omw"),
        Some(&"on my way".to_owned())
    );
    assert_eq!(
        (state(&s).auto_typed, state(&s).auto_replacement),
        (String::new(), String::new())
    );

    // Enter, through the dialog's keys.
    auto_action(&mut s, "typed", AutoAction::Typed("afaik".into()));
    auto_action(
        &mut s,
        "with",
        AutoAction::Replacement("as far as I know".into()),
    );
    s.no_change("Enter adds", |rt| {
        window_key(rt, Key::Named(Named::Enter), Modifiers::empty());
    });
    assert!(
        s.app().preferences_dialog.is_some(),
        "Enter adds, not closes"
    );
    assert_eq!(
        s.app().preferences.autocorrect_list.own.get("afaik"),
        Some(&"as far as I know".to_owned())
    );

    // A refused entry shows why; typing clears it.
    auto_action(&mut s, "typed", AutoAction::Typed("two words".into()));
    auto_action(&mut s, "with", AutoAction::Replacement("x".into()));
    auto_action(&mut s, "Add refused", AutoAction::Add);
    assert_eq!(
        state(&s).auto_problem,
        Some("The word to replace cannot have a space in it.")
    );
    assert_eq!(s.app().preferences.autocorrect_list.own.len(), 2);
    assert_eq!(state(&s).auto_typed, "two words", "the entry stays");
    render_small(&s);
    auto_action(&mut s, "retype", AutoAction::Typed("end.".into()));
    assert_eq!(state(&s).auto_problem, None);
    auto_action(&mut s, "Add refused", AutoAction::Add);
    assert!(state(&s).auto_problem.is_some());
    auto_action(&mut s, "clear", AutoAction::Typed(String::new()));
    auto_action(&mut s, "Add empty", AutoAction::Add);
    assert!(state(&s).auto_problem.is_some());

    auto_action(&mut s, "Remove", AutoAction::Remove("afaik".into()));
    assert!(
        !s.app()
            .preferences
            .autocorrect_list
            .own
            .contains_key("afaik")
    );
    auto_action(&mut s, "teh off", AutoAction::BuiltIn("teh".into(), false));
    auto_action(&mut s, "adn off", AutoAction::BuiltIn("adn".into(), false));
    auto_action(&mut s, "adn on", AutoAction::BuiltIn("adn".into(), true));
    let changed = Rules {
        two_capitals: false,
        quotes: true,
        ..Rules::default()
    };
    auto_action(&mut s, "switches", AutoAction::Rules(changed));
    for filter in ["omw", "nothing matches this", ""] {
        auto_action(&mut s, "filter", AutoAction::Filter(filter.into()));
        assert_eq!(state(&s).auto_filter, filter);
        render_small(&s);
    }
    assert!(crate::preferences_dialog::filtered(
        "MY",
        "omw",
        "on my way"
    ));
    assert!(!crate::preferences_dialog::filtered(
        "zzz",
        "omw",
        "on my way"
    ));
    s.no_change("Enter with nothing typed closes", |rt| {
        window_key(rt, Key::Named(Named::Enter), Modifiers::empty());
    });
    assert!(s.app().preferences_dialog.is_none());

    // They apply at once.
    s.caret_to_end();
    typed(&mut s, "omw teh adn THe \"x ");
    expect(&s, "applied", "omw on my way teh and THe “x ");

    // After a restart: the switches and the list.
    let restored = scratch_settings(&folder).1;
    assert_eq!(restored.autocorrect, changed);
    assert_eq!(
        restored.autocorrect_list,
        s.app().preferences.autocorrect_list
    );
    assert!(restored.autocorrect_list.off.contains("teh"));
    assert!(!restored.autocorrect_list.off.contains("adn"));
    let mut restarted = Scenario::new_document("autocorrect-preferences");
    restarted.app_mut().preferences = restored;
    typed(&mut restarted, "omw teh adn ");
    expect(&restarted, "restarted", "on my way teh and ");

    // The whole feature off persists too.
    open_page(&mut s);
    auto_action(
        &mut s,
        "off",
        AutoAction::Rules(Rules {
            enabled: false,
            ..changed
        }),
    );
    render_small(&s);
    pref(&mut s, "Close", A::Close);
    assert!(!scratch_settings(&folder).1.autocorrect.enabled);
}

#[test]
fn autocorrect_command_takes_only_a_selected_single_word() {
    let mut s = Scenario::new(
        "autocorrect-command",
        Document::from_plain_text("two words"),
    );
    open_page(&mut s);
    assert_eq!(state(&s).auto_typed, "");
    pref(&mut s, "Close", A::Close);
    s.select_main((0, 0), (0, 9));
    open_page(&mut s);
    assert_eq!(state(&s).auto_typed, "");
}
