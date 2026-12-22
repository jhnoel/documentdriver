use crate::*;
use std::sync::LazyLock;

/// twipsPerUnit are the twips in one of each universal measure unit
/// (ECMA-376 s:ST_UniversalMeasure): mm, cm, in, pt, pc and pi.
pub(crate) static TWIPS_PER_UNIT: LazyLock<std::collections::BTreeMap<&'static str, f64>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("cm", 566.9291338582677),
            ("in", 1440.0),
            ("mm", 56.69291338582677),
            ("pc", 240.0),
            ("pi", 240.0),
            ("pt", 20.0),
        ])
    });

/// universal splits a string that ends in a universal measure's unit into
/// what stands before the unit and the twips in one of it.
fn universal(s: &str) -> Option<(&str, f64)> {
    if s.len() < 3 {
        return None;
    }
    let (num, unit) = s.split_at_checked(s.len() - 2)?;
    Some((num, *TWIPS_PER_UNIT.get(unit)?))
}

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
    measure(s, 1)
}

/// HpsMeasure parses a w:ST_HpsMeasure value (a font size) as the
/// length it stores, in twips: an integer number of half points (ten
/// twips each), or a universal measure read to the twip (TwipsMeasure),
/// whether or not that is a whole number of half points ("11.3pt" is
/// 226, a valid size read shows as stored). A negative value, or one in
/// no form of the type, reports false. Whether a size is one a plan may
/// newly write is HalfPoints's.
pub fn hps_measure(s: &str) -> Option<i64> {
    measure(s, TWIPS_PER_HALF_POINT).filter(|t| *t >= 0)
}

/// HalfPoints returns a font size of twips (HpsMeasure) as a whole number
/// of half points, and false when it is not one: such a size is kept as
/// stored, but never newly written (Word stores sizes in half points).
pub fn half_points(twips: i64) -> Option<i64> {
    (twips % TWIPS_PER_HALF_POINT == 0).then_some(twips / TWIPS_PER_HALF_POINT)
}

/// measure parses s as an integer count of units of base twips (with an
/// optional sign, or a zero fraction) or as a universal measure rounded
/// to the twip, and returns twips; false for anything else or a value
/// outside int64.
pub(crate) fn measure(s: &str, base: i64) -> Option<i64> {
    if let Some(v) = whole_number(s) {
        return v.checked_mul(base);
    }
    let (num, per) = universal(s)?;
    let t = (decimal(num)? * per).round();
    if t.abs() >= i64::MAX as f64 {
        return None;
    }
    Some(t as i64)
}

/// wholeNumber parses an integer (ParseI64), or one written as a
/// decimal whose fraction is all zeros ("108.0").
pub(crate) fn whole_number(s: &str) -> Option<i64> {
    if let Some(v) = parse_i64(s) {
        return Some(v);
    }
    let (whole, frac) = s.split_once('.')?;
    if frac.is_empty() || frac.bytes().any(|c| c != b'0') {
        return None;
    }
    parse_i64(whole)
}

/// decimal parses the number of a universal measure or a percentage: an
/// optional minus sign, digits, and optionally a point and digits
/// (the schema's -?[0-9]+(\.[0-9]+)?).
pub(crate) fn decimal(num: &str) -> Option<f64> {
    let digits = num.strip_prefix('-').unwrap_or(num);
    let ok = match digits.split_once('.') {
        Some((whole, frac)) => ascii::digits(whole) && ascii::digits(frac),
        None => ascii::digits(digits),
    };
    if !ok {
        return None;
    }
    gostd::strconv::parse_float(num, 64)
        .ok()
        .filter(|f| !f.is_infinite())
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
    if !has_w {
        return None;
    }
    let mut width = Width {
        type_: typ.to_string(),
        ..Width::default()
    };
    match typ {
        "dxa" => width.twips = twips_measure(w)?,
        "pct" => width.percent = percent_or_fiftieths(w)?,
        "auto" | "nil" => {
            if twips_measure(w).is_none() {
                percent(w)?;
            }
        }
        _ => return None,
    }
    Some(width)
}

