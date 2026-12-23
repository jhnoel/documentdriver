use crate::*;
use gostd::fmt::q;
use gostd::{errorf, errors, strconv, strings};
use pptx_ops_edit::check_attr;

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
        if self.para > 0 {
            return format!("paragraph {}: {}", self.para, self.msg);
        }
        self.msg.clone()
    }
}

/// outOfRange returns a RangeError with the formatted message.
pub(crate) fn out_of_range(msg: impl Into<String>) -> gostd::Error {
    gostd::Error::of(RangeError {
        msg: msg.into(),
        ..Default::default()
    })
}

/// inPara returns the RangeError err holds, placed in paragraph i (from
/// 0), or err itself when it holds none.
pub(crate) fn in_para(err: &gostd::Error, i: i64) -> gostd::Error {
    match err.with_as(|re: &RangeError| RangeError {
        para: i + 1,
        ..re.clone()
    }) {
        Some(re) => gostd::Error::of(re),
        None => err.clone(),
    }
}

/// isRange reports whether err is or wraps a RangeError.
pub(crate) fn is_range(err: &gostd::Error) -> bool {
    err.find::<RangeError>().is_some()
}

/// writeCheck checks a value the build writes where the text held
/// another: a RangeError from the value's check (err, with prefix, the
/// property and separator, before it) is refused, as Parse would refuse
/// it; nil for nil.
pub(crate) fn write_check(
    prefix: &str,
    err: Option<&gostd::Error>,
) -> std::result::Result<(), gostd::Error> {
    match err {
        None => Ok(()),
        Some(err) => Err(out_of_range(format!(
            "{prefix}{err}: a value outside what its type allows is kept only where the text already holds it"
        ))),
    }
}

/// lengthPt reads "Npt" (negative when neg) and returns its canonical
/// form and EMU value, checked against attribute attr of ctype. A value
/// in points that the attribute's range (or sign) does not allow comes
/// back with its canonical form and a RangeError.
pub(crate) fn length_pt(
    v: &str,
    neg: bool,
    ctype: &str,
    attr: &str,
) -> (String, i64, Option<gostd::Error>) {
    let Some(m) = re_len(v) else {
        return (
            String::new(),
            0,
            Some(errorf!("{v}: want points, such as 18pt")),
        );
    };
    let (x, _) = strconv::parse_float_value(m, 64);
    if x.abs() > 1e9 {
        return (String::new(), 0, Some(errorf!("{v}: out of range")));
    }
    let emu = pptx_derive::round_emu(x * pptx_derive::EMU_PER_POINT as f64).0;
    let canon = pptx_derive::format_num(emu as f64 / pptx_derive::EMU_PER_POINT as f64) + "pt";
    if !neg && v.starts_with('-') {
        return (
            canon,
            emu,
            Some(out_of_range(format!("{v}: want 0pt or more, such as 18pt"))),
        );
    }
    if check_attr(ctype, attr, &strconv::itoa(emu)).is_err() {
        let want = range(ctype, attr, pptx_derive::EMU_PER_POINT as f64, "pt");
        return (canon, emu, Some(out_of_range(format!("{v}: {want}"))));
    }
    (canon, emu, None)
}

/// range says which values attribute attr of ctype holds, in a unit of which
/// it stores per each: "want 0pt to 1584pt".
fn range(ctype: &str, attr: &str, per: f64, unit: &str) -> String {
    let bounds = pptx_ops_edit::attr_type(ctype, attr).and_then(|t| ooxml_schema::type_bounds(&t));
    let Some(bounds) = bounds else {
        return "out of range".into();
    };
    let [min, max] = bounds.map(|n| pptx_derive::format_num(n as f64 / per) + unit);
    format!("want {min} to {max}")
}

/// spacing reads a CT_TextSpacing value: "N%" (a:spcPct, 1000ths of a
/// percent, a:ST_TextSpacingPercentOrPercentString) or "Npt" (a:spcPts,
/// 100ths of a point, a:ST_TextSpacingPoint). A value the type's range
/// does not allow comes back with its canonical form and a RangeError.
pub(crate) fn spacing(v: &str) -> (String, Option<gostd::Error>) {
    if let Some(m) = re_pct(v) {
        let Some(x) = undecimal(m, 3) else {
            return (String::new(), Some(errorf!("{v}: at most three decimals")));
        };
        let canon = decimal(x, 3) + "%";
        const PCT: &str = "a:CT_TextSpacingPercent";
        let bad = check_attr(PCT, "val", &strconv::itoa(x)).is_err();
        let err = || out_of_range(format!("{v}: {}", range(PCT, "val", 1000.0, "%")));
        return (canon, bad.then(err));
    }
    if let Some(m) = re_len(v) {
        let Some(x) = undecimal(m, 2) else {
            return (String::new(), Some(errorf!("{v}: at most two decimals")));
        };
        let canon = decimal(x, 2) + "pt";
        const PT: &str = "a:CT_TextSpacingPoint";
        let bad = check_attr(PT, "val", &strconv::itoa(x)).is_err();
        let err = || out_of_range(format!("{v}: {}", range(PT, "val", 100.0, "pt")));
        return (canon, bad.then(err));
    }
    (
        String::new(),
        Some(errorf!(
            "{v}: want a percentage of a line (150%) or points (12pt)"
        )),
    )
}

