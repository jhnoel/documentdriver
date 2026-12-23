use crate::*;
use docx_edit::w;
use docx_model::new_twips;
use ooxml_tree::Node;
use std::collections::HashMap;

/// scope is the element a style belongs to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Scope {
    #[default]
    Table = 0,
    Row = 1,
    Cell = 2,
}

use Scope::{Cell, Row, Table};

/// tableCSS writes css into bag, the element's w:tblPr, w:trPr or w:tcPr.
pub(crate) fn table_css(
    h: &ooxml_edit::Handle,
    bag: Node,
    sc: Scope,
    css: &str,
) -> std::result::Result<(), gostd::Error> {
    if css.is_empty() {
        return Ok(());
    }
    let decls = docx_html::declarations(css).map_err(|err| style_err(err.to_string()))?;
    let all: HashMap<&str, &str> = decls.iter().map(|d| (&d.name[..], &d.value[..])).collect();
    let w = CssWriter { h, bag, sc };
    // Declarations sorts by name, so the properties are written, and
    // errors found, in the same order for the same style.
    for d in &decls {
        w.decl(&d.name, &d.value, &all)?;
    }
    Ok(())
}

/// cssWriter writes one element's style.
pub(crate) struct CssWriter<'a> {
    pub(crate) h: &'a ooxml_edit::Handle,
    pub(crate) bag: Node,
    pub(crate) sc: Scope,
}

impl CssWriter<'_> {
    /// in refuses name unless the element is one of scopes.
    pub(crate) fn in_(
        &self,
        name: &str,
        scopes: &[Scope],
    ) -> std::result::Result<(), gostd::Error> {
        if !scopes.contains(&self.sc) {
            let sc = match self.sc {
                Table => "",
                Row => "row",
                Cell => "cell",
            };
            return Err(style_err(format!(
                "{name} is not a property of a table {sc}"
            )));
        }
        Ok(())
    }

    /// decl applies one CSS declaration to the current table, row or cell
    /// scope; a length or percentage is written in the form of the part's
    /// conformance class (model.NewTwips, model.FormatPercent).
    pub(crate) fn decl(
        &self,
        name: &str,
        v: &str,
        all: &HashMap<&str, &str>,
    ) -> std::result::Result<(), gostd::Error> {
        let other = |name: &str| all.get(name).copied().unwrap_or_default();
        match name {
            "width" => {
                self.in_(name, &[Table, Cell])?;
                self.width(if self.sc == Cell { "tcW" } else { "tblW" }, v)
            }
            "table-layout" => {
                self.in_(name, &[Table])?;
                let t = match v {
                    "fixed" => "fixed",
                    "auto" => "autofit",
                    _ => return Err(style_err("table-layout must be fixed or auto")),
                };
                self.attrs("tblLayout", &[("type", t)])
            }
            "margin-left" | "margin-right" => {
                self.in_(name, &[Table, Row])?;
                if name == "margin-right" {
                    return Ok(()); // written with margin-left
                }
                let jc = match (zero(v), zero(other("margin-right"))) {
                    ("auto", "auto") => "center",
                    ("auto", "0") => "right",
                    ("0", "auto") => "left",
                    _ => {
                        return Err(style_err(
                            "a table's margin-left and margin-right are its alignment: auto auto (center), auto 0 (right) or 0 auto (left)",
                        ));
                    }
                };
                self.attrs("jc", &[("val", jc)])
            }
            "background-color" => {
                self.in_(name, &[Table, Cell])?;
                let fill =
                    hex_color(v).ok_or_else(|| style_err("background-color must be #RRGGBB"))?;
                self.attrs(
                    "shd",
                    &[("val", "clear"), ("color", "auto"), ("fill", &fill)],
                )
            }
            "vertical-align" => {
                self.in_(name, &[Cell])?;
                let a = match v {
                    "top" => "top",
                    "middle" => "center",
                    "bottom" => "bottom",
                    _ => return Err(style_err("vertical-align must be top, middle or bottom")),
                };
                self.attrs("vAlign", &[("val", a)])
            }
            "height" => {
                self.in_(name, &[Row])?;
                let tw = points(name, v)?;
                self.attrs("trHeight", &[("val", &new_twips(self.bag, tw))])
            }
            "break-inside" => {
                self.in_(name, &[Row])?;
                if v != "avoid" {
                    return Err(style_err("break-inside must be avoid"));
                }
                self.ensure("cantSplit")?;
                Ok(())
            }
            "border-collapse" => {
                self.in_(name, &[Table, Row])?;
                if v != "separate" || other("border-spacing").is_empty() {
                    return Err(style_err(
                        "border-collapse is written only as separate, with border-spacing",
                    ));
                }
                Ok(())
            }
            "border-spacing" => {
                self.in_(name, &[Table, Row])?;
                if other("border-collapse") != "separate" {
                    return Err(style_err("border-spacing needs border-collapse:separate"));
                }
                let tw = points(name, v)?;
                self.attrs(
                    "tblCellSpacing",
                    &[("w", &new_twips(self.bag, tw)), ("type", "dxa")],
                )
            }
            "padding-top" | "padding-left" | "padding-bottom" | "padding-right" => {
                self.in_(name, &[Table, Cell])?;
                let tw = points(name, v)?;
                let side = name.strip_prefix("padding-").unwrap_or(name);
                self.side(
                    "tblCellMar",
                    "tcMar",
                    side,
                    &[("w", &new_twips(self.bag, tw)), ("type", "dxa")],
                )
            }
            "border-top" | "border-left" | "border-bottom" | "border-right" => {
                self.in_(name, &[Table, Cell])?;
                let b = border(name, v)?;
                let side = name.strip_prefix("border-").unwrap_or(name);
                self.side(
                    "tblBorders",
                    "tcBorders",
                    side,
                    &[
                        ("val", b.val),
                        ("sz", &b.sz),
                        ("space", "0"),
                        ("color", &b.color),
                    ],
                )
            }
            _ => Err(style_err(format!(
                "{name} is not a table property docx stores ({})",
                cli::spell("docx", "help html")
            ))),
        }
    }

    /// width writes a preferred width: auto, a percentage or points, a
    /// percentage or a length (auto's zero too) in the form of the part's
    /// conformance class (model.FormatPercent, model.NewTwips: Strict a
    /// percentage, a universal measure in points; Transitional fiftieths,
    /// twips).
    pub(crate) fn width(&self, tag: &str, v: &str) -> std::result::Result<(), gostd::Error> {
        if v == "auto" {
            return self.attrs(tag, &[("w", &new_twips(self.bag, 0)), ("type", "auto")]);
        }
        if let Some(p) = v.strip_suffix('%') {
            let Some(f) = number(p).filter(|&f| f > 0.0 && f <= 100.0) else {
                return Err(style_err(
                    "a percentage width must be more than 0 and at most 100",
                ));
            };
            let pct = docx_model::format_percent("", false, docx_model::is_strict(self.bag), f);
            return self.attrs(tag, &[("w", &pct), ("type", "pct")]);
        }
        let tw = points("width", v)?;
        self.attrs(tag, &[("w", &new_twips(self.bag, tw)), ("type", "dxa")])
    }

    /// side writes one side's attributes in the table's or the cell's
    /// container of sides, left and right named as the part's conformance
    /// class spells them (model.Side: start and end in a Strict part).
    pub(crate) fn side(
        &self,
        table_tag: &str,
        cell_tag: &str,
        side: &str,
        kv: &[(&str, &str)],
    ) -> std::result::Result<(), gostd::Error> {
        let c = self.ensure(if self.sc == Cell { cell_tag } else { table_tag })?;
        let e = self
            .h
            .ensure_in(c, &w(docx_model::side(self.bag, side).to_string()))?;
        set_attrs(self.h, e, kv)
    }

    /// attrs ensures the property tag and sets its attributes.
    pub(crate) fn attrs(
        &self,
        tag: &str,
        kv: &[(&str, &str)],
    ) -> std::result::Result<(), gostd::Error> {
        let e = self.ensure(tag)?;
        set_attrs(self.h, e, kv)
    }

    /// ensure returns the property tag, created where it belongs.
    pub(crate) fn ensure(&self, tag: &str) -> std::result::Result<Node, gostd::Error> {
        if self.sc == Row {
            return ensure_row(self.h, self.bag, tag);
        }
        self.h.ensure_in(self.bag, &w(tag.to_string()))
    }
}

