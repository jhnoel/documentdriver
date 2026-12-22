use crate::*;
use gostd::{Result, strconv, strings};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// StyleTable is the styles part's lists as stored: custom number
/// formats by id, and the bytes of each <font>, <fill> and cellXfs <xf>
/// element in order (their index is their id).
pub type StyleTable = xlsx_cellfmt::Lists;

/// StylePlan is what to append for one request: XF is the resulting
/// cellXfs index (an existing entry, or len(XFs) when NewXF is set);
/// NewNumFmt, NewFont, NewFill, NewBorder and NewXF are whole elements to append
/// ("" for none), written unprefixed with attributes in schema order.
/// A new font or fill gets the next index of its list, which NewXF uses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StylePlan {
    pub xf: i64,
    pub new_num_fmt: String,
    pub new_font: String,
    pub new_fill: String,
    pub new_border: String,
    pub new_xf: String,
}

/// NumFmtOf returns cellXfs entry xf's numFmtId and its code (custom from
/// t.NumFmts, built-in from numfmt.BuiltIn); ok false when xf is out of
/// range, the xf has no parseable numFmtId (0 is General), or the code is
/// unknown.
pub fn num_fmt_of(t: &StyleTable, xf: i64) -> Option<(i64, String)> {
    let e = parse_style(xf_at(t, xf)?).ok()?;
    let id = strconv::atoi(&e.get("numFmtId")?).ok()?;
    if id < 0 {
        return None;
    }
    if let Some(code) = t.num_fmts.get(&id) {
        return Some((id, code.clone()));
    }
    xlsx_numfmt::built_in(id).map(|code| (id, code.to_string()))
}

/// PlanNumFmt plans xf with numFmtId id (a built-in id: 14, 21, 22) and
/// applyNumberFormat="1", everything else of the xf kept as it is. An
/// existing xf that is the same element (attributes compared as a set,
/// children byte for byte) is reused. xf out of range is an error.
pub fn plan_num_fmt(t: &StyleTable, xf: i64, id: i64) -> Result<StylePlan> {
    let mut e = base_style(t, xf)?;
    if id < 0 {
        gostd::bail!("invalid number format id {id}");
    }
    e.set("numFmtId", &id.to_string());
    e.set("applyNumberFormat", "1");
    finish_style(t, &e, StylePlan::default())
}

/// PlanFormat plans xf with f applied:
///   - NumberFormat: a code numfmt.BuiltIn has keeps its built-in id;
///     another reuses an existing custom numFmt with the same code or
///     appends one with id max(163, largest custom id)+1.
///   - Bold, Italic, Underline, Color: the xf's font (fontId) is copied
///     with <b/>, <i/>, <u/> (single), <color rgb="FFRRGGBB"/> set or
///     removed, children in x:CT_Font order; an identical existing font is
///     reused, else the copy is appended; applyFont="1".
///   - Fill: <fill><patternFill patternType="solid"><fgColor
///     rgb="FFRRGGBB"/><bgColor indexed="64"/></patternFill></fill>,
///     reused or appended; applyFill="1".
///   - Align, Valign, Wrap: the xf's <alignment> gains or changes
///     horizontal, vertical, wrapText; applyAlignment="1".
///   - Values are checked with schema.CheckAttr (ST_HorizontalAlignment,
///     ST_VerticalAlignment, ST_UnsignedIntHex for rgb) first; a bad one
///     is an error and the plan is empty.
///
/// The resulting xf is reused when an identical one exists.
pub fn plan_format(t: &StyleTable, xf: i64, f: &CellFormat) -> Result<StylePlan> {
    plan_format_(t, xf, f)
}

/// styleElement retains a style element's source bytes while allowing
/// attributes to be edited: its start tag is re-rendered with
/// xmlscan.EditTag (an untouched attribute keeps its spelling) and its
/// inner bytes are kept as written.
#[derive(Clone, Debug, Default)]
pub(crate) struct StyleElement<'a> {
    pub(crate) name: &'a str,
    pub(crate) src: &'a str,
    pub(crate) tok: ooxml_xmlscan::Token,
    pub(crate) edits: Vec<ooxml_xmlscan::AttrEdit>,
    pub(crate) inner: Cow<'a, str>,
}

