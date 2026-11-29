//! AutoCorrect's rules (`docs/Design/UI_SPEC.md` §52): what a word just
//! typed becomes, and what a typed quote or dash becomes. Pure text; the
//! app decides when to ask and what may be changed.

use std::collections::{BTreeMap, BTreeSet};

/// The typed characters that finish a word (Enter does too).
pub const DELIMITERS: [char; 8] = [' ', '.', ',', ';', ':', '!', '?', ')'];

/// The built-in replacements, for English text: the app's own short list of
/// common slips, none of them a word itself.
pub const BUILT_IN: &[(&str, &str)] = &[
    ("abotu", "about"),
    ("accomodate", "accommodate"),
    ("acheive", "achieve"),
    ("acn", "can"),
    ("adn", "and"),
    ("agian", "again"),
    ("ahve", "have"),
    ("alot", "a lot"),
    ("alwasy", "always"),
    ("aparent", "apparent"),
    ("arent", "aren't"),
    ("becasue", "because"),
    ("becuase", "because"),
    ("befor", "before"),
    ("beleive", "believe"),
    ("calender", "calendar"),
    ("cant", "can't"),
    ("collegue", "colleague"),
    ("comittee", "committee"),
    ("coudl", "could"),
    ("couldnt", "couldn't"),
    ("definately", "definitely"),
    ("didnt", "didn't"),
    ("doesnt", "doesn't"),
    ("dont", "don't"),
    ("embarass", "embarrass"),
    ("enviroment", "environment"),
    ("existance", "existence"),
    ("freind", "friend"),
    ("goverment", "government"),
    ("hadnt", "hadn't"),
    ("hasnt", "hasn't"),
    ("havent", "haven't"),
    ("hte", "the"),
    ("isnt", "isn't"),
    ("jsut", "just"),
    ("knwo", "know"),
    ("liek", "like"),
    ("neccessary", "necessary"),
    ("occured", "occurred"),
    ("occurence", "occurrence"),
    ("peice", "piece"),
    ("recieve", "receive"),
    ("recieved", "received"),
    ("seperate", "separate"),
    ("shoudl", "should"),
    ("shouldnt", "shouldn't"),
    ("succesful", "successful"),
    ("taht", "that"),
    ("teh", "the"),
    ("thier", "their"),
    ("thsi", "this"),
    ("tommorow", "tomorrow"),
    ("truely", "truly"),
    ("untill", "until"),
    ("waht", "what"),
    ("wasnt", "wasn't"),
    ("wehn", "when"),
    ("wich", "which"),
    ("wierd", "weird"),
    ("wiht", "with"),
    ("woudl", "would"),
    ("wouldnt", "wouldn't"),
    ("yoru", "your"),
];

/// Words the two-capitals rule leaves alone.
const KEPT: [&str; 6] = ["MHz", "GHz", "KHz", "THz", "MPa", "GPa"];

/// Which rules run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rules {
    /// The whole feature.
    pub enabled: bool,
    pub replace: bool,
    pub two_capitals: bool,
    pub sentence_capital: bool,
    pub quotes: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            enabled: true,
            replace: true,
            two_capitals: true,
            sentence_capital: false,
            quotes: false,
        }
    }
}

/// The replacements: the built-in ones less those switched off, and the
/// user's own, which come first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Replacements {
    /// Typed word to replacement.
    pub own: BTreeMap<String, String>,
    /// Built-in words switched off.
    pub off: BTreeSet<String>,
}

impl Replacements {
    /// The built-in replacement of `word` (any case), switched off or not.
    pub fn built_in(word: &str) -> Option<&'static str> {
        BUILT_IN
            .iter()
            .find(|(typed, _)| *typed == word)
            .map(|(_, replacement)| *replacement)
    }

    /// What `word` is replaced with, its case kept. The built-in entries
    /// count only for `english` text.
    pub fn lookup(&self, word: &str, english: bool) -> Option<String> {
        // An entry typed exactly so is used exactly so.
        if let Some(replacement) = self.own.get(word) {
            return Some(replacement.clone());
        }
        let lower = word.to_lowercase();
        let replacement = match self.own.get(&lower) {
            Some(replacement) => replacement.as_str(),
            None if english && !self.off.contains(&lower) => Self::built_in(&lower)?,
            None => return None,
        };
        let mut letters = word.chars().filter(|c| c.is_alphabetic());
        let first = letters.next()?;
        let rest: Vec<char> = letters.collect();
        if word == lower {
            Some(replacement.to_owned())
        } else if first.is_uppercase() && rest.iter().all(|c| c.is_lowercase()) {
            Some(capitalised(replacement))
        } else if first.is_uppercase() && rest.iter().all(|c| c.is_uppercase()) {
            Some(replacement.to_uppercase())
        } else {
            None
        }
    }

    /// The file the user's changes are kept in: a line per entry,
    /// `typed<TAB>replacement`, and `-word` for a built-in switched off.
    pub fn to_file(&self) -> String {
        let mut out = String::new();
        for (typed, replacement) in &self.own {
            out.push_str(&format!("{typed}\t{replacement}\n"));
        }
        for word in &self.off {
            out.push_str(&format!("-{word}\n"));
        }
        out
    }

    /// Reads [`Self::to_file`]'s lines; others are passed over.
    pub fn from_file(text: &str) -> Self {
        let mut out = Self::default();
        for line in text.lines() {
            if let Some((typed, replacement)) = line.split_once('\t') {
                if Self::entry_problem(typed, replacement).is_none() {
                    out.own.insert(typed.to_owned(), replacement.to_owned());
                }
            } else if let Some(word) = line.strip_prefix('-')
                && Self::built_in(word).is_some()
            {
                out.off.insert(word.to_owned());
            }
        }
        out
    }

    /// Why an entry of the user's cannot be added.
    pub fn entry_problem(typed: &str, replacement: &str) -> Option<&'static str> {
        if typed.is_empty() || replacement.is_empty() {
            Some("Type both a word and what replaces it.")
        } else if typed.chars().any(char::is_whitespace) {
            Some("The word to replace cannot have a space in it.")
        } else if typed.ends_with(DELIMITERS) {
            Some("The word to replace cannot end in punctuation.")
        } else if replacement.chars().any(char::is_control) {
            Some("The replacement is one line of text.")
        } else if typed == replacement {
            Some("The replacement is the same as the word.")
        } else if typed.len() > 100 || replacement.len() > 500 {
            Some("The entry is too long.")
        } else {
            None
        }
    }
}

fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// A word to be put in place of the bytes `start..end`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Correction {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
}

/// What may be said of the word besides its letters.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context {
    /// The text's language is English.
    pub english: bool,
}

/// The correction of the word that ends `before`, the paragraph's text up to
/// the delimiter just typed.
pub fn correct_word(
    before: &str,
    rules: Rules,
    replacements: &Replacements,
    context: Context,
) -> Option<Correction> {
    if !rules.enabled {
        return None;
    }
    let token_start = before
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace() || matches!(c, '—' | '–' | '\u{FFFC}'))
        .map_or(0, |(at, c)| at + c.len_utf8());
    let token = &before[token_start..];
    // Opening punctuation is not part of the word.
    let word = token.trim_start_matches(['(', '[', '{', '"', '\'', '“', '‘']);
    let start = before.len() - word.len();
    if word.is_empty() {
        return None;
    }
    // An entry of the user's may hold any characters.
    let own = rules
        .replace
        .then(|| replacements.own.get(word).cloned())
        .flatten();
    // Addresses, paths, file names, and numbers are left alone.
    let plain = word
        .chars()
        .all(|c| c.is_alphabetic() || matches!(c, '\'' | '’' | '-'));
    if own.is_none() && !plain {
        return None;
    }
    let mut result = own
        .or_else(|| {
            rules
                .replace
                .then(|| replacements.lookup(word, context.english))
                .flatten()
        })
        .unwrap_or_else(|| word.to_owned());
    if rules.two_capitals && result == word && two_capitals(word) {
        let mut characters = word.chars();
        let first: String = characters.next().into_iter().collect();
        result = first + &characters.as_str().to_lowercase();
    }
    if rules.sentence_capital
        && starts_sentence(&before[..start])
        && result.chars().next().is_some_and(char::is_lowercase)
        // A word with a capital inside (iPhone) is meant so.
        && !result.chars().any(char::is_uppercase)
    {
        result = capitalised(&result);
    }
    if rules.quotes {
        result = result.replace('\'', "’");
    }
    (result != word).then_some(Correction {
        start,
        end: before.len(),
        replacement: result,
    })
}

/// Two capitals and then only small letters: `THe`, but not a plural such
/// as `IDs` or a unit such as `MHz`.
fn two_capitals(word: &str) -> bool {
    let letters: Vec<char> = word.chars().collect();
    letters.len() >= 3
        && letters[0].is_uppercase()
        && letters[1].is_uppercase()
        && letters[2..].iter().all(|c| c.is_lowercase())
        && letters[2..] != ['s']
        && !KEPT.contains(&word)
}

/// Whether a word after `before` starts a sentence: at the paragraph's
/// start, or after a full stop, question mark, or exclamation mark and a
/// space.
fn starts_sentence(before: &str) -> bool {
    let trimmed = before.trim_end_matches(['(', '[', '{', '"', '\'', '“', '‘']);
    if trimmed.is_empty() {
        return true;
    }
    if !trimmed.ends_with(char::is_whitespace) {
        return false;
    }
    let sentence = trimmed
        .trim_end()
        .trim_end_matches([')', ']', '"', '\'', '”', '’']);
    sentence.is_empty() || sentence.ends_with(['.', '!', '?'])
}

