use crate::*;
use cli::PlanStruct;
use gostd::fmt::{V, q};
use std::rc::Rc;

/// planField is one plan field of a spec, for decode_members: its wire
/// name, whether a rule of the operation's grammar requires it, and
/// whether its strings reach the drawing's XML as they are (then a
/// character XML cannot store is refused, cli.Decoder.XMLText).
#[derive(Clone, Copy)]
pub(crate) struct MemberSpec<'a> {
    name: &'a str,
    required: bool,
    xml: bool,
}

impl MemberSpec<'_> {
    /// The field with its strings checked against what XML can store.
    pub(crate) const fn xml(self) -> Self {
        MemberSpec { xml: true, ..self }
    }
}

/// A required plan field.
pub(crate) const fn need(name: &str) -> MemberSpec<'_> {
    MemberSpec {
        name,
        required: true,
        xml: false,
    }
}

/// An optional plan field.
pub(crate) const fn may(name: &str) -> MemberSpec<'_> {
    MemberSpec {
        name,
        required: false,
        xml: false,
    }
}

/// The decode of a present member: its name, its value and its path.
pub(crate) type FieldDecode<'a> = dyn FnMut(&str, &cli::Value, &str, &mut cli::Decoder) + 'a;

/// Records the unknown member m at path, hinting at the fields; the span
/// is the value's.
fn unknown_field(m: &cli::Member, path: &str, fields: &[&str], d: &mut cli::Decoder) {
    let e = cli::err!(cli::CODE_INVALID_PLAN, path, "unknown field {}", q(&m.key))
        .with_hint(d.fields_hint(&m.key, fields));
    d.add(e, &*m.value);
}

/// Records that the member name of the object v at path is missing.
fn missing_field(v: &cli::Value, path: &str, name: &str, d: &mut cli::Decoder) {
    d.fail(
        cli::CODE_INVALID_PLAN,
        &cli::join(path, name),
        v,
        format!("missing field {}", q(name)),
    );
}

/// Records an invalid_operation fault at path about v.
fn refuse(v: &cli::Value, path: &str, d: &mut cli::Decoder, message: String) {
    d.add(
        cli::Error::new(cli::CODE_INVALID_OPERATION, path, message),
        v,
    );
}

/// Decodes v as a T, None after recording a fault.
fn decoded<T: cli::PlanValue>(v: &cli::Value, path: &str, d: &mut cli::Decoder) -> Option<T> {
    let mut x = T::zero();
    let n = d.errs().len();
    d.value(v, path, &mut x);
    (d.errs().len() == n).then_some(x)
}

/// Decodes v with a type's own decode, null included.
macro_rules! own {
    ($t:ty, $v:expr, $path:expr, $d:expr) => {{
        let mut x = <$t>::default();
        x.decode_plan($v, $path, $d);
        Some(x)
    }};
}

/// decodeFields decodes the object v into the handlers fields at path:
/// the op member is skipped, an unknown member and a missing required
/// member are invalid_plan faults with the member's or the operation's
/// path, and each present member is handed to decode in text order.
/// Only a missing required member is recorded here; a handler records
/// the faults of its own value.
pub(crate) fn decode_members(
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
    fields: &[MemberSpec],
    decode: &mut FieldDecode,
) {
    if v.kind != cli::Kind::Object {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected an object, found {}", v.kind),
        );
        return;
    }
    for m in &v.members {
        if m.key == "op" {
            continue;
        }
        let mp = cli::join(path, &m.key);
        let Some(f) = fields.iter().find(|f| f.name == m.key) else {
            let names: Vec<&str> = fields.iter().map(|f| f.name).collect();
            unknown_field(m, &mp, &names, d);
            continue;
        };
        decode(f.name, &m.value, &mp, d);
        if f.xml {
            d.xml_text(&m.value, &mp, &m.key);
        }
    }
    for f in fields {
        if f.required && v.get(f.name).is_none() {
            missing_field(v, path, f.name, d);
        }
    }
}

