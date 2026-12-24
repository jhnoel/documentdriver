use crate::*;
use gostd::strconv::{self, quote};
use gostd::strings;

/// bad records an invalid_plan fault about v at path.
pub(crate) fn bad(d: &mut cli::Decoder, v: &cli::Value, path: &str, msg: impl Into<String>) {
    d.fail(cli::CODE_INVALID_PLAN, path, v, msg);
}

/// badValue records an invalid_operation fault about v at path: a
/// number of the right type that the field does not take (out of range,
/// finer than the field stores), a rule a value breaks rather than the
/// plan's shape (docs/contract.md section 2), still found with the plan.
pub(crate) fn bad_value(d: &mut cli::Decoder, v: &cli::Value, path: &str, msg: impl Into<String>) {
    d.fail(cli::CODE_INVALID_OPERATION, path, v, msg);
}

/// planString returns v's string, or records a fault.
pub(crate) fn plan_string(d: &mut cli::Decoder, v: &cli::Value, path: &str) -> Option<String> {
    if v.kind != cli::Kind::String {
        bad(d, v, path, format!("expected a string, found {}", v.kind));
        return None;
    }
    Some(v.str.clone())
}

/// planNumber returns v's number, or records a fault.
pub(crate) fn plan_number(d: &mut cli::Decoder, v: &cli::Value, path: &str) -> Option<f64> {
    if v.kind != cli::Kind::Number {
        bad(d, v, path, format!("expected a number, found {}", v.kind));
        return None;
    }
    match strconv::parse_float(&v.num, 64) {
        Ok(f) if !f.is_infinite() => Some(f),
        _ => {
            bad_value(d, v, path, format!("the number {} is out of range", v.num));
            None
        }
    }
}

impl Whole {
    /// DecodePlan implements cli.PlanDecoder: a number that is not whole is
    /// the wrong shape; a negative one, or one too large to be exact, is a
    /// value the field does not take. 1.0 is the number 1.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(f) = plan_number(d, v, path) else {
            return;
        };
        if f != f.trunc() {
            bad(
                d,
                v,
                path,
                format!("expected a whole number, found {}", v.num),
            );
        } else if f < 0.0 {
            bad_value(
                d,
                v,
                path,
                format!("expected a whole number from 0, found {}", v.num),
            );
        } else if f > MAX_WHOLE as f64 {
            bad_value(
                d,
                v,
                path,
                format!(
                    "the whole number {} is past {MAX_WHOLE}, the largest a plan states exactly",
                    v.num
                ),
            );
        } else {
            *self = Whole(f as u64);
        }
    }
}

/// decodeSpec decodes an operation object into its Spec; the "op" member
/// is the operation's name, not a field. It reports whether it decoded
/// without a fault.
pub(crate) fn decode_spec(
    d: &mut cli::Decoder,
    v: &cli::Value,
    path: &str,
    spec: &mut dyn Spec,
) -> bool {
    let n = d.errs().len();
    d.struct_(v, path, spec, &["op"]);
    d.errs().len() == n
}

/// plan_length is the length v in points: a number of them, or text with a
/// unit, which is rounded to the twentieth of a point a document stores.
fn plan_length(d: &mut cli::Decoder, v: &cli::Value, path: &str) -> Option<f64> {
    if v.kind == cli::Kind::String {
        return d.length(v, path).map(|f| (f * 20.0).round() / 20.0);
    }
    plan_number(d, v, path)
}

impl Points {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(f) = plan_length(d, v, path) else {
            return;
        };
        if f < 0.0 {
            bad_value(
                d,
                v,
                path,
                format!("expected a length from 0 points, found {}{}", v.num, v.str),
            );
            return;
        }
        match points_from(f) {
            Ok(n) => *self = Points(n),
            Err(msg) => bad_value(d, v, path, msg),
        }
    }
}

impl SignedPoints {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(f) = plan_length(d, v, path) else {
            return;
        };
        match points_from(f) {
            Ok(n) => *self = SignedPoints(n),
            Err(msg) => bad_value(d, v, path, msg),
        }
    }
}

