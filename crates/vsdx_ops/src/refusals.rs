use crate::*;
use gostd::strconv;
use ooxml_tree::Node;
use std::rc::Rc;

/// structureType returns the effective User.msvStructureType value of
/// shape when it is a structure type (Container, List or Callout), and
/// "" otherwise: Heading and 0 are not structured.
pub(crate) fn structure_type(
    r: &vsdx_inherit::Resolver,
    shape: Option<&vsdx_inherit::Shape>,
) -> String {
    match r.cell(
        shape,
        &vsdx_sheet::named_row_cell("User", "msvStructureType", "Value"),
    ) {
        Some((cell, _)) if matches!(&*cell.v, "Container" | "List" | "Callout") => {
            cell.v.into_owned()
        }
        _ => String::new(),
    }
}

/// isMember reports whether shape is in a container or list: its
/// effective Relationships cell's formula has DEPENDSON(.
pub(crate) fn is_member(r: &vsdx_inherit::Resolver, shape: Option<&vsdx_inherit::Shape>) -> bool {
    r.cell(shape, &vsdx_sheet::shape_cell("Relationships"))
        .is_some_and(|(cell, _)| cell.f.contains("DEPENDSON("))
}

/// shapeRefusal reports the refusal of a write to the shape at addr
/// through shape: a structure shape is refused at field with the
/// container message, and, when member is set, a member of a container
/// or list with the member message. It returns nil when neither
/// applies.
pub(crate) fn shape_refusal(
    r: &vsdx_inherit::Resolver,
    shape: Option<&vsdx_inherit::Shape>,
    addr: &str,
    field: &str,
    member: bool,
) -> std::result::Result<(), gostd::Error> {
    if !structure_type(r, shape).is_empty() {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, field, "{addr} is a container (User.msvStructureType): containers, lists and callouts are not edited in v1").into());
    }
    if member && is_member(r, shape) {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, field, "{addr} is in a container or list (Relationships): its geometry and membership are not edited in v1").into());
    }
    Ok(())
}

/// nodeRefusal reports the refusal of a write to the shape node at
/// addr: shapeRefusal of the node's resolver shape.
pub(crate) fn node_refusal(
    r: &vsdx_inherit::Resolver,
    node: impl Into<Option<Node>>,
    addr: &str,
    field: &str,
    member: bool,
) -> std::result::Result<(), gostd::Error> {
    shape_refusal(r, Some(&text_shape_of(node)), addr, field, member)
}

/// isContainerShape reports whether node is a container, list or
/// callout, for the page-wide text.replace, which skips such shapes
/// instead of refusing.
pub(crate) fn is_container_shape(
    r: &vsdx_inherit::Resolver,
    node: impl Into<Option<Node>>,
) -> bool {
    !structure_type(r, Some(&text_shape_of(node))).is_empty()
}

/// The entry of occurrence dup of the page container of d.
fn page_entry(d: &vsdx_doc::Document, container: u32, dup: i64) -> Option<vsdx_doc::PageEntry> {
    let n = usize::try_from(dup).ok()?.checked_sub(1)?;
    d.pages
        .borrow()
        .iter()
        .filter(|p| p.id == container)
        .nth(n)
        .cloned()
}

/// pageScaled reports whether the page container/dup of d is scaled
/// (its PageScale and DrawingScale differ through r), and its scale
/// text: a scaled page's geometry v1 does not edit. A page with no
/// entry or unreadable scale cells is not scaled, so the op's own
/// error for the page stands.
pub(crate) fn page_scaled(
    r: &vsdx_inherit::Resolver,
    d: Option<&vsdx_doc::Document>,
    container: u32,
    dup: i64,
) -> Option<String> {
    let page_sheet = page_entry(d?, container, dup)?.page_sheet?;
    let h = vsdx_inherit::Shape::default();
    let (mut styles, mut has_style) = (h.styles.get(), h.has_style.get());
    for (name, value) in page_sheet.attrs_seq() {
        let i = match name {
            "LineStyle" => 0,
            "FillStyle" => 1,
            "TextStyle" => 2,
            _ => continue,
        };
        if let Ok(u) = strconv::parse_uint(&value, 10, 32) {
            (styles[i], has_style[i]) = (u as u32, true);
        }
    }
    h.styles.set(styles);
    h.has_style.set(has_style);
    h.sheet.replace(Some(vsdx_sheet::index(page_sheet).0));
    let (page_scale, _) = r.cell(Some(&h), &vsdx_sheet::shape_cell("PageScale"))?;
    let (drawing_scale, _) = r.cell(Some(&h), &vsdx_sheet::shape_cell("DrawingScale"))?;
    let (ps, ds) = (
        vsdx_vsd::number(&page_scale.v)?,
        vsdx_vsd::number(&drawing_scale.v)?,
    );
    let scaled =
        ps != ds || refusal_scale_unit(&page_scale.u) != refusal_scale_unit(&drawing_scale.u);
    scaled.then(|| refusal_scale_text(&page_scale, &drawing_scale))
}

/// refusalScaleText returns the "<PageScale> = <DrawingScale>" text of two
/// scale cells, each its number (geom.FormatNum) and unit as stored.
/// It mirrors the page note of model.pageFacts; it is local because
/// ops cannot import model (model's tests import ops).
pub(crate) fn refusal_scale_text(
    page_scale: &vsdx_sheet::SheetCell,
    drawing_scale: &vsdx_sheet::SheetCell,
) -> String {
    let (a, b) = (
        refusal_scale_pair(page_scale),
        refusal_scale_pair(drawing_scale),
    );
    if a.is_empty() || b.is_empty() {
        return String::new();
    }
    format!("{a} = {b}")
}