/// parseStyle parses one whole style element, returning its editable form or errLex.
pub(crate) fn parse_style(s: &str) -> Result<StyleElement<'_>> {
    let tok = ooxml_xmlscan::next(s, 0).map_err(|_| err_lex())?;
    if !tok.is_element() {
        return Err(err_lex());
    }
    let (content_end, end) = ooxml_xmlscan::element_end(s, tok).map_err(|_| err_lex())?;
    if end as usize != s.len() {
        return Err(err_lex());
    }
    let mut e = StyleElement {
        name: tok.name(s),
        src: s,
        tok,
        ..Default::default()
    };
    if tok.kind == ooxml_xmlscan::Kind::StartTag {
        e.inner = Cow::Borrowed(&s[tok.end as usize..content_end as usize]);
    }
    Ok(e)
}

impl StyleElement<'_> {
    /// get returns the decoded value of attribute name, edits included; ok
    /// is false when it has none.
    pub(crate) fn get(&self, name: &str) -> Option<Cow<'_, str>> {
        if let Some(ed) = self.edits.iter().rev().find(|ed| ed.name == name) {
            return (!ed.remove).then_some(Cow::Borrowed(ed.value.as_str()));
        }
        ooxml_xmlscan::find_attr(self.src, self.tok, name).map(|a| a.value(self.src))
    }

    /// set edits attribute name to value, as xmlscan.EditTag applies it.
    pub(crate) fn set(&mut self, name: &str, value: &str) {
        self.edits.push(ooxml_xmlscan::AttrEdit {
            name: name.to_string(),
            value: value.to_string(),
            remove: false,
        });
    }

    /// attrs returns the element's attributes with its edits applied, as
    /// decoded (name, value) pairs in order.
    pub(crate) fn attrs(&self) -> Vec<AttrEdit> {
        let out: Vec<AttrEdit> = ooxml_xmlscan::attrs(self.src, self.tok)
            .map(|a| AttrEdit {
                name: a.name(self.src).to_string(),
                value: a.value(self.src).into_owned(),
                remove: false,
            })
            .collect();
        let edits: Vec<AttrEdit> = self
            .edits
            .iter()
            .map(|ed| AttrEdit {
                name: ed.name.clone(),
                value: ed.value.clone(),
                remove: ed.remove,
            })
            .collect();
        apply_attr_edits(&out, &edits)
    }

    /// text renders the element with its attribute edits applied and returns its XML.
    pub(crate) fn text(&self) -> Result<String> {
        if self.src.is_empty() {
            // A synthesized element (the alignment element): no source tag
            // to edit, so the attributes are written out afresh.
            let mut b = format!("<{}", self.name);
            for (i, ed) in self.edits.iter().enumerate() {
                if ed.remove
                    || self.edits[i + 1..]
                        .iter()
                        .any(|later| later.name == ed.name)
                {
                    continue;
                }
                b.push(' ');
                b.push_str(&ed.name);
                b.push_str("=\"");
                b.push_str(&ooxml_xmlscan::escape_attr(&ed.value, b'"'));
                b.push('"');
            }
            if self.inner.is_empty() {
                return Ok(b + "/>");
            }
            return Ok(format!("{b}>{}</{}>", self.inner, self.name));
        }
        let mut tag = ooxml_xmlscan::edit_tag(self.src, self.tok, &self.edits)?;
        if self.tok.kind == ooxml_xmlscan::Kind::EmptyTag {
            if self.inner.is_empty() {
                return Ok(tag);
            }
            if tag.ends_with("/>") {
                tag.truncate(tag.len() - 2);
            }
            tag.push('>');
        }
        Ok(format!("{tag}{}</{}>", self.inner, self.name))
    }
}

/// equalStyle reports whether a and b are the same element: the same
/// name and inner bytes and the same attributes as a set, their values
/// compared decoded (attribute spelling does not affect equality).
pub(crate) fn equal_style(a: &StyleElement<'_>, b: &StyleElement<'_>) -> bool {
    if a.name != b.name || a.inner != b.inner {
        return false;
    }
    let (mut x, mut y) = (a.attrs(), b.attrs());
    if x.len() != y.len() {
        return false;
    }
    x.sort_by(|i, j| i.name.cmp(&j.name));
    y.sort_by(|i, j| i.name.cmp(&j.name));
    x.iter()
        .zip(&y)
        .all(|(i, j)| i.name == j.name && i.value == j.value)
}

/// xf_at returns the bytes of cellXfs entry xf, None when out of range.
fn xf_at(t: &StyleTable, xf: i64) -> Option<&String> {
    t.xfs.get(usize::try_from(xf).ok()?)
}

/// baseStyle returns the editable xf at index xf, or an error when out of range.
pub(crate) fn base_style(t: &StyleTable, xf: i64) -> Result<StyleElement<'_>> {
    match xf_at(t, xf) {
        Some(s) => parse_style(s),
        None => gostd::bail!("xf index {xf} out of range"),
    }
}

