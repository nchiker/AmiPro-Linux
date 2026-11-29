//! Tools › Preferences… (Ctrl+,; `UI_SPEC.md` §39, CM6): one dialog with
//! pages, in place of Ami Pro's User Setup and its Options and Paths
//! dialogs. Every value applies as it is set and is kept in the COSMIC
//! configuration (never the user's in tests).
//!
//! UI review 2026-11: each page is in titled sections; General holds what
//! new documents, saving, and editing do; View holds the window's parts
//! (the toolbar's own page went: its switch was the View page's), the
//! Custom Zoom, and the marks on the page in View › Show's order.

use std::path::PathBuf;

use amipro_editing::autocorrect::{BUILT_IN, Replacements, Rules};
use amipro_editing::proofing::spelling::SpellOptions;
use cosmic::iced::Length;
use cosmic::{Element, widget};

use crate::lengths::Unit;
use crate::{Message, SaveFormat};

/// Undo levels Preferences offers; the app has always kept 100.
pub const UNDO_LEVELS: std::ops::RangeInclusive<usize> = 1..=1000;
/// Recent files the File menu lists.
pub const RECENT_FILES: std::ops::RangeInclusive<usize> = 0..=9;
/// View › Custom Zoom's percentages (Ami Pro's 10–400 from the app's
/// smallest zoom, CK9).
pub const CUSTOM_ZOOM: std::ops::RangeInclusive<usize> = 25..=400;
/// Recent files kept, whatever the File menu lists.
pub const RECENT_KEPT: usize = 9;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Page {
    #[default]
    General,
    Folders,
    View,
    Proofing,
    AutoCorrect,
}

impl Page {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::General, "General"),
        (Self::Folders, "Folders"),
        (Self::View, "View"),
        (Self::Proofing, "Proofing"),
        (Self::AutoCorrect, "AutoCorrect"),
    ];
}

/// The View page's settings: the View menu's own toggles, in one place:
/// the window's parts, then View › Show's marks in its order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewSetting {
    Toolbar,
    Ruler,
    VerticalRuler,
    StatusBar,
    TabsReturns,
    ColumnGuides,
    MarginsInColour,
    Pictures,
    TableAddresses,
    FieldShading,
    Notes,
    Bookmarks,
    OutlineStyles,
}

impl ViewSetting {
    pub const ALL: [(Self, &'static str); 13] = [
        (Self::Toolbar, "Toolbar"),
        (Self::Ruler, "Ruler"),
        (Self::VerticalRuler, "Vertical ruler"),
        (Self::StatusBar, "Status bar"),
        (Self::TabsReturns, "Tabs and returns"),
        (Self::ColumnGuides, "Column guides"),
        (Self::MarginsInColour, "Margins in colour"),
        (Self::Pictures, "Pictures"),
        (Self::TableAddresses, "Table row/column headings"),
        (Self::FieldShading, "Field shading"),
        (Self::Notes, "Notes"),
        (Self::Bookmarks, "Bookmarks"),
        (Self::OutlineStyles, "Use outline styles in Outline mode"),
    ];

    /// A part of the window (the rest are marks on the page).
    pub const fn is_window(self) -> bool {
        matches!(
            self,
            Self::Toolbar | Self::Ruler | Self::VerticalRuler | Self::StatusBar
        )
    }

    /// Whether the text editor (no page surface) has this setting.
    pub const fn in_text_editor(self) -> bool {
        matches!(self, Self::Toolbar)
    }
}

/// The zoom every document opens at (Ami Pro's `initview`: Custom at the
/// Custom zoom percentage from the factory, or Standard, Full Page; Page
/// width is the app's own).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum OpenZoom {
    #[default]
    Custom,
    ActualSize,
    PageWidth,
    FullPage,
}

impl OpenZoom {
    pub const ALL: [Self; 4] = [
        Self::Custom,
        Self::ActualSize,
        Self::PageWidth,
        Self::FullPage,
    ];

    /// The value kept in the configuration.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::ActualSize => "actual_size",
            Self::PageWidth => "page_width",
            Self::FullPage => "full_page",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|zoom| zoom.key() == key)
    }

    /// The choice as the View page lists it; Custom names its percentage.
    pub fn label(self, custom: u16) -> String {
        match self {
            Self::Custom => format!("Custom ({custom}%)"),
            Self::ActualSize => "100%".to_owned(),
            Self::PageWidth => "Page width".to_owned(),
            Self::FullPage => "Full page".to_owned(),
        }
    }
}

/// The height of every page's area; a longer page scrolls.
const PAGE_HEIGHT: f32 = 430.0;

/// The minutes between recovery copies that Preferences offers (P6.3), and
/// the default.
pub const RECOVERY_INTERVALS: [u32; 4] = [1, 2, 5, 10];
pub const RECOVERY_DEFAULT: u32 = 2;

/// The dialog while it is open: its page and the number fields as typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreferencesState {
    pub page: Page,
    pub undo_levels: String,
    pub recent_files: String,
    pub custom_zoom: String,
    /// The AutoCorrect page's boxes, and why the entry was not added.
    pub auto_filter: String,
    pub auto_typed: String,
    pub auto_replacement: String,
    pub auto_problem: Option<&'static str>,
}

impl PreferencesState {
    /// Whether an AutoCorrect entry is typed, which Enter adds.
    pub fn adding_entry(&self) -> bool {
        self.page == Page::AutoCorrect
            && !self.auto_typed.is_empty()
            && !self.auto_replacement.is_empty()
    }
}

