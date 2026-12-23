use crate::*;
use gostd::fmt::{q, v_f64};

/// The fields of a line every format has.
pub const LINE_FIELDS: [&str; 5] = ["width", "color", "dash", "begin", "end"];

/// A line as a plan writes it, before the format reads the values that are
/// its own: colour, dash, arrows and their sizes.
#[derive(Clone, Debug)]
pub enum PlanLine<'a> {
    /// "none": no line.
    None,
    /// The properties to set.
    Parts(LineParts<'a>),
}

/// The properties of a line a plan sets; one left out keeps its value.
#[derive(Clone, Debug, Default)]
pub struct LineParts<'a> {
    /// The width, 0 or more, in the plan's units.
    pub width: Option<f64>,
    pub color: Option<&'a Value>,
    pub dash: Option<&'a Value>,
    /// The end at `from`.
    pub begin: Option<LineEndParts<'a>>,
    /// The end at `to`.
    pub end: Option<LineEndParts<'a>>,
    /// The members of the fields the format adds.
    pub more: Vec<&'a Member>,
}

/// One end of a line. An arrow name alone, or "none", stands for
/// {"arrow": name}.
#[derive(Clone, Copy, Debug)]
pub struct LineEndParts<'a> {
    /// The value that names the arrow, "none" included.
    pub arrow: &'a Value,
    pub size: Option<&'a Value>,
}

impl Decoder {
    /// Decodes a line: "none", or an object of [`LINE_FIELDS`] and the
    /// fields of the format's own, more. None after a fault of the whole
    /// value; a fault in a field leaves that field out.
    pub fn line<'a>(&mut self, v: &'a Value, path: &str, more: &[&str]) -> Option<PlanLine<'a>> {
        match v.kind {
            Kind::String if v.str == "none" => return Some(PlanLine::None),
            Kind::String => {
                let msg = format!("line {}: want \"none\" or an object", q(&v.str));
                self.fail(CODE_INVALID_OPERATION, path, v, msg);
                return None;
            }
            Kind::Object => {}
            k => {
                let msg = format!("expected \"none\" or an object, found {k}");
                self.fail(CODE_INVALID_PLAN, path, v, msg);
                return None;
            }
        }
        let mut out = LineParts::default();
        for m in &v.members {
            let at = join(path, &m.key);
            match m.key.as_str() {
                "width" => {
                    let (mut w, faults) = (0.0, self.errs().len());
                    self.value(&m.value, &at, &mut w);
                    if self.errs().len() > faults {
                        continue;
                    }
                    if w < 0.0 {
                        let msg = format!("width {} is negative", v_f64(w));
                        self.fail(CODE_INVALID_OPERATION, &at, &*m.value, msg);
                        continue;
                    }
                    out.width = Some(w);
                }
                "color" => out.color = Some(&m.value),
                "dash" => out.dash = Some(&m.value),
                "begin" => out.begin = self.line_end(&m.value, &at),
                "end" => out.end = self.line_end(&m.value, &at),
                k if more.contains(&k) => out.more.push(m),
                _ => {
                    let hint = self.fields_hint(&m.key, &[&LINE_FIELDS[..], more].concat());
                    self.unknown_field(m, &at, hint);
                }
            }
        }
        Some(PlanLine::Parts(out))
    }

    /// Decodes one end of a line: an arrow name, "none", or {arrow, size}.
    pub fn line_end<'a>(&mut self, v: &'a Value, path: &str) -> Option<LineEndParts<'a>> {
        match v.kind {
            Kind::String => {
                return Some(LineEndParts {
                    arrow: v,
                    size: None,
                });
            }
            Kind::Object => {}
            k => {
                let msg = format!("expected \"none\", an arrow name or an object, found {k}");
                self.fail(CODE_INVALID_PLAN, path, v, msg);
                return None;
            }
        }
        let (mut arrow, mut size) = (None, None);
        for m in &v.members {
            let at = join(path, &m.key);
            match m.key.as_str() {
                "arrow" => {
                    if !self.want(&m.value, &at, Kind::String) {
                        return None;
                    }
                    arrow = Some(&*m.value);
                }
                "size" => size = Some(&*m.value),
                _ => {
                    let hint = self.fields_hint(&m.key, &["arrow", "size"]);
                    self.unknown_field(m, &at, hint);
                }
            }
        }
        let Some(arrow) = arrow else {
            self.missing_field(v, path, "arrow");
            return None;
        };
        Some(LineEndParts { arrow, size })
    }
}