/// What typing `typed` after `before` makes with curly quotes and dashes:
/// how many bytes before the caret it replaces, and the text in their
/// place. `None` to type it as it is.
pub fn typed_symbol(before: &str, typed: char) -> Option<(usize, char)> {
    let previous = before.chars().next_back();
    let opens = previous.is_none_or(|c| {
        c.is_whitespace() || matches!(c, '(' | '[' | '{' | '—' | '–' | '“' | '‘' | '\u{FFFC}')
    });
    match typed {
        '"' => Some((0, if opens { '“' } else { '”' })),
        '\'' => Some((0, if opens { '‘' } else { '’' })),
        // Two hyphens are a dash; a third types as it is.
        '-' if previous == Some('-') && !before.ends_with("--") => Some((1, '—')),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGLISH: Context = Context { english: true };

    fn fixed(before: &str, rules: Rules, replacements: &Replacements) -> Option<String> {
        correct_word(before, rules, replacements, ENGLISH).map(|correction| {
            format!(
                "{}{}{}",
                &before[..correction.start],
                correction.replacement,
                &before[correction.end..]
            )
        })
    }

    fn all() -> Rules {
        Rules {
            sentence_capital: true,
            quotes: true,
            ..Rules::default()
        }
    }

    #[test]
    fn the_list_keeps_the_typed_case() {
        let none = Replacements::default();
        let rules = Rules::default();
        for (typed, wanted) in [
            ("on teh", "on the"),
            ("Teh", "The"),
            ("TEH", "THE"),
            ("(adn", "(and"),
            ("I dont", "I don't"),
            ("é—teh", "é—the"),
        ] {
            assert_eq!(fixed(typed, rules, &none).as_deref(), Some(wanted));
        }
        for typed in [
            "the", "tEh", "teh2", "a/teh", "me@teh", "www.teh", "teh ", "", "(", "x_teh",
        ] {
            assert_eq!(fixed(typed, rules, &none), None, "{typed}");
        }
        let foreign = Context { english: false };
        assert_eq!(correct_word("teh", rules, &none, foreign), None);
    }

    #[test]
    fn the_users_entries_come_first_and_built_ins_can_be_off() {
        let mut list = Replacements::default();
        list.own.insert("teh".into(), "tea".into());
        list.own.insert("cpy".into(), "©".into());
        list.own.insert("brb".into(), "be right back".into());
        list.off.insert("adn".into());
        let rules = Rules::default();
        assert_eq!(fixed("Teh", rules, &list).as_deref(), Some("Tea"));
        assert_eq!(fixed("Brb", rules, &list).as_deref(), Some("Be right back"));
        assert_eq!(fixed("adn", rules, &list), None);
        let foreign = Context { english: false };
        assert!(correct_word("brb", rules, &list, foreign).is_some());
        assert_eq!(Replacements::from_file(&list.to_file()), list);
        assert_eq!(
            Replacements::from_file("junk\n-notbuiltin\n\tx\na b\tc\n"),
            Replacements::default()
        );
    }

    #[test]
    fn two_capitals_leaves_abbreviations() {
        let none = Replacements::default();
        let rules = Rules::default();
        assert_eq!(fixed("THe", rules, &none).as_deref(), Some("The"));
        assert_eq!(fixed("WOrd", rules, &none).as_deref(), Some("Word"));
        assert_eq!(fixed("ÉCole", rules, &none).as_deref(), Some("École"));
        for kept in ["IDs", "PCs", "MHz", "NASA", "OK", "McKay", "THeRe", "Word"] {
            assert_eq!(fixed(kept, rules, &none), None, "{kept}");
        }
    }

    #[test]
    fn sentence_capitals_and_quotes_run_only_when_on() {
        let none = Replacements::default();
        assert_eq!(fixed("the", Rules::default(), &none), None);
        for (typed, wanted) in [
            ("the", "The"),
            ("Yes. the", "Yes. The"),
            ("Why?) the", "Why?) The"),
            ("Yes. “the", "Yes. “The"),
            ("a dont", "a don’t"),
        ] {
            assert_eq!(fixed(typed, all(), &none).as_deref(), Some(wanted));
        }
        for kept in ["and the", "3.the", "iPhone", "Yes.the"] {
            assert_eq!(fixed(kept, all(), &none), None, "{kept}");
        }
        let off = Rules {
            enabled: false,
            ..all()
        };
        assert_eq!(fixed("teh", off, &none), None);
    }

    #[test]
    fn quotes_open_and_close_and_two_hyphens_are_a_dash() {
        assert_eq!(typed_symbol("", '"'), Some((0, '“')));
        assert_eq!(typed_symbol("say ", '\''), Some((0, '‘')));
        assert_eq!(typed_symbol("(", '"'), Some((0, '“')));
        assert_eq!(typed_symbol("word", '"'), Some((0, '”')));
        assert_eq!(typed_symbol("don", '\''), Some((0, '’')));
        assert_eq!(typed_symbol("a -", '-'), Some((1, '—')));
        assert_eq!(typed_symbol("a --", '-'), None);
        assert_eq!(typed_symbol("a", '-'), None);
    }

    #[test]
    fn built_in_entries_are_sorted_single_words_that_can_be_added() {
        let mut previous = "";
        for (typed, replacement) in BUILT_IN {
            assert!(*typed > previous, "{typed} is out of order");
            assert_eq!(Replacements::entry_problem(typed, replacement), None);
            previous = typed;
        }
    }
}
