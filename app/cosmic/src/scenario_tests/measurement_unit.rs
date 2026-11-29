//! Preferences › General › Measurement unit (`UI_SPEC.md` §53). The main
//! risk is rounding: in centimetres a shown length has two decimals, so a
//! panel that reads back a box the user did not edit moves the document by
//! a few twips. Every panel with lengths is opened and left without an
//! edit (the document must stay exactly as it was), then one box is edited
//! (only that value may change). Values are chosen not to be round in
//! centimetres. Settings are none or a scratch configuration.

use amipro_document::{Document, FrameId, Placement, Rect, Twips};
use amipro_editing::LayoutSettings;
use amipro_editing::frame_creation::FrameGeometry;

use crate::drawing_properties::{Field as DrawField, PropertyAction};
use crate::envelope_panel::EnvelopeAction;
use crate::frame_editing::{FrameAction, FrameSelection};
use crate::frame_inspector::Field as FrameField;
use crate::lengths::{self, Unit};
use crate::page_dialogs::{CreateFrameAction, GeometryField};
use crate::page_layout_properties::{Field as PageField, LayoutAction, Section};
use crate::paragraph_properties::{Field as ParagraphField, ParagraphAction};
use crate::preferences_dialog::PreferencesAction;
use crate::references_panel::ReferenceAction;
use crate::style_properties::{Field as StyleField, StyleAction};
use crate::table_commands::InsertTableAction;
use crate::table_properties::{Field as TableField, TableAction};
use amipro_editing::layout_setup::MarginSide;

use super::*;

/// Preferences › General › Measurement unit, through the dialog.
fn choose_unit(rt: &mut Runtime, unit: Unit) {
    rt.send(Message::Command(CommandId::Preferences));
    rt.send(Message::Preferences(PreferencesAction::Unit(unit)));
    rt.send(Message::Preferences(PreferencesAction::Close));
}

fn set_unit(s: &mut Scenario, unit: Unit) {
    s.no_change(&format!("Measurement unit {unit:?}"), move |rt| {
        choose_unit(rt, unit);
    });
    assert_eq!(s.app().preferences.unit, unit);
    assert_eq!(lengths::unit(), unit);
}

/// A new document with two short paragraphs, in centimetres.
fn centimetres(name: &'static str) -> Scenario {
    let mut s = Scenario::new(
        name,
        Document::from_plain_text("The first paragraph.\nThe second paragraph."),
    );
    s.clean_folder();
    set_unit(&mut s, Unit::Centimetres);
    s
}

/// Every text widget's content.
struct TextProbe(Vec<String>);

impl<T> cosmic::iced::advanced::widget::Operation<T> for TextProbe {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation<T>),
    ) {
        operate(self);
    }

    fn text(
        &mut self,
        _id: Option<&cosmic::iced::widget::Id>,
        _bounds: cosmic::iced::Rectangle,
        text: &str,
    ) {
        self.0.push(text.to_owned());
    }
}

/// The texts of the window as it stands, and of its open dialog.
fn shown_texts(rt: &mut Runtime) -> Vec<String> {
    use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
    let mut probe = TextProbe(Vec::new());
    let mut ui = UserInterface::build(
        cosmic::ApplicationExt::view_main(&rt.app),
        // Tall, so that a scrolled panel lays everything out.
        cosmic::iced::Size::new(1_280.0, 4_000.0),
        Cache::default(),
        &mut rt.renderer,
    );
    ui.operate(&rt.renderer, &mut probe);
    drop(ui);
    if let Some(dialog) = cosmic::Application::dialog(&rt.app) {
        let mut ui = UserInterface::build(dialog, rt.window, Cache::default(), &mut rt.renderer);
        ui.operate(&rt.renderer, &mut probe);
    }
    probe.0
}