impl PaintSpec {
    /// DecodePlan implements cli.PlanDecoder: "none", a colour (#RRGGBB or
    /// {"hex": "#RRGGBB"}, a solid fill), or a pattern fill {"pattern", "hex", "bg"} (docs/contract.md
    /// §3, Pattern fills): pattern a name of vsd.FillPatternIndex or a
    /// FillPattern number from 2 to 24 (a number or its string), hex the
    /// pattern's colour (default #000000), bg the background, a colour
    /// (#RRGGBB or {"hex"}) or "none" (the default). A colour that is not
    /// #RRGGBB and a pattern that is neither are invalid_operation faults
    /// at the member; an unknown member, a missing hex on a solid fill and
    /// any other form are invalid_plan faults.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        *self = PaintSpec::default();
        if v.kind == cli::Kind::String {
            if v.str == "none" {
                self.none = true;
                return;
            }
            match vsdx_vsd::color(&v.str) {
                Some(hex) => self.hex = hex,
                None => refuse(
                    v,
                    path,
                    d,
                    format!(
                        "fill {}: want \"none\", a colour as \"#RRGGBB\" or an object",
                        q(&v.str)
                    ),
                ),
            }
            return;
        }
        if v.kind != cli::Kind::Object {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!(
                    "expected \"none\", a colour as \"#RRGGBB\" or an object, found {}",
                    v.kind
                ),
            );
            return;
        }
        for m in &v.members {
            let mp = cli::join(path, &m.key);
            match m.key.as_str() {
                "hex" => {
                    if let Some(hex) = decode_fill_color(&m.value, &mp, d, false) {
                        self.hex = hex;
                    }
                }
                "pattern" => self.pattern = decode_fill_pattern(&m.value, &mp, d),
                "bg" => {
                    if m.value.kind == cli::Kind::String && m.value.str == "none" {
                        self.bg_none = true;
                    } else if let Some(hex) = decode_fill_color(&m.value, &mp, d, true) {
                        self.bg_hex = hex;
                    }
                }
                _ => unknown_field(m, &mp, &["hex", "pattern", "bg"], d),
            }
        }
        let seen = |name| v.get(name).is_some();
        if seen("pattern") {
            if !seen("hex") {
                self.hex = DEFAULT_PATTERN_HEX.to_string();
            }
            if !seen("bg") {
                self.bg_none = true;
            }
        } else if seen("bg") {
            d.fail(
                cli::CODE_INVALID_PLAN,
                &cli::join(path, "bg"),
                v,
                "bg needs pattern: a solid fill has no background",
            );
        } else if !seen("hex") {
            missing_field(v, path, "hex", d);
        }
    }
}

/// defaultPatternHex is a pattern fill's colour when the plan gives
/// none: black, the colour of line art (docs/contract.md §3).
pub(crate) const DEFAULT_PATTERN_HEX: &str = "#000000";

/// decodeFillColor decodes a fill colour at path: a string "#RRGGBB",
/// or, when object is true (bg), also {"hex": "#RRGGBB"}; it returns the
/// upper-case hex and false after recording a fault.
pub(crate) fn decode_fill_color(
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
    object: bool,
) -> Option<String> {
    if object && v.kind == cli::Kind::Object {
        let mp = cli::join(path, "hex");
        let mut hex = None;
        for m in &v.members {
            if m.key != "hex" {
                unknown_field(m, &cli::join(path, &m.key), &["hex"], d);
                return None;
            }
            hex = Some(decoded::<String>(&m.value, &mp, d)?);
        }
        let Some(hex) = hex else {
            missing_field(v, path, "hex", d);
            return None;
        };
        return check_fill_hex(&hex, &mp, v, d);
    }
    if v.kind != cli::Kind::String {
        let want = if object {
            "\"none\", a string or an object"
        } else {
            "a string"
        };
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected {want}, found {}", v.kind),
        );
        return None;
    }
    check_fill_hex(&v.str, path, v, d)
}

