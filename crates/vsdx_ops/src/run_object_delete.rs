use crate::*;
use std::rc::Rc;
use vsdx_edit::Unreadable;

impl ObjectDeleteSpec {
    /// Run implements object.delete: it deletes the shape at At with its
    /// children, every Connect row naming them, and the glue formulas of
    /// surviving connectors glued to them, keeping each freed cell's V.
    /// Changed: the freed connectors' addresses. Deleted: the deleted
    /// shapes' addresses. A master shape and a stencil are refused with
    /// operation_failed at at; a missing shape is not_found at at; an
    /// unreadable page part is unreadable_target.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let shape_addr = resolve_shape(&self.at, aliases)?;
        let d = vsdx_doc::open(&ws.package())?;
        if d.kind.get() == vsdx_doc::STENCIL {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{shape_addr} is in a stencil: stencils cannot be edited"
            )
            .into());
        }
        target_refusal(ws, &shape_addr, "at", true)?;
        inherited_sub_shape_refusal(ws, &shape_addr, "at")?;
        // The pictures in the deleted subtree release their media after
        // the delete (docs/contract.md §3, Pictures).
        let mut rel_ids = Vec::new();
        let mut page = None;
        if let Some((_, node, a)) = target_node(ws, &shape_addr) {
            rel_ids = picture_rel_ids(node);
            if let Ok(pn) = picture_page(ws, &a) {
                page = pn.root.map(|root| (pn.part, root));
            }
        }
        let (deleted, changed) = ws
            .delete_shape(&shape_addr)
            .map_err(|err| -> gostd::Error {
                if err.is(&vsdx_edit::err_not_found()) {
                    return cli::err!(cli::CODE_NOT_FOUND, "at", "{err}").into();
                }
                if err.find::<Unreadable>().is_some() {
                    return err;
                }
                cli::err!(cli::CODE_INTERNAL, "", "{err}").into()
            })?;
        if let Some((part, root)) = page
            && !part.is_empty()
        {
            release_media(ws, &part, root, &rel_ids)?;
        }
        Ok((String::new(), changed, deleted, String::new()))
    }
}