/// A change on the AutoCorrect page.
#[derive(Clone, Debug, PartialEq)]
pub enum AutoAction {
    Rules(Rules),
    Filter(String),
    Typed(String),
    Replacement(String),
    Add,
    /// One of the user's entries taken out.
    Remove(String),
    /// A built-in entry switched on or off.
    BuiltIn(String, bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PreferencesAction {
    AutoCorrect(AutoAction),
    /// The paper of a plain new document.
    Paper(u8),
    /// The measurement unit.
    Unit(Unit),
    /// A new document's language, by its place in Ami Pro's list.
    #[cfg_attr(not(feature = "page-surface"), allow(dead_code))]
    DefaultLanguage(usize),
    Page(Page),
    /// Typed undo levels; a number in [`UNDO_LEVELS`] applies at once.
    UndoLevels(String),
    /// Typed Custom Zoom; a number in [`CUSTOM_ZOOM`] applies at once.
    CustomZoom(String),
    /// The zoom documents open at.
    OpenZoom(OpenZoom),
    /// Typed recent files; a number in [`RECENT_FILES`] applies at once.
    RecentFiles(String),
    /// The format Save As offers for a document with no file yet.
    SaveFormat(SaveFormat),
    KeepBackup(bool),
    /// Check for updates when the program starts (P6.2).
    CheckUpdates(bool),
    /// Keep recovery copies while editing (P6.3).
    KeepRecovery(bool),
    /// The minutes between recovery copies, one of
    /// [`RECOVERY_INTERVALS`].
    RecoveryMinutes(u32),
    /// The style sheet File › New… selects when none was used yet.
    DefaultSheet(String),
    /// Folders › Add…: the desktop's folder chooser.
    AddFolder,
    FolderChosen(Option<PathBuf>),
    RemoveFolder(usize),
    /// Folders › Documents › Choose…: the desktop's folder chooser.
    ChooseDocuments,
    DocumentsChosen(Option<PathBuf>),
    /// Folders › Documents › Clear: the desktop's own default again.
    ClearDocuments,
    View(ViewSetting, bool),
    /// View › Customize Toolbar…: the toolbar editor, in place of this
    /// dialog.
    CustomizeToolbar,
    Close,
}

/// What the pages show, read from the preferences.
#[cfg_attr(not(feature = "page-surface"), allow(dead_code))]
pub struct Shown<'a> {
    pub paper: u8,
    pub unit: Unit,
    pub note_initials: &'a str,
    pub note_colour: u32,
    pub complete_glossary: bool,
    pub glossary_file: &'a str,
    /// The default language's locale, empty for the program's own.
    pub default_language: &'a str,
    pub spell_as_you_type: bool,
    pub grammar_as_you_type: bool,
    pub spell_options: SpellOptions,
    pub grammar_options: u32,
    pub autocorrect: Rules,
    pub autocorrect_list: &'a Replacements,
    pub save_format: SaveFormat,
    pub keep_backup: bool,
    pub check_updates: bool,
    pub keep_recovery: bool,
    pub recovery_minutes: u32,
    pub default_sheet: &'a str,
    /// The remembered style-sheet folders, which Remove can take.
    pub style_folders: &'a [PathBuf],
    /// The Documents folder the file choosers start in (DF1), when set.
    pub documents_folder: Option<&'a std::path::Path>,
    /// Folders from `AMIPRO_STYLES`, listed but not removable here.
    pub environment_folders: Vec<PathBuf>,
    /// In [`ViewSetting::ALL`]'s order.
    pub view: [bool; 13],
    pub open_zoom: OpenZoom,
    /// The Custom zoom percentage in effect (the field may hold a typed
    /// number out of range).
    pub custom_zoom: u16,
    /// The text editor has only the toolbar of the View page.
    pub page_surface: bool,
}

/// A number typed in a field, when it is one in `range`.
pub fn number_in(text: &str, range: &std::ops::RangeInclusive<usize>) -> Option<usize> {
    text.trim()
        .parse::<usize>()
        .ok()
        .filter(|value| range.contains(value))
}

fn send(action: PreferencesAction) -> Message {
    Message::Preferences(action)
}

fn number_field<'a>(
    label: &'static str,
    text: &'a str,
    range: &std::ops::RangeInclusive<usize>,
    on_input: fn(String) -> PreferencesAction,
) -> Element<'a, Message> {
    let mut column: Vec<Element<'a, Message>> = vec![
        widget::row::with_children(vec![
            widget::text::body(label).width(Length::Fill).into(),
            widget::text_input("", text.to_owned())
                .on_input(move |text| send(on_input(text)))
                .width(80)
                .into(),
        ])
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .into(),
    ];
    if number_in(text, range).is_none() {
        column.push(
            widget::text::caption(format!(
                "Type a number from {} to {}.",
                range.start(),
                range.end()
            ))
            .into(),
        );
    }
    widget::column::with_children(column).spacing(4).into()
}

fn toggle_row<'a>(
    label: &'static str,
    on: bool,
    message: fn(bool) -> Message,
) -> Element<'a, Message> {
    widget::row::with_children(vec![
        widget::text::body(label).width(Length::Fill).into(),
        widget::toggler(on).on_toggle(message).into(),
    ])
    .spacing(8)
    .align_y(cosmic::iced::Alignment::Center)
    .into()
}

/// A titled group of a page's settings.
fn section<'a>(title: &'static str, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = vec![widget::text::heading(title).into()];
    children.extend(rows);
    widget::column::with_children(children).spacing(10).into()
}

/// The minutes between recovery copies: one button for each interval.
fn recovery_interval_row<'a>(shown: &Shown<'_>) -> Element<'a, Message> {
    let mut buttons: Vec<Element<'a, Message>> = vec![
        widget::text::body("Write a copy every")
            .width(Length::Fill)
            .into(),
    ];
    for minutes in RECOVERY_INTERVALS {
        let label = if minutes == 1 {
            "1 min".to_owned()
        } else {
            format!("{minutes} min")
        };
        let button = if minutes == shown.recovery_minutes {
            widget::button::suggested(label)
        } else {
            widget::button::standard(label)
        };
        buttons.push(
            button
                .on_press_maybe(
                    shown
                        .keep_recovery
                        .then(|| send(PreferencesAction::RecoveryMinutes(minutes))),
                )
                .into(),
        );
    }
    widget::row::with_children(buttons)
        .spacing(4)
        .align_y(cosmic::iced::Alignment::Center)
        .into()
}

/// The unit lengths are shown in and typed numbers are read in.
fn unit_row<'a>(shown: &Shown<'_>) -> Element<'a, Message> {
    let mut buttons: Vec<Element<'a, Message>> = vec![
        widget::text::body("Measurement unit")
            .width(Length::Fill)
            .into(),
    ];
    for (unit, label) in [(Unit::Inches, "Inches"), (Unit::Centimetres, "Centimetres")] {
        let button = if unit == shown.unit {
            widget::button::suggested(label)
        } else {
            widget::button::standard(label)
        };
        buttons.push(button.on_press(send(PreferencesAction::Unit(unit))).into());
    }
    widget::row::with_children(buttons)
        .spacing(4)
        .align_y(cosmic::iced::Alignment::Center)
        .into()
}

