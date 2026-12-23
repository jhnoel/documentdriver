use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;

/// gluedOf handles one Connect row whose FromCell is not BeginX or EndX
/// (a control handle such as Controls.Row_1, 48 in the corpus): it adds
/// a Glued entry to the from-shape's object (read only) and a
/// dangling_glue hazard when ToSheet names no shape. It reports false for
/// an end Connect (BeginX, EndX), which linkConnects handles. Chunk M4b.
pub(crate) fn glued_of(p: &Page, c: Node, by_id: &HashMap<u32, Placed>) -> bool {
    let cr = read_connect(c);
    if cr.from_cell.is_empty()
        || cr.from_cell == vsdx_vsd::FROM_CELL_BEGIN
        || cr.from_cell == vsdx_vsd::FROM_CELL_END
    {
        return false;
    }
    let from = by_id
        .get(&cr.from_id)
        .filter(|_| cr.from_ok && cr.from_id != 0);
    let Some(from) = from else {
        no_shape_note(p);
        return true;
    };
    let resolved = by_id.contains_key(&cr.to_id);
    let to = vsdx_vsd::glue(cr.to_id, &cr.to_cell, resolved);
    if !resolved {
        p.hazards.borrow_mut().push(Hazard {
            kind: "dangling_glue".into(),
            at: from.obj.id.clone(),
            detail: format!(
                "{} names shape {}, which is not on the page",
                cr.from_cell, cr.to_id
            ),
            ..Hazard::default()
        });
    }
    from.obj.glued.borrow_mut().push(Glued {
        cell: cr.from_cell,
        to,
    });
    true
}

/// connectRow is the attributes of one Connect element that the glue
/// passes read: FromSheet (fromOK when it parses), ToSheet, FromCell and
/// ToCell.
#[derive(Default)]
pub(crate) struct ConnectRow {
    pub(crate) from_id: u32,
    pub(crate) to_id: u32,
    pub(crate) from_ok: bool,
    pub(crate) from_cell: String,
    pub(crate) to_cell: String,
}

/// readConnect reads the attributes of Connect element c.
pub(crate) fn read_connect(c: Node) -> ConnectRow {
    let mut cr = ConnectRow::default();
    for (name, value) in c.attrs_seq() {
        match name {
            "FromSheet" => {
                if let Some(u) = parse_id(&value) {
                    cr.from_id = u;
                    cr.from_ok = true;
                }
            }
            "ToSheet" => {
                if let Some(u) = parse_id(&value) {
                    cr.to_id = u;
                }
            }
            "FromCell" => cr.from_cell = value.into_owned(),
            "ToCell" => cr.to_cell = value.into_owned(),
            _ => {}
        }
    }
    cr
}

/// noShapeNote adds the note of a Connect whose FromSheet names no shape
/// on the page.
pub(crate) fn no_shape_note(p: &Page) {
    note(p, &p.id.borrow(), "connect from sheet names no shape");
}

/// connectNotes adds to p, in document order, the notes linkConnects
/// and gluedOf give for the Connect rows of connects (nil when none)
/// without building any glue: a row with a FromCell whose FromSheet does
/// not parse, is 0, or names a shape for which has reports false gets
/// "connect from sheet names no shape". It is the notes pass of a walk
/// that keeps no placed map (VisitPage, chunk RM2); has reports whether
/// the walk built an object for a stored shape ID.
pub(crate) fn connect_notes(p: &Page, connects: Node, has: impl Fn(u32) -> bool) {
    for c in connects.elements_seq() {
        if c.local() != vsdx_vsd::ELEM_CONNECT {
            continue;
        }
        let cr = read_connect(c);
        if !cr.from_cell.is_empty() && (!cr.from_ok || cr.from_id == 0 || !has(cr.from_id)) {
            no_shape_note(p);
        }
    }
}