/// PARAGRAPH_FORM is what a paragraph address is, for the message that
/// refuses one.
pub(crate) const PARAGRAPH_FORM: &str = "a paragraph address is the paragraph's id as read shows it, eight upper-case hexadecimal digits such as 0A1B2C3D (0A1B2C3D~2 for the second paragraph sharing it); a table cell that holds one paragraph, table:1/row:2/cell:1; or $name, $name/paragraph:2 or $name/row:2/cell:1 with the as of an earlier operation";

/// parseParagraphAddress checks a paragraph address; the error says what
/// is wrong.
pub(crate) fn parse_paragraph_address(s: &str) -> std::result::Result<ParagraphAddress, String> {
    if s.strip_prefix('$').is_some_and(valid_paragraph_alias) || is_cell_address(s) {
        return Ok(ParagraphAddress(s.into()));
    }
    let (id, dup) = s
        .split_once('~')
        .map_or((s, None), |(id, dup)| (id, Some(dup)));
    if s == strings::to_upper(s)
        && docx_model::is_stored_para_id(id)
        && dup.is_none_or(valid_duplicate)
    {
        return Ok(ParagraphAddress(s.into()));
    }
    Err(format!(
        "{} is not a paragraph address: {PARAGRAPH_FORM}",
        quote(s)
    ))
}

/// badAddress records a malformed address in v at path: an
/// invalid_operation (a value that breaks the address grammar, as in the
/// other tools), not invalid_plan (the plan's shape).
pub(crate) fn bad_address(
    d: &mut cli::Decoder,
    v: &cli::Value,
    path: &str,
    msg: impl Into<String>,
) {
    d.fail(cli::CODE_INVALID_OPERATION, path, v, msg);
}

impl ParagraphAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        match parse_paragraph_address(&s) {
            Ok(p) => *self = p,
            Err(msg) => bad_address(d, v, path, msg),
        }
    }
}

impl InsertAnchor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        if let Some(rest) = s.strip_prefix("table:")
            && !rest.contains('/')
        {
            match address_number(rest) {
                Some(n) if n > 0 => *self = InsertAnchor(format!("table:{n}")),
                _ => bad_address(
                    d,
                    v,
                    path,
                    format!(
                        "{} is not a table address: a table anchor is table:N with N from 1, such as table:1",
                        quote(&s)
                    ),
                ),
            }
            return;
        }
        match parse_paragraph_address(&s) {
            Ok(p) => *self = InsertAnchor(p.0),
            Err(msg) => bad_address(d, v, path, msg),
        }
    }
}

impl TextPlace {
    /// Reads a paragraph address or "document".
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        if s == WHOLE_DOCUMENT {
            *self = TextPlace(s);
            return;
        }
        match parse_paragraph_address(&s) {
            Ok(p) => *self = TextPlace(p.0),
            Err(msg) => bad_address(d, v, path, msg),
        }
    }
}

impl ParagraphContent {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        match v.kind {
            cli::Kind::String => {
                *self = ParagraphContent {
                    items: vec![v.str.clone()],
                    list: false,
                }
            }
            cli::Kind::Array if v.items.iter().all(|e| e.kind == cli::Kind::String) => {
                *self = ParagraphContent {
                    items: v.items.iter().map(|e| e.str.clone()).collect(),
                    list: true,
                };
            }
            _ => bad(d, v, path, "html must be a string or a list of strings"),
        }
    }
}

impl SourceHash {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        let hash = |digits: &str| {
            digits.len() == 64
                && digits
                    .bytes()
                    .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
        };
        if !s.strip_prefix("sha256:").is_some_and(hash) {
            bad(d, v, path, "source must be sha256:<64 lowercase hex>");
            return;
        }
        *self = SourceHash(s);
    }
}

impl ChangeMode {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, unit_enum("ChangeMode"), self);
    }
}

impl InsertPosition {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, unit_enum("InsertPosition"), self);
    }
}

impl CommentStatus {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, unit_enum("CommentStatus"), self);
    }
}

