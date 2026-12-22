use crate::*;
use gostd::strconv;
use ooxml_xmlscan::{AttrEdit, Kind, Token};

/// set is the edit that gives attribute name a value.
fn set(name: &str, value: impl Into<String>) -> AttrEdit {
    AttrEdit {
        name: name.into(),
        value: value.into(),
        remove: false,
    }
}

/// colsRefusal is the refusal for SetColumns's error err on sheet s: its
/// col runs do not parse, are out of order or overlap, as the input has
/// them.
pub(crate) fn cols_refusal(s: &xlsx_edit::Sheet, err: gostd::Error) -> gostd::Error {
    let msg = format!(
        "{} cannot be edited safely",
        xlsx_model::sheet_id(&s.name())
    );
    Rejection {
        detail: err.to_string(),
        ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
    }
    .into()
}

/// SetColumns returns cols (the sheet's <cols> element as Sheet.Element
/// gives it, "" for none, prefix the sheet's) with columns from..to
/// given width (customWidth="1"), hidden (hidden="1"; false removes it)
/// and/or style (col@style, a cellXfs index: range.format on whole
/// columns; 0 removes it), each nil to leave alone: col runs covering the range are split at its ends so the
/// range has runs of its own; attributes of the parts outside are kept;
/// a column with no run gets one (min, max, and width when given, else
/// the sheet default width 8.43 is not invented: a hidden-only run
/// without width carries no width). Runs stay sorted and disjoint and
/// adjacent identical runs are not merged (bytes elsewhere stay). A run
/// that already has the values (colHolds) is kept whole, not split, and a
/// column with no run gets none when the values are what a column
/// without one has (no width, shown, style 0): when nothing changes, cols
/// is returned as it was ("" stays "").
/// Errors: from > to, a run that does not parse.
pub fn set_columns(
    cols: &str,
    prefix: &str,
    from: i64,
    to: i64,
    width: Option<f64>,
    hidden: Option<bool>,
    style: Option<i64>,
) -> std::result::Result<String, gostd::Error> {
    if from > to {
        gostd::bail!("invalid column range");
    }
    let orig = cols;
    let mut changed = false;
    let bare = width.is_none() && !hidden.unwrap_or(false) && style.unwrap_or(0) == 0;
    let made;
    let cols = if cols.is_empty() {
        made = format!("<{prefix}cols></{prefix}cols>");
        made.as_str()
    } else {
        cols
    };
    let (root, runs) = xlsx_sheet::col_runs(cols)?;
    let text = |a: i64, b: i64| &cols[a as usize..b as usize];
    if root.kind == Kind::EmptyTag {
        if bare {
            return Ok(orig.to_string());
        }
        let tag = new_col(prefix, from, to, width, hidden, style)?;
        return Ok(format!("{}>{tag}</{prefix}cols>", text(0, root.end - 2)));
    }
    let (content_end, _) = ooxml_xmlscan::element_end(cols, root)?;
    let mut out = String::with_capacity(cols.len() + 64);
    out.push_str(text(0, root.end));
    let mut next = from;
    let mut prev_end = root.end;
    for run in &runs {
        out.push_str(text(prev_end, run.start));
        if next <= to && next < run.min {
            let stop = to.min(run.min - 1);
            if !bare {
                out.push_str(&new_col(prefix, next, stop, width, hidden, style)?);
                changed = true;
            }
            next = stop + 1;
        }
        if run.max < from || run.min > to {
            out.push_str(text(run.start, run.end));
        } else if col_holds(cols, run.tag, width, hidden, style) {
            out.push_str(text(run.start, run.end));
            next = next.max(run.max.min(to) + 1);
        } else {
            changed = true;
            let rest = text(run.tag.end, run.end);
            if run.min < from {
                out.push_str(&ooxml_xmlscan::edit_tag(
                    cols,
                    run.tag,
                    &[set("max", strconv::itoa(from - 1))],
                )?);
                out.push_str(rest);
            }
            let lo = run.min.max(from);
            let hi = run.max.min(to);
            let mut edits = Vec::new();
            if lo != run.min {
                edits.push(set("min", strconv::itoa(lo)));
            }
            if hi != run.max {
                edits.push(set("max", strconv::itoa(hi)));
            }
            edits.extend(col_attr_edits(width, hidden, style));
            out.push_str(&ooxml_xmlscan::edit_tag(cols, run.tag, &edits)?);
            out.push_str(rest);
            next = next.max(hi + 1);
            if run.max > to {
                out.push_str(&ooxml_xmlscan::edit_tag(
                    cols,
                    run.tag,
                    &[set("min", strconv::itoa(to + 1))],
                )?);
                out.push_str(rest);
            }
        }
        prev_end = run.end;
    }
    out.push_str(text(prev_end, content_end));
    if next <= to && !bare {
        out.push_str(&new_col(prefix, next, to, width, hidden, style)?);
        changed = true;
    }
    if !changed {
        return Ok(orig.to_string());
    }
    out.push_str(text(content_end, cols.len() as i64));
    Ok(out)
}