/// Paper for new documents: used when no default style sheet is found,
/// whose page layout comes first.
fn paper_row<'a>(shown: &Shown<'_>) -> Element<'a, Message> {
    let mut buttons: Vec<Element<'a, Message>> = vec![
        widget::text::body("Paper without a style sheet")
            .width(Length::Fill)
            .into(),
    ];
    for (paper, label) in [(1_u8, "Letter"), (4, "A4")] {
        let button = if paper == shown.paper {
            widget::button::suggested(label)
        } else {
            widget::button::standard(label)
        };
        buttons.push(
            button
                .on_press(send(PreferencesAction::Paper(paper)))
                .into(),
        );
    }
    widget::row::with_children(buttons)
        .spacing(4)
        .align_y(cosmic::iced::Alignment::Center)
        .into()
}

/// The Notes panel's initials and colour, and the Glossary panel's
/// completion switch: the same settings.
#[cfg(feature = "page-surface")]
fn notes_and_glossary<'a>(shown: &Shown<'_>) -> Vec<Element<'a, Message>> {
    use crate::references_panel::{NOTE_COLOURS, ReferenceAction};
    let mut colours: Vec<Element<'a, Message>> =
        vec![widget::text::body("Note colour").width(Length::Fill).into()];
    for colour in NOTE_COLOURS {
        colours.push(crate::colour_control::swatch(
            colour,
            colour == shown.note_colour,
            Message::References(ReferenceAction::NoteColour(colour)),
        ));
    }
    vec![
        widget::row::with_children(vec![
            widget::text::body("Your initials on notes")
                .width(Length::Fill)
                .into(),
            widget::text_input("Initials", shown.note_initials.to_owned())
                .on_input(|text| Message::References(ReferenceAction::Initials(text)))
                .width(80)
                .into(),
        ])
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .into(),
        widget::row::with_children(colours)
            .spacing(2)
            .align_y(cosmic::iced::Alignment::Center)
            .into(),
        toggle_row(
            "Complete glossary names as you type",
            shown.complete_glossary,
            |on| Message::Glossary(crate::glossary_panel::GlossaryAction::Complete(on)),
        ),
    ]
}

/// The default language, and the Proofing panel's own switches.
#[cfg(feature = "page-surface")]
fn proofing_page<'a>(shown: &Shown<'a>) -> Vec<Element<'a, Message>> {
    use crate::proofing_panel::{GrammarOption, ProofingAction, SpellOption};
    use amipro_document::language::{AMI_PRO_LANGUAGES, ami_pro_number};
    let names: Vec<&'static str> = AMI_PRO_LANGUAGES.iter().map(|(_, name, _)| *name).collect();
    // No locale kept is American, the first.
    let selected = if shown.default_language.is_empty() {
        Some(0)
    } else {
        ami_pro_number(shown.default_language).and_then(|number| {
            AMI_PRO_LANGUAGES
                .iter()
                .position(|(own, _, _)| *own == number)
        })
    };
    let mut language: Vec<Element<'a, Message>> = vec![
        widget::row::with_children(vec![
            widget::text::body("Language of new documents")
                .width(Length::Fill)
                .into(),
            widget::dropdown(names, selected, |index| {
                send(PreferencesAction::DefaultLanguage(index))
            })
            .into(),
        ])
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .into(),
    ];
    if selected.is_none() {
        language.push(widget::text::caption(format!("Now: {}", shown.default_language)).into());
    }
    let spell = |label: &'static str, which: SpellOption, on: bool| -> Element<'a, Message> {
        widget::checkbox(on)
            .label(label)
            .on_toggle(move |on| Message::Proofing(ProofingAction::SpellOption(which, on)))
            .into()
    };
    let grammar = |label: &'static str, which: GrammarOption| -> Element<'a, Message> {
        widget::checkbox(shown.grammar_options & which.bit() != 0)
            .label(label)
            .on_toggle(move |on| Message::Proofing(ProofingAction::GrammarOption(which, on)))
            .into()
    };
    let options = shown.spell_options;
    vec![
        section("Language", language),
        section(
            "Spelling",
            vec![
                toggle_row(
                    "Check spelling as you type",
                    shown.spell_as_you_type,
                    |_| Message::Command(crate::command::CommandId::SpellAsYouType),
                ),
                spell(
                    "Check from the beginning of the document",
                    SpellOption::FromBeginning,
                    options.from_beginning,
                ),
                spell(
                    "Include other text streams",
                    SpellOption::OtherStreams,
                    options.other_streams,
                ),
                spell(
                    "Check for repeated words",
                    SpellOption::RepeatedWords,
                    options.repeated_words,
                ),
                spell(
                    "Check words with numbers",
                    SpellOption::WordsWithNumbers,
                    options.words_with_numbers,
                ),
                spell(
                    "Check words with initial capitals",
                    SpellOption::InitialCaps,
                    options.initial_caps,
                ),
                spell(
                    "Include user dictionary alternatives",
                    SpellOption::UserAlternatives,
                    options.user_alternatives,
                ),
            ],
        ),
        section(
            "Grammar",
            vec![
                toggle_row(
                    "Check grammar as you type",
                    shown.grammar_as_you_type,
                    |on| Message::Proofing(ProofingAction::GrammarAsYouType(on)),
                ),
                grammar("Show readability statistics", GrammarOption::Statistics),
                grammar("Show explanations", GrammarOption::Explanations),
                grammar("Check from the beginning", GrammarOption::FromBeginning),
                grammar("Include other text streams", GrammarOption::OtherStreams),
            ],
        ),
    ]
}

#[cfg(not(feature = "page-surface"))]
fn proofing_page<'a>(_shown: &Shown<'a>) -> Vec<Element<'a, Message>> {
    Vec::new()
}

/// Save new documents as: one button for each format Save As writes, on
/// a row of their own under the label (beside it, the label was squeezed
/// under the buttons).
fn save_format_row<'a>(shown: &Shown<'_>) -> Element<'a, Message> {
    let mut buttons: Vec<Element<'a, Message>> = Vec::new();
    for format in SaveFormat::ALL {
        let label = match format {
            SaveFormat::Sam => "Ami Pro (.SAM)",
            SaveFormat::Native => "Native (.amipro)",
            SaveFormat::Markdown => "Markdown (.md)",
        };
        let button = if format == shown.save_format {
            widget::button::suggested(label)
        } else {
            widget::button::standard(label)
        };
        buttons.push(
            button
                .on_press(send(PreferencesAction::SaveFormat(format)))
                .into(),
        );
    }
    widget::column::with_children(vec![
        widget::text::body("Save new documents as").into(),
        widget::row::with_children(buttons)
            .spacing(4)
            .align_y(cosmic::iced::Alignment::Center)
            .into(),
    ])
    .spacing(6)
    .into()
}

