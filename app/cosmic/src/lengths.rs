//! Typed lengths, read the way Ami Pro's number boxes read them
//! (`AMIUICNT.DLL` `1060:004e`; `docs/research/PAGE_LAYOUT_NOTES.md`,
//! "Typed values and units"): Style Properties, Frame Properties, and Page
//! Layout Properties all take lengths this way, as Ami Pro's Modify Style,
//! Modify Frame Layout, and Modify Page Layout share one kind of box.

use std::cell::Cell;

use amipro_document::Twips;

/// The unit lengths are shown in, and a number typed without one is read in
/// (Preferences › General, `UI_SPEC.md` §53). Documents store twips.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Unit {
    #[default]
    Inches,
    Centimetres,
}

impl Unit {
    /// Ami Pro's twips per unit.
    pub const fn per_unit(self) -> i32 {
        match self {
            Self::Inches => 1_440,
            Self::Centimetres => 567,
        }
    }

    /// The word beside a length box.
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Inches => "in",
            Self::Centimetres => "cm",
        }
    }
}

thread_local! {
    /// The unit in use. The window's thread sets it from the preferences
    /// before each update and view; each test's thread has its own.
    static UNIT: Cell<Unit> = const { Cell::new(Unit::Inches) };
}

pub fn set_unit(unit: Unit) {
    UNIT.with(|current| current.set(unit));
}

pub fn unit() -> Unit {
    UNIT.with(Cell::get)
}

/// The word beside a length box, in the unit in use.
pub fn suffix() -> &'static str {
    unit().suffix()
}

/// `twips` in the unit in use, with two decimals and no unit.
pub fn show(twips: Twips) -> String {
    format!("{:.2}", f64::from(twips) / f64::from(unit().per_unit()))
}

/// `inches` or `centimetres`, as the unit in use.
pub fn pick(inches: &'static str, centimetres: &'static str) -> &'static str {
    match unit() {
        Unit::Inches => inches,
        Unit::Centimetres => centimetres,
    }
}

/// Whether `text` is still what a box showed: it then keeps the stored
/// length, which the two decimals shown may not hold exactly.
pub fn unchanged(text: &str, shown: &str) -> bool {
    !shown.is_empty()
        && (text.trim() == shown.trim()
            || matches!(
                (parse_length(text), parse_length(shown)),
                (Some(typed), Some(held)) if typed == held
            ))
}

/// [`parse_length`], a minus sign allowed.
pub fn parse_signed(text: &str) -> Option<Twips> {
    match text.trim().strip_prefix('-') {
        Some(rest) => parse_length(rest).map(|twips| -twips),
        None => parse_length(text),
    }
}

/// The lengths a box takes, for a refusal.
pub fn range() -> &'static str {
    match unit() {
        Unit::Inches => "from 0 to 22 inches",
        Unit::Centimetres => "from 0 to 55.87 cm",
    }
}

/// The least size a row or column takes, for a refusal.
pub fn least_size() -> &'static str {
    match unit() {
        Unit::Inches => "0.01 in",
        Unit::Centimetres => "0.02 cm",
    }
}

/// A typed length in twips as Ami Pro's boxes read one (`AMIUICNT.DLL`
/// `1060:004e`): a number in the unit in use, or ending in `in`, `"`, `cm`, `mm`, or
/// `pt`; at most two decimals are read and the twips are truncated (8.27
/// in is 11,908); from 0 to 22 inches.
pub fn parse_length(text: &str) -> Option<Twips> {
    let text = text.trim().to_lowercase();
    // Ami Pro's units in twips per unit, as integers (`1060:0000`);
    // millimetres are tenths of its centimetre.
    let (number, per_unit, tenths) = [
        ("in", 1_440, false),
        ("\"", 1_440, false),
        ("cm", 567, false),
        ("mm", 567, true),
        ("pt", 20, false),
    ]
    .into_iter()
    .find_map(|(suffix, per_unit, tenths)| {
        text.strip_suffix(suffix)
            .map(|number| (number.trim(), per_unit, tenths))
    })
    .unwrap_or((text.as_str(), i64::from(unit().per_unit()), false));
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    if (whole.is_empty() && fraction.is_empty())
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let hundredths: i64 = format!("{fraction:0<2}")[..2].parse().ok()?;
    let mut twips = whole * per_unit + hundredths * per_unit / 100;
    if tenths {
        twips /= 10;
    }
    (0..=i64::from(amipro_editing::layout_setup::MAX_LENGTH))
        .contains(&twips)
        .then_some(twips as Twips)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_read_as_ami_pros_boxes_read_them() {
        // Two decimals, truncated (`1060:004e`): A4's 8.27 in is 11,908.
        assert_eq!(parse_length("8.27"), Some(11_908));
        assert_eq!(parse_length("11.69 in"), Some(16_833));
        assert_eq!(parse_length("1.505"), Some(2_160));
        assert_eq!(parse_length(".5\""), Some(720));
        assert_eq!(parse_length("2.54cm"), Some(1_440));
        assert_eq!(parse_length("10 mm"), Some(567));
        assert_eq!(parse_length("12pt"), Some(240));
        assert_eq!(parse_length("22"), Some(31_680));
        assert_eq!(parse_length("22.01"), None);
        assert_eq!(parse_length("-1"), None);
        assert_eq!(parse_length("1,5"), None);
        assert_eq!(parse_length(""), None);
    }
}