/// colHolds reports whether the col start tag t of cols already has the
/// values SetColumns would give it (each nil one is not asked): width
/// equal as a number with customWidth true, hidden as hidden says it
/// (absent is shown), style equal (absent is 0). An attribute that does
/// not parse does not hold.
pub(crate) fn col_holds(
    cols: &str,
    t: Token,
    w: Option<f64>,
    h: Option<bool>,
    s: Option<i64>,
) -> bool {
    let val = |name| ooxml_xmlscan::find_attr(cols, t, name).map(|a| a.value(cols));
    let is_true = |name| val(name).is_some_and(|v| xlsx_sml::is_true(&v));
    if let Some(w) = w {
        let same = val("width").is_some_and(|v| strconv::parse_float(&v, 64).is_ok_and(|f| f == w));
        if !same || !is_true("customWidth") {
            return false;
        }
    }
    if h.is_some_and(|h| h != is_true("hidden")) {
        return false;
    }
    s.is_none_or(|s| val("style").map_or(Some(0), |v| strconv::atoi(&v).ok()) == Some(s))
}

/// colAttrEdits returns the edits for width (and customWidth), hidden
/// and style in the fixed order min, max, width, customWidth, hidden,
/// style, removing a nil-guarded hidden and style when their value
/// removes them. It is the attribute half of SetColumns.
pub(crate) fn col_attr_edits(w: Option<f64>, h: Option<bool>, s: Option<i64>) -> Vec<AttrEdit> {
    let remove = |name: &str| AttrEdit {
        name: name.into(),
        remove: true,
        ..AttrEdit::default()
    };
    let mut edits = Vec::new();
    if let Some(w) = w {
        edits.push(set("width", strconv::format_float(w, 'f', -1, 64)));
        edits.push(set("customWidth", "1"));
    }
    if let Some(h) = h {
        edits.push(if h {
            set("hidden", "1")
        } else {
            remove("hidden")
        });
    }
    if let Some(s) = s {
        edits.push(if s != 0 {
            set("style", strconv::itoa(s))
        } else {
            remove("style")
        });
    }
    edits
}