fn general<'a>(state: &'a PreferencesState, shown: &Shown<'_>) -> Vec<Element<'a, Message>> {
    let mut saving = vec![
        toggle_row(
            "Keep the original as NAME.SAM.bak when saving over an Ami Pro document",
            shown.keep_backup,
            |on| send(PreferencesAction::KeepBackup(on)),
        ),
        toggle_row(
            "Keep recovery copies while editing",
            shown.keep_recovery,
            |on| send(PreferencesAction::KeepRecovery(on)),
        ),
    ];
    // The interval only matters with recovery copies on.
    if shown.keep_recovery {
        saving.push(recovery_interval_row(shown));
    }
    vec![
        section(
            "New documents",
            vec![
                widget::row::with_children(vec![
                    widget::text::body("Default style sheet")
                        .width(Length::Fill)
                        .into(),
                    widget::text_input("_DEFAULT.STY", shown.default_sheet.to_owned())
                        .on_input(|name| send(PreferencesAction::DefaultSheet(name)))
                        .width(160)
                        .into(),
                ])
                .spacing(8)
                .align_y(cosmic::iced::Alignment::Center)
                .into(),
                widget::text::caption(
                    "New blank documents start from it; File › New… selects it until you use another sheet.",
                )
                .into(),
                paper_row(shown),
                save_format_row(shown),
            ],
        ),
        section("Saving", saving),
        section(
            "Editing",
            vec![
                unit_row(shown),
                number_field(
                    "Undo levels",
                    &state.undo_levels,
                    &UNDO_LEVELS,
                    PreferencesAction::UndoLevels,
                ),
                number_field(
                    "Recent files in the File menu",
                    &state.recent_files,
                    &RECENT_FILES,
                    PreferencesAction::RecentFiles,
                ),
            ],
        ),
        #[cfg(feature = "page-surface")]
        section("Notes and glossary", notes_and_glossary(shown)),
        section(
            "Updates",
            vec![toggle_row(
                "Check for updates when the program starts (once a day at most)",
                shown.check_updates,
                |on| send(PreferencesAction::CheckUpdates(on)),
            )],
        ),
    ]
}

/// The Documents row's text: the folder, or what unset means.
pub fn documents_text(folder: Option<&std::path::Path>) -> String {
    folder.map_or_else(
        || "Not set — the desktop's own default".to_owned(),
        |folder| folder.display().to_string(),
    )
}

/// The characters of a path a Folders row shows; a longer one loses its
/// middle, keeping where it starts and the folder's own name.
const PATH_CHARS: usize = 36;

/// `text` in at most `max` characters: whole when it fits, else its start
/// and its end around an ellipsis, more of the end (the folder's name).
pub fn elide_middle(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max || max < 5 {
        return text.to_owned();
    }
    let keep = max - 1;
    let head = keep * 2 / 5;
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

/// One folder in a Folders list: its icon, the path (middle elided, the
/// whole path in a tooltip), a note under it, and its button on the right.
fn folder_row<'a>(
    path: &str,
    note: Option<&'static str>,
    button: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let shown = elide_middle(path, PATH_CHARS);
    let mut text: Vec<Element<'a, Message>> = vec![
        widget::text::body(shown)
            .wrapping(cosmic::iced::widget::text::Wrapping::None)
            .into(),
    ];
    if let Some(note) = note {
        text.push(widget::text::caption(note).into());
    }
    let text: Element<'a, Message> = widget::column::with_children(text).spacing(2).into();
    let text = widget::tooltip(
        text,
        widget::text::body(path.to_owned()),
        widget::tooltip::Position::Bottom,
    );
    let mut children: Vec<Element<'a, Message>> = vec![
        widget::icon::from_name("folder-symbolic").size(16).into(),
        widget::container(text).width(Length::Fill).into(),
    ];
    if let Some(button) = button {
        children.push(button);
    }
    widget::row::with_children(children)
        .spacing(12)
        .align_y(cosmic::iced::Alignment::Center)
        .into()
}

/// A Folders row's button: one width, so the buttons line up.
fn row_button<'a>(label: &'static str, message: Option<Message>) -> Element<'a, Message> {
    widget::button::standard(label)
        .on_press_maybe(message)
        .width(Length::Fixed(96.0))
        .into()
}

fn folders<'a>(shown: &Shown<'_>) -> Vec<Element<'a, Message>> {
    // Documents: the folder (or what unset means), Choose… and Clear.
    let documents_path = documents_text(shown.documents_folder);
    let documents = widget::list_column()
        .add(folder_row(
            &documents_path,
            None,
            Some(row_button(
                "Choose…",
                Some(send(PreferencesAction::ChooseDocuments)),
            )),
        ))
        .into_element();
    let mut documents_rows = vec![
        widget::text::caption(
            "Where Open, Save As, Insert File, Import, Export, and Insert Image start \
             when the document has no folder of its own.",
        )
        .into(),
        documents,
    ];
    if shown.documents_folder.is_some() {
        documents_rows.push(
            widget::row::with_children(vec![
                widget::space().width(Length::Fill).into(),
                widget::button::text("Use the Desktop's Default")
                    .on_press(send(PreferencesAction::ClearDocuments))
                    .into(),
            ])
            .into(),
        );
    }
    // Style-sheet folders: the environment's first, marked and fixed, then
    // the user's, each with Remove.
    let mut list = widget::list_column();
    let mut any = false;
    for folder in &shown.environment_folders {
        any = true;
        list = list.add(folder_row(
            &folder.display().to_string(),
            Some("From AMIPRO_STYLES: always searched, not removable"),
            None,
        ));
    }
    for (index, folder) in shown.style_folders.iter().enumerate() {
        any = true;
        list = list.add(folder_row(
            &folder.display().to_string(),
            None,
            Some(row_button(
                "Remove",
                Some(send(PreferencesAction::RemoveFolder(index))),
            )),
        ));
    }
    let mut styles_rows: Vec<Element<'a, Message>> = vec![
        widget::text::caption(
            "Searched for a document's style sheet and listed by Use Another Style Sheet.",
        )
        .into(),
    ];
    if any {
        styles_rows.push(list.into_element());
    } else {
        styles_rows.push(widget::text::body("No folders yet.").into());
    }
    styles_rows.push(
        widget::row::with_children(vec![
            widget::space().width(Length::Fill).into(),
            widget::button::standard("Add Folder…")
                .on_press(send(PreferencesAction::AddFolder))
                .into(),
        ])
        .into(),
    );
    vec![
        section("Documents", documents_rows),
        section("Style-sheet folders", styles_rows),
        #[cfg(feature = "page-surface")]
        section("Glossary data file", vec![glossary_row(shown)]),
    ]
}