/// Whether `text` names inches: "in" as a word after a number or alone,
/// "(in)", or "in." after a number.
fn names_inches(text: &str) -> bool {
    if text.trim() == "in" || text.contains("(in)") || text.trim() == "Add in" {
        return text.trim() != "Add in" || lengths::unit() != Unit::Inches;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(2).any(|pair| {
        let unit = pair[1].trim_end_matches(['.', ',', ';', ':', ')']);
        unit == "in"
            && pair[0]
                .trim_end_matches('.')
                .ends_with(|c: char| c.is_ascii_digit() || "⅛¼½".contains(c))
            // "1 in 1 file" and the like are counts, not lengths.
            && !text.contains("file")
    })
}

fn inch_captions(rt: &mut Runtime, place: &str, marker: &str, found: &mut Vec<String>) {
    // (The test window starts with the rail hidden; a selected frame and
    // Draw mode do not open it by themselves.)
    if !rt.app.rail_open() {
        rt.send(Message::Command(CommandId::StylesPanel));
    }
    let texts = shown_texts(rt);
    assert!(
        texts.iter().any(|text| text.contains(marker)),
        "the probe did not see {marker:?} in {place}: {texts:?}"
    );
    for text in texts {
        if names_inches(&text) {
            let line = format!("{place}: {text:?}");
            if !found.contains(&line) {
                found.push(line);
            }
        }
    }
}

/// The facts differing between two documents, by place.
fn changed_places(before: &Document, after: &Document) -> Vec<String> {
    let (before, after) = (describe(before), describe(after));
    let mut places = Vec::new();
    for (a, b) in [(&before, &after), (&after, &before)] {
        for fact in a {
            if !b.iter().any(|other| {
                other.place == fact.place
                    && other.aspect == fact.aspect
                    && other.value == fact.value
            }) {
                let place = format!("{} / {}", fact.place, fact.aspect);
                if !places.contains(&place) {
                    places.push(place);
                }
            }
        }
    }
    places
}

fn assert_documents_equal(s: &Scenario, what: &str, expected: &Document) {
    let (expected, actual) = (describe(expected), describe(s.document()));
    if expected != actual {
        s.fail(
            what,
            &format!(
                "more or other than the edited value changed (expected -> actual):\n{}",
                fact_diff(&expected, &actual)
            ),
        );
    }
}

fn layout_settings(s: &Scenario) -> LayoutSettings {
    LayoutSettings::of(s.document(), s.document().document_layout().id).unwrap()
}

// ----- Reading, showing, and the preference ---------------------------

#[test]
fn bare_numbers_are_centimetres_suffixes_still_work_and_inches_return_unchanged() {
    lengths::set_unit(Unit::Inches);
    for twips in -3_000..=31_680 {
        assert_eq!(
            lengths::show(twips),
            format!("{:.2}", f64::from(twips) / 1_440.0)
        );
    }
    lengths::set_unit(Unit::Centimetres);
    for (typed, twips) in [
        ("2.54", 1_440),
        ("1in", 1_440),
        ("1\"", 1_440),
        ("10mm", 567),
        ("12pt", 240),
        ("2.54 cm", 1_440),
        ("21", 11_907),
        ("55.88", 31_683),
    ] {
        let expected = (twips <= 31_680).then_some(twips);
        assert_eq!(lengths::parse_length(typed), expected, "{typed}");
    }
    // The largest value the refusal names is one the box takes.
    assert!(
        lengths::parse_length("55.87").is_some(),
        "just under the maximum"
    );
}

#[test]
fn the_range_a_refusal_names_is_accepted_at_its_top() {
    lengths::set_unit(Unit::Centimetres);
    assert_eq!(lengths::range(), "from 0 to 55.87 cm");
    assert!(
        lengths::parse_length("55.87").is_some(),
        "the largest value the refusal names is one the box takes"
    );
}

#[test]
fn the_unit_is_kept_over_a_restart_and_inches_show_the_old_strings_again() {
    let mut s = Scenario::new_document("unit-restart");
    let folder = s.clean_folder();
    let (settings, preferences) = scratch_settings(&folder);
    assert_eq!(preferences.unit, Unit::Inches, "inches by default");
    s.app_mut().settings = Some(settings);

    s.command_act(CommandId::PageLayout);
    let inch_strings = shown_texts(&mut s.rt);
    let state = s.app().page_layout_properties.clone().unwrap();
    assert_eq!(state.text(PageField::Width), "8.50");
    assert_eq!(state.text(PageField::Margin(MarginSide::Left)), "1.00");

    set_unit(&mut s, Unit::Centimetres);
    assert_eq!(scratch_settings(&folder).1.unit, Unit::Centimetres);
    s.command_act(CommandId::PageLayout);
    let state = s.app().page_layout_properties.clone().unwrap();
    assert_eq!(state.text(PageField::Width), "21.59");
    assert_eq!(state.text(PageField::Margin(MarginSide::Left)), "2.54");
    assert!(shown_texts(&mut s.rt).iter().any(|text| text == "cm"));

    let (_, kept) = scratch_settings(&folder);
    let mut restarted = Scenario::new_document("unit-restart");
    restarted.app_mut().preferences = kept;
    restarted.app_mut().preferences.open_zoom = crate::preferences_dialog::OpenZoom::PageWidth;
    lengths::set_unit(Unit::Inches);
    restarted.command_act(CommandId::PageLayout);
    let state = restarted.app().page_layout_properties.clone().unwrap();
    assert_eq!(lengths::unit(), Unit::Centimetres);
    assert_eq!(state.text(PageField::Width), "21.59");

    set_unit(&mut s, Unit::Inches);
    assert_eq!(scratch_settings(&folder).1.unit, Unit::Inches);
    s.command_act(CommandId::PageLayout);
    let state = s.app().page_layout_properties.clone().unwrap();
    assert_eq!(state.text(PageField::Width), "8.50");
    assert_eq!(state.text(PageField::Margin(MarginSide::Left)), "1.00");
    let again = shown_texts(&mut s.rt);
    let lengths_of = |texts: &[String]| -> Vec<String> {
        texts
            .iter()
            .filter(|text| *text == "in" || *text == "cm" || text.ends_with(" in"))
            .cloned()
            .collect()
    };
    assert_eq!(lengths_of(&again), lengths_of(&inch_strings));
}

// ----- Page Layout ----------------------------------------------------

fn page_layout(s: &mut Scenario, action: LayoutAction) {
    s.act(&format!("Page Layout: {action:?}"), move |rt| {
        rt.send(Message::PageLayoutProperties(action));
    });
}

fn open_all_page_sections(s: &mut Scenario) {
    for (section, _) in Section::ALL {
        if !s
            .app()
            .page_layout_properties
            .as_ref()
            .unwrap()
            .open
            .contains(&section)
        {
            page_layout(s, LayoutAction::Section(section));
        }
    }
}

/// Every box of Page Layout Properties.
fn page_fields(s: &Scenario) -> Vec<PageField> {
    use amipro_editing::layout_setup::Band;
    let mut fields = vec![PageField::Width, PageField::Height, PageField::Gutter];
    let sides = [
        MarginSide::Left,
        MarginSide::Right,
        MarginSide::Top,
        MarginSide::Bottom,
    ];
    fields.extend(sides.map(PageField::Margin));
    for band in [Band::Header, Band::Footer] {
        fields.extend(sides.map(|side| PageField::BandMargin(band, side)));
        fields.push(PageField::BandGutter(band));
    }
    let settings = layout_settings(s);
    for index in 0..settings.right.layout.tab_stops().len() {
        fields.push(PageField::Tab(None, index));
    }
    fields.push(PageField::LineInterval);
    fields
}

#[test]
fn page_layout_boxes_left_alone_change_nothing_and_one_edit_changes_one_value() {
    let mut s = Scenario::new(
        "unit-page-layout",
        Document::from_plain_text("The first paragraph.\nThe second paragraph."),
    );
    s.clean_folder();
    // In inches first: A4, 1 in margins, a 0.5 in tab, two columns.
    s.command_act(CommandId::PageLayout);
    let a4 = amipro_editing::layout_setup::PAPERS
        .iter()
        .position(|paper| paper.name == "A4")
        .unwrap();
    page_layout(&mut s, LayoutAction::Paper(a4));
    page_layout(&mut s, LayoutAction::Columns(None, 2));
    page_layout(&mut s, LayoutAction::AddTab(None));
    let last = layout_settings(&s).right.layout.tab_stops().len() - 1;
    page_layout(
        &mut s,
        LayoutAction::Text(PageField::Tab(None, last), "0.5".into()),
    );
    page_layout(&mut s, LayoutAction::Submit(PageField::Tab(None, last)));
    page_layout(&mut s, LayoutAction::Close);

    set_unit(&mut s, Unit::Centimetres);
    let before = s.document().clone();
    let settings = layout_settings(&s);
    assert_eq!(
        (settings.right.width, settings.right.height),
        (11_908, 16_833)
    );
    s.command_act(CommandId::PageLayout);
    open_all_page_sections(&mut s);
    for field in page_fields(&s) {
        if field == PageField::LineInterval {
            continue;
        }
        s.no_change(&format!("Enter or leave {field:?} untyped"), move |rt| {
            rt.send(Message::PageLayoutProperties(LayoutAction::Submit(field)));
        });
        // Typing exactly what is shown is no edit either.
        let shown = s.app().page_layout_properties.as_ref().unwrap().text(field);
        if !shown.is_empty() {
            s.no_change(&format!("retype {field:?} as shown"), move |rt| {
                rt.send(Message::PageLayoutProperties(LayoutAction::Text(
                    field, shown,
                )));
                rt.send(Message::PageLayoutProperties(LayoutAction::Submit(field)));
            });
        }
    }
    page_layout(&mut s, LayoutAction::Close);
    assert_documents_equal(&s, "open and close Page Layout", &before);

    // One box: the left margin. A bare number is centimetres.
    s.command_act(CommandId::PageLayout);
    open_all_page_sections(&mut s);
    let mut expected = layout_settings(&s);
    expected.right.layout.margins.left = 1_701;
    s.edit("left margin 3", |rt| {
        for action in [
            LayoutAction::Text(PageField::Margin(MarginSide::Left), "3".into()),
            LayoutAction::Submit(PageField::Margin(MarginSide::Left)),
        ] {
            rt.send(Message::PageLayoutProperties(action));
        }
    });
    let actual = layout_settings(&s);
    assert_eq!(actual.right, expected.right);
    assert_eq!(actual, expected);

    // The suffixed forms.
    for (typed, twips) in [
        ("1in", 1_440),
        ("10mm", 567),
        ("12pt", 240),
        ("2.54", 1_440),
    ] {
        let mut expected = layout_settings(&s);
        expected.right.layout.margins.top = twips;
        if expected == layout_settings(&s) {
            continue;
        }
        s.edit(&format!("top margin {typed}"), move |rt| {
            for action in [
                LayoutAction::Text(PageField::Margin(MarginSide::Top), typed.into()),
                LayoutAction::Submit(PageField::Margin(MarginSide::Top)),
            ] {
                rt.send(Message::PageLayoutProperties(action));
            }
        });
        let actual = layout_settings(&s);
        assert_eq!(actual.right, expected.right, "{typed}");
        assert_eq!(actual.footer, expected.footer, "{typed}");
    }

    // A refusal speaks of centimetres.
    s.no_change("a margin that is no length", |rt| {
        for action in [
            LayoutAction::Text(PageField::Margin(MarginSide::Right), "abc".into()),
            LayoutAction::Submit(PageField::Margin(MarginSide::Right)),
        ] {
            rt.send(Message::PageLayoutProperties(action));
        }
    });
    let error = s
        .app()
        .page_layout_properties
        .as_ref()
        .unwrap()
        .error
        .clone()
        .unwrap();
    assert!(error.contains("from 0 to 55.87 cm"), "{error}");
    page_layout(&mut s, LayoutAction::Close);
    s.save_sam("UNITPAGE.SAM");
}

// ----- Style and Paragraph Properties ---------------------------------

fn caret_style(s: &Scenario) -> amipro_document::ParagraphStyle {
    let id = s.document().paragraphs()[0].style;
    s.document().styles()[&id].clone()
}

#[test]
fn style_boxes_left_alone_change_nothing_and_one_edit_changes_one_value() {
    let mut s = Scenario::new(
        "unit-style",
        Document::from_plain_text("The first paragraph.\nThe second paragraph."),
    );
    s.clean_folder();
    s.command_act(CommandId::ModifyCurrentStyle);
    for (field, text) in [
        (StyleField::All, "1"),
        (StyleField::First, "0.5"),
        (StyleField::Right, "0.35"),
        (StyleField::Above, "0.07"),
        (StyleField::Below, "0.11"),
    ] {
        s.act(&format!("inches: {field:?} = {text}"), move |rt| {
            rt.send(Message::StyleProperties(StyleAction::Text(
                field,
                text.into(),
            )));
            rt.send(Message::StyleProperties(StyleAction::Submit(field)));
        });
    }
    s.act("close", |rt| {
        rt.send(Message::StyleProperties(StyleAction::Close));
    });

    set_unit(&mut s, Unit::Centimetres);
    let before = s.document().clone();
    s.command_act(CommandId::ModifyCurrentStyle);
    for (section, _) in crate::style_properties::Section::ALL {
        if !s
            .app()
            .style_properties
            .as_ref()
            .unwrap()
            .open
            .contains(&section)
        {
            s.no_change(&format!("open {section:?}"), move |rt| {
                rt.send(Message::StyleProperties(StyleAction::Section(section)));
            });
        }
    }
    let mut fields = vec![
        StyleField::All,
        StyleField::First,
        StyleField::Rest,
        StyleField::Right,
        StyleField::Custom,
        StyleField::Above,
        StyleField::Below,
        StyleField::RuleAbove,
        StyleField::RuleBelow,
        StyleField::Other,
    ];
    fields.extend((0..caret_style(&s).tabs.len()).map(StyleField::Tab));
    for field in fields {
        s.no_change(&format!("Enter or leave {field:?} untyped"), move |rt| {
            rt.send(Message::StyleProperties(StyleAction::Submit(field)));
        });
    }
    s.act("close", |rt| {
        rt.send(Message::StyleProperties(StyleAction::Close));
    });
    assert_documents_equal(&s, "open and close Style Properties", &before);

    s.command_act(CommandId::ModifyCurrentStyle);
    let mut expected = caret_style(&s);
    expected.indents.right = 567;
    s.edit("right indent 1", |rt| {
        rt.send(Message::StyleProperties(StyleAction::Text(
            StyleField::Right,
            "1".into(),
        )));
        rt.send(Message::StyleProperties(StyleAction::Submit(
            StyleField::Right,
        )));
    });
    assert_eq!(caret_style(&s), expected);

    s.no_change("a bad length", |rt| {
        rt.send(Message::StyleProperties(StyleAction::Text(
            StyleField::Above,
            "x".into(),
        )));
        rt.send(Message::StyleProperties(StyleAction::Submit(
            StyleField::Above,
        )));
    });
    let error = s
        .app()
        .style_properties
        .as_ref()
        .unwrap()
        .error
        .clone()
        .unwrap();
    assert!(error.contains("55.87 cm"), "{error}");
    s.save_sam("UNITSTY.SAM");
}

#[test]
fn style_boxes_retyped_as_shown_change_nothing() {
    let mut s = Scenario::new_document("unit-style-retype");
    s.command_act(CommandId::ModifyCurrentStyle);
    s.act("inches: all 1.30", |rt| {
        rt.send(Message::StyleProperties(StyleAction::Text(
            StyleField::All,
            "1.3".into(),
        )));
        rt.send(Message::StyleProperties(StyleAction::Submit(
            StyleField::All,
        )));
    });
    set_unit(&mut s, Unit::Centimetres);
    s.command_act(CommandId::ModifyCurrentStyle);
    let shown = s
        .app()
        .style_properties
        .as_ref()
        .unwrap()
        .text(StyleField::All);
    s.no_change(
        &format!("retype the All indent as shown, {shown}"),
        move |rt| {
            rt.send(Message::StyleProperties(StyleAction::Text(
                StyleField::All,
                shown,
            )));
            rt.send(Message::StyleProperties(StyleAction::Submit(
                StyleField::All,
            )));
        },
    );
}

#[test]
fn paragraph_boxes_left_alone_change_nothing_and_one_edit_changes_one_indent() {
    let mut s = Scenario::new(
        "unit-paragraph",
        Document::from_plain_text("The first paragraph.\nThe second paragraph."),
    );
    s.clean_folder();
    s.command_act(CommandId::ParagraphProperties);
    for (field, text) in [
        (ParagraphField::All, "1"),
        (ParagraphField::Right, "0.35"),
        (ParagraphField::First, "0.5"),
    ] {
        s.act(&format!("inches: {field:?} = {text}"), move |rt| {
            rt.send(Message::ParagraphProperties(ParagraphAction::Text(
                field,
                text.into(),
            )));
            rt.send(Message::ParagraphProperties(ParagraphAction::Submit(field)));
        });
    }
    s.act("Custom spacing", |rt| {
        rt.send(Message::ParagraphProperties(ParagraphAction::LineSpacing(
            3,
        )));
    });
    set_unit(&mut s, Unit::Centimetres);
    let before = s.document().clone();
    s.command_act(CommandId::ParagraphProperties);
    for (section, _) in crate::paragraph_properties::Section::ALL {
        if !s
            .app()
            .paragraph_properties
            .as_ref()
            .unwrap()
            .open
            .contains(&section)
        {
            s.no_change(&format!("open {section:?}"), move |rt| {
                rt.send(Message::ParagraphProperties(ParagraphAction::Section(
                    section,
                )));
            });
        }
    }
    for field in [
        ParagraphField::All,
        ParagraphField::First,
        ParagraphField::Rest,
        ParagraphField::Right,
        ParagraphField::Custom,
    ] {
        s.no_change(&format!("Enter or leave {field:?} untyped"), move |rt| {
            rt.send(Message::ParagraphProperties(ParagraphAction::Submit(field)));
        });
    }
    s.act("close", |rt| {
        rt.send(Message::ParagraphProperties(ParagraphAction::Close));
    });
    assert_documents_equal(&s, "open and close Paragraph Properties", &before);

    s.command_act(CommandId::ParagraphProperties);
    let mut expected = s.document().paragraphs()[0].format.indents.unwrap();
    expected.first = 567;
    s.edit("first line 1", |rt| {
        rt.send(Message::ParagraphProperties(ParagraphAction::Text(
            ParagraphField::First,
            "1".into(),
        )));
        rt.send(Message::ParagraphProperties(ParagraphAction::Submit(
            ParagraphField::First,
        )));
    });
    assert_eq!(s.document().paragraphs()[0].format.indents, Some(expected));
    assert_eq!(
        s.document().paragraphs()[0].format.line_spacing,
        before.paragraphs()[0].format.line_spacing
    );
    s.save_sam("UNITPARA.SAM");
}

// ----- Tables ---------------------------------------------------------

fn table_frame(s: &Scenario) -> (FrameId, amipro_document::Table) {
    let at = s
        .app()
        .table_at()
        .unwrap_or_else(|| s.fail("table", "the caret is in no table"));
    (at.frame, at.table)
}

#[test]
fn table_boxes_left_alone_change_nothing_and_one_edit_changes_one_width() {
    let mut s = centimetres("unit-table");
    s.caret_to_end();
    s.enter();
    s.command_act(CommandId::Table);
    s.edit("insert the offered table", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::Insert));
    });
    let before = s.document().clone();
    s.command_act(CommandId::TableProperties);
    let fields = [
        TableField::DefaultWidth,
        TableField::DefaultColumnGutter,
        TableField::DefaultHeight,
        TableField::DefaultRowGutter,
        TableField::Width,
        TableField::ColumnGutter,
        TableField::Height,
        TableField::RowGutter,
        TableField::InsertCount,
    ];
    for field in fields {
        s.no_change(&format!("Enter or leave {field:?} untyped"), move |rt| {
            rt.send(Message::TableProperties(TableAction::Submit(field)));
        });
    }
    assert_documents_equal(&s, "open Table Properties", &before);

    let (_, mut expected) = table_frame(&s);
    assert_ne!(
        expected.columns[0],
        lengths::parse_length(&lengths::show(expected.columns[0])).unwrap(),
        "the fixture's width must not survive a round trip"
    );
    let column = s.app().table_at().unwrap().caret.1;
    expected.columns[column] = 1_701;
    expected.layout.own_widths.insert(column);
    s.edit("column width 3", |rt| {
        rt.send(Message::TableProperties(TableAction::Text(
            TableField::Width,
            "3".into(),
        )));
        rt.send(Message::TableProperties(TableAction::Submit(
            TableField::Width,
        )));
    });
    let (_, actual) = table_frame(&s);
    assert_eq!(actual.columns, expected.columns);
    assert_eq!(actual.rows, expected.rows);
    assert_eq!(actual.cell_margins, expected.cell_margins);
    assert_eq!(actual.layout, expected.layout);

    s.no_change("a width of nothing", |rt| {
        rt.send(Message::TableProperties(TableAction::Text(
            TableField::Width,
            "0".into(),
        )));
        rt.send(Message::TableProperties(TableAction::Submit(
            TableField::Width,
        )));
    });
    let error = s
        .app()
        .table_properties
        .as_ref()
        .unwrap()
        .error
        .clone()
        .unwrap();
    assert_eq!(error, "A size is at least 0.02 cm.");
    s.save_sam("UNITTAB.SAM");
}

