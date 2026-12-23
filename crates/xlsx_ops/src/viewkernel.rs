use crate::*;
use ooxml_splice::Writer;
use ooxml_xmlscan::{self as xmlscan, AttrEdit, Edit, Kind, Token};
use xlsx_formula::FormulaCell;
use xlsx_sheet::HeadInfo;

// The sheet view kernel (sheet.set): pure, over a worksheet's
// sheetViews element as text.

/// ViewsHead reads views (a sheetViews element as written, "" for none)
/// as sheet.ReadHead reads a worksheet's: the first sheetView's
/// topLeftCell and the first pane in it. Names match by local name.
pub fn views_head(views: &str) -> gostd::Result<HeadInfo> {
    Ok(views_heads(views)?.into_iter().next().unwrap_or_default())
}

/// ViewsHeads is ViewsHead for every sheetView of views, in order.
pub fn views_heads(views: &str) -> gostd::Result<Vec<HeadInfo>> {
    let mut out = Vec::new();
    if views.is_empty() {
        return Ok(out);
    }
    let root = xmlscan::next(views, 0)?;
    if root.kind != Kind::StartTag {
        return Ok(out);
    }
    each_child(views, root, &mut |t, _| {
        if t.local(views) == "sheetView" {
            out.push(view_head(views, t)?);
        }
        Ok(())
    })?;
    Ok(out)
}

/// each_child calls visit with the start tag and the end of each element
/// child of the element of tag t of src, in order.
fn each_child(
    src: &str,
    t: Token,
    visit: &mut dyn FnMut(Token, i64) -> gostd::Result<()>,
) -> gostd::Result<()> {
    let (content_end, _) = xmlscan::element_end(src, t)?;
    let mut i = t.end;
    while i < content_end {
        let c = xmlscan::next(src, i)?;
        i = c.end;
        if c.is_element() {
            i = xmlscan::element_end(src, c)?.1;
            visit(c, i)?;
        }
    }
    Ok(())
}

/// viewHead reads the sheetView tag t of src: its topLeftCell and its
/// first pane.
pub(crate) fn view_head(src: &str, t: Token) -> gostd::Result<HeadInfo> {
    let mut h = HeadInfo {
        view: true,
        view_top_left: attr_of(src, t, "topLeftCell"),
        ..Default::default()
    };
    let (end, _) = xmlscan::element_end(src, t)?;
    let mut j = t.end;
    while j < end {
        let c = xmlscan::next(src, j)?;
        j = c.end;
        if !c.is_element() {
            continue;
        }
        if c.local(src) == "pane" {
            h.pane = true;
            h.x_split = attr_of(src, c, "xSplit");
            h.y_split = attr_of(src, c, "ySplit");
            h.pane_state = attr_of(src, c, "state");
            return Ok(h);
        }
        j = xmlscan::element_end(src, c)?.1;
    }
    Ok(h)
}

/// FrozenAt reports whether every view of views already has the freeze
/// cell would write: frozen there, or for A1 not frozen. A view whose
/// frozen pane does not parse counts as not frozen (read shows no freeze
/// for it), so writing back A1 leaves it as it is.
pub fn frozen_at(views: &str, cell: FormulaCell) -> gostd::Result<bool> {
    let hs = views_heads(views)?;
    let unfreeze = cell.row == 1 && cell.col == 1;
    let held = |h: &HeadInfo| match xlsx_sheet::freeze(h) {
        (got, true, true) => !unfreeze && got.row == cell.row && got.col == cell.col,
        _ => unfreeze,
    };
    Ok(hs.iter().all(held) && (!hs.is_empty() || unfreeze))
}

/// attrOf is tag t's attribute name, decoded ("" when absent).
pub(crate) fn attr_of(src: &str, t: Token, name: &str) -> String {
    xmlscan::find_attr(src, t, name)
        .map(|a| a.value(src).into_owned())
        .unwrap_or_default()
}