/// checkFillHex returns hex in upper case, or records an
/// invalid_operation fault at path when it is not #RRGGBB.
pub(crate) fn check_fill_hex(
    hex: &str,
    path: &str,
    v: &cli::Value,
    d: &mut cli::Decoder,
) -> Option<String> {
    let upper = vsdx_vsd::color(hex);
    if upper.is_none() {
        refuse(v, path, d, format!("hex {} is not #RRGGBB", q(hex)));
    }
    upper
}

/// decodeFillPattern decodes a pattern at path to its stored FillPattern
/// number as a string: a name of vsd.FillPatternIndex, or a whole
/// number from vsd.FillPatternMin to vsd.FillPatternMax given as a
/// number or a string. Anything else is an invalid_operation fault
/// naming the names, and "" is returned.
pub(crate) fn decode_fill_pattern(v: &cli::Value, path: &str, d: &mut cli::Decoder) -> String {
    let text = match v.kind {
        cli::Kind::String => {
            if let Some(n) = vsdx_vsd::FILL_PATTERN_INDEX.get(v.str.as_str()) {
                return n.to_string();
            }
            &v.str
        }
        cli::Kind::Number => &v.num,
        k => {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!("expected a pattern name or number, found {k}"),
            );
            return String::new();
        }
    };
    let (min, max) = (vsdx_vsd::FILL_PATTERN_MIN, vsdx_vsd::FILL_PATTERN_MAX);
    if let Some(n) = vsdx_vsd::number(text)
        && n >= min as f64
        && n <= max as f64
        && n == n.trunc()
    {
        return vsdx_vsd::format_inches(n);
    }
    let names: Vec<&str> = vsdx_vsd::FILL_PATTERN_INDEX.keys().copied().collect();
    let e = cli::err!(
        cli::CODE_INVALID_OPERATION,
        path,
        "pattern {} is not a pattern name or a number from {min} to {max}",
        q(text)
    );
    d.add(e.with_hint(format!("names: {}", names.join(", "))), v);
    String::new()
}

impl LineSpec {
    /// DecodePlan implements cli.PlanDecoder: "none" or an object with w, a
    /// colour (a string #RRGGBB or {"hex": "#RRGGBB"}) and dash (a string or
    /// a number, as stored), with an invalid_operation fault for a colour
    /// that is not #RRGGBB and a dash that is not a number.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind == cli::Kind::String {
            if v.str != "none" {
                refuse(
                    v,
                    path,
                    d,
                    format!("line {}: want \"none\" or an object", q(&v.str)),
                );
                return;
            }
            self.none = true;
            self.w = None;
            self.color.clear();
            self.dash.clear();
            return;
        }
        if v.kind != cli::Kind::Object {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!("expected \"none\" or an object, found {}", v.kind),
            );
            return;
        }
        self.none = false;
        for m in &v.members {
            let mp = cli::join(path, &m.key);
            match m.key.as_str() {
                "w" => {
                    let Some(w) = decoded::<f64>(&m.value, &mp, d) else {
                        continue;
                    };
                    if w < 0.0 {
                        refuse(&m.value, &mp, d, format!("w {} is negative", V(w)));
                        continue;
                    }
                    self.w = Some(w);
                }
                "color" => decode_line_color(self, &m.value, &mp, d),
                "dash" => self.dash = decode_dash(&m.value, &mp, d),
                "begin" => self.begin = decode_line_end(&m.value, &mp, d),
                "end" => self.end = decode_line_end(&m.value, &mp, d),
                _ => unknown_field(m, &mp, &["w", "color", "dash", "begin", "end"], d),
            }
        }
    }
}

