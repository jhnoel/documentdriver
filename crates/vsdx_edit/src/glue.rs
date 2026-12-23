use crate::*;
use ooxml_tree::Node;

/// GlueEnd is one desired end of a 1-D shape: its stored coordinates
/// in parent inches (y up), and its glue. Glue false is a free end.
/// Whole glue targets the whole shape (ToCell PinX, ToPart 3); point
/// glue targets Connections.XPoint (ToPart 100+point-1). Formula is
/// the desired F of the end's X and Y cells ("" is no formula).
/// KeepFormula keeps the existing F (a whole-shape _WALKGLUE the
/// connector's master carries, an unchanged end), and KeepConnect
/// leaves the end's Connect rows untouched (an unchanged end whose
/// ToCell this write does not model).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlueEnd {
    pub x: f64,
    pub y: f64,
    pub glue: bool,
    pub whole: bool,
    pub target: u32,
    pub point: i64,
    pub formula: String,
    pub keep_formula: bool,
    pub keep_connect: bool,
}

/// ConnectorEnds is the desired state of a 1-D shape's ends and the
/// transform cells formula.OneD derives from them (inches, radians):
/// PinX, PinY, Width, Height, LocPinX, LocPinY and Angle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConnectorEnds {
    pub begin: GlueEnd,
    pub end: GlueEnd,
    pub pin_x: f64,
    pub pin_y: f64,
    pub width: f64,
    pub height: f64,
    pub loc_pin_x: f64,
    pub loc_pin_y: f64,
    pub angle: f64,
}

impl Workspace {
    /// SetConnectorEnds writes the ends of the 1-D shape at shape: the
    /// BeginX/Y and EndX/Y cells (V and F, creating a cell that is
    /// absent), the transform cells when the shape stores them locally
    /// (V only, F kept, so a (BeginX+EndX)/2 formula stays), the X cell
    /// of the first Geometry LineTo row (V only, F kept), and the
    /// Connect rows of the ends whose KeepConnect is false (a desired
    /// row already there is kept, other rows of that end go, a missing
    /// desired row is inserted through InsertConnects). A stored value
    /// that already reads back as the wanted double is left byte for
    /// byte, so an identity write changes nothing. It reports whether
    /// anything changed. A missing shape is an ErrNotFound error.
    pub fn set_connector_ends(
        &self,
        shape: &str,
        ends: &ConnectorEnds,
    ) -> std::result::Result<bool, gostd::Error> {
        let PageShape {
            a,
            part,
            root,
            node: shape_node,
            ..
        } = self.page_shape(shape)?;
        let Some(id) = shape_id(shape_node) else {
            return Err(gostd::errorf!("vsdx edit: {shape} has no shape ID"));
        };
        let h = self.cell_target(&part, shape, shape_node);
        let mut changed = false;
        for (end, x, y) in [
            (&ends.begin, vsdx_vsd::CELL_BEGIN_X, vsdx_vsd::CELL_BEGIN_Y),
            (&ends.end, vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y),
        ] {
            changed |= set_glue_cell(&h, shape_node, x, end.x, end)?;
            changed |= set_glue_cell(&h, shape_node, y, end.y, end)?;
        }
        for (name, value) in [
            (vsdx_vsd::CELL_PIN_X, ends.pin_x),
            (vsdx_vsd::CELL_PIN_Y, ends.pin_y),
            (vsdx_vsd::CELL_WIDTH, ends.width),
            (vsdx_vsd::CELL_HEIGHT, ends.height),
            (vsdx_vsd::CELL_LOC_PIN_X, ends.loc_pin_x),
            (vsdx_vsd::CELL_LOC_PIN_Y, ends.loc_pin_y),
            (vsdx_vsd::CELL_ANGLE, ends.angle),
        ] {
            changed |= set_kept_cell(&h, shape_node, name, value)?;
        }
        changed |= set_line_to_width(&h, shape_node, ends.width)?;
        let (removals, inserts) = glue_connects(root, id, ends);
        if !removals.is_empty() {
            self.delete_connect_rows(&part, &removals)?;
            changed = true;
        }
        if !inserts.is_empty() {
            self.insert_connects(&vsdx_vsd::page_id(a.container, a.page_dup), &inserts)?;
            changed = true;
        }
        Ok(changed)
    }
}