/// percentOrFiftieths parses a pct width: an integer count of fiftieths
/// of a percent (or one with a zero fraction) or a percentage, as a
/// percentage.
pub(crate) fn percent_or_fiftieths(w: &str) -> Option<f64> {
    match whole_number(w) {
        Some(v) => Some(v as f64 / 50.0),
        None => percent(w),
    }
}

/// Percent parses an s:ST_Percentage ("50%", "-12.5%") as the number
/// before the percent sign.
pub fn percent(s: &str) -> Option<f64> {
    decimal(s.strip_suffix('%')?)
}

/// IsUniversalMeasure reports whether s is in a universal measure's form
/// (a number and a unit), as opposed to an integer count.
pub fn is_universal_measure(s: &str) -> bool {
    universal(s).is_some()
}

/// FormatTwips is the value to write for a length of v twips in an
/// attribute that holds cur (has false when it holds none): cur itself
/// when it already reads as v (a universal measure of v kept as stored),
/// else v in cur's form when cur is a universal measure, else v in the
/// form of the part's conformance class (strict: a universal measure in
/// points, as Word's Strict files write lengths; else twips).
pub fn format_twips(cur: &str, has: bool, strict: bool, v: i64) -> String {
    if has && twips_measure(cur) == Some(v) {
        return cur.to_string();
    }
    if has && is_universal_measure(cur) || !has && strict {
        return points_measure(v);
    }
    v.to_string()
}

/// FormatHalfPoints is FormatTwips for a font size of v half points
/// (w:ST_HpsMeasure): cur when it already reads as v, else v in points
/// when cur is a universal measure or, with none, the part is Strict,
/// else the count of half points.
pub fn format_half_points(cur: &str, has: bool, strict: bool, v: i64) -> String {
    let twips = v.wrapping_mul(TWIPS_PER_HALF_POINT);
    if has && hps_measure(cur) == Some(twips) {
        return cur.to_string();
    }
    if has && is_universal_measure(cur) || !has && strict {
        return points_measure(twips);
    }
    v.to_string()
}

/// FormatPercent is the w:w to write for a pct width of percent p, given
/// the w it holds (cur; has false for none): cur when it already reads
/// as p, else p as a percentage ("50%") when cur is one or, with none,
/// the part is Strict, else fiftieths of a percent rounded to the
/// nearest.
pub fn format_percent(cur: &str, has: bool, strict: bool, p: f64) -> String {
    if has && percent_or_fiftieths(cur) == Some(p) {
        return cur.to_string();
    }
    if has && percent(cur).is_some() || !has && strict {
        return gostd::strconv::format_float(p, 'f', -1, 64) + "%";
    }
    ((p * 50.0).round() as i64).to_string()
}

