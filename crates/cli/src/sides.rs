use crate::*;

/// The names of the four sides, in the order results show them.
pub const SIDES: [&str; 4] = ["left", "top", "right", "bottom"];

/// Sides is a plan field with a value for each side of a box: an object
/// with any of the four, or one number for all. A side left out keeps its
/// value.
#[derive(Clone, Copy, Debug, Default, PartialEq, godrive::Plan)]
pub struct Sides {
    pub left: Option<f64>,
    pub top: Option<f64>,
    pub right: Option<f64>,
    pub bottom: Option<f64>,
}

impl Sides {
    /// The sides given, in the order of [`SIDES`].
    pub fn given(&self) -> [Option<f64>; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    /// The four values once the sides given are set over those now held, in
    /// the order of [`SIDES`].
    pub fn over(&self, now: [f64; 4]) -> [f64; 4] {
        let given = self.given();
        std::array::from_fn(|i| given[i].unwrap_or(now[i]))
    }

    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "number or object".into()
    }

    /// Its fields in help.
    pub fn help_object(&self) -> ObjectHelp {
        ObjectHelp {
            name: "Sides",
            fields: SIDES
                .map(|s| field_doc(s, "number", &format!("The {s} side.")))
                .to_vec(),
            forms: &[],
        }
    }

    /// Decodes either form. An object that names no side is an
    /// invalid_plan fault.
    pub fn decode_plan(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        *self = Sides::default();
        match v.kind {
            Kind::Number => {
                if let Some(n) = types::number(v, path, d) {
                    *self = Sides {
                        left: Some(n),
                        top: Some(n),
                        right: Some(n),
                        bottom: Some(n),
                    };
                }
            }
            Kind::Object if v.members.is_empty() => {
                let msg = format!("give at least one of {}", SIDES.join(", "));
                d.fail(CODE_INVALID_PLAN, path, v, msg);
            }
            Kind::Object => {
                for m in &v.members {
                    let at = join(path, &m.key);
                    let side = match m.key.as_str() {
                        "left" => &mut self.left,
                        "top" => &mut self.top,
                        "right" => &mut self.right,
                        "bottom" => &mut self.bottom,
                        _ => {
                            d.unknown_field(m, &at, &SIDES);
                            continue;
                        }
                    };
                    let mut n = 0.0;
                    let faults = d.errs().len();
                    d.value(&m.value, &at, &mut n);
                    if d.errs().len() == faults {
                        *side = Some(n);
                    }
                }
            }
            k => {
                let msg = format!(
                    "expected a number for all four sides or an object of {}, found {k}",
                    SIDES.join(", ")
                );
                d.fail(CODE_INVALID_PLAN, path, v, msg);
            }
        }
    }
}

/// Insets are Sides that are lengths: each may be written with its unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, godrive::Plan)]
pub struct Insets {
    #[tag(json = "-")]
    pub sides: Sides,
}

impl Insets {
    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "length or object".into()
    }

    /// Its fields in help.
    pub fn help_object(&self) -> ObjectHelp {
        ObjectHelp {
            name: "Insets",
            fields: SIDES
                .map(|s| field_doc(s, "length", &format!("The {s} side.")))
                .to_vec(),
            forms: &[],
        }
    }

    /// Decodes either form, as [`Sides`] does.
    pub fn decode_plan(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        self.sides.decode_plan(v, path, d);
    }
}

/// SidesShown is the form results show: all four sides, each as T writes
/// itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidesShown<T>(pub [T; 4]);

impl<T: gostd::json::ToJson> gostd::json::ToJson for SidesShown<T> {
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        e.object(|o| {
            for (name, v) in SIDES.iter().zip(&self.0) {
                o.field(name, v);
            }
        });
    }
}