/// decodeDash decodes the LinePattern number at path, a number or the
/// string read shows, to the text stored for it. Read shows every number
/// a drawing stores (vsd.Number), so each of them is accepted, whether or
/// not Visio has a pattern of that number.
fn decode_dash(v: &cli::Value, path: &str, d: &mut cli::Decoder) -> String {
    let dash = match v.kind {
        cli::Kind::String if d.xml_text(v, path, "dash") => &v.str,
        cli::Kind::String => return String::new(),
        cli::Kind::Number => &v.num,
        k => {
            let msg = format!("expected a string or a number, found {k}");
            d.fail(cli::CODE_INVALID_PLAN, path, v, msg);
            return String::new();
        }
    };
    if vsdx_vsd::number(dash).is_none() {
        let msg = format!("dash {}: want a LinePattern number", q(dash));
        refuse(v, path, d, msg);
        return String::new();
    }
    dash.clone()
}

/// decodeLineEnd decodes one arrowhead: a string (a name, "none", or
/// an index string) or {arrow, size}; size must be a number from 0 to
/// 6 (invalid_operation otherwise). Whether the arrow is written is
/// decided against the document when the op runs.
pub(crate) fn decode_line_end(
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
) -> Option<Rc<LineEndSpec>> {
    if v.kind == cli::Kind::String {
        return Some(Rc::new(LineEndSpec {
            arrow: v.str.clone(),
            size: None,
        }));
    }
    if v.kind != cli::Kind::Object {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!(
                "expected \"none\", an arrow name or an object, found {}",
                v.kind
            ),
        );
        return None;
    }
    let mut e = LineEndSpec::default();
    let mut seen = false;
    for m in &v.members {
        let mp = cli::join(path, &m.key);
        match m.key.as_str() {
            "arrow" => {
                if let Some(arrow) = decoded::<String>(&m.value, &mp, d) {
                    e.arrow = arrow;
                    seen = true;
                }
            }
            "size" => {
                let Some(sz) = decoded::<f64>(&m.value, &mp, d) else {
                    continue;
                };
                let max = vsdx_vsd::ARROW_SIZE_MAX;
                if !(0.0..=max as f64).contains(&sz) || sz != sz.trunc() {
                    refuse(
                        &m.value,
                        &mp,
                        d,
                        format!("size {}: want a whole number from 0 to {max}", V(sz)),
                    );
                    continue;
                }
                e.size = Some(sz);
            }
            _ => unknown_field(m, &mp, &["arrow", "size"], d),
        }
    }
    if !seen {
        missing_field(v, path, "arrow", d);
    }
    Some(Rc::new(e))
}

impl ShadowSpec {
    /// DecodePlan implements cli.PlanDecoder: "none" or {color,
    /// transparency, offset}; color as line.color, transparency 0 to 100,
    /// offset two finite numbers.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind == cli::Kind::String {
            if v.str != "none" {
                refuse(
                    v,
                    path,
                    d,
                    format!("shadow {}: want \"none\" or an object", q(&v.str)),
                );
                return;
            }
            *self = ShadowSpec {
                none: true,
                ..ShadowSpec::default()
            };
            return;
        }
        if v.kind != cli::Kind::Object {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!("expected \"none\" or an object, found {}", v.kind),
            );
            return;
        }
        for m in &v.members {
            let mp = cli::join(path, &m.key);
            match m.key.as_str() {
                "color" => {
                    let mut l = LineSpec::default();
                    decode_line_color(&mut l, &m.value, &mp, d);
                    self.color = l.color;
                }
                "transparency" => {
                    let Some(t) = decoded::<f64>(&m.value, &mp, d) else {
                        continue;
                    };
                    if !(0.0..=100.0).contains(&t) {
                        refuse(
                            &m.value,
                            &mp,
                            d,
                            format!("transparency {}: want 0 to 100", V(t)),
                        );
                        continue;
                    }
                    self.transparency = Some(t);
                }
                "offset" => {
                    let Some(off) = decoded::<Vec<f64>>(&m.value, &mp, d) else {
                        continue;
                    };
                    if off.len() != 2 || !add_finite(&off) {
                        refuse(
                            &m.value,
                            &mp,
                            d,
                            "offset: want [dx, dy], two finite numbers".into(),
                        );
                        continue;
                    }
                    self.offset = off;
                }
                _ => unknown_field(m, &mp, &["color", "transparency", "offset"], d),
            }
        }
    }
}