#[test]
fn insert_table_with_layout_keeps_the_row_height_it_offers_untyped() {
    let mut s = centimetres("unit-insert-table");
    s.caret_to_end();
    s.enter();
    s.command_act(CommandId::Table);
    let offered = s.app().insert_table_dialog.clone().unwrap();
    let default_height = crate::table_commands::one_line(s.document());
    s.act("Layout, Automatic off", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::ToggleLayout));
        rt.send(Message::InsertTable(InsertTableAction::Automatic(false)));
    });
    s.no_change("a row height of nothing", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::Height("0".into())));
        rt.send(Message::InsertTable(InsertTableAction::Insert));
    });
    assert_eq!(
        s.app().insert_table_dialog.as_ref().unwrap().error.clone(),
        Some("Type a row height of at least 0.02 cm.".to_owned())
    );
    s.act("Cancel, and start again", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::Cancel));
        rt.send(Message::Command(CommandId::Table));
        rt.send(Message::InsertTable(InsertTableAction::ToggleLayout));
        rt.send(Message::InsertTable(InsertTableAction::Automatic(false)));
    });
    s.edit("Insert, the offered height untouched", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::Insert));
    });
    let (_, table) = table_frame(&s);
    assert_eq!(
        table.layout.row_height, default_height,
        "the box offered {} cm for {default_height} twips and was not edited",
        offered.height
    );
}