/// setAttrs sets attribute pairs kv on element e, returning the first error.
pub(crate) fn set_attrs(
    h: &ooxml_edit::Handle,
    e: Node,
    kv: &[(&str, &str)],
) -> std::result::Result<(), gostd::Error> {
    for (local, v) in kv {
        h.set_node_attr(e, &wq(e, local), v)?;
    }
    Ok(())
}

/// RowPropertyOrder is the order Word writes row properties in: CT_TrPrBase
/// is a repeated choice, which fixes no order (the table operations write
/// them in the same order).
pub static ROW_PROPERTY_ORDER: &[&str] = &[
    "cnfStyle",
    "divId",
    "gridBefore",
    "gridAfter",
    "wBefore",
    "wAfter",
    "cantSplit",
    "trHeight",
    "tblHeader",
    "tblCellSpacing",
    "jc",
    "hidden",
    "ins",
    "del",
    "trPrChange",
];

/// ensureRow returns w:trPr's child w:tag, placing a new one before the
/// first child RowPropertyOrder puts after it.
pub(crate) fn ensure_row(
    h: &ooxml_edit::Handle,
    tr_pr: Node,
    tag: &str,
) -> std::result::Result<Node, gostd::Error> {
    // None, a name the order does not list, sorts before every place.
    let rank = |local: &str| ROW_PROPERTY_ORDER.iter().position(|&n| n == local);
    let own = rank(tag);
    let mut before = None;
    for c in tr_pr.elements_seq() {
        if c.local() == tag {
            return Ok(c);
        }
        if before.is_none() && rank(c.local()) > own {
            before = Some(c);
        }
    }
    let e = parse_one(h, tr_pr, &format!("<w:{tag}/>"))?;
    h.place_at(tr_pr, e, before)?;
    Ok(e)
}

