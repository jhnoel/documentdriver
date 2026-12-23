use crate::*;
use gostd::Result;
use gostd::fmt::q;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_vsd as vsd;

impl PageRenameSpec {
    /// Run applies page.rename: the name read shows for the page is a
    /// no-op (NameU is kept); any other name sets Name and NameU, and what
    /// names the page by its name follows.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        let addr = resolve_page(&self.at, aliases, "at")?;
        if self.name.is_empty() {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "name",
                "name must not be empty"
            )
            .into());
        }
        if shown_page_name(ws, &addr).is_some_and(|shown| shown == self.name) {
            return Ok(Default::default());
        }
        let mut changed = vec![addr.clone()];
        let rewritten = ws
            .rename_page(&addr, &self.name)
            .map_err(|err| rename_refusal(err, &self.name))?;
        changed.extend(rewritten);
        Ok((String::new(), changed, Vec::new(), String::new()))
    }
}

/// shownPageName returns the name read shows for the page at addr
/// (its stored Name), false when the page is not in the drawing's
/// page list: a rename to it writes nothing, so NameU is kept.
pub(crate) fn shown_page_name(ws: &vsdx_edit::Workspace, addr: &str) -> Option<String> {
    let a = vsd::parse(addr).ok().filter(|a| a.kind == vsd::KIND_PAGE)?;
    let nth = usize::try_from(a.page_dup.checked_sub(1)?).ok()?;
    let d = ws.doc();
    let pages = d.pages.borrow();
    pages
        .iter()
        .filter(|p| p.id == a.container)
        .nth(nth)
        .map(|p| p.name.clone())
}

/// renameRefusal maps a duplicate-name edit error to operation_failed.
pub(crate) fn rename_refusal(err: gostd::Error, name: &str) -> gostd::Error {
    if err.to_string().contains("already used") {
        return cli::err!(
            cli::CODE_OPERATION_FAILED,
            "name",
            "page name {} is already used",
            q(name)
        )
        .into();
    }
    err
}