// ----- Create Frame and Frame Properties ------------------------------

fn last_frame(s: &Scenario) -> FrameId {
    *s.document().frame_stack().last().expect("a frame")
}

fn fixed_rect(s: &Scenario, frame: FrameId) -> Rect {
    match s.document().frame(frame).unwrap().placement {
        Placement::Fixed { rect, .. } => rect,
        other => s.fail("frame", &format!("not Where placed: {other:?}")),
    }
}

fn insert_frame(s: &mut Scenario, typed: &[(GeometryField, &str)]) -> FrameId {
    let typed: Vec<(GeometryField, String)> = typed
        .iter()
        .map(|(field, text)| (*field, (*text).to_owned()))
        .collect();
    s.edit(&format!("Insert › Frame… {typed:?}"), move |rt| {
        rt.send(Message::Command(CommandId::Frame));
        for (field, text) in typed {
            rt.send(Message::CreateFrame(CreateFrameAction::Input(field, text)));
        }
        rt.send(Message::CreateFrame(CreateFrameAction::Create));
        assert!(rt.app.create_frame_dialog.is_none(), "created");
    });
    last_frame(s)
}

/// 101 × 77 pt at 103 pt down and 97 pt in: none round in centimetres.
const ODD_FRAME: [(GeometryField, &str); 4] = [
    (GeometryField::Width, "101pt"),
    (GeometryField::Height, "77pt"),
    (GeometryField::Top, "103pt"),
    (GeometryField::Left, "97pt"),
];