/// FreezeViews returns views (a worksheet's sheetViews element as
/// written, "" when it has none) with every sheetView frozen at cell:
/// the rows above it and the columns left of it stay in view. A cell of
/// A1 unfreezes. prefix is the worksheet's main prefix ("" or "x:").
///
/// Freezing gives each sheetView one pane, written as Excel writes a
/// frozen pane: xSplit (columns, when any), ySplit (rows, when any),
/// topLeftCell the cell, activePane (bottomRight, topRight or
/// bottomLeft) and state frozen; it drops sheetView@topLeftCell, so
/// the frozen region starts at A1. Unfreezing removes the pane and
/// keeps topLeftCell. Either way a selection naming a pane the view no
/// longer has is dropped; selections in the panes that remain, and
/// every other child and attribute, are kept as written. A worksheet
/// with no sheetViews gets one sheetView (workbookViewId 0) when frozen
/// and stays without when unfrozen.
pub fn freeze_views(views: &str, prefix: &str, cell: FormulaCell) -> gostd::Result<String> {
    let fz = new_freeze(prefix, cell);
    let pane = fz.pane()?;
    if views.is_empty() {
        if pane.is_empty() {
            return Ok(String::new());
        }
        let mut w = Writer::default();
        w.start(&format!("{prefix}sheetViews"));
        w.start(&format!("{prefix}sheetView"));
        w.attr("workbookViewId", "0");
        fz.write(&mut w);
        w.end();
        w.end();
        return w.string();
    }
    let root = xmlscan::next(views, 0)?;
    if root.kind != Kind::StartTag {
        return Err(xmlscan::err_syntax());
    }
    let mut edits = Vec::new();
    each_child(views, root, &mut |t, end| {
        if t.local(views) == "sheetView" {
            let e = freeze_view(views, t, &fz, &pane)?;
            if !e.is_empty() {
                edits.push(Edit {
                    start: t.start,
                    end,
                    text: emptied(views, t, end, e)?,
                });
            }
        }
        Ok(())
    })?;
    xmlscan::apply(views, &mut edits)
}

/// emptied applies edits (offsets of src) to the element of tag t
/// (ending at end) and returns its text, written as an empty tag when
/// the edits left it no content: unfreezing a view that freezing had
/// opened gives back the bytes it had.
pub(crate) fn emptied(
    src: &str,
    t: Token,
    end: i64,
    mut edits: Vec<Edit>,
) -> gostd::Result<String> {
    for e in &mut edits {
        e.start -= t.start;
        e.end -= t.start;
    }
    let out = xmlscan::apply(span(src, t.start, end), &mut edits)?;
    let tag = xmlscan::next(&out, 0)?;
    if tag.kind != Kind::StartTag || tag.end as usize >= out.len() {
        return Ok(out);
    }
    if xmlscan::next(&out, tag.end)
        .is_ok_and(|next| next.kind == Kind::EndTag && next.end as usize == out.len())
    {
        let open = span(&out, 0, tag.end - 1);
        let open = open.trim_end_matches(|c: char| c.is_ascii() && xmlscan::is_space(c as u8));
        return Ok(format!("{open}/>"));
    }
    Ok(out)
}

/// freeze is one FreezeViews request: the pane it writes and the panes
/// a view then has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Freeze {
    pub(crate) prefix: String,
    pub(crate) cell: FormulaCell,
    /// x and y are the frozen columns and rows; active the pane that
    /// scrolls (bottomRight, topRight or bottomLeft; "" when nothing is
    /// frozen); panes those the view has, topLeft included.
    pub(crate) x: i64,
    pub(crate) y: i64,
    pub(crate) active: &'static str,
    pub(crate) panes: &'static [&'static str],
}

