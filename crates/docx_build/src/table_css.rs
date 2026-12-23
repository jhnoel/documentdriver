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
    let to = Some((h, bag));
    match (CssWriter { to, sc }).style(css, true).pop() {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// CheckTableCSS is every refusal of css as the style of a table, row or
/// cell element tag (table, tr, td or th): one for each property.
pub fn check_table_css(tag: &str, css: &str) -> Vec<gostd::Error> {
    let sc = match tag {
        "table" => Table,
        "tr" => Row,
        _ => Cell,
    };
    CssWriter { to: None, sc }.style(css, false)
}

/// cssWriter writes one element's style; without a handle and the
/// element's properties it only checks it.
pub(crate) struct CssWriter<'a> {
    pub(crate) to: Option<(&'a ooxml_edit::Handle, Node)>,
    pub(crate) sc: Scope,
}

/// cssDecls are a style's declarations by property: the value and the
/// place in the style.
pub(crate) struct CssDecls<'a> {
    value: HashMap<&'a str, &'a str>,
    place: HashMap<String, usize>,
}

impl CssDecls<'_> {
    /// value of property name, "" when the style has none.
    fn value(&self, name: &str) -> &str {
        self.value.get(name).copied().unwrap_or_default()
    }

    /// overrides reports whether the style gives property a after property
    /// b, so that a holds where both speak.
    fn overrides(&self, a: &str, b: &str) -> bool {
        self.value.contains_key(a) && self.place.get(a) > self.place.get(b)
    }
}

/// sides are the sides border and padding name, in the order the CSS
/// shorthand gives four values.
pub(crate) const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// textAligns are the values text-align takes, as on a paragraph.
pub(crate) const TEXT_ALIGNS: [&str; 4] = ["left", "center", "right", "justify"];

/// eachSide calls set for each side property name gives (family is border
/// or padding; name is it, for the four sides, or one side of it), with
/// the side's place in sides, but not for a side another property of the
/// style gives later.
fn each_side(
    family: &str,
    name: &str,
    all: &CssDecls,
    mut set: impl FnMut(usize, &str) -> std::result::Result<(), gostd::Error>,
) -> std::result::Result<(), gostd::Error> {
    for (i, side) in SIDES.into_iter().enumerate() {
        let one = format!("{family}-{side}");
        let given = if name == family {
            !all.overrides(&one, family)
        } else {
            name == one && !all.overrides(family, &one)
        };
        if given {
            set(i, side)?;
        }
    }
    Ok(())
}