/// zero spells a zero margin one way ("0" or "0pt").
pub(crate) fn zero(v: &str) -> &str {
    if v == "0pt" { "0" } else { v }
}

/// number parses a finite, non-negative decimal.
pub(crate) fn number(s: &str) -> Option<f64> {
    gostd::strconv::parse_float(s, 64)
        .ok()
        .filter(|f| f.is_finite() && *f >= 0.0)
}

/// points converts a length in points to whole twips.
pub(crate) fn points(name: &str, v: &str) -> std::result::Result<i64, gostd::Error> {
    match v.strip_suffix("pt").and_then(number) {
        Some(f) if f * 20.0 <= f64::from(i32::MAX) => Ok((f * 20.0).round() as i64),
        _ => Err(style_err(format!(
            "{name} must be a length in points (for example 12pt)"
        ))),
    }
}

/// hexColor reads #RRGGBB as RRGGBB.
pub(crate) fn hex_color(v: &str) -> Option<String> {
    let hex = v.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_ascii_uppercase())
}

/// borderStyles maps the border styles read writes to w:val.
pub(crate) const BORDER_STYLES: &[(&str, &str)] = &[
    ("none", "nil"),
    ("solid", "single"),
    ("double", "double"),
    ("dotted", "dotted"),
    ("dashed", "dashed"),
];

/// Border is a border's w:val, w:sz (eighths of a point) and w:color.
pub(crate) struct Border {
    pub(crate) val: &'static str,
    pub(crate) sz: String,
    pub(crate) color: String,
}

/// border reads "<width>pt <style> <color>" (color #RRGGBB or
/// currentColor) as w:val, w:sz (eighths of a point) and w:color.
pub(crate) fn border(name: &str, v: &str) -> std::result::Result<Border, gostd::Error> {
    let [width, style, color] = gostd::strings::fields(v)[..] else {
        return Err(style_err(format!(
            "{name} must be <width>pt <style> <color>, as read writes it"
        )));
    };
    let Some(pt) = width
        .strip_suffix("pt")
        .and_then(number)
        .filter(|&pt| pt <= 1000.0)
    else {
        return Err(style_err(format!(
            "{name} width must be a length in points (for example 0.5pt)"
        )));
    };
    let Some(&(_, val)) = BORDER_STYLES.iter().find(|(s, _)| *s == style) else {
        return Err(style_err(format!(
            "{name} style must be none, solid, double, dotted or dashed"
        )));
    };
    let color = match color {
        "currentColor" => "auto".into(),
        c => hex_color(c)
            .ok_or_else(|| style_err(format!("{name} color must be #RRGGBB or currentColor")))?,
    };
    let sz = ((pt * 8.0).round() as i64).to_string(); // w:sz is in eighths of a point
    Ok(Border { val, sz, color })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_in_points() {
        for (v, want) in [
            ("12pt", Some(240)),
            ("0pt", Some(0)),
            ("0.025pt", Some(1)),
            ("5.4pt", Some(108)),
            ("107374182.35pt", Some(2147483647)),
            ("1e1pt", Some(200)),
        ] {
            assert_eq!(points("height", v).ok(), want, "{v}");
        }
        for v in [
            "",
            "pt",
            "12",
            "12px",
            "-1pt",
            "NaNpt",
            "Infpt",
            "107374182.4pt",
            "1 pt",
        ] {
            let err = points("height", v).unwrap_err();
            assert_eq!(
                err.to_string(),
                "style: height must be a length in points (for example 12pt)",
                "{v}"
            );
        }
    }

    #[test]
    fn hex_colors() {
        assert_eq!(hex_color("#00ffaB").as_deref(), Some("00FFAB"));
        for v in ["", "00ffab", "#00ffa", "#00ffabc", "#00ffag", "#é0000"] {
            assert_eq!(hex_color(v), None, "{v}");
        }
    }

    #[test]
    fn borders() {
        let b = border("border-top", " 0.5pt  solid #00ff00 ").unwrap();
        assert_eq!((b.val, &b.sz[..], &b.color[..]), ("single", "4", "00FF00"));
        let b = border("border-top", "0pt none currentColor").unwrap();
        assert_eq!((b.val, &b.sz[..], &b.color[..]), ("nil", "0", "auto"));
        for (v, want) in [
            (
                "1pt solid",
                "border-top must be <width>pt <style> <color>, as read writes it",
            ),
            (
                "1000.1pt groove red",
                "border-top width must be a length in points (for example 0.5pt)",
            ),
            (
                "1pt groove red",
                "border-top style must be none, solid, double, dotted or dashed",
            ),
            (
                "1pt solid red",
                "border-top color must be #RRGGBB or currentColor",
            ),
        ] {
            assert_eq!(
                border("border-top", v).err().unwrap().to_string(),
                format!("style: {want}")
            );
        }
    }
}
