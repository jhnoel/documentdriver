use crate::*;
use std::rc::Rc;
use vsdx_edit::Unreadable;

impl ObjectReorderSpec {
    /// Run applies object.reorder: it resolves at and (for a shape in to)
    /// to through aliases, refuses masters, and moves the shape in paint
    /// order within its own parent through the edit layer. A move to where
    /// the shape already stands changes nothing. An anchor in another
    /// parent (or on another page) is operation_failed at to; a missing
    /// shape is not_found at at or to.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let at = add_addr(&self.at, aliases, "at")?;
        reorder_shape_addr(&at, "at")?;
        target_refusal(ws, &at, "at", false)?;
        let mut to = self.to.clone();
        let end = to == "front" || to == "back";
        if !end {
            let resolved = add_addr(&self.to, aliases, "to")?;
            reorder_shape_addr(&resolved, "to")?;
            if resolved == at {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "to",
                    "{resolved} cannot be placed relative to itself"
                )
                .into());
            }
            to = resolved;
        }
        if end && !self.position.is_empty() {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "position",
                "position goes with a shape in to, not front or back"
            )
            .into());
        }
        if !end && self.position != "before" && self.position != "after" {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "position",
                "position (before or after) is needed with a shape in to"
            )
            .into());
        }
        let moved = ws
            .reorder_shape(&at, &to, &self.position)
            .map_err(|err| -> gostd::Error {
                if err.is(&vsdx_edit::err_different_parent()) {
                    return cli::err!(cli::CODE_OPERATION_FAILED, "to", "{err}").into();
                }
                if err.is(&vsdx_edit::err_not_found()) {
                    let field = if !end && err.to_string().contains(&to) {
                        "to"
                    } else {
                        "at"
                    };
                    return cli::err!(cli::CODE_NOT_FOUND, field, "{err}").into();
                }
                if err.find::<Unreadable>().is_some() {
                    return err;
                }
                cli::err!(cli::CODE_INTERNAL, "", "{err}").into()
            })?;
        if !moved {
            return Ok(Default::default());
        }
        Ok((String::new(), vec![at], Vec::new(), String::new()))
    }
}

/// reorderShapeAddr reports whether addr is a page shape address (not
/// a master shape) for the field field of object.reorder.
pub(crate) fn reorder_shape_addr(addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    match vsdx_vsd::parse(addr) {
        Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE => {
            if a.in_master {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    field,
                    "{addr} is a master shape: masters cannot be edited"
                )
                .into());
            }
            Ok(())
        }
        _ => Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{addr} is not a shape address"
        )
        .into()),
    }
}