/// decodeLineColor decodes one line colour value into l: a string
/// #RRGGBB stored in upper case, or an object {"hex": "#RRGGBB"}.
pub(crate) fn decode_line_color(
    l: &mut LineSpec,
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
) {
    match v.kind {
        cli::Kind::String => match vsdx_vsd::color(&v.str) {
            Some(upper) => l.color = upper,
            None => refuse(v, path, d, format!("color {} is not #RRGGBB", q(&v.str))),
        },
        cli::Kind::Object => {
            for m in &v.members {
                let mp = cli::join(path, &m.key);
                if m.key != "hex" {
                    unknown_field(m, &mp, &["hex"], d);
                    continue;
                }
                let Some(hex) = decoded::<String>(&m.value, &mp, d) else {
                    continue;
                };
                match vsdx_vsd::color(&hex) {
                    Some(upper) => l.color = upper,
                    None => refuse(&m.value, &mp, d, format!("hex {} is not #RRGGBB", q(&hex))),
                }
            }
            if v.get("hex").is_none() {
                missing_field(v, path, "hex", d);
            }
        }
        k => d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected a string or an object, found {k}"),
        ),
    }
}

impl ObjectAddSpec {
    /// DecodePlan implements cli.PlanDecoder for object.add.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[
                need("at"),
                may("as"),
                may("kind"),
                may("master"),
                may("geom"),
                may("box"),
                may("pin"),
                may("points"),
                may("closed"),
                may("paths"),
                may("name").xml(),
                may("html"),
                may("fill"),
                may("line"),
                may("from"),
                may("to"),
                may("from_glue"),
                may("to_glue"),
                may("shadow"),
                may("image"),
                may("crop"),
                may("text_block"),
                may("hyperlinks"),
                may("layers"),
            ],
            &mut |name, v, path, d| match name {
                "paths" => self.paths = decode_paths(v, path, d),
                "fill" => self.fill = own!(PaintSpec, v, path, d),
                "line" => self.line = own!(LineSpec, v, path, d),
                "shadow" => self.shadow = own!(ShadowSpec, v, path, d),
                "text_block" => self.text_block = own!(TextBlockSpec, v, path, d),
                "hyperlinks" => self.hyperlinks = decode_hyperlinks(v, path, d, true),
                "layers" => self.layers = decode_layer_members(v.into(), path, d),
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl ObjectSetSpec {
    /// DecodePlan implements cli.PlanDecoder for object.set.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[
                need("at"),
                may("box"),
                may("rot"),
                may("flip_h"),
                may("flip_v"),
                may("name").xml(),
                may("fill"),
                may("line"),
                may("from"),
                may("to"),
                may("from_glue"),
                may("to_glue"),
                may("shadow"),
                may("image"),
                may("crop"),
                may("text_block"),
                may("hyperlinks"),
                may("layers"),
            ],
            &mut |name, v, path, d| match name {
                "fill" => self.fill = own!(PaintSpec, v, path, d),
                "line" => self.line = own!(LineSpec, v, path, d),
                "shadow" => self.shadow = own!(ShadowSpec, v, path, d),
                "text_block" => self.text_block = own!(TextBlockSpec, v, path, d),
                "hyperlinks" => self.hyperlinks = decode_hyperlinks(v, path, d, false),
                "layers" => self.layers = decode_layer_members(v.into(), path, d),
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl TextSetSpec {
    /// DecodePlan implements cli.PlanDecoder for text.set.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), need("html"), may("delete")],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl PropAddSpec {
    /// DecodePlan implements cli.PlanDecoder for prop.add.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[
                need("at"),
                need("name"),
                may("label").xml(),
                need("type"),
                may("value").xml(),
                may("format").xml(),
            ],
            &mut |name, v, path, d| match name {
                "type" => {
                    let types = [
                        "string",
                        "number",
                        "boolean",
                        "date",
                        "duration",
                        "currency",
                        "fixed_list",
                        "variable_list",
                    ];
                    cli::decode_enum(d, v, path, &types, &mut self.type_);
                }
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl PropSetSpec {
    /// DecodePlan implements cli.PlanDecoder for prop.set.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), need("value").xml()],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl PageAddSpec {
    /// DecodePlan implements cli.PlanDecoder for page.add.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[
                need("name").xml(),
                may("as"),
                may("to"),
                may("position"),
                may("size"),
                may("orientation"),
                may("background"),
                may("background_page"),
            ],
            &mut |name, v, path, d| match name {
                "position" => {
                    cli::decode_enum(d, v, path, &["before", "after"], &mut self.position);
                }
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl PageRenameSpec {
    /// DecodePlan implements cli.PlanDecoder for page.rename.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[need("at"), need("name").xml()],
            &mut |name, v, path, d| {
                self.decode_field(name, v, path, d);
            },
        );
    }
}

impl PageSetSpec {
    /// DecodePlan implements cli.PlanDecoder for page.set.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        decode_members(
            v,
            path,
            d,
            &[
                need("at"),
                may("size"),
                may("orientation"),
                may("background"),
                may("background_page"),
                may("layers"),
            ],
            &mut |name, v, path, d| match name {
                "layers" => self.layers = decode_layers(v.into(), path, d),
                _ => {
                    self.decode_field(name, v, path, d);
                }
            },
        );
    }
}

