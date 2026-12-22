use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// twipsPerUnit are the twips in one of each universal measure unit
/// (ECMA-376 s:ST_UniversalMeasure): mm, cm, in, pt, pc and pi.
pub(crate) static TWIPS_PER_UNIT: LazyLock<std::collections::BTreeMap<&'static str, f64>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("cm", 566.9291338582677),
    ("in", 1440.0),
    ("mm", 56.69291338582677),
    ("pc", 240.0),
    ("pi", 240.0),
    ("pt", 20.0),
]));

/// TwipsPerHalfPoint is the twips in one half point, the unit of
/// w:ST_HpsMeasure's integer form.
pub const TWIPS_PER_HALF_POINT: i64 = 10;

/// TwipsMeasure parses a w:ST_TwipsMeasure or w:ST_SignedTwipsMeasure
/// value: an integer number of twips, or a universal measure (a decimal
/// number and one of mm, cm, in, pt, pc, pi) rounded to the nearest twip,
/// as Word reads it. A number written with a zero fraction ("108.0", as
/// LibreOffice writes some) is the integer. It reports false for anything
/// else and for a value outside int64.
pub fn twips_measure(s: &str) -> Option<i64> {
    todo!()
}

/// HpsMeasure parses a w:ST_HpsMeasure value (a font size) as the
/// length it stores, in twips: an integer number of half points (ten
/// twips each), or a universal measure read to the twip (TwipsMeasure),
/// whether or not that is a whole number of half points ("11.3pt" is
/// 226, a valid size read shows as stored). A negative value, or one in
/// no form of the type, reports false. Whether a size is one a plan may
/// newly write is HalfPoints's.
pub fn hps_measure(s: &str) -> Option<i64> {
    todo!()
}

/// HalfPoints returns a font size of twips (HpsMeasure) as a whole number
/// of half points, and false when it is not one: such a size is kept as
/// stored, but never newly written (Word stores sizes in half points).
pub fn half_points(twips: i64) -> Option<i64> {
    todo!()
}

/// measure parses s as an integer count of units of base twips (with an
/// optional sign, or a zero fraction) or as a universal measure rounded
/// to the twip, and returns twips; false for anything else or a value
/// outside int64.
pub(crate) fn measure(s: &str, base: i64) -> Option<i64> {
    todo!()
}

/// wholeNumber parses an integer (ParseI64), or one written as a
/// decimal whose fraction is all zeros ("108.0").
pub(crate) fn whole_number(s: &str) -> Option<i64> {
    todo!()
}

/// decimal parses the number of a universal measure or a percentage: an
/// optional minus sign, digits, and optionally a point and digits
/// (the schema's -?[0-9]+(\.[0-9]+)?).
pub(crate) fn decimal(num: &str) -> Option<f64> {
    todo!()
}

/// Width is a table, cell or margin width (CT_TblWidth) as read
/// resolves it: its type (dxa, pct, auto or nil) and, for dxa, the
/// length in twips, for pct the percentage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Width {
    pub type_: String,
    pub twips: i64,
    pub percent: f64,
}

/// TableWidth parses a CT_TblWidth's w and type attributes (w:w and
/// w:type; hasW false when there is no w:w). A dxa width is a twips
/// measure (TwipsMeasure: twips or a universal measure); a pct width is
/// fiftieths of a percent (an integer, Transitional's unqualified form)
/// or a percentage ("50%"); an auto or nil width holds any of these, its
/// length unused. A w that is not a form its type takes (a measure of a
/// pct width, a percentage of a dxa one), a missing w, and a type that
/// is none of these four, report false.
pub fn table_width(w: &str, has_w: bool, typ: &str) -> Option<Width> {
    todo!()
}

/// percentOrFiftieths parses a pct width: an integer count of fiftieths
/// of a percent (or one with a zero fraction) or a percentage, as a
/// percentage.
pub(crate) fn percent_or_fiftieths(w: &str) -> Option<f64> {
    todo!()
}

/// Percent parses an s:ST_Percentage ("50%", "-12.5%") as the number
/// before the percent sign.
pub fn percent(s: &str) -> Option<f64> {
    todo!()
}

/// IsUniversalMeasure reports whether s is in a universal measure's form
/// (a number and a unit), as opposed to an integer count.
pub fn is_universal_measure(s: &str) -> bool {
    todo!()
}

/// FormatTwips is the value to write for a length of v twips in an
/// attribute that holds cur (has false when it holds none): cur itself
/// when it already reads as v (a universal measure of v kept as stored),
/// else v in cur's form when cur is a universal measure, else v in the
/// form of the part's conformance class (strict: a universal measure in
/// points, as Word's Strict files write lengths; else twips).
pub fn format_twips(cur: &str, has: bool, strict: bool, v: i64) -> String {
    todo!()
}

/// FormatHalfPoints is FormatTwips for a font size of v half points
/// (w:ST_HpsMeasure): cur when it already reads as v, else v in points
/// when cur is a universal measure or, with none, the part is Strict,
/// else the count of half points.
pub fn format_half_points(cur: &str, has: bool, strict: bool, v: i64) -> String {
    todo!()
}

/// FormatPercent is the w:w to write for a pct width of percent p, given
/// the w it holds (cur; has false for none): cur when it already reads
/// as p, else p as a percentage ("50%") when cur is one or, with none,
/// the part is Strict, else fiftieths of a percent rounded to the
/// nearest.
pub fn format_percent(cur: &str, has: bool, strict: bool, p: f64) -> String {
    todo!()
}

/// PointsMeasure writes twips as a universal measure in points, as Word
/// writes one: whole points bare ("36pt"), else two decimals ("5.40pt"),
/// exact since a twip is a twentieth of a point.
pub fn points_measure(twips: i64) -> String {
    todo!()
}
