//! A blank new document, made one way wherever one is wanted
//! (`docs/Design/UI_SPEC.md` §53): on the default style sheet when the
//! style folders hold it (without its contents), else plain on the chosen
//! paper; in the default language.

use std::path::PathBuf;

use amipro_document::{Document, Language};
use amipro_editing::layout_setup::PAPERS;

use crate::new_document_dialog::{SheetEntry, document_from_sheet};
use crate::{Preferences, new_document};

/// Ami Pro's paper code for A4, and for Letter, the model's own.
pub(crate) const A4: u8 = 4;
pub(crate) const LETTER: u8 = 1;

/// A blank document on the sheet named `name` (in any case): the first
/// folder's copy that reads, as File › New… passes over one that does not.
fn from_default_sheet(folders: &[PathBuf], name: &str) -> Option<Document> {
    folders
        .iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name))
        })
        .filter_map(SheetEntry::read)
        .find_map(|sheet| document_from_sheet(&sheet, false).ok())
}

/// `preferences`' default language put on `document`, when one is set.
pub(crate) fn set_default_language(document: &mut Document, preferences: &Preferences) {
    if !preferences.default_language.is_empty() {
        document.set_language(Language::from_locale(&preferences.default_language));
    }
}

/// A blank new document. A default style sheet's page layout comes before
/// the paper chosen for a plain one.
pub(crate) fn blank_document(folders: &[PathBuf], preferences: &Preferences) -> Document {
    let sheet = from_default_sheet(folders, preferences.default_sheet.trim());
    let mut document = sheet.unwrap_or_else(|| {
        let mut document = new_document();
        if let Some(paper) = PAPERS
            .iter()
            .find(|paper| paper.code == preferences.paper && paper.code != LETTER)
        {
            for layout in document.layouts_mut() {
                let layout = std::sync::Arc::make_mut(layout);
                layout.paper = paper.code;
                layout.right.width = paper.width;
                layout.right.height = paper.height;
            }
        }
        document
    });
    set_default_language(&mut document, preferences);
    document
}