/// newFreeze describes a freeze at cell in a worksheet with prefix.
pub(crate) fn new_freeze(prefix: &str, cell: FormulaCell) -> Freeze {
    let (x, y) = (cell.col - 1, cell.row - 1);
    let (active, panes): (&'static str, &'static [&'static str]) = match (x > 0, y > 0) {
        (true, true) => (
            "bottomRight",
            &["topLeft", "topRight", "bottomLeft", "bottomRight"],
        ),
        (true, false) => ("topRight", &["topLeft", "topRight"]),
        (false, true) => ("bottomLeft", &["topLeft", "bottomLeft"]),
        (false, false) => ("", &["topLeft"]),
    };
    let cell = FormulaCell {
        row: cell.row,
        col: cell.col,
        ..Default::default()
    };
    Freeze {
        prefix: prefix.into(),
        cell,
        x,
        y,
        active,
        panes,
    }
}

impl Freeze {
    /// write writes the pane element to w (nothing when nothing is frozen):
    /// xSplit, ySplit, topLeftCell, activePane and state, in the order and
    /// form Excel writes a frozen pane.
    pub(crate) fn write(&self, w: &mut Writer) {
        if self.active.is_empty() {
            return;
        }
        w.start(&format!("{}pane", self.prefix));
        if self.x > 0 {
            w.attr("xSplit", &self.x.to_string());
        }
        if self.y > 0 {
            w.attr("ySplit", &self.y.to_string());
        }
        w.attr("topLeftCell", &self.cell.string());
        w.attr("activePane", self.active);
        w.attr("state", "frozen");
        w.end();
    }

    /// pane is the pane element as text ("" when nothing is frozen).
    pub(crate) fn pane(&self) -> gostd::Result<String> {
        let mut w = Writer::default();
        self.write(&mut w);
        w.string()
    }
}

/// freezeView returns the edits that give the sheetView tag t of src
/// the freeze fz (its pane element pane, "" for none), keeping only
/// selections in fz's panes.
pub(crate) fn freeze_view(
    src: &str,
    t: Token,
    fz: &Freeze,
    pane: &str,
) -> gostd::Result<Vec<Edit>> {
    let mut edits = Vec::new();
    let was = span(src, t.start, t.end);
    let mut tag = was.to_string();
    if !pane.is_empty() {
        tag = xmlscan::edit_tag(
            src,
            t,
            &[AttrEdit {
                name: "topLeftCell".into(),
                remove: true,
                ..Default::default()
            }],
        )?;
    }
    if t.kind == Kind::EmptyTag {
        if pane.is_empty() {
            return Ok(edits); // the tag is as it was
        }
        // The empty tag opens to hold the pane: rewritten through the
        // Writer with its attributes (values as they decode).
        let tt = xmlscan::next(&tag, 0)?;
        let mut w = Writer::default();
        w.start(tt.name(&tag));
        for a in xmlscan::attrs(&tag, tt) {
            w.attr(a.name(&tag), &a.value(&tag));
        }
        fz.write(&mut w);
        w.end();
        return Ok(vec![Edit {
            start: t.start,
            end: t.end,
            text: w.string()?,
        }]);
    }
    if tag != was {
        edits.push(Edit {
            start: t.start,
            end: t.end,
            text: tag,
        });
    }
    let mut placed = false;
    each_child(src, t, &mut |c, end| {
        match c.local(src) {
            "pane" => {
                edits.push(Edit {
                    start: c.start,
                    end,
                    text: pane.into(),
                });
                placed = true;
            }
            "selection" => {
                let kept = xmlscan::find_attr(src, c, "pane")
                    .is_none_or(|a| one_of(&a.value(src), fz.panes));
                if !kept {
                    edits.push(Edit {
                        start: c.start,
                        end,
                        text: String::new(),
                    });
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    if !placed && !pane.is_empty() {
        // pane is sheetView's first child (CT_SheetView).
        edits.push(Edit {
            start: t.end,
            end: t.end,
            text: pane.into(),
        });
    }
    Ok(edits)
}

/// SelectViews returns views with every sheetView's tabSelected set
/// (on) or removed (off); a view already in that state (any true
/// spelling) is kept, "" stays "", and everything else is kept as
/// written.
pub fn select_views(views: &str, on: bool) -> gostd::Result<String> {
    if views.is_empty() {
        return Ok(String::new());
    }
    let root = xmlscan::next(views, 0)?;
    if root.kind != Kind::StartTag {
        return Ok(views.into());
    }
    let edit = [AttrEdit {
        name: "tabSelected".into(),
        value: if on { "1".into() } else { String::new() },
        remove: !on,
    }];
    let mut edits = Vec::new();
    each_child(views, root, &mut |t, _| {
        let there = |a: xmlscan::Attr| xlsx_sml::is_true(&a.value(views)) == on;
        if t.local(views) == "sheetView"
            && !xmlscan::find_attr(views, t, "tabSelected").is_some_and(there)
        {
            let tag = xmlscan::edit_tag(views, t, &edit)?;
            if tag != span(views, t.start, t.end) {
                edits.push(Edit {
                    start: t.start,
                    end: t.end,
                    text: tag,
                });
            }
        }
        Ok(())
    })?;
    xmlscan::apply(views, &mut edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The sheetViews below are copied from corpus files Excel wrote: EMSI
    // from calamine tests/EMSI_JobChange_UK.xlsx, GENERAL from apache-poi
    // test-data/spreadsheet/GeneralFormatTests.xlsx.
    const EMSI: &str = r#"<sheetViews><sheetView showGridLines="0" tabSelected="1" workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView></sheetViews>"#;
    const GENERAL: &str = r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection sqref="A1:XFD1"/><selection pane="bottomLeft" activeCell="C69" sqref="C69"/></sheetView></sheetViews>"#;
    const PLAIN: &str = r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#;

    fn cell(s: &str) -> FormulaCell {
        xlsx_formula::parse_cell(s).unwrap()
    }

    #[test]
    fn views_frozen() {
        for (name, views, prefix, at, want) in [
            (
                "freeze both",
                PLAIN,
                "",
                "B2",
                r#"<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>"#,
            ),
            (
                "top row, Excel's form",
                PLAIN,
                "",
                "A2",
                r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>"#,
            ),
            (
                "unfreeze drops the pane's selection",
                EMSI,
                "",
                "A1",
                r#"<sheetViews><sheetView showGridLines="0" tabSelected="1" workbookViewId="0"/></sheetViews>"#,
            ),
            (
                "columns only",
                EMSI,
                "",
                "C1",
                r#"<sheetViews><sheetView showGridLines="0" tabSelected="1" workbookViewId="0"><pane xSplit="2" topLeftCell="C1" activePane="topRight" state="frozen"/></sheetView></sheetViews>"#,
            ),
            (
                "refreeze keeps selections of remaining panes",
                GENERAL,
                "",
                "C3",
                r#"<sheetViews><sheetView workbookViewId="0"><pane xSplit="2" ySplit="2" topLeftCell="C3" activePane="bottomRight" state="frozen"/><selection sqref="A1:XFD1"/><selection pane="bottomLeft" activeCell="C69" sqref="C69"/></sheetView></sheetViews>"#,
            ),
            (
                "scrolled view starts at A1",
                r#"<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"></sheetView></sheetViews>"#,
                "",
                "B2",
                r#"<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>"#,
            ),
            (
                "unfreeze keeps the scroll",
                r#"<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"><pane ySplit="1" topLeftCell="C11" state="frozen"/></sheetView></sheetViews>"#,
                "",
                "A1",
                r#"<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"/></sheetViews>"#,
            ),
            (
                "every view",
                r#"<sheetViews><sheetView workbookViewId="0"/><sheetView workbookViewId="1"/></sheetViews>"#,
                "",
                "A2",
                r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView><sheetView workbookViewId="1"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>"#,
            ),
            ("no views, unfrozen", "", "", "A1", ""),
            (
                "no views, prefixed",
                "",
                "x:",
                "A2",
                r#"<x:sheetViews><x:sheetView workbookViewId="0"><x:pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></x:sheetView></x:sheetViews>"#,
            ),
            ("already unfrozen", PLAIN, "", "A1", PLAIN),
        ] {
            let got = freeze_views(views, prefix, cell(at)).unwrap();
            assert_eq!(got, want, "{name}");
            assert_eq!(
                freeze_views(&got, prefix, cell(at)).unwrap(),
                want,
                "{name}: again"
            );
            assert!(frozen_at(&got, cell(at)).unwrap(), "{name}: not read back");
        }
    }

    /// A1 over a frozen pane that does not parse is already there; a
    /// second view that is frozen is not.
    #[test]
    fn frozen_views_read() {
        let broken = r#"<sheetViews><sheetView workbookViewId="0"><pane xSplit="abc" topLeftCell="B1" activePane="topRight" state="frozen"/></sheetView></sheetViews>"#;
        let second = r#"<sheetViews><sheetView workbookViewId="0"/><sheetView workbookViewId="1"><pane xSplit="2" ySplit="2" topLeftCell="C3" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>"#;
        for (views, at, want) in [
            (broken, "A1", true),
            (broken, "B1", false),
            (second, "A1", false),
            (second, "C3", false),
            (EMSI, "A2", true),
            ("", "A1", true),
            ("", "A2", false),
        ] {
            assert_eq!(frozen_at(views, cell(at)).unwrap(), want, "{at} {views}");
        }
        assert_eq!(views_head(EMSI).unwrap().y_split, "1");
    }

    /// tabSelected on and off, any true spelling kept.
    #[test]
    fn views_selected() {
        let spelled =
            r#"<sheetViews><sheetView tabSelected="true" workbookViewId="0"/></sheetViews>"#;
        for (views, on, want) in [
            (EMSI, false, EMSI.replacen(r#" tabSelected="1""#, "", 1)),
            (EMSI, true, EMSI.into()),
            (
                PLAIN,
                true,
                r#"<sheetViews><sheetView workbookViewId="0" tabSelected="1"/></sheetViews>"#
                    .into(),
            ),
            (spelled, true, spelled.into()),
            (PLAIN, false, PLAIN.into()),
            ("", true, String::new()),
        ] {
            assert_eq!(select_views(views, on).unwrap(), want);
        }
    }
}
