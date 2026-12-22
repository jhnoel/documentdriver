use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeError is a value read can show that a new write may not hold:
/// one its schema type's range does not allow (a font size under 1pt, a
/// bullet size under 25%, a negative left margin), one outside its
/// schema type's values (an alignment, underline, strike or autonumber
/// scheme the type does not list, a level past 9, a colour name the
/// schema does not know, a hex colour of three digits) or one the
/// grammar does not take new (an empty bullet character, a language tag
/// with a space). A file may already store one (a defect of the input,
/// docs/contract.md section 10), and read shows it as stored, so
/// ParseEdit reads it and the build refuses it only where it would
/// write it: where the paragraph or run it lands on does not already
/// hold that value. Parse refuses it at once.
///
/// object.set reports a field's value the same way: a value read shows
/// that the plan's checks refuse is kept where the object already holds
/// it, and refused with a RangeError naming the field where it would
/// write it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RangeError {
    /// Field is the plan field the value is in ("fill", "geom", "text");
    /// "" for html.
    pub field: String,
    /// Para is the paragraph the value is in, from 1; 0 when not known.
    pub para: i64,
    /// Msg names the property and value and gives the range.
    pub msg: String,
}

impl gostd::ErrorValue for RangeError {
    fn message(&self) -> String {
        todo!()
    }
}

/// outOfRange returns a RangeError with the formatted message.
pub(crate) fn out_of_range(msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// inPara returns the RangeError err holds, placed in paragraph i (from
/// 0), or err itself when it holds none.
pub(crate) fn in_para(err: &gostd::Error, i: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isRange reports whether err is or wraps a RangeError.
pub(crate) fn is_range(err: &gostd::Error) -> bool {
    todo!()
}

/// writeCheck checks a value the build writes where the text held
/// another: a RangeError from the value's check (err, with prefix, the
/// property and separator, before it) is refused, as Parse would refuse
/// it; nil for nil.
pub(crate) fn write_check(prefix: &str, err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// lengthPt reads "Npt" (negative when neg) and returns its canonical
/// form and EMU value, checked against attribute attr of ctype. A value
/// in points that the attribute's range (or sign) does not allow comes
/// back with its canonical form and a RangeError.
pub(crate) fn length_pt(v: &str, neg: bool, ctype: &str, attr: &str) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

/// spacing reads a CT_TextSpacing value: "N%" (a:spcPct, 1000ths of a
/// percent, a:ST_TextSpacingPercentOrPercentString) or "Npt" (a:spcPts,
/// 100ths of a point, a:ST_TextSpacingPoint). A value the type's range
/// does not allow comes back with its canonical form and a RangeError.
pub(crate) fn spacing(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// bulletSize reads a data-bu-size other than text: "N%" in 1000ths of a
/// percent as PowerPoint writes them and read shows them (46.985%),
/// between the whole percentages a:ST_TextBulletSizePercent allows (25%
/// to 400%), or "Npt" in 100ths of a point (a:ST_TextFontSize). A size
/// outside those comes back with its canonical form and a RangeError.
pub(crate) fn bullet_size(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// bulletPercent reports whether x 1000ths of a percent is a bullet size
/// a:ST_TextBulletSizePercent bounds: the whole percentages below and
/// above it are both values of the type.
pub(crate) fn bullet_percent(x: i64) -> bool {
    todo!()
}

/// startAt checks an autonumber start (a:ST_TextBulletStartAtNum): any
/// value the type does not allow, a whole number outside its range or
/// another string a file stores there, is a RangeError.
pub(crate) fn start_at(s: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// schemaValue checks v as attribute attr of ctype: a value the schema
/// does not allow is a RangeError, its message prefix and the schema's
/// reason.
pub(crate) fn schema_value(prefix: &str, ctype: &str, attr: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// level checks a paragraph level shown as data-level, lvl+1 (a:pPr@lvl,
/// a:ST_TextIndentLevelType, 0 to 8): a level past 9 is a RangeError.
pub(crate) fn level(l: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkLang checks a language tag (s:ST_Lang); "" is no language. A tag
/// with a space, or one the schema does not allow, is a RangeError.
pub(crate) fn check_lang(v: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// colorCheck checks a colour as written against the schema: a name,
/// component or modifier it does not allow, or an sRGB value that is
/// not six hex digits, is a RangeError.
pub(crate) fn color_check(c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// tabStops reads a data-tabs value: stops in points, each optionally
/// with :l, :ctr, :r or :dec, space separated. It returns the canonical
/// form; a negative position or an alignment the schema does not allow
/// comes back with that form and a RangeError (a:ST_Coordinate32 holds
/// every position a file can store, so one out of its range is never
/// read's and is refused as any other malformed stop).
pub(crate) fn tab_stops(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// fontSize reads a font-size in points and returns it as the run
/// format holds it (points, no unit). A size a:ST_TextFontSize does not
/// allow (a negative one included) comes back with that form and a
/// RangeError.
pub(crate) fn font_size(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// baseline reads a vertical-align, the baseline shift as a percentage
/// of the font size to 1000ths. A shift a:ST_Percentage does not allow
/// comes back with its canonical form and a RangeError.
pub(crate) fn baseline(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// letterSpacing reads a letter-spacing in points to 100ths. A spacing
/// a:ST_TextPoint does not allow (beyond 4000pt either way) comes back
/// with its canonical form and a RangeError.
pub(crate) fn letter_spacing(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// wrap returns err with prefix before its message, keeping it in the
/// chain; nil for nil.
pub(crate) fn wrap(prefix: &str, err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