impl CssWriter<'_> {
    /// bag is the element's properties, when there are any to write to.
    fn bag(&self) -> Option<Node> {
        self.to.map(|(_, bag)| bag)
    }

    /// style applies css and returns its refusals, or with first the first.
    pub(crate) fn style(&self, css: &str, first: bool) -> Vec<gostd::Error> {
        let decls = match docx_html::declarations(css) {
            Ok(decls) => decls,
            Err(err) => return vec![style_err(err.to_string())],
        };
        let name = |part: &str| ascii::lower(part.split(':').next().unwrap_or_default().trim());
        let all = CssDecls {
            value: decls.iter().map(|d| (&d.name[..], &d.value[..])).collect(),
            place: css.split(';').map(name).zip(0..).collect(),
        };
        // Declarations sorts by name, so the properties are written, and
        // errors found, in the same order for the same style.
        let errs = decls
            .iter()
            .filter_map(|d| self.decl(&d.name, &d.value, &all).err());
        errs.take(if first { 1 } else { usize::MAX }).collect()
    }

    /// in refuses name unless the element is one of scopes.
    pub(crate) fn in_(
        &self,
        name: &str,
        scopes: &[Scope],
    ) -> std::result::Result<(), gostd::Error> {
        if !scopes.contains(&self.sc) {
            return Err(refused_property(name, self.sc));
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
        all: &CssDecls,
    ) -> std::result::Result<(), gostd::Error> {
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
                let jc = match (zero(v), zero(all.value("margin-right"))) {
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
                let fill = hex_color(v).ok_or_else(|| {
                    style_err(format!("background-color must be #RRGGBB, not {v}"))
                })?;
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
                self.attrs("trHeight", &[("val", &new_twips(self.bag(), tw))])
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
                if v != "collapse" && (v != "separate" || all.value("border-spacing").is_empty()) {
                    return Err(style_err(
                        "border-collapse must be collapse, or separate with border-spacing",
                    ));
                }
                Ok(()) // collapse is what Word does; separate is written with border-spacing
            }
            "border-spacing" => {
                self.in_(name, &[Table, Row])?;
                if all.value("border-collapse") != "separate" {
                    return Err(style_err("border-spacing needs border-collapse:separate"));
                }
                let tw = points(name, v)?;
                self.attrs(
                    "tblCellSpacing",
                    &[("w", &new_twips(self.bag(), tw)), ("type", "dxa")],
                )
            }
            "padding" | "padding-top" | "padding-left" | "padding-bottom" | "padding-right" => {
                self.in_(name, &[Table, Cell])?;
                self.padding(name, v, all)
            }
            "border" | "border-top" | "border-left" | "border-bottom" | "border-right" => {
                self.in_(name, &[Table, Cell])?;
                let b = border(name, v)?;
                let mut kv = vec![("val", b.val)];
                kv.extend(b.color.as_deref().map(|c| ("color", c)));
                kv.extend(b.sz.as_deref().map(|sz| ("sz", sz)));
                each_side("border", name, all, |_, side| {
                    self.side("tblBorders", "tcBorders", side, &kv)
                })
            }
            "text-align" => {
                self.in_(name, &[Cell])?;
                if !TEXT_ALIGNS.contains(&v) {
                    return Err(style_err(
                        "text-align must be left, center, right or justify",
                    ));
                }
                Ok(()) // the cell's paragraphs carry it (collect)
            }
            _ => Err(refused_property(name, self.sc)),
        }
    }

    /// padding writes the lengths of padding (one to four, as CSS assigns
    /// them to the sides) or of one side.
    fn padding(
        &self,
        name: &str,
        v: &str,
        all: &CssDecls,
    ) -> std::result::Result<(), gostd::Error> {
        let parts = match name {
            "padding" => gostd::strings::fields(v),
            _ => vec![v],
        };
        let from = match parts.len() {
            1 => [0, 0, 0, 0],
            2 => [0, 1, 0, 1],
            3 => [0, 1, 2, 1],
            4 => [0, 1, 2, 3],
            _ => {
                return Err(style_err(
                    "padding takes one to four lengths (for example 4pt 8pt)",
                ));
            }
        };
        let tw = parts.iter().map(|p| points(name, p));
        let tw = tw.collect::<std::result::Result<Vec<_>, _>>()?;
        each_side("padding", name, all, |i, side| {
            let w = new_twips(self.bag(), tw[from[i]]);
            self.side("tblCellMar", "tcMar", side, &[("w", &w), ("type", "dxa")])
        })
    }

    /// width writes a preferred width: auto, a percentage or points, a
    /// percentage or a length (auto's zero too) in the form of the part's
    /// conformance class (model.FormatPercent, model.NewTwips: Strict a
    /// percentage, a universal measure in points; Transitional fiftieths,
    /// twips).
    pub(crate) fn width(&self, tag: &str, v: &str) -> std::result::Result<(), gostd::Error> {
        if v == "auto" {
            return self.attrs(tag, &[("w", &new_twips(self.bag(), 0)), ("type", "auto")]);
        }
        if let Some(p) = v.strip_suffix('%') {
            let Some(f) = number(p).filter(|&f| f > 0.0 && f <= 100.0) else {
                return Err(style_err(
                    "a percentage width must be more than 0 and at most 100",
                ));
            };
            let pct = docx_model::format_percent("", false, docx_model::is_strict(self.bag()), f);
            return self.attrs(tag, &[("w", &pct), ("type", "pct")]);
        }
        let tw = points("width", v)?;
        self.attrs(tag, &[("w", &new_twips(self.bag(), tw)), ("type", "dxa")])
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
        let Some((h, bag)) = self.to else {
            return Ok(());
        };
        let Some(c) = self.ensure(if self.sc == Cell { cell_tag } else { table_tag })? else {
            return Ok(());
        };
        let e = h.ensure_in(c, &w(docx_model::side(bag, side).to_string()))?;
        set_attrs(h, e, kv)
    }

    /// attrs ensures the property tag and sets its attributes.
    pub(crate) fn attrs(
        &self,
        tag: &str,
        kv: &[(&str, &str)],
    ) -> std::result::Result<(), gostd::Error> {
        match (self.to, self.ensure(tag)?) {
            (Some((h, _)), Some(e)) => set_attrs(h, e, kv),
            _ => Ok(()),
        }
    }

    /// ensure returns the property tag, created where it belongs (none
    /// without a handle).
    pub(crate) fn ensure(&self, tag: &str) -> std::result::Result<Option<Node>, gostd::Error> {
        let Some((h, bag)) = self.to else {
            return Ok(None);
        };
        if self.sc == Row {
            return ensure_row(h, bag, tag).map(Some);
        }
        h.ensure_in(bag, &w(tag.to_string())).map(Some)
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

/// cssPoints reads a CSS length in pt or px (0.75 points), or a bare 0,
/// as points.
fn css_points(v: &str) -> Option<f64> {
    if v == "0" {
        return Some(0.0);
    }
    if let Some(px) = v.strip_suffix("px") {
        return number(px).map(|f| f * 0.75);
    }
    v.strip_suffix("pt").and_then(number)
}

/// points converts a length to whole twips.
pub(crate) fn points(name: &str, v: &str) -> std::result::Result<i64, gostd::Error> {
    match css_points(v) {
        Some(f) if f * 20.0 <= f64::from(i32::MAX) => Ok((f * 20.0).round() as i64),
        _ => Err(style_err(format!(
            "{name} must be a length in pt or px (for example 12pt), not {v}"
        ))),
    }
}

/// hexColor reads #RRGGBB, #RGB or RRGGBB as RRGGBB.
pub(crate) fn hex_color(v: &str) -> Option<String> {
    let hex = v.strip_prefix('#').or((v.len() == 6).then_some(v))?;
    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let hex = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 => hex.to_string(),
        _ => return None,
    };
    Some(hex.to_ascii_uppercase())
}