/// newCol returns a <col/> tag for columns a..b with the given format,
/// as xmlscan.EditTag on a bare <col/> of the sheet's prefix; new
/// attributes appear in the fixed order min, max, width, customWidth,
/// hidden, style.
pub(crate) fn new_col(
    prefix: &str,
    a: i64,
    b: i64,
    w: Option<f64>,
    h: Option<bool>,
    s: Option<i64>,
) -> std::result::Result<String, gostd::Error> {
    let src = format!("<{prefix}col/>");
    let t = ooxml_xmlscan::next(&src, 0)?;
    let mut edits = vec![set("min", strconv::itoa(a)), set("max", strconv::itoa(b))];
    edits.extend(col_attr_edits(w, h, s));
    ooxml_xmlscan::edit_tag(&src, t, &edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    const RUN: &str =
        r#"<cols><col min="1" max="5" width="12.50" customWidth="true" style="3"/></cols>"#;

    #[test]
    fn splits_and_adds_runs() {
        for (cols, from, to, w, h, s, want) in [
            (
                "",
                3,
                4,
                Some(20.0),
                None,
                None,
                r#"<cols><col min="3" max="4" width="20" customWidth="1"/></cols>"#,
            ),
            (
                r#"<cols><col min="1" max="5" width="9" customWidth="1"/></cols>"#,
                3,
                4,
                Some(20.0),
                None,
                None,
                r#"<cols><col min="1" max="2" width="9" customWidth="1"/><col min="3" max="4" width="20" customWidth="1"/><col min="5" max="5" width="9" customWidth="1"/></cols>"#,
            ),
            (
                r#"<cols><col min="2" max="2" width="9" style="4"/></cols>"#,
                2,
                2,
                None,
                Some(true),
                None,
                r#"<cols><col min="2" max="2" width="9" style="4" hidden="1"/></cols>"#,
            ),
            (
                r#"<cols><col min="2" max="2" width="9"/></cols>"#,
                4,
                4,
                None,
                Some(true),
                None,
                r#"<cols><col min="2" max="2" width="9"/><col min="4" max="4" hidden="1"/></cols>"#,
            ),
            (
                r#"<cols><col min="1" max="3" width="9"/></cols>"#,
                2,
                2,
                None,
                None,
                Some(5),
                r#"<cols><col min="1" max="1" width="9"/><col min="2" max="2" width="9" style="5"/><col min="3" max="3" width="9"/></cols>"#,
            ),
        ] {
            assert_eq!(
                set_columns(cols, "", from, to, w, h, s).unwrap(),
                want,
                "{cols}"
            );
        }
    }

    /// A changed attribute keeps its quote and spacing; a new one goes
    /// right after the last.
    #[test]
    fn keeps_the_bytes_of_a_tag() {
        let src =
            r#"<x:cols><x:col min='1' max='4' hidden="1" style="3" extra="a&gt;b"/></x:cols>"#;
        let want = r#"<x:cols><x:col min='1' max='1' hidden="1" style="3" extra="a&gt;b"/><x:col min='2' max='3' extra="a&gt;b"/><x:col min='4' max='4' hidden="1" style="3" extra="a&gt;b"/></x:cols>"#;
        assert_eq!(
            set_columns(src, "x:", 2, 3, None, Some(false), Some(0)).unwrap(),
            want
        );
        let src = "<cols><col  min='1'   max = \"3\"  width='9'/></cols>";
        let want = "<cols><col  min='1'   max = \"1\"  width='9'/><col  min='2'   max = \"2\"  width='20' customWidth=\"1\"/><col  min='3'   max = \"3\"  width='9'/></cols>";
        assert_eq!(
            set_columns(src, "", 2, 2, Some(20.0), None, None).unwrap(),
            want
        );
        let src = r#"<cols><col min="1" max="4"  /></cols>"#;
        let want = r#"<cols><col min="1" max="1"  /><col min="2" max="2" width="20" customWidth="1"  /><col min="3" max="4"  /></cols>"#;
        assert_eq!(
            set_columns(src, "", 2, 2, Some(20.0), None, None).unwrap(),
            want
        );
        for bad in [
            r#"<cols><col min="x" max="2"/></cols>"#,
            r#"<cols><col min="2" max="3"/><col min="3" max="4"/></cols>"#,
        ] {
            assert!(
                set_columns(bad, "", 1, 2, None, None, None).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn held_values_change_nothing() {
        for (cols, from, to, w, h, s) in [
            (RUN, 2, 2, Some(12.5), None, None),
            (RUN, 2, 4, None, None, Some(3)),
            (RUN, 1, 5, None, Some(false), None),
            (RUN, 3, 3, Some(12.5), Some(false), Some(3)),
            (RUN, 6, 9, None, Some(false), Some(0)),
            (RUN, 4, 8, None, Some(false), None),
            ("", 2, 2, None, Some(false), Some(0)),
            ("<cols/>", 2, 2, None, Some(false), None),
        ] {
            assert_eq!(
                set_columns(cols, "", from, to, w, h, s).unwrap(),
                cols,
                "{from}..{to} {w:?} {h:?} {s:?}"
            );
        }
        let got = set_columns(
            r#"<cols><col min="1" max="1" width="9"/></cols>"#,
            "",
            1,
            1,
            Some(9.0),
            None,
            None,
        );
        assert_eq!(
            got.unwrap(),
            r#"<cols><col min="1" max="1" width="9" customWidth="1"/></cols>"#
        );
        let got = set_columns(RUN, "", 6, 6, None, Some(true), None).unwrap();
        assert_eq!(
            got,
            RUN.replace("</cols>", r#"<col min="6" max="6" hidden="1"/></cols>"#)
        );
        assert_eq!(
            set_columns("<cols/>", "", 2, 2, None, Some(true), None).unwrap(),
            r#"<cols><col min="2" max="2" hidden="1"/></cols>"#
        );
    }
}