/// PointsMeasure writes twips as a universal measure in points, as Word
/// writes one: whole points bare ("36pt"), else two decimals ("5.40pt"),
/// exact since a twip is a twentieth of a point.
pub fn points_measure(twips: i64) -> String {
    let sign = if twips < 0 { "-" } else { "" };
    let (whole, rest) = ((twips / 20).abs(), (twips % 20).abs());
    if rest == 0 {
        return format!("{sign}{whole}pt");
    }
    format!("{sign}{whole}.{:02}pt", rest * 5)
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn twips() {
        for (s, want) in [
            ("1440", 1440),
            ("-720", -720),
            ("+5", 5),
            ("1in", 1440),
            ("-1in", -1440),
            ("28.35pt", 567),
            ("1cm", 567),
            ("10mm", 567),
            ("1pc", 240),
            ("2pi", 480),
            ("1.5pt", 30),
            ("0.3mm", 17),
            ("108.0", 108),
        ] {
            assert_eq!(twips_measure(s), Some(want), "{s}");
        }
        for s in [
            "",
            "pt",
            "1.pt",
            ".5pt",
            "1e3pt",
            "1 pt",
            "1PT",
            "1px",
            "abc",
            "1.5",
            "99999999999999999999in",
            "1é",
            "é€",
        ] {
            assert_eq!(twips_measure(s), None, "{s}");
        }
    }

    #[test]
    fn half_point_sizes() {
        for (s, want) in [
            ("22", 220),
            ("20pt", 400),
            ("10.5pt", 210),
            ("0.25in", 360),
            ("+3", 30),
            ("24.0", 240),
            ("11.3pt", 226),
            ("1mm", 57),
        ] {
            assert_eq!(hps_measure(s), Some(want), "{s}");
        }
        for s in [
            "",
            "-2",
            "-1pt",
            "abc",
            "21.5",
            "1e2",
            "inf",
            "9223372036854775807",
        ] {
            assert_eq!(hps_measure(s), None, "{s}");
        }
        assert_eq!((half_points(210), half_points(226)), (Some(21), None));
    }

    #[test]
    fn widths() {
        for (w, typ, twips, percent) in [
            ("5.40pt", "dxa", 108, 0.0),
            ("108.0", "dxa", 108, 0.0),
            ("2500", "pct", 0, 50.0),
            ("12.5%", "pct", 0, 12.5),
            ("0pt", "nil", 0, 0.0),
            ("50%", "auto", 0, 0.0),
        ] {
            assert_eq!(
                table_width(w, true, typ),
                Some(Width {
                    type_: typ.into(),
                    twips,
                    percent
                }),
                "{w} {typ}"
            );
        }
        for (w, typ) in [
            ("50%", "dxa"),
            ("12pt", "pct"),
            ("abc", "dxa"),
            ("1e3", "dxa"),
            ("100", ""),
            ("100", "px"),
            ("2500.5", "pct"),
        ] {
            assert_eq!(table_width(w, true, typ), None, "{w} {typ}");
        }
        assert_eq!(table_width("", false, "auto"), None);
    }

    #[test]
    fn formats() {
        for (cur, has, strict, v, twips, halfs) in [
            ("0.25in", true, false, 360, "0.25in", "180pt"),
            ("18pt", true, true, 360, "18pt", "180pt"),
            ("18pt", true, false, 120, "6pt", "60pt"),
            ("360", true, true, 120, "120", "120"),
            ("", false, false, 130, "130", "130"),
            ("", false, true, 130, "6.50pt", "65pt"),
            ("1cm", true, false, -283, "-14.15pt", "-141.50pt"),
            ("abc", true, true, 20, "20", "20"),
        ] {
            assert_eq!(format_twips(cur, has, strict, v), twips);
            assert_eq!(format_half_points(cur, has, strict, v), halfs);
        }
        assert_eq!(format_half_points("20pt", true, false, 40), "20pt");
        for (cur, has, strict, p, want) in [
            ("2500", true, true, 50.0, "2500"),
            ("50%", true, false, 50.0, "50%"),
            ("2500", true, false, 25.0, "1250"),
            ("50%", true, false, 25.0, "25%"),
            ("", false, false, 80.0, "4000"),
            ("", false, true, 80.0, "80%"),
            ("12pt", true, false, 33.3, "1665"),
        ] {
            assert_eq!(format_percent(cur, has, strict, p), want);
        }
    }

    #[test]
    fn points_round_trip() {
        for v in [
            0,
            1,
            19,
            20,
            21,
            108,
            259,
            1417,
            -1,
            -20,
            -283,
            1 << 40,
            -(1 << 40),
            2000000,
            -2000000,
        ] {
            assert_eq!(twips_measure(&points_measure(v)), Some(v));
        }
        assert_eq!(
            (points_measure(-1), points_measure(108)),
            ("-0.05pt".into(), "5.40pt".into())
        );
        points_measure(i64::MIN);
    }
}