/// borderStyles maps the border styles read writes to w:val.
pub(crate) const BORDER_STYLES: &[(&str, &str)] = &[
    ("none", "nil"),
    ("solid", "single"),
    ("double", "double"),
    ("dotted", "dotted"),
    ("dashed", "dashed"),
];

/// Border is a border's w:val, and its w:color and w:sz (eighths of a
/// point) when it has them.
pub(crate) struct Border {
    pub(crate) val: &'static str,
    pub(crate) color: Option<String>,
    pub(crate) sz: Option<String>,
}

/// border reads a border's width, style and color, in any order, as the
/// attributes table.format and cell.format write: w:val, w:color and w:sz
/// (eighths of a point). Without a color it is the automatic one
/// (currentColor); none or 0 alone is no border.
pub(crate) fn border(name: &str, v: &str) -> std::result::Result<Border, gostd::Error> {
    let form = |why: String| {
        style_err(format!(
            "{name} must be <width>pt <style> <color> (for example 0.5pt solid #000000), the style none, solid, double, dotted or dashed and the color #RRGGBB or currentColor: {why}"
        ))
    };
    let (mut width, mut val, mut color) = (None, None, None);
    let parts = gostd::strings::fields(v);
    for p in &parts {
        let hex = if p.eq_ignore_ascii_case("currentColor") {
            Some("auto".to_string())
        } else {
            hex_color(p)
        };
        let style = BORDER_STYLES
            .iter()
            .find(|(s, _)| p.eq_ignore_ascii_case(s));
        let pt = css_points(p).filter(|&pt| pt <= 1000.0);
        match (hex, style, pt) {
            (Some(hex), _, _) if color.is_none() => color = Some(hex),
            (_, Some(&(_, style)), _) if val.is_none() => val = Some(style),
            (_, _, Some(pt)) if width.is_none() => width = Some(pt),
            _ => return Err(form(format!("{p} does not fit"))),
        }
    }
    if val.is_none() && width == Some(0.0) && parts.len() == 1 {
        (val, width) = (Some("nil"), None);
    }
    let Some(val) = val else {
        return Err(form("it has no style".into()));
    };
    if val != "nil" {
        if width.is_none() {
            return Err(form("it has no width".into()));
        }
        color.get_or_insert_with(|| "auto".into());
    }
    let mut sz = None;
    if let Some(pt) = width {
        // w:sz is in eighths of a point, which read shows as they are.
        let n = (pt * 8.0).round();
        if (pt * 8.0 - n).abs() > 1e-9 {
            return Err(style_err(format!(
                "{name} width must be 0.25 to 12 points in quarter points, not {}",
                parts.join(" ")
            )));
        }
        sz = Some((n as i64).to_string());
    }
    Ok(Border { val, color, sz })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        for (v, want) in [
            ("12pt", Some(240)),
            ("0pt", Some(0)),
            ("0", Some(0)),
            ("12px", Some(180)),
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
            "px",
            "12",
            "1em",
            "-1pt",
            "NaNpt",
            "Infpt",
            "107374182.4pt",
            "1 pt",
        ] {
            let err = points("height", v).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("style: height must be a length in pt or px (for example 12pt), not {v}")
            );
        }
    }

    #[test]
    fn hex_colors() {
        assert_eq!(hex_color("#00ffaB").as_deref(), Some("00FFAB"));
        assert_eq!(hex_color("#0fb").as_deref(), Some("00FFBB"));
        assert_eq!(hex_color("00ffaB").as_deref(), Some("00FFAB"));
        for v in ["", "#", "fff", "#00ffa", "#00ffabc", "#00ffag", "#é0000"] {
            assert_eq!(hex_color(v), None, "{v}");
        }
    }

    #[test]
    fn borders() {
        for (v, want) in [
            (
                " 0.5pt  solid #00ff00 ",
                ("single", Some("00FF00"), Some("4")),
            ),
            ("0pt none currentColor", ("nil", Some("auto"), Some("0"))),
            ("Double 1px", ("double", Some("auto"), Some("6"))),
            ("none", ("nil", None, None)),
            ("0", ("nil", None, None)),
            ("0.125pt dotted #000", ("dotted", Some("000000"), Some("1"))),
        ] {
            let b = border("border-top", v).unwrap();
            assert_eq!((b.val, b.color.as_deref(), b.sz.as_deref()), want, "{v}");
        }
        for (v, want) in [
            ("1pt", "it has no style"),
            ("solid", "it has no width"),
            ("1000.1pt solid", "1000.1pt does not fit"),
            ("1pt groove red", "groove does not fit"),
            ("1pt solid red", "red does not fit"),
            ("1pt 2pt solid", "2pt does not fit"),
        ] {
            let err = border("border-top", v).err().unwrap().to_string();
            assert!(
                err.starts_with("style: border-top must be <width>pt <style> <color> (")
                    && err.ends_with(&format!(": {want}")),
                "{err}"
            );
        }
        assert_eq!(
            border("border", "0.3pt solid").err().unwrap().to_string(),
            "style: border width must be 0.25 to 12 points in quarter points, not 0.3pt solid"
        );
    }
}