/// The glossary's data file, as the Glossary panel's Open Data File….
#[cfg(feature = "page-surface")]
fn glossary_row<'a>(shown: &Shown<'_>) -> Element<'a, Message> {
    let path = if shown.glossary_file.trim().is_empty() {
        "None chosen"
    } else {
        shown.glossary_file
    };
    widget::list_column()
        .add(folder_row(
            path,
            None,
            Some(row_button(
                "Choose…",
                Some(Message::Glossary(
                    crate::glossary_panel::GlossaryAction::ChooseFile,
                )),
            )),
        ))
        .into_element()
}

fn view_page<'a>(state: &'a PreferencesState, shown: &Shown<'_>) -> Vec<Element<'a, Message>> {
    let row = |setting: ViewSetting, label: &'static str, on: bool| -> Element<'a, Message> {
        let mut children: Vec<Element<'a, Message>> =
            vec![widget::text::body(label).width(Length::Fill).into()];
        // The toolbar's buttons are edited beside its switch.
        if setting == ViewSetting::Toolbar {
            children.push(
                widget::button::standard("Customize Toolbar…")
                    .on_press(send(PreferencesAction::CustomizeToolbar))
                    .into(),
            );
        }
        children.push(
            widget::toggler(on)
                .on_toggle(move |on| send(PreferencesAction::View(setting, on)))
                .into(),
        );
        widget::row::with_children(children)
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .into()
    };
    let rows: Vec<(ViewSetting, &'static str, bool)> = ViewSetting::ALL
        .iter()
        .zip(shown.view)
        .map(|((setting, label), on)| (*setting, *label, on))
        .filter(|(setting, _, _)| shown.page_surface || setting.in_text_editor())
        .collect();
    let window: Vec<Element<'a, Message>> = rows
        .iter()
        .filter(|(setting, _, _)| setting.is_window())
        .map(|(setting, label, on)| row(*setting, label, *on))
        .collect();
    let mut page = vec![section("Window", window)];
    if shown.page_surface {
        let mut choices: Vec<Element<'a, Message>> = Vec::new();
        for zoom in OpenZoom::ALL {
            let label = zoom.label(shown.custom_zoom);
            let button = if zoom == shown.open_zoom {
                widget::button::suggested(label)
            } else {
                widget::button::standard(label)
            };
            choices.push(
                button
                    .on_press(send(PreferencesAction::OpenZoom(zoom)))
                    .into(),
            );
        }
        page.push(section(
            "Zoom",
            vec![
                // As Save new documents as: the label over its choices.
                widget::column::with_children(vec![
                    widget::text::body("Open documents at").into(),
                    widget::row::with_children(choices)
                        .spacing(4)
                        .align_y(cosmic::iced::Alignment::Center)
                        .into(),
                ])
                .spacing(6)
                .into(),
                number_field(
                    "Custom zoom (%)",
                    &state.custom_zoom,
                    &CUSTOM_ZOOM,
                    PreferencesAction::CustomZoom,
                ),
                widget::text::caption(
                    "New, opened, and imported documents start at this zoom; \
                     View › Custom Zoom uses the percentage. A zoom you choose \
                     for one document stays with it.",
                )
                .into(),
            ],
        ));
        page.push(section(
            "Show on the page",
            rows.iter()
                .filter(|(setting, _, _)| !setting.is_window())
                .map(|(setting, label, on)| row(*setting, label, *on))
                .collect(),
        ));
    }
    page
}

pub fn dialog<'a>(state: &'a PreferencesState, shown: &Shown<'a>) -> Element<'a, Message> {
    let tabs = widget::row::with_children(
        Page::ALL
            .iter()
            .map(|(page, label)| {
                widget::button::text(*label)
                    .class(if *page == state.page {
                        cosmic::theme::Button::Suggested
                    } else {
                        cosmic::theme::Button::Text
                    })
                    .on_press(send(PreferencesAction::Page(*page)))
                    .into()
            })
            .collect::<Vec<_>>(),
    )
    .spacing(4);
    let page = match state.page {
        Page::General => general(state, shown),
        Page::Folders => folders(shown),
        Page::View => view_page(state, shown),
        Page::Proofing => proofing_page(shown),
        Page::AutoCorrect => autocorrect_page(state, shown),
    };
    widget::dialog()
        .title("Preferences")
        .control(
            widget::column::with_children(vec![
                tabs.into(),
                widget::divider::horizontal::default().into(),
                // One height for every page, scrolled when a page is
                // longer: the tabs no longer jump, and the dialog fits the
                // 640-pixel minimum window (UI review 2026-11).
                widget::scrollable(
                    widget::column::with_children(page)
                        .spacing(20)
                        .padding([0, 16, 0, 0])
                        .width(Length::Fill),
                )
                .height(Length::Fixed(PAGE_HEIGHT))
                .into(),
            ])
            .spacing(12)
            .width(Length::Fixed(480.0)),
        )
        .primary_action(widget::button::suggested("Close").on_press(send(PreferencesAction::Close)))
        .into()
}

fn auto(action: AutoAction) -> Message {
    send(PreferencesAction::AutoCorrect(action))
}

/// A rule's switch: its name, an example, and what it sets.
fn rule_row<'a>(
    label: &'static str,
    on: bool,
    usable: bool,
    with: impl Fn(bool) -> Rules + 'a,
) -> Element<'a, Message> {
    let mut toggler = widget::toggler(on);
    if usable {
        toggler = toggler.on_toggle(move |on| auto(AutoAction::Rules(with(on))));
    }
    widget::row::with_children(vec![
        widget::text::body(label).width(Length::Fill).into(),
        toggler.into(),
    ])
    .spacing(8)
    .align_y(cosmic::iced::Alignment::Center)
    .into()
}

/// One replacement in the list: the word, its replacement, and Remove for
/// the user's or a switch for a built-in one.
fn entry_row<'a>(
    typed: &str,
    replacement: &str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    widget::row::with_children(vec![
        widget::text::body(typed.to_owned())
            .width(Length::FillPortion(2))
            .into(),
        widget::text::body(format!("→ {replacement}"))
            .width(Length::FillPortion(3))
            .into(),
        control,
    ])
    .spacing(8)
    .align_y(cosmic::iced::Alignment::Center)
    .into()
}

/// Whether the list's filter lets an entry through.
pub fn filtered(filter: &str, typed: &str, replacement: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || typed.to_lowercase().contains(&filter)
        || replacement.to_lowercase().contains(&filter)
}