/// setGlueCell writes one end cell of a shape: V in FormatInches
/// digits and F from e (removed when e.Formula is "", kept when
/// e.KeepFormula), creating the cell when the shape does not store
/// it. It reports whether it changed anything.
pub(crate) fn set_glue_cell(
    h: &ooxml_edit::Handle,
    shape_node: Node,
    name: &str,
    value: f64,
    e: &GlueEnd,
) -> std::result::Result<bool, gostd::Error> {
    let Some(cell) = find_cell(shape_node, name) else {
        let mut attrs = vec![
            ["N".to_string(), name.to_string()],
            ["V".to_string(), vsdx_vsd::format_inches(value)],
        ];
        if !e.keep_formula && !e.formula.is_empty() {
            attrs.push(["F".to_string(), e.formula.clone()]);
        }
        h.append_each(
            &ooxml_edit::Path::default(),
            &vsdx_ns().name(vsdx_vsd::ELEM_CELL),
            &attrs,
        )
        .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: cell {name}: {e}"))?;
        return Ok(true);
    };
    set_cell_value(h, cell, value, Some(e))
}

/// setKeptCell writes V of a transform cell when the shape stores it
/// locally, keeping its F and U, and reports whether it changed
/// anything. A cell the shape does not store is left alone: its
/// value comes from the master, whose formula the op did not write.
pub(crate) fn set_kept_cell(
    h: &ooxml_edit::Handle,
    shape_node: Node,
    name: &str,
    value: f64,
) -> std::result::Result<bool, gostd::Error> {
    match find_cell(shape_node, name) {
        Some(cell) => set_cell_value(h, cell, value, None),
        None => Ok(false),
    }
}

/// setCellValue writes V of cell (only when the stored V does not
/// already read back as value) and, when e is not nil and e does not
/// keep the formula, F from e. It reports whether it changed
/// anything.
pub(crate) fn set_cell_value(
    h: &ooxml_edit::Handle,
    cell: Node,
    value: f64,
    e: Option<&GlueEnd>,
) -> std::result::Result<bool, gostd::Error> {
    let mut changed = false;
    if !same_value(&cell.attr("V").unwrap_or_default(), value) {
        h.set_node_attr(cell, "V", &vsdx_vsd::format_inches(value))
            .map_err(wrap_edit)?;
        changed = true;
    }
    let Some(e) = e.filter(|e| !e.keep_formula) else {
        return Ok(changed);
    };
    let same = match cell.attr("F") {
        Some(cur) => cur == e.formula,
        None => e.formula.is_empty(),
    };
    if same {
        return Ok(changed);
    }
    set_or_remove(h, cell, "F", &e.formula).map_err(wrap_edit)?;
    Ok(true)
}

/// sameValue reports whether stored V already reads back as value:
/// the K5b rule that a write keeps a stored spelling of the wanted
/// double (Visio's 17-digit form included).
pub(crate) fn same_value(stored: &str, value: f64) -> bool {
    vsdx_vsd::number(stored).is_some_and(|f| f == value)
}

/// setLineToWidth writes V (F kept) of the X cell of the shape's
/// first Geometry LineTo row, whose formula is Width or Width*1 in
/// the corpus's 1-D shapes, and reports whether it changed anything.
pub(crate) fn set_line_to_width(
    h: &ooxml_edit::Handle,
    shape_node: Node,
    width: f64,
) -> std::result::Result<bool, gostd::Error> {
    let Some(section) = find_child(
        shape_node,
        vsdx_vsd::ELEM_SECTION,
        vsdx_vsd::SECTION_GEOMETRY,
    ) else {
        return Ok(false);
    };
    let line_to = section.elements_seq().find(|&row| {
        is_elem(row, vsdx_vsd::ELEM_ROW) && row.attr("T").as_deref() == Some("LineTo")
    });
    match line_to.and_then(|row| find_cell(row, "X")) {
        Some(cell) => set_cell_value(h, cell, width, None),
        None => Ok(false),
    }
}

/// glueEndRow is one end's desired glue with the Connect row's
/// FromCell and FromPart (9 for BeginX, 12 for EndX).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GlueEndRow {
    pub(crate) end: GlueEnd,
    pub(crate) cell: String,
    pub(crate) from_par: i64,
}