impl TextBlockSpec {
    /// DecodePlan implements cli.PlanDecoder: an object {box, angle,
    /// valign, margins, background} with at least one member. box is four
    /// finite numbers (positive width and height are checked when it is
    /// written, as the box read shows is a no-op whatever its size), angle finite
    /// degrees; valign is top, middle or
    /// bottom; margins one number (all four sides) or four, each finite and
    /// 0 or more; background "none", #RRGGBB, or {hex, transparency} with
    /// transparency 0 to 100. A value out of range is an invalid_operation
    /// fault at the member; an unknown member, an empty object and any
    /// other form are invalid_plan faults.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        *self = TextBlockSpec::default();
        if v.kind != cli::Kind::Object {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!(
                    "expected an object {{box, angle, valign, margins, background}}, found {}",
                    v.kind
                ),
            );
            return;
        }
        if v.members.is_empty() {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                "text_block needs box, angle, valign, margins or background",
            );
            return;
        }
        for m in &v.members {
            let mp = cli::join(path, &m.key);
            match m.key.as_str() {
                "box" => {
                    let Some(b) = decoded::<Vec<f64>>(&m.value, &mp, d) else {
                        continue;
                    };
                    if b.len() != 4 || !add_finite(&b) {
                        refuse(
                            &m.value,
                            &mp,
                            d,
                            "box: want [x, y, width, height], finite".into(),
                        );
                        continue;
                    }
                    self.box_ = b;
                }
                "angle" => {
                    let Some(a) = decoded::<f64>(&m.value, &mp, d) else {
                        continue;
                    };
                    if !a.is_finite() {
                        refuse(
                            &m.value,
                            &mp,
                            d,
                            "angle: want a finite number of degrees".into(),
                        );
                        continue;
                    }
                    self.angle = Some(a);
                }
                "valign" => {
                    let Some(s) = decoded::<String>(&m.value, &mp, d) else {
                        continue;
                    };
                    if s != "top" && s != "middle" && s != "bottom" {
                        refuse(
                            &m.value,
                            &mp,
                            d,
                            format!("valign {}: want top, middle or bottom", q(&s)),
                        );
                        continue;
                    }
                    self.v_align = s;
                }
                "margins" => self.margins = decode_margins(&m.value, &mp, d).unwrap_or_default(),
                "background" => self.background = decode_text_bg(&m.value, &mp, d),
                _ => unknown_field(
                    m,
                    &mp,
                    &["box", "angle", "valign", "margins", "background"],
                    d,
                ),
            }
        }
    }
}

