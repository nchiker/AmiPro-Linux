//! AutoCorrect on the page surface (`docs/Design/UI_SPEC.md` §52): after a
//! typed key, the word it finished, or the quote or dash it made, is put
//! right as an undo step of its own. The rules are
//! `amipro_editing::autocorrect`.

use amipro_document::FlowId;
use amipro_editing::autocorrect::{Context, DELIMITERS, correct_word, typed_symbol};
use amipro_editing::{Command, TextPosition};

use crate::page_editing::{PageAction, PageSelection};
use crate::{AmiProApp, page_editing, preferences_dialog};

/// The text typed without a break, up to the caret: only a word typed in
/// it is corrected, not one the caret was moved to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TypedSpan {
    flow: FlowId,
    paragraph: usize,
    from: usize,
    to: usize,
    /// The history's change count after its last key.
    changes: u64,
}

/// What a key leaves to be put right: the bytes `start..end` of a paragraph
/// and the text for them.
struct Fix {
    flow: FlowId,
    paragraph: usize,
    start: usize,
    end: usize,
    text: String,
}

impl AmiProApp {
    /// After a key changed the document: `start` is where its text went (the
    /// selection's start before it), `changes` the history's count before
    /// it.
    pub(crate) fn autocorrect_typed(
        &mut self,
        action: &PageAction,
        start: TextPosition,
        changes: u64,
    ) {
        let rules = self.preferences.autocorrect;
        let session = &mut self.sessions[self.active_session];
        let caret = session.page_selection.focus;
        // The span this key goes on from.
        let span = session.typed_span.take().filter(|span| {
            span.flow == start.flow
                && span.paragraph == start.paragraph
                && span.to == start.byte
                && span.changes == changes
        });
        let now = session.history.changes();
        let (typed, from, check) = match action {
            PageAction::Insert(text) => {
                if caret.flow != start.flow || caret.paragraph != start.paragraph {
                    return;
                }
                let from = span.map_or(start.byte, |span| span.from);
                session.typed_span = Some(TypedSpan {
                    flow: caret.flow,
                    paragraph: caret.paragraph,
                    from,
                    to: caret.byte,
                    changes: now,
                });
                let mut characters = text.chars();
                match (characters.next(), characters.next()) {
                    (Some(c), None) => (Some(c), from, start),
                    _ => return,
                }
            }
            PageAction::Backspace => {
                if let Some(span) = span
                    && caret.flow == span.flow
                    && caret.paragraph == span.paragraph
                {
                    session.typed_span = Some(TypedSpan {
                        from: span.from.min(caret.byte),
                        to: caret.byte,
                        changes: now,
                        ..span
                    });
                }
                return;
            }
            // Enter finishes the word before it.
            PageAction::ParagraphBreak => match span {
                Some(span) => (None, span.from, start),
                None => return,
            },
            _ => return,
        };
        if !rules.enabled {
            return;
        }
        let Some(text) = session
            .document
            .flow(check.flow)
            .and_then(|flow| flow.paragraph(check.paragraph))
            .map(|paragraph| paragraph.text.clone())
        else {
            return;
        };
        // The paragraph's text before the key.
        let Some(before) = text.get(..check.byte) else {
            return;
        };
        let fix = |start: usize, end: usize, text: String| Fix {
            flow: check.flow,
            paragraph: check.paragraph,
            start,
            end,
            text,
        };
        let symbol = typed
            .filter(|_| rules.quotes)
            .and_then(|c| typed_symbol(before, c).map(|made| (c, made)));
        if let Some((c, (back, symbol))) = symbol {
            // A dash takes the hyphen before it, which must be typed too.
            let Some(start) = check.byte.checked_sub(back).filter(|start| *start >= from) else {
                return;
            };
            let end = check.byte + c.len_utf8();
            self.apply_fix(fix(start, end, symbol.to_string()), None);
            return;
        }
        if typed.is_some_and(|c| !DELIMITERS.contains(&c)) {
            return;
        }
        let english = session
            .document
            .language()
            .locale()
            .is_some_and(|locale| locale.starts_with("en"));
        let Some(correction) = correct_word(
            before,
            rules,
            &self.preferences.autocorrect_list,
            Context { english },
        ) else {
            return;
        };
        if correction.start < from {
            return;
        }
        let word = before[correction.start..correction.end].to_owned();
        // A glossary record's name is for Ctrl+K.
        if self.glossary_record(&word).is_some() {
            return;
        }
        let said = format!(
            "AutoCorrect: {word} → {}; Ctrl+Z to undo",
            correction.replacement
        );
        self.apply_fix(
            fix(correction.start, correction.end, correction.replacement),
            Some(said),
        );
    }