impl Redline {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, unit_enum("Redline"), self);
    }
}

impl ChromeKind {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, unit_enum("ChromeKind"), self);
    }
}

impl CellPadding {
    /// Reads one number for all four sides, or an object of the sides.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        match v.kind {
            cli::Kind::Number | cli::Kind::String => {
                let mut points = Points::default();
                points.decode_plan(v, path, d);
                let side = Some(points);
                *self = CellPadding {
                    top: side,
                    right: side,
                    bottom: side,
                    left: side,
                };
            }
            cli::Kind::Object if v.members.is_empty() => {
                let msg = format!("give at least one of {}", cli::SIDES.join(", "));
                bad(d, v, path, msg);
            }
            _ => d.struct_(v, path, self, &[]),
        }
    }
}

impl TableWidth {
    /// Reads points as a number, a percentage as "50%", or "auto".
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        *self = match (v.kind, v.str.as_str()) {
            (cli::Kind::Number, _) => {
                let mut points = Points::default();
                points.decode_plan(v, path, d);
                TableWidth::Points(points)
            }
            (cli::Kind::String, "auto") => TableWidth::Auto,
            (cli::Kind::String, s) if cli::length(s).is_some() => {
                let mut points = Points::default();
                points.decode_plan(v, path, d);
                TableWidth::Points(points)
            }
            (cli::Kind::String, s) => match docx_model::percent(s) {
                Some(percent) => TableWidth::Percent(percent),
                None => {
                    let q = strconv::quote(s);
                    let msg = format!("{q} is not a width: {WIDTH_FORMS}");
                    return bad(d, v, path, msg);
                }
            },
            _ => {
                let msg = format!("expected a width, found {}: {WIDTH_FORMS}", v.kind);
                let mut err = cli::Error::new(cli::CODE_INVALID_PLAN, path, msg);
                if let Some(form) = width_of_object(v) {
                    let field = path.rsplit('.').next().unwrap_or(path);
                    err = err.with_hint(format!("write \"{field}\": {form}"));
                }
                return d.add(err, v);
            }
        };
    }
}

/// width_of_object is how a width written as an object of a number and its
/// unit is written, None when v does not say one.
fn width_of_object(v: &cli::Value) -> Option<String> {
    let number = |v: &cli::Value| {
        let (count, one) = v.members.iter().fold((0, None), |(n, one), m| {
            match m.value.kind == cli::Kind::Number {
                true => (n + 1, Some(m.value.num.clone())),
                false => (n, one),
            }
        });
        one.filter(|_| count == 1)
    };
    let unit = |v: &cli::Value| {
        let unit = v
            .members
            .iter()
            .find(|m| m.key == "unit" || m.key == "type")?;
        Some(unit.value.str.to_ascii_lowercase())
    };
    if v.kind != cli::Kind::Object {
        return None;
    }
    let (number, unit) = (number(v), unit(v)?);
    match unit.as_str() {
        "auto" => Some("\"auto\"".into()),
        "%" | "percent" | "percentage" | "pct" => Some(format!("\"{}%\"", number?)),
        "pt" | "point" | "points" => number,
        _ => None,
    }
}

/// The forms of a table or cell width, as a refusal lists them.
const WIDTH_FORMS: &str =
    "points as a number, a length with its unit as \"2cm\", a percentage as \"50%\", or \"auto\"";