#[test]
fn create_frame_untyped_makes_the_frame_the_dialog_remembers() {
    let mut s = centimetres("unit-create-frame");
    let first = insert_frame(&mut s, &[]);
    assert_eq!(
        fixed_rect(&s, first),
        FrameGeometry::FIRST.rect(),
        "Create without typing, from Ami Pro's first values"
    );
}

#[test]
fn create_frame_with_one_box_typed_keeps_the_other_three() {
    let mut s = centimetres("unit-create-frame-one");
    let odd = insert_frame(&mut s, &ODD_FRAME);
    assert_eq!(fixed_rect(&s, odd), Rect::new(1_940, 2_060, 3_960, 3_600));
    let next = insert_frame(&mut s, &[(GeometryField::Width, "5")]);
    assert_eq!(
        fixed_rect(&s, next),
        Rect::new(1_940, 2_060, 1_940 + 2_835, 3_600),
        "only the width was typed"
    );
}

#[test]
fn create_frame_refusal_names_centimetres() {
    let mut s = centimetres("unit-create-frame-refusal");
    s.command_act(CommandId::Frame);
    s.no_change("too wide", |rt| {
        rt.send(Message::CreateFrame(CreateFrameAction::Input(
            GeometryField::Width,
            "50".into(),
        )));
        rt.send(Message::CreateFrame(CreateFrameAction::Create));
    });
    let (_, reason) = s
        .app()
        .create_frame_dialog
        .as_ref()
        .unwrap()
        .error
        .clone()
        .unwrap();
    assert!(reason.contains(" cm here"), "{reason}");
}

fn select_frame(s: &mut Scenario, frame: FrameId) {
    s.no_change("select the frame", move |rt| {
        rt.send(Message::Frame(FrameAction::Select {
            frame,
            page: 1,
            extend: false,
        }));
    });
    assert!(s.app().frame_selection.is_some());
}

const FRAME_FIELDS: [FrameField; 20] = [
    FrameField::Page,
    FrameField::X,
    FrameField::Y,
    FrameField::Width,
    FrameField::Height,
    FrameField::ShadowDepth,
    FrameField::Corners,
    FrameField::Columns,
    FrameField::Gutter,
    FrameField::MarginTop,
    FrameField::MarginRight,
    FrameField::MarginBottom,
    FrameField::MarginLeft,
    FrameField::Name,
    FrameField::PicturePercent,
    FrameField::PictureWidth,
    FrameField::PictureHeight,
    FrameField::PictureRotation,
    FrameField::PictureRight,
    FrameField::PictureDown,
];

fn leave_every_inspector_box(s: &mut Scenario) {
    for field in FRAME_FIELDS {
        s.no_change(&format!("Enter or leave {field:?} untyped"), move |rt| {
            rt.send(Message::InspectorSubmit(field));
        });
    }
}

fn inspector_type(s: &mut Scenario, field: FrameField, text: &str) {
    let text = text.to_owned();
    s.edit(&format!("Frame Properties {field:?} = {text}"), move |rt| {
        rt.send(Message::InspectorInput(field, text));
        rt.send(Message::InspectorSubmit(field));
    });
}

#[test]
fn frame_properties_left_alone_change_nothing_and_one_edit_changes_one_value() {
    let mut s = centimetres("unit-frame");
    let frame = insert_frame(&mut s, &ODD_FRAME);
    select_frame(&mut s, frame);
    let before = s.document().clone();
    leave_every_inspector_box(&mut s);
    assert_documents_equal(&s, "Frame Properties untouched", &before);

    let rect = fixed_rect(&s, frame);
    inspector_type(&mut s, FrameField::Width, "5");
    assert_eq!(
        fixed_rect(&s, frame),
        Rect::new(rect.left, rect.top, rect.left + 2_835, rect.bottom)
    );
    assert_eq!(
        s.document().frame(frame).unwrap().style,
        before.frame(frame).unwrap().style
    );
    select_frame(&mut s, frame);
    let mut expected = s.document().frame(frame).unwrap().style.clone();
    expected.interior.margins.left = 170;
    let rect = fixed_rect(&s, frame);
    inspector_type(&mut s, FrameField::MarginLeft, "0.3");
    assert_eq!(s.document().frame(frame).unwrap().style, expected);
    assert_eq!(fixed_rect(&s, frame), rect);
    s.save_sam("UNITFRM.SAM");
}

fn picture_scenario(name: &'static str) -> (Scenario, FrameId) {
    let mut s = Scenario::new(name, Document::from_plain_text("Text by a picture."));
    s.clean_folder();
    set_unit(&mut s, Unit::Centimetres);
    let path = super::pictures::bmp_file(&s, "photo.bmp");
    super::pictures::insert_image(&mut s, &path, false);
    let frame = super::pictures::picture_frames(&s)[0];
    select_frame(&mut s, frame);
    (s, frame)
}

#[test]
fn picture_properties_left_alone_change_nothing_and_one_edit_changes_one_value() {
    let (mut s, frame) = picture_scenario("unit-picture");
    let before = s.document().clone();
    leave_every_inspector_box(&mut s);
    assert_documents_equal(&s, "Picture section untouched", &before);
    inspector_type(&mut s, FrameField::PictureRight, "0.3");
    let places = changed_places(&before, s.document());
    let amipro_document::FrameContent::Picture(picture) =
        &s.document().frame(frame).unwrap().content
    else {
        panic!("a picture");
    };
    assert_eq!((picture.pan.x, picture.pan.y), (170, 0), "{places:?}");
    let amipro_document::FrameContent::Picture(old) = &before.frame(frame).unwrap().content else {
        panic!("a picture");
    };
    assert_eq!(picture.scaling, old.scaling);
    assert_eq!(
        s.document().frame(frame).unwrap().placement,
        before.frame(frame).unwrap().placement
    );
}

