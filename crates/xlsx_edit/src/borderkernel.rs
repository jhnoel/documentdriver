use crate::*;
use gostd::{Result, strconv, strings};
use std::borrow::Cow;

/// edgeNames are a border's four edges in CT_Border order, as
/// transitional files write them; Strict files write start and end for
/// left and right (strictEdges).
pub(crate) const EDGE_NAMES: &[&str] = &["left", "right", "top", "bottom"];

/// strictEdges are edgeNames as Strict files write them.
pub(crate) const STRICT_EDGES: &[&str] = &["start", "end", "top", "bottom"];

/// formatBorder plans xf's border with every edge set to style (a
/// ST_BorderStyle value; "none" writes empty edges, Excel's form of no
/// border) in color (RRGGBB, or the automatic colour Excel
/// writes as indexed 64 when None), and updates e and p. The base border
/// keeps its attributes and its diagonal, vertical and horizontal
/// children; its edges are replaced, named start and end when the base
/// names them so, or names neither and the part is Strict. A workbook
/// with no borders gets its first one.
pub(crate) fn format_border(
    t: &StyleTable,
    e: &mut StyleElement<'_>,
    p: &mut StylePlan,
    style: &str,
    color: Option<&str>,
) -> Result<()> {
    ooxml_schema::check_attr("x:CT_BorderPr", "style", style)?;
    let count = t.borders.len() as i64;
    let mut base = "<border/>";
    match e.get("borderId") {
        Some(s) => {
            let id = strconv::atoi(&s)
                .ok()
                .filter(|&id| id >= 0 && (id < count || count == 0));
            let Some(id) = id else {
                gostd::bail!("border index {s} out of range");
            };
            if id < count {
                base = &t.borders[id as usize];
            }
        }
        None if count > 0 => base = &t.borders[0],
        None => {}
    }
    let mut border = parse_style(base)?;
    let children = xlsx_cellfmt::children(&border.inner)?;
    // The base's own edge names win; a base that names none gets the
    // names of the part's namespace (Excel writes start and end in
    // Strict files; Office 2010's Strict files write left and right,
    // which this keeps when the base has them).
    let mut names = EDGE_NAMES;
    let mut named = false;
    let mut rest = String::new();
    for c in &children {
        match &*xlsx_cellfmt::child_name(c) {
            "start" | "end" => (names, named) = (STRICT_EDGES, true),
            "left" | "right" => named = true,
            "top" | "bottom" => {}
            _ => rest.push_str(c),
        }
    }
    if !named && t.strict {
        names = STRICT_EDGES;
    }
    // A border with nothing past its edges gets <diagonal/>, as Excel
    // writes every border.
    let edges = border_edges(names, style, color, rest.is_empty())?;
    border.inner = Cow::Owned(edges + &rest);
    let result = border.text()?;
    let id = intern_style(&t.borders, &result);
    if id == count {
        p.new_border = result;
    }
    e.set("borderId", &id.to_string());
    e.set("applyBorder", "1");
    Ok(())
}

/// borderEdges writes the four edges named names with style (empty
/// elements for none) in color (RRGGBB) or the automatic colour, then an
/// empty diagonal when diagonal is set.
pub(crate) fn border_edges(
    names: &[&str],
    style: &str,
    color: Option<&str>,
    diagonal: bool,
) -> Result<String> {
    let mut w = ooxml_splice::Writer::default();
    for n in names {
        w.start(n);
        if style != "none" {
            w.attr("style", style);
            w.start("color");
            match color {
                Some(c) => w.attr("rgb", &format!("FF{}", strings::to_upper(c))),
                None => w.attr("indexed", "64"),
            }
            w.end();
        }
        w.end();
    }
    if diagonal {
        w.start("diagonal");
        w.end();
    }
    w.string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XF: &str = r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#;
    const PLANNED: &str =
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/>"#;

    /// plan plans style and color over a table of one xf.
    fn plan(
        strict: bool,
        xf: &str,
        borders: &[&str],
        style: &str,
        color: Option<&str>,
    ) -> Result<StylePlan> {
        let borders = borders.iter().map(|s| s.to_string()).collect();
        let t = StyleTable {
            strict,
            borders,
            xfs: vec![xf.to_string()],
            ..Default::default()
        };
        let f = CellFormat {
            border: Some(style.into()),
            border_color: color.map(Into::into),
            ..Default::default()
        };
        plan_format(&t, 0, &f)
    }

    /// edges are four thin edges of the given names and colour attribute.
    fn edges(names: &[&str], color: &str) -> String {
        names
            .iter()
            .map(|n| format!(r#"<{n} style="thin"><color {color}/></{n}>"#))
            .collect()
    }

    // The expected borders are the forms the corpus's Excel-written styles
    // parts use for four thin edges.
    #[test]
    fn plans_borders() {
        let auto = r#"indexed="64""#;
        let transitional = edges(EDGE_NAMES, auto);
        let iso = edges(STRICT_EDGES, auto);
        let empty = "<border><left/><right/><top/><bottom/><diagonal/></border>";
        let start = "<border><start/><end/><top/><bottom/><diagonal/></border>";
        let diagonal = r#"<diagonal style="thin"><color indexed="64"/></diagonal>"#;
        let up =
            format!(r#"<border diagonalUp="1"><left/><right/><top/><bottom/>{diagonal}</border>"#);
        for (strict, base, color, want) in [
            (
                false,
                empty,
                None,
                format!("<border>{transitional}<diagonal/></border>"),
            ),
            (
                false,
                empty,
                Some("ff0000"),
                format!(
                    "<border>{}<diagonal/></border>",
                    edges(EDGE_NAMES, r#"rgb="FFFF0000""#)
                ),
            ),
            (
                false,
                &up,
                None,
                format!(r#"<border diagonalUp="1">{transitional}{diagonal}</border>"#),
            ),
            (
                false,
                start,
                None,
                format!("<border>{iso}<diagonal/></border>"),
            ),
            (
                true,
                "<border/>",
                None,
                format!("<border>{iso}<diagonal/></border>"),
            ),
            (
                true,
                empty,
                None,
                format!("<border>{transitional}<diagonal/></border>"),
            ),
        ] {
            let p = plan(strict, XF, &[base], "thin", color).unwrap();
            assert_eq!((p.new_border, p.new_xf.as_str()), (want, PLANNED));
        }
        let p = plan(
            false,
            r#"<xf numFmtId="0" fontId="0" fillId="0" xfId="0"/>"#,
            &[],
            "thin",
            None,
        )
        .unwrap();
        assert_eq!(
            p.new_border,
            format!("<border>{transitional}<diagonal/></border>")
        );
        assert_eq!(
            p.new_xf,
            r#"<xf numFmtId="0" fontId="0" fillId="0" xfId="0" borderId="0" applyBorder="1"/>"#
        );
        // A cell with no border already has none.
        assert_eq!(
            plan(false, XF, &[empty], "none", None).unwrap(),
            StylePlan::default()
        );
        assert!(plan(false, XF, &[empty], "solid", None).is_err());
        let err = plan(
            false,
            &XF.replace(r#"borderId="0""#, r#"borderId="5""#),
            &[empty],
            "thin",
            None,
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "border index 5 out of range");
    }
}