/// refusalScalePair returns one scale cell as "<number> <unit>", or
/// "" when the cell is not a number.
pub(crate) fn refusal_scale_pair(cell: &vsdx_sheet::SheetCell) -> String {
    let Some(n) = vsdx_vsd::number(&cell.v) else {
        return String::new();
    };
    let text = format!("{} {}", geom::format_num(n), refusal_scale_unit(&cell.u));
    gostd::strings::trim_space(&text).to_string()
}

/// refusalScaleUnit returns Visio's abbreviation for a stored unit.
pub(crate) fn refusal_scale_unit(u: &str) -> &str {
    match u {
        "IN" | "IN_F" => "in",
        "FT" | "FT_I" => "ft",
        "MM" => "mm",
        "CM" => "cm",
        "M" => "m",
        _ => u,
    }
}

/// scaledRefusal reports the refusal of a geometry write at field on
/// the scaled page pageAddr: operation_failed at field naming the
/// page and its scale. It returns nil on an unscaled page.
pub(crate) fn scaled_refusal(
    r: &vsdx_inherit::Resolver,
    d: Option<&vsdx_doc::Document>,
    container: u32,
    dup: i64,
    page_addr: &str,
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    match page_scaled(r, d, container, dup) {
        None => Ok(()),
        Some(text) => Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{page_addr} has a drawing scale ({text}): geometry is not edited on scaled pages in v1"
        )
        .into()),
    }
}

/// targetRefusal reports the refusal of a write to the shape at addr
/// for the ops that reach the shape through the edit layer (delete,
/// reorder, props), which load the shape's page themselves: it loads
/// the shape's node from the working tree and reports shapeRefusal of
/// it. A missing shape or page, or an unreadable page part, gives
/// nil, so the op's own error for the target stands.
pub(crate) fn target_refusal(
    ws: &vsdx_edit::Workspace,
    addr: &str,
    field: &str,
    member: bool,
) -> std::result::Result<(), gostd::Error> {
    match target_node(ws, addr) {
        None => Ok(()),
        Some((d, node, _)) => node_refusal(&vsdx_inherit::new(&d), node, addr, field, member),
    }
}

/// targetNode returns the document and the node of the shape at addr
/// in its page's working tree, and the parsed address. It reports
/// false when addr is not a page shape, the page or shape is missing,
/// or the page part is unreadable, so the caller's own error for the
/// target stands.
pub(crate) fn target_node(
    ws: &vsdx_edit::Workspace,
    addr: &str,
) -> Option<(Rc<vsdx_doc::Document>, Node, vsdx_vsd::Address)> {
    let a = vsdx_vsd::parse(addr).ok()?;
    if a.kind != vsdx_vsd::KIND_SHAPE || a.in_master {
        return None;
    }
    // ws.doc() has the pages earlier operations added (hunt7 #1).
    let d = ws.doc();
    let entry = page_entry(&d, a.container, a.page_dup)?;
    if entry.part.is_empty() {
        return None;
    }
    let root = ws.core().tree(&entry.part).ok()?.root()?;
    if !vsdx_vsd::is_main(root.space()) || root.local() != vsdx_vsd::ELEM_PAGE_CONTENTS {
        return None;
    }
    let node = ws.shape_in(&entry.part, root, a.shape, a.dup)?;
    Some((d, node, a))
}

/// inheritedSubShapeRefusal reports the refusal of deleting the shape
/// at addr when it is a master-inherited sub-shape: the shape stores
/// MasterShape and sits inside a master instance (an enclosing shape
/// that stores Master). Deleting the instance deletes its sub-shapes
/// with it; deleting one sub-shape alone would strand the instance.
/// It returns nil for every other shape, including the instance
/// itself and a plain group child with no MasterShape.
pub(crate) fn inherited_sub_shape_refusal(
    ws: &vsdx_edit::Workspace,
    addr: &str,
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    inherited_sub_shape_refusal_for(ws, addr, field, "delete")
}

/// inheritedSubShapeRefusalFor is inheritedSubShapeRefusal for an op
/// whose hint names verb ("delete", "duplicate"): the refusal tells
/// the agent to <verb> the instance instead.
pub(crate) fn inherited_sub_shape_refusal_for(
    ws: &vsdx_edit::Workspace,
    addr: &str,
    field: &str,
    verb: &str,
) -> std::result::Result<(), gostd::Error> {
    let Some((_, node, a)) = target_node(ws, addr) else {
        return Ok(());
    };
    let sh = text_shape_of(node);
    if !sh.has_m_shape.get() || !sh.has_master.get() {
        return Ok(());
    }
    let mut p = node.parent();
    while let Some(n) = p.filter(|&n| !(is_shape(n) && n.attr("Master").is_some())) {
        p = n.parent();
    }
    let Some(Ok(id)) = p
        .and_then(|n| n.attr("ID"))
        .map(|raw| strconv::parse_uint(&raw, 10, 32))
    else {
        return Ok(());
    };
    let at = vsdx_vsd::shape_id(&vsdx_vsd::page_id(a.container, a.page_dup), id as u32, 1);
    let master = vsdx_vsd::master_id(sh.master.get());
    Err(cli::err!(cli::CODE_OPERATION_FAILED, field, "{addr} is inherited from {master} (master shape {}): {verb} the instance {at}, or edit the master in Visio", sh.master_shape.get()).into())
}
