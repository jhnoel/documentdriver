use crate::*;
use gostd::Result;
use std::collections::BTreeMap;
use std::rc::Rc;

impl PageReorderSpec {
    /// Run applies page.reorder: it resolves at and to through aliases
    /// and moves the page in pages.xml order through the edit layer. A
    /// move to where the page already stands (including to itself)
    /// changes nothing. A missing page is not_found at at or to.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        let at = add_addr(&self.at, aliases, "at")?;
        let to = add_addr(&self.to, aliases, "to")?;
        if self.position != "before" && self.position != "after" {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "position",
                "position must be before or after"
            )
            .into());
        }
        let order = bg_pages(ws)?;
        let moved = match ws.reorder_page(&at, &to, &self.position) {
            Ok(moved) => moved,
            Err(err) => {
                let msg = err.to_string();
                if err.is(&vsdx_edit::err_not_found()) {
                    let field = if msg.ends_with(&to) && !msg.ends_with(&at) {
                        "to"
                    } else {
                        "at"
                    };
                    return Err(cli::err!(cli::CODE_NOT_FOUND, field, "{msg}").into());
                }
                if err.find::<vsdx_edit::Unreadable>().is_some() {
                    return Err(err);
                }
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "",
                    "{}",
                    gostd::strings::trim_prefix(&msg, "vsdx edit: ")
                )
                .into());
            }
        };
        if !moved {
            return Ok(Default::default());
        }
        check_page_order(ws, &order, "position")?;
        Ok((String::new(), vec![at], Vec::new(), String::new()))
    }
}
