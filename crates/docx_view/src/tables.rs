use crate::*;
use gostd::json::{Number, Value};
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// lengthPt returns attribute local of n, a twips measure
/// (model.TwipsMeasure: twips or a universal measure read to the twip),
/// in points, when it is present, reads and is not negative.
pub(crate) fn length_pt(n: Node, local: &str) -> Option<f64> {
    let t = docx_model::twips_measure(&docx_model::attr(n, local)?)?;
    (t >= 0).then_some(t as f64 / 20.0)
}

/// widthCSS is the CSS width of a CT_TblWidth element c (w:tblW, w:tcW):
/// points for dxa, a percentage for pct (fiftieths or "50%"), auto for
/// auto (model.TableWidth), with or without a w:w (optional, and unused
/// for auto); "" for one read does not show (a negative length, nil, a
/// w that is not a form its type takes).
pub(crate) fn width_css(c: Node) -> String {
    let v = docx_model::attr(c, "w");
    let typ = docx_model::attr_or(c, "type");
    if v.is_none() && typ == "auto" {
        return "auto".to_string();
    }
    match docx_model::table_width(v.as_deref().unwrap_or(""), v.is_some(), &typ) {
        Some(w) if w.type_ == "dxa" && w.twips >= 0 => format_float(w.twips as f64 / 20.0) + "pt",
        Some(w) if w.type_ == "pct" && w.percent >= 0.0 => format_float(w.percent) + "%",
        Some(w) if w.type_ == "auto" => "auto".to_string(),
        _ => String::new(),
    }
}

/// sideChild returns the child of margins or borders element c (w:tcMar,
/// w:tblCellMar, w:tcBorders, w:tblBorders) for side (top, left, bottom,
/// right): w:left or, without it, its Strict name w:start, likewise
/// w:right or w:end (model.Side); nil for none.
pub(crate) fn side_child(c: Node, side: &str) -> Option<Node> {
    docx_model::child_w(c, side).or_else(|| {
        let strict = docx_model::side_in(true, side);
        if strict == side {
            return None;
        }
        docx_model::child_w(c, strict)
    })
}

/// SIDES are the sides of a margins or borders element, in the order
/// tableCSS writes them.
const SIDES: [&str; 4] = ["top", "left", "bottom", "right"];

/// border_css is the CSS of border element s: its width, style and color,
/// or None for a w:val read does not show.
fn border_css(s: Node) -> Option<String> {
    let style = match &*docx_model::attr_or(s, "val") {
        "nil" | "none" => "none",
        "double" => "double",
        "dotted" => "dotted",
        "dashed" | "dotDash" | "dotDotDash" => "dashed",
        "single" | "triple" | "wave" | "doubleWave" => "solid",
        _ => return None,
    };
    let width =
        docx_model::parse_u32(&docx_model::attr_or(s, "sz")).map_or(0.5, |sz| f64::from(sz) / 8.0);
    let color = docx_model::attr(s, "color").filter(|col| col.len() == 6 && all_hex(col));
    let color = color.map_or("currentColor".to_string(), |col| format!("#{col}"));
    Some(format!("{}pt {style} {color}", format_float(width)))
}

