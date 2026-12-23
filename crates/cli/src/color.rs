use crate::*;
use gostd::fmt::q;

/// The forms of a colour a plan takes, for messages and help.
pub const COLOR_FORMS: &str = "#RRGGBB, RRGGBB or #RGB";

/// Returns the one shown form of a colour, "#RRGGBB" in upper case, of any
/// form that can mean one: six hex digits in either case with or without
/// the #, or # and three digits, each of which stands for two. None for
/// any other text.
pub fn hex_color(s: &str) -> Option<String> {
    let digits = s.strip_prefix('#').unwrap_or(s);
    if !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits = match digits.len() {
        6 => digits.to_string(),
        3 if s.len() == 4 => digits.chars().flat_map(|c| [c, c]).collect(),
        _ => return None,
    };
    Some(format!("#{}", digits.to_ascii_uppercase()))
}

/// Rgb is a plan field that holds a plain colour: a string, or
/// {"hex": string}, held as [`hex_color`] writes it; "" when left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct Rgb(pub String);

impl Rgb {
    /// Its digits alone, RRGGBB, as OOXML stores them.
    pub fn digits(&self) -> &str {
        self.0.trim_start_matches('#')
    }

    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "string".into()
    }

    /// Decodes either form.
    pub fn decode_plan(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        if let Some(c) = d.color(v, path) {
            self.0 = c;
        }
    }

    /// Its wire form: the string.
    pub fn encode_plan(&self) -> Option<Encoded> {
        Some(Encoded::String(self.0.clone()))
    }
}

impl Decoder {
    /// Decodes a colour written as a string, as [`hex_color`] reads it.
    /// Text that is no colour is an invalid_operation fault, and another
    /// kind of value an invalid_plan one.
    pub fn hex_color(&mut self, v: &Value, path: &str) -> Option<String> {
        if !self.want(v, path, Kind::String) {
            return None;
        }
        let c = hex_color(&v.str);
        if c.is_none() {
            let msg = format!("{} is not a colour: want {COLOR_FORMS}", q(&v.str));
            self.fail(CODE_INVALID_OPERATION, path, v, msg);
        }
        c
    }

    /// Decodes a colour where a format can say no more than RGB: a string,
    /// or {"hex": string}.
    pub fn color(&mut self, v: &Value, path: &str) -> Option<String> {
        if v.kind == Kind::String {
            return self.hex_color(v, path);
        }
        if v.kind != Kind::Object {
            let msg = format!("expected a colour, {COLOR_FORMS}, found {}", v.kind);
            self.fail(CODE_INVALID_PLAN, path, v, msg);
            return None;
        }
        let (mut out, mut known) = (None, true);
        for m in &v.members {
            let at = join(path, &m.key);
            if m.key == "hex" {
                out = self.hex_color(&m.value, &at);
            } else {
                known = false;
                let hint = self.fields_hint(&m.key, &["hex"]);
                self.unknown_field(m, &at, hint);
            }
        }
        if v.get("hex").is_none() {
            self.missing_field(v, path, "hex");
        }
        out.filter(|_| known)
    }

    /// Records that object v at path lacks the field name.
    pub fn missing_field(&mut self, v: &Value, path: &str, name: &str) {
        let msg = format!("missing field {}", q(name));
        self.fail(CODE_INVALID_PLAN, &join(path, name), v, msg);
    }
}
