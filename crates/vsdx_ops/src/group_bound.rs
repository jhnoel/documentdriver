use crate::*;
use gostd::strconv;
use ooxml_tree::Node;

/// Reports whether n is a Shape element.
pub(crate) fn is_shape(n: Node) -> bool {
    n.kind() == ooxml_tree::Kind::ElementNode
        && n.local() == vsdx_vsd::ELEM_SHAPE
        && vsdx_vsd::is_main(n.space())
}

/// groupSizeBound reports whether the shape-level cell name of the
/// shape node is stored on the shape itself with Visio's group-size
/// formula naming the shape's own parent group,
/// Sheet.<group>!Width*k or Sheet.<group>!Height*k (groupScaleFormula:
/// what Visio's Group command and object.group write on a member's
/// PinX, PinY, Width, Height and a 1-D member's ends). vsdx evaluates
/// that form (a group resize scales the member through it), so a write
/// that places the member may replace it: the cell gets its new value
/// and the formula goes, as a drag in Visio resets the formulas of
/// those cells (docs/vsdx-design.md, section 19). A cell outside
/// groupScaleCells, a formula naming any other sheet, and a cell the
/// member inherits are not bound.
pub(crate) fn group_size_bound(
    r: &vsdx_inherit::Resolver,
    node: impl Into<Option<Node>>,
    name: &str,
) -> bool {
    let Some(node) = node.into() else {
        return false;
    };
    if !GROUP_SCALE_CELLS.contains(&name) {
        return false;
    }
    let Some((cell, origin)) = r.cell(
        Some(&text_shape_of(node)),
        &vsdx_sheet::shape_cell(name.to_string()),
    ) else {
        return false;
    };
    if origin != vsdx_inherit::LOCAL || cell.f.is_empty() {
        return false;
    }
    let mut p = node.parent();
    while let Some(n) = p {
        if is_shape(n) {
            let id = n.attr("ID").unwrap_or_default();
            return strconv::parse_uint(&id, 10, 32)
                .is_ok_and(|id| group_scale_formula(&cell.f, id as u32).is_some());
        }
        p = n.parent();
    }
    false
}

/// groupFormSheet returns the sheet ID a group-size formula
/// (Sheet.<N>!Width*k or Sheet.<N>!Height*k, groupScaleFormula) names,
/// and whether f is one.
pub(crate) fn group_form_sheet(f: &str) -> Option<u32> {
    let s = ascii::lower(&f.replace(' ', ""));
    let (num, _) = s.strip_prefix("sheet.")?.split_once('!')?;
    let id = strconv::parse_uint(num, 10, 32).ok()? as u32;
    group_scale_formula(f, id)?;
    Some(id)
}

/// placementRefusal is the refusal of a write that places the member
/// node (object.move, a box, a connector's ends) when cell c is not
/// writable: for a group-size formula vsdx does not take over (one the
/// member inherits from its master, or one naming a shape other than
/// the member's own group) it says why, so the message never claims
/// vsdx cannot evaluate that form; anything else is formulaRefusal.
pub(crate) fn placement_refusal(
    r: &vsdx_inherit::Resolver,
    node: impl Into<Option<Node>>,
    address: &str,
    field: &str,
    c: &FormulaCell,
) -> std::result::Result<(), gostd::Error> {
    let (Some(sheet_id), Some(node)) = (group_form_sheet(&c.formula), node.into()) else {
        return formula_refusal(address, field, std::slice::from_ref(c));
    };
    let inherited = r
        .cell(
            Some(&text_shape_of(node)),
            &vsdx_sheet::shape_cell(c.name.clone()),
        )
        .is_some_and(|(_, origin)| origin != vsdx_inherit::LOCAL);
    let why = if inherited {
        "is inherited from its master; vsdx moves a member only when it stores that formula itself"
            .to_string()
    } else {
        format!("names Sheet.{sheet_id}, not the member's own group")
    };
    let e = cli::err!(
        cli::CODE_OPERATION_FAILED,
        field,
        "{address} {} is bound to a group's size by a formula that {why}",
        c.name
    );
    Err(e.with_detail(format!("{} F={}", c.name, c.formula)).into())
}