/// tableCSS is the CSS of a table, row or cell's supported direct
/// properties (docxdriver's commands/tables.rs css): widths, layout,
/// alignment, shading, cell alignment, row height, cantSplit, cell spacing,
/// margins and borders (a side or an alignment under its Strict name,
/// start or end, shows as left or right). With original, a tracked property change's
/// snapshot stands in for the properties.
pub(crate) fn table_css(n: Node, tag: &str, original: bool) -> String {
    let mut b = String::new();
    let Some(mut p) = docx_model::child_w(n, tag) else {
        return b;
    };
    if original {
        let old = docx_model::child_w(p, &format!("{tag}Change"))
            .and_then(|ch| docx_model::child_w(ch, tag));
        p = old.unwrap_or(p);
    }
    for c in p.children_seq() {
        let v = docx_model::attr_or(c, "val");
        match local_name(c) {
            "tblW" | "tcW" => {
                let w = width_css(c);
                if !w.is_empty() {
                    put(&mut b, &["width:", &w, ";"]);
                }
            }
            "tblLayout" => match &*docx_model::attr_or(c, "type") {
                "fixed" => b.push_str("table-layout:fixed;"),
                "autofit" => b.push_str("table-layout:auto;"),
                _ => {}
            },
            "jc" => match docx_model::side_of(&v) {
                "center" => b.push_str("margin-left:auto;margin-right:auto;"),
                "right" => b.push_str("margin-left:auto;margin-right:0;"),
                "left" => b.push_str("margin-left:0;margin-right:auto;"),
                _ => {}
            },
            "shd" => {
                if let Some(fill) =
                    docx_model::attr(c, "fill").filter(|v| v.len() == 6 && all_hex(v))
                {
                    put(&mut b, &["background-color:#", &fill, ";"]);
                }
            }
            "vAlign" => match &*v {
                "top" | "bottom" => put(&mut b, &["vertical-align:", &v, ";"]),
                "center" => b.push_str("vertical-align:middle;"),
                _ => {}
            },
            "trHeight" => {
                if let Some(h) = length_pt(c, "val") {
                    put(&mut b, &["height:", &format_float(h), "pt;"]);
                }
            }
            "cantSplit" if !is_off(&v) => b.push_str("break-inside:avoid;"),
            "tblCellSpacing" => {
                if let Some(w) = length_pt(c, "w") {
                    put(
                        &mut b,
                        &[
                            "border-collapse:separate;border-spacing:",
                            &format_float(w),
                            "pt;",
                        ],
                    );
                }
            }
            "tcMar" | "tblCellMar" => {
                for side in SIDES {
                    if let Some(w) = side_child(c, side).and_then(|s| length_pt(s, "w")) {
                        put(&mut b, &["padding-", side, ":", &format_float(w), "pt;"]);
                    }
                }
            }
            "tcBorders" | "tblBorders" => {
                for side in SIDES {
                    if let Some(border) = side_child(c, side).and_then(border_css) {
                        put(&mut b, &["border-", side, ":", &border, ";"]);
                    }
                }
            }
            _ => {}
        }
    }
    b
}

/// TableInventory is docxdriver's table inventory (commands/tables.rs
/// inventory): every body table with its grid, properties, rows and cells.
pub fn table_inventory(x: &docx_model::XML) -> Vec<Value> {
    let mut out = Vec::new();
    for (ti, t) in tables(x).into_iter().enumerate() {
        let at = format!("table:{}", ti + 1);
        let cols = docx_model::child_w(t, "tblGrid")
            .map(|g| children_w(g, "gridCol"))
            .unwrap_or_default();
        let twips = |&col: &Node| docx_model::twips_measure(&docx_model::attr_or(col, "w"));
        let grid = cols
            .iter()
            .map(|col| twips(col).map_or(Value::Null, Value::Int))
            .collect();
        let mut rows = Vec::new();
        for (ri, r) in children_w(t, "tr").into_iter().enumerate() {
            let ra = format!("{at}/row:{}", ri + 1);
            let mut cells = Vec::new();
            // column is the grid column the next cell starts at: a cell
            // address counts cells (the td position), a column address
            // counts grid columns, and the columns a row skips
            // (w:gridBefore) or a cell that spans several makes the two
            // differ.
            let mut column = 1 + grid_before(r);
            for (ci, c) in children_w(r, "tc").into_iter().enumerate() {
                let tcpr = docx_model::child_w(c, "tcPr");
                let span = tcpr.and_then(|tcpr| docx_model::child_w(tcpr, "gridSpan"));
                let span = span
                    .and_then(|gs| docx_model::parse_u64(&docx_model::attr_or(gs, "val")))
                    .unwrap_or(1);
                let merge = tcpr.and_then(|tcpr| docx_model::child_w(tcpr, "vMerge"));
                let merge =
                    merge.map(|vm| docx_model::attr(vm, "val").unwrap_or("continue".into()));
                let n = ci as i64 + 1;
                cells.push(object([
                    ("id", format!("{ra}/cell:{n}").into()),
                    ("physical_index", n.into()),
                    ("grid_span", json_uint(span)),
                    ("grid_column", json_uint(column)),
                    ("logical", (merge.as_deref() != Some("continue")).into()),
                    ("vertical_merge", merge.map_or(Value::Null, Value::from)),
                    ("properties", properties(c, "tcPr").into()),
                ]));
                column = column.wrapping_add(span.max(1));
            }
            rows.push(object([
                ("id", ra.into()),
                ("properties", properties(r, "trPr").into()),
                ("cells", Value::Array(cells)),
            ]));
        }
        out.push(object([
            ("id", at.into()),
            ("grid_twips", Value::Array(grid)),
            ("properties", properties(t, "tblPr").into()),
            ("rows", Value::Array(rows)),
        ]));
    }
    out
}