/// bulletSize reads a data-bu-size other than text: "N%" in 1000ths of a
/// percent as PowerPoint writes them and read shows them (46.985%),
/// between the whole percentages a:ST_TextBulletSizePercent allows (25%
/// to 400%), or "Npt" in 100ths of a point (a:ST_TextFontSize). A size
/// outside those comes back with its canonical form and a RangeError.
pub(crate) fn bullet_size(v: &str) -> (String, Option<gostd::Error>) {
    if re_pct(v).is_some() {
        const WANT: &str = "want 25% to 400% (to 1000ths of a percent), points (12pt) or text";
        let Some(x) = undecimal(v.strip_suffix('%').unwrap_or(v), 3) else {
            return (String::new(), Some(errors::new(WANT)));
        };
        return (
            decimal(x, 3) + "%",
            (!bullet_percent(x)).then(|| out_of_range(WANT)),
        );
    }
    if re_len(v).is_some() {
        const WANT: &str = "want 1pt to 4000pt";
        let Some(x) = undecimal(v.strip_suffix("pt").unwrap_or(v), 2) else {
            return (String::new(), Some(errors::new(WANT)));
        };
        let bad = check_attr("a:CT_TextBulletSizePoint", "val", &strconv::itoa(x)).is_err();
        return (decimal(x, 2) + "pt", bad.then(|| out_of_range(WANT)));
    }
    (
        String::new(),
        Some(errors::new(
            "want a percentage of the text (75%), points (12pt) or text",
        )),
    )
}

/// bulletPercent reports whether x 1000ths of a percent is a bullet size
/// a:ST_TextBulletSizePercent bounds: the whole percentages below and
/// above it are both values of the type.
pub(crate) fn bullet_percent(x: i64) -> bool {
    let ok =
        |n: i64| pptx_ops_edit::check_value("a:ST_TextBulletSizePercent", &format!("{n}%")).is_ok();
    x >= 0 && ok(x / 1000) && ok(x.wrapping_add(999) / 1000)
}

/// startAt checks an autonumber start (a:ST_TextBulletStartAtNum): any
/// value the type does not allow, a whole number outside its range or
/// another string a file stores there, is a RangeError.
pub(crate) fn start_at(s: &str) -> std::result::Result<(), gostd::Error> {
    schema_value("", "a:CT_TextAutonumberBullet", "startAt", s)
}

/// schemaValue checks v as attribute attr of ctype: a value the schema
/// does not allow is a RangeError, its message prefix and the schema's
/// reason.
pub(crate) fn schema_value(
    prefix: &str,
    ctype: &str,
    attr: &str,
    v: &str,
) -> std::result::Result<(), gostd::Error> {
    check_attr(ctype, attr, v).map_err(|err| out_of_range(format!("{prefix}{err}")))
}

/// level checks a paragraph level shown as data-level, lvl+1 (a:pPr@lvl,
/// a:ST_TextIndentLevelType, 0 to 8): a level past 9 is a RangeError.
pub(crate) fn level(l: i64) -> std::result::Result<(), gostd::Error> {
    let lvl = strconv::itoa(l.wrapping_sub(1));
    check_attr("a:CT_TextParagraphProperties", "lvl", &lvl)
        .map_err(|_| out_of_range(format!("data-level=\"{l}\": want 1 to 9")))
}

/// checkLang checks a language tag (s:ST_Lang); "" is no language. A tag
/// with a space, or one the schema does not allow, is a RangeError.
pub(crate) fn check_lang(v: &str) -> std::result::Result<(), gostd::Error> {
    if strings::contains_any(v, " \t\r\n") {
        return Err(out_of_range(format!(
            "{}: a language tag has no spaces",
            q(v)
        )));
    }
    schema_value("", "a:CT_TextCharacterProperties", "lang", v)
}