/// decodeMargins decodes text margins: one number for all four sides or
/// [left, top, right, bottom], each finite and 0 or more; nil after a
/// fault.
pub(crate) fn decode_margins(v: &cli::Value, path: &str, d: &mut cli::Decoder) -> Option<Vec<f64>> {
    let out = if v.kind == cli::Kind::Number {
        vec![decoded::<f64>(v, path, d)?; 4]
    } else {
        decoded::<Vec<f64>>(v, path, d)?
    };
    if out.len() != 4 || !add_finite(&out) || out.iter().any(|&x| x < 0.0) {
        refuse(
            v,
            path,
            d,
            "margins: want one number or [left, top, right, bottom], finite and 0 or more".into(),
        );
        return None;
    }
    Some(out)
}

/// decodeTextBg decodes a text background: "none", "#RRGGBB", or
/// {"hex", "transparency"}; nil after a fault.
pub(crate) fn decode_text_bg(
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
) -> Option<Rc<TextBgSpec>> {
    match v.kind {
        cli::Kind::String => {
            if v.str == "none" {
                return Some(Rc::new(TextBgSpec {
                    none: true,
                    ..TextBgSpec::default()
                }));
            }
            let Some(hex) = vsdx_vsd::color(&v.str) else {
                refuse(
                    v,
                    path,
                    d,
                    format!(
                        "background {}: want \"none\", #RRGGBB or {{hex, transparency}}",
                        q(&v.str)
                    ),
                );
                return None;
            };
            Some(Rc::new(TextBgSpec {
                hex,
                ..TextBgSpec::default()
            }))
        }
        cli::Kind::Object => {
            let mut bg = TextBgSpec::default();
            let n = d.errs().len();
            for m in &v.members {
                let mp = cli::join(path, &m.key);
                match m.key.as_str() {
                    "hex" => {
                        let Some(s) = decoded::<String>(&m.value, &mp, d) else {
                            continue;
                        };
                        match vsdx_vsd::color(&s) {
                            Some(hex) => bg.hex = hex,
                            None => {
                                refuse(&m.value, &mp, d, format!("hex {} is not #RRGGBB", q(&s)))
                            }
                        }
                    }
                    "transparency" => {
                        let Some(t) = decoded::<f64>(&m.value, &mp, d) else {
                            continue;
                        };
                        if !(0.0..=100.0).contains(&t) {
                            refuse(
                                &m.value,
                                &mp,
                                d,
                                format!("transparency {}: want 0 to 100", V(t)),
                            );
                            continue;
                        }
                        bg.transparency = Some(t);
                    }
                    _ => unknown_field(m, &mp, &["hex", "transparency"], d),
                }
            }
            if d.errs().len() > n {
                return None;
            }
            if bg.hex.is_empty() {
                missing_field(v, path, "hex", d);
                return None;
            }
            Some(Rc::new(bg))
        }
        k => {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!("expected \"none\", #RRGGBB or an object, found {k}"),
            );
            None
        }
    }
}

/// decodePaths decodes object.add's paths: a non-empty array of
/// objects {points, closed}, points required. A value of another form,
/// an unknown member and a missing points are invalid_plan faults; the
/// points themselves are checked by the path rules.
pub(crate) fn decode_paths(v: &cli::Value, path: &str, d: &mut cli::Decoder) -> Vec<PathSpec> {
    if v.kind != cli::Kind::Array || v.items.is_empty() {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            "expected a non-empty array of {points, closed}",
        );
        return Vec::new();
    }
    let mut out = Vec::with_capacity(v.items.len());
    for (i, item) in v.items.iter().enumerate() {
        let mut ps = PathSpec::default();
        decode_members(
            item,
            &cli::index(path, i as i64),
            d,
            &[need("points"), may("closed")],
            &mut |name, v, path, d| match name {
                "points" => d.value(v, path, &mut ps.points),
                _ => d.value(v, path, &mut ps.closed),
            },
        );
        out.push(ps);
    }
    out
}