/// object is the JSON object of members.
fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
    Value::Object(
        members
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

/// properties lists a property container's child elements (except
/// tracked change records) by local name, each as propertyValue shows it.
pub(crate) fn properties(n: Node, tag: &str) -> BTreeMap<String, Value> {
    let mut props = BTreeMap::new();
    let Some(p) = docx_model::child_w(n, tag) else {
        return props;
    };
    // Not the white space of pretty-printed XML (docxdriver shows it as "").
    for c in p.children_seq().filter(|&c| docx_model::is_element(c)) {
        let name = local_name(c);
        if !name.ends_with("Change") {
            props.insert(name.to_string(), property_value(c, 1).into());
        }
    }
    props
}

/// maxPropertyDepth bounds how deep propertyValue shows a property's child
/// elements; table properties nest two levels (w:tblBorders/w:top).
pub(crate) const MAX_PROPERTY_DEPTH: i64 = 8;

/// propertyValue is property element n as read shows it: its attributes by
/// local name (AttrMap) and its child elements by local name, each shown
/// the same way, to maxPropertyDepth levels (docxdriver shows the
/// attributes alone, so w:tblBorders read as {}).
pub(crate) fn property_value(n: Node, depth: i64) -> BTreeMap<String, Value> {
    let mut v = attr_map(n);
    if depth < MAX_PROPERTY_DEPTH {
        for c in n.children_seq().filter(|&c| docx_model::is_element(c)) {
            v.insert(
                local_name(c).to_string(),
                property_value(c, depth + 1).into(),
            );
        }
    }
    v
}

/// AttrMap is an element's attributes by local name (namespace
/// declarations by their declared prefix; a later duplicate wins).
pub fn attr_map(n: impl Into<Option<Node>>) -> BTreeMap<String, Value> {
    let mut attrs = BTreeMap::new();
    if let Some(n) = n.into().filter(|&n| docx_model::is_element(n)) {
        for (name, value) in n.attrs_seq() {
            let local = name.rsplit(':').next().unwrap_or(name);
            attrs.insert(local.to_string(), value.into());
        }
    }
    attrs
}

/// AgentTableInventory is the inventory without what positions already
/// give (commands/tables.rs agent_inventory): no row or cell handles or
/// physical indexes, grid_span 1 and logical true omitted, and empty values
/// pruned; and only the tables read's markup shows (TableShown): one in a
/// text box, which read shows as a placeholder, is left out
/// (HiddenTables).
pub fn agent_table_inventory(x: &docx_model::XML) -> Vec<Value> {
    let shown = tables(x).into_iter().map(table_shown);
    let mut out: Vec<Value> = table_inventory(x)
        .into_iter()
        .zip(shown)
        .filter(|(_, shown)| *shown)
        .map(|(t, _)| t)
        .collect();
    for row in out.iter_mut().flat_map(|t| items(t, "rows")) {
        for cell in items(row, "cells") {
            if let Value::Object(cell) = cell {
                cell.remove("id");
                cell.remove("physical_index");
                cell.retain(|k, v| {
                    !matches!(
                        (k.as_str(), v),
                        ("grid_span", Value::Int(1)) | ("logical", Value::Bool(true))
                    )
                });
            }
        }
        if let Value::Object(row) = row {
            row.remove("id");
        }
    }
    out.into_iter().map(prune_empty).collect()
}

/// items is the array member key of the object v, empty when it has none.
fn items<'a>(v: &'a mut Value, key: &str) -> &'a mut [Value] {
    match v {
        Value::Object(m) => match m.get_mut(key) {
            Some(Value::Array(a)) => a,
            _ => &mut [],
        },
        _ => &mut [],
    }
}

/// HiddenTables returns the addresses of the body tables read's markup
/// does not show (TableShown), which the agent inventory leaves out.
pub fn hidden_tables(x: &docx_model::XML) -> Vec<String> {
    let hidden = tables(x)
        .into_iter()
        .enumerate()
        .filter(|&(_, t)| !table_shown(t));
    hidden.map(|(i, _)| format!("table:{}", i + 1)).collect()
}

/// PruneEmpty drops null values and empty objects and arrays from objects,
/// recursively, except inside a "properties" value (commands/mod.rs
/// prune_empty). Arrays keep their items.
pub fn prune_empty(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let pruned = m.into_iter().map(|(k, v)| {
                let v = if k == "properties" { v } else { prune_empty(v) };
                (k, v)
            });
            Value::Object(pruned.filter(|(_, v)| !is_empty_json(v)).collect())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(prune_empty).collect()),
        v => v,
    }
}

