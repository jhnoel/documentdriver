use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::HashSet;
use vsdx_inherit::Origin;
use vsdx_sheet::{Key, Sheet};

/// CellKey spells a sheet key as --detail full shows it, in ShapeSheet
/// reference syntax where Visio has one: "PinX"; named rows
/// "<prefix>.<row>.<cell>" with Visio's section prefixes (Prop, User,
/// Hyperlink, Actions, Controls, ...): "Prop.Cost.Value",
/// "Controls.Row_1.X"; Geometry "Geometry1.X2" (section IX+1, row IX);
/// Connection "Connections.X1" (row IX 0); indexed text rows with a
/// 1-based index: "Char.Size[1]", "Para.HorzAlign[1]", "Tabs.Position[1]",
/// "Fields.Value[1]"; layers, which formulas cannot name,
/// "Layer[1].Name". The table of prefixes is designer-owned (chunk M7).
pub fn cell_key(k: &Key) -> String {
    if k.section.is_empty() {
        return k.cell.clone().into_owned();
    }
    if !k.row.is_empty() {
        // A named row: the prefix is the section's reference prefix,
        // its stored name except Property (Prop) and Control (Controls);
        // User, Hyperlink, Actions and the rest keep their name.
        let prefix = match &*k.section {
            vsdx_vsd::SECTION_PROPERTY => "Prop",
            "Control" => "Controls",
            other => other,
        };
        if k.cell.is_empty() {
            return format!("{prefix}.{}", k.row);
        }
        return format!("{prefix}.{}.{}", k.row, k.cell);
    }
    if k.row_ix >= 0 {
        let (head, suffix) = indexed_head(k);
        if k.cell.is_empty() {
            return head.strip_suffix('.').unwrap_or(&head).to_string();
        }
        return head + &k.cell + &suffix;
    }
    // A section-level cell (no row): Geometry names its section with the
    // 1-based section index (Geometry1.NoFill); any other section is
    // spelled with its stored name.
    let prefix = if k.section == vsdx_vsd::SECTION_GEOMETRY {
        format!("Geometry{}", k.section_ix.wrapping_add(1))
    } else {
        k.section.clone().into_owned()
    };
    if k.cell.is_empty() {
        prefix
    } else {
        format!("{prefix}.{}", k.cell)
    }
}

/// indexedHead returns the parts of an indexed row's key around its
/// cell: Geometry names the section and the row in the name itself
/// (Geometry1.X2, row IX as written), Connection and Scratch append
/// the 1-based row (X1 for row IX 0), Layer puts the 1-based index on
/// the section name (Layer[1].Name) and the remaining indexed
/// sections (Character, Paragraph, Tabs, Field, ...) carry a 1-based
/// bracket index after the cell (Char.Size[1]); Field is spelled
/// Fields there. Chunk M7.
pub(crate) fn indexed_head(k: &Key) -> (String, String) {
    let n = k.row_ix.wrapping_add(1);
    match &*k.section {
        vsdx_vsd::SECTION_GEOMETRY => (
            format!("Geometry{}.", k.section_ix.wrapping_add(1)),
            k.row_ix.to_string(),
        ),
        vsdx_vsd::SECTION_CONNECTION => ("Connections.".into(), n.to_string()),
        vsdx_vsd::SECTION_LAYER => (format!("Layer[{n}]."), String::new()),
        vsdx_vsd::SECTION_CHARACTER => ("Char.".into(), format!("[{n}]")),
        vsdx_vsd::SECTION_PARAGRAPH => ("Para.".into(), format!("[{n}]")),
        vsdx_vsd::SECTION_FIELD => ("Fields.".into(), format!("[{n}]")),
        "Scratch" => ("Scratch.".into(), n.to_string()),
        section => (format!("{section}."), format!("[{n}]")),
    }
}

/// rawCells returns the shape's own stored cells in stored order with
/// their keys. Chunk M7.
pub(crate) fn raw_cells(s: Option<&Sheet>) -> Vec<RawCell> {
    let Some((s, node)) = s.and_then(|s| Some((s, s.node?))) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |k: Key| {
        if seen.contains(&k) {
            return;
        }
        let Some(cell) = s.cell(&k) else {
            return;
        };
        out.push(RawCell {
            key: cell_key(&k),
            v: cell.v.into_owned(),
            u: cell.u.into_owned(),
            f: cell.f.into_owned(),
        });
        seen.insert(k);
    };
    for child in node.elements_seq() {
        match child.local() {
            vsdx_vsd::ELEM_CELL => {
                if let Some(name) = stored_name(child) {
                    add(vsdx_sheet::shape_cell(name.clone()));
                }
            }
            vsdx_vsd::ELEM_SECTION => {
                let Some(section) = stored_name(child) else {
                    continue;
                };
                let section_ix = match child.attr("IX").map(|v| stored_ix(&v)) {
                    None => -1,
                    Some(Some(ix)) => ix,
                    Some(None) => continue,
                };
                let key = |row: Cow<'static, str>, row_ix: i64, cell: Cow<'static, str>| Key {
                    section: section.clone(),
                    section_ix,
                    row,
                    row_ix,
                    cell,
                };
                for sub in child.elements_seq() {
                    match sub.local() {
                        vsdx_vsd::ELEM_CELL => {
                            if let Some(name) = stored_name(sub) {
                                add(key("".into(), -1, name));
                            }
                        }
                        vsdx_vsd::ELEM_ROW => {
                            let (row, row_ix) = match stored_name(sub) {
                                Some(name) => (name, -1),
                                None => match sub.attr("IX").and_then(|v| stored_ix(&v)) {
                                    Some(ix) => ("".into(), ix),
                                    None => continue,
                                },
                            };
                            for cell in sub
                                .elements_seq()
                                .filter(|c| c.local() == vsdx_vsd::ELEM_CELL)
                            {
                                if let Some(name) = stored_name(cell) {
                                    add(key(row.clone(), row_ix, name));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// stored_name returns the N attribute of n when it is not empty.
fn stored_name(n: Node) -> Option<Cow<'static, str>> {
    n.attr("N").filter(|v| !v.is_empty())
}

/// stored_ix parses a non-negative IX attribute.
fn stored_ix(v: &str) -> Option<i64> {
    gostd::strconv::atoi(v).ok().filter(|ix| *ix >= 0)
}

/// boxOrigin is the origin of a property shown from several cells: the
/// most inherited of theirs, in the order local < inherited < master <
/// style < theme. Chunk M7.
pub(crate) fn box_origin(origins: &[Origin]) -> Origin {
    let mut best = "";
    let mut best_rank = -1;
    for &origin in origins {
        let rank = match origin {
            vsdx_inherit::LOCAL => 0,
            vsdx_inherit::INHERITED => 1,
            vsdx_inherit::MASTER => 2,
            vsdx_inherit::STYLE => 3,
            vsdx_inherit::THEME => 4,
            _ => -1,
        };
        if rank > best_rank {
            best = origin;
            best_rank = rank;
        }
    }
    best
}