fn autocorrect_page<'a>(
    state: &'a PreferencesState,
    shown: &Shown<'a>,
) -> Vec<Element<'a, Message>> {
    let rules = shown.autocorrect;
    let on = rules.enabled;
    let switches = section(
        "As you type",
        vec![
            rule_row("AutoCorrect", on, true, move |enabled| Rules {
                enabled,
                ..rules
            }),
            rule_row(
                "Replace from the list (teh → the)",
                rules.replace,
                on,
                move |replace| Rules { replace, ..rules },
            ),
            rule_row(
                "Fix two capitals (THe → The)",
                rules.two_capitals,
                on,
                move |two_capitals| Rules {
                    two_capitals,
                    ..rules
                },
            ),
            rule_row(
                "Start sentences with a capital",
                rules.sentence_capital,
                on,
                move |sentence_capital| Rules {
                    sentence_capital,
                    ..rules
                },
            ),
            rule_row(
                "Curly quotes and dashes (-- → —)",
                rules.quotes,
                on,
                move |quotes| Rules { quotes, ..rules },
            ),
        ],
    );
    let mut entry = vec![
        widget::row::with_children(vec![
            widget::text_input("Replace", state.auto_typed.clone())
                .on_input(|text| auto(AutoAction::Typed(text)))
                .on_submit(|_| auto(AutoAction::Add))
                .width(Length::FillPortion(2))
                .into(),
            widget::text_input("With", state.auto_replacement.clone())
                .on_input(|text| auto(AutoAction::Replacement(text)))
                .on_submit(|_| auto(AutoAction::Add))
                .width(Length::FillPortion(3))
                .into(),
            widget::button::standard("Add")
                .on_press(auto(AutoAction::Add))
                .into(),
        ])
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .into(),
    ];
    if let Some(problem) = state.auto_problem {
        entry.push(widget::text::caption(problem).into());
    }
    entry.push(
        widget::text_input("Find in the list", state.auto_filter.clone())
            .on_input(|text| auto(AutoAction::Filter(text)))
            .into(),
    );
    let list = shown.autocorrect_list;
    // The user's own first, then the built-in ones for English.
    let mut rows: Vec<Element<'a, Message>> = list
        .own
        .iter()
        .filter(|(typed, replacement)| filtered(&state.auto_filter, typed, replacement))
        .map(|(typed, replacement)| {
            entry_row(
                typed,
                replacement,
                row_button("Remove", Some(auto(AutoAction::Remove(typed.clone())))),
            )
        })
        .collect();
    rows.extend(
        BUILT_IN
            .iter()
            .filter(|(typed, replacement)| filtered(&state.auto_filter, typed, replacement))
            .map(|&(typed, replacement)| {
                entry_row(
                    typed,
                    replacement,
                    widget::toggler(!list.off.contains(typed))
                        .on_toggle(move |on| auto(AutoAction::BuiltIn(typed.to_owned(), on)))
                        .into(),
                )
            }),
    );
    if rows.is_empty() {
        rows.push(widget::text::caption("No entry matches.").into());
    }
    entry.push(
        widget::text::caption(
            "Your entries come first and work in every language; the built-in ones are for English.",
        )
        .into(),
    );
    entry.push(widget::column::with_children(rows).spacing(6).into());
    vec![switches, section("Replacements", entry)]
}

/// Recent files, newest first: `path` goes to the top, once, and the list
/// keeps [`RECENT_KEPT`].
pub fn remember(recent: &mut Vec<PathBuf>, path: &std::path::Path) {
    recent.retain(|known| known != path);
    recent.insert(0, path.to_path_buf());
    recent.truncate(RECENT_KEPT);
}