/// isEmptyJSON reports whether v is null, an empty object or an empty array.
pub(crate) fn is_empty_json(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Object(m) => m.is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// jsonUint is v as an int when it fits, so that it compares equal to int
/// literals, else as a uint64.
pub(crate) fn json_uint(v: u64) -> Value {
    i64::try_from(v).map_or_else(|_| Value::Number(Number(v.to_string())), Value::Int)
}

/// GridBefore is the number of grid columns row tr skips before its first
/// cell (w:trPr/w:gridBefore), as the table operations' grid model reads
/// it.
pub fn grid_before(tr: Node) -> u64 {
    let gb =
        docx_model::child_w(tr, "trPr").and_then(|trpr| docx_model::child_w(trpr, "gridBefore"));
    gb.map_or(0, |gb| grid_before_val(&docx_model::attr_or(gb, "val")))
}

/// gridBeforeVal reads a w:gridBefore val: 0 when it is not a count up to
/// 65536.
pub(crate) fn grid_before_val(v: &str) -> u64 {
    docx_model::parse_u32(v)
        .filter(|&n| n <= 1 << 16)
        .map_or(0, u64::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    /// table parses a document whose body is a table with these contents.
    fn table(inner: &str) -> Rc<docx_model::XML> {
        let ns = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
        let doc = format!(
            "<w:document xmlns:w=\"{ns}\"><w:body><w:tbl>{inner}</w:tbl></w:body></w:document>"
        );
        docx_model::parse_xml(doc.as_bytes()).unwrap()
    }

    #[test]
    fn inventory() {
        let x = table(concat!(
            "<w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"12\"/></w:tblBorders><w:tblPrChange/></w:tblPr>",
            "<w:tblGrid><w:gridCol w:w=\"100\"/><w:gridCol w:w=\"x\"/></w:tblGrid>",
            "<w:tr><w:trPr><w:gridBefore w:val=\"2\"/></w:trPr>",
            "<w:tc><w:tcPr><w:gridSpan w:val=\"2\"/><w:vMerge/></w:tcPr></w:tc><w:tc/></w:tr>",
        ));
        let full = &table_inventory(&x)[0];
        assert_eq!(
            full.get("grid_twips"),
            Some(&Value::Array(vec![Value::Int(100), Value::Null]))
        );
        let top = full
            .get("properties")
            .and_then(|p| p.get("tblBorders"))
            .and_then(|b| b.get("top"));
        assert_eq!(
            top,
            Some(&object([("val", "single".into()), ("sz", "12".into())]))
        );
        assert_eq!(
            full.get("properties").and_then(|p| p.get("tblPrChange")),
            None
        );
        let agent = agent_table_inventory(&x);
        let row = &agent[0].get("rows").and_then(Value::as_array).unwrap()[0];
        assert_eq!(row.get("id"), None);
        let cells = row.get("cells").and_then(Value::as_array).unwrap();
        let columns: Vec<_> = cells.iter().map(|c| c.get("grid_column")).collect();
        assert_eq!(columns, [Some(&Value::Int(3)), Some(&Value::Int(5))]);
        assert_eq!(cells[0].get("logical"), Some(&Value::Bool(false)));
        assert_eq!(cells[1], object([("grid_column", Value::Int(5))]));
    }

    #[test]
    fn css() {
        let x = table(concat!(
            "<w:tblPr><w:tblW w:w=\"2500\" w:type=\"pct\"/><w:jc w:val=\"end\"/><w:tblCellMar><w:start w:w=\"30\"/></w:tblCellMar>",
            "<w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:color=\"FF0000\"/><w:end w:val=\"wavy\"/></w:tblBorders></w:tblPr>",
        ));
        let want = "width:50%;margin-left:auto;margin-right:0;padding-left:1.5pt;border-top:0.5pt solid #FF0000;";
        assert_eq!(table_css(tables(&x)[0], "tblPr", false), want);
    }

    #[test]
    fn numbers() {
        assert_eq!(
            json_uint(u64::MAX),
            Value::Number(Number("18446744073709551615".into()))
        );
        assert_eq!(
            (
                grid_before_val("65536"),
                grid_before_val("65537"),
                grid_before_val("-1")
            ),
            (65536, 0, 0)
        );
    }
}
