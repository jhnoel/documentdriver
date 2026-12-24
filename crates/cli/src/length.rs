use crate::*;
use gostd::fmt::q;

/// The units of a length and the EMU in one of each.
const UNITS: [(&str, f64); 4] = [
    ("pt", 12700.0),
    ("in", 914400.0),
    ("cm", 360000.0),
    ("mm", 36000.0),
];

/// How a length is written, for a message.
const FORMS: &str = "a number of points, or a number with its unit such as \"2cm\", \"20mm\", \"0.5in\" or \"12pt\"";

/// The points in a length written with its unit: `2cm`, `0.5 in`. None for
/// anything else, a number without a unit included.
pub fn length(text: &str) -> Option<f64> {
    length_in(text, UNITS[0].1)
}

/// The length text in a unit of so many EMU.
fn length_in(text: &str, unit: f64) -> Option<f64> {
    let text = text.trim().to_ascii_lowercase();
    let (number, emu) = UNITS
        .iter()
        .find_map(|(name, emu)| Some((text.strip_suffix(name)?.trim_end(), emu)))?;
    let digits = number.strip_prefix('-').unwrap_or(number);
    let plain = |c: u8| c.is_ascii_digit() || c == b'.';
    if !digits.starts_with(|c: char| c.is_ascii_digit()) || !digits.bytes().all(plain) {
        return None;
    }
    let n = number.parse::<f64>().ok()? * emu / unit;
    // An EMU is the smallest length a file holds: 1.1cm is 396000 of them.
    let n = if unit == 1.0 { n.round() } else { n };
    n.is_finite().then_some(n)
}

/// The EMU in the unit a plan's `units` names; points for any other.
pub(crate) fn unit_emu(name: &str) -> f64 {
    if name == "emu" {
        return 1.0;
    }
    let unit = UNITS.iter().find(|(n, _)| *n == name);
    unit.unwrap_or(&UNITS[0]).1
}

/// Reports whether a field of the type typ, as the reference names it,
/// holds lengths, and whether text can be nothing else in it.
fn holds_lengths(typ: &str) -> (bool, bool) {
    let mut words = typ.split(|c: char| !c.is_ascii_alphanumeric());
    let lengths = words.any(|w| w == "length" || w == "lengths");
    (
        lengths,
        !typ.contains(['|', '"']) && !typ.contains("string"),
    )
}

impl Decoder {
    /// Decodes a length to points: a number of them, or text with its unit.
    /// It is for a decoder of a format's own; a field whose type is named
    /// length needs none ([`Decoder::plain_length`]).
    pub fn length(&mut self, v: &Value, path: &str) -> Option<f64> {
        match v.kind {
            Kind::String => {
                let n = length(&v.str);
                if n.is_none() {
                    self.not_a_length(v, path);
                }
                n
            }
            _ if self.want(v, path, Kind::Number) => types::number(v, path, self),
            _ => None,
        }
    }

    /// Records that the text v is no length.
    fn not_a_length(&mut self, v: &Value, path: &str) {
        let message = format!("{} is not a length: write {FORMS}", q(&v.str));
        self.fail(CODE_INVALID_OPERATION, path, v, message);
    }

    /// The number of the plan's unit, of so many EMU, that the text v at
    /// path means when it is a value of a field of the type typ: None when
    /// it means none. The field's own decoder then reads a number, and says
    /// nothing of text that is refused here.
    pub(crate) fn plain_length(
        &mut self,
        v: &Value,
        path: &str,
        typ: &str,
        unit: f64,
    ) -> Option<Value> {
        let (lengths, only) = holds_lengths(typ);
        if !lengths || v.kind != Kind::String {
            return None;
        }
        if let Some(n) = length_in(&v.str, unit) {
            return Some(Value {
                kind: Kind::Number,
                num: n.to_string(),
                str: String::new(),
                ..v.clone()
            });
        }
        if only {
            self.not_a_length(v, path);
            self.refused.insert(path.to_string());
        }
        None
    }
}

