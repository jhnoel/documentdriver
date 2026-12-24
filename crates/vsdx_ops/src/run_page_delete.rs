use crate::*;
use gostd::Result;
use std::collections::BTreeMap;
use std::rc::Rc;

impl PageDeleteSpec {
    /// Run applies page.delete.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        let addr = resolve_page(&self.at, aliases, "at")?;
        if let Err(err) = ws.delete_page(&addr) {
            if err.is(&vsdx_edit::err_not_found())
                || err.find::<vsdx_edit::Unreadable>().is_some()
                || err.find::<opc::ContentTypesError>().is_some()
                || err.find::<opc::PartError>().is_some()
            {
                return Err(err);
            }
            let msg = err.to_string();
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{}",
                gostd::strings::trim_prefix(&msg, "vsdx edit: ")
            )
            .into());
        }
        Ok((String::new(), Vec::new(), vec![addr], String::new()))
    }
}