#[test]
fn frame_and_picture_refusals_name_centimetres() {
    let mut s = centimetres("unit-frame-refusals");
    let frame = insert_frame(&mut s, &ODD_FRAME);
    select_frame(&mut s, frame);
    let mut inches = Vec::new();
    for (field, text) in [
        (FrameField::Width, "abc"),
        (FrameField::Width, "0.1"),
        (FrameField::ShadowDepth, "5"),
        (FrameField::MarginLeft, "20"),
    ] {
        s.no_change(&format!("refused {field:?} = {text}"), move |rt| {
            rt.send(Message::InspectorInput(field, text.into()));
            rt.send(Message::InspectorSubmit(field));
        });
        let reason = s
            .app()
            .inspector_error
            .clone()
            .unwrap_or_else(|| s.fail("refusal", "no reason shown"))
            .1;
        if !reason.contains(" cm") {
            inches.push(format!("{field:?} = {text}: {reason:?}"));
        }
    }
    let (mut p, _) = picture_scenario("unit-picture-refusal");
    p.no_change("a picture of no width", |rt| {
        rt.send(Message::InspectorInput(
            FrameField::PictureWidth,
            "0".into(),
        ));
        rt.send(Message::InspectorSubmit(FrameField::PictureWidth));
    });
    let reason = p.app().inspector_error.clone().expect("a reason").1;
    if !reason.contains(" cm") {
        inches.push(format!("picture width 0: {reason:?}"));
    }
    assert!(
        inches.is_empty(),
        "refusals not in centimetres:\n{}",
        inches.join("\n")
    );
}

// ----- Drawing, footnotes, envelope -----------------------------------

fn drawing_with_a_shape(s: &mut Scenario) -> FrameId {
    s.command(CommandId::Drawing);
    if s.app().draw.is_none() {
        s.act("open Draw mode again", |rt| {
            rt.send(Message::Command(CommandId::Redo));
        });
    }
    let frame = s.app().draw.as_ref().expect("Draw mode").frame;
    super::pictures::draw_shape(
        s,
        crate::draw_mode::Tool::Rectangle,
        (203.0, 207.0),
        (1_211.0, 813.0),
    );
    frame
}

#[test]
fn drawing_properties_left_alone_change_nothing_and_one_edit_changes_one_side() {
    let mut s = centimetres("unit-drawing");
    let frame = drawing_with_a_shape(&mut s);
    assert!(
        !s.app().draw.as_ref().unwrap().selection.is_empty(),
        "the new shape is selected"
    );
    let before = s.document().clone();
    for field in [
        DrawField::Left,
        DrawField::Top,
        DrawField::Width,
        DrawField::Height,
        DrawField::Step,
    ] {
        s.no_change(&format!("Enter or leave {field:?} untyped"), move |rt| {
            rt.send(Message::DrawProperties(PropertyAction::Submit(field)));
        });
    }
    assert_documents_equal(&s, "Drawing Properties untouched", &before);
    let rect = super::pictures::objects(&s, frame)[0].rect;
    s.edit("From left 1", |rt| {
        rt.send(Message::DrawProperties(PropertyAction::Text(
            DrawField::Left,
            "1".into(),
        )));
        rt.send(Message::DrawProperties(PropertyAction::Submit(
            DrawField::Left,
        )));
    });
    let moved = super::pictures::objects(&s, frame)[0].rect;
    assert_eq!(
        (moved.left, moved.top, moved.width(), moved.height()),
        (567, rect.top, rect.width(), rect.height())
    );
}

#[test]
fn footnote_options_left_alone_change_nothing_and_one_edit_changes_one_value() {
    let mut s = Scenario::new_document("unit-footnotes");
    s.clean_folder();
    s.command_act(CommandId::FootnoteOptions);
    s.act("inches: length and indent", |rt| {
        rt.send(Message::References(ReferenceAction::Length("1.403".into())));
        rt.send(Message::References(ReferenceAction::Indent("0.35".into())));
    });
    set_unit(&mut s, Unit::Centimetres);
    let before = s.document().clone();
    let options = before.footnote_options().clone();
    assert_eq!((options.length, options.indent), (2_020, 504));
    s.command_act(CommandId::FootnoteOptions);
    let panel = s.app().references.as_ref().unwrap();
    assert_eq!(
        (panel.length.as_str(), panel.indent.as_str()),
        ("3.56", "0.89")
    );
    s.no_change("redraw and close", |rt| {
        rt.redraw();
        rt.send(Message::References(ReferenceAction::Close));
    });
    assert_documents_equal(&s, "Footnote Options untouched", &before);
    assert_eq!(s.document().footnote_options(), &options);
    s.command_act(CommandId::FootnoteOptions);
    let mut expected = s.document().footnote_options().clone();
    expected.indent = 567;
    s.act("indent 1", |rt| {
        rt.send(Message::References(ReferenceAction::Indent("1".into())));
    });
    assert_eq!(s.document().footnote_options(), &expected);
}

#[test]
fn the_envelope_panel_left_alone_keeps_its_lengths_and_one_edit_changes_one() {
    let mut s = Scenario::new_document("unit-envelope");
    s.expect_status("no address");
    s.app_mut().preferences.envelope.custom = (13_001, 6_007);
    s.app_mut().preferences.envelope.recipient_offset = (101, 203);
    s.app_mut().preferences.envelope.return_offset = (307, 401);
    set_unit(&mut s, Unit::Centimetres);
    let before = s.app().preferences.envelope.clone();
    s.command_act(CommandId::PrintEnvelope);
    s.act("redraw and close", |rt| {
        rt.redraw();
        rt.send(Message::Envelope(EnvelopeAction::Close));
    });
    assert_eq!(s.app().preferences.envelope, before);
    s.command_act(CommandId::PrintEnvelope);
    s.act("custom width 20", |rt| {
        rt.send(Message::Envelope(EnvelopeAction::CustomWidth("20".into())));
    });
    let mut expected = before;
    expected.custom.0 = 11_340;
    assert_eq!(s.app().preferences.envelope, expected);
}

#[test]
fn the_envelope_takes_a_negative_offset_in_centimetres_as_in_inches() {
    let mut s = Scenario::new_document("unit-envelope-negative");
    s.expect_status("no address");
    s.command_act(CommandId::PrintEnvelope);
    s.act("inches: offset -0.5", |rt| {
        rt.send(Message::Envelope(EnvelopeAction::Offset(0, "-0.5".into())));
    });
    assert_eq!(s.app().preferences.envelope.recipient_offset.0, -720);
    set_unit(&mut s, Unit::Centimetres);
    s.command_act(CommandId::PrintEnvelope);
    assert_eq!(s.app().envelope_panel.as_ref().unwrap().offsets[0], "-1.27");
    s.act("centimetres: offset -1", |rt| {
        rt.send(Message::Envelope(EnvelopeAction::Offset(0, "-1".into())));
    });
    assert_eq!(
        s.app().preferences.envelope.recipient_offset.0,
        -567,
        "a negative offset typed in centimetres is ignored"
    );
}