/// A recent file as the File menu lists it: its number and name.
pub fn recent_label(index: usize, path: &std::path::Path) -> String {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    format!("{} {name}", index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documents_row_says_when_nothing_is_set() {
        assert_eq!(documents_text(None), "Not set — the desktop's own default");
        assert_eq!(documents_text(Some(std::path::Path::new("/d"))), "/d");
    }

    #[test]
    fn long_paths_lose_their_middle_and_keep_the_folders_name() {
        assert_eq!(elide_middle("/home/me/styles", 44), "/home/me/styles");
        let long = "/home/someone/Documents/Lotus/AmiPro/Styles/Letterheads/Company";
        let shown = elide_middle(long, 30);
        assert_eq!(shown.chars().count(), 30);
        assert!(shown.starts_with("/home/some"), "{shown}");
        assert!(shown.ends_with("heads/Company"), "{shown}");
        assert!(shown.contains('…'));
        // Characters, not bytes.
        let accented = "/é".repeat(40);
        assert_eq!(elide_middle(&accented, 21).chars().count(), 21);
    }

    #[test]
    fn numbers_apply_only_inside_their_range() {
        assert_eq!(number_in(" 25 ", &UNDO_LEVELS), Some(25));
        assert_eq!(number_in("0", &UNDO_LEVELS), None);
        assert_eq!(number_in("1001", &UNDO_LEVELS), None);
        assert_eq!(number_in("x", &UNDO_LEVELS), None);
        assert_eq!(number_in("0", &RECENT_FILES), Some(0));
        assert_eq!(number_in("10", &RECENT_FILES), None);
    }

    #[test]
    fn recent_files_go_to_the_top_once_and_the_list_is_kept_short() {
        let mut recent = Vec::new();
        for index in 0..12 {
            remember(&mut recent, &PathBuf::from(format!("/d/{index}.SAM")));
        }
        assert_eq!(recent.len(), RECENT_KEPT);
        assert_eq!(recent[0], PathBuf::from("/d/11.SAM"));
        remember(&mut recent, &PathBuf::from("/d/5.SAM"));
        assert_eq!(recent[0], PathBuf::from("/d/5.SAM"));
        assert_eq!(recent.len(), RECENT_KEPT);
        assert_eq!(
            recent.iter().filter(|path| path.ends_with("5.SAM")).count(),
            1
        );
        assert_eq!(recent_label(0, &recent[0]), "1 5.SAM");
    }
}

/// Tests of the running app that exercise this module.
#[cfg(test)]
mod app_tests {
    use crate::test_support::*;
    use crate::*;

    /// View › Show ▸ Table row/column headings (TD.7, TN9): off at first,
    /// toggled from the menu or the View preferences, kept for the next
    /// start; its check mark follows.
    #[cfg(feature = "page-surface")]
    #[test]
    fn the_table_headings_preference_is_kept_for_the_next_start_td7() {
        use preferences_dialog::{PreferencesAction as A, ViewSetting};
        let directory =
            std::env::temp_dir().join(format!("amipro-headings-settings-{}", std::process::id()));
        let config = || {
            cosmic::cosmic_config::Config::with_custom_path(
                APP_ID,
                SETTINGS_VERSION,
                directory.clone(),
            )
            .unwrap()
        };
        let mut app = test_app(Document::default(), DocumentLocation::Untitled);
        let (settings, preferences, _) = Settings::load(config());
        assert!(!preferences.table_addresses, "off by default");
        app.settings = Some(settings);
        assert_eq!(menu_check(&app, CommandId::TableAddresses), Some(false));
        send_message(&mut app, Message::Command(CommandId::TableAddresses));
        assert!(app.preferences.table_addresses);
        assert_eq!(menu_check(&app, CommandId::TableAddresses), Some(true));
        let (_, preferences, _) = Settings::load(config());
        assert!(preferences.table_addresses, "kept for the next start");
        // The View preferences switch the same setting.
        send_message(&mut app, Message::Command(CommandId::Preferences));
        send_message(
            &mut app,
            Message::Preferences(A::View(ViewSetting::TableAddresses, false)),
        );
        assert!(!app.preferences.table_addresses);
        let (_, preferences, _) = Settings::load(config());
        assert!(!preferences.table_addresses);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// Preferences › View › Open documents at (Ami Pro's `initview`): every
    /// tab opens at the Custom zoom by default (the first window's, a new
    /// document's, an opened one's), a zoom picked for one tab stays with
    /// it, View › Custom Zoom applies the percentage, and the choice and
    /// the percentage outlive the session (user, 2026-11-25: documents
    /// did not open at the Custom zoom set in Preferences).
    #[cfg(feature = "page-surface")]
    #[test]
    fn documents_open_at_the_preferences_zoom_and_keep_their_own() {
        use preferences_dialog::{OpenZoom, PreferencesAction};
        let directory =
            std::env::temp_dir().join(format!("amipro-open-zoom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let config = || {
            cosmic::cosmic_config::Config::with_custom_path(
                APP_ID,
                SETTINGS_VERSION,
                directory.join("config"),
            )
            .unwrap()
        };
        let (settings, preferences, _) = Settings::load(config());
        assert_eq!(
            preferences.open_zoom,
            OpenZoom::Custom,
            "Ami Pro's factory view"
        );
        let mut app = test_app(
            Document::from_plain_text("One.\nTwo."),
            DocumentLocation::Untitled,
        );
        app.settings = Some(settings);
        app.preferences = preferences;
        // The first tab opens at the Custom zoom.
        send_message(&mut app, Message::Repaint);
        assert_eq!(app.zoom, Zoom::Percent(91));
        // Set in Preferences: 120%.
        send_message(&mut app, Message::Command(CommandId::Preferences));
        send_message(
            &mut app,
            Message::Preferences(PreferencesAction::CustomZoom("120".into())),
        );
        send_message(&mut app, Message::Preferences(PreferencesAction::Close));
        // The open tab keeps the zoom it opened at; a new document opens at
        // 120%.
        assert_eq!(app.zoom, Zoom::Percent(91));
        send_message(&mut app, Message::Command(CommandId::NewDocument));
        assert_eq!(app.sessions.len(), 2);
        assert_eq!(app.active_session, 1);
        assert_eq!(app.zoom, Zoom::Percent(120));
        // A zoom picked for this tab stays with it.
        send_message(&mut app, Message::Command(CommandId::Enlarged));
        assert_eq!(app.zoom, Zoom::Percent(200));
        // An opened document opens at the preference too.
        let path = directory.join("opened.amipro");
        Document::from_plain_text("Opened.")
            .save_native(&path)
            .unwrap();
        send_message(&mut app, Message::OpenPaths(vec![path]));
        assert_eq!(app.sessions.len(), 3);
        assert_eq!(app.active_session, 2);
        assert_eq!(app.zoom, Zoom::Percent(120));
        // The other tabs kept theirs.
        assert_eq!(app.sessions[0].zoom, Zoom::Percent(91));
        assert_eq!(app.sessions[1].zoom, Zoom::Percent(200));
        // View › Custom Zoom applies the percentage.
        send_message(&mut app, Message::Command(CommandId::ActualSize));
        send_message(&mut app, Message::Command(CommandId::CustomZoom));
        assert_eq!(app.zoom, Zoom::Percent(120));
        // Page width for new documents.
        send_message(&mut app, Message::Command(CommandId::Preferences));
        send_message(
            &mut app,
            Message::Preferences(PreferencesAction::OpenZoom(OpenZoom::PageWidth)),
        );
        send_message(&mut app, Message::Preferences(PreferencesAction::Close));
        send_message(&mut app, Message::Command(CommandId::NewDocument));
        assert_eq!(app.zoom, Zoom::FitWidth);
        // Kept for the next start.
        let (_, preferences, _) = Settings::load(config());
        assert_eq!(preferences.open_zoom, OpenZoom::PageWidth);
        assert_eq!(preferences.custom_zoom, 120);
        let mut restarted = test_app(
            Document::from_plain_text("Again."),
            DocumentLocation::Untitled,
        );
        restarted.preferences = preferences;
        restarted.preferences.open_zoom = OpenZoom::Custom;
        send_message(&mut restarted, Message::Repaint);
        assert_eq!(restarted.zoom, Zoom::Percent(120));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// The last frame made and the default for new frames outlive the
    /// session, as Ami Pro keeps them in AMIPRO.INI (`frmcrt`, `FrDefs`;
    /// decisions F1, F2).
    #[cfg(feature = "page-surface")]
    #[test]
    fn the_last_frame_and_the_frame_default_are_saved_for_the_next_start() {
        use amipro_editing::frame_creation::{FrameDefaults, FrameGeometry};
        let directory =
            std::env::temp_dir().join(format!("amipro-frame-settings-{}", std::process::id()));
        let config = || {
            cosmic::cosmic_config::Config::with_custom_path(
                APP_ID,
                SETTINGS_VERSION,
                directory.clone(),
            )
            .unwrap()
        };
        let mut app = test_app(
            Document::from_plain_text("One.\nTwo."),
            DocumentLocation::Untitled,
        );
        let (settings, preferences, _) = Settings::load(config());
        assert_eq!(preferences.last_frame, None);
        assert_eq!(preferences.frame_defaults, FrameDefaults::AMI_PRO);
        app.settings = Some(settings);
        send_message(&mut app, Message::Command(CommandId::Frame));
        send_message(
            &mut app,
            Message::CreateFrame(page_dialogs::CreateFrameAction::Create),
        );
        let frame = *app.document.frame_stack().last().unwrap();
        let mut style = app.document.frame(frame).unwrap().style.clone();
        style.opaque = false;
        style.corners = 40;
        assert!(
            app.execute_page_command(&amipro_editing::Command::SetFrameStyle {
                frame,
                style: style.clone(),
            })
        );
        send_message(&mut app, Message::NewFrameDefault(NewFrameDefault::Make));
        let (_, preferences, _) = Settings::load(config());
        assert_eq!(preferences.last_frame, Some(FrameGeometry::FIRST));
        assert_eq!(
            preferences.frame_defaults,
            FrameDefaults::from_style(&style)
        );
        send_message(&mut app, Message::NewFrameDefault(NewFrameDefault::Restore));
        let (_, preferences, _) = Settings::load(config());
        assert_eq!(preferences.frame_defaults, FrameDefaults::AMI_PRO);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// Insert › Bullet…'s last bullet in the settings (decision B4).
    #[cfg(feature = "page-surface")]
    #[test]
    fn the_last_bullet_is_saved_for_the_next_start() {
        let directory =
            std::env::temp_dir().join(format!("amipro-bullet-settings-{}", std::process::id()));
        let config = || {
            cosmic::cosmic_config::Config::with_custom_path(
                APP_ID,
                SETTINGS_VERSION,
                directory.clone(),
            )
            .unwrap()
        };
        let mut app = test_app(
            Document::from_plain_text("One.\nTwo."),
            DocumentLocation::Untitled,
        );
        let (settings, preferences, _) = Settings::load(config());
        assert_eq!(preferences.last_bullet, None);
        app.settings = Some(settings);
        send_message(&mut app, Message::Command(CommandId::InsertBullet));
        send_message(
            &mut app,
            Message::InsertBullet(page_dialogs::BulletAction::Choose(14)),
        );
        send_message(
            &mut app,
            Message::InsertBullet(page_dialogs::BulletAction::Insert),
        );
        let (_, preferences, _) = Settings::load(config());
        assert_eq!(preferences.last_bullet, Some('\u{D}'));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// Tools › Preferences… (CM6): every value set in the dialog is kept for
    /// the next start, in a scratch configuration.
    #[test]
    fn preferences_set_in_the_dialog_are_saved_for_the_next_start() {
        use preferences_dialog::{Page, PreferencesAction as A, ViewSetting};
        let directory =
            std::env::temp_dir().join(format!("amipro-preferences-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let config = || {
            cosmic::cosmic_config::Config::with_custom_path(
                APP_ID,
                SETTINGS_VERSION,
                directory.clone(),
            )
            .unwrap()
        };
        let mut app = test_app(
            Document::from_plain_text("One."),
            DocumentLocation::Untitled,
        );
        let (settings, preferences, _) = Settings::load(config());
        assert_eq!(preferences, Preferences::default());
        app.settings = Some(settings);
        send_message(&mut app, Message::Command(CommandId::Preferences));
        assert!(cosmic::Application::dialog(&app).is_some());
        let folder = directory.join("sheets");
        for action in [
            A::UndoLevels("25".into()),
            A::RecentFiles("2".into()),
            A::KeepBackup(false),
            A::SaveFormat(SaveFormat::Markdown),
            A::Page(Page::Folders),
            A::FolderChosen(Some(folder.clone())),
            A::FolderChosen(Some(folder.clone())),
            A::DocumentsChosen(Some(folder.clone())),
            A::Page(Page::View),
            A::View(ViewSetting::Toolbar, false),
        ] {
            send_message(&mut app, Message::Preferences(action));
        }
        // A number outside its range is kept as typed but not applied.
        send_message(&mut app, Message::Preferences(A::UndoLevels("0".into())));
        assert_eq!(app.preferences_dialog.as_ref().unwrap().undo_levels, "0");
        assert_eq!(app.history.limit(), 25);
        let (_, saved, _) = Settings::load(config());
        assert_eq!(saved.undo_levels, 25);
        assert_eq!(saved.recent_count, 2);
        assert!(!saved.keep_backup);
        assert_eq!(saved.save_format, SaveFormat::Markdown);
        assert_eq!(Preferences::default().save_format, SaveFormat::Sam);
        assert_eq!(
            app.location
                .suggested_file_name(&app.document, app.preferences.save_format),
            "untitled.md"
        );
        assert_eq!(saved.style_folders, vec![folder.clone()]);
        assert_eq!(saved.documents_folder, Some(folder.clone()));
        assert!(!saved.toolbar_visible);
        // A chooser that was cancelled keeps the folder; Clear unsets it.
        send_message(&mut app, Message::Preferences(A::DocumentsChosen(None)));
        assert_eq!(app.preferences.documents_folder, Some(folder.clone()));
        // A folder that no longer exists is kept but unused.
        assert_eq!(app.start_folder(), None);
        send_message(&mut app, Message::Preferences(A::ClearDocuments));
        let (_, saved, _) = Settings::load(config());
        assert_eq!(saved.documents_folder, None);
        send_message(&mut app, Message::Preferences(A::RemoveFolder(0)));
        send_message(&mut app, Message::Preferences(A::Close));
        assert!(app.preferences_dialog.is_none());
        let (_, saved, _) = Settings::load(config());
        assert!(saved.style_folders.is_empty());
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// Recent colours in the settings (`UI_SPEC.md` §23, C4): a colour
    /// chosen in one session is offered in the next.
    #[cfg(feature = "page-surface")]
    #[test]
    fn recent_colours_are_saved_for_the_next_start() {
        use colour_control::{ColourAction, Target};
        let directory =
            std::env::temp_dir().join(format!("amipro-colour-settings-{}", std::process::id()));
        let config = || {
            cosmic::cosmic_config::Config::with_custom_path(
                APP_ID,
                SETTINGS_VERSION,
                directory.clone(),
            )
            .unwrap()
        };
        let mut app = test_app(
            Document::from_plain_text("One.\nTwo."),
            DocumentLocation::Untitled,
        );
        let (settings, preferences, _) = Settings::load(config());
        assert!(preferences.recent_colours.is_empty());
        app.settings = Some(settings);
        send_message(&mut app, Message::Command(CommandId::ModifyCurrentStyle));
        send_message(
            &mut app,
            Message::Colour(ColourAction::Toggle(Target::StyleText, 0)),
        );
        send_message(&mut app, Message::Colour(ColourAction::Choose(0x0099_6633)));
        let (_, preferences, _) = Settings::load(config());
        assert_eq!(preferences.recent_colours, [0x0099_6633]);
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
