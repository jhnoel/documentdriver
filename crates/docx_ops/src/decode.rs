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

impl Points {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(f) = plan_number(d, v, path) else {
            return;
        };
        if f < 0.0 {
            bad_value(
                d,
                v,
                path,
                format!("expected a length from 0 points, found {}", v.num),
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
        let Some(f) = plan_number(d, v, path) else {
            return;
        };
        match points_from(f) {
            Ok(n) => *self = SignedPoints(n),
            Err(msg) => bad_value(d, v, path, msg),
        }
    }
}

/// paragraphForm is what a paragraph address is, for the message that
/// refuses one.
pub(crate) const PARAGRAPH_FORM: &str = "a paragraph address is the paragraph's id as read shows it, eight upper-case hexadecimal digits such as 0A1B2C3D (0A1B2C3D~2 for the second paragraph sharing it), or an alias $name an earlier operation's as defined";

/// parseParagraphAddress checks a paragraph address; the error says what
/// is wrong.
pub(crate) fn parse_paragraph_address(s: &str) -> std::result::Result<ParagraphAddress, String> {
    if let Some(name) = s.strip_prefix('$') {
        if cli::valid_alias(name) {
            return Ok(ParagraphAddress(s.into()));
        }
        return Err(format!(
            "{} is not a paragraph address: an alias is $ and a name of letters, digits and _ (not starting with a digit), and names the paragraph alone; {PARAGRAPH_FORM}",
            quote(s)
        ));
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

/// bad_address for s, which stands where a paragraph is wanted. A cell of
/// what an alias names ($n/row:1/cell:2) has a paragraph with an alias of its
/// own, which the hint gives.
fn bad_paragraph(d: &mut cli::Decoder, v: &cli::Value, path: &str, s: &str, msg: String) {
    let mut err = cli::Error::new(cli::CODE_INVALID_OPERATION, path, msg);
    let number = |n| address_number(n).filter(|&n| n > 0);
    if let Some((alias, rest)) = s.split_once("/row:")
        && alias.strip_prefix('$').is_some_and(cli::valid_alias)
        && let Some((row, cell)) = rest.split_once("/cell:")
        && let (Some(r), Some(c)) = (number(row), number(cell))
    {
        err = err.with_hint(format!("the paragraph of that cell is {alias}_r{r}c{c}"));
    }
    d.add(err, v);
}

impl ParagraphAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        match parse_paragraph_address(&s) {
            Ok(p) => *self = p,
            Err(msg) => bad_paragraph(d, v, path, &s, msg),
        }
    }
}

impl InsertAnchor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = plan_string(d, v, path) else {
            return;
        };
        if let Some(rest) = s.strip_prefix("table:") {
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
            Err(msg) => bad_paragraph(d, v, path, &s, msg),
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

impl HighlightColor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        cli::decode_enum(d, v, path, unit_enum("HighlightColor"), self);
    }
}

/// percentage is the value of a width in percent.
#[derive(Copy, Clone, Debug, Default, PartialEq, godrive::Plan)]
pub(crate) struct Percentage(pub f64);

impl Percentage {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if let Some(f) = plan_number(d, v, path) {
            *self = Percentage(f);
        }
    }
}

impl TableWidth {
    /// DecodePlan implements cli.PlanDecoder: an object whose unit names the
    /// kind, with a value for points and percent.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        #[derive(Default, godrive::Plan)]
        struct InPoints {
            #[tag(json = "value")]
            value: Points,
        }
        #[derive(Default, godrive::Plan)]
        struct InPercent {
            #[tag(json = "value")]
            value: Percentage,
        }
        #[derive(Default, godrive::Plan)]
        struct Auto {}
        if v.kind != cli::Kind::Object {
            bad(
                d,
                v,
                path,
                format!(
                    "expected an object with unit (auto, points or percent), found {}",
                    v.kind
                ),
            );
            return;
        }
        let at = cli::join(path, "unit");
        let Some(u) = v.get("unit") else {
            bad(
                d,
                v,
                &at,
                "missing field \"unit\" (auto, points or percent)",
            );
            return;
        };
        // The other spellings that can only mean one unit are taken as it,
        // and shown nowhere.
        let mut unit = match u.str.as_str() {
            _ if u.kind != cli::Kind::String => String::new(),
            "pt" => "points".into(),
            "percentage" => "percent".into(),
            _ => String::new(),
        };
        if unit.is_empty()
            && !cli::decode_enum(d, u, &at, &["auto", "points", "percent"], &mut unit)
        {
            return;
        }
        *self = TableWidth {
            unit,
            ..Default::default()
        };
        match self.unit.as_str() {
            "points" => {
                let mut f = InPoints::default();
                d.struct_(v, path, &mut f, &["unit"]);
                self.points = f.value;
            }
            "percent" => {
                let mut f = InPercent::default();
                d.struct_(v, path, &mut f, &["unit"]);
                self.percent = f.value.0;
            }
            _ => d.struct_(v, path, &mut Auto {}, &["unit"]),
        }
    }
}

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
                    let mut mode = String::new();
                    if cli::decode_enum(
                        d,
                        &m.value,
                        &cli::join(path, "mode"),
                        &["multiple", "exact", "at_least"],
                        &mut mode,
                    ) {
                        self.mode = mode;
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
    /// DecodePlan implements cli.PlanDecoder: one revision address, or a list
    /// of paragraph addresses.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        const FORM: &str = "at must be a revision address (revision:N, N the revision's decimal id, with ~k (k from 2) for the kth revision read lists with that id) or a list of paragraph addresses";
        match v.kind {
            cli::Kind::String => match v.str.strip_prefix("revision:") {
                None => bad(d, v, path, FORM),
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
            _ => bad(
                d,
                v,
                path,
                "at is a revision address (revision:7) or a list of paragraph addresses",
            ),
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