/// finishStyle reuses an identical xf in t or plans a new one in p and returns p.
pub(crate) fn finish_style(
    t: &StyleTable,
    e: &StyleElement<'_>,
    mut p: StylePlan,
) -> Result<StylePlan> {
    let same = |s: &String| parse_style(s).is_ok_and(|other| equal_style(e, &other));
    if let Some(i) = t.xfs.iter().position(same) {
        p.xf = i as i64;
        return Ok(p);
    }
    p.xf = t.xfs.len() as i64;
    p.new_xf = e.text()?;
    Ok(p)
}

/// internStyle returns the index of value's element in list, or len(list) when absent.
pub(crate) fn intern_style(list: &[String], value: &str) -> i64 {
    let Ok(a) = parse_style(value) else {
        return list.len() as i64;
    };
    let same = |s: &String| parse_style(s).is_ok_and(|b| equal_style(&a, &b));
    list.iter().position(same).unwrap_or(list.len()) as i64
}

/// planFormat plans xf with format f applied, returning the reuse or append plan.
pub(crate) fn plan_format_(t: &StyleTable, xf: i64, f: &CellFormat) -> Result<StylePlan> {
    let mut e = base_style(t, xf)?;
    for (attr, val) in [("horizontal", &f.align), ("vertical", &f.valign)] {
        if let Some(v) = val {
            ooxml_schema::check_attr("x:CT_CellAlignment", attr, v)?;
        }
    }
    for v in [&f.color, &f.fill].into_iter().flatten() {
        if v.len() != 6 {
            gostd::bail!("color must have six hex digits");
        }
        ooxml_schema::check_attr("x:CT_Color", "rgb", &format!("FF{v}"))?;
    }
    let (f, held) = drop_held(t, xf, f);
    if held {
        return Ok(StylePlan {
            xf,
            ..Default::default()
        });
    }
    let mut p = StylePlan::default();
    if let Some(code) = &f.number_format {
        let built_in =
            (0..164).find(|&i| xlsx_numfmt::built_in(i).is_some_and(|s| s == code.as_str()));
        let custom = || t.num_fmts.iter().find(|&(_, s)| s == code).map(|(&n, _)| n);
        let id = match built_in.or_else(custom) {
            Some(id) => id,
            None => {
                let max_id = t
                    .num_fmts
                    .last_key_value()
                    .map_or(163, |(&n, _)| n.max(163));
                if max_id == i64::MAX {
                    gostd::bail!("number format id overflow");
                }
                let code = ooxml_xmlscan::escape_attr_minimal(code, b'"');
                p.new_num_fmt =
                    format!(r#"<numFmt numFmtId="{}" formatCode="{code}"/>"#, max_id + 1);
                max_id + 1
            }
        };
        e.set("numFmtId", &id.to_string());
        e.set("applyNumberFormat", "1");
    }
    if f.bold.is_some() || f.italic.is_some() || f.underline.is_some() || f.color.is_some() {
        format_font(t, &mut e, &mut p, &f)?;
    }
    if let Some(rgb) = &f.fill {
        let fill = format!(
            r#"<fill><patternFill patternType="solid"><fgColor rgb="FF{}"/><bgColor indexed="64"/></patternFill></fill>"#,
            strings::to_upper(rgb)
        );
        let id = intern_style(&t.fills, &fill);
        if id == t.fills.len() as i64 {
            p.new_fill = fill;
        }
        e.set("fillId", &id.to_string());
        e.set("applyFill", "1");
    }
    if let Some(style) = &f.border {
        format_border(t, &mut e, &mut p, style, f.border_color.as_deref())?;
    }
    if f.align.is_some() || f.valign.is_some() || f.wrap.is_some() {
        format_alignment(&mut e, &f)?;
    }
    finish_style(t, &e, p)
}

/// formatFont plans xf's font with f's font fields and updates e and p.
pub(crate) fn format_font(
    t: &StyleTable,
    e: &mut StyleElement<'_>,
    p: &mut StylePlan,
    f: &CellFormat,
) -> Result<()> {
    let id = match e.get("fontId") {
        Some(s) => {
            strconv::atoi(&s).map_err(|err| gostd::errorf!(wrap err; "invalid font id: {err}"))?
        }
        None => 0,
    };
    if id < 0 || id >= t.fonts.len() as i64 {
        gostd::bail!("font index {id} out of range");
    }
    let mut font = parse_style(&t.fonts[id as usize])?;
    let children = xlsx_cellfmt::children(&font.inner)?;
    let mut changes: BTreeMap<&str, String> = BTreeMap::new();
    for (name, value) in [("b", f.bold), ("i", f.italic), ("u", f.underline)] {
        if let Some(on) = value {
            changes.insert(
                name,
                if on {
                    format!("<{name}/>")
                } else {
                    String::new()
                },
            );
        }
    }
    if let Some(rgb) = &f.color {
        changes.insert(
            "color",
            format!(r#"<color rgb="FF{}"/>"#, strings::to_upper(rgb)),
        );
    }
    // A child the font has is replaced where it stands (or removed); one
    // it lacks is added in front, in b, i, u, color order. Keeping the
    // order makes setting what a font already has give the same font.
    let mut rest = String::new();
    let mut placed: Vec<&str> = Vec::new();
    for c in &children {
        let name = xlsx_cellfmt::child_name(c);
        match changes.get_key_value(&*name) {
            None => rest.push_str(c),
            Some((&k, v)) if !placed.contains(&k) => {
                rest.push_str(v);
                placed.push(k);
            }
            Some(_) => {}
        }
    }
    let mut inner = String::new();
    for name in ["b", "i", "u", "color"] {
        if !placed.contains(&name) {
            inner.push_str(changes.get(name).map_or("", |v| v));
        }
    }
    inner.push_str(&rest);
    font.inner = Cow::Owned(inner);
    let result = font.text()?;
    let id = intern_style(&t.fonts, &result);
    if id == t.fonts.len() as i64 {
        p.new_font = result;
    }
    e.set("fontId", &id.to_string());
    e.set("applyFont", "1");
    Ok(())
}

/// formatAlignment plans xf's alignment with f's alignment fields and sets applyAlignment.
pub(crate) fn format_alignment(e: &mut StyleElement<'_>, f: &CellFormat) -> Result<()> {
    let children = xlsx_cellfmt::children(&e.inner)?;
    let found = children
        .iter()
        .position(|c| xlsx_cellfmt::child_name(c) == "alignment");
    let mut a = match found {
        Some(i) => parse_style(&children[i])?,
        None => StyleElement {
            name: "alignment",
            ..Default::default()
        },
    };
    if let Some(v) = &f.align {
        a.set("horizontal", v);
    }
    if let Some(v) = &f.valign {
        a.set("vertical", v);
    }
    if let Some(wrap) = f.wrap {
        a.set("wrapText", if wrap { "1" } else { "0" });
    }
    let text = a.text()?;
    let pos = found.unwrap_or_else(|| {
        let after = children
            .iter()
            .position(|c| matches!(&*xlsx_cellfmt::child_name(c), "protection" | "extLst"));
        after.unwrap_or(children.len())
    });
    let mut inner = children[..pos].concat();
    inner.push_str(&text);
    inner.push_str(&children[pos + usize::from(found.is_some())..].concat());
    e.inner = Cow::Owned(inner);
    e.set("applyAlignment", "1");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(num_fmts: &[(i64, &str)], fonts: &[&str], fills: &[&str], xfs: &[&str]) -> StyleTable {
        let owned = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
        StyleTable {
            num_fmts: num_fmts.iter().map(|&(n, s)| (n, s.to_string())).collect(),
            fonts: owned(fonts),
            fills: owned(fills),
            xfs: owned(xfs),
            ..Default::default()
        }
    }

    #[test]
    fn plans_formats() {
        let t = table(
            &[(164, "0.000")],
            &[r#"<font><sz val="11"/><name val="Calibri"/></font>"#],
            &[
                r#"<fill><patternFill patternType="none"/></fill>"#,
                r#"<fill><patternFill patternType="gray125"/></fill>"#,
            ],
            &[
                r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
                r#"<xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
            ],
        );
        assert!(num_fmt_of(&t, 1).is_some_and(|(id, code)| id == 14 && !code.is_empty()));
        assert_eq!(
            plan_num_fmt(&t, 0, 14).unwrap(),
            StylePlan {
                xf: 1,
                ..Default::default()
            }
        );
        let p = plan_num_fmt(&t, 0, 22).unwrap();
        assert_eq!(p.xf, 2);
        assert_eq!(
            p.new_xf,
            r#"<xf numFmtId="22" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#
        );

        let f = CellFormat {
            number_format: Some("0.000".into()),
            ..Default::default()
        };
        let p = plan_format(&t, 0, &f).unwrap();
        assert_eq!(p.new_num_fmt, "");
        assert_eq!(
            p.new_xf,
            r#"<xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#
        );
        let f = CellFormat {
            number_format: Some("#,##0.0".into()),
            ..Default::default()
        };
        let p = plan_format(&t, 0, &f).unwrap();
        assert_eq!(
            p.new_num_fmt,
            r##"<numFmt numFmtId="165" formatCode="#,##0.0"/>"##
        );

        let f = CellFormat {
            bold: Some(true),
            fill: Some("FF0000".into()),
            ..Default::default()
        };
        let p = plan_format(&t, 0, &f).unwrap();
        assert_eq!(
            p.new_font,
            r#"<font><b/><sz val="11"/><name val="Calibri"/></font>"#
        );
        assert_eq!(
            p.new_fill,
            r#"<fill><patternFill patternType="solid"><fgColor rgb="FFFF0000"/><bgColor indexed="64"/></patternFill></fill>"#
        );
        assert_eq!(
            p.new_xf,
            r#"<xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/>"#
        );
        assert!(
            plan_format(
                &t,
                0,
                &CellFormat {
                    align: Some("middle".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn interns_replaces_and_places() {
        let t = table(
            &[(170, "custom")],
            &[r#"<font><b/><i/><color rgb="FF000000"/><name val="X"/></font>"#],
            &[],
            &[
                r#"<xf fontId="0" numFmtId="0"><alignment vertical="top"/><protection locked="1"/></xf>"#,
                r#"<xf applyNumberFormat="1" numFmtId="14" fontId="0"><alignment vertical="top"/><protection locked="1"/></xf>"#,
            ],
        );
        assert_eq!(
            plan_num_fmt(&t, 0, 14).unwrap(),
            StylePlan {
                xf: 1,
                ..Default::default()
            }
        );
        let f = CellFormat {
            bold: Some(false),
            color: Some("abcdef".into()),
            align: Some("center".into()),
            wrap: Some(true),
            number_format: Some(r#"a"&b"#.into()),
            ..Default::default()
        };
        let p = plan_format(&t, 0, &f).unwrap();
        assert_eq!(
            p.new_num_fmt,
            r#"<numFmt numFmtId="171" formatCode="a&quot;&amp;b"/>"#
        );
        assert_eq!(
            p.new_font,
            r#"<font><i/><color rgb="FFABCDEF"/><name val="X"/></font>"#
        );
        assert!(p.new_xf.contains(r#"<alignment vertical="top" horizontal="center" wrapText="1"/><protection locked="1"/>"#));
        assert!(p.new_xf.contains(r#"applyAlignment="1""#));
        assert!(
            plan_format(
                &t,
                0,
                &CellFormat {
                    fill: Some("xx0000".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert_eq!(num_fmt_of(&table(&[], &[], &[], &["<xf/>"]), 0), None);
        assert_eq!(
            plan_num_fmt(&t, -1, 14).unwrap_err().to_string(),
            "xf index -1 out of range"
        );
    }

    #[test]
    fn places_a_new_alignment_before_protection() {
        let mut e = parse_style(r#"<xf><protection locked="1"/></xf>"#).unwrap();
        format_alignment(
            &mut e,
            &CellFormat {
                wrap: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            e.text().unwrap(),
            r#"<xf applyAlignment="1"><alignment wrapText="0"/><protection locked="1"/></xf>"#
        );
        let mut e = parse_style("<xf/>").unwrap();
        format_alignment(
            &mut e,
            &CellFormat {
                align: Some("left".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            e.text().unwrap(),
            r#"<xf applyAlignment="1"><alignment horizontal="left"/></xf>"#
        );
    }

    #[test]
    fn keeps_spelling() {
        // Single quotes, a double space and a newline before an attribute:
        // kept when another attribute of the same tag is edited.
        let t = table(
            &[],
            &[],
            &[],
            &["<xf  fontId='0'\nnumFmtId=\"0\"  applyNumberFormat=\"0\"/>"],
        );
        let p = plan_num_fmt(&t, 0, 14).unwrap();
        assert_eq!(
            p.new_xf,
            "<xf  fontId='0'\nnumFmtId=\"14\"  applyNumberFormat=\"1\"/>"
        );
        // equal_style compares decoded values.
        let a = parse_style(r#"<xf fontId='0' numFmtId="14"/>"#).unwrap();
        let b = parse_style(r#"<xf  numFmtId="14"   fontId="0"  />"#).unwrap();
        assert!(equal_style(&a, &b));
    }
}
