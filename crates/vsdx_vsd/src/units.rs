use gostd::strconv;
use std::f64::consts::PI;

/// PointsPerInch converts the stored inches to the points the views show
/// by default (exact: 1 in = 72 pt).
pub const POINTS_PER_INCH: i64 = 72;

/// Number parses a stored V that holds a number ("2.5", "-1E-3",
/// "1.#INF" is refused): ok is false for anything that is not a finite
/// decimal number. Chunk V1.
pub fn number(v: &str) -> Option<f64> {
    if v.is_empty()
        || !v
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        return None;
    }
    // With these characters alone, the grammars of Go and std are the same.
    v.parse().ok().filter(|f: &f64| f.is_finite())
}

/// Scaled parses a stored V as Number does and returns it times by (a
/// fraction in percent, inches in points): none also where the product is
/// not finite, a value no view can show.
pub fn scaled(v: &str, by: f64) -> Option<f64> {
    number(v).map(|f| f * by).filter(|f| f.is_finite())
}

/// Bool parses a stored boolean V ("0", "1", "FALSE", "TRUE" as Visio
/// writes them; format notes section 2): ok is false for anything else.
/// Chunk V1.
pub fn bool(v: &str) -> Option<bool> {
    match v {
        "0" => Some(false),
        "1" => Some(true),
        _ if ascii::equal_fold(v, "TRUE") => Some(true),
        _ if ascii::equal_fold(v, "false") => Some(false),
        _ => None,
    }
}

/// Color parses a stored colour V written as "#RRGGBB" into the
/// upper-case form "#RRGGBB". An index ("0", "24"), "Themed" and anything
/// else give ok false: indexes are resolved by doc.Document.Color, which
/// uses the document's Colors and BuiltinColor. Chunk V1.
pub fn color(v: &str) -> Option<String> {
    let hex = v.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(v.to_ascii_uppercase())
}

/// FormatInches writes an inch value as the shortest decimal that reads
/// back to the same double, with no exponent:
/// strconv.FormatFloat(f, 'f', -1, 64), with "-0" written "0". Visio
/// writes up to 17 significant digits (0.01041666666666667), so no digit
/// cap applies. Used by --units in and by P2 writes. Chunk V1.
pub fn format_inches(f: f64) -> String {
    let s = strconv::format_float(f, 'f', -1, 64);
    if s == "-0" { "0".to_string() } else { s }
}

/// Degrees converts a stored angle (radians, counter-clockwise, y up) to
/// the view's degrees clockwise on a y-down page in [0, 360). Chunk V1.
pub fn degrees(rad: f64) -> f64 {
    geom::norm_deg(-rad * 180.0 / PI)
}

/// TextBackground interprets a stored TextBkgnd value: a number below 1
/// is no background (none), #RRGGBB is that colour (hex), and a number
/// n of 1 or more is the colour of index n-1 (index; Visio stores the
/// index plus one so that 0 is transparent, as libvisio reads it). ok
/// is false for anything else, Themed included.
pub fn text_background(v: &str) -> Option<(bool, String, i64)> {
    if let Some(h) = color(v) {
        return Some((false, h, -1));
    }
    let n = number(v)?;
    if n < 1.0 {
        return Some((true, String::new(), -1));
    }
    if n > 255.0 {
        return None;
    }
    Some((false, String::new(), n as i64 - 1))
}

/// EMUPerInch converts a DrawingML length in English Metric Units (a
/// theme part's line width, ISO/IEC 29500-1 20.1.10.16
/// ST_LineWidth) to inches.
pub const EMU_PER_INCH: i64 = 914400;

#[cfg(test)]
mod tests {
    use super::*;

    /// The stored TextBkgnd forms.
    #[test]
    fn reads_text_background() {
        for (v, want) in [
            ("0", Some((true, "", -1))),
            ("0.5", Some((true, "", -1))),
            ("#ffffff", Some((false, "#FFFFFF", -1))),
            ("2", Some((false, "", 1))),
            ("255", Some((false, "", 254))),
            ("256", None),
            ("Themed", None),
            ("", None),
        ] {
            assert_eq!(
                text_background(v),
                want.map(|(n, h, i)| (n, h.to_string(), i)),
                "{v}"
            );
        }
    }

    /// Stored numbers.
    #[test]
    fn reads_numbers() {
        assert_eq!(number("2.5"), Some(2.5));
        assert_eq!(number("-1E-3"), Some(-0.001));
        for v in ["1.#INF", "", " 1", "NaN", "1e400", "0x10", "e", "1-2"] {
            assert_eq!(number(v), None, "{v}");
        }
    }

    /// Stored booleans and colours.
    #[test]
    fn reads_booleans_and_colours() {
        assert_eq!(
            ["0", "1", "TRUE", "false", "2", ""].map(bool),
            [Some(false), Some(true), Some(true), Some(false), None, None]
        );
        assert_eq!(color("#4472c4").as_deref(), Some("#4472C4"));
        for v in ["3", "Themed", "#FFF", "#GG0000", "#ééé"] {
            assert_eq!(color(v), None, "{v}");
        }
    }

    /// Inches at full precision, without an exponent.
    #[test]
    fn formats_inches() {
        for (f, want) in [
            (8.5, "8.5"),
            (0.01041666666666667, "0.01041666666666667"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e-20, "0.00000000000000000001"),
            (-0.0, "0"),
            (72.0, "72"),
        ] {
            assert_eq!(format_inches(f), want);
        }
    }

    /// Stored radians to view degrees.
    #[test]
    fn converts_angles() {
        for (rad, want) in [
            (0.0, 0.0),
            (PI / 2.0, 270.0),
            (-PI / 2.0, 90.0),
            (PI, 180.0),
            (2.0 * PI, 0.0),
        ] {
            let got = degrees(rad);
            assert!(
                (got - want).abs() < 1e-9 && (0.0..360.0).contains(&got),
                "{rad}: {got}"
            );
        }
    }

    /// number reads what strconv.ParseFloat reads, of the texts made of a
    /// number's characters: every one of up to five, and long ones.
    #[test]
    fn number_matches_parse_float() {
        let check = |s: &str| {
            let want = gostd::strconv::parse_float(s, 64)
                .ok()
                .filter(|f| f.is_finite());
            assert_eq!(
                super::number(s).map(f64::to_bits),
                want.map(f64::to_bits),
                "{s:?}"
            );
        };
        const CHARS: &[u8] = b"059.eE+-";
        let mut texts = vec![String::new()];
        for _ in 0..5 {
            texts = texts
                .iter()
                .flat_map(|t| CHARS.iter().map(move |&c| format!("{t}{}", c as char)))
                .collect();
            texts.iter().for_each(|t| check(t));
        }
        let long = "9".repeat(400);
        for s in [
            "",
            "0.16666666666666666",
            "-1E-3",
            "1.7976931348623157e308",
            "1.7976931348623159e308",
            "1e309",
            "4.9e-324",
            "2.4703282292062327e-324",
            "1e-400",
            "1e99999999999999999999",
            "0e99999999999999999999",
            "9007199254740993",
            &long,
            &format!("0.{long}"),
        ] {
            check(s);
        }
        assert_eq!(
            (
                super::number("1_0"),
                super::number("Inf"),
                super::number("0x1p3"),
                super::number(" 1")
            ),
            (None, None, None, None)
        );
    }
}