// ----- Captions -------------------------------------------------------

#[test]
fn nothing_shown_in_centimetres_names_inches() {
    let mut found = Vec::new();

    let mut s = centimetres("unit-captions");
    s.expect_status("no address");
    s.command_act(CommandId::PageLayout);
    open_all_page_sections(&mut s);
    inch_captions(&mut s.rt, "Page Layout", "Page Layout", &mut found);
    s.command_act(CommandId::ModifyCurrentStyle);
    for (section, _) in crate::style_properties::Section::ALL {
        if !s
            .app()
            .style_properties
            .as_ref()
            .unwrap()
            .open
            .contains(&section)
        {
            s.act("open a style section", move |rt| {
                rt.send(Message::StyleProperties(StyleAction::Section(section)));
            });
        }
    }
    inch_captions(&mut s.rt, "Style Properties", "Style", &mut found);
    s.command_act(CommandId::ParagraphProperties);
    for (section, _) in crate::paragraph_properties::Section::ALL {
        if !s
            .app()
            .paragraph_properties
            .as_ref()
            .unwrap()
            .open
            .contains(&section)
        {
            s.act("open a paragraph section", move |rt| {
                rt.send(Message::ParagraphProperties(ParagraphAction::Section(
                    section,
                )));
            });
        }
    }
    inch_captions(&mut s.rt, "Paragraph", "Indention", &mut found);
    s.command_act(CommandId::FootnoteOptions);
    inch_captions(
        &mut s.rt,
        "Footnote Options",
        "Indent from left",
        &mut found,
    );
    s.command_act(CommandId::PrintEnvelope);
    inch_captions(&mut s.rt, "Envelope", "Envelope", &mut found);
    s.act("close the envelope", |rt| {
        rt.send(Message::Envelope(EnvelopeAction::Close));
    });

    s.command_act(CommandId::Frame);
    inch_captions(&mut s.rt, "Create Frame", "Down from top", &mut found);
    s.edit("Create", |rt| {
        rt.send(Message::CreateFrame(CreateFrameAction::Create));
    });
    let frame = last_frame(&s);
    select_frame(&mut s, frame);
    inch_captions(
        &mut s.rt,
        "Frame Properties",
        "Frame Properties",
        &mut found,
    );

    s.act("back to the text", move |rt| {
        rt.app.frame_selection = None;
        rt.redraw();
    });
    s.caret_to_end();
    s.enter();
    s.command_act(CommandId::Table);
    s.act("Layout, Automatic off", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::ToggleLayout));
        rt.send(Message::InsertTable(InsertTableAction::Automatic(false)));
    });
    inch_captions(&mut s.rt, "Insert Table", "Row height", &mut found);
    s.edit("Insert", |rt| {
        rt.send(Message::InsertTable(InsertTableAction::Insert));
    });
    s.command_act(CommandId::TableProperties);
    inch_captions(
        &mut s.rt,
        "Table Properties",
        "Table Properties",
        &mut found,
    );

    let (mut p, _) = picture_scenario("unit-captions-picture");
    inch_captions(&mut p.rt, "Picture Properties", "Moved right", &mut found);

    let mut d = centimetres("unit-captions-drawing");
    drawing_with_a_shape(&mut d);
    inch_captions(
        &mut d.rt,
        "Drawing Properties",
        "Drawing Properties",
        &mut found,
    );

    assert!(
        found.is_empty(),
        "texts naming inches while the unit is centimetres:\n{}",
        found.join("\n")
    );
}

#[test]
fn in_inches_the_probe_sees_the_inch_captions() {
    // The probe above is only worth something if it reads captions.
    let mut s = Scenario::new_document("unit-probe");
    s.command_act(CommandId::PageLayout);
    assert!(shown_texts(&mut s.rt).iter().any(|text| text == "in"));
    s.command_act(CommandId::Frame);
    assert!(shown_texts(&mut s.rt).iter().any(|text| text == "in"));
    assert!(names_inches("Width (in)") && names_inches("Above 0.00 in., below"));
    assert!(!names_inches("1 in 1 file") && !names_inches("Type in the cells"));
}

// ----- Changing the unit with things open ------------------------------

#[test]
fn changing_the_unit_closes_the_rail_panels_of_every_tab() {
    use crate::rail_panels::RailPanel;
    let mut s = Scenario::new_document("unit-tabs");
    s.type_text("First tab.");
    s.command_act(CommandId::PageLayout);
    s.command_act(CommandId::NewDocument);
    s.type_text("Second tab.");
    s.command_act(CommandId::ModifyCurrentStyle);
    s.command_act(CommandId::NewDocument);
    s.command_act(CommandId::ParagraphProperties);
    assert!(s.app().sessions[0].page_layout_properties.is_some());
    assert!(s.app().sessions[1].style_properties.is_some());
    assert!(s.app().sessions[2].paragraph_properties.is_some());
    set_unit(&mut s, Unit::Centimetres);
    assert_eq!(s.app().active_session, 2, "the shown tab stays");
    for (index, session) in s.app().sessions.iter().enumerate() {
        for panel in RailPanel::ALL {
            assert!(
                !session.rail_state_set(panel),
                "tab {index}: {panel:?} stayed open"
            );
        }
    }
    // The same unit again closes nothing.
    s.command_act(CommandId::PageLayout);
    set_unit(&mut s, Unit::Centimetres);
    assert!(s.app().page_layout_properties.is_some());
}

#[test]
fn a_value_typed_in_frame_properties_in_inches_does_not_survive_the_change() {
    let mut s = Scenario::new_document("unit-stale-frame");
    let frame = insert_frame(&mut s, &[]);
    select_frame(&mut s, frame);
    // Typed, not yet applied (no Enter, the box still has the focus).
    s.no_change("type 3 in Width", |rt| {
        rt.send(Message::InspectorInput(FrameField::Width, "3.00".into()));
    });
    set_unit(&mut s, Unit::Centimetres);
    select_frame(&mut s, frame);
    let kept = s.app().inspector_drafts.get(&FrameField::Width).cloned();
    // Leaving the box now would apply what it holds.
    s.no_change("leave the Width box", |rt| {
        rt.send(Message::InspectorSubmit(FrameField::Width));
    });
    assert_eq!(kept, None, "an inch draft stays in the cm box");
}

#[test]
fn a_refusal_shown_in_frame_properties_does_not_survive_the_change() {
    let mut s = Scenario::new_document("unit-stale-refusal");
    let frame = insert_frame(&mut s, &[]);
    select_frame(&mut s, frame);
    s.no_change("a bad width in inches", |rt| {
        rt.send(Message::InspectorInput(FrameField::Width, "99".into()));
        rt.send(Message::InspectorSubmit(FrameField::Width));
    });
    assert!(s.app().inspector_error.is_some());
    set_unit(&mut s, Unit::Centimetres);
    select_frame(&mut s, frame);
    let error = s.app().inspector_error.clone();
    assert!(
        error.is_none(),
        "the inch refusal is still shown: {error:?}"
    );
}