/// Reports whether a list of the type typ is one to walk for lengths.
pub(crate) fn lists_lengths(typ: &str) -> bool {
    holds_lengths(typ).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn lengths() {
        for (text, want) in [
            ("12pt", Some(12.0)),
            ("0.5in", Some(36.0)),
            ("1 IN", Some(72.0)),
            ("-25.4mm", Some(-72.0)),
            ("2.54cm", Some(72.0)),
            ("2cm", Some(720000.0 / 12700.0)),
            ("12", None),
            ("pt", None),
            ("-pt", None),
            ("1e3pt", None),
            ("infpt", None),
            ("nanin", None),
            ("1.2.3cm", None),
            ("50%", None),
            ("12px", None),
            ("", None),
        ] {
            assert_eq!(length(text), want, "{text}");
        }
        assert!(length(&("9".repeat(400) + "cm")).is_none());
    }

    /// The numbers of a plan's box and width, or its faults.
    fn plan(units: &str, op: &str) -> String {
        let fields = |_: &str| {
            Some(vec![
                field_doc("box", "list of 4 lengths", ""),
                field_doc("width", "length", ""),
                field_doc("height", "length or auto|none", ""),
                field_doc("name", "string", ""),
            ])
        };
        let grammar = Grammar {
            settings: &[("units", &["pt", "in", "emu"])],
            aliases: &[],
            no_ops: &[],
            fields: &fields,
        };
        let text = format!(r#"{{"ops":[{{"op":"a.b",{op}}}],"units":"{units}"}}"#);
        let (env, mut d) = parse_plan(text.as_bytes(), &grammar);
        let env = env.unwrap();
        let width = env.ops[0].get("width");
        let mut n = 0.0;
        if let Some(v) = width {
            d.value(v, "ops[0].width", &mut n);
        }
        if !d.errs().is_empty() {
            return d.errs().to_string();
        }
        let shown = |v: &Rc<Value>| format!("{}{}", v.num, v.str);
        let list = env.ops[0]
            .get("box")
            .map_or(Vec::new(), |v| v.items.iter().map(shown).collect());
        let height = env.ops[0].get("height").map_or(String::new(), shown);
        let name = env.ops[0].get("name").map_or(String::new(), shown);
        format!("{n} {} {height} {name}", list.join(","))
    }

    #[test]
    fn fields_of_lengths() {
        for (units, op, want) in [
            (
                "pt",
                r#""width":"1in","box":["1in",2,"3pt",4]"#,
                "72 72,2,3,4  ",
            ),
            (
                "in",
                r#""width":"36pt","box":[1,"2.54cm",3,4]"#,
                "0.5 1,1,3,4  ",
            ),
            ("emu", r#""width":"2cm""#, "720000   "),
            (
                "pt",
                r#""width":7,"height":"auto","name":"2cm""#,
                "7  auto 2cm",
            ),
            ("pt", r#""height":"1in""#, "0  72 "),
        ] {
            assert_eq!(plan(units, op), want, "{units} {op}");
        }
        let refused = plan("pt", r#""width":"wide""#);
        assert!(refused.contains("\"wide\" is not a length"), "{refused}");
        assert_eq!(refused.matches("ops[0].width").count(), 1, "{refused}");
    }

    #[test]
    fn decodes_a_length() {
        let mut d = Decoder::new(b"");
        let v = |text: &str| parse_json(text.as_bytes()).unwrap();
        assert_eq!(d.length(&v("12.5"), "w"), Some(12.5));
        assert_eq!(d.length(&v("\"1in\""), "w"), Some(72.0));
        assert!(d.errs().is_empty());
        assert_eq!(d.length(&v("\"1 inch\""), "w"), None);
        assert_eq!(d.length(&v("[1]"), "w"), None);
        assert_eq!(d.errs().len(), 2);
    }
}