    /// Puts a correction in as one undo step, changing only the characters
    /// that differ (so the others keep their formatting), the caret staying
    /// where it was in the text.
    fn apply_fix(&mut self, fix: Fix, said: Option<String>) {
        let session = &mut self.sessions[self.active_session];
        let protected =
            page_editing::protected_stretches(&session.document, fix.flow, fix.paragraph);
        if protected
            .iter()
            .any(|stretch| stretch.start < fix.end && fix.start < stretch.end)
        {
            return;
        }
        let Some(old) = session
            .document
            .flow(fix.flow)
            .and_then(|flow| flow.paragraph(fix.paragraph))
            .and_then(|paragraph| paragraph.text.get(fix.start..fix.end))
        else {
            return;
        };
        let (start, end, text) = difference(old, &fix.text);
        let (start, end) = (fix.start + start, fix.start + end);
        let at = |byte| TextPosition {
            flow: fix.flow,
            paragraph: fix.paragraph,
            byte,
        };
        let mut caret = session.page_selection.focus;
        if caret.flow == fix.flow && caret.paragraph == fix.paragraph && caret.byte >= end {
            caret.byte = caret.byte - (end - start) + text.len();
        }
        let page = session.page_selection.page;
        let span = session.typed_span;
        let command = Command::ReplaceKeepingFormat {
            start: at(start),
            end: at(end),
            text,
        };
        if !session.execute_page_command(&command) {
            return;
        }
        session.page_selection =
            page_editing::valid_selection(&session.document, PageSelection::caret(caret, page));
        session.sync_editor_to_page();
        let now = session.history.changes();
        // Typing goes on after the corrected word.
        session.typed_span = span
            .filter(|span| span.flow == caret.flow && span.paragraph == caret.paragraph)
            .map(|span| TypedSpan {
                to: caret.byte,
                changes: now,
                ..span
            });
        if let Some(said) = said {
            session.status = said;
        }
    }

    /// Forgets the text just typed once the caret has left its end, however
    /// it moved: coming back does not make it newly typed.
    pub(crate) fn drop_left_typing(&mut self) {
        let session = &mut self.sessions[self.active_session];
        let focus = session.page_selection.focus;
        let here = session.frame_selection.is_none()
            && session.page_selection.is_caret()
            && session.typed_span.is_some_and(|span| {
                (span.flow, span.paragraph, span.to) == (focus.flow, focus.paragraph, focus.byte)
            });
        if !here {
            session.typed_span = None;
        }
    }

    /// Tools › AutoCorrect…: Preferences at its AutoCorrect page, a selected
    /// word in the box of the word to replace.
    pub(crate) fn open_autocorrect_preferences(&mut self) {
        let selected = self
            .selected_text()
            .filter(|word| !word.is_empty() && !word.contains(char::is_whitespace));
        self.open_preferences(preferences_dialog::Page::AutoCorrect);
        if let (Some(state), Some(word)) = (self.preferences_dialog.as_mut(), selected) {
            state.auto_typed = word;
        }
    }
}

/// The bytes of `old` to replace, and with what, to make it `new`: the
/// characters between their common start and common end.
fn difference(old: &str, new: &str) -> (usize, usize, String) {
    let start: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let end: usize = old[start..]
        .chars()
        .rev()
        .zip(new[start..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (
        start,
        old.len() - end,
        new[start..new.len() - end].to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::difference;

    #[test]
    fn only_what_differs_is_replaced() {
        for (old, new, wanted) in [
            ("teh", "the", (1, 3, "he")),
            ("THe", "The", (1, 2, "h")),
            ("dont", "don't", (3, 3, "'")),
            ("é", "ée", (2, 2, "e")),
            ("aa", "a", (1, 2, "")),
            ("\"", "“", (0, 1, "“")),
        ] {
            let (start, end, text) = difference(old, new);
            assert_eq!((start, end, text.as_str()), wanted, "{old} {new}");
        }
    }
}