#[test]
fn a_value_typed_in_drawing_properties_in_inches_does_not_survive_the_change() {
    let mut s = Scenario::new_document("unit-stale-drawing");
    s.clean_folder();
    drawing_with_a_shape(&mut s);
    s.no_change("type 0.5 in From left", |rt| {
        rt.send(Message::DrawProperties(PropertyAction::Text(
            DrawField::Left,
            "0.50".into(),
        )));
    });
    set_unit(&mut s, Unit::Centimetres);
    let kept = s.app().draw_properties.texts.get(&DrawField::Left).cloned();
    assert_eq!(kept, None, "an inch draft stays in the cm box");
}

// ----- Rulers ---------------------------------------------------------

#[test]
fn rulers_read_in_centimetres_draw_and_change_only_what_is_dragged() {
    use cosmic::iced::mouse::Button;
    let mut s = centimetres("unit-rulers");
    s.command_act(CommandId::VerticalRuler);
    s.act("zoom 100%", |rt| {
        rt.send(Message::ZoomTo(100));
        rt.redraw();
        rt.redraw();
    });
    assert_eq!(crate::ruler_view::inches(1_440.0), "2.54 cm");

    // The ticks: one per centimetre.
    let (_, view) = s.rt.workspace_view();
    let scale = view.scale;
    let model =
        crate::ruler::Ruler::at(s.document(), s.app().pages.layout(), s.app().page_selection);
    let ruler =
        crate::ruler_view::ruler_view::<Message>(view, 0, 0.0, model, s.app().ruler_tab, |_| {
            Message::Repaint
        });
    let ticks = ruler.ticks(4_000.0);
    assert!(ticks.len() >= 21, "A letter page is over 21 cm: {ticks:?}");
    assert!((ticks[1].0 - ticks[0].0 - 567.0 * scale).abs() < 0.01);

    for zoom in [25, 50, 100, 200] {
        s.act(&format!("draw the rulers at {zoom}%"), move |rt| {
            rt.send(Message::ZoomTo(zoom));
            rt.redraw();
            rt.screenshot(&cosmic::Theme::light());
            rt.screenshot(&cosmic::Theme::dark());
        });
    }
    s.act("zoom 100%", |rt| {
        rt.send(Message::ZoomTo(100));
        rt.redraw();
        rt.redraw();
    });

    // A click on a margin marker without moving changes nothing.
    let before = s.document().clone();
    let from = s.rt.on_vertical_ruler(1_440.0, 11.0);
    s.no_change("click the top margin marker", move |rt| {
        rt.click(Button::Left, from);
    });
    // A drag away and back is no change either.
    let away = cosmic::iced::Point::new(from.x, from.y + 40.0);
    s.no_change("drag the top margin and bring it back", move |rt| {
        use cosmic::iced::mouse::Event as Mouse;
        let at = |position| {
            (
                cosmic::iced::Event::Mouse(Mouse::CursorMoved { position }),
                position,
            )
        };
        rt.events(&[
            at(from),
            (
                cosmic::iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)),
                from,
            ),
            at(away),
            at(from),
            (
                cosmic::iced::Event::Mouse(Mouse::ButtonReleased(Button::Left)),
                from,
            ),
        ]);
    });
    assert_documents_equal(&s, "the vertical marker left where it was", &before);

    let settings = layout_settings(&s);
    let to = s.rt.on_vertical_ruler(2_160.0, 11.0);
    s.edit("drag the top margin down", move |rt| {
        rt.drag(from, to);
    });
    let mut expected = settings;
    expected.right.layout.margins.top = layout_settings(&s).right.layout.margins.top;
    assert_ne!(expected.right.layout.margins.top, 1_440);
    assert_eq!(layout_settings(&s), expected, "only the top margin moved");
    s.no_change("hover the top margin marker", |rt| {
        rt.send(Message::VerticalRuler(
            crate::ruler_vertical::VerticalEvent::Hover(Some((
                crate::ruler_vertical::Edge::Top,
                0,
                2_160.0,
            ))),
        ));
    });
    assert!(
        s.app().status.ends_with(" cm (page 1)"),
        "{}",
        s.app().status
    );

    // The horizontal ruler: each marker released where it stands.
    use crate::ruler::Marker;
    let model =
        crate::ruler::Ruler::at(s.document(), s.app().pages.layout(), s.app().page_selection)
            .unwrap();
    for marker in [Marker::First, Marker::Rest, Marker::All, Marker::Right] {
        let at = model.position(marker);
        s.no_change(&format!("release {marker:?} where it is"), move |rt| {
            rt.send(Message::Ruler(crate::ruler_view::RulerEvent::Release(
                marker, at, false,
            )));
        });
        s.no_change(&format!("hover {marker:?}"), move |rt| {
            rt.send(Message::Ruler(crate::ruler_view::RulerEvent::Hover(Some(
                (marker, at),
            ))));
        });
        assert!(s.app().status.ends_with(" cm"), "{}", s.app().status);
    }
}

// ----- Files ----------------------------------------------------------

#[test]
fn a_file_saved_after_editing_in_centimetres_reopens_without_a_loss_list() {
    let mut s = centimetres("unit-save");
    s.command_act(CommandId::PageLayout);
    s.edit("left margin 3.17", |rt| {
        for action in [
            LayoutAction::Text(PageField::Margin(MarginSide::Left), "3.17".into()),
            LayoutAction::Submit(PageField::Margin(MarginSide::Left)),
        ] {
            rt.send(Message::PageLayoutProperties(action));
        }
    });
    s.command_act(CommandId::ParagraphProperties);
    s.edit("all indent 1.11", |rt| {
        rt.send(Message::ParagraphProperties(ParagraphAction::Text(
            ParagraphField::All,
            "1.11".into(),
        )));
        rt.send(Message::ParagraphProperties(ParagraphAction::Submit(
            ParagraphField::All,
        )));
    });
    let frame = insert_frame(&mut s, &ODD_FRAME);
    select_frame(&mut s, frame);
    inspector_type(&mut s, FrameField::Height, "3.33");
    let path = s.save_sam("UNITSAVE.SAM");
    let fresh = s.reopen(&path);
    assert_eq!(
        fresh.document().document_layout().right.layout.margins.left,
        1_797
    );
    assert_eq!(
        fresh.document().paragraphs()[0].format.indents.unwrap().all,
        629
    );
    let frame = last_frame(&fresh);
    let rect = fixed_rect(&fresh, frame);
    assert_eq!(
        (rect.left, rect.top, rect.width(), rect.height()),
        (1_940, 2_060, 2_020 as Twips, 1_888)
    );
    assert_eq!(
        fresh.app().frame_selection,
        None::<FrameSelection>,
        "a fresh window"
    );
}