impl LineSpacing {
    /// DecodePlan implements cli.PlanDecoder: an object with a mode and a
    /// value, a multiple or a length in points by the mode.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind != cli::Kind::Object {
            bad(
                d,
                v,
                path,
                format!("expected an object with mode and value, found {}", v.kind),
            );
            return;
        }
        *self = LineSpacing::default();
        let mut content = None;
        for m in &v.members {
            match m.key.as_str() {
                "mode" => {
                    let modes = ["multiple", "exact", "atLeast"];
                    if let Some(mode) = d.token(&m.value, &cli::join(path, "mode"), &modes) {
                        self.mode = cli::snake(mode);
                    }
                }
                "value" => content = Some(&m.value),
                _ => bad(
                    d,
                    &m.value,
                    &cli::join(path, &m.key),
                    format!(
                        "unknown field {}: line_spacing has mode and value",
                        quote(&m.key)
                    ),
                ),
            }
        }
        let at = cli::join(path, "value");
        if v.get("mode").is_none() {
            bad(d, v, &cli::join(path, "mode"), "missing field \"mode\"");
            return;
        }
        let Some(content) = content else {
            bad(d, v, &at, "missing field \"value\"");
            return;
        };
        match self.mode.as_str() {
            "multiple" => {
                let f = plan_number(d, content, &at);
                if f.is_some_and(|f| f < 0.0) {
                    bad_value(d, content, &at, LINE_MULTIPLE_MSG);
                }
                self.multiple = f.unwrap_or_default();
            }
            "" => {}
            _ => self.points.decode_plan(content, &at, d),
        }
    }
}

impl EquationAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        let (para, num) = s
            .split_once(EQUATION_INFIX)
            .map_or((s.as_str(), None), |(p, n)| (p, Some(n)));
        let paragraph = match parse_paragraph_address(para) {
            Ok(p) => p,
            Err(msg) => {
                bad_address(d, v, path, msg);
                return;
            }
        };
        *self = EquationAddress { paragraph, n: None };
        if let Some(num) = num {
            self.n = address_number(num);
            if self.n.is_none() {
                bad_address(
                    d,
                    v,
                    path,
                    "an equation address is <paragraph>/equation:N, N without a sign or a leading zero",
                );
            }
        }
    }
}

impl RevisionAuthor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        if s.is_empty() {
            bad(d, v, path, "author must not be empty");
            return;
        }
        *self = RevisionAuthor(s);
    }
}

impl RevisionScope {
    /// DecodePlan implements cli.PlanDecoder: one revision address, or one
    /// paragraph address or a list of them.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        const FORM: &str = "at is a revision as read shows it (revision:7, or revision:7~2 for the second with that id), a paragraph (0A1B2C3D) or a list of paragraphs";
        match v.kind {
            cli::Kind::String => match v.str.strip_prefix("revision:") {
                None => match parse_paragraph_address(&v.str) {
                    Ok(p) => {
                        *self = RevisionScope {
                            id: String::new(),
                            paragraphs: vec![p],
                        }
                    }
                    Err(_) => bad_address(d, v, path, FORM),
                },
                // A malformed address is a value that breaks a rule, found with
                // the plan (contract section 6), as a malformed paragraph
                // address is.
                Some(id) if !is_revision_number(id) => bad_address(d, v, path, FORM),
                Some(id) => {
                    *self = RevisionScope {
                        id: id.into(),
                        paragraphs: Vec::new(),
                    }
                }
            },
            cli::Kind::Array => {
                let mut out = RevisionScope {
                    id: String::new(),
                    paragraphs: vec![ParagraphAddress::default(); v.items.len()],
                };
                for (i, (p, e)) in out.paragraphs.iter_mut().zip(&v.items).enumerate() {
                    p.decode_plan(e, &cli::index(path, i as i64), d);
                }
                *self = out;
            }
            _ => bad(d, v, path, FORM),
        }
    }
}

/// isRevisionNumber reports whether s is a revision number as read shows
/// it: the decimal id (no leading zero), optionally followed by "~k" (k from 2, no leading
/// zero), as a repeated paragraph id is numbered.
pub(crate) fn is_revision_number(s: &str) -> bool {
    let (id, dup) = s
        .split_once('~')
        .map_or((s, None), |(id, dup)| (id, Some(dup)));
    canonical_digits(id) && dup.is_none_or(valid_duplicate)
}

/// validDuplicate reports whether n is the N of a duplicated id's "~N":
/// decimal, from 2, without a leading zero (as read numbers duplicates).
pub(crate) fn valid_duplicate(n: &str) -> bool {
    address_number(n).is_some_and(|n| n >= 2)
}