/// colorCheck checks a colour as written against the schema: a name,
/// component or modifier it does not allow, or an sRGB value that is
/// not six hex digits, is a RangeError.
pub(crate) fn color_check(c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    if c.kind == "srgb" && !re_hex(&format!("#{}", c.val)) {
        return Err(out_of_range(format!("{}: want six hex digits", q(&c.val))));
    }
    pptx_ops_edit::check_slide_color(c).map_err(|err| out_of_range(err.to_string()))
}

/// tabStops reads a data-tabs value: stops in points, each optionally
/// with :l, :ctr, :r or :dec, space separated. It returns the canonical
/// form; a negative position or an alignment the schema does not allow
/// comes back with that form and a RangeError (a:ST_Coordinate32 holds
/// every position a file can store, so one out of its range is never
/// read's and is refused as any other malformed stop).
pub(crate) fn tab_stops(v: &str) -> (String, Option<gostd::Error>) {
    let mut stops: Vec<String> = Vec::new();
    let mut kept = None;
    for s in strings::fields(v) {
        let Some((len, suffix, algn)) = re_tab_stop(s) else {
            return (
                String::new(),
                Some(errorf!(
                    "data-tabs stop {}: want a position in points, optionally :l, :ctr, :r or :dec",
                    q(s)
                )),
            );
        };
        let (mut pos, _, err) = length_pt(len, false, "a:CT_TextTabStop", "pos");
        let err = wrap("data-tabs: ", err);
        if pos.is_empty() {
            return (String::new(), err);
        }
        kept = kept.or(err);
        if !suffix.is_empty() {
            let err = schema_value(
                &format!("data-tabs stop {}: ", q(s)),
                "a:CT_TextTabStop",
                "algn",
                algn,
            )
            .err();
            kept = kept.or(err);
            pos += suffix;
        }
        stops.push(pos);
    }
    if stops.is_empty() {
        return (
            String::new(),
            Some(errors::new(
                "empty data-tabs; leave it out for no tab stops",
            )),
        );
    }
    (stops.join(" "), kept)
}

/// fontSize reads a font-size in points and returns it as the run
/// format holds it (points, no unit). A size a:ST_TextFontSize does not
/// allow (a negative one included) comes back with that form and a
/// RangeError.
pub(crate) fn font_size(v: &str) -> (String, Option<gostd::Error>) {
    let Some(m) = re_len(v) else {
        return (
            String::new(),
            Some(errorf!("{v}: want points, such as 18pt")),
        );
    };
    let (x, _) = strconv::parse_float_value(m, 64);
    let sz = (x * 100.0).round();
    let range = || format!("{v}: out of range (1pt to 4000pt)");
    if sz.abs() > i32::MAX as f64 {
        return (String::new(), Some(errors::new(range())));
    }
    let s = pptx_derive::format_num(sz / 100.0);
    let bad = check_attr(
        "a:CT_TextCharacterProperties",
        "sz",
        &strconv::itoa(sz as i64),
    )
    .is_err();
    (s, bad.then(|| out_of_range(range())))
}

/// baseline reads a vertical-align, the baseline shift as a percentage
/// of the font size to 1000ths. A shift a:ST_Percentage does not allow
/// comes back with its canonical form and a RangeError.
pub(crate) fn baseline(v: &str) -> (String, Option<gostd::Error>) {
    let want = || {
        format!(
            "{v}: want the baseline shift as a percentage of the font size (30%, -25%), at most three decimals"
        )
    };
    let Some(x) = re_pct(v).and_then(|m| undecimal(m, 3)) else {
        return (String::new(), Some(errors::new(want())));
    };
    let bad = check_attr(
        "a:CT_TextCharacterProperties",
        "baseline",
        &strconv::itoa(x),
    )
    .is_err();
    (decimal(x, 3) + "%", bad.then(|| out_of_range(want())))
}

/// letterSpacing reads a letter-spacing in points to 100ths. A spacing
/// a:ST_TextPoint does not allow (beyond 4000pt either way) comes back
/// with its canonical form and a RangeError.
pub(crate) fn letter_spacing(v: &str) -> (String, Option<gostd::Error>) {
    let want = || format!("{v}: want points from -4000pt to 4000pt, at most two decimals");
    let Some(x) = re_len(v).and_then(|m| undecimal(m, 2)) else {
        return (String::new(), Some(errors::new(want())));
    };
    let bad = check_attr("a:CT_TextCharacterProperties", "spc", &strconv::itoa(x)).is_err();
    (decimal(x, 2) + "pt", bad.then(|| out_of_range(want())))
}

/// wrap returns err with prefix before its message, keeping it in the
/// chain; nil for nil.
pub(crate) fn wrap(prefix: &str, err: Option<gostd::Error>) -> Option<gostd::Error> {
    err.map(|err| errorf!(wrap err; "{prefix}{err}"))
}
