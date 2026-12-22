use crate::*;
use gostd::fmt::q;
use gostd::strconv::parse_uint;
use ooxml_tree::{Kind, Node};
use std::rc::Rc;
use vsdx_edit::{ShapeIDsExhausted, Unreadable};
use vsdx_vsd as vsd;

impl ObjectDuplicateSpec {
    /// Run implements object.duplicate: it resolves at through aliases,
    /// refuses what the op's refusals list (stencils; a container, list,
    /// callout or member of one, an OLE object or ink, anywhere in the
    /// copied subtree; a sub-shape a master instance inherits), copies the
    /// shape with everything nested in it just after the original
    /// (edit.DuplicateShape: new IDs, references and glue inside the copy
    /// renumbered, glue to outside shapes dropped from the copy's ends),
    /// then moves the copy by dx, dy through object.move when either is
    /// not 0. The alias names the copy; changed lists the copy and then
    /// every shape copied inside it, in document order. A missing shape is
    /// not_found at at.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        src: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let shape_addr = resolve_shape(&self.at, aliases)?;
        if ws.doc().kind.get() == vsdx_doc::STENCIL {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} is in a stencil: stencils cannot be edited"
            )
            .into());
        }
        inherited_sub_shape_refusal_for(ws, &shape_addr, "at", "duplicate")?;
        duplicate_subtree_refusal(ws, &shape_addr)?;
        let addrs = match ws.duplicate_shape(&shape_addr, &mut || src.guid()) {
            Ok(addrs) => addrs,
            Err(err) => {
                return duplicate_edit_error(&err, &shape_addr).map(|()| Default::default());
            }
        };
        let copy = addrs.first().cloned().unwrap_or_default();
        let mut stale = String::new();
        if self.dx != 0.0 || self.dy != 0.0 {
            let mv = ObjectMoveSpec {
                at: copy.clone(),
                dx: self.dx,
                dy: self.dy,
            };
            match mv.run(ws, aliases, units, src) {
                Ok((_, _, _, st)) => stale = st,
                // The copy's address is new to the agent: say whose copy
                // the move refused.
                Err(err) => match err.with_as(cli::Error::clone) {
                    Some(mut moved) => {
                        moved.message = format!(
                            "moving the copy {copy} of {shape_addr} by dx, dy: {}",
                            moved.message
                        );
                        return Err(moved.into());
                    }
                    None => return Err(err),
                },
            }
        }
        Ok((copy, addrs, Vec::new(), stale))
    }
}

/// duplicateSubtreeRefusal reports the refusal of copying the shape at
/// addr: a shape nested in it whose ID does not parse
/// (unreadable_target: the op cannot number the copy), or the shape or
/// any shape nested in it is a container, list or
/// callout or a member of one (shapeRefusal with members), or an OLE
/// object or ink (a Foreign shape whose ForeignData is not a picture).
/// A shape or page that cannot be found gives nil, so the edit layer's
/// own error for the target stands.
pub(crate) fn duplicate_subtree_refusal(
    ws: &vsdx_edit::Workspace,
    addr: &str,
) -> std::result::Result<(), gostd::Error> {
    let Some((d, node, a)) = target_node(ws, addr) else {
        return Ok(());
    };
    let r = vsdx_inherit::new(&d);
    let page_addr = vsd::page_id(a.container, a.page_dup);
    let mut refusal: Option<gostd::Error> = None;
    node.walk(&mut |n| {
        if refusal.is_some() {
            return false;
        }
        if n.kind() != Kind::ElementNode || n.local() != vsd::ELEM_SHAPE || !vsd::is_main(n.space()) {
            return true;
        }
        if vsd::deleted(n) {
            return false;
        }
        let mut at = addr.to_string();
        if n != node {
            let raw = n.attr("ID").unwrap_or_default();
            let Ok(id) = parse_uint(&raw, 10, 32) else {
                // The copy needs every copied shape's ID to number it:
                // the target is unreadable for this op (§10), refused
                // here, not as internal or at save.
                let e = cli::err!(cli::CODE_UNREADABLE_TARGET, "at", "{addr} cannot be duplicated: a shape inside it has no readable ID");
                refusal = Some(e.with_detail(format!("Shape ID {} is not a shape ID", q(&raw))).into());
                return false;
            };
            at = vsd::shape_id(&page_addr, id as u32, 1);
        }
        if let Err(err) = node_refusal(&r, n, &at, "at", true) {
            refusal = Some(err);
            return false;
        }
        if n.attr("Type").as_deref() == Some(vsd::SHAPE_TYPE_FOREIGN) && !is_picture_foreign(n) {
            refusal = Some(cli::err!(cli::CODE_OPERATION_FAILED, "at", "{at} is an OLE object or ink (a Foreign shape that is not a picture): it is not duplicated in v1").into());
            return false;
        }
        true
    });
    refusal.map_or(Ok(()), Err)
}

/// isPictureForeign reports whether the Foreign shape node holds a
/// picture: a ForeignData of a bitmap or metafile ForeignType with a
/// Rel, as read's picture kind is decided.
pub(crate) fn is_picture_foreign(node: Node) -> bool {
    let Some(c) = node
        .elements_seq()
        .find(|c| c.local() == vsd::ELEM_FOREIGN_DATA && vsd::is_main(c.space()))
    else {
        return false;
    };
    match c.attr("ForeignType").as_deref() {
        Some("Bitmap" | "Metafile" | "EnhMetaFile") => !foreign_rel_id(c).is_empty(),
        _ => false,
    }
}

/// duplicateEditError maps an edit.DuplicateShape failure: a missing
/// shape is not_found at at, an unreadable page stays
/// unreadable_target, a page with no free shape ID stays as it is (apply
/// refuses it at the op), the copy's refusals (a shared ID, a formula
/// naming a shape by name, glue the copy cannot drop) are
/// operation_failed at at, anything else internal.
pub(crate) fn duplicate_edit_error(
    err: &gostd::Error,
    addr: &str,
) -> std::result::Result<(), gostd::Error> {
    let failed =
        |message: String| Err(cli::err!(cli::CODE_OPERATION_FAILED, "at", "{message}").into());
    let internal = || Err(cli::err!(cli::CODE_INTERNAL, "", "object.duplicate: {err}").into());
    if err.is(&vsdx_edit::err_not_found()) {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "{err}").into());
    }
    if err.is(&vsdx_edit::err_id_space()) {
        return match vsd::parse(addr) {
            Ok(a) => id_space_error(err, &vsd::page_id(a.container, a.page_dup)),
            Err(_) => internal(),
        };
    }
    if err.is(&vsdx_edit::err_shared_id()) {
        return failed(format!(
            "{addr} cannot be duplicated: {err} (references to it would be ambiguous)"
        ));
    }
    if err.is(&vsdx_edit::err_foreign_ref()) {
        return failed(format!(
            "{addr} cannot be duplicated: {err}; the copy's reference could not follow it"
        ));
    }
    if err.is(&vsdx_edit::err_outside_glue()) {
        return failed(format!("{addr} cannot be duplicated: {err}"));
    }
    if err.find::<Unreadable>().is_some() || err.find::<ShapeIDsExhausted>().is_some() {
        return Err(err.clone());
    }
    internal()
}
