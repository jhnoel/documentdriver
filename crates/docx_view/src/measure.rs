use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// sizeTwips parses a font size (w:sz's w:val, a w:ST_HpsMeasure) as the
/// length it stores, in twips: an integer of half points or a universal
/// measure read to the twip, whole half points or not
/// (model.HpsMeasure), at most the largest uint32.
pub(crate) fn size_twips(v: &str) -> Option<u32> {
    docx_model::hps_measure(v)
        .filter(|&t| t <= i64::from(u32::MAX))
        .map(|t| t as u32)
}

/// lineTwips parses a w:spacing's w:line (a w:ST_SignedTwipsMeasure) in
/// twips: an integer or a universal measure read to the twip, from 0 to
/// the largest uint32. Under the auto rule the twips are 240ths of a
/// line, as Word's Strict files write single spacing as "12pt".
pub(crate) fn line_twips(v: &str) -> Option<u32> {
    docx_model::twips_measure(v)?.try_into().ok()
}

/// measureAttr is a length or percentage attribute read shows: the
/// element's local name, the local name of the parent it must be under
/// ("" for any), the attribute and how it is read.
#[derive(Copy, Clone)]
pub(crate) struct MeasureAttr {
    pub(crate) elem: &'static str,
    pub(crate) parent: &'static str,
    pub(crate) attr: &'static str,
    pub(crate) read: fn(Node, &str) -> bool,
}

/// twipsOK reports whether v is a twips measure (model.TwipsMeasure).
pub(crate) fn twips_ok(_n: Node, v: &str) -> bool {
    docx_model::twips_measure(v).is_some()
}

/// shownAttrs are the length and percentage attributes read shows, each
/// read through the parser its schema type takes (model.TwipsMeasure,
/// model.HpsMeasure, model.TableWidth): table and cell widths, cell
/// spacing and margins, row height, grid columns, paragraph spacing and
/// indents, font sizes and the section lengths.
pub(crate) fn shown_attrs() -> Vec<MeasureAttr> {
    let width = |n: Node, v: &str| match &*docx_model::attr_or(n, "type") {
        typ @ ("dxa" | "pct" | "auto" | "nil") => docx_model::table_width(v, true, typ).is_some(),
        // No type read shows a width for: w is checked against its union.
        _ => twips_ok(n, v) || docx_model::percent(v).is_some(),
    };
    let attr = |elem, parent, attr, read| MeasureAttr {
        elem,
        parent,
        attr,
        read,
    };
    let mut out = vec![
        attr("tblW", "tblPr", "w", width as fn(Node, &str) -> bool),
        attr("tcW", "tcPr", "w", width),
        attr("tblCellSpacing", "", "w", twips_ok),
        attr("trHeight", "trPr", "val", twips_ok),
        attr("gridCol", "tblGrid", "w", twips_ok),
        attr("sz", "rPr", "val", |_, v| size_twips(v).is_some()),
        attr("spacing", "pPr", "before", twips_ok),
        attr("spacing", "pPr", "after", twips_ok),
        attr("spacing", "pPr", "line", |_, v| line_twips(v).is_some()),
    ];
    for m in ["tcMar", "tblCellMar"] {
        out.extend(
            ["top", "bottom", "left", "right", "start", "end"]
                .map(|side| attr(side, m, "w", twips_ok)),
        );
    }
    let sides = ["left", "right", "start", "end", "firstLine", "hanging"];
    out.extend(sides.map(|a| attr("ind", "pPr", a, twips_ok)));
    let section: [(&str, &[&str]); 4] = [
        ("pgSz", &["w", "h"]),
        (
            "pgMar",
            &[
                "top", "right", "bottom", "left", "header", "footer", "gutter",
            ],
        ),
        ("cols", &["space"]),
        ("col", &["w", "space"]),
    ];
    for (elem, attrs) in section {
        out.extend(attrs.iter().map(|a| attr(elem, "", a, twips_ok)));
    }
    out
}

/// shownByElem indexes shownAttrs by element local name.
pub(crate) fn shown_by_elem() -> &'static HashMap<&'static str, Vec<MeasureAttr>> {
    static BY_ELEM: LazyLock<HashMap<&'static str, Vec<MeasureAttr>>> = LazyLock::new(|| {
        let mut m: HashMap<&'static str, Vec<MeasureAttr>> = HashMap::new();
        for a in shown_attrs() {
            m.entry(a.elem).or_default().push(a);
        }
        m
    });
    &BY_ELEM
}

/// MeasureFaults walks the WordprocessingML tree under root and returns,
/// in document order, why each length or percentage attribute read
/// shows (shownAttrs) is left out because its value is in no form its
/// schema type allows (or, for a table width, not one its w:type takes;
/// for a line height, negative, as LibreOffice writes some):
/// read omits such a value, never shows a zero in its place, and says so
/// with a note. Each reason is given once.
pub fn measure_faults(root: impl Into<Option<Node>>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(root) = root.into() else { return out };
    let by_elem = shown_by_elem();
    let mut seen = HashSet::new();
    root.walk(&mut |n| {
        if !docx_model::is_element(n) {
            return true;
        }
        let Some(attrs) = by_elem.get(n.local()) else {
            return true;
        };
        if !docx_model::is_w(n, n.local()) {
            return true;
        }
        for a in attrs {
            if !a.parent.is_empty() && !docx_model::is_w(n.parent(), a.parent) {
                continue;
            }
            let Some(v) = docx_model::attr(n, a.attr) else {
                continue;
            };
            if (a.read)(n, &v) {
                continue;
            }
            let v = gostd::strconv::quote(&v);
            let r = format!(
                "w:{} w:{}={v} is not a length read can show; it is left out",
                a.elem, a.attr
            );
            if seen.insert(r.clone()) {
                out.push(r);
            }
        }
        true
    });
    out
}

/// sizeCSS is the CSS font-size of a size of twips: points, as stored
/// (11.3pt for "11.3pt", 10.5pt for 21 half points).
pub(crate) fn size_css(twips: u32) -> String {
    format_float(f64::from(twips) / 20.0) + "pt"
}