/// glueConnects returns the Connect rows of the page root to delete
/// and the fragments to insert for ends: for each end whose
/// KeepConnect is false, every row of that end (FromSheet id and
/// FromCell BeginX or EndX) except a row already equal to the
/// desired glue, which is kept, and the desired row's fragment when
/// no kept row exists. Rows of a free end all go. When both ends
/// keep their rows (an end that only follows its moved glue target)
/// the Connects are not read at all, so a follow-up write over many
/// connectors stays linear in the page.
pub(crate) fn glue_connects(
    root: Node,
    id: u32,
    ends: &ConnectorEnds,
) -> (Vec<Node>, Vec<Vec<u8>>) {
    let (mut removals, mut inserts) = (Vec::new(), Vec::new());
    if ends.begin.keep_connect && ends.end.keep_connect {
        return (removals, inserts);
    }
    let rows: Vec<Node> = match child(root, vsdx_vsd::ELEM_CONNECTS) {
        Some(connects) => connects
            .elements_seq()
            .filter(|&c| is_elem(c, vsdx_vsd::ELEM_CONNECT))
            .collect(),
        None => Vec::new(),
    };
    for ec in [
        GlueEndRow {
            end: ends.begin.clone(),
            cell: vsdx_vsd::FROM_CELL_BEGIN.to_string(),
            from_par: 9,
        },
        GlueEndRow {
            end: ends.end.clone(),
            cell: vsdx_vsd::FROM_CELL_END.to_string(),
            from_par: 12,
        },
    ] {
        if ec.end.keep_connect {
            continue;
        }
        let mut kept = false;
        for &r in &rows {
            if !is_end_row(r, id, &ec.cell) {
                continue;
            }
            if !kept && ec.end.glue && connect_equal(r, &ec) {
                kept = true;
                continue;
            }
            removals.push(r);
        }
        if ec.end.glue && !kept {
            inserts.push(connect_fragment(id, &ec.cell, ec.from_par, &ec.end));
        }
    }
    (removals, inserts)
}

/// isEndRow reports whether Connect r is the end row of shape id for
/// fromCell (BeginX or EndX).
pub(crate) fn is_end_row(r: Node, id: u32, from_cell: &str) -> bool {
    connect_id(r, "FromSheet") == Some(id) && r.attr("FromCell").unwrap_or_default() == from_cell
}

/// connectEqual reports whether Connect r already is the glue ec
/// wants: same end cell, target sheet, target cell and target
/// part. (The connector is isEndRow's check, done by the caller.)
pub(crate) fn connect_equal(r: Node, ec: &GlueEndRow) -> bool {
    if connect_id(r, "ToSheet") != Some(ec.end.target) {
        return false;
    }
    let (to_cell, to_part) = glue_target_cell(&ec.end);
    r.attr("ToCell").unwrap_or_default() == to_cell
        && r.attr("ToPart").unwrap_or_default() == to_part.to_string()
        && r.attr("FromCell").unwrap_or_default() == ec.cell
}

/// glueTargetCell returns the ToCell and ToPart of a glued end: PinX
/// and 3 for whole-shape glue, Connections.XPoint and
/// 100+point-1 for point glue.
pub(crate) fn glue_target_cell(e: &GlueEnd) -> (String, i64) {
    if e.whole {
        return (vsdx_vsd::TO_CELL_PIN.to_string(), 3);
    }
    (
        format!("{}{}", vsdx_vsd::TO_CELL_CONNECTION_PFX, e.point),
        e.point.wrapping_add(99),
    )
}

/// connectFragment returns one Connect row for a glued end as XML,
/// in the corpus's attribute order (FromSheet, FromCell, FromPart,
/// ToSheet, ToCell, ToPart).
pub(crate) fn connect_fragment(id: u32, from_cell: &str, from_part: i64, e: &GlueEnd) -> Vec<u8> {
    let (to_cell, to_part) = glue_target_cell(e);
    format!(
        "<Connect FromSheet='{id}' FromCell='{from_cell}' FromPart='{from_part}' ToSheet='{}' ToCell='{to_cell}' ToPart='{to_part}'/>",
        e.target
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments() {
        let point = GlueEnd {
            glue: true,
            target: 4,
            point: 3,
            ..Default::default()
        };
        assert_eq!(
            String::from_utf8(connect_fragment(9, "BeginX", 9, &point)).unwrap(),
            "<Connect FromSheet='9' FromCell='BeginX' FromPart='9' ToSheet='4' ToCell='Connections.X3' ToPart='102'/>"
        );
        let whole = GlueEnd {
            glue: true,
            whole: true,
            target: 4,
            ..Default::default()
        };
        assert_eq!(
            String::from_utf8(connect_fragment(9, "EndX", 12, &whole)).unwrap(),
            "<Connect FromSheet='9' FromCell='EndX' FromPart='12' ToSheet='4' ToCell='PinX' ToPart='3'/>"
        );
    }
}
