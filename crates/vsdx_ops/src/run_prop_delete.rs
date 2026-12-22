use crate::*;
use std::rc::Rc;

impl PropDeleteSpec {
    /// Run deletes a shape data row: it checks the row exists and is not
    /// data-linked, and asks the edit layer to remove the local row or hide
    /// the master's with Del. Changed: none; deleted: the row's address.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let (shape_addr, row_name) = resolve_prop(&self.at, aliases)?;
        target_refusal(ws, &shape_addr, "at", false)?;
        writable_prop(ws, &shape_addr, &row_name)?;
        ws.delete_prop(&shape_addr, &row_name)
            .map_err(prop_edit_err)?;
        Ok((
            String::new(),
            Vec::new(),
            vec![vsdx_vsd::prop_id(&shape_addr, &row_name)],
            String::new(),
        ))
    }
}
